//! Port of the command analysis at the end of harness/orchestrator.py: which bash commands only read inside the user's
//! folder (the bash forms of Claude Code's Read / LS / Glob / Grep, run without asking on the native backend), the
//! approval keys for "always" (one per subcommand, like Bash(npm run:*)), and the /work and network checks.

use crate::pytext::py;
use crate::shell::{segments, strip_heredocs};
use regex::Regex;
use std::sync::OnceLock;

pub const RO_WORDS: [&str; 27] = ["ls", "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "find", "wc", "pwd", "echo",
    "file", "stat", "du", "df", "which", "sort", "uniq", "tree", "date", "cd", "basename", "dirname", "realpath", "cut", "less"];
pub const RO_MAX_CHARS: usize = 10_000;
const RO_BAD_LONG: [&str; 12] = ["compress-program", "pre", "pre-glob", "files-from", "files0-from", "log-file", "compile",
                                 "output", "outfile", "file", "set", "hostname-bin"];
const FIND_ACTIONS: [&str; 9] = ["-exec", "-execdir", "-delete", "-ok", "-okdir", "-fprint", "-fprint0", "-fprintf", "-fls"];
pub const SUBCOMMAND_PROGRAMS: [&str; 22] = ["git", "npm", "pnpm", "yarn", "npx", "pip", "pip3", "uv", "conda", "cargo", "go",
    "docker", "kubectl", "dotnet", "gcloud", "apt", "apt-get", "brew", "winget", "choco", "make", "poetry"];
pub const NO_KEY_PROGRAMS: [&str; 19] = ["bash", "sh", "zsh", "dash", "cmd", "cmd.exe", "powershell", "powershell.exe", "pwsh",
    "env", "xargs", "eval", "exec", "sudo", "nohup", "time", "timeout", "start", "wsl"];

/// Claude Code's stripped wrappers and exec wrappers not already in NO_KEY_PROGRAMS (permissions, Wrappers).
pub const NO_KEY_WRAPPERS: [&str; 9] = ["nice", "stdbuf", "command", "builtin", "noglob", "watch", "setsid", "ionice", "flock"];

fn bad_short(w0: &str) -> &'static str {
    match w0 {
        "sort" | "tree" => "o",
        "file" => "Cf",
        "less" => "oO",
        "date" => "sf",
        "grep" | "egrep" | "fgrep" | "rg" => "f",
        _ => "",
    }
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_numeric())
}

/// True when the flags take a read-only program out of "only reads files in the folder".
fn write_form(words: &[String]) -> bool {
    let (w0, rest) = (words[0].as_str(), &words[1..]);
    let mut after_dd = false;
    let mut ops = 0usize;
    for f in rest {
        if !after_dd && f == "--" {
            after_dd = true;
            continue;
        }
        // P3-01: `-` (stdin) and any argument after `--` are positional operands, not flags.
        if after_dd || f == "-" || !f.starts_with('-') {
            ops += 1;
            continue;
        }
        if f.starts_with("--") && f.len() > 2 {
            let name = f[2..].split('=').next().unwrap_or("").to_lowercase();
            if !name.is_empty() && RO_BAD_LONG.iter().any(|b| b.starts_with(&name)) {
                return true;
            }
        } else if f.starts_with('-') && f.chars().count() > 1 && w0 != "find"
            && f[1..].chars().any(|c| bad_short(w0).contains(c)) {
                return true;
            }
    }
    match w0 {
        "find" => rest.iter().any(|w| FIND_ACTIONS.contains(&w.as_str())),
        "uniq" => ops >= 2,
        _ => false,
    }
}

fn drive_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[A-Za-z]:").unwrap())
}

/// cd is read-only only into the user's folder or the scratch folder.
pub fn cd_inside(target: &str, roots: &[String]) -> bool {
    let t = target.replace('\\', "/");
    if t == "-" || t.starts_with('~') {
        return false;
    }
    if !t.starts_with('/') && !drive_re().is_match(&t) {
        let mut depth = 0i64;
        for p in t.split('/').filter(|p| !p.is_empty() && *p != ".") {
            depth += if p == ".." { -1 } else { 1 };
            if depth < 0 {
                return false;
            }
        }
        return true;
    }
    let to_bash = |s: &str| -> String {
        let low = s.to_lowercase().trim_end_matches('/').to_string();
        let b = low.as_bytes();
        if b.len() >= 2 && b[0].is_ascii_lowercase() && b[1] == b':' { format!("/{}{}", &low[..1], &low[2..]) } else { low }
    };
    let low = to_bash(&t);
    for r in roots {
        let rr = to_bash(&r.replace('\\', "/"));
        if !rr.is_empty() && (low == rr || low.starts_with(&format!("{rr}/"))) {
            return !low.split('/').any(|p| p == "..");
        }
    }
    false
}

