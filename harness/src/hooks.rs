//! Port of harness/hooks.py: deterministic trajectory-health hooks (stuck detector, re-check caps, error hints,
//! budgets, pushback, reasoning stall) and Claude Code's command-hook protocol (PreToolUse / PostToolUse / Stop).

use crate::config::Settings;
use crate::fixes::TimeNotes;
use crate::llm::py_dumps;
use crate::pystr::{splitlines, strip};
use crate::pytext::{py, pyfmt};
use crate::repetition::{py_re, RepetitionDetector};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub struct Intervention {
    pub name: String,
    pub note: String,
    pub control: String, // continue | finalize | stop
    pub effort_override: Option<String>,
    pub meta: Map<String, Value>,
}

impl Intervention {
    pub fn new(name: &str, note: &str, control: &str) -> Self {
        Self { name: name.into(), note: note.into(), control: control.into(), effort_override: None, meta: Map::new() }
    }
    fn with_meta(mut self, meta: Value) -> Self {
        if let Value::Object(m) = meta {
            self.meta = m;
        }
        self
    }
}

/// Tool name + the full arguments (Gemini CLI getToolCallKey). Python hashes it; equality is all that is used.
pub fn action_key(tool: &str, args: &Map<String, Value>) -> String {
    format!("{tool}:{}", py_dumps(&Value::Object(args.clone())))
}

/// The full result with only the run time dropped (OpenHands compares observation content).
pub fn result_key(result: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\[exit (\d+) in [\d.]+s\]").unwrap()).replace_all(result, "[exit $1]").into_owned()
}

pub const BENIGN_EXIT1: [&str; 8] = ["grep", "rg", "egrep", "fgrep", "find", "diff", "test", "["];
pub const BENIGN_EXIT1_GIT: [&str; 2] = ["diff", "grep"];

/// True when the command whose status bash returns is one whose exit 1 means "no match / differs / false".
pub fn benign_exit1(cmd: &str) -> bool {
    let parts: Vec<&str> = Regex::new(r"\|\||&&|;|\n").unwrap().split(cmd).collect();
    let seg = parts.iter().rev().find(|x| !strip(x).is_empty()).copied().unwrap_or("");
    let seg = strip(seg.rsplit('|').next().unwrap_or(""));
    let mut words: Vec<String> = crate::shell::shlex_tokens(seg)
        .unwrap_or_else(|_| seg.split_whitespace().map(String::from).collect());
    let assign = Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").unwrap();
    while words.first().is_some_and(|w| assign.is_match(w)) {
        words.remove(0);
    }
    let Some(w0) = words.first() else { return false };
    let w0 = w0.rsplit('/').next().unwrap_or("");
    if w0 == "git" {
        let rest: Vec<&String> = words[1..].iter().filter(|w| !w.starts_with('-')).collect();
        return rest.first().is_some_and(|r| BENIGN_EXIT1_GIT.contains(&r.as_str()));
    }
    BENIGN_EXIT1.contains(&w0)
}

pub struct HookState {
    pub max_wall_s: f64,
    pub deadline_s: f64,
    pub max_steps: i64,
    /// (action key, result key, tool error?) of the latest calls, newest last
    pub calls: VecDeque<(String, String, bool)>,
    stuck_window: usize,
    pub stuck_count: i64,
    pub verifications: i64,
    pub solve_active: bool,
    pub solve_runs: i64,
    pub root: bool,
    pub last_error: Option<String>,
    pub same_error: i64,
    pub steps: i64,
    pub tokens: i64,
    pub t0: Instant,
    pub effort_name: String,
    pub interventions: Vec<Intervention>,
    pub pushback_active: bool,
    pub last_reasoning_windows: VecDeque<HashSet<String>>,
    pub budget_warned: bool,
    pub next_reminder: f64,
    pub soft: bool,
    pub time: TimeNotes,
    pub rep: Option<RepetitionDetector>,
    /// A2: prompt + completion of the last model call of this message (what the model has already seen)
    pub seen_tokens: i64,
}

