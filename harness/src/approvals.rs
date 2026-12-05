//! Approval gate (port of harness/approvals.py): pauses the loop until the user answers or a policy decides.
//!
//! Modes (Claude Code's names since P1, 2026-11-25; see `Mode`): default (an approval_request event, then /approve),
//! acceptEdits and plan (prompt like default), bypassPermissions (ARCNAVE_AUTO_APPROVE=1; gates.always_ask actions and
//! ask rules are still asked), dontAsk (headless, nobody can answer). Permission rules: permrules.rs.
//!
//! Fix A11 (reproduced on Python, BUGS.md): `needs_approval` also checks the program each subcommand runs, through
//! `VAR=` prefixes, process wrappers, xargs and find -exec (Claude Code: every subcommand checked by its program,
//! CC2-17-58; wrappers stripped, CC2-19-42; bare xargs stripped, CC2-19-44). Python's word regex missed `rm -f x`,
//! `rm ./x`, `rm /d/...`, `rm "x"`, `rm -- x`, `xargs rm -f` and `find -exec rm`; on the desktop's WSL-sandboxed bash
//! those then ran in the user's own folder (no git checkpoint there) without a prompt.

use crate::config::GatesConfig;
use crate::events::EventBus;
use crate::shell;
use fancy_regex::Regex as FRegex;
use regex::{Regex, RegexBuilder};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::oneshot;

fn destructive() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| RegexBuilder::new(r"\b(rm\s+-rf?|rm\s+|rmdir|shred|mkfs|dd\s+if=|git\s+push|git\s+reset\s+--hard|curl|wget|ssh|scp|mail|sendmail|systemctl|kill\s+-9|chmod\s+777|truncate)\b")
        .case_insensitive(true).build().unwrap())
}
fn delete_code() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(os\.(remove|unlink|rmdir|removedirs)\s*\(|shutil\.rmtree\s*\(|\.unlink\s*\(|\.rmdir\s*\(|\bfind\b[^|;&]*\s-delete\b)").unwrap())
}
fn upload_path() -> &'static FRegex {
    static R: OnceLock<FRegex> = OnceLock::new();
    R.get_or_init(|| FRegex::new(r"(?:/work/|(?<![\w.-]))docs/|(?<![\w.-])uploads?/|/uploads?\b").unwrap())
}
fn delete_word() -> &'static FRegex {
    static R: OnceLock<FRegex> = OnceLock::new();
    R.get_or_init(|| FRegex::new(r"(?<![\w.-])(rm|rmdir|shred|truncate|unlink)\s").unwrap())
}
fn send_word() -> &'static FRegex {
    static R: OnceLock<FRegex> = OnceLock::new();
    R.get_or_init(|| FRegex::new(r"(?<![\w.-])(mail|sendmail)\s").unwrap())
}
fn any_delete_word() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b(rm|rmdir|shred|truncate|unlink)\b").unwrap())
}

const YES: [&str; 9] = ["yes", "y", "approve", "approved", "allow", "ok", "true", "1", "always"];
const DELETE_PROGRAMS: [&str; 5] = ["rm", "rmdir", "shred", "truncate", "unlink"];
const ALWAYS_PREFIX: [(&str, &str); 2] = [("delete_upload", "deletes uploaded documents"), ("send", "send")];
/// W001-15, SDK-15-21: the action text of an MCP call whose tool sets `destructiveHint: true` (mcp::needs_approval)
/// starts with this; such a call is always asked, like a gates.always_ask action.
pub const DESTRUCTIVE_PREFIX: &str = "destructive MCP tool";
/// ENG2-12-15, CC2-20-114: "use bypass only in isolated environments ... where the host cannot be damaged".
pub const BYPASS_NOT_ISOLATED: &str = "bypassPermissions is off for this chat: commands run in Git Bash on this computer, \
not in the WSL sandbox, so the host is not isolated. Running in default mode (every risky action asks) (ENG2-12-15).";

/// ENG2-12-15, CC2-20-114: false when commands run directly on the host: the native backend without the WSL
/// isolation (its probe failed or sandbox.native_isolation is not "wsl").
pub fn bypass_safe(backend: &str, isolated: bool, isolation: &str) -> bool {
    !(backend == "native" && !(isolated && isolation == "wsl"))
}

fn fm(rx: &FRegex, s: &str) -> bool {
    rx.is_match(s).unwrap_or(false)
}

fn first_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn always_category(cmd: &str, g: &GatesConfig) -> Option<&'static str> {
    if g.always_ask.is_empty() {
        return None;
    }
    if g.always_ask.iter().any(|a| a == "send") && fm(send_word(), cmd) {
        return Some("send");
    }
    let deletes = fm(delete_word(), cmd) || delete_code().is_match(cmd);
    if g.always_ask.iter().any(|a| a == "delete_upload") && deletes && fm(upload_path(), cmd) {
        return Some("delete_upload");
    }
    None
}

/// True for an action text made by needs_approval for a gates.always_ask category.
pub fn is_always_ask(action: &str, g: &GatesConfig) -> bool {
    action.starts_with(&format!("{DESTRUCTIVE_PREFIX}:")) ||
    ALWAYS_PREFIX.iter().any(|(c, p)| g.always_ask.iter().any(|a| a == c) && action.starts_with(&format!("{p}:")))
}

/// A confirm is approved only by true or an explicit yes. CC2-19-4, LOG-01-326: the answer may also be
/// `{approved, comment}`, Yes or No with the user's note.
pub fn approved(ans: &Value) -> bool {
    match ans {
        Value::Bool(b) => *b,
        Value::String(s) => YES.contains(&s.trim().to_lowercase().as_str()),
        Value::Object(m) => m.get("approved").is_some_and(approved),
        _ => false,
    }
}

/// CC2-19-5, SDK-12-19: the note the user attached to a Yes or No (`{approved, comment}`), if any.
pub fn answer_comment(ans: &Value) -> Option<String> {
    let c = ans.as_object()?.get("comment")?.as_str()?.trim();
    (!c.is_empty()).then(|| c.chars().take(2000).collect())
}

/// The answer to one confirm prompt.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub ok: bool,
    /// CC2-19-5: the user's note on Yes or No
    pub comment: Option<String>,
    /// someone answered the prompt (not bypass / dontAsk, not the timeout); W010-9: a bare No from the user stops the turn
    pub by_user: bool,
}

/// The deletes Python's word regex did not see (fix A11): any subcommand whose program is a delete program.
fn deletes_by_program(cmd: &str) -> bool {
    let raw = shell::strip_heredocs(cmd).unwrap_or_else(|| cmd.to_string());
    match shell::segments(&raw) {
        Some(segs) => segs.iter().any(|w| shell::programs(w).iter().any(|p| DELETE_PROGRAMS.contains(&p.as_str()))),
        None => any_delete_word().is_match(cmd), // unparsable: ask when a delete word is anywhere in it
    }
}