/// True when a path argument points outside the user's folder, the scratch folder or the skill copies.
fn outside_roots(words: &[String], roots: &[String]) -> bool {
    static GLUED: OnceLock<fancy_regex::Regex> = OnceLock::new();
    let glued = GLUED.get_or_init(|| fancy_regex::Regex::new(r"^-[A-Za-z0-9]*?(?=[/~]|[A-Za-z]:[\\/]|\.\.)").unwrap());
    for w0 in &words[1..] {
        if ["/dev/null", "/dev/stdin", "/dev/stdout", "-"].contains(&w0.as_str()) {
            continue;
        }
        let mut w = w0.clone();
        if w.starts_with('-') {
            // a path can ride inside an option: --opt=/abs/path, or glued to a short flag (-f/abs/path)
            w = match w.split_once('=') {
                Some((_, v)) => v.to_string(),
                None => glued.replace(&w, "").into_owned(),
            };
            if w.is_empty() || w.starts_with('-') {
                continue;
            }
        }
        let t = w.replace('\\', "/");
        if t.starts_with('~') || !cd_inside(&t, roots) {
            return true;
        }
    }
    false
}

/// True when the shell would rewrite a word before the program sees it ($ outside single quotes, a brace outside quotes).
pub fn expands(raw: &str) -> bool {
    let cs: Vec<char> = raw.chars().collect();
    let (mut q, mut i) = ('\0', 0);
    while i < cs.len() {
        let c = cs[i];
        if q == '\'' {
            if c == '\'' {
                q = '\0';
            }
        } else if c == '\\' {
            i += 1;
        } else if q == '"' {
            if c == '"' {
                q = '\0';
            } else if c == '$' {
                return true;
            }
        } else if c == '\'' || c == '"' {
            q = c;
        } else if "${}".contains(c) {
            return true;
        }
        i += 1;
    }
    false
}

/// Read-only programs that also have write-capable or exec-capable flags (the ones write_form checks).
const GLOB_FLAG_PROGRAMS: [&str; 11] = ["find", "sort", "tree", "file", "less", "date", "grep", "egrep", "fgrep", "rg", "uniq"];

/// True when the command has a glob character (* ? [) outside quotes, which the shell expands after this check.
/// Fix SA-G1 (security audit 2026-11-25): Claude Code's read-only set "prompt[s] when an unquoted glob is present" for
/// commands with write-capable or exec-capable flags (find, sort, sed, git), "because the glob could expand to a flag
/// like -delete"; `ls *.ts` and `head src/*.py` still run without a prompt (permissions, Read-only commands).
pub fn unquoted_glob(raw: &str) -> bool {
    let cs: Vec<char> = raw.chars().collect();
    let (mut q, mut i) = ('\0', 0);
    while i < cs.len() {
        let c = cs[i];
        if q == '\'' {
            if c == '\'' {
                q = '\0';
            }
        } else if c == '\\' {
            i += 1;
        } else if q == '"' {
            if c == '"' {
                q = '\0';
            }
        } else if c == '\'' || c == '"' {
            q = c;
        } else if "*?[".contains(c) {
            return true;
        }
        i += 1;
    }
    false
}

fn only_ops(w: &str) -> bool {
    w.trim_matches([';', '&', '|']).is_empty()
}

/// The folder a `cd` goes to: the first word after its options (`cd [-L|-P [-e]] [-@] [--] [dir]`). Fix (O1): Python
/// checked the word right after cd, so `cd -P /c/Users/me/.ssh && cat id_rsa` passed as a read inside the folder.
/// None for a bare `cd` (the home folder) or more than one folder.
fn cd_target(words: &[String]) -> Option<&str> {
    let mut args = &words[1..];
    while let Some(a) = args.first() {
        if a == "--" {
            args = &args[1..];
            break;
        }
        if a.len() > 1 && a.starts_with('-') && a[1..].chars().all(|c| "LPe@".contains(c)) {
            args = &args[1..];
            continue;
        }
        break;
    }
    if args.len() == 1 { Some(args[0].as_str()) } else { None }
}

