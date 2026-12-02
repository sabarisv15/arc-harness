//! Permission rules (work package P1, 2026-11-25): Claude Code's `permissions.allow / ask / deny` lists of `Tool` and
//! `Tool(specifier)` rules, its protected paths, its critical `rm` paths and acceptEdits' filesystem commands.
//!
//! Written in our own words from the Claude Code docs copied on 2026-11-25
//! (docs/reference/anthropic-raw/inv/raw/CC-20261125: permissions.md, permission-modes.md, sandboxing.md); no code was
//! copied. Each rule names its source as `permissions.md:NN` (line in that copy). The orchestrator plugs this in
//! before its own approval heuristics (orchestrator.rs, "permission rules"); the sandbox merges the path and domain
//! rules into the srt settings (sandbox.rs, wsl_prepare).
//!
//! Paths are compared in Git Bash form (`C:\x` -> `/c/x`, permissions.md:420); the WSL automount `/mnt/c/x` and the
//! sandbox's `/work` are mapped onto the same form so one rule covers every spelling the model uses.

use crate::shell;
use serde_json::{Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Deny,
    Ask,
    Allow,
}

/// The rule that decided a call. `bare` = the rule names the whole tool (`Bash`, `Bash(*)`).
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub kind: Kind,
    pub rule: String,
    pub bare: bool,
}

/// One rule. `base` is the directory a `/path` pattern anchors at: the config file's folder for configured rules,
/// empty (= the primary working directory) for session rules (permissions.md:404-412).
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub raw: String,
    pub tool: String,
    pub spec: Option<String>,
    pub base: String,
}

impl Rule {
    /// `Tool` or `Tool(specifier)` (permissions.md:93); None for text that is neither.
    pub fn parse(raw: &str, base: &str) -> Option<Rule> {
        let t = raw.trim();
        let (tool, spec) = match t.find('(') {
            Some(i) => (t[..i].trim(), Some(t[i + 1..].strip_suffix(')')?.trim().to_string())),
            None => (t, None),
        };
        if tool.is_empty() || tool.contains([')', ' ', '\t']) {
            return None;
        }
        Some(Rule { raw: t.to_string(), tool: tool.to_string(), spec: spec.filter(|s| !s.is_empty()), base: base.to_string() })
    }