impl HookState {
    pub fn new(settings: &Settings, effort_name: &str, deadline_s: Option<f64>) -> Self {
        let b = &settings.budget;
        let max_wall_s = match deadline_s.filter(|d| *d != 0.0) {
            Some(d) => 30f64.max(d - (b.deadline_margin_min_s as f64).max(d * b.deadline_margin_frac)),
            None => b.max_wall_s.max(0) as f64,
        };
        let prof = settings.efforts.get(effort_name).map(|p| p.max_steps).unwrap_or(0);
        let max_steps = [b.max_steps, prof].into_iter().filter(|c| *c > 0).min().unwrap_or(0);
        Self { max_wall_s, deadline_s: deadline_s.unwrap_or(0.0), max_steps, calls: VecDeque::new(),
               stuck_window: b.stuck_window.max(0) as usize, stuck_count: 0, verifications: 0, solve_active: false,
               solve_runs: 0, root: true, last_error: None, same_error: 0, steps: 0, tokens: 0, t0: Instant::now(),
               effort_name: effort_name.into(), interventions: vec![], pushback_active: false,
               last_reasoning_windows: VecDeque::new(), budget_warned: false, next_reminder: b.budget_reminder_interval,
               soft: false, time: TimeNotes::new(), rep: None, seen_tokens: 0 }
    }

    fn push_call(&mut self, c: (String, String, bool)) {
        if self.stuck_window == 0 {
            return; // deque(maxlen=0) keeps nothing
        }
        self.calls.push_back(c);
        while self.calls.len() > self.stuck_window {
            self.calls.pop_front();
        }
    }
}

fn error_hints() -> &'static Vec<(Regex, String)> {
    static H: OnceLock<Vec<(Regex, String)>> = OnceLock::new();
    H.get_or_init(|| {
        let v: Vec<(String, String)> = serde_json::from_str(py("hooks._ERROR_HINTS")).unwrap();
        v.into_iter().map(|(p, h)| (Regex::new(&p).unwrap(), h)).collect()
    })
}

pub struct Hooks {
    pub s: HookState,
    settings: Arc<Settings>,
}

fn pct(f: f64) -> i64 {
    (f * 100.0) as i64
}

impl Hooks {
    pub fn new(settings: Arc<Settings>, state: HookState) -> Self {
        Self { s: state, settings }
    }

    fn wall(&self) -> f64 {
        self.s.t0.elapsed().as_secs_f64()
    }

    /// Steps / wall time / weighted tokens: over the limit -> stop (tools removed); at 85 % one warning that keeps the
    /// tools; before that a reminder every reminder_interval of the budget.
    pub fn before_step(&mut self) -> Option<Intervention> {
        let b = self.settings.budget.clone();
        let wall = self.wall();
        let s = &mut self.s;
        s.steps += 1;
        let f_steps = if s.max_steps != 0 { s.steps as f64 / s.max_steps as f64 } else { 0.0 };
        let f_wall = if s.max_wall_s != 0.0 { wall / s.max_wall_s.max(1.0) } else { 0.0 };
        let f_tok = if b.max_total_tokens != 0 { s.tokens as f64 / b.max_total_tokens as f64 } else { 0.0 };
        let used = f_steps.max(f_wall).max(f_tok);
        let meta = json!({"steps": s.steps, "wall": (wall * 10.0).round() / 10.0, "tokens": s.tokens,
                          "used": (used * 1000.0).round() / 1000.0});
        let (soft_used, basis) = if s.soft { (f_steps.max(f_wall), "steps / time") } else { (used, "steps / time / tokens") };
        if used > 1.0 {
            let iv = Intervention::new("budget_stop", py("prompts.BUDGET_STOP_NOTE"), "stop").with_meta(meta);
            s.interventions.push(iv.clone());
            return Some(iv);
        }
        if !b.budget_notes {
            return None;
        }
        if used >= 0.85 && !s.budget_warned {
            s.budget_warned = true;
            let iv = Intervention::new("budget_warn", &pyfmt(crate::pytext::py_fx("prompts.BUDGET_WARN_NOTE", self.settings.fixes.budget_context_fixes), &[("pct", pct(used).into())]), "continue")
                .with_meta(meta);
            s.interventions.push(iv.clone());
            return Some(iv);
        }
        // the soft reminder names steps / time only (tokens show at the 85 % warning and the stop)
        let step = b.budget_reminder_interval;
        if step > 0.0 && soft_used < 0.85 && soft_used >= s.next_reminder {
            s.next_reminder = ((soft_used / step) as i64 + 1) as f64 * step;
            return Some(Intervention::new("budget_note", &pyfmt(py("prompts.BUDGET_NOTE"),
                &[("pct", pct(soft_used).into()), ("basis", basis.into())]), "continue").with_meta(meta));
        }
        None
    }