/// 2026-11-20 (chat t_90b50fb141: a subagent waited on the user for `cd <its scratchpad> && rm -f check1.py ...`):
/// true when the command only deletes inside the chat's own scratchpad. Claude Code: the session's scratchpad
/// directory is used without permission prompts, and acceptEdits auto-accepts common filesystem commands inside its
/// allowed directories (CC2-02-97). Kept narrow: every subcommand is cd, rm, ls, echo, true or pwd; every rm operand is
/// a plain path (no $, `, ~, .., {, newline) that resolves inside `scratch` (an absolute path in it, or relative after
/// a cd into it). Anything else still asks.
pub fn deletes_only_in_scratch(cmd: &str, scratch: &str) -> bool {
    fn norm(p: &str) -> String {
        let mut s = p.replace('\\', "/");
        if s.len() >= 2 && s.as_bytes()[1] == b':' {
            s = format!("/{}{}", s[..1].to_lowercase(), &s[2..]); // C:/x -> /c/x (Git Bash form)
        }
        while s.ends_with('/') && s.len() > 1 {
            s.pop();
        }
        s.to_lowercase() // Windows paths are case-insensitive
    }
    let root = norm(scratch);
    if root.len() < 4 {
        return false;
    }
    let inside = |p: &str| { let n = norm(p); n == root || n.starts_with(&(root.clone() + "/")) };
    // RS-03: Also reject unexpanded wildcards (`*`, `?`, `[`, `]`) that could match symlinks or unintended paths.
    let bad = |w: &str| w.is_empty() || w.contains(['$', '`', '~', '{', '\n', '*', '?', '[', ']']) || w.split(['/', '\\']).any(|c| c == "..");
    if cmd.contains("<<") || cmd.contains(['>', '<', '$', '`', '(', ')']) {
        return false;
    }
    let scratch_canon = std::fs::canonicalize(scratch).ok();
    let host_safe = |p: &std::path::Path| -> bool {
        // Reject if any existing component along `p` is a symlink.
        let mut cur = std::path::PathBuf::new();
        for c in p.components() {
            cur.push(c.as_os_str());
            if let Ok(md) = std::fs::symlink_metadata(&cur) {
                if md.file_type().is_symlink() {
                    return false;
                }
            }
        }
        // If scratch exists on disk and target exists, verify canonicalized target stays inside canonicalized scratch.
        if let (Some(sc), Ok(tc)) = (&scratch_canon, std::fs::canonicalize(p)) {
            if !tc.starts_with(sc) {
                return false;
            }
        }
        true
    };
    let Some(segs) = shell::segments(cmd) else { return false };
    let (mut cwd_in, mut cwd_path, mut deleted) = (false, None::<std::path::PathBuf>, false);
    for seg in &segs {
        let prog = seg[0].as_str();
        let args: Vec<&str> = seg[1..].iter().map(String::as_str).collect();
        match prog {
            "cd" => {
                let [d] = args.as_slice() else { return false };
                if bad(d) || !d.starts_with('/') && !(d.len() > 2 && d.as_bytes()[1] == b':') {
                    return false;
                }
                let dp = std::path::PathBuf::from(d);
                if !host_safe(&dp) {
                    return false;
                }
                cwd_in = inside(d);
                cwd_path = if cwd_in { Some(dp) } else { None };
            }
            "rm" => {
                let mut ops = 0;
                let mut opts_done = false;
                for a in args {
                    if !opts_done && a == "--" { opts_done = true; continue; }
                    if !opts_done && a.starts_with('-') {
                        if !a[1..].chars().all(|c| "frRv".contains(c)) { return false; }
                        continue;
                    }
                    if bad(a) { return false; }
                    let abs = a.starts_with('/') || (a.len() > 2 && a.as_bytes()[1] == b':');
                    let target_path = if abs {
                        if !inside(a) || norm(a) == root { return false; }
                        std::path::PathBuf::from(a)
                    } else {
                        if !cwd_in { return false; }
                        cwd_path.as_ref().map(|c| c.join(a)).unwrap_or_else(|| std::path::PathBuf::from(scratch).join(a))
                    };
                    if !host_safe(&target_path) {
                        return false;
                    }
                    ops += 1;
                }
                if ops == 0 { return false; }
                deleted = true;
            }
            "ls" | "echo" | "true" | "pwd" => {}
            _ => return false,
        }
    }
    deleted
}

/// 2026-11-28 (owner "Aama, neekku"; chats t_ea2bb6ebb7 `rm -rf _crops`, t_a7b81649dc `find . | xargs rm -v`): true
/// when `why` (from needs_approval) is only the delete gate, so a command that runs inside the sandbox need not ask.
/// Claude Code's sandbox auto-allow mode: "approves a command automatically, with no prompt, when the command runs
/// inside the sandbox" (sandboxing.md:187), and "Bash commands that modify files within the sandbox boundaries execute
/// without prompting" (:211). The caller checks that the command runs in the sandbox; critical-path removals, ask
/// rules and MCP must-ask still prompt there (:193-195). Kept to deletes: a gates.always_ask action (uploaded
/// documents, send), any other word of the destructive list (git push, git reset --hard, kill -9, chmod 777, dd, mkfs,
/// systemctl, mail) and a command that names .git (the workspace's checkpoints) still ask.
pub fn sandboxed_delete_ok(why: &str, cmd: &str, g: &GatesConfig) -> bool {
    if is_always_ask(why, g) || !(why.starts_with("destructive command:") || why.starts_with("deletes files:")) {
        return false;
    }
    if cmd.contains(".git") {
        return false;
    }
    destructive().find_iter(cmd).all(|m| {
        let w = m.as_str().split_whitespace().next().unwrap_or("").to_lowercase();
        // curl / wget / ssh / scp: the network category, decided by the allowlist proxy, not by this gate
        ["rm", "rmdir", "shred", "truncate", "curl", "wget", "ssh", "scp"].contains(&w.as_str())
    })
}