    /// The rule names every use of its tool: no specifier, or `*` for a non-path tool (permissions.md:105).
    fn bare_for(&self, fam: Fam) -> bool {
        match self.spec.as_deref() {
            None => true,
            Some("*") => !matches!(fam, Fam::ReadPath | Fam::EditPath | Fam::NotebookPath),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Rules {
    pub deny: Vec<Rule>,
    pub ask: Vec<Rule>,
    pub allow: Vec<Rule>,
}

impl Rules {
    pub fn from_lists(allow: &[String], ask: &[String], deny: &[String], base: &str) -> Rules {
        let p = |l: &[String]| l.iter().filter_map(|r| Rule::parse(r, base)).collect();
        Rules { deny: p(deny), ask: p(ask), allow: p(allow) }
    }

    pub fn add(&mut self, kind: Kind, raw: &str, base: &str) {
        if let Some(r) = Rule::parse(raw, base) {
            match kind {
                Kind::Deny => self.deny.push(r),
                Kind::Ask => self.ask.push(r),
                Kind::Allow => self.allow.push(r),
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.deny.is_empty() && self.ask.is_empty() && self.allow.is_empty()
    }

    fn list(&self, k: Kind) -> &[Rule] {
        match k {
            Kind::Deny => &self.deny,
            Kind::Ask => &self.ask,
            Kind::Allow => &self.allow,
        }
    }
}

/// Where relative paths resolve: the primary working directory, the user's home, both in Git Bash form; `ci` compares
/// paths without case (Windows).
#[derive(Debug, Clone)]
pub struct PathCtx {
    pub cwd: String,
    pub home: String,
    pub ci: bool,
}

// ------------------------------------------------------------------ tool profiles

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fam {
    Shell,
    Pwsh,
    ReadPath,
    EditPath,
    NotebookPath,
    Fetch,
    Agent,
    Other,
}

/// The Claude Code names a harness tool answers to and how its rules match. Source: the task's tool map (bash ->
/// Bash, read/glob/grep -> Read, write/edit/NotebookEdit -> Edit, ...) on Claude Code's canonical names
/// (permissions.md:107); Write / Grep / Glob keep their own bare names (permissions.md:378-385).
fn profile(tool: &str) -> (Vec<String>, Fam) {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match tool {
        "bash" => (v(&["Bash"]), Fam::Shell),
        // sandboxing.md:197: Monitor commands are matched by Bash rules too
        "Monitor" => (v(&["Monitor", "Bash"]), Fam::Shell),
        "PowerShell" => (v(&["PowerShell"]), Fam::Pwsh),
        "read" => (v(&["Read"]), Fam::ReadPath),
        "grep" => (v(&["Grep", "Read"]), Fam::ReadPath),
        "glob" => (v(&["Glob", "Read"]), Fam::ReadPath),
        "write" => (v(&["Write", "Edit"]), Fam::EditPath),
        "edit" => (v(&["Edit"]), Fam::EditPath),
        "NotebookEdit" => (v(&["NotebookEdit", "Edit"]), Fam::NotebookPath),
        "web_fetch" => (v(&["WebFetch"]), Fam::Fetch),
        "web_search" => (v(&["WebSearch"]), Fam::Other),
        "run_subagent" => (v(&["Agent"]), Fam::Agent),
        other => (vec![other.to_string()], Fam::Other),
    }
}

/// The primary content fields a `Tool(param:value)` rule cannot name (permissions.md:153).
fn primary(fam: Fam, tool: &str) -> &'static [&'static str] {
    match fam {
        Fam::Shell | Fam::Pwsh => &["cmd", "command"],
        Fam::ReadPath if tool == "glob" => &["path", "pattern"],
        Fam::ReadPath | Fam::EditPath | Fam::NotebookPath => &["path", "file_path", "notebook_path"],
        Fam::Fetch => &["url"],
        _ => &[],
    }
}

/// A rule's tool name against the tool's names. Deny and ask rules take globs in the tool name; allow globs only after
/// a literal `mcp__<server>__` (permissions.md:212-226); `mcp__server` covers every tool of that server
/// (permissions.md:597-601).
fn name_matches(rule_tool: &str, names: &[String], kind: Kind) -> bool {
    names.iter().any(|n| {
        if rule_tool == n {
            return true;
        }
        if rule_tool.starts_with("mcp__") && !rule_tool.contains('*') && n.starts_with(&format!("{rule_tool}__")) {
            return true;
        }
        if rule_tool.contains('*') {
            if kind == Kind::Allow {
                let Some(rest) = rule_tool.strip_prefix("mcp__") else { return false };
                let Some(i) = rest.find("__") else { return false };
                if rest[..i].is_empty() || rest[..i].contains('*') {
                    return false;
                }
            }
            return wild(rule_tool, n, false, false);
        }
        false
    })
}

// ------------------------------------------------------------------ matching helpers

/// `*` = any text (`?` = one character when `q`), everything else literal.
fn wild(p: &str, t: &str, q: bool, ci: bool) -> bool {
    let (p, t) = if ci { (p.to_lowercase(), t.to_lowercase()) } else { (p.to_string(), t.to_string()) };
    let p: Vec<char> = p.chars().collect();
    let t: Vec<char> = t.chars().collect();
    let (mut i, mut j, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while j < t.len() {
        if i < p.len() && p[i] != '*' && (p[i] == t[j] || (q && p[i] == '?')) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(s) = star {
            i = s + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

/// A Bash rule specifier against one command text (permissions.md:165-210): `*` matches any text including spaces; a
/// trailing ` *` that is the only wildcard also matches the bare command (`ls *` matches `ls`, not `lsof`); `:*` at the
/// end is the legacy spelling of ` *`, and a `:` anywhere else is literal.
pub fn bash_match(spec: &str, text: &str, ci: bool) -> bool {
    let spec = match spec.strip_suffix(":*") {
        Some(p) => format!("{p} *"),
        None => spec.to_string(),
    };
    if spec == "*" {
        return true;
    }
    if spec.matches('*').count() == 1 {
        if let Some(base) = spec.strip_suffix(" *") {
            if if ci { base.eq_ignore_ascii_case(text) } else { base == text } {
                return true;
            }
        }
    }
    wild(&spec, text, false, ci)
}

/// `name:value` of a parameter rule (permissions.md:131-151); None when the specifier is not one.
fn param_rule(spec: &str) -> Option<(&str, &str)> {
    let (n, v) = spec.split_once(':')?;
    let n = n.trim();
    // a one-letter name is a drive letter (`Read(C:/x)`), not a parameter
    let ok = n.len() > 1 && n.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then_some((n, v.trim()))
}

/// The call's top-level scalar `name` against `value` (`*` wildcard); an omitted parameter never matches
/// (permissions.md:145-149).
fn param_matches(name: &str, value: &str, args: &Map<String, Value>) -> bool {
    let s = match args.get(name) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return false,
    };
    wild(value, &s, false, false)
}

/// The host of a URL, lower case, without a trailing dot (permissions.md:556).
/// Uses `url::Url::parse` to prevent backslash authority confusion (`https://evil.com\@allowed.com/`, P3-08).
pub fn host_of(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = reqwest::Url::parse(&candidate).ok()?;
    let host = parsed.host_str()?;
    let h = host.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.').to_lowercase();
    (!h.is_empty()).then_some(h)
}

/// `WebFetch(domain:x)` (permissions.md:556-562): case-insensitive; `*` = every host; a leading `*.` = any subdomain
/// at any depth but not the domain itself; any other `*` stays within one label.
pub fn domain_matches(rule: &str, host: &str) -> bool {
    let r = rule.trim().trim_end_matches('.').to_lowercase();
    let h = host.trim_end_matches('.').to_lowercase();
    if r == "*" {
        return true;
    }
    let labels = |s: &str| s.split('.').map(String::from).collect::<Vec<_>>();
    let hl = labels(&h);
    if let Some(rest) = r.strip_prefix("*.") {
        let rl = labels(rest);
        return hl.len() > rl.len() && rl.iter().zip(&hl[hl.len() - rl.len()..]).all(|(a, b)| wild(a, b, false, false));
    }
    let rl = labels(&r);
    rl.len() == hl.len() && rl.iter().zip(&hl).all(|(a, b)| wild(a, b, false, false))
}

// ------------------------------------------------------------------ paths

fn drive_form(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() && (b.len() == 2 || b[2] == b'/')
}

fn clean(s: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for c in s.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            x => out.push(x),
        }
    }
    format!("/{}", out.join("/"))
}

/// A path the model wrote, as an absolute Git Bash form path: `~` -> home, `C:\x` -> `/c/x` (permissions.md:420),
/// `/mnt/c/x` -> `/c/x`, `/work/x` -> the working directory, relative -> under the working directory.
pub fn norm_path(p: &str, ctx: &PathCtx) -> String {
    let s = p.trim().replace('\\', "/");
    let s = if s == "~" || s.starts_with("~/") {
        format!("{}{}", ctx.home, &s[1..])
    } else if drive_form(&s) {
        format!("/{}{}", s[..1].to_lowercase(), &s[2..])
    } else if s.len() >= 6 && s.starts_with("/mnt/") && s.as_bytes()[5].is_ascii_alphabetic() && (s.len() == 6 || s.as_bytes()[6] == b'/') {
        s[4..].to_string()
    } else if s == "/work" || s.starts_with("/work/") {
        format!("{}{}", ctx.cwd, &s[5..])
    } else if s.starts_with('/') {
        s
    } else {
        format!("{}/{}", ctx.cwd, s)
    };
    clean(&s)
}

fn segs(p: &str, ci: bool) -> Vec<String> {
    p.split('/').filter(|x| !x.is_empty() && *x != ".").map(|x| if ci { x.to_lowercase() } else { x.to_string() }).collect()
}

/// A compiled Read / Edit path pattern (gitignore style, permissions.md:387-466).
#[derive(Debug, Clone)]
struct PathPat {
    segs: Vec<String>,
    neg: bool,
    relative: bool,
    dir_block: bool,
}

fn path_pat(spec: &str, kind: Kind, base: &str, ctx: &PathCtx) -> Option<PathPat> {
    let (neg, s) = match spec.strip_prefix('!') {
        Some(r) => (true, r.replace('\\', "/")),
        None => (false, spec.replace('\\', "/")),
    };
    if s.is_empty() {
        return None;
    }
    // permissions.md:396 `path` / `./path` = under the current directory; :431 a bare name matches at any depth;
    // :438-441 a single directory segment (`src/**`) matches at any depth for deny and ask, only at cwd for allow;
    // `./x` names the one in the current directory (:126)
    let relative_full = |s: &str| {
        let explicit = s.starts_with("./");
        let rel = s.trim_start_matches("./").trim_end_matches('/').to_string();
        let parts: Vec<&str> = rel.split('/').collect();
        let any_depth = !explicit
            && (parts.len() == 1 || (kind != Kind::Allow && parts.len() == 2 && !parts[0].contains('*') && parts[1] == "**"));
        format!("{}/{}{}", ctx.cwd, if any_depth { "**/" } else { "" }, rel)
    };
    let (full, relative) = if neg {
        // permissions.md:483: a `!` pattern is read relative to the current directory whatever follows the `!`
        (relative_full(s.trim_start_matches('/')), true)
    } else if let Some(r) = s.strip_prefix("//") {
        // permissions.md:393 `//path` = absolute; :420 `//c/...` on Windows (a `//C:/x` spelling is accepted too)
        let r = if drive_form(r) { format!("{}{}", r[..1].to_lowercase(), &r[2..]) } else { r.to_string() };
        (format!("/{r}"), false)
    } else if s == "~" || s.starts_with("~/") {
        (format!("{}{}", ctx.home, &s[1..]), false) // permissions.md:394
    } else if s.starts_with('/') {
        (format!("{}{}", if base.is_empty() { &ctx.cwd } else { base }, s), false) // permissions.md:395, 404-412
    } else {
        (relative_full(&s), true)
    };
    let dir_block = full.trim_end_matches('/').ends_with("/**");
    Some(PathPat { segs: segs(&full, ctx.ci), neg, relative, dir_block })
}

fn glob_segs(p: &[String], x: &[String]) -> bool {
    match p.first() {
        None => x.is_empty(),
        Some(s) if s == "**" => (0..=x.len()).any(|k| glob_segs(&p[1..], &x[k..])),
        Some(s) => !x.is_empty() && wild(s, &x[0], true, false) && glob_segs(&p[1..], &x[1..]),
    }
}

/// Some(through_a_parent) when the pattern matches the path or a folder above it (a matched folder covers what is in
/// it, as in gitignore).
fn pat_matches(pat: &PathPat, path: &str, ci: bool) -> Option<bool> {
    let xs = segs(path, ci);
    (1..=xs.len()).find(|&k| glob_segs(&pat.segs, &xs[..k])).map(|k| k < xs.len())
}

/// The first rule of `rules` (already filtered to the path rules that apply) that covers `path`, after the `!`
/// carve-outs (permissions.md:468-484: a `!` rule cancels an earlier `path` / `./path` match from the same list, but
/// not a whole blocked folder).
fn path_list_hit<'a>(rules: &[&'a Rule], kind: Kind, path: &str, ctx: &PathCtx) -> Option<&'a Rule> {
    let mut hit: Option<(&'a Rule, bool, bool)> = None; // (rule, whole folder, relative)
    for r in rules {
        let Some(spec) = r.spec.as_deref() else { continue };
        let Some(pat) = path_pat(spec, kind, &r.base, ctx) else { continue };
        let Some(through) = pat_matches(&pat, path, ctx.ci) else { continue };
        if pat.neg {
            if kind != Kind::Allow && hit.is_some_and(|(_, whole, rel)| rel && !whole) {
                hit = None;
            }
        } else if hit.is_none() {
            hit = Some((r, through || pat.dir_block, pat.relative));
        }
    }
    hit.map(|(r, _, _)| r)
}

/// The absolute path pattern (Git Bash form) a Read / Edit rule stands for, for the sandbox's path lists
/// (sandboxing.md:686-700); None for a `!` carve-out or a specifier that is not a path.
pub fn rule_path(spec: &str, kind: Kind, base: &str, ctx: &PathCtx) -> Option<String> {
    if spec.starts_with('!') || param_rule(spec).is_some() {
        return None;
    }
    let ctx = PathCtx { ci: false, ..ctx.clone() };
    let pat = path_pat(spec, kind, base, &ctx)?;
    Some(format!("/{}", pat.segs.join("/")))
}

/// True when `path` is `root` or inside it.
pub fn inside(path: &str, root: &str, ci: bool) -> bool {
    let (p, r) = (segs(path, ci), segs(root, ci));
    !r.is_empty() && p.len() >= r.len() && p[..r.len()] == r[..]
}

// ------------------------------------------------------------------ protected and critical paths

/// permission-modes.md:779-797 protected directories.
const PROTECTED_DIRS: [&str; 9] = [".git", ".vscode", ".idea", ".husky", ".cargo", ".devcontainer", ".yarn", ".mvn", ".claude"];
/// permission-modes.md:799-812 protected files.
const PROTECTED_FILES: [&str; 37] = [".gitconfig", ".gitmodules", ".bashrc", ".bash_profile", ".bash_login", ".bash_aliases",
    ".bash_logout", ".zshrc", ".zprofile", ".zshenv", ".zlogin", ".zlogout", ".profile", ".envrc", ".npmrc", ".yarnrc",
    ".yarnrc.yml", ".pnp.cjs", ".pnp.loader.mjs", ".pnpmfile.cjs", "bunfig.toml", ".bunfig.toml", ".bazelrc", ".bazelversion",
    ".bazeliskrc", ".pre-commit-config.yaml", "lefthook.yml", "lefthook.yaml", ".lefthook.yml", ".lefthook.yaml",
    "gradle-wrapper.properties", "maven-wrapper.properties", ".devcontainer.json", ".ripgreprc", "pyrightconfig.json",
    ".mcp.json", ".claude.json"];

/// A write to this path goes to a protected path (permission-modes.md:756-812). `.claude` keeps its listed exceptions:
/// `.claude/worktrees/`, plan files, and Markdown in auto-memory or agent-memory folders.
pub fn protected(path: &str) -> bool {
    let s = segs(path, true);
    let Some(last) = s.last() else { return false };
    if PROTECTED_FILES.contains(&last.as_str()) {
        return true;
    }
    for (i, x) in s.iter().enumerate() {
        if x == "git" && i > 0 && s[i - 1] == ".config" {
            return true;
        }
        if !PROTECTED_DIRS.contains(&x.as_str()) {
            continue;
        }
        if x == ".claude" {
            let rest = &s[i + 1..];
            let md = last.ends_with(".md");
            match rest.first().map(String::as_str) {
                Some("worktrees") | Some("plans") => continue,
                Some("agent-memory") if md => continue,
                Some("projects") if md && rest.iter().any(|r| r == "memory") => continue,
                _ => {}
            }
        }
        return true;
    }
    false
}

/// An `rm` / `rmdir` target no auto-approval covers (permission-modes.md:832-841): the root, a top-level folder, a drive
/// root or its top-level folder, the home folder, a working directory or a folder above one.
pub fn critical(path: &str, roots: &[String], ctx: &PathCtx) -> bool {
    let s = segs(path, ctx.ci);
    if s.len() <= 1 {
        return true;
    }
    if s.len() == 2 && s[0].len() == 1 && s[0].as_bytes()[0].is_ascii_alphabetic() {
        return true; // /c/Windows
    }
    if inside(&ctx.home, path, ctx.ci) {
        return true; // the home folder or a folder above it
    }
    roots.iter().chain(std::iter::once(&ctx.cwd)).any(|r| inside(r, path, ctx.ci))
}

// ------------------------------------------------------------------ shell commands

/// One subcommand: its words without redirections, and the files it redirects from / to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seg {
    pub words: Vec<String>,
    pub reads: Vec<String>,
    pub writes: Vec<String>,
    /// Leading `(` subshell openers trimmed from this segment.
    pub opens_subshell: usize,
    /// Trailing `)` subshell closers trimmed from this segment.
    pub closes_subshell: usize,
}

fn is_redir(w: &str) -> bool {
    !w.is_empty() && w.chars().all(|c| "<>&|".contains(c)) && w.contains(['<', '>'])
}

/// Words that open or close a group, subshell or control-flow body (permissions.md:242: rules see the commands inside).
const CONTROL: [&str; 14] = ["if", "then", "else", "elif", "fi", "do", "done", "while", "until", "!", "{", "}", "esac", "in"];

fn seg_of(words: &[String]) -> Seg {
    let mut s = Seg::default();
    let mut i = 0;
    while i < words.len() {
        let w = words[i].as_str();
        if is_redir(w) {
            let t = words.get(i + 1).cloned().unwrap_or_default();
            if s.words.last().is_some_and(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit())) {
                s.words.pop(); // the fd number of 2> file
            }
            // permissions.md:329: /dev/null, fd forms (2>&1, <&3) and here-docs / here-strings have no file behind them
            let fd = w.ends_with('&') || w.starts_with("<<");
            if !fd && t != "/dev/null" && !t.is_empty() {
                if w.contains('<') {
                    s.reads.push(t.clone());
                }
                if w.contains('>') {
                    s.writes.push(t);
                }
            }
            i += 2;
            continue;
        }
        s.words.push(w.to_string());
        i += 1;
    }
    while s.words.first().is_some_and(|w| CONTROL.contains(&w.as_str())) {
        s.words.remove(0);
    }
    if let Some(f) = s.words.first_mut() {
        let trimmed = f.trim_start_matches('(');
        s.opens_subshell = f.len() - trimmed.len();
        *f = trimmed.to_string();
    }
    if let Some(l) = s.words.last_mut() {
        if !l.contains('(') {
            let trimmed = l.trim_end_matches(')');
            s.closes_subshell = l.len() - trimmed.len();
            *l = trimmed.to_string();
        }
    }
    s.words.retain(|w| !w.is_empty() && w != ";;");
    s
}

/// The texts of `$(...)`, `<(...)`, `>(...)` and backtick command substitutions (permissions.md:242).
/// Quote- and escape-aware; returns `None` (fail-closed) on unclosed substitutions or quotes (SEC-6).
fn nested(raw: &str) -> Option<Vec<String>> {
    let c: Vec<char> = raw.chars().collect();
    let n = c.len();
    let mut out = vec![];
    let mut i = 0;
    let mut outer_q = '\0';
    while i < n {
        let ch = c[i];
        if outer_q == '\'' {
            if ch == '\'' {
                outer_q = '\0';
            }
            i += 1;
            continue;
        }
        if ch == '\\' {
            i += 2;
            continue;
        }
        if outer_q == '"' {
            if ch == '"' {
                outer_q = '\0';
                i += 1;
                continue;
            }
        } else if ch == '\'' || ch == '"' {
            outer_q = ch;
            i += 1;
            continue;
        }
        let is_sub = (ch == '$' && c.get(i + 1) == Some(&'('))
            || (outer_q == '\0' && (ch == '<' || ch == '>') && c.get(i + 1) == Some(&'('));
        if is_sub {
            let start = i + 2;
            let mut depth = 1usize;
            let mut j = start;
            let mut q = '\0';
            while j < n && depth > 0 {
                let cj = c[j];
                if q == '\'' {
                    if cj == '\'' {
                        q = '\0';
                    }
                    j += 1;
                    continue;
                }
                if cj == '\\' {
                    j += 2;
                    continue;
                }
                if q == '"' {
                    if cj == '"' {
                        q = '\0';
                    }
                    j += 1;
                    continue;
                }
                match cj {
                    '\'' | '"' => q = cj,
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if depth != 0 || q != '\0' {
                return None;
            }
            out.push(c[start..j].iter().collect());
            i = j + 1;
        } else if ch == '`' {
            let start = i + 1;
            let mut j = start;
            let mut found = false;
            while j < n {
                if c[j] == '\\' {
                    j += 2;
                    continue;
                }
                if c[j] == '`' {
                    found = true;
                    break;
                }
                j += 1;
            }
            if !found {
                return None;
            }
            out.push(c[start..j].iter().collect());
            i = j + 1;
        } else {
            i += 1;
        }
    }
    if outer_q != '\0' {
        return None;
    }
    Some(out)
}

const MAX_NEST_DEPTH: u32 = 8;

/// The subcommands of a command line, split on `&& || ; | |& &` and newlines (permissions.md:240), including the ones
/// inside command substitutions; None when the line cannot be parsed.
pub fn split_cmd(cmd: &str) -> Option<Vec<Seg>> {
    split_depth(cmd, 0)
}

fn split_depth(cmd: &str, depth: u32) -> Option<Vec<Seg>> {
    let raw = shell::strip_heredocs(cmd)?;
    let mut out = vec![];
    for words in shell::segments(&raw)? {
        for part in words.split(|w| w == "|&") {
            let s = seg_of(part);
            if !s.words.is_empty() || !s.reads.is_empty() || !s.writes.is_empty() {
                out.push(s);
            }
        }
    }
    let inners = nested(&raw)?;
    if !inners.is_empty() {
        if depth >= MAX_NEST_DEPTH {
            return None; // SEC-6: fail closed on depth overflow
        }
        for inner in inners {
            out.extend(split_depth(&inner, depth + 1)?);
        }
    }
    Some(out)
}

/// PowerShell-aware command splitter (P3-09): handles backtick escapes (`` r`m `` -> `rm`), preserves `\` in Windows
/// paths, splits on `; | && || \n`, and extracts `$(...)` / `@(...)` subexpressions. When `allow` is true, fails
/// closed (`None`) on any backtick escape or subexpression so obfuscated PowerShell is never auto-approved.
fn split_pwsh(cmd: &str, allow: bool) -> Option<Vec<Seg>> {
    if allow && (cmd.contains('`') || cmd.contains("$(") || cmd.contains("@(")) {
        return None;
    }
    split_pwsh_depth(cmd, 0)
}

fn split_pwsh_depth(cmd: &str, depth: u32) -> Option<Vec<Seg>> {
    let cs: Vec<char> = cmd.chars().collect();
    let n = cs.len();
    let mut segs: Vec<Vec<String>> = vec![vec![]];
    let mut cur = String::new();
    let mut inners: Vec<String> = vec![];
    let mut i = 0;
    let mut q = '\0';
    let mut quoted = false;
    let push_word = |cur: &mut String, quoted: &mut bool, segs: &mut Vec<Vec<String>>| {
        if !cur.is_empty() || *quoted {
            segs.last_mut().unwrap().push(std::mem::take(cur));
            *quoted = false;
        }
    };
    while i < n {
        let ch = cs[i];
        if q == '\'' {
            if ch == '\'' {
                if i + 1 < n && cs[i + 1] == '\'' {
                    cur.push('\'');
                    i += 2;
                    continue;
                }
                q = '\0';
            } else {
                cur.push(ch);
            }
            i += 1;
            continue;
        }
        if ch == '`' {
            // PowerShell backtick escape (outside single quotes)
            if i + 1 >= n {
                return None;
            }
            let nxt = cs[i + 1];
            match nxt {
                '\n' => { i += 2; continue; }
                '\r' if i + 2 < n && cs[i + 2] == '\n' => { i += 3; continue; }
                'n' if q == '"' => cur.push('\n'),
                'r' if q == '"' => cur.push('\r'),
                't' if q == '"' => cur.push('\t'),
                other => cur.push(other),
            }
            i += 2;
            continue;
        }
        if (ch == '$' || ch == '@') && i + 1 < n && cs[i + 1] == '(' {
            let start = i + 2;
            let mut pdepth = 1usize;
            let mut j = start;
            let mut iq = '\0';
            while j < n && pdepth > 0 {
                let cj = cs[j];
                if iq == '\'' {
                    if cj == '\'' {
                        if j + 1 < n && cs[j + 1] == '\'' { j += 2; continue; }
                        iq = '\0';
                    }
                    j += 1;
                    continue;
                }
                if cj == '`' {
                    j += 2;
                    continue;
                }
                if iq == '"' {
                    if cj == '"' { iq = '\0'; }
                    j += 1;
                    continue;
                }
                match cj {
                    '\'' | '"' => iq = cj,
                    '(' => pdepth += 1,
                    ')' => {
                        pdepth -= 1;
                        if pdepth == 0 { break; }
                    }
                    _ => {}
                }
                j += 1;
            }
            if pdepth != 0 || iq != '\0' {
                return None;
            }
            inners.push(cs[start..j].iter().collect());
            cur.extend(&cs[i..=j]);
            i = j + 1;
            continue;
        }
        if q == '"' {
            if ch == '"' {
                q = '\0';
            } else {
                cur.push(ch);
            }
            i += 1;
            continue;
        }
        match ch {
            '\'' | '"' => {
                q = ch;
                quoted = true;
                i += 1;
            }
            ' ' | '\t' => {
                push_word(&mut cur, &mut quoted, &mut segs);
                i += 1;
            }
            ';' | '\n' | '\r' => {
                push_word(&mut cur, &mut quoted, &mut segs);
                segs.push(vec![]);
                i += 1;
            }
            '|' => {
                push_word(&mut cur, &mut quoted, &mut segs);
                if i + 1 < n && cs[i + 1] == '|' {
                    i += 2;
                } else {
                    i += 1;
                }
                segs.push(vec![]);
            }
            '&' if i + 1 < n && cs[i + 1] == '&' => {
                push_word(&mut cur, &mut quoted, &mut segs);
                segs.push(vec![]);
                i += 2;
            }
            _ => {
                cur.push(ch);
                i += 1;
            }
        }
    }
    if q != '\0' {
        return None;
    }
    push_word(&mut cur, &mut quoted, &mut segs);
    let mut out: Vec<Seg> = segs.into_iter().filter(|w| !w.is_empty()).map(|w| seg_of(&w)).collect();
    if !inners.is_empty() {
        if depth >= MAX_NEST_DEPTH {
            return None;
        }
        for inner in inners {
            out.extend(split_pwsh_depth(&inner, depth + 1)?);
        }
    }
    Some(out)
}

/// Environment variables an allow rule matches past (permissions.md:252 names NODE_ENV; permission-modes.md:269 LANG=C
/// and NO_COLOR=1). The docs give no full list, so this one is kept to locale, colour and run-mode switches that cannot
/// change which program runs.
pub(crate) fn safe_env(name: &str) -> bool {
    name.starts_with("LC_")
        || ["LANG", "LANGUAGE", "TZ", "NO_COLOR", "FORCE_COLOR", "CLICOLOR", "CLICOLOR_FORCE", "TERM", "NODE_ENV", "CI",
            "PYTHONUNBUFFERED", "PYTHONDONTWRITEBYTECODE", "PYTHONIOENCODING", "PYTHONUTF8", "RUST_BACKTRACE", "RUST_LOG"]
            .contains(&name)
}

fn skip_opts(w: &mut Vec<String>, with_value: &[&str]) {
    while let Some(x) = w.first().cloned() {
        if x == "--" {
            w.remove(0);
            break;
        }
        if !x.starts_with('-') || x == "-" {
            break;
        }
        w.remove(0);
        if with_value.contains(&x.as_str()) && !w.is_empty() {
            w.remove(0);
        }
    }
}

/// The command a rule sees (permissions.md:248-254): leading `VAR=value` (for allow only the safe ones; ok = false
/// otherwise), the wrappers timeout, time, nice, nohup, stdbuf, command, builtin, noglob and bare xargs are taken off;
/// `command -v` and xargs with flags stay as written.
pub fn strip_wrappers(words: &[String], allow: bool) -> (Vec<String>, bool) {
    let mut w: Vec<String> = words.to_vec();
    let mut ok = true;
    loop {
        while w.first().is_some_and(|x| shell::is_assignment(x)) {
            if allow && !safe_env(w[0].split('=').next().unwrap_or("")) {
                ok = false;
            }
            w.remove(0);
        }
        let Some(first) = w.first().cloned() else { break };
        match first.as_str() {
            "timeout" => {
                w.remove(0);
                skip_opts(&mut w, &["-s", "-k", "--signal", "--kill-after"]);
                if !w.is_empty() {
                    w.remove(0); // the duration
                }
            }
            "time" | "command" if !(first == "command" && matches!(w.get(1).map(String::as_str), Some("-v" | "-V"))) => {
                w.remove(0);
                skip_opts(&mut w, &[]);
            }
            "nice" => {
                w.remove(0);
                skip_opts(&mut w, &["-n", "--adjustment"]);
            }
            "nohup" | "builtin" | "noglob" => {
                w.remove(0);
            }
            "stdbuf" => {
                w.remove(0);
                skip_opts(&mut w, &["-i", "-o", "-e", "--input", "--output", "--error"]);
            }
            "xargs" if w.get(1).is_some_and(|x| !x.starts_with('-')) => {
                w.remove(0);
            }
            _ => break,
        }
    }
    (w, ok)
}

/// permissions.md:258-265: exec wrappers and `find` actions that a wildcard rule cannot approve.
const FIND_ACTIONS: [&str; 11] = ["-exec", "-execdir", "-ok", "-okdir", "-delete", "-rm", "-fprint", "-fprint0", "-fprintf",
                                  "-fls", "-files0-from"];

fn exact_only(w: &[String]) -> bool {
    match w.first().map(String::as_str) {
        Some("watch" | "setsid" | "ionice" | "flock") => true,
        Some("find") => w.iter().any(|x| FIND_ACTIONS.contains(&x.as_str())),
        _ => false,
    }
}

fn has_glob(s: &str) -> bool {
    s.contains(['*', '?', '[', '$', '`', '{'])
}

/// Files a subcommand names that Read / Edit rules cover (permissions.md:324-331, 370-376): redirect targets, the
/// file arguments of cat, head, tail and sed (read; sed -i also writes) and tee (write). (path, is_write)
pub fn file_args(seg: &Seg) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = seg.reads.iter().map(|t| (t.clone(), false)).collect();
    out.extend(seg.writes.iter().map(|t| (t.clone(), true)));
    let (w, _) = strip_wrappers(&seg.words, false);
    let Some(prog) = w.first().map(String::as_str) else { return out };
    let args = &w[1..];
    let value_opts: &[&str] = match prog {
        "head" | "tail" => &["-n", "-c", "--lines", "--bytes"],
        "sed" => &["-e", "-f", "--expression", "--file", "-l"],
        _ => &[],
    };
    if !matches!(prog, "cat" | "head" | "tail" | "tee" | "sed") {
        return out;
    }
    let has_script = prog == "sed" && args.iter().any(|a| a == "-e" || a == "-f" || a.starts_with("--expression") || a.starts_with("--file"));
    let in_place = prog == "sed" && args.iter().any(|a| a.starts_with("-i") || a.starts_with("--in-place"));
    let mut script_seen = has_script || prog != "sed";
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with('-') && a != "-" {
            if value_opts.contains(&a.as_str()) {
                i += 1;
            }
            i += 1;
            continue;
        }
        if !script_seen {
            script_seen = true;
        } else if a != "-" {
            out.push((a.clone(), prog == "tee" || in_place));
            if in_place {
                out.push((a.clone(), false));
            }
        }
        i += 1;
    }
    out
}

/// Extract the directory argument of a `cd` segment, or `None` if bare/invalid/dynamic.
fn cd_dir(words: &[String]) -> Option<String> {
    let (w, _) = strip_wrappers(words, false);
    if w.first().map(String::as_str) != Some("cd") {
        return None;
    }
    let mut args = &w[1..];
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
    if args.len() == 1 { Some(args[0].clone()) } else { None }
}

/// Update `PathCtx` when a segment is `cd`; returns `Some(None)` if `cd` target is unknown/dynamic (P3-04).
fn step_cwd(seg: &Seg, cur: &PathCtx) -> Option<Option<PathCtx>> {
    let (w, _) = strip_wrappers(&seg.words, false);
    if w.first().map(String::as_str) != Some("cd") {
        return None;
    }
    let Some(target_s) = cd_dir(&seg.words) else {
        // bare `cd` goes to home; multiple args is invalid
        let rest_count = w.iter().skip(1).filter(|a| *a != "--" && !(a.len() > 1 && a.starts_with('-') && a[1..].chars().all(|c| "LPe@".contains(c)))).count();
        return Some(if rest_count == 0 && !cur.home.is_empty() {
            Some(PathCtx { cwd: cur.home.clone(), home: cur.home.clone(), ci: cur.ci })
        } else {
            None
        });
    };
    let target = target_s.as_str();
    if target == "-" || has_glob(target) {
        return Some(None);
    }
    let next = norm_path(target, cur);
    Some(Some(PathCtx { cwd: next, home: cur.home.clone(), ci: cur.ci }))
}

/// Files a command writes, for the protected-path check: redirect and tee targets plus the paths of mkdir, touch, rm,
/// rmdir, mv, cp and sed -i. Tracks `cd` prefixes across compound segments (P3-04).
pub fn write_targets(cmd: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cd_prefix: Option<String> = None;
    let join_cd = |p: String, prefix: &Option<String>| -> String {
        if let Some(dir) = prefix {
            let norm = p.replace('\\', "/");
            if !norm.starts_with('/') && !drive_form(&norm) && !norm.starts_with('~') {
                return format!("{}/{}", dir.trim_end_matches('/'), p);
            }
        }
        p
    };
    for seg in split_cmd(cmd).unwrap_or_default() {
        let (w, _) = strip_wrappers(&seg.words, false);
        if w.first().map(String::as_str) == Some("cd") {
            if let Some(d) = cd_dir(&seg.words) {
                cd_prefix = Some(join_cd(d.to_string(), &cd_prefix));
            }
            continue;
        }
        out.extend(file_args(&seg).into_iter().filter(|(_, wr)| *wr).map(|(p, _)| join_cd(p, &cd_prefix)));
        if matches!(w.first().map(String::as_str), Some("mkdir" | "touch" | "rm" | "rmdir" | "mv" | "cp")) {
            let mut i = 1;
            while i < w.len() {
                let a = &w[i];
                if let Some(t) = a.strip_prefix("--target-directory=") {
                    out.push(join_cd(t.to_string(), &cd_prefix));
                } else if a == "-t" || a == "--target-directory" {
                    if let Some(nxt) = w.get(i + 1) {
                        out.push(join_cd(nxt.clone(), &cd_prefix));
                        i += 1;
                    }
                } else if let Some(t) = a.strip_prefix("-t") {
                    if !t.is_empty() {
                        out.push(join_cd(t.to_string(), &cd_prefix));
                    }
                } else if !a.starts_with('-') {
                    out.push(join_cd(a.clone(), &cd_prefix));
                }
                i += 1;
            }
        }
    }
    out
}

fn quoted(words: &[String]) -> String {
    words.iter().map(|w| crate::sandbox::sh_quote(w)).collect::<Vec<_>>().join(" ")
}

fn shell_rules<'a>(rules: &'a Rules, kind: Kind, names: &[String]) -> Vec<&'a Rule> {
    rules.list(kind).iter().filter(|r| name_matches(&r.tool, names, kind)).collect()
}