    /// fixes-v1 A: time notes (50/75 non-blocking, 90 % blocking).
    pub fn soft_notes(&mut self) -> Vec<Intervention> {
        if !self.settings.budget.budget_notes {
            return vec![];
        }
        let wall = self.wall();
        let s = &mut self.s;
        let due = if s.max_wall_s != 0.0 { s.time.due(wall, s.max_wall_s) } else { None };
        let Some((frac, note)) = due else { return vec![] };
        let iv = Intervention::new(if frac >= 0.9 { "time_90" } else { "time_note" }, &note, "continue")
            .with_meta(json!({"frac": frac, "wall": (wall * 10.0).round() / 10.0}));
        s.interventions.push(iv.clone());
        vec![iv]
    }

    /// The dispute rule covers the message that disputes, not the rest of the chat.
    pub fn on_user_message(&mut self, text: &str, had_prior_answer: bool) -> Option<Intervention> {
        static P: OnceLock<(Regex, Regex)> = OnceLock::new();
        let (push, work) = P.get_or_init(|| (py_re("hooks._PUSHBACK.re"), py_re("hooks._WORK_REQUEST.re")));
        let s = &mut self.s;
        s.pushback_active = false;
        s.verifications = 0;
        s.solve_active = false;
        s.solve_runs = 0;
        if had_prior_answer && push.is_match(text) && !work.is_match(text) {
            s.pushback_active = true;
            let mut iv = Intervention::new("pushback", py("prompts.PUSHBACK_NOTE"), "continue");
            iv.effort_override = Some("medium".into());
            s.interventions.push(iv.clone());
            return Some(iv);
        }
        None
    }

    /// Re-check caps: after a dispute every bash call counts; with neet-solver loaded, bash runs count.
    pub fn before_tool(&mut self, tool: &str) -> Option<Intervention> {
        let b = &self.settings.budget;
        let s = &mut self.s;
        if tool == "bash" && s.solve_active && !s.pushback_active && b.max_solve_runs != 0 {
            s.solve_runs += 1;
            if s.solve_runs > b.max_solve_runs {
                let iv = Intervention::new("solve_cap", &pyfmt(py("prompts.SOLVE_CAP_NOTE"), &[("n", (s.solve_runs - 1).into())]), "finalize")
                    .with_meta(json!({"solve_runs": s.solve_runs}));
                s.interventions.push(iv.clone());
                return Some(iv);
            }
            return None;
        }
        if !(s.pushback_active && tool == "bash") {
            return None;
        }
        s.verifications += 1;
        if s.verifications > b.max_verifications {
            let iv = Intervention::new("verify_cap", &pyfmt(py("prompts.VERIFY_CAP_NOTE"), &[("n", (s.verifications - 1).into())]), "finalize")
                .with_meta(json!({"verifications": s.verifications}));
            s.interventions.push(iv.clone());
            return Some(iv);
        }
        None
    }