pub fn read_only_command(cmd: &str, roots: &[String]) -> bool {
    if crate::pystr::strip(cmd).is_empty() || cmd.chars().count() > RO_MAX_CHARS || cmd.contains('`') || cmd.contains("$(") || expands(cmd) {
        return false;
    }
    let Some(segs) = segments(cmd) else { return false };
    let glob = unquoted_glob(cmd);
    for words in segs {
        if words.iter().any(|w| !w.is_empty() && only_ops(w)) {
            return false;
        }
        let mut clean: Vec<String> = vec![];
        let mut i = 0;
        while i < words.len() {
            let w = words[i].as_str();
            let nxt = words.get(i + 1).map(String::as_str).unwrap_or("");
            if w.starts_with('<') {
                return false;
            }
            if [">", ">>", ">|", "&>", "&>>"].contains(&w) {
                if nxt != "/dev/null" {
                    return false;
                }
            } else if w == ">&" {
                if nxt != "1" && nxt != "2" {
                    return false;
                }
            } else if w.contains('>') {
                return false;
            } else {
                clean.push(w.to_string());
                i += 1;
                continue;
            }
            if clean.last().is_some_and(|l| is_digits(l)) {
                clean.pop();
            }
            i += 2;
        }
        if clean.is_empty() {
            continue;
        }
        if !RO_WORDS.contains(&clean[0].as_str()) {
            return false;
        }
        if glob && GLOB_FLAG_PROGRAMS.contains(&clean[0].as_str()) {
            return false; // Fix SA-G1: the glob could expand to a flag such as --compress-program=sh
        }
        if clean[1..].iter().any(|w| w.starts_with("//") || w.starts_with("\\\\")) {
            return false; // network (UNC) path: can send Windows credentials
        }
        if write_form(&clean) {
            return false;
        }
        if clean[0] == "cd" {
            match cd_target(&clean) {
                Some(t) if cd_inside(t, roots) => {}
                _ => return false,
            }
        } else if !roots.is_empty() && outside_roots(&clean, roots) {
            return false;
        }
    }
    true
}

/// Strictly read-only `git` subcommands safe to run concurrently alongside other read-only commands.
const RO_GIT_SUBCOMMANDS: [&str; 12] = [
    "status", "log", "diff", "show", "rev-parse", "ls-files",
    "ls-tree", "describe", "grep", "blame", "cat-file", "shortlog",
];

fn is_read_only_git(clean: &[String]) -> bool {
    if clean.first().map(String::as_str) != Some("git") {
        return false;
    }
    let mut i = 1usize;
    // Skip read-only global flags like `-C <dir>`, `--no-pager`, `--git-dir=<d>`, `--work-tree=<d>`.
    while i < clean.len() {
        let w = clean[i].as_str();
        if w == "-C" || w == "--git-dir" || w == "--work-tree" {
            i += 2;
            continue;
        }
        if w == "--no-pager" || w == "-P" || w.starts_with("--git-dir=") || w.starts_with("--work-tree=") {
            i += 1;
            continue;
        }
        break;
    }
    let Some(sub) = clean.get(i).map(String::as_str) else { return false };
    if !RO_GIT_SUBCOMMANDS.contains(&sub) {
        return false;
    }
    // Reject output-writing flags such as `--output=...` or `-o`.
    !clean[i + 1..].iter().any(|a| a == "-o" || a.starts_with("--output"))
}