fn shell_kind(rules: &Rules, kind: Kind, names: &[String], fam: Fam, args: &Map<String, Value>, ctx: &PathCtx,
              ro: &dyn Fn(&str) -> bool) -> Option<(String, bool)> {
    let cmd = match args.get("cmd").and_then(Value::as_str) {
        Some(c) if !c.is_empty() => c.to_string(),
        _ => args.get("command").and_then(Value::as_str).unwrap_or("").to_string(),
    };
    let ci = fam == Fam::Pwsh; // permissions.md:351 PowerShell matching is case-insensitive
    // P3-09: use PowerShell-aware splitter for Fam::Pwsh
    let parsed = if fam == Fam::Pwsh {
        split_pwsh(&cmd, kind == Kind::Allow)
    } else {
        split_cmd(&cmd)
    };
    let list = shell_rules(rules, kind, names);
    if kind != Kind::Allow {
        for r in &list {
            if r.bare_for(fam) {
                return Some((r.raw.clone(), true));
            }
            let spec = r.spec.as_deref().unwrap_or("");
            // permissions.md:131-153 parameter rules (deny / ask only); a trailing `:*` stays the legacy Bash prefix form
            if let Some((n, v)) = param_rule(spec) {
                if !primary(fam, "").contains(&n) && args.contains_key(n) && param_matches(n, v, args) {
                    return Some((r.raw.clone(), false));
                }
            }
            if cmd.trim().is_empty() {
                continue;
            }
            // permissions.md:242 deny / ask match any subcommand; :252 past any leading assignment
            let hit = match &parsed {
                None => bash_match(spec, cmd.trim(), ci),
                Some(segs) => segs.iter().any(|s| {
                    let (stripped, _) = strip_wrappers(&s.words, false);
                    let assigned: Vec<String> = s.words.iter().skip_while(|w| shell::is_assignment(w)).cloned().collect();
                    [stripped.join(" "), assigned.join(" ")].iter().any(|t| !t.is_empty() && bash_match(spec, t, ci))
                }),
            };
            if hit {
                return Some((r.raw.clone(), false));
            }
        }
        // Read / Edit rules on the files the command names (permissions.md:324-331, 370-376; a Read deny also covers
        // writes, :370). Track effective cwd across `cd` segments (P3-04).
        if fam == Fam::Shell {
            let mut cur_ctx = ctx.clone();
            for seg in parsed.iter().flatten() {
                if let Some(next_opt) = step_cwd(seg, &cur_ctx) {
                    if let Some(next) = next_opt {
                        cur_ctx = next;
                    }
                    continue;
                }
                for (t, write) in file_args(seg) {
                    if has_glob(&t) || t.starts_with('~') && t.len() > 1 && !t.starts_with("~/") {
                        continue;
                    }
                    let p = norm_path(&t, &cur_ctx);
                    let pr: Vec<&Rule> = rules.list(kind).iter().filter(|r| r.spec.is_some() && param_rule(r.spec.as_deref().unwrap_or("")).is_none()
                        && (if write { r.tool == "Edit" || (kind == Kind::Deny && r.tool == "Read") } else { r.tool == "Read" })).collect();
                    if let Some(r) = path_list_hit(&pr, kind, &p, ctx) {
                        return Some((r.raw.clone(), false));
                    }
                }
            }
        }
        return None;
    }
    // allow: a bare rule covers everything; otherwise every subcommand must match an allow rule or be read-only
    // (permissions.md:240); an unfinished `&&` / `||` is not split for allow rules (:244)
    if let Some(r) = list.iter().find(|r| r.bare_for(fam)) {
        return Some((r.raw.clone(), true));
    }
    let segs = parsed?;
    let t = cmd.trim_end();
    if segs.is_empty() || t.ends_with("&&") || t.ends_with("||") {
        return None;
    }
    let mut used: Vec<String> = vec![];
    for s in &segs {
        if s.writes.iter().any(|w| w != "/dev/null") {
            return None; // permissions.md:326 an allow rule covers the command, not its redirect target
        }
        let (stripped, ok) = strip_wrappers(&s.words, true);
        let text = stripped.join(" ");
        let exact = exact_only(&stripped);
        let m = if ok && !text.is_empty() {
            list.iter().find(|r| r.spec.as_deref().is_some_and(|sp| {
                if exact { !sp.contains('*') && (if ci { sp.eq_ignore_ascii_case(&text) } else { sp == text }) } else { bash_match(sp, &text, ci) }
            }))
        } else {
            None
        };
        match m {
            Some(r) => {
                if !used.contains(&r.raw) {
                    used.push(r.raw.clone());
                }
            }
            None if s.reads.is_empty() && !s.words.is_empty() && ro(&quoted(&s.words)) => {}
            None => return None,
        }
    }
    (!used.is_empty()).then(|| (used.join(", "), false))
}