    /// OpenHands scenarios 1-2.
    fn stuck(&self) -> Option<String> {
        let calls: Vec<&(String, String, bool)> = self.s.calls.iter().collect();
        let b = &self.settings.budget;
        let n = b.stuck_action_observation.max(0) as usize;
        let last = calls.last()?;
        if calls.len() >= n && calls[calls.len() - n..].iter().all(|c| c.0 == last.0 && c.1 == last.1) {
            return Some(format!("same call and same result {n} times in a row"));
        }
        let streak = calls.iter().rev().take_while(|c| c.0 == last.0 && c.2).count() as i64;
        if streak > b.stuck_action_error {
            return Some(format!("same call failed with a tool error {streak} times in a row"));
        }
        None
    }

    pub fn after_tool(&mut self, tool: &str, args: &Map<String, Value>, result: &str) -> Option<Intervention> {
        let b = self.settings.budget.clone();
        let name_arg = match args.get("name") {
            Some(Value::String(s)) => s.clone(),
            None | Some(Value::Null) => String::new(),
            Some(v) => py_dumps(v),
        };
        if tool == "load_skill" && self.s.root && strip(&name_arg) == "neet-solver" && !result.starts_with("[error]") {
            self.s.solve_active = true;
        }
        self.s.push_call((action_key(tool, args), result_key(result), result.starts_with("[error]")));
        if let Some(detail) = self.stuck() {
            let s = &mut self.s;
            s.stuck_count += 1;
            let meta = json!({"tool": tool, "detail": detail, "count": s.stuck_count});
            let iv = if s.stuck_count == 1 {
                Intervention::new("loop_warn", &pyfmt(py("prompts.LOOP_NOTE"), &[("tool", tool.into()), ("detail", detail.clone().into())]), "continue")
            } else {
                Intervention::new("loop_stop", &pyfmt(py("prompts.LOOP_STOP_NOTE"), &[("tool", tool.into()), ("detail", detail.clone().into())]), "finalize")
            }.with_meta(meta);
            s.interventions.push(iv.clone());
            return Some(iv);
        }
        let head: String = result.chars().take(4000).collect();
        let ran = tool == "bash";
        static E: OnceLock<(Regex, Regex)> = OnceLock::new();
        let (exit_rx, err_rx) = E.get_or_init(|| (Regex::new(r"\[exit [1-9]\d*").unwrap(),
            Regex::new(r"(\w+Error[^\n]*|No such file[^\n]*|Permission denied[^\n]*|TIMEOUT[^\n]*|\[error\][^\n]*)").unwrap()));
        let first60: String = head.chars().take(60).collect();
        let mut err = None;
        if (first60.contains("[error]") || (ran && (exit_rx.is_match(&head) || head.contains("Traceback"))))
            && !self.benign(tool, args, result) {
            let e = match err_rx.captures(&head) {
                Some(c) => c[1].to_string(),
                None => splitlines(&head).last().map(|s| s.to_string()).unwrap_or_default(),
            };
            err = Some(e.chars().take(200).collect::<String>());
        }
        let s = &mut self.s;
        let Some(err) = err else {
            s.same_error = 0;
            s.last_error = None;
            return None;
        };
        // Fix (H2): compared without the run time, as result_key does: bash writes "[exit 124 TIMEOUT in 30.0s]", so two
        // identical timeouts never matched in Python and never got the timeout hint
        static T: OnceLock<Regex> = OnceLock::new();
        let t_rx = T.get_or_init(|| Regex::new(r" in [\d.]+s\]").unwrap());
        let p80 = |x: &str| t_rx.replace_all(x, "]").chars().take(80).collect::<String>();
        if s.last_error.as_deref().is_some_and(|l| !l.is_empty() && p80(l) == p80(&err)) {
            s.same_error += 1;
        } else {
            s.same_error = 1;
        }
        s.last_error = Some(err.clone());
        if s.same_error >= b.same_error_repeats {
            let hint = error_hints().iter().find(|(rx, _)| rx.is_match(&err)).map(|(_, h)| h.as_str())
                .unwrap_or("change approach; do not retry the identical command");
            let iv = Intervention::new("error_hint", &pyfmt(py("prompts.ERROR_NOTE"),
                &[("n", s.same_error.into()), ("error", err.chars().take(120).collect::<String>().into()), ("hint", hint.into())]), "continue");
            s.interventions.push(iv.clone());
            return Some(iv);
        }
        None
    }