/// True when a shell command is purely read-only and safe to execute in parallel with other read-only tools
/// (either passes `read_only_command` or uses only read-only programs plus read-only `git` inspection subcommands).
pub fn parallel_safe_bash(cmd: &str, roots: &[String]) -> bool {
    if read_only_command(cmd, roots) {
        return true;
    }
    if crate::pystr::strip(cmd).is_empty() || cmd.chars().count() > RO_MAX_CHARS || cmd.contains('`') || cmd.contains("$(") || expands(cmd) {
        return false;
    }
    let Some(segs) = segments(cmd) else { return false };
    let glob = unquoted_glob(cmd);
    for words in segs {
        if words.iter().any(|w| !w.is_empty() && only_ops(w)) {
            return false;
        }
        let mut clean: Vec<String> = vec![];
        let mut i = 0;
        while i < words.len() {
            let w = words[i].as_str();
            let nxt = words.get(i + 1).map(String::as_str).unwrap_or("");
            if w.starts_with('<') {
                return false;
            }
            if [">", ">>", ">|", "&>", "&>>"].contains(&w) {
                if nxt != "/dev/null" {
                    return false;
                }
            } else if w == ">&" {
                if nxt != "1" && nxt != "2" {
                    return false;
                }
            } else if w.contains('>') {
                return false;
            } else {
                clean.push(w.to_string());
                i += 1;
                continue;
            }
            if clean.last().is_some_and(|l| is_digits(l)) {
                clean.pop();
            }
            i += 2;
        }
        if clean.is_empty() {
            continue;
        }
        if is_read_only_git(&clean) {
            continue;
        }
        if !RO_WORDS.contains(&clean[0].as_str()) {
            return false;
        }
        if glob && GLOB_FLAG_PROGRAMS.contains(&clean[0].as_str()) {
            return false;
        }
        if clean[1..].iter().any(|w| w.starts_with("//") || w.starts_with("\\\\")) {
            return false;
        }
        if write_form(&clean) {
            return false;
        }
        if clean[0] == "cd" {
            match cd_target(&clean) {
                Some(t) if cd_inside(t, roots) => {}
                _ => return false,
            }
        } else if !roots.is_empty() && outside_roots(&clean, roots) {
            return false;
        }
    }
    true
}