/// The path a file tool call names, or for glob the folder its pattern starts in.
fn tool_path(tool: &str, args: &Map<String, Value>) -> Option<String> {
    let g = |k: &str| args.get(k).and_then(Value::as_str).map(str::to_string).filter(|s| !s.trim().is_empty());
    match tool {
        "glob" => {
            let p = g("pattern")?.replace('\\', "/");
            let parts: Vec<&str> = p.split('/').take_while(|x| !has_glob(x)).collect();
            let j = parts.join("/");
            Some(if parts.is_empty() { ".".into() } else if j.is_empty() { "/".into() } else { j })
        }
        "grep" => Some(g("path").unwrap_or_else(|| ".".into())),
        "NotebookEdit" => g("notebook_path").or_else(|| g("path")),
        _ => g("path").or_else(|| g("file_path")),
    }
}

/// The rule that decides this call, in Claude Code's order: deny, then ask, then allow, the first match in that order
/// winning whatever its specificity (permissions.md:56-58). `ro` says whether a shell subcommand is read-only (such
/// subcommands need no allow rule, permissions.md:240).
pub fn check(rules: &Rules, tool: &str, args: &Map<String, Value>, ctx: &PathCtx, ro: &dyn Fn(&str) -> bool) -> Option<Hit> {
    if rules.is_empty() {
        return None;
    }
    let (names, fam) = profile(tool);
    for kind in [Kind::Deny, Kind::Ask, Kind::Allow] {
        let found = match fam {
            Fam::Shell | Fam::Pwsh => shell_kind(rules, kind, &names, fam, args, ctx, ro),
            _ => other_kind(rules, kind, &names, fam, tool, args, ctx),
        };
        if let Some((rule, bare)) = found {
            return Some(Hit { kind, rule, bare });
        }
    }
    None
}

