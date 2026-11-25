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
    ALWAYS_PREFIX.iter().any(|(c, p)| g.always_ask.iter().any(|a| a == c) && action.starts_with(&format!("{p}:")))
}

/// A confirm is approved only by true or an explicit yes.
pub fn approved(ans: &Value) -> bool {
    match ans {
        Value::Bool(b) => *b,
        Value::String(s) => YES.contains(&s.trim().to_lowercase().as_str()),
        _ => false,
    }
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
    let bad = |w: &str| w.is_empty() || w.contains(['$', '`', '~', '{', '\n']) || w.split(['/', '\\']).any(|c| c == "..");
    if cmd.contains("<<") || cmd.contains(['>', '<', '$', '`', '(', ')']) {
        return false;
    }
    let Some(segs) = shell::segments(cmd) else { return false };
    let (mut cwd_in, mut deleted) = (false, false);
    for seg in &segs {
        let prog = seg[0].as_str();
        let args: Vec<&str> = seg[1..].iter().map(String::as_str).collect();
        match prog {
            "cd" => {
                let [d] = args.as_slice() else { return false };
                if bad(d) || !d.starts_with('/') && !(d.len() > 2 && d.as_bytes()[1] == b':') {
                    return false;
                }
                cwd_in = inside(d);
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
                    if abs { if !inside(a) || norm(a) == root { return false; } } else if !cwd_in { return false; }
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
    if let Some(m) = destructive().find(&cmd) {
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
}

#[allow(non_upper_case_globals)]
impl Mode {
    pub const Interactive: Mode = Mode::Default;
    pub const AutoAllow: Mode = Mode::BypassPermissions;
    pub const DenyAll: Mode = Mode::DontAsk;

    /// A `permissions.default_mode` value; `manual` is Claude Code's alias of default (permission-modes.md:26). None for
    /// values this harness does not run (`auto`).
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim() {
            "" | "default" | "manual" | "interactive" => Some(Mode::Default),
            "acceptEdits" | "accept_edits" => Some(Mode::AcceptEdits),
            "plan" => Some(Mode::Plan),
            "dontAsk" | "dont_ask" | "deny_all" => Some(Mode::DontAsk),
            "bypassPermissions" | "bypass_permissions" | "auto_allow" => Some(Mode::BypassPermissions),
            _ => None,
        }
    }

    /// Someone can answer a prompt in this mode.
    pub fn prompts(self) -> bool {
        matches!(self, Mode::Default | Mode::AcceptEdits | Mode::Plan)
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

pub struct ApprovalGate {
    pub mode: Mode,
    /// None = no time limit (Agent SDK: approval callbacks can stay pending indefinitely); Stop still ends a wait.
    pub timeout: Option<Duration>,
    gates: GatesConfig,
    bus: Arc<EventBus>,
    pending: Mutex<HashMap<String, Pending>>,
    parent: Mutex<HashMap<String, String>>,
    always: Mutex<HashSet<(String, String)>>,
    /// P1: the "always" answers of each chat as Claude Code rule strings (`Bash(npm run *)`, `WebFetch(domain:h)`,
    /// `Edit`), session-only like Claude Code's session rules (permissions.md:29, 412)
    session_rules: Mutex<HashMap<String, Vec<String>>>,
}

fn rid() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..10].to_string()
}

impl ApprovalGate {
    pub fn new(mode: Option<Mode>, timeout: Option<Duration>, gates: GatesConfig, bus: Arc<EventBus>) -> Self {
        let mode = mode.unwrap_or(if std::env::var("ARCNAVE_AUTO_APPROVE").as_deref() == Ok("1") { Mode::BypassPermissions }
                                  else { Mode::Default });
        Self { mode, timeout, gates, bus, pending: Mutex::new(HashMap::new()), parent: Mutex::new(HashMap::new()),
               always: Mutex::new(HashSet::new()),
               session_rules: Mutex::new(HashMap::new()) }
    }

    pub fn needs_approval(&self, tool: &str, args: &Map<String, Value>) -> Option<String> {
        needs_approval(tool, args, &self.gates)
    }

    /// A subagent's approval events are also emitted on the session the user is watching.
    pub fn link(&self, child: &str, parent: &str) {
        if !child.is_empty() && !parent.is_empty() && child != parent {
            self.parent.lock().unwrap().insert(child.into(), parent.into());
        }
    }

    pub fn root(&self, session: &str) -> String {
        let p = self.parent.lock().unwrap();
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
        self.session_rules.lock().unwrap().get(&self.root(session)).cloned().unwrap_or_default()
    }

    pub fn always_allowed(&self, session: &str, kind: &str) -> bool {
        self.always.lock().unwrap().contains(&(self.root(session), kind.to_string()))
    }

    /// The root session that asked request `rid` (the API checks that its owner answers).
    pub fn owner_of(&self, rid: &str) -> Option<String> {
        self.pending.lock().unwrap().get(rid).map(|p| p.root.clone())
    }

    fn register(&self, session: &str, kind: &'static str) -> (String, oneshot::Receiver<Value>) {
        let (tx, rx) = oneshot::channel();
        let id = rid();
        self.pending.lock().unwrap().insert(id.clone(), Pending { tx: Some(tx), root: self.root(session), kind });
        (id, rx)
    }

    async fn wait(&self, id: &str, rx: oneshot::Receiver<Value>, on_timeout: Value) -> Value {
        let ans = match self.timeout {
            Some(t) => tokio::time::timeout(t, rx).await.ok().and_then(|r| r.ok()).unwrap_or(on_timeout.clone()),
            None => rx.await.unwrap_or(on_timeout.clone()),
        };
        self.pending.lock().unwrap().remove(id);
        ans
    }

    /// always_keys: what "always" would allow (kinds such as "edit", or bash command-prefix keys).
    pub async fn confirm(&self, session: &str, action: &str, details: &str, force: bool,
                         always_keys: Option<Vec<String>>) -> bool {
        if self.mode == Mode::BypassPermissions && !force && !is_always_ask(action, &self.gates) {
            self.bus.emit(session, "approval_auto", crate::data!("action" => action, "details" => details, "approved" => true));
            return true;
        }
        if self.mode == Mode::DontAsk {
            self.bus.emit(session, "approval_auto", crate::data!("action" => action, "details" => details, "approved" => false));
            return false;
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
        if let Some(k) = &always_keys {
            d.insert("allow_always".into(), json!(true));
            d.insert("always_keys".into(), json!(k));
        }
        self.emit(session, "approval_request", d);
        let ans = self.wait(&id, rx, json!(false)).await;
        let ok = approved(&ans);
        if ok && ans.as_str().map(|s| s.trim().to_lowercase() == "always").unwrap_or(false) {
            if let Some(keys) = always_keys {
                let root = self.root(session);
                let mut a = self.always.lock().unwrap();
                let mut sr = self.session_rules.lock().unwrap();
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
        self.emit(session, "approval_result", crate::data!("request_id" => id, "approved" => ok));
        ok
    }

    /// One question; any answer text is accepted. None when nobody can answer (not interactive) or on the timeout.
    pub async fn ask(&self, session: &str, question: &str, options: &[String], multi_select: bool, header: &str,
                     details: &str) -> Option<Value> {
        if !self.mode.prompts() {
            return None;
        }
        let (id, rx) = self.register(session, "question");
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
        let mut p = self.pending.lock().unwrap();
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
        self.pending.lock().unwrap().iter().filter(|(_, p)| p.root == root && p.tx.is_some())
            .map(|(k, _)| k.clone()).collect()
    }

    /// A stopped or evicted run: its waiting confirms become denials and its questions unanswered.
    pub fn cancel_session(&self, session: &str) -> usize {
        let root = self.root(session);
        let mut n = 0;
        for p in self.pending.lock().unwrap().values_mut() {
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
        assert_eq!(Mode::parse("auto"), None);
        assert!(Mode::AcceptEdits.prompts() && Mode::Plan.prompts() && !Mode::DontAsk.prompts() && !Mode::BypassPermissions.prompts());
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
                   format!("cd {sp}/answers && rm -rf old && ls"), format!("cd \"{sp}\" ; rm -- check*.py")] {
            assert!(deletes_only_in_scratch(&ok, sc), "{ok}");
        }
        // everything else still asks
        for no in [format!("rm -f check1.py"), format!("cd {sp} && rm -rf ../../x"), format!("cd {sp} && cd /d/work && rm -f a"),
                   format!("rm -rf {sp}"), format!("rm -f {sp}/../other.py"), format!("cd {sp} && rm -f $HOME/x"),
                   format!("cd {sp} && rm -f a && python x.py"), format!("cd {sp} && echo $(rm -rf /d) && rm a"),
                   format!("cd {sp} && rm -f a > /d/log"), format!("cd {sp} && ls | xargs rm -f"), format!("rm -f /d/arcnave/x"),
                   format!("cd {sp} && rm -f ~/x"), format!("cd {sp} && rm -i a"), format!("cd {sp}2 && rm -f a"),
                   format!("cd {sp} && ls")] {
            assert!(!deletes_only_in_scratch(&no, sc), "{no}");
        }
    }
}