    /// A bash result whose only failure sign is exit 1 from grep / rg / find / diff / test / [ / git diff / git grep.
    pub fn benign(&self, tool: &str, args: &Map<String, Value>, result: &str) -> bool {
        if tool != "bash" || !self.settings.fixes.bash_benign_exit1 {
            return false;
        }
        if result.starts_with("[error]") || result.contains("Traceback") {
            return false;
        }
        let codes: Vec<(String, String)> = Regex::new(r"\[exit (\d+)( TIMEOUT)?").unwrap().captures_iter(result)
            .map(|c| (c[1].to_string(), c.get(2).map(|m| m.as_str().to_string()).unwrap_or_default())).collect();
        let cmd = match args.get("cmd") {
            Some(Value::String(s)) => s.clone(),
            None | Some(Value::Null) => String::new(),
            Some(v) => py_dumps(v),
        };
        codes.last().is_some_and(|c| c.0 == "1" && c.1.is_empty()) && benign_exit1(&cmd)
    }

    /// True when the thinking stream repeats itself (5-gram overlap). Fix (H1): indented code lines count as
    /// structured, as the comment in Python meant (its check ran after lstrip(), so "    " and "\t" never matched).
    pub fn on_reasoning_chunk(&mut self, window_text: &str) -> bool {
        let lines: Vec<&str> = splitlines(window_text).into_iter().filter(|l| !strip(l).is_empty()).collect();
        let structured = lines.iter().filter(|l| {
            let ls = l.trim_start_matches(crate::pystr::isspace);
            ["|", "```", "- ", "* "].iter().any(|p| ls.starts_with(p)) || l.starts_with("    ") || l.starts_with('\t') || l.contains('|')
        }).count();
        if !lines.is_empty() && structured as f64 / lines.len() as f64 >= 0.5 {
            self.push_window(HashSet::new());
            return false;
        }
        let toks: Vec<&str> = window_text.split(crate::pystr::isspace).filter(|t| !t.is_empty()).collect();
        let total = toks.len().saturating_sub(4);
        if total < 60 {
            return false;
        }
        let grams: HashSet<String> = (0..total).map(|i| toks[i..i + 5].join(" ")).collect();
        let mut stalled = (grams.len() as f64 / total as f64) < 0.5;
        if !stalled {
            for prev in &self.s.last_reasoning_windows {
                if !prev.is_empty() && grams.intersection(prev).count() as f64 / grams.len().max(1) as f64 >= 0.6 {
                    stalled = true;
                    break;
                }
            }
        }
        self.push_window(grams);
        stalled
    }

    fn push_window(&mut self, g: HashSet<String>) {
        self.s.last_reasoning_windows.push_back(g);
        while self.s.last_reasoning_windows.len() > 4 {
            self.s.last_reasoning_windows.pop_front();
        }
    }

    pub fn new_stream(&mut self) {
        self.s.rep = Some(RepetitionDetector::new());
    }

    pub fn on_reasoning_delta(&mut self, text: &str) -> bool {
        self.s.rep.get_or_insert_with(RepetitionDetector::new).feed(text)
    }

    pub fn add_tokens(&mut self, n: i64) {
        self.s.tokens += n;
    }