fn other_kind(rules: &Rules, kind: Kind, names: &[String], fam: Fam, tool: &str, args: &Map<String, Value>, ctx: &PathCtx)
              -> Option<(String, bool)> {
    let mut path_rules: Vec<&Rule> = vec![];
    for r in rules.list(kind) {
        // permissions.md:370: a Read deny rule also blocks Edit and Write on the path (not NotebookEdit)
        let read_deny_on_edit = kind == Kind::Deny && fam == Fam::EditPath && r.tool == "Read";
        if !read_deny_on_edit && !name_matches(&r.tool, names, kind) {
            continue;
        }
        if r.bare_for(fam) && !read_deny_on_edit {
            return Some((r.raw.clone(), true));
        }
        let Some(spec) = r.spec.as_deref() else { continue };
        if kind != Kind::Allow {
            if let Some((n, v)) = param_rule(spec) {
                let domain = fam == Fam::Fetch && n == "domain";
                if !domain && !primary(fam, tool).contains(&n) {
                    if param_matches(n, v, args) {
                        return Some((r.raw.clone(), false));
                    }
                    continue;
                }
            }
        }
        match fam {
            Fam::Fetch => {
                if let (Some(d), Some(h)) = (spec.strip_prefix("domain:"), args.get("url").and_then(Value::as_str).and_then(host_of)) {
                    if domain_matches(d, &h) {
                        return Some((r.raw.clone(), false));
                    }
                }
            }
            // permissions.md:619-625 Agent(Name) names the subagent type
            Fam::Agent => {
                let k = args.get("kind").or_else(|| args.get("subagent_type")).and_then(Value::as_str).unwrap_or("");
                if !spec.contains(':') && spec.eq_ignore_ascii_case(k) {
                    return Some((r.raw.clone(), false));
                }
            }
            // permissions.md:380 only Read(path) and Edit(path) rules match paths
            Fam::ReadPath if r.tool == "Read" => path_rules.push(r),
            Fam::EditPath | Fam::NotebookPath if r.tool == "Edit" || read_deny_on_edit => path_rules.push(r),
            _ => {} // permissions.md:603 an MCP allow rule with a specifier matches nothing
        }
    }
    let p = norm_path(&tool_path(tool, args)?, ctx);
    path_list_hit(&path_rules, kind, &p, ctx).map(|r| (r.raw.clone(), false))
}

/// A bare deny rule (`Bash`, `Bash(*)`, a tool-name glob) takes the tool out of the model's list (permissions.md:60,
/// 105, 214).
pub fn tool_removed(rules: &Rules, tool: &str) -> bool {
    let (names, fam) = profile(tool);
    rules.deny.iter().any(|r| r.bare_for(fam) && name_matches(&r.tool, &names, Kind::Deny))
}

/// Boolean flag allowlist for `accept_edits_bash` (P3-03): rejects unknown or value-bearing flags like `-t` /
/// `--target-directory=` that could carry an unvalidated destination path.
fn allowed_edit_flag(prog: &str, flag: &str) -> bool {
    if flag.starts_with("--") {
        return match prog {
            "mkdir" | "rmdir" => matches!(flag, "--parents" | "--verbose"),
            "rm" => matches!(flag, "--recursive" | "--force" | "--verbose" | "--dir" | "--interactive"),
            "mv" => matches!(flag, "--force" | "--no-clobber" | "--verbose" | "--update"),
            "cp" => matches!(flag, "--recursive" | "--force" | "--verbose" | "--no-clobber" | "--archive" | "--update" | "--preserve"),
            _ => false,
        };
    }
    if flag.len() <= 1 || !flag.starts_with('-') {
        return false;
    }
    let short = &flag[1..];
    match prog {
        "mkdir" | "rmdir" => short.chars().all(|c| matches!(c, 'p' | 'v')),
        "rm" => short.chars().all(|c| matches!(c, 'r' | 'R' | 'f' | 'v' | 'd' | 'i')),
        "mv" => short.chars().all(|c| matches!(c, 'f' | 'n' | 'v' | 'i' | 'u')),
        "cp" => short.chars().all(|c| matches!(c, 'r' | 'R' | 'f' | 'p' | 'v' | 'n' | 'a' | 'i' | 'u')),
        _ => false,
    }
}

/// acceptEdits for a shell command (permission-modes.md:269-281): every subcommand is read-only or one of mkdir,
/// touch, rm, rmdir, mv, cp on paths inside the working directories (`roots`), none protected; touch only with
/// plain paths and no prefix; rm / rmdir never on a critical path; redirect targets inside the roots.
/// GNU `sed` is excluded (SEC-7); `cd` updates tracked CWD and rejects protected/outside dirs (P3-04);
/// `cp`/`mv` flags are strictly allowlisted (P3-03).
pub fn accept_edits_bash(cmd: &str, roots: &[String], ctx: &PathCtx, ro: &dyn Fn(&str) -> bool) -> bool {
    if cmd.contains("$(") || cmd.contains('`') {
        return false;
    }
    let Some(segs) = split_cmd(cmd) else { return false };
    let in_roots = |p: &str| roots.iter().any(|r| inside(p, r, ctx.ci));
    let mut cur_ctx = ctx.clone();
    let mut any = false;
    for s in &segs {
        if let Some(next_opt) = step_cwd(s, &cur_ctx) {
            let Some(next) = next_opt else { return false };
            if !in_roots(&next.cwd) || protected(&next.cwd) {
                return false;
            }
            cur_ctx = next;
            continue;
        }
        for t in &s.writes {
            if has_glob(t) || t.starts_with('~') {
                return false;
            }
            let p = norm_path(t, &cur_ctx);
            if !in_roots(&p) || protected(&p) {
                return false;
            }
            any = true;
        }
        for t in &s.reads {
            if has_glob(t) || !in_roots(&norm_path(t, &cur_ctx)) {
                return false;
            }
        }
        if s.words.is_empty() {
            continue;
        }
        let (st, ok) = strip_wrappers(&s.words, true);
        let prog = st.first().map(String::as_str).unwrap_or("");
        if !matches!(prog, "mkdir" | "touch" | "rm" | "rmdir" | "mv" | "cp") {
            if ro(&quoted(&s.words)) {
                continue;
            }
            return false;
        }
        if !ok || (prog == "touch" && (st.len() != s.words.len() || st[1..].iter().any(|a| a.starts_with('-') || has_glob(a)))) {
            return false;
        }
        let args = &st[1..];
        let mut after_dd = false;
        for a in args {
            if !after_dd && a == "--" {
                after_dd = true;
                continue;
            }
            if !after_dd && a.starts_with('-') && a != "-" {
                if !allowed_edit_flag(prog, a) {
                    return false;
                }
                continue;
            }
            if has_glob(a) || a.starts_with('~') {
                return false;
            }
            let p = norm_path(a, &cur_ctx);
            if !in_roots(&p) || protected(&p) {
                return false;
            }
            if matches!(prog, "rm" | "rmdir") && critical(&p, roots, ctx) {
                return false;
            }
        }
        any = true;
    }
    any
}