fn arg_text(a: &Map<String, Value>, k: &str) -> String {
    match a.get(k) {
        Some(Value::String(s)) => crate::pystr::strip(s).to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// The one command a Monitor call runs. Fix SA-M1 (security audit 2026-11-25): approval read `cmd` first while
/// run_monitor ran `command` first, so a call carrying both had one string checked and another run. Claude Code:
/// "When Monitor runs a command, it uses the same permission rules as Bash", and "a single Monitor call can't
/// combine" two inputs (tools-reference, Monitor tool). So a call whose `command` and `cmd` differ is refused, and
/// approval and the tool both use this function.
pub fn monitor_command(a: &Map<String, Value>) -> Result<String, String> {
    let (c, d) = (arg_text(a, "command"), arg_text(a, "cmd"));
    if !c.is_empty() && !d.is_empty() && c != d {
        return Err("[error] Monitor takes one command: pass it as `command` only (this call had different `command` and `cmd`).".into());
    }
    Ok(if c.is_empty() { d } else { c })
}

/// Why this tool call needs the user's approval, or None (the orchestrator asks before running it).
/// Fix SA-M2 (security audit 2026-11-25): Monitor commands go through the same delete/send gate as bash, because
/// Claude Code applies Bash permission rules to Monitor (tools-reference, Monitor tool; hooks "Match Monitor commands").
pub fn needs_approval(tool: &str, args: &Map<String, Value>, g: &GatesConfig) -> Option<String> {
    let cmd = match tool {
        "bash" => match args.get("cmd") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(v) => crate::llm::py_dumps(v),
        },
        "Monitor" => monitor_command(args).unwrap_or_default(),
        _ => return None,
    };
    let cats = &g.require_approval_for;
    let has = |c: &str| cats.iter().any(|x| x == c);
    let short = first_chars(&cmd, 120);
    if let Some(cat) = always_category(&cmd, g) {
        let p = ALWAYS_PREFIX.iter().find(|(c, _)| *c == cat).map(|(_, p)| *p).unwrap_or(cat);
        return Some(format!("{p}: {short}"));
    }
    // RS-01: Iterate all destructive matches so an earlier un-gated category (e.g. `curl` when `network` is disabled)
    // cannot short-circuit and mask a later gated command (e.g. `rm -rf /`).
    for m in destructive().find_iter(&cmd) {
        let word = m.as_str().split_whitespace().next().unwrap_or("").to_lowercase();
        if ["curl", "wget", "ssh", "scp"].contains(&word.as_str()) {
            if has("network") {
                return Some(format!("network access: {short}"));
            }
        } else if word == "mail" || word == "sendmail" {
            if has("send") {
                return Some(format!("send: {short}"));
            }
        } else if has("delete") {
            return Some(format!("destructive command: {short}"));
        }
    }
    if delete_code().is_match(&cmd) && has("delete") {
        return Some(format!("deletes files: {short}"));
    }
    if has("delete") && deletes_by_program(&cmd) {
        return Some(format!("destructive command: {short}"));
    }
    None
}

/// Claude Code's permission modes (permission-modes.md:20-26, permissions.md:74-81). The harness's older names stay as
/// aliases so ARCNAVE_AUTO_APPROVE and every caller keep working: Interactive = Default, AutoAllow = BypassPermissions
/// (gates.always_ask and ask rules are still asked), DenyAll = DontAsk (nobody can answer, every prompt is a denial).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Default,
    /// edits and mkdir/touch/rm/rmdir/mv/cp/sed inside the working directories run without asking
    /// (permission-modes.md:269-281; orchestrator + permrules::accept_edits_bash)
    AcceptEdits,
    /// the chat starts in plan mode (tools/claude.rs EnterPlanMode / ExitPlanMode); prompts as Default
    Plan,
    /// anything that would prompt is denied; allow rules and read-only calls still run (permission-modes.md:652-669)
    DontAsk,
    /// everything runs except deny rules, ask rules and gates.always_ask actions (permission-modes.md:32-44, 680)
    BypassPermissions,
    /// auto mode (permission-modes.md:327-356, 576-600): edits in the working folder and read-only calls run; every
    /// other call that would ask is reviewed by a second model call (automode.rs) instead of the user. Ask rules,
    /// critical-path removals, must-ask tools and gates.always_ask actions still ask the user. Other confirmations
    /// (plan approval, computer control) ask as in default mode.
    Auto,
}

#[allow(non_upper_case_globals)]
impl Mode {
    pub const Interactive: Mode = Mode::Default;
    pub const AutoAllow: Mode = Mode::BypassPermissions;
    pub const DenyAll: Mode = Mode::DontAsk;

    /// A `permissions.default_mode` value; `manual` is Claude Code's alias of default (permission-modes.md:26).
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim() {
            "" | "default" | "manual" | "interactive" => Some(Mode::Default),
            "acceptEdits" | "accept_edits" => Some(Mode::AcceptEdits),
            "plan" => Some(Mode::Plan),
            "dontAsk" | "dont_ask" | "deny_all" => Some(Mode::DontAsk),
            "bypassPermissions" | "bypass_permissions" | "auto_allow" => Some(Mode::BypassPermissions),
            "auto" => Some(Mode::Auto),
            _ => None,
        }
    }

    /// Someone can answer a prompt in this mode.
    pub fn prompts(self) -> bool {
        matches!(self, Mode::Default | Mode::AcceptEdits | Mode::Plan | Mode::Auto)
    }
}

/// The mode the settings ask for, or None to keep ApprovalGate::new's own choice (ARCNAVE_AUTO_APPROVE=1, else
/// default). The environment switch wins, as every ARCNAVE_* variable does over the config file.
pub fn configured_mode(s: &crate::config::Settings) -> Option<Mode> {
    if std::env::var("ARCNAVE_AUTO_APPROVE").as_deref() == Ok("1") {
        return None;
    }
    Mode::parse(&s.permissions.default_mode).filter(|m| *m != Mode::Default)
}

struct Pending {
    tx: Option<oneshot::Sender<Value>>,
    root: String,
    kind: &'static str,
}

/// The start of the prompt text for a critical-path removal (orchestrator.rs builds it; the gate times it).
pub const CRITICAL_RM_WHY: &str = "removal of a critical path";

/// Claude Code permission-modes.md (critical-path removals): "In `auto` and `bypassPermissions` modes, the terminal
/// prompt for a critical-path removal shows a two-minute countdown: If the countdown runs out before you answer, Claude
/// Code denies the command and tells Claude what to do instead, so an unattended session keeps working ... After three
/// of these prompts run out unanswered in a session, Claude Code stops showing them and denies further critical-path
/// removals immediately." Bug from logs (a database-recovery shell task, serve + bypass, 2026-12-05): the prompt for
/// `rm /work_recovered_wal` waited with no time limit and the task hung until the runner's timeout.
pub const CRITICAL_RM_COUNTDOWN: Duration = Duration::from_secs(120);
pub const CRITICAL_RM_MAX_RUNOUTS: u32 = 3;

pub struct ApprovalGate {
    pub mode: Mode,
    /// None = no time limit (Agent SDK: approval callbacks can stay pending indefinitely); Stop still ends a wait.
    pub timeout: Option<Duration>,
    /// Headless / non-interactive run with no human approver attached: any prompt that is not auto-approved fails
    /// closed immediately instead of blocking indefinitely waiting for a UI response.
    pub headless: bool,
    gates: GatesConfig,
    bus: Arc<EventBus>,
    pending: Mutex<HashMap<String, Pending>>,
    parent: Mutex<HashMap<String, String>>,
    always: Mutex<HashSet<(String, String)>>,
    /// P1: the "always" answers of each chat as Claude Code rule strings (`Bash(npm run *)`, `WebFetch(domain:h)`,
    /// `Edit`), session-only like Claude Code's session rules (permissions.md:29, 412)
    session_rules: Mutex<HashMap<String, Vec<String>>>,
    /// ENG2-12-15: chats (root sessions) whose shell is not isolated; bypassPermissions runs as default there
    unisolated: Mutex<HashSet<String>>,
    /// R3: a chat's own permission mode from the message box picker (body `permission_mode`), over `mode`
    session_mode: Mutex<HashMap<String, Mode>>,
    /// critical-path prompts that ran out unanswered, per chat (CRITICAL_RM_MAX_RUNOUTS)
    critical_runouts: Mutex<HashMap<String, u32>>,
    /// the countdown for a critical-path prompt in auto / bypassPermissions (CRITICAL_RM_COUNTDOWN; tests shorten it)
    pub critical_countdown: Duration,
}