    /// Budget accounting with prefill weights: the cached prefix counts at cached_prompt_weight.
    pub fn add_usage(&mut self, prompt: i64, completion: i64, cached: i64) -> i64 {
        let cached = cached.min(prompt).max(0);
        let n = if self.settings.fixes.budget_context_fixes {
            // A2 (Task budgets, "worked example: budget counting across requests"): the budget counts what the model
            // sees that is new (its generated tokens and content it has not seen before), not the history re-sent on
            // every request. First call of a message: the part the server had not cached; later calls: the growth of
            // the prompt since the previous call's prompt + output (tool results, notes). A shrink (compaction) adds 0.
            let fresh = if self.s.seen_tokens == 0 { prompt - cached } else { prompt - self.s.seen_tokens };
            self.s.seen_tokens = prompt + completion;
            completion + fresh.max(0)
        } else {
            (completion as f64 + (prompt - cached) as f64 + cached as f64 * self.settings.budget.cached_prompt_weight) as i64
        };
        self.s.tokens += n;
        n
    }

    /// A8 (compaction threshold, "understanding usage"): a summarizer call is a sampling step of its own; the summary
    /// it writes is new content for the model, so its output counts against the budget.
    pub fn add_aux_output(&mut self, completion: i64) -> i64 {
        let n = completion.max(0);
        self.s.tokens += n;
        n
    }
}

// ---------------------------------------------------------------- command hooks
pub const HOOK_OUTPUT_MAX: usize = 10_000;
pub const HOOK_PREVIEW: usize = 2_000;
const FAIL_OPEN_EVENTS: [&str; 2] = ["Stop", "SubagentStop"];

/// CLAUDE_CODE_STOP_HOOK_BLOCK_CAP raises the number of Stop-hook blocks in a row (default 8).
pub fn stop_block_cap(default: i64) -> i64 {
    std::env::var("CLAUDE_CODE_STOP_HOOK_BLOCK_CAP").ok().and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|n| *n > 0).unwrap_or(default)
}

#[derive(Debug, Default, Clone)]
pub struct HookResult {
    pub blocked: bool,
    pub reason: String,
    pub context: Vec<String>,
    pub runs: Vec<Value>,
    pub ask: bool,
    pub ask_reason: String,
}

pub struct CommandHooks {
    pub config: std::collections::BTreeMap<String, Vec<Value>>,
    pub session_id: String,
    pub cwd: String,
    pub transcript_path: String,
    pub data_dir: String,
    spill_n: usize,
}

/// Run `command` in the host shell with `stdin`; (exit code, stdout, stderr). -1 when it cannot start or times out;
/// the whole tree is killed at the timeout.
pub fn exec_hook(command: &str, stdin: &str, timeout: Duration) -> (i32, String, String) {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let mut c = if cfg!(windows) {
        let mut c = Command::new("cmd");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.arg("/C").raw_arg(format!("\"{command}\"")); // as Python's shell=True: cmd.exe /c "<command>"
        }
        c
    } else {
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg(command);
        c
    };
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        Err(e) => return (-1, String::new(), format!("hook failed to start: {e}")),
    };
    let job = crate::sandbox::Job::new().filter(|j| j.assign(&child));
    let mut sin = child.stdin.take();
    let data = stdin.as_bytes().to_vec();
    std::thread::spawn(move || {
        if let Some(s) = sin.as_mut() {
            let _ = s.write_all(&data);
        }
        drop(sin);
    });
    let reader = |mut r: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut b = vec![];
        let _ = r.read_to_end(&mut b);
        b
    });
    let (to, te) = (reader(Box::new(child.stdout.take().unwrap())), reader(Box::new(child.stderr.take().unwrap())));
    let t0 = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st.code().unwrap_or(-1)),
            Ok(None) if t0.elapsed() >= timeout => {
                crate::sandbox::kill_tree(&mut child, &[], job.as_ref());
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return (-1, String::new(), format!("hook failed: {e}")),
        }
    };
    let join = |t: std::thread::JoinHandle<Vec<u8>>| {
        let t1 = Instant::now();
        while !t.is_finished() && t1.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        if t.is_finished() { String::from_utf8_lossy(&t.join().unwrap_or_default()).into_owned() } else { String::new() }
    };
    let (out, err) = (join(to), join(te));
    match code {
        Some(c) => (c, out, err),
        None => (-1, String::new(), format!("hook timed out after {:.0}s", timeout.as_secs_f64())),
    }
}