/// Approval keys for "always": one per subcommand ("npm run", "git commit", "python"); none when a key would cover more
/// than the approval card shows.
pub fn command_keys(cmd: &str) -> Vec<String> {
    let Some(raw) = strip_heredocs(cmd) else { return vec![] };
    if raw.contains('`') || raw.contains("$(") || expands(&raw) {
        return vec![];
    }
    let Some(segs) = segments(&raw).filter(|s| !s.is_empty()) else { return vec![] };
    static SUB: OnceLock<(Regex, Regex)> = OnceLock::new();
    let (assign, sub) = SUB.get_or_init(|| (Regex::new(r"^\w+=").unwrap(), Regex::new(r"^[a-z][a-z0-9_-]*$").unwrap()));
    let mut keys: Vec<String> = vec![];
    for words in segs {
        if words.iter().any(|w| (!w.is_empty() && only_ops(w)) || w.starts_with('(') || w.starts_with(')')) {
            return vec![];
        }
        for (i, w) in words.iter().enumerate() {
            let is_redirect = !w.is_empty() && w.trim_matches(['<', '>', '&']).is_empty() && (w.contains('<') || w.contains('>'));
            if !is_redirect {
                continue;
            }
            if w.contains('<') || !(w == ">&" || words.get(i + 1).is_some_and(|n| n == "/dev/null")) {
                return vec![];
            }
        }
        // LOG-01c-059, W004-51: a leading `NAME=value` outside the safe list (permrules::safe_env: locale, colour and
        // run-mode switches) is not auto-approved, so it gets no "always" key: `PATH=/x ls` must not match `ls`
        if words.iter().take_while(|w| assign.is_match(w))
            .any(|w| !crate::permrules::safe_env(w.split('=').next().unwrap_or(""))) {
            return vec![];
        }
        let words: Vec<&String> = words.iter().filter(|w| !assign.is_match(w)).collect();
        let Some(first) = words.first() else { continue };
        let mut k = first.to_string();
        // Fix SA-K1 (security audit 2026-11-25): `bash.exe`, `C:\...\env.exe` and wrappers such as nice/stdbuf got an
        // "always" key that covered whatever they run. Claude Code permissions: wrappers (timeout, time, nice, nohup,
        // stdbuf, command, builtin, noglob) run their argument as the command, and exec wrappers (watch, setsid,
        // ionice, flock) can't be approved by a prefix rule. Compare the program name without its folder or .exe.
        let base = k.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
        let base = base.strip_suffix(".exe").unwrap_or(&base).to_string();
        if NO_KEY_PROGRAMS.contains(&base.as_str()) || NO_KEY_WRAPPERS.contains(&base.as_str()) {
            return vec![];
        }
        if SUBCOMMAND_PROGRAMS.contains(&base.as_str()) {
            match words.get(1) {
                Some(s) if sub.is_match(s) => k = format!("{k} {s}"),
                _ => return vec![],
            }
        }
        let key = format!("bash:{k}");
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

fn fre(name: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(py(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// A bash command that names /work (the native backend's Git Bash has none).
pub fn names_work(cmd: &str) -> bool {
    static R: OnceLock<fancy_regex::Regex> = OnceLock::new();
    R.get_or_init(|| fre("orchestrator._WORK_IN_BASH.re")).is_match(cmd).unwrap_or(false)
}

/// The network command a bash command uses (refused on the native backend while Web is off), if any.
pub fn net_command(cmd: &str) -> Option<String> {
    static R: OnceLock<fancy_regex::Regex> = OnceLock::new();
    R.get_or_init(|| fre("orchestrator._NET_COMMAND.re")).find(cmd).ok().flatten().map(|m| m.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn readonly_and_keys_match_python() {
        let g: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden_readonly.json")).unwrap();
        let roots: Vec<String> = serde_json::from_value(g["roots"].clone()).unwrap();
        for c in g["cases"].as_array().unwrap() {
            let cmd = c["cmd"].as_str().unwrap();
            let ro = read_only_command(cmd, &roots);
            if c["o1"].as_bool().unwrap_or(false) {
                assert!(c["ro"].as_bool().unwrap() && !ro, "O1 fixed: {cmd:?} is no longer read-only");
            } else {
                assert_eq!(ro, c["ro"].as_bool().unwrap(), "read_only {cmd:?}");
            }
            if cmd == "FOO=1 make build" {
                // LOG-01c-059: a non-allowlisted assignment gets no key now (Python gave "bash:make build")
                assert!(command_keys(cmd).is_empty(), "keys {cmd:?}");
            } else {
                assert_eq!(serde_json::json!(command_keys(cmd)), c["keys"], "keys {cmd:?}");
            }
            assert_eq!(names_work(cmd), c["work"].as_bool().unwrap(), "work {cmd:?}");
            assert_eq!(serde_json::json!(net_command(cmd)), c["net"], "net {cmd:?}");
        }
    }

    /// LOG-01c-059, W004-51: `NAME=value` before a command gives no "always" key unless NAME is on the safe list.
    #[test]
    fn env_assignment_gives_no_always_key() {
        for cmd in ["PATH=/x ls", "LD_PRELOAD=/tmp/a.so git status", "FOO=1; ls", "NODE_ENV=test PATH=/x npm run build"] {
            assert!(command_keys(cmd).is_empty(), "{cmd}: {:?}", command_keys(cmd));
        }
        assert_eq!(command_keys("NODE_ENV=test npm run build"), vec!["bash:npm run"]);
        assert_eq!(command_keys("LANG=C LC_ALL=C ls -la"), vec!["bash:ls"]);
        assert_eq!(command_keys("ls A=b"), vec!["bash:ls"], "an argument that looks like an assignment is not one");
    }

    /// Fix SA-G1: an unquoted glob makes programs with write/exec flags ask (Claude Code permissions, Read-only commands).
    #[test]
    fn unquoted_glob_with_flag_programs_is_not_read_only() {
        let roots = vec!["/d/f".to_string()];
        for cmd in ["sort * /d/f/data.txt", "sort *", "rg x *", "find . -name *.log", "grep -r x ?", "tree [a-z]*"] {
            assert!(!read_only_command(cmd, &roots), "{cmd}");
        }
        for cmd in ["ls *.ts", "head src/*.py", "cat *.md", "find . -name '*.py'", "sort \"*\"", "grep x 'a*b' notes.txt"] {
            assert!(read_only_command(cmd, &roots), "{cmd}");
        }
    }

    #[test]
    fn uniq_stdin_output_file_is_not_read_only_p3_01() {
        let roots = vec!["/d/f".to_string()];
        for cmd in ["uniq - /d/f/out.txt", "uniq - out.txt", "uniq -- -in -out", "echo hi | uniq - target.txt"] {
            assert!(!read_only_command(cmd, &roots), "{cmd} must not be read-only");
        }
        for cmd in ["uniq -c a.txt", "uniq -", "echo hi | uniq"] {
            assert!(read_only_command(cmd, &roots), "{cmd} should be read-only");
        }
    }
}