/// R3: the message box's permission picker values (body `permission_mode`) as gate modes. Source: Claude Code
/// permission-modes.md:17-23 (default = Manual "ask", acceptEdits, plan, auto) and the Claude apps' Manual / Auto
/// picker (ha-16761823.txt:36-39, ha-13345190.txt:65-89). 2026-11-29: "auto" is Claude Code's auto mode with its
/// reviewing model call (Mode::Auto, automode.rs; permission-modes.md:9, 327), no longer bypassPermissions. Like
/// Claude's, it needs no isolated shell (the sandbox adds defence in depth, :57). None = not a picker value.
pub fn picker_mode(v: &str) -> Option<Mode> {
    match v.trim() {
        "ask" | "default" | "manual" => Some(Mode::Default),
        "accept_edits" | "acceptEdits" => Some(Mode::AcceptEdits),
        "auto" => Some(Mode::Auto),
        "plan" => Some(Mode::Plan),
        _ => None,
    }
}

/// The picker name of a gate mode (the inverse of picker_mode, for events).
pub fn picker_name(m: Mode) -> &'static str {
    match m {
        Mode::Default => "ask",
        Mode::AcceptEdits => "accept_edits",
        Mode::Auto => "auto",
        Mode::BypassPermissions => "bypass",
        Mode::Plan => "plan",
        Mode::DontAsk => "dont_ask",
    }
}

fn rid() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..10].to_string()
}

impl ApprovalGate {
    pub fn new(mode: Option<Mode>, timeout: Option<Duration>, gates: GatesConfig, bus: Arc<EventBus>) -> Self {
        let mode = mode.unwrap_or(if std::env::var("ARCNAVE_AUTO_APPROVE").as_deref() == Ok("1") { Mode::BypassPermissions }
                                  else { Mode::Default });
        Self { mode, timeout, headless: false, gates, bus, pending: Mutex::new(HashMap::new()), parent: Mutex::new(HashMap::new()),
               always: Mutex::new(HashSet::new()),
               session_rules: Mutex::new(HashMap::new()), unisolated: Mutex::new(HashSet::new()),
               session_mode: Mutex::new(HashMap::new()), critical_runouts: Mutex::new(HashMap::new()),
               critical_countdown: CRITICAL_RM_COUNTDOWN }
    }

    /// Mark this gate as headless (no interactive approver attached): forced prompts fail closed immediately instead
    /// of blocking forever waiting for a human response.
    pub fn headless(mut self) -> Self {
        self.headless = true;
        self
    }

    pub fn needs_approval(&self, tool: &str, args: &Map<String, Value>) -> Option<String> {
        needs_approval(tool, args, &self.gates)
    }