impl CommandHooks {
    pub fn new(config: std::collections::BTreeMap<String, Vec<Value>>, session_id: &str, cwd: &str, transcript_path: &str,
               data_dir: &str) -> Self {
        Self { config, session_id: session_id.into(), cwd: cwd.into(), transcript_path: transcript_path.into(),
               data_dir: data_dir.into(), spill_n: 0 }
    }

    pub fn active(&self, event: &str) -> bool {
        self.config.get(event).is_some_and(|v| !v.is_empty())
    }

    fn matches(matcher: Option<&Value>, tool_name: Option<&str>) -> bool {
        let m = match matcher {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(v) => py_dumps(v),
        };
        let Some(t) = tool_name else { return true };
        if m.is_empty() || m == "*" {
            return true;
        }
        match Regex::new(&format!("^(?:{m})$")) {
            Ok(r) => r.is_match(t),
            Err(_) => m == t,
        }
    }

    pub fn commands(&self, event: &str, tool_name: Option<&str>) -> Vec<Map<String, Value>> {
        let mut out = vec![];
        for entry in self.config.get(event).into_iter().flatten() {
            let Some(e) = entry.as_object() else { continue };
            if !Self::matches(e.get("matcher"), tool_name) {
                continue;
            }
            for h in e.get("hooks").and_then(Value::as_array).into_iter().flatten() {
                if let Some(h) = h.as_object() {
                    let ty = h.get("type").and_then(Value::as_str).unwrap_or("command");
                    if ty == "command" && !crate::llm::is_falsy(h.get("command")) {
                        out.push(h.clone());
                    }
                }
            }
        }
        out
    }