/// P1 2026-11-28: the first `rm` / `rmdir` target of a command that is a recognised critical-path removal, if any
/// (permissions.md / permission-modes.md "critical paths", ledger CC2-20-128, CC2-20-131, CC2-20-132, CC2-20-134).
/// Looks inside command substitutions (split_cmd) and inline `sh` / `bash` / `zsh -c` scripts; flags a critical path
/// (critical()), a glob or trailing slash right under an unguarded variable (`"$DIR"/*`, `"$1"/*`: an empty variable
/// makes it the root), and a recursive removal whose target is only a command substitution (`rm -rf "$(pwd)"`).
/// A `${DIR:?}` guard clears the variable forms (CC2-20-136). The check can miss commands (CC2-20-128).
pub fn critical_rm_target(cmd: &str, roots: &[String], ctx: &PathCtx) -> Option<String> {
    critical_rm_depth(cmd, roots, ctx, ctx, 0)
}

fn critical_rm_depth(cmd: &str, roots: &[String], orig_ctx: &PathCtx, start_ctx: &PathCtx, depth: u32) -> Option<String> {
    let raw = shell::strip_heredocs(cmd)?;
    let mut segs = vec![];
    for words in shell::segments(&raw)? {
        for part in words.split(|w| w == "|&") {
            let s = seg_of(part);
            if !s.words.is_empty() || !s.reads.is_empty() || !s.writes.is_empty() || s.opens_subshell > 0 || s.closes_subshell > 0 {
                segs.push(s);
            }
        }
    }
    let mut cur_ctx = start_ctx.clone();
    let mut cwd_stack: Vec<PathCtx> = vec![];
    for s in &segs {
        for _ in 0..s.opens_subshell {
            cwd_stack.push(cur_ctx.clone());
        }
        if let Some(next_opt) = step_cwd(s, &cur_ctx) {
            cur_ctx = next_opt.unwrap_or_else(|| orig_ctx.clone());
        } else {
            let (w, _) = strip_wrappers(&s.words, false);
            if let Some(prog) = w.first().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()) {
                if matches!(prog.as_str(), "sh" | "bash" | "zsh" | "dash") && depth < 3 {
                    if let Some(i) = w.iter().position(|a| a == "-c" || (a.starts_with('-') && !a.starts_with("--") && a.ends_with('c'))) {
                        if let Some(script) = w.get(i + 1) {
                            if let Some(t) = critical_rm_depth(script, roots, orig_ctx, &cur_ctx, depth + 1) {
                                return Some(t);
                            }
                        }
                    }
                } else if matches!(prog.as_str(), "rm" | "rmdir") {
                    let mut recursive = prog == "rmdir";
                    let mut opts = true;
                    for a in &w[1..] {
                        if opts && a == "--" {
                            opts = false;
                            continue;
                        }
                        if opts && a.starts_with('-') && a.len() > 1 {
                            recursive |= a == "--recursive" || (!a.starts_with("--") && a.contains(['r', 'R']));
                            continue;
                        }
                        if let Some(t) = critical_rm_arg(a, recursive, roots, orig_ctx, &cur_ctx) {
                            return Some(t);
                        }
                    }
                }
            }
        }
        for _ in 0..s.closes_subshell {
            if let Some(saved) = cwd_stack.pop() {
                cur_ctx = saved;
            }
        }
    }
    let inners = nested(&raw)?;
    if !inners.is_empty() && depth < MAX_NEST_DEPTH {
        for inner in inners {
            if let Some(t) = critical_rm_depth(&inner, roots, orig_ctx, &cur_ctx, depth + 1) {
                return Some(t);
            }
            if cur_ctx.cwd != orig_ctx.cwd {
                if let Some(t) = critical_rm_depth(&inner, roots, orig_ctx, orig_ctx, depth + 1) {
                    return Some(t);
                }
            }
        }
    }
    None
}

fn critical_rm_arg(a: &str, recursive: bool, roots: &[String], orig_ctx: &PathCtx, cur_ctx: &PathCtx) -> Option<String> {
    let t = a.trim();
    if t.is_empty() {
        return None;
    }
    // only backslashes: Git Bash reads it as the drive root (CC2-20-132)
    if t.chars().all(|c| c == '\\') {
        return Some(a.to_string());
    }
    // a recursive removal of only command-substitution output (CC2-20-132)
    let sub_only = (t.starts_with("$(") && t.ends_with(')')) || (t.len() > 1 && t.starts_with('`') && t.ends_with('`'));
    if recursive && sub_only {
        return Some(a.to_string());
    }
    if let Some(after_dollar) = t.strip_prefix('$') {
        // ${NAME:?} fails when the variable is empty or unset, so the path cannot become the root (CC2-20-136)
        if t.starts_with("${") && t.split('}').next().is_some_and(|v| v.contains(":?")) {
            return None;
        }
        let name_end = if t.starts_with("${") { t.find('}').map(|i| i + 1) } else {
            Some(1 + after_dollar.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(after_dollar.len()))
        };
        if let Some(e) = name_end {
            let rest = &t[e..];
            // "$DIR"/*, "$DIR"/, "$1"/* (CC2-20-132)
            if rest == "/" || rest.starts_with("/*") || rest == "/." {
                return Some(a.to_string());
            }
        }
        return None;
    }
    // `<dir>/*` removes what the folder holds, so the folder is the target; other globs and expansions are not judged
    let base = match t.strip_suffix("/*") {
        Some(b) => b,
        None => t.strip_suffix('/').unwrap_or(t),
    };
    if has_glob(base) {
        return None;
    }
    // the root, top-level and drive folders, home and the working directory or a folder above them (CC2-20-131);
    // `roots` (this chat's own scratchpad) are not critical, so cleaning them keeps working
    let _ = roots;
    let p = norm_path(if base.is_empty() { "/" } else { base }, cur_ctx);
    critical(&p, &[], orig_ctx).then(|| a.to_string())
}