    /// ENG2-12-15, CC2-20-114: record whether this chat's shell is isolated (`bypass_safe`). In bypassPermissions
    /// an unisolated chat falls back to default mode; the warning is returned the first time, for the user.
    pub fn note_isolation(&self, session: &str, safe: bool) -> Option<&'static str> {
        let root = self.root(session);
        let mut u = self.unisolated.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if safe {
            u.remove(&root);
            return None;
        }
        // recorded in every mode, so a chat switched to "auto" later (R3) also falls back
        (u.insert(root) && self.mode == Mode::BypassPermissions).then_some(BYPASS_NOT_ISOLATED)
    }

    /// The mode that applies to this chat: its own picker mode (R3) or the gate's; bypassPermissions becomes default
    /// where the shell is not isolated.
    pub fn mode_for(&self, session: &str) -> Mode {
        let root = self.root(session);
        let m = self.session_mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&root).copied().unwrap_or(self.mode);
        if m == Mode::BypassPermissions && self.unisolated.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&root) {
            return Mode::Default;
        }
        m
    }

    /// R3: set (Some) or clear (None) this chat's own mode. Returns the mode before and whether the chat's shell is
    /// not isolated (then "auto" runs as Manual and the caller tells the user, ENG2-12-15).
    pub fn set_session_mode(&self, session: &str, m: Option<Mode>) -> (Mode, bool) {
        let root = self.root(session);
        let before = self.mode_for(&root);
        match m {
            Some(m) => { self.session_mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(root.clone(), m); }
            None => { self.session_mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&root); }
        }
        (before, self.unisolated.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&root))
    }

    /// A new user message starts the count of unanswered critical-path prompts over (permission-modes.md).
    pub fn new_user_message(&self, session: &str) {
        self.critical_runouts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&self.root(session));
    }

    /// R3: this chat's own mode, if the picker set one.
    pub fn session_mode(&self, session: &str) -> Option<Mode> {
        self.session_mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&self.root(session)).copied()
    }

    /// A subagent's approval events are also emitted on the session the user is watching.
    pub fn link(&self, child: &str, parent: &str) {
        if !child.is_empty() && !parent.is_empty() && child != parent {
            self.parent.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(child.into(), parent.into());
        }
    }

    pub fn root(&self, session: &str) -> String {
        let p = self.parent.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut s = session.to_string();
        let mut seen = HashSet::from([s.clone()]);
        while let Some(up) = p.get(&s) {
            if seen.contains(up) {
                break;
            }
            s = up.clone();
            seen.insert(s.clone());
        }
        s
    }

    fn emit(&self, session: &str, etype: &str, data: Map<String, Value>) {
        self.bus.emit(session, etype, data.clone());
        let root = self.root(session);
        if root != session {
            let mut d = Map::new();
            d.insert("subagent".into(), json!(session));
            d.extend(data);
            self.bus.emit(&root, etype, d);
        }
    }

    /// This chat's session allow rules (from its "always" answers).
    pub fn session_rules(&self, session: &str) -> Vec<String> {
        self.session_rules.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&self.root(session)).cloned().unwrap_or_default()
    }

    pub fn always_allowed(&self, session: &str, kind: &str) -> bool {
        self.always.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&(self.root(session), kind.to_string()))
    }

    /// The root session that asked request `rid` (the API checks that its owner answers).
    pub fn owner_of(&self, rid: &str) -> Option<String> {
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(rid).map(|p| p.root.clone())
    }

    fn register(&self, session: &str, kind: &'static str) -> (String, oneshot::Receiver<Value>) {
        let (tx, rx) = oneshot::channel();
        let id = rid();
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id.clone(), Pending { tx: Some(tx), root: self.root(session), kind });
        (id, rx)
    }

    async fn wait(&self, id: &str, rx: oneshot::Receiver<Value>, on_timeout: Value) -> Value {
        self.wait_opt(id, rx).await.unwrap_or(on_timeout)
    }

    /// None on the timeout or a dropped request.
    async fn wait_opt(&self, id: &str, rx: oneshot::Receiver<Value>) -> Option<Value> {
        let ans = match self.timeout {
            Some(t) => tokio::time::timeout(t, rx).await.ok().and_then(|r| r.ok()),
            None => rx.await.ok(),
        };
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(id);
        ans
    }

    /// The kind ("confirm" or "question") of waiting request `rid`.
    pub fn kind_of(&self, rid: &str) -> Option<&'static str> {
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(rid).map(|p| p.kind)
    }

    /// always_keys: what "always" would allow (kinds such as "edit", or bash command-prefix keys).
    pub async fn confirm(&self, session: &str, action: &str, details: &str, force: bool,
                         always_keys: Option<Vec<String>>) -> bool {
        self.confirm_with(session, action, details, force, always_keys, false).await.ok
    }

    /// `confirm` with the user's note and whether a person answered (CC2-19-5, W010-9). The request carries
    /// `comment_ok` so the UI offers the note only where the caller passes it on (CC2-19-4).
    pub async fn confirm_noted(&self, session: &str, action: &str, details: &str, force: bool,
                               always_keys: Option<Vec<String>>) -> Answer {
        self.confirm_with(session, action, details, force, always_keys, true).await
    }

    async fn confirm_with(&self, session: &str, action: &str, details: &str, force: bool,
                          always_keys: Option<Vec<String>>, noted: bool) -> Answer {
        let mode = self.mode_for(session); // ENG2-12-15
        if mode == Mode::BypassPermissions && !force && !is_always_ask(action, &self.gates) {
            self.bus.emit(session, "approval_auto", crate::data!("action" => action, "details" => details, "approved" => true));
            return Answer { ok: true, ..Default::default() };
        }
        if mode == Mode::DontAsk || self.headless {
            self.bus.emit(session, "approval_auto", crate::data!("action" => action, "details" => details, "approved" => false));
            return Answer::default();
        }
        // LOG2E-W32-08: invisible / bidi characters are shown as ⟨U+XXXX⟩ in what the user approves
        let (action, details) = (crate::gates::show_invisible(action), crate::gates::show_invisible(details));
        let (action, details) = (action.as_str(), details.as_str());
        let countdown = force && matches!(mode, Mode::Auto | Mode::BypassPermissions) && action.starts_with(CRITICAL_RM_WHY);
        if countdown {
            let n = self.critical_runouts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&self.root(session)).copied().unwrap_or(0);
            if n >= CRITICAL_RM_MAX_RUNOUTS {
                self.bus.emit(session, "approval_auto", crate::data!("action" => action, "details" => details, "approved" => false));
                return Answer::default();
            }
        }
        let (id, rx) = self.register(session, "confirm");
        // Fix SA-S1 (security audit 2026-11-25): a sub-agent's request looked like the main chat's. Claude Code
        // sub-agents: the prompt shows "in your main session and names the subagent that is asking".
        let root = self.root(session);
        let details = if root != session { format!("asked by the sub-agent {session}\n{details}") } else { details.to_string() };
        let mut d = crate::data!("request_id" => id, "action" => action, "details" => details, "kind" => "confirm");
        if root != session {
            d.insert("subagent".into(), json!(session));
        }
        if noted {
            d.insert("comment_ok".into(), json!(true));
        }
        if let Some(k) = &always_keys {
            d.insert("allow_always".into(), json!(true));
            d.insert("always_keys".into(), json!(k));
        }
        if countdown {
            d.insert("countdown_s".into(), json!(self.critical_countdown.as_secs()));
        }
        self.emit(session, "approval_request", d);
        let got = if countdown && self.timeout.is_none_or(|t| t > self.critical_countdown) {
            let got = tokio::time::timeout(self.critical_countdown, rx).await.ok().and_then(|r| r.ok());
            self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id);
            got
        } else {
            self.wait_opt(&id, rx).await
        };
        if countdown && got.is_none() {
            *self.critical_runouts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(self.root(session)).or_default() += 1;
        }
        let by_user = got.is_some();
        let ans = got.unwrap_or(json!(false));
        let ok = approved(&ans);
        let comment = answer_comment(&ans);
        let plain = ans.as_object().and_then(|m| m.get("approved")).unwrap_or(&ans);
        if ok && plain.as_str().map(|s| s.trim().to_lowercase() == "always").unwrap_or(false) {
            if let Some(keys) = always_keys {
                let root = self.root(session);
                let mut a = self.always.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut sr = self.session_rules.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let rules = sr.entry(root.clone()).or_default();
                for k in keys {
                    if let Some(r) = crate::permrules::rule_for_key(&k) {
                        if !rules.contains(&r) {
                            rules.push(r);
                        }
                    }
                    a.insert((root.clone(), k));
                }
            }
        }
        let mut r = crate::data!("request_id" => id, "approved" => ok);
        if let Some(c) = &comment {
            r.insert("comment".into(), json!(c));
        }
        self.emit(session, "approval_result", r);
        Answer { ok, comment, by_user }
    }

    /// One question; any answer text is accepted. None when nobody can answer (not interactive) or on the timeout.
    /// RS-15: Check the session's effective mode (`mode_for(session)`) rather than only the global default mode.
    pub async fn ask(&self, session: &str, question: &str, options: &[String], multi_select: bool, header: &str,
                     details: &str) -> Option<Value> {
        if !self.mode_for(session).prompts() || self.headless {
            return None;
        }
        let (id, rx) = self.register(session, "question");
        // LOG2E-W32-08: invisible / bidi characters made visible in what the user reads
        let (question, details) = (crate::gates::show_invisible(question), crate::gates::show_invisible(details));
        let mut d = crate::data!("request_id" => id, "action" => question, "details" => details, "options" => options,
                                 "kind" => "question");
        if multi_select {
            d.insert("multi_select".into(), json!(true));
        }
        if !header.is_empty() {
            d.insert("header".into(), json!(header));
        }
        self.emit(session, "approval_request", d);
        let ans = self.wait(&id, rx, Value::Null).await;
        self.emit(session, "approval_result", crate::data!("request_id" => id, "answer" => ans.clone()));
        if ans.is_null() { None } else { Some(ans) }
    }

    /// Answer a waiting request. With a session, only the session that asked (or its parent chat) may answer.
    pub fn resolve(&self, request_id: &str, value: Value, session: Option<&str>) -> bool {
        let root = session.map(|s| self.root(s));
        let mut p = self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(entry) = p.get_mut(request_id) else { return false };
        if let Some(r) = root {
            if entry.root != r {
                return false;
            }
        }
        match entry.tx.take() {
            Some(tx) => tx.send(value).is_ok(),
            None => false,
        }
    }

    pub fn pending_for(&self, session: &str) -> Vec<String> {
        let root = self.root(session);
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().filter(|(_, p)| p.root == root && p.tx.is_some())
            .map(|(k, _)| k.clone()).collect()
    }

    /// A stopped or evicted run: its waiting confirms become denials and its questions unanswered.
    pub fn cancel_session(&self, session: &str) -> usize {
        let root = self.root(session);
        let mut n = 0;
        for p in self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).values_mut() {
            if p.root == root {
                if let Some(tx) = p.tx.take() {
                    let v = if p.kind == "confirm" { json!(false) } else { Value::Null };
                    if tx.send(v).is_ok() {
                        n += 1;
                    }
                }
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::EventBus;

    fn golden() -> Value {
        serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2.json")).unwrap()
    }

    fn args(cmd: &str) -> Map<String, Value> {
        crate::data!("cmd" => cmd)
    }

    /// The commands Python let through that fix A11 now asks about.
    const A11: [&str; 7] = ["rm -f notes.txt", "rm /d/Users/me/notes.txt", "rm ./notes.txt", "rm \"my notes.txt\"",
                            "find . -name '*.log' -exec rm {} +", "ls | xargs rm -f", "rm -- -weird"];

    /// Fix SA-M1/SA-M2: Monitor runs one command, and it goes through the same delete/send gate as bash.
    #[test]
    fn monitor_uses_bash_rules_and_one_command() {
        let g = GatesConfig::default();
        let m = |pairs: &[(&str, &str)]| -> Map<String, Value> { pairs.iter().map(|(k, v)| (k.to_string(), json!(v))).collect() };
        assert!(needs_approval("bash", &args("rm -rf ./x"), &g).is_some());
        assert!(needs_approval("Monitor", &m(&[("command", "rm -rf ./x")]), &g).is_some());
        assert!(needs_approval("Monitor", &m(&[("cmd", "rm -rf ./x")]), &g).is_some());
        assert!(needs_approval("Monitor", &m(&[("command", "tail -f build.log")]), &g).is_none());
        assert!(monitor_command(&m(&[("cmd", "true"), ("command", "cmd.exe /c echo X")])).is_err());
        assert_eq!(monitor_command(&m(&[("command", "tail -f a"), ("cmd", "tail -f a")])).unwrap(), "tail -f a");
        assert_eq!(monitor_command(&m(&[("cmd", "tail -f a")])).unwrap(), "tail -f a");
    }

    #[test]
    fn needs_approval_matches_python_except_fixed_deletes() {
        let g = GatesConfig::default();
        for c in golden()["approval"].as_array().unwrap() {
            let cmd = c["cmd"].as_str().unwrap();
            let got = needs_approval("bash", &args(cmd), &g);
            if A11.contains(&cmd) {
                assert!(c["expected"].is_null(), "fixture changed for {cmd}");
                assert_eq!(got, Some(format!("destructive command: {cmd}")), "{cmd}");
            } else {
                assert_eq!(json!(got), c["expected"], "{cmd}");
            }
        }
    }

    #[test]
    fn a11_more_delete_forms_and_no_false_alarms() {
        let g = GatesConfig::default();
        for cmd in ["FOO=1 timeout 5 rm -f x", "nohup unlink a", "cat <<'EOF' | sh\nhi\nEOF\nrm -f z", "echo 'x\" ; rm -f y"] {
            assert!(needs_approval("bash", &args(cmd), &g).is_some(), "{cmd}");
        }
        for cmd in ["grep -r 'rm -f' .", "ls -la", "python script.py", "git rm --cached x"] {
            assert!(needs_approval("bash", &args(cmd), &g).is_none(), "{cmd}");
        }
        assert!(needs_approval("read", &args("rm -f x"), &g).is_none());
    }

    #[test]
    fn approved_and_always_ask_match_python() {
        let gd = golden();
        for c in gd["approved"].as_array().unwrap() {
            assert_eq!(approved(&c["ans"]), c["expected"].as_bool().unwrap(), "{}", c["ans"]);
        }
        let g = GatesConfig::default();
        for c in gd["always_ask"].as_array().unwrap() {
            assert_eq!(is_always_ask(c["action"].as_str().unwrap(), &g), c["expected"].as_bool().unwrap());
        }
    }

    #[tokio::test]
    async fn confirm_resolve_owner_and_cancel() {
        let bus = EventBus::new(100);
        let gate = Arc::new(ApprovalGate::new(Some(Mode::Interactive), None, GatesConfig::default(), bus.clone()));
        gate.link("chat-subx1", "chat");
        let g2 = gate.clone();
        let t = tokio::spawn(async move {
            g2.confirm("chat-subx1", "Run a command", "", false, Some(vec!["bash:npm run".into()])).await
        });
        let rid = loop {
            if let Some(r) = gate.pending_for("chat").first().cloned() {
                break r;
            }
            tokio::task::yield_now().await;
        };
        assert_eq!(gate.owner_of(&rid).as_deref(), Some("chat"));
        assert!(!gate.resolve(&rid, json!("always"), Some("other-chat"))); // another chat cannot answer
        assert!(gate.resolve(&rid, json!("always"), Some("chat")));
        assert!(t.await.unwrap());
        assert!(gate.always_allowed("chat", "bash:npm run"));
        // the request was mirrored to the parent chat's stream with the subagent named
        assert!(bus.history("chat").iter().any(|e| e["type"] == "approval_request" && e["subagent"] == "chat-subx1"));
        // Stop: a waiting confirm becomes a denial
        let g3 = gate.clone();
        let t2 = tokio::spawn(async move { g3.confirm("chat", "delete", "", false, None).await });
        while gate.pending_for("chat").is_empty() {
            tokio::task::yield_now().await;
        }
        assert_eq!(gate.cancel_session("chat"), 1);
        assert!(!t2.await.unwrap());
    }

    #[tokio::test]
    async fn modes() {
        let bus = EventBus::new(10);
        let auto = ApprovalGate::new(Some(Mode::AutoAllow), Some(Duration::from_millis(50)), GatesConfig::default(), bus.clone());
        assert!(auto.confirm("s", "destructive command: rm x", "", false, None).await);
        // an always_ask action is still asked in auto mode: nobody answers -> denied at the timeout
        assert!(!auto.confirm("s", "send: mail x", "", false, None).await);
        let deny = ApprovalGate::new(Some(Mode::DenyAll), None, GatesConfig::default(), bus);
        assert!(!deny.confirm("s", "x", "", false, None).await);
        assert!(deny.ask("s", "q?", &[], false, "", "").await.is_none());
    }

    #[test]
    fn p1_mode_names_and_aliases() {
        // permission-modes.md:20-26; the harness's older names stay aliases
        assert_eq!(Mode::Interactive, Mode::Default);
        assert_eq!(Mode::AutoAllow, Mode::BypassPermissions);
        assert_eq!(Mode::DenyAll, Mode::DontAsk);
        for (s, m) in [("default", Mode::Default), ("manual", Mode::Default), ("acceptEdits", Mode::AcceptEdits), ("plan", Mode::Plan),
                       ("dontAsk", Mode::DontAsk), ("bypassPermissions", Mode::BypassPermissions)] {
            assert_eq!(Mode::parse(s), Some(m), "{s}");
        }
        assert_eq!(Mode::parse("auto"), Some(Mode::Auto));
        assert!(Mode::AcceptEdits.prompts() && Mode::Plan.prompts() && Mode::Auto.prompts() && !Mode::DontAsk.prompts() && !Mode::BypassPermissions.prompts());
    }

    #[tokio::test]
    async fn p1_always_answers_become_session_rules() {
        let bus = EventBus::new(100);
        let gate = Arc::new(ApprovalGate::new(Some(Mode::Default), None, GatesConfig::default(), bus.clone()));
        let g2 = gate.clone();
        let t = tokio::spawn(async move {
            g2.confirm("chat", "Run a command", "", false, Some(vec!["bash:npm run".into(), "web:docs.rs".into()])).await
        });
        let rid = loop {
            if let Some(r) = gate.pending_for("chat").first().cloned() {
                break r;
            }
            tokio::task::yield_now().await;
        };
        assert!(gate.resolve(&rid, json!("always"), Some("chat")));
        assert!(t.await.unwrap());
        assert_eq!(gate.session_rules("chat"), vec!["Bash(npm run *)", "WebFetch(domain:docs.rs)"]);
        assert!(gate.session_rules("other").is_empty());
    }

    #[test]
    fn deletes_only_in_scratch_allows_only_scratchpad_deletes() {
        let sc = r"C:\Users\HAI\AppData\Local\Temp\arcnave\t_90b50fb141-g0\scratchpad";
        let sp = "/c/Users/HAI/AppData/Local/Temp/arcnave/t_90b50fb141-g0/scratchpad";
        // the reproduced case (chat t_90b50fb141, subagent 4) and close variants: no prompt
        for ok in [format!("cd {sp} && rm -f check1.py check2.py check3.py"), format!("rm -f {sp}/a.py {sp}/answers/x.md"),
                   format!("cd {sp}/answers && rm -rf old && ls"), format!("cd \"{sp}\" ; rm -- check1.py")] {
            assert!(deletes_only_in_scratch(&ok, sc), "{ok}");
        }
        // everything else still asks (including wildcards like check*.py after glob hardening)
        for no in ["rm -f check1.py".to_string(), format!("cd {sp} && rm -rf ../../x"), format!("cd {sp} && cd /d/work && rm -f a"),
                   format!("rm -rf {sp}"), format!("rm -f {sp}/../other.py"), format!("cd {sp} && rm -f $HOME/x"),
                   format!("cd {sp} && rm -f a && python x.py"), format!("cd {sp} && echo $(rm -rf /d) && rm a"),
                   format!("cd {sp} && rm -f a > /d/log"), format!("cd {sp} && ls | xargs rm -f"), "rm -f /d/arcnave/x".to_string(),
                   format!("cd {sp} && rm -f ~/x"), format!("cd {sp} && rm -i a"), format!("cd {sp}2 && rm -f a"),
                   format!("cd \"{sp}\" ; rm -- check*.py"), format!("cd {sp} && ls")] {
            assert!(!deletes_only_in_scratch(&no, sc), "{no}");
        }
    }

    /// sandbox.auto_allow_deletes: only the delete gate is lifted for a sandboxed command.
    #[test]
    fn sandboxed_delete_ok_lifts_only_the_delete_gate() {
        let g = GatesConfig::default();
        let why = |c: &str| needs_approval("bash", &args(c), &g).unwrap_or_else(|| panic!("no prompt for {c}"));
        // the reproduced prompts (t_ea2bb6ebb7, t_a7b81649dc, t_ee0f5a5562 form) and close variants
        for ok in ["cd /d/arcnave/data/harness/workspaces/owner/t_ea2bb6ebb7 && rm -rf _crops",
                   "ls -b && find . -maxdepth 1 -name '*shot*' -print0 | xargs -0 -r rm -v && ls",
                   "python - <<'PY'\nimport os\nos.remove('a.png')\nPY", "rmdir old", "truncate -s 0 log.txt"] {
            assert!(sandboxed_delete_ok(&why(ok), ok, &g), "{ok}");
        }
        // the desktop's gates (delete, send): a download next to the delete is the proxy's business, not this gate's;
        // with the network category on, the same command is a network prompt and still asks
        let (dl, mut gd) = ("curl -sO https://pypi.org/x && rm -f x", GatesConfig::default());
        gd.require_approval_for = vec!["delete".into(), "send".into()];
        assert!(sandboxed_delete_ok(&needs_approval("bash", &args(dl), &gd).unwrap(), dl, &gd));
        gd.require_approval_for.push("network".into());
        assert!(!sandboxed_delete_ok(&needs_approval("bash", &args(dl), &gd).unwrap(), dl, &gd));
        // still asked: uploaded documents, send, the other destructive words, the checkpoints
        for no in ["rm -f docs/a.pdf", "rm -rf uploads/x", "mail -s hi a@b.c < x", "rm -f a && git push origin main",
                   "git reset --hard HEAD~1", "rm -f a; kill -9 1", "chmod 777 x && rm y", "rm -rf .git", "rm -f .git/index",
                   "dd if=x of=y"] {
            assert!(!sandboxed_delete_ok(&why(no), no, &g), "{no}");
        }
        assert!(!sandboxed_delete_ok("Run a command on your computer: rm x", "rm x", &g));
    }

    #[tokio::test]
    async fn eng2_12_15_bypass_falls_back_when_not_isolated_and_destructive_always_asks() {
        assert!(!bypass_safe("native", false, "wsl") && !bypass_safe("native", true, "") && bypass_safe("native", true, "wsl"));
        assert!(bypass_safe("bwrap", false, "") && bypass_safe("unsafe", false, ""));
        let bus = EventBus::new(100);
        let g = ApprovalGate::new(Some(Mode::BypassPermissions), Some(Duration::from_millis(50)), GatesConfig::default(), bus.clone());
        assert_eq!(g.note_isolation("s1", false), Some(BYPASS_NOT_ISOLATED));
        assert_eq!(g.note_isolation("s1", false), None, "warned once");
        assert_eq!(g.mode_for("s1"), Mode::Default);
        assert_eq!(g.mode_for("s2"), Mode::BypassPermissions);
        assert!(!g.confirm("s1", "x", "", false, None).await, "asks (no answer -> timeout -> no)");
        assert!(g.confirm("s2", "x", "", false, None).await);
        assert!(!g.confirm("s2", &format!("{DESTRUCTIVE_PREFIX}: MCP tool t"), "", false, None).await);
        assert!(is_always_ask(&format!("{DESTRUCTIVE_PREFIX}: MCP tool t"), &GatesConfig::default()));
        let d = ApprovalGate::new(Some(Mode::Default), None, GatesConfig::default(), bus);
        assert_eq!(d.note_isolation("s1", false), None);
    }

    #[tokio::test]
    async fn cc2_19_5_comment_on_yes_and_no_and_invisible_shown() {
        let bus = EventBus::new(100);
        let gate = Arc::new(ApprovalGate::new(Some(Mode::Default), None, GatesConfig::default(), bus.clone()));
        for (ans, ok, note) in [(json!({"approved": false, "comment": " use trash instead "}), false, Some("use trash instead")),
                                (json!({"approved": true, "comment": "only the logs"}), true, Some("only the logs")),
                                (json!({"approved": false}), false, None)] {
            let g2 = gate.clone();
            let t = tokio::spawn(async move { g2.confirm_noted("chat", "destructive command: rm\u{202e}x", "rm a\u{200b}b", false, None).await });
            let rid = loop {
                if let Some(r) = gate.pending_for("chat").first().cloned() {
                    break r;
                }
                tokio::task::yield_now().await;
            };
            assert_eq!(gate.kind_of(&rid), Some("confirm"));
            assert!(gate.resolve(&rid, ans, Some("chat")));
            let a = t.await.unwrap();
            assert_eq!((a.ok, a.comment.as_deref(), a.by_user), (ok, note, true));
        }
        let req = bus.history("chat").into_iter().find(|e| e["type"] == "approval_request").unwrap();
        assert_eq!(req["details"], "rm a⟨U+200B⟩b");
        assert!(req["action"].as_str().unwrap().contains("⟨U+202E⟩"));
        assert_eq!(req["comment_ok"], true);
        assert!(approved(&json!({"approved": "always"})));
        assert_eq!(answer_comment(&json!({"approved": true, "comment": "  "})), None);
        // dontAsk: nobody answered
        let d = ApprovalGate::new(Some(Mode::DontAsk), None, GatesConfig::default(), bus);
        assert!(!d.confirm_noted("s", "x", "", false, None).await.by_user);
    }

    #[test]
    fn needs_approval_no_short_circuit_rs_01() {
        let g = GatesConfig { require_approval_for: vec!["delete".into()], ..Default::default() };
        let mut args = Map::new();
        args.insert("cmd".into(), json!("curl https://example.com && rm -rf /"));
        let why = needs_approval("bash", &args, &g);
        assert!(why.as_deref().is_some_and(|w| w.starts_with("destructive command:")), "got {why:?}");
    }

    #[cfg(unix)]
    #[test]
    fn deletes_only_in_scratch_rejects_symlinks_and_wildcards_rs_03() {
        let dir = std::env::temp_dir().join(format!("arc-appr-rs03-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let scratch = dir.join("scratch");
        let outside = dir.join("outside");
        std::fs::create_dir_all(&scratch).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let link = scratch.join("escape");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        let sc = scratch.to_string_lossy();
        assert!(!deletes_only_in_scratch(&format!("cd {sc}/escape && rm -rf target"), &sc));
        assert!(!deletes_only_in_scratch(&format!("rm -rf {sc}/escape"), &sc));
        assert!(!deletes_only_in_scratch(&format!("cd {sc} && rm -rf *"), &sc));
        std::fs::write(scratch.join("ok.txt"), "hi").unwrap();
        assert!(deletes_only_in_scratch(&format!("rm -f {sc}/ok.txt"), &sc));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn ask_respects_session_mode_override_rs_15() {
        let bus = EventBus::new(100);
        // Global mode is Default (prompts), session override is DontAsk (does not prompt).
        let gate = ApprovalGate::new(Some(Mode::Default), Some(std::time::Duration::from_secs(1)), GatesConfig::default(), bus);
        gate.set_session_mode("s_dont_ask", Some(Mode::DontAsk));
        assert!(gate.ask("s_dont_ask", "proceed?", &[], false, "", "").await.is_none());
    }

    #[tokio::test]
    async fn critical_rm_prompt_counts_down_in_bypass_and_stops_after_three() {
        let bus = EventBus::new(100);
        let mut gate = ApprovalGate::new(Some(Mode::BypassPermissions), None, GatesConfig::default(), bus);
        gate.critical_countdown = Duration::from_millis(50);
        let why = format!("{CRITICAL_RM_WHY}: rm /x");
        for _ in 0..CRITICAL_RM_MAX_RUNOUTS {
            let a = tokio::time::timeout(Duration::from_secs(2), gate.confirm_noted("s1", &why, "rm /x", true, None))
                .await.expect("the countdown ends the wait");
            assert!(!a.ok && !a.by_user);
        }
        assert_eq!(gate.critical_runouts.lock().unwrap().get("s1").copied(), Some(3));
        // the fourth is denied at once (no prompt registered)
        assert!(!gate.confirm_noted("s1", &why, "rm /x", true, None).await.ok);
        assert!(gate.pending.lock().unwrap().is_empty());
        // a new user message starts the count over
        gate.new_user_message("s1");
        assert!(gate.critical_runouts.lock().unwrap().get("s1").is_none());
        // other forced prompts (ask rules) keep waiting without a countdown
        let other = tokio::time::timeout(Duration::from_millis(200),
            gate.confirm_noted("s1", "permission rule Bash(x) asks before this bash: x", "x", true, None)).await;
        assert!(other.is_err());
    }

    #[tokio::test]
    async fn headless_gate_fails_closed_without_blocking() {
        let bus = EventBus::new(100);
        // timeout is None: without headless(), a forced prompt would hang forever.
        let gate = ApprovalGate::new(Some(Mode::BypassPermissions), None, GatesConfig::default(), bus).headless();
        // Normal non-forced call auto-approves under BypassPermissions.
        assert!(gate.confirm("s1", "deletes files: rm foo", "rm foo", false, None).await);
        // Forced prompt (e.g. critical_rm / ask rule / must_ask) fails closed immediately instead of hanging.
        let forced = tokio::time::timeout(
            Duration::from_secs(1),
            gate.confirm_noted("s1", "removal of a critical path: rm /", "rm -rf /", true, None),
        ).await.expect("headless confirm must not deadlock");
        assert!(!forced.ok && !forced.by_user);
        // Interactive question returns None immediately even if session mode is Default.
        gate.set_session_mode("s1", Some(Mode::Default));
        let q = tokio::time::timeout(
            Duration::from_secs(1),
            gate.ask("s1", "continue?", &[], false, "", ""),
        ).await.expect("headless ask must not deadlock");
        assert!(q.is_none());
    }
}