    /// Hook text over HOOK_OUTPUT_MAX characters goes to <data_dir>/spill/<session>/, the model gets a preview.
    fn cap(&mut self, text: &str, event: &str) -> String {
        let n = text.chars().count();
        if n <= HOOK_OUTPUT_MAX {
            return text.to_string();
        }
        self.spill_n += 1;
        let rel = format!("{}/hook-{:03}-{event}.txt", self.session_id, self.spill_n);
        let p = std::path::Path::new(&self.data_dir).join("spill").join(&rel);
        let where_ = match p.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| std::fs::write(&p, text)) {
            Ok(_) => format!("saved to /spill/{rel}; read it with read(path='/spill/{rel}', offset=..., limit=...)"),
            Err(e) => format!("could not be saved ({:?})", e.kind()),
        };
        format!("{}\n...\n[hook output capped: {n} characters, showing the first {HOOK_PREVIEW}. Full output {where_}]",
                text.chars().take(HOOK_PREVIEW).collect::<String>())
    }

    pub async fn run(&mut self, event: &str, tool_name: Option<&str>, fields: Map<String, Value>) -> HookResult {
        let mut res = HookResult::default();
        let cmds = self.commands(event, tool_name);
        if cmds.is_empty() {
            return res;
        }
        let mut payload = Map::new();
        payload.insert("session_id".into(), json!(self.session_id));
        payload.insert("transcript_path".into(), json!(self.transcript_path));
        payload.insert("cwd".into(), json!(self.cwd));
        payload.insert("hook_event_name".into(), json!(event));
        if let Some(t) = tool_name {
            payload.insert("tool_name".into(), json!(t));
        }
        payload.extend(fields);
        let stdin = py_dumps(&Value::Object(payload));
        let (mut reasons, mut asks) = (vec![], vec![]);
        for h in cmds {
            let command = match &h["command"] {
                Value::String(s) => s.clone(),
                v => py_dumps(v),
            };
            // Python float(h.get("timeout") or 60) raised on a non-number; a bad value is 60 here
            let timeout = h.get("timeout").and_then(|t| t.as_f64().or_else(|| t.as_str().and_then(|s| s.trim().parse().ok())))
                .filter(|t| *t > 0.0).unwrap_or(60.0);
            let (cmd2, stdin2) = (command.clone(), stdin.clone());
            let (code, out, err) = tokio::task::spawn_blocking(move || exec_hook(&cmd2, &stdin2, Duration::from_secs_f64(timeout)))
                .await.unwrap_or((-1, String::new(), "hook failed: worker panicked".into()));
            let mut rec = Map::new();
            rec.insert("event".into(), json!(event));
            rec.insert("command".into(), json!(command.chars().take(200).collect::<String>()));
            rec.insert("exit".into(), json!(code));
            let mut failure = String::new();
            if code == 2 {
                res.blocked = true;
                let e = strip(&err);
                reasons.push(if e.is_empty() { "blocked by a hook (no reason given)".to_string() } else { e.to_string() });
            } else if code == 0 {
                let mut data: Option<Map<String, Value>> = None;
                if strip(&out).starts_with('{') {
                    match serde_json::from_str::<Value>(&out) {
                        Ok(Value::Object(o)) => data = Some(o),
                        _ => failure = "its output is not valid JSON".into(),
                    }
                }
                if let Some(d) = data {
                    let hso = d.get("hookSpecificOutput").and_then(Value::as_object).cloned().unwrap_or_default();
                    let s_of = |v: Option<&Value>| match v {
                        None | Some(Value::Null) => String::new(),
                        Some(Value::String(s)) => s.clone(),
                        Some(v) => py_dumps(v),
                    };
                    let truthy = |v: Option<&Value>| !crate::llm::is_falsy(v);
                    if d.get("decision").and_then(Value::as_str) == Some("block") || hso.get("permissionDecision").and_then(Value::as_str) == Some("deny") {
                        res.blocked = true;
                        let r = [d.get("reason"), hso.get("permissionDecisionReason")].into_iter().find(|v| truthy(*v)).flatten();
                        reasons.push(r.map(|v| s_of(Some(v))).unwrap_or_else(|| "blocked by a hook (no reason given)".into()));
                    } else if event == "PreToolUse" && hso.get("permissionDecision").and_then(Value::as_str) == Some("ask") {
                        let r = [hso.get("permissionDecisionReason"), d.get("reason")].into_iter().find(|v| truthy(*v)).flatten();
                        asks.push(r.map(|v| s_of(Some(v))).unwrap_or_default());
                    }
                    for c in [d.get("additionalContext"), hso.get("additionalContext")] {
                        if truthy(c) {
                            res.context.push(s_of(c));
                        }
                    }
                }
            } else {
                let e = strip(&err);
                failure = if code == -1 {
                    splitlines(e).first().map(|l| l.chars().take(300).collect()).unwrap_or_else(|| "no stderr".into())
                } else {
                    format!("exit code {code}")
                };
                rec.insert("stderr".into(), json!(e.chars().take(500).collect::<String>()));
            }
            if !failure.is_empty() {
                rec.insert("failed".into(), json!(failure));
                let on_fail = h.get("onFailure").and_then(Value::as_str).unwrap_or("continue").to_lowercase();
                if on_fail == "block" && !FAIL_OPEN_EVENTS.contains(&event) {
                    let name: String = command.chars().take(80).collect();
                    res.blocked = true;
                    if code == -1 && err.starts_with("hook timed out") {
                        reasons.push(format!("Hook \"{name}\" timed out after {timeout:.0}s; blocking because onFailure is \"block\""));
                    } else {
                        reasons.push(format!("Hook \"{name}\" failed; blocking because onFailure is \"block\": {failure}"));
                    }
                }
            }
            res.runs.push(Value::Object(rec));
        }
        res.reason = self.cap(&reasons.join("\n"), event);
        if !asks.is_empty() && !res.blocked {
            res.ask = true;
            let a: Vec<String> = asks.into_iter().filter(|a| !a.is_empty()).collect();
            res.ask_reason = self.cap(&a.join("\n"), event);
        }
        let ctx = std::mem::take(&mut res.context);
        res.context = ctx.iter().map(|c| self.cap(c, event)).collect();
        res
    }
}

#[cfg(test)]
mod tests;