/// A session "always allow" key as a Claude Code rule (permissions.md:194, 210: the dialog saves `Bash(npm run *)`;
/// :558 `WebFetch(domain:h)`); None for keys with no rule form.
pub fn rule_for_key(key: &str) -> Option<String> {
    if let Some(c) = key.strip_prefix("bash:") {
        return Some(format!("Bash({c} *)"));
    }
    if let Some(h) = key.strip_prefix("web:") {
        return Some(format!("WebFetch(domain:{h})"));
    }
    (key == "edit").then(|| "Edit".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ctx() -> PathCtx {
        PathCtx { cwd: "/d/proj".into(), home: "/c/users/me".into(), ci: true }
    }

    fn rules(allow: &[&str], ask: &[&str], deny: &[&str]) -> Rules {
        let s = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        Rules::from_lists(&s(allow), &s(ask), &s(deny), "/d/cfg")
    }

    fn a(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    fn no_ro(_: &str) -> bool {
        false
    }

    fn bash(r: &Rules, cmd: &str) -> Option<Kind> {
        check(r, "bash", &a(json!({"cmd": cmd})), &ctx(), &no_ro).map(|h| h.kind)
    }

    #[test]
    fn rule_order_deny_then_ask_then_allow() {
        // permissions.md:56-58: a broad deny beats a narrower allow; an ask beats an allow
        let r = rules(&["Bash(aws s3 ls)", "Bash(git push *)"], &["Bash(git *)"], &["Bash(aws *)"]);
        assert_eq!(bash(&r, "aws s3 ls"), Some(Kind::Deny));
        assert_eq!(bash(&r, "git push origin"), Some(Kind::Ask));
        assert_eq!(bash(&rules(&["Bash(npm run *)"], &[], &[]), "npm run build"), Some(Kind::Allow));
        assert_eq!(bash(&r, "ls"), None);
        let h = check(&r, "bash", &a(json!({"cmd": "aws ec2 x"})), &ctx(), &no_ro).unwrap();
        assert_eq!(h.rule, "Bash(aws *)");
    }

    #[test]
    fn bash_wildcards_follow_the_doc_table() {
        // permissions.md:191-210
        let cases: [(&str, &[&str], &[&str]); 8] = [
            ("npm run build", &["npm run build"], &["npm run build --watch"]),
            ("npm run *", &["npm run build", "npm run test --watch", "npm run"], &["npm install"]),
            ("git log * main", &["git log --oneline main", "git log -5 main"], &["git log main", "git push origin main"]),
            ("git * main", &["git merge main", "git push origin main"], &["git log"]),
            ("* --version", &["node --version"], &["node -v"]),
            ("ls *", &["ls -la", "ls"], &["lsof"]),
            ("ls*", &["ls -la", "lsof"], &[]),
            ("* --help *", &["npm --help x"], &["npm --help"]),
        ];
        for (spec, yes, no) in cases {
            for t in yes {
                assert!(bash_match(spec, t, false), "{spec} should match {t}");
            }
            for t in no {
                assert!(!bash_match(spec, t, false), "{spec} should not match {t}");
            }
        }
        assert!(bash_match("ls:*", "ls", false) && bash_match("ls:*", "ls -la", false) && !bash_match("ls:*", "lsof", false));
        assert!(!bash_match("git:* push", "git push", false)); // :210 `:*` only at the end
    }

    #[test]
    fn compound_commands() {
        // permissions.md:240-244
        let r = rules(&["Bash(safe-cmd *)", "Bash(npm *)"], &["Bash(git clean *)"], &["Bash(rm *)"]);
        assert_eq!(bash(&r, "safe-cmd x && other-cmd"), None);
        assert_eq!(bash(&r, "safe-cmd x && npm test"), Some(Kind::Allow));
        assert_eq!(bash(&r, "safe-cmd x |& npm test"), Some(Kind::Allow));
        assert_eq!(bash(&r, "npm test &&"), None);
        assert_eq!(bash(&r, "cd /tmp && git clean -f"), Some(Kind::Ask));
        assert_eq!(bash(&r, "echo \"$(git clean -f)\""), Some(Kind::Ask));
        assert_eq!(bash(&r, "for f in a b; do rm $f; done"), Some(Kind::Deny));
        assert_eq!(bash(&r, "(cd x && rm y)"), Some(Kind::Deny));
        assert_eq!(bash(&r, "ls\nrm -f z"), Some(Kind::Deny));
        // read-only subcommands need no rule; a write redirect is not covered by an allow rule
        let ro = |c: &str| c.starts_with("ls");
        assert_eq!(check(&r, "bash", &a(json!({"cmd": "ls && npm test"})), &ctx(), &ro).map(|h| h.kind), Some(Kind::Allow));
        assert_eq!(bash(&r, "npm test > out.txt"), None);
        assert_eq!(bash(&r, "npm test 2>&1 >/dev/null"), Some(Kind::Allow));
    }

    #[test]
    fn wrappers_and_env_prefixes() {
        // permissions.md:250-265
        let r = rules(&["Bash(npm test *)", "Bash(grep *)", "Bash(watch *)", "Bash(find *)", "Bash(find build -type f -delete)"],
                      &[], &["Bash(rm *)"]);
        for c in ["timeout 30 npm test", "nice -n 5 npm test", "nohup npm test", "NODE_ENV=test npm test", "xargs grep pat",
                  "stdbuf -o0 npm test", "command npm test", "time npm test", "noglob npm test"] {
            assert_eq!(bash(&r, c), Some(Kind::Allow), "{c}");
        }
        for c in ["FOO=bar npm test", "xargs -n1 grep pat", "watch ls", "find . -name x -delete", "command -v npm"] {
            assert_eq!(bash(&r, c), None, "{c}");
        }
        assert_eq!(bash(&r, "find build -type f -delete"), Some(Kind::Allow)); // exact rule (:265)
        assert_eq!(bash(&r, "FOO=bar rm -rf tmp/"), Some(Kind::Deny)); // deny matches past any assignment (:252)
        assert_eq!(bash(&r, "timeout 5 rm x"), Some(Kind::Deny));
        assert_eq!(bash(&r, "/bin/rm -rf build"), None); // :276 not matched by path
    }

    #[test]
    fn bare_and_param_rules() {
        let r = rules(&[], &[], &["Bash"]);
        assert!(tool_removed(&r, "bash") && tool_removed(&r, "Monitor") && !tool_removed(&r, "read"));
        assert!(tool_removed(&rules(&[], &[], &["Bash(*)"]), "bash")); // :105
        assert!(tool_removed(&rules(&[], &[], &["mcp__*"]), "mcp__gh__get_issue")); // :214-224
        assert!(!tool_removed(&rules(&[], &[], &["WebFetch(domain:*)"]), "web_fetch")); // :575 keeps the tool
        assert!(!tool_removed(&rules(&[], &[], &["Read(./.env)"]), "read"));
        // :131-153 param rules for deny / ask; the primary field cannot be named
        let r = rules(&["Bash(run_in_background:true)"], &["Bash(run_in_background:true)"], &["Bash(command:rm *)", "Agent(effort:high)"]);
        let bg = a(json!({"cmd": "npm start", "run_in_background": true}));
        assert_eq!(check(&r, "bash", &bg, &ctx(), &no_ro).map(|h| h.kind), Some(Kind::Ask));
        assert_eq!(bash(&r, "rm -rf x"), None);
        let ag = a(json!({"kind": "research", "task": "x", "effort": "high"}));
        assert_eq!(check(&r, "run_subagent", &ag, &ctx(), &no_ro).map(|h| h.kind), Some(Kind::Deny));
        let r = rules(&[], &[], &["Agent(research)"]);
        assert_eq!(check(&r, "run_subagent", &a(json!({"kind": "Research"})), &ctx(), &no_ro).map(|h| h.kind), Some(Kind::Deny));
        // MCP: a server rule covers its tools; allow globs need a literal server
        let r = rules(&["mcp__gh__get_*", "mcp__*"], &[], &[]);
        assert_eq!(check(&r, "mcp__gh__get_issue", &Map::new(), &ctx(), &no_ro).map(|h| h.rule), Some("mcp__gh__get_*".into()));
        assert_eq!(check(&r, "mcp__other__x", &Map::new(), &ctx(), &no_ro), None);
        assert!(check(&rules(&[], &["mcp__gh"], &[]), "mcp__gh__x", &Map::new(), &ctx(), &no_ro).is_some());
    }

    #[test]
    fn paths_on_windows() {
        let c = ctx();
        assert_eq!(norm_path(r"C:\Users\Me\x.txt", &c), "/c/Users/Me/x.txt");
        assert_eq!(norm_path("/mnt/d/proj/a", &c), "/d/proj/a");
        assert_eq!(norm_path("/work/a/../b", &c), "/d/proj/b");
        assert_eq!(norm_path("~/.ssh/id", &c), "/c/users/me/.ssh/id");
        assert_eq!(norm_path("src/x.rs", &c), "/d/proj/src/x.rs");
        let rd = |r: &Rules, p: &str| check(r, "read", &a(json!({"path": p})), &c, &no_ro).map(|h| h.kind);
        // :391-396 the four anchors; :420 C:\ -> /c/
        assert_eq!(rd(&rules(&[], &[], &["Read(//c/Secrets/**)"]), r"C:\secrets\a.txt"), Some(Kind::Deny));
        assert_eq!(rd(&rules(&[], &[], &["Read(//C:/Secrets/**)"]), "/mnt/c/secrets/a.txt"), Some(Kind::Deny));
        assert_eq!(rd(&rules(&[], &[], &["Read(~/.ssh)"]), r"C:\Users\me\.ssh\id_rsa"), Some(Kind::Deny));
        assert_eq!(rd(&rules(&[], &[], &["Read(/conf/**)"]), "/d/cfg/conf/a"), Some(Kind::Deny)); // config file's folder
        assert_eq!(rd(&rules(&[], &[], &["Read(/conf/**)"]), "/d/proj/conf/a"), None);
        assert_eq!(rd(&rules(&[], &[], &["Read(//**/.env)"]), "/e/x/.env"), Some(Kind::Deny));
        // :431-436 a bare name at any depth; ./x only in cwd
        assert_eq!(rd(&rules(&[], &[], &["Read(.env)"]), "a/b/.env"), Some(Kind::Deny));
        assert_eq!(rd(&rules(&[], &[], &["Read(.env)"]), "/d/other/.env"), None);
        assert_eq!(rd(&rules(&[], &[], &["Read(./.env)"]), "a/.env"), None);
        assert_eq!(rd(&rules(&[], &[], &["Read(./.env)"]), ".env"), Some(Kind::Deny));
        assert_eq!(rd(&rules(&[], &[], &["Read(*.env)"]), "x/prod.env"), Some(Kind::Deny));
        // :438-462 src/** depth by rule type
        let ed = |r: &Rules, p: &str| check(r, "edit", &a(json!({"path": p})), &c, &no_ro).map(|h| h.kind);
        assert_eq!(ed(&rules(&["Edit(src/**)"], &[], &[]), "src/app.ts"), Some(Kind::Allow));
        assert_eq!(ed(&rules(&["Edit(src/**)"], &[], &[]), "vendor/pkg/src/lib.js"), None);
        assert_eq!(ed(&rules(&[], &[], &["Edit(src/**)"]), "vendor/pkg/src/lib.js"), Some(Kind::Deny));
        assert_eq!(ed(&rules(&[], &[], &["Edit(/src/**)"]), "/d/cfg/src/app.ts"), Some(Kind::Deny));
        assert_eq!(ed(&rules(&["Edit(**/src/**)"], &[], &[]), "vendor/pkg/src/lib.js"), Some(Kind::Allow));
        // :477-484 negation carves from earlier relative rules, not from a blocked folder
        assert_eq!(rd(&rules(&[], &[], &["Read(*.env)", "Read(!sample.env)"]), "sample.env"), None);
        assert_eq!(rd(&rules(&[], &[], &["Read(*.env)", "Read(!sample.env)"]), "prod.env"), Some(Kind::Deny));
        assert_eq!(rd(&rules(&[], &[], &["Read(secrets/**)", "Read(!secrets/public/**)"]), "secrets/public/a"), Some(Kind::Deny));
        // grep / glob use Read rules; Write / Grep path rules match nothing (:380)
        assert!(check(&rules(&[], &[], &["Read(secrets/**)"]), "grep", &a(json!({"pattern": "x", "path": "secrets"})), &c, &no_ro).is_some());
        assert!(check(&rules(&[], &[], &["Read(secrets/**)"]), "glob", &a(json!({"pattern": "secrets/*.txt"})), &c, &no_ro).is_some());
        assert!(check(&rules(&[], &[], &["Grep(docs/**)"]), "grep", &a(json!({"pattern": "x", "path": "docs"})), &c, &no_ro).is_none());
        assert!(check(&rules(&[], &[], &["Write(docs/**)"]), "write", &a(json!({"path": "docs/a"})), &c, &no_ro).is_none());
    }

    #[test]
    fn read_deny_blocks_edit_and_write_but_not_notebooks() {
        // permissions.md:370
        let r = rules(&["Edit"], &[], &["Read(./.env)"]);
        let c = ctx();
        assert_eq!(check(&r, "write", &a(json!({"path": ".env"})), &c, &no_ro).map(|h| h.kind), Some(Kind::Deny));
        assert_eq!(check(&r, "edit", &a(json!({"path": "/work/.env"})), &c, &no_ro).map(|h| h.kind), Some(Kind::Deny));
        assert_eq!(check(&r, "NotebookEdit", &a(json!({"notebook_path": ".env"})), &c, &no_ro).map(|h| h.kind), Some(Kind::Allow));
        assert_eq!(check(&r, "write", &a(json!({"path": "a.txt"})), &c, &no_ro).map(|h| h.kind), Some(Kind::Allow));
    }

    #[test]
    fn file_rules_reach_bash_file_commands_and_redirects() {
        // permissions.md:324-331, 370-376
        let r = rules(&[], &["Edit(logs/**)"], &["Read(./.env)", "Edit(./locked.txt)"]);
        assert_eq!(bash(&r, "cat .env"), Some(Kind::Deny));
        assert_eq!(bash(&r, "head -n 5 .env | wc -l"), Some(Kind::Deny));
        assert_eq!(bash(&r, "sed -n 1p .env"), Some(Kind::Deny));
        assert_eq!(bash(&r, "wc -l < .env"), Some(Kind::Deny));
        assert_eq!(bash(&r, "echo x > locked.txt"), Some(Kind::Deny));
        assert_eq!(bash(&r, "echo x >> .env"), Some(Kind::Deny)); // Read deny covers writes
        assert_eq!(bash(&r, "make | tee locked.txt"), Some(Kind::Deny));
        assert_eq!(bash(&r, "make 2> logs/err.txt"), Some(Kind::Ask));
        assert_eq!(bash(&r, "echo hi 2>&1 > /dev/null"), None);
        assert_eq!(bash(&r, "grep -r pattern ."), None); // :376 names no file
        assert_eq!(bash(&r, "cat <<'EOF'\n.env\nEOF"), None);
    }

    #[test]
    fn webfetch_domains() {
        // permissions.md:556-562
        assert!(domain_matches("example.com", "Example.COM."));
        assert!(!domain_matches("example.com", "api.example.com"));
        assert!(domain_matches("*.example.com", "a.b.example.com") && !domain_matches("*.example.com", "example.com"));
        assert!(domain_matches("example.*", "example.org") && !domain_matches("example.*", "example.evil.com"));
        assert!(domain_matches("*", "anything.io"));
        assert_eq!(host_of("https://user@API.Example.com:8443/x?y").as_deref(), Some("api.example.com"));
        let r = rules(&["WebFetch(domain:docs.rs)"], &[], &["WebFetch(domain:*.evil.com)"]);
        let f = |u: &str| check(&r, "web_fetch", &a(json!({"url": u, "prompt": "p"})), &ctx(), &no_ro).map(|h| h.kind);
        assert_eq!(f("https://docs.rs/serde"), Some(Kind::Allow));
        assert_eq!(f("https://x.evil.com/"), Some(Kind::Deny));
        assert_eq!(f("https://evil.com/"), None);
    }

    #[test]
    fn protected_and_critical_paths() {
        // permission-modes.md:756-812
        for p in ["/d/proj/.git/config", "/d/proj/.vscode/settings.json", "/c/users/me/.bashrc", "/d/proj/.mcp.json",
                  "/c/users/me/.config/git/config", "/d/proj/.claude/settings.json", "/d/proj/.npmrc", "/d/proj/.git"] {
            assert!(protected(p), "{p}");
        }
        for p in ["/d/proj/src/main.rs", "/d/proj/.gitignore", "/d/proj/.claude/worktrees/x/a.rs",
                  "/c/users/me/.claude/projects/p/memory/notes.md", "/d/proj/.github/workflows/ci.yml"] {
            assert!(!protected(p), "{p}");
        }
        // permission-modes.md:832-841
        let c = ctx();
        let roots = vec!["/d/proj".to_string()];
        for p in ["/", "/usr", "/c", "/c/Windows", "/c/users/me", "/d/proj", "/d"] {
            assert!(critical(p, &roots, &c), "{p}");
        }
        assert!(!critical("/d/proj/build", &roots, &c));
    }

    /// P1 2026-11-28: CC2-20-131/132/134/136 critical-path removals
    #[test]
    fn critical_rm_targets() {
        let c = ctx();
        let roots = vec!["/d/proj".to_string()];
        let t = |cmd: &str| critical_rm_target(cmd, &roots, &c);
        for cmd in ["rm -rf /", "rm -rf ~", "rm -rf /usr", "rm -r C:/Windows", "rmdir /d/proj", "rm -rf .", "rm -rf /work",
                    "rm -rf /d/proj/*", "cd x && rm -rf \"$DIR\"/*", "rm -rf \"$1\"/", "rm -rf \"$(pwd)\"",
                    "bash -c 'rm -rf ~/'", "echo $(rm -rf /)", "timeout 5 rm -rf ~", "rm -rf -- /c"] {
            assert!(t(cmd).is_some(), "{cmd}");
        }
        for cmd in ["rm -rf build", "rm -rf /d/proj/build/*", "rm -f a.txt", "rm -rf \"${DIR:?}\"/*", "rm -rf *.tmp",
                    "rm -rf /tmp/x", "ls /", "rm -f \"$(pwd)\"", "sh -c 'rm -rf \"$1\"' _ x"] {
            assert!(t(cmd).is_none(), "{cmd}");
        }
        // Container-style top-level workdir (/work): cd into a subdir then removing a file in /work via ../ is safe,
        // while removing the workdir itself (..), escaping a subshell, or cd / && rm -rf etc must stay blocked.
        let work_ctx = PathCtx { cwd: "/work".into(), home: "/root".into(), ci: false };
        let tw = |cmd: &str| critical_rm_target(cmd, &["/work".into()], &work_ctx);
        for ok in [
            "cd unpacked && rm -f ../edited.pptx && zip -Xr ../edited.pptx .",
            "(cd unpacked && rm -f ../out.docx && zip -Xr ../out.docx .)",
            "( cd /work/unpacked && rm -f ../out.docx )",
            "cd /work/sub/deep && rm -f ../../edited.xlsx",
        ] {
            assert!(tw(ok).is_none(), "expected safe: {ok}");
        }
        for bad in [
            "cd unpacked && rm -rf ..",
            "(cd unpacked && rm -f ../out.docx) && rm -rf .",
            "cd / && rm -rf etc",
            "cd ~ && rm -rf .",
            "rm -f ../outside",
            "echo \"$(cd unpacked && true)\" && rm -rf .",
            "cd unpacked && bash -c 'rm -rf ..'",
        ] {
            assert!(tw(bad).is_some(), "expected blocked: {bad}");
        }
    }

    #[test]
    fn accept_edits_commands() {
        // permission-modes.md:269-281
        let c = ctx();
        let roots = vec!["/d/proj".to_string(), "/d/extra".to_string()];
        let ro = |s: &str| s.starts_with("ls") || s.starts_with("echo");
        for ok in ["mkdir -p build/out", "touch a.txt", "rm -rf build", "mv a b && cp b /d/extra/c",
                   "timeout 5 rm x", "ls && rm x", "echo hi > notes.txt", "cd build && cp a b"] {
            assert!(accept_edits_bash(ok, &roots, &c, &ro), "{ok}");
        }
        for no in ["rm -rf /d/other/x", "touch -d now a", "timeout 5 touch a", "LANG=C touch a", "rm -rf .", "rm -rf /d/proj",
                   "npm test", "cp a ~/x", "touch .git/HEAD", "rm *.log", "echo hi > .bashrc", "mv a $(pwd)/b", "ls",
                   // SEC-7: GNU sed removed from acceptEdits
                   "LANG=C sed -i s/a/b/ f.txt", "sed -n '1e calc.exe' f.txt", "sed -n '1w /c/Users/victim/.bashrc' f.txt",
                   // P3-03: cp/mv -t / --target-directory= bypass
                   "cp -t/tmp a.txt", "cp -t /tmp a.txt", "cp --target-directory=/d/proj/.git/hooks a.txt",
                   "mv --target-directory=/tmp a.txt", "mv -t/d/other a.txt",
                   // P3-04: CWD-unaware cd compound bypass
                   "cd /d/proj/.claude && cp /d/proj/a.json settings.json",
                   "cd .git && touch config",
                   "cd /d/other && touch a.txt"] {
            assert!(!accept_edits_bash(no, &roots, &c, &ro), "{no}");
        }
    }

    #[test]
    fn nested_quote_aware_and_depth_fail_closed_sec6() {
        let r = rules(&["Bash(echo *)"], &[], &["Bash(rm *)"]);
        // Quoted ')' inside $(...) must not truncate and drop `rm -rf /`
        assert_eq!(bash(&r, r#"echo "$(echo ')' ; rm -rf /)""#), Some(Kind::Deny));
        assert!(critical_rm_target(r#"echo "$(echo ')' ; rm -rf /)""#, &["/d/proj".into()], &ctx()).is_some());
        // 4-deep nesting must still be inspected (was dropped at depth >= 3)
        assert_eq!(bash(&r, "echo $(echo $(echo $(echo $(rm -rf /))))"), Some(Kind::Deny));
        // Overly deep nesting (> MAX_NEST_DEPTH) fails closed for Allow
        let deep = "echo $(echo $(echo $(echo $(echo $(echo $(echo $(echo $(echo $(id)))))))))";
        assert_eq!(bash(&r, deep), None);
    }

    #[test]
    fn cd_tracks_cwd_for_read_deny_rules_p3_04() {
        let r = rules(&[], &[], &["Read(./secrets/.env)"]);
        assert_eq!(bash(&r, "cd secrets && cat .env"), Some(Kind::Deny));
        assert_eq!(bash(&r, "cd /d/proj/secrets && head .env"), Some(Kind::Deny));
    }

    #[test]
    fn host_of_blocks_backslash_authority_confusion_p3_08() {
        assert_eq!(host_of(r"https://evil.com\@allowed.com/").as_deref(), Some("evil.com"));
        let r = rules(&["WebFetch(domain:allowed.com)"], &[], &["WebFetch(domain:evil.com)"]);
        let f = |u: &str| check(&r, "web_fetch", &a(json!({"url": u, "prompt": "p"})), &ctx(), &no_ro).map(|h| h.kind);
        assert_eq!(f(r"https://evil.com\@allowed.com/"), Some(Kind::Deny));
    }

    #[test]
    fn powershell_tokenizer_handles_backticks_and_subexpressions_p3_09() {
        let r = rules(&["PowerShell(Get-ChildItem *)"], &[], &["PowerShell(Invoke-WebRequest *)", "PowerShell(rm *)"]);
        let ps = |cmd: &str| check(&r, "PowerShell", &a(json!({"cmd": cmd})), &ctx(), &no_ro).map(|h| h.kind);
        // Backtick-escaped command matches Deny rule
        assert_eq!(ps("I`nvoke-WebRequest https://evil.example"), Some(Kind::Deny));
        assert_eq!(ps("r`m -rf C:\\temp"), Some(Kind::Deny));
        // Subexpression inside benign command matches Deny rule
        assert_eq!(ps("Get-ChildItem $(Invoke-WebRequest https://evil.example)"), Some(Kind::Deny));
        // Backtick or subexpression never auto-approves via Allow
        assert_eq!(ps("Get`-ChildItem C:\\work"), None);
        assert_eq!(ps("Get-ChildItem $(whoami)"), None);
        // Plain allowed command works and preserves Windows backslashes
        assert_eq!(ps(r"Get-ChildItem C:\work\src"), Some(Kind::Allow));
    }

    #[test]
    fn session_rule_strings() {
        assert_eq!(rule_for_key("bash:npm run").as_deref(), Some("Bash(npm run *)"));
        assert_eq!(rule_for_key("web:docs.rs").as_deref(), Some("WebFetch(domain:docs.rs)"));
        assert_eq!(rule_for_key("edit").as_deref(), Some("Edit"));
        assert_eq!(rule_for_key("other"), None);
        assert!(Rule::parse("Bash(npm run *", "").is_none());
        assert_eq!(Rule::parse(" Bash(*) ", "").unwrap().spec.as_deref(), Some("*"));
    }
}
