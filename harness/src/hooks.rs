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
use std::sync::atomic::{AtomicBool, Ordering};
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
    pub early_deliverable_pacing_issued: bool,
    pub deadline_pacing_issued: bool,
    pub final_save_pacing_issued: bool,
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
            Some(d) => {
                // Keep wrap-up margin proportional on short deadlines (deadline_margin_frac, min 10s)
                // while preserving deadline_margin_min_s on longer deadlines (>= 5x min margin).
                let margin = if d >= (b.deadline_margin_min_s as f64) * 5.0 {
                    (b.deadline_margin_min_s as f64).max(d * b.deadline_margin_frac)
                } else {
                    (d * b.deadline_margin_frac).max(10.0)
                };
                30f64.max(d - margin)
            }
            None => b.max_wall_s.max(0) as f64,
        };
        let prof = settings.efforts.get(effort_name).map(|p| p.max_steps).unwrap_or(0);
        let max_steps = [b.max_steps, prof].into_iter().filter(|c| *c > 0).min().unwrap_or(0);
        Self { max_wall_s, deadline_s: deadline_s.unwrap_or(0.0), max_steps, calls: VecDeque::new(),
               stuck_window: b.stuck_window.max(0) as usize, stuck_count: 0, verifications: 0, solve_active: false,
               solve_runs: 0, root: true, last_error: None, same_error: 0, steps: 0, tokens: 0, t0: Instant::now(),
               effort_name: effort_name.into(), interventions: vec![], pushback_active: false,
               last_reasoning_windows: VecDeque::new(), budget_warned: false, early_deliverable_pacing_issued: false, deadline_pacing_issued: false, final_save_pacing_issued: false,
               next_reminder: b.budget_reminder_interval,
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
        if b.token_countdown && b.max_total_tokens > 0 && s.steps > 1 {
            // P0-A token-budget-countdown (W050-5, BUILD-01-18): with the switch on, a running count of the budget
            // left after each step, so the model paces the work and finishes before the stop. Off by default:
            // "budget countdowns rendered into context can cause premature wrap-up" (GH1-20-77, W045-20).
            let left = (b.max_total_tokens - s.tokens).max(0);
            return Some(Intervention::new("budget_countdown", &format!("[Token budget: about {left} of {} tokens left for this message.]",
                b.max_total_tokens), "continue").with_meta(meta));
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

    /// The hard wall the pacing cues count down to: the caller's task deadline when one is set, otherwise the
    /// configured `budget.max_wall_s` (the run is stopped there just the same). Bug from logs (OmegaUse
    /// officeval_009/016/008 and TB2 circuit-fibsqrt, llm-inference-batching-scheduler, arc/qwen dev): the bench
    /// sets only `max_wall_s`, so neither cue ever fired and every run hit the wall still exploring, with no
    /// deliverable written. `None` when there is no wall at all.
    fn pacing_horizon(&self) -> Option<f64> {
        if self.s.max_wall_s <= 0.0 {
            return None;
        }
        Some(if self.s.deadline_s > 0.0 { self.s.deadline_s } else { self.s.max_wall_s })
    }

    /// One-shot non-blocking pacing cue when a finite task deadline (`deadline_s > 0`) is active,
    /// `budget_notes` is disabled, 40% of `max_wall_s` has elapsed, and no deliverable file has
    /// been written or edited yet (`files_written == 0`). Helps prevent time-boxed runs from
    /// spending most of the budget in exploration or scratch prototypes before writing the real output.
    pub fn early_deliverable_pacing_note(&mut self, files_written: usize) -> Option<Intervention> {
        if self.settings.budget.budget_notes || self.s.early_deliverable_pacing_issued || files_written > 0 {
            return None;
        }
        let Some(horizon) = self.pacing_horizon() else { return None };
        let wall = self.wall();
        if wall < self.s.max_wall_s * 0.40 || wall >= self.s.max_wall_s * 0.65 {
            return None;
        }
        self.s.early_deliverable_pacing_issued = true;
        let rem = (horizon - wall).max(1.0).round() as i64;
        let iv = Intervention::new(
            "early_deliverable_pacing",
            &format!(
                "[Harness note] About {rem}s remain before the task deadline and no deliverable file has been written yet. If the requested output does not exist yet, move from exploration/scratch work to writing the main deliverable file directly now so you leave enough time to verify and fix any issues."
            ),
            "continue",
        )
        .with_meta(json!({"wall": (wall * 10.0).round() / 10.0, "deadline_s": horizon, "files_written": files_written}));
        self.s.interventions.push(iv.clone());
        Some(iv)
    }

    /// One-shot non-blocking pacing cue when a finite task deadline (`deadline_s > 0`) is active
    /// and `budget_notes` is disabled (so `TimeNotes` does not fire). Triggers once at 65% of
    /// `max_wall_s` so time-boxed runs assemble and verify their main deliverable before wrap-up.
    pub fn deadline_pacing_note(&mut self) -> Option<Intervention> {
        if self.settings.budget.budget_notes || self.s.deadline_pacing_issued {
            return None;
        }
        let Some(horizon) = self.pacing_horizon() else { return None };
        let wall = self.wall();
        if wall < self.s.max_wall_s * 0.65 || wall >= self.s.max_wall_s {
            return None;
        }
        self.s.deadline_pacing_issued = true;
        let rem = (horizon - wall).max(1.0).round() as i64;
        let iv = Intervention::new(
            "deadline_pacing",
            &format!(
                "[Harness note] About {rem}s remain before the task deadline. Assemble, build, and verify a complete working deliverable now (run the real build command, tests, or `check_page` for visual/UI outputs), fix any defects, and remove temporary scratch/install artifacts before finishing."
            ),
            "continue",
        )
        .with_meta(json!({"wall": (wall * 10.0).round() / 10.0, "deadline_s": horizon}));
        self.s.interventions.push(iv.clone());
        Some(iv)
    }

    /// One-shot late cue at 85% of `max_wall_s` (same conditions as `deadline_pacing_note`). Bug from logs (OmegaUse dev
    /// officeval_030, arc/qwen 2026-12-05, run 2e835b): the finished document sat in /tmp/workbuild while the model ran
    /// a third audit pass; the wall came before "then install to /work" and the task scored 0. The 65% cue says to
    /// build and verify, not to put the result where the task asks for it. Source: Anthropic "context awareness"
    /// (Claude is told the budget left as it works, so it can wrap up before the limit) and the Codex prompt (keep
    /// going until the task is resolved: the deliverable in place is the resolution).
    pub fn final_save_pacing_note(&mut self) -> Option<Intervention> {
        if self.settings.budget.budget_notes || self.s.final_save_pacing_issued {
            return None;
        }
        let Some(horizon) = self.pacing_horizon() else { return None };
        let wall = self.wall();
        if wall < self.s.max_wall_s * 0.85 || wall >= self.s.max_wall_s {
            return None;
        }
        self.s.final_save_pacing_issued = true;
        let rem = (horizon - wall).max(1.0).round() as i64;
        let iv = Intervention::new(
            "final_save_pacing",
            &format!(
                "[Harness note] About {rem}s remain before the task deadline. If the finished output is not yet at the path the task asks for (for example it is still in a scratch or /tmp folder), save or copy it there now, before any further checks. Use the time left only for one quick check and the final answer."
            ),
            "continue",
        )
        .with_meta(json!({"wall": (wall * 10.0).round() / 10.0, "deadline_s": horizon}));
        self.s.interventions.push(iv.clone());
        Some(iv)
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
/// Source: hooks.md:291 - the events whose matcher filters the tool name (and whose input carries tool_name)
pub const TOOL_EVENTS: [&str; 5] = ["PreToolUse", "PostToolUse", "PostToolUseFailure", "PermissionRequest", "PermissionDenied"];
/// Source: hooks.md:310 - no matcher support: the hook fires on every occurrence
const NO_MATCHER: [&str; 6] = ["UserPromptSubmit", "PostToolBatch", "Stop", "WorktreeCreate", "WorktreeRemove", "MessageDisplay"];
/// Source: hooks.md:841-842 - plain-text stdout on exit 0 becomes context Claude sees
const STDOUT_CONTEXT: [&str; 3] = ["UserPromptSubmit", "SessionStart", "PostModelSwitch"];
/// Source: hooks.md:826, 3037, 3800 - output and exit code ignored
const DISCARD_ALL: [&str; 2] = ["StopFailure", "SessionEnd"];
/// Source: hooks.md:2735, 3375, 3434, 3496, 3523 - systemMessage and continue are discarded
const DISCARD_SYS: [&str; 5] = ["Notification", "PreCompact", "PostCompact", "WorktreeCreate", "WorktreeRemove"];
/// Source: hooks.md:1047-1080 - exit 2 blocks the action on these events
const EXIT2_BLOCKS: [&str; 7] = ["PreToolUse", "UserPromptSubmit", "Stop", "SubagentStop", "PostToolBatch", "PreCompact", "PreModelSwitch"];
/// Source: hooks.md:1063-1064 - exit 2 shows stderr to Claude (the tool already ran)
const EXIT2_TO_CLAUDE: [&str; 2] = ["PostToolUse", "PostToolUseFailure"];
/// Source: hooks.md:1068-1075 - exit 2 shows stderr to the user only
const EXIT2_TO_USER: [&str; 5] = ["SubagentStart", "SessionStart", "SessionEnd", "PostCompact", "PostModelSwitch"];
/// Source: hooks.md:1213 - events that take a top-level `decision: "block"`
const DECISION_BLOCK: [&str; 7] = ["UserPromptSubmit", "PostToolUse", "PostToolUseFailure", "PostToolBatch", "Stop", "SubagentStop",
                                   "PreCompact"];
/// Source: hooks.md:1158-1164, 1217-1229, 3671 - events whose additionalContext does not reach Claude (no decision
/// control, or no context field)
const NO_CONTEXT: [&str; 10] = ["Notification", "SessionEnd", "StopFailure", "PreCompact", "PostCompact", "WorktreeCreate", "WorktreeRemove",
                                "PermissionRequest", "PermissionDenied", "PreModelSwitch"];
/// Source: hooks.md:4080-4096 - events that run `type: "prompt"` hooks
const PROMPT_EVENTS: [&str; 9] = ["PermissionDenied", "PostToolBatch", "PostToolUse", "PostToolUseFailure", "PreToolUse", "Stop",
                                  "SubagentStop", "UserPromptSubmit", "PermissionRequest"];
/// Source: hooks.md:837 - fields of a JSON output object (a line that sets one makes multi-line JSON a parse failure)
const OUTPUT_FIELDS: [&str; 9] = ["continue", "stopReason", "suppressOutput", "systemMessage", "terminalSequence", "decision", "reason",
                                  "hookSpecificOutput", "additionalContext"];
/// Source: hooks.md:403 - at most 12 prompt hooks run at once
const PROMPT_PARALLEL: usize = 12;
/// Async command hooks: the doc does not enforce `timeout` on them (hooks.md:4291); a stuck one is still ended after a day
const ASYNC_CAP_S: f64 = 86_400.0;
/// LOG-01-062: a prompt / agent hook timeout under 1 s counts as 1 s
const PROMPT_MIN_TIMEOUT_S: f64 = 1.0;
/// CC2-08-113: on these events exit 2 with empty stdout and a missing-file stderr is a non-blocking error
const MISSING_FILE_EVENTS: [&str; 3] = ["Stop", "SubagentStop", "TaskCompleted"];

/// CLAUDE_CODE_STOP_HOOK_BLOCK_CAP raises the number of Stop-hook blocks in a row (default 8).
pub fn stop_block_cap(default: i64) -> i64 {
    std::env::var("CLAUDE_CODE_STOP_HOOK_BLOCK_CAP").ok().and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|n| *n > 0).unwrap_or(default)
}

/// A PermissionRequest hook's `decision` object (hooks.md:2286-2292).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PermDecision {
    pub behavior: String,
    pub message: String,
    pub interrupt: bool,
    pub updated_input: Option<Map<String, Value>>,
}

#[derive(Debug, Default, Clone)]
pub struct HookResult {
    pub blocked: bool,
    pub reason: String,
    pub context: Vec<String>,
    pub runs: Vec<Value>,
    pub ask: bool,
    pub ask_reason: String,
    /// PreToolUse / PreModelSwitch: every decision was "allow" (no deny, defer or ask)
    pub allow: bool,
    /// PreToolUse hookSpecificOutput.updatedInput
    pub updated_input: Option<Map<String, Value>>,
    /// PostToolUse hookSpecificOutput.updatedToolOutput
    pub updated_output: Option<Value>,
    /// `continue: false`: Some(stopReason)
    pub stop: Option<String>,
    pub system_messages: Vec<String>,
    /// plain-text stdout of the runs that succeeded (PreCompact instructions, the WorktreeCreate path)
    pub stdout: Vec<String>,
    pub permission: Option<PermDecision>,
    /// UserPromptSubmit hookSpecificOutput.suppressOriginalPrompt
    pub suppress_prompt: bool,
    /// a prompt hook on Stop / SubagentStop judged the condition impossible
    pub impossible: bool,
    /// a handler was cancelled at its timeout
    pub timed_out: bool,
    /// any handler failed (non-zero exit, could not start, HTTP error, timeout)
    pub failed: bool,
    /// an HTTP WorktreeCreate hook's hookSpecificOutput.worktreePath
    pub worktree_path: Option<String>,
    /// CC2-08-111, CC2-09-26, CC2-08-115, CC2-08-532, W004-35, W005-4, W033-21: user-visible `<hook name> hook error`
    /// notices for failed runs (also emitted on the session bus as `hook_message` with kind "error")
    pub notices: Vec<String>,
}

/// One handler's raw outcome, before the event rules apply.
#[derive(Debug, Default)]
struct Raw {
    code: i32,
    out: String,
    err: String,
    /// a failure that is not an exit code (HTTP error, timeout, could not start)
    failure: Option<String>,
    timed_out: bool,
    /// W023-25: the run was killed because the user stopped (the event was abandoned)
    cancelled: bool,
    /// a prompt hook's verdict, translated to JSON output by the event rules
    prompt: Option<(bool, String, bool)>,
}

pub struct CommandHooks {
    pub config: std::collections::BTreeMap<String, Vec<Value>>,
    pub session_id: String,
    pub cwd: String,
    pub transcript_path: String,
    pub data_dir: String,
    spill_n: std::sync::atomic::AtomicUsize,
    /// Source: hooks.md:163 - the permission mode sent as `permission_mode`
    pub permission_mode: std::sync::Mutex<String>,
    /// the model client prompt hooks ask (hooks.md:4123)
    pub llm: std::sync::Mutex<Option<crate::llm::LlmClient>>,
    /// Source: hooks.md:167-172 - (agent_id, agent_type) when the hooks fire inside a subagent
    pub agent: std::sync::Mutex<Option<(String, String)>>,
    /// (event, text) from async hooks that finished, for the next turn (hooks.md:4299)
    async_out: Arc<std::sync::Mutex<Vec<(String, String)>>>,
    prompt_slots: Arc<tokio::sync::Semaphore>,
    /// W005-35, CC2-24-208: the sandbox.credentials deny variables removed from command hooks' environment
    /// (sandbox::credential_deny_env; set by whoever builds the hooks: `*hooks.deny_env.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = ...`)
    pub deny_env: std::sync::Mutex<Vec<String>>,
    /// SDK-30-186: the effort level sent as `effort: {level}` (set_effort)
    pub effort: std::sync::Mutex<Option<String>>,
    /// LOG-01-311: `once: true` handlers that already ran successfully in this session
    once_done: Arc<std::sync::Mutex<HashSet<String>>>,
    /// W023-25: set by interrupt() (the user's stop); running command hooks of the abandoned event are killed
    abort: std::sync::Mutex<Arc<AtomicBool>>,
    /// LOG-01-D028: set by close(); pending async hooks are killed
    closing: Arc<AtomicBool>,
}

/// Run `command` in the host shell with `stdin`; (exit code, stdout, stderr). -1 when it cannot start or times out;
/// the whole tree is killed at the timeout.
/// (The safety screen runs through here and keeps the full environment: its ARCNAVE_SAFETY_* settings are read there.)
pub fn exec_hook(command: &str, stdin: &str, timeout: Duration) -> (i32, String, String) {
    exec_hook_env(command, stdin, timeout, None, None)
}

/// exec_hook in `cwd`, for command hooks. Source: hooks.md:405 - handlers run in the session's current directory;
/// hooks.md:547 - the project root is exported as CLAUDE_PROJECT_DIR. W005-35, CC2-24-208: a hook's environment is
/// scrubbed of the harness's ARCNAVE_* / BRIDGE_* variables and the `deny` names (sandbox.credentials deny variables).
pub fn exec_hook_in(command: &str, stdin: &str, timeout: Duration, cwd: Option<&str>, deny: &[String]) -> (i32, String, String) {
    exec_hook_env(command, stdin, timeout, cwd, Some(deny))
}

fn exec_hook_env(command: &str, stdin: &str, timeout: Duration, cwd: Option<&str>, scrub: Option<&[String]>) -> (i32, String, String) {
    exec_spawn(command, None, stdin, timeout, cwd, scrub, &[])
}

/// exec_hook_in with the exec form and a cancel signal. CC2-08-63, CC2-08-67, LOG2E-W20-04: with `args`, `command` is
/// resolved on PATH and spawned directly, each element one argument, no shell. W023-25, LOG-01-D028: when any of
/// `cancel` is set the process tree is killed and the run returns -1 with stderr "hook cancelled".
pub fn exec_hook_with(command: &str, args: Option<&[String]>, stdin: &str, timeout: Duration, cwd: Option<&str>, deny: &[String],
                      cancel: &[Arc<AtomicBool>]) -> (i32, String, String) {
    exec_spawn(command, args, stdin, timeout, cwd, Some(deny), cancel)
}

fn exec_spawn(command: &str, args: Option<&[String]>, stdin: &str, timeout: Duration, cwd: Option<&str>, scrub: Option<&[String]>,
              cancel: &[Arc<AtomicBool>]) -> (i32, String, String) {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let mut c = if let Some(a) = args {
        let mut c = Command::new(command);
        c.args(a);
        c
    } else if cfg!(windows) {
        #[cfg_attr(not(windows), allow(unused_mut))]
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
    // RS-13: Put Unix hook subprocesses in their own process group so `kill_tree` cleanly kills grandchildren
    // without risking the harness's own process group.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    if let Some(deny) = scrub {
        crate::sandbox::scrub_child_env(&mut c, deny);
    }
    if let Some(d) = cwd.filter(|d| std::path::Path::new(d).is_dir()) {
        c.current_dir(d).env("CLAUDE_PROJECT_DIR", d);
    }
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match c.spawn() {
        Ok(ch) => ch,
        // hooks.md:896 - a command that cannot be found ends like the shell's 127 (exec form has no shell to say so)
        Err(e) if args.is_some() && e.kind() == std::io::ErrorKind::NotFound => {
            return (127, String::new(), format!("hook command not found: {command}"))
        }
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
    // RS-14: Cap hook stdout/stderr reads to prevent runaway output from exhausting memory.
    const HOOK_MAX_OUTPUT_BYTES: u64 = 2 * 1024 * 1024;
    let reader = |r: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut b = vec![];
        let _ = r.take(HOOK_MAX_OUTPUT_BYTES).read_to_end(&mut b);
        b
    });
    let (to, te) = (reader(Box::new(child.stdout.take().unwrap())), reader(Box::new(child.stderr.take().unwrap())));
    let t0 = Instant::now();
    let mut cancelled = false;
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st.code().unwrap_or(-1)),
            Ok(None) if t0.elapsed() >= timeout || cancel.iter().any(|f| f.load(Ordering::SeqCst)) => {
                cancelled = t0.elapsed() < timeout;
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
        None if cancelled => (-1, String::new(), "hook cancelled".into()),
        None => (-1, String::new(), format!("hook timed out after {:.0}s", timeout.as_secs_f64())),
    }
}

/// What a hook printed on stdout (hooks.md:834-838).
#[derive(Debug, PartialEq)]
enum Stdout {
    Empty,
    Text(String),
    Json(Map<String, Value>),
    Bad,
}

/// Source: hooks.md:834-838 - stdout is JSON only when it is one object with nothing around it but whitespace; output
/// that does not start with `{` and end with `}` is plain text; several lines that each parse are plain text unless one
/// of them is an output object that sets a field; anything else starting with `{` and ending with `}` is a parse failure.
fn classify(out: &str) -> Stdout {
    let t = strip(out);
    if t.is_empty() {
        return Stdout::Empty;
    }
    if !t.starts_with('{') || !t.ends_with('}') {
        return Stdout::Text(t.to_string());
    }
    match serde_json::from_str::<Value>(t) {
        Ok(Value::Object(o)) => return Stdout::Json(o),
        Ok(_) => return Stdout::Text(t.to_string()),
        Err(_) => {}
    }
    let lines: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.len() >= 2 {
        let parsed: Vec<Option<Value>> = lines.iter().map(|l| serde_json::from_str::<Value>(l).ok()).collect();
        if parsed.iter().all(Option::is_some) {
            let sets_field = parsed.iter().flatten().any(|v| v.as_object().is_some_and(|o| o.keys().any(|k| OUTPUT_FIELDS.contains(&k.as_str()))));
            return if sets_field { Stdout::Bad } else { Stdout::Text(t.to_string()) };
        }
    }
    Stdout::Bad
}

/// Source: hooks.md:1171 - context that holds a `<system-reminder>` or `</system-reminder>` tag reaches Claude with
/// that tag's `<` replaced by `&lt;`. The SA-H1 neutraliser (gates) still runs on what is left.
pub fn escape_reminder_tags(text: &str) -> String {
    let t = text.replace("</system-reminder>", "&lt;/system-reminder>").replace("<system-reminder>", "&lt;system-reminder>");
    crate::gates::neutralise_reminders(&t)
}

/// RS-02: True when an env var name is forbidden from being interpolated into HTTP hook headers
/// (`ARCNAVE_*`, `BRIDGE_*`, or any name in the sandbox credential denylist).
pub fn is_denied_hook_env(name: &str, deny: &[String]) -> bool {
    let u = name.trim().to_ascii_uppercase();
    u.starts_with("ARCNAVE_")
        || u.starts_with("BRIDGE_")
        || deny.iter().any(|d| d.trim().eq_ignore_ascii_case(name.trim()))
}

/// Source: hooks.md:525-526 - `$VAR` / `${VAR}` in an HTTP hook header resolve only for names in allowedEnvVars; any
/// other reference becomes an empty string.
/// RS-02: Never interpolate `ARCNAVE_*` or `BRIDGE_*` even if listed in `allowedEnvVars`.
pub fn interpolate_header(v: &str, allowed: &[String]) -> String {
    interpolate_header_with_deny(v, allowed, &[])
}

pub fn interpolate_header_with_deny(v: &str, allowed: &[String], deny: &[String]) -> String {
    static RX: OnceLock<Regex> = OnceLock::new();
    let rx = RX.get_or_init(|| Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)").unwrap());
    rx.replace_all(v, |c: &regex::Captures| {
        let name = c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()).unwrap_or("");
        if !is_denied_hook_env(name, deny) && allowed.iter().any(|a| a == name) {
            std::env::var(name).unwrap_or_default()
        } else {
            String::new()
        }
    }).into_owned()
}

/// Source: hooks.md:282-286 - "*", "" or no matcher match all; a matcher of only letters, digits, `_`, `-`, spaces,
/// `,` and `|` is an exact name or a list of them; anything else is an unanchored regular expression. StopFailure (and
/// FileChanged) keep the narrower exact set: letters, digits, `_` and `|`. A broken expression matches only itself.
fn matches(matcher: Option<&Value>, value: Option<&str>, event: &str) -> bool {
    let m = match matcher {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => py_dumps(v),
    };
    let Some(t) = value else { return true };
    if m.is_empty() || m == "*" {
        return true;
    }
    let narrow = event == "StopFailure" || event == "FileChanged";
    let exact = m.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '|' || (!narrow && (c == '-' || c == ' ' || c == ',')));
    if exact {
        let seps: &[char] = if narrow { &['|'] } else { &['|', ','] };
        return m.split(seps).map(str::trim).any(|x| x == t);
    }
    match Regex::new(&m) {
        Ok(r) => r.is_match(t),
        Err(_) => m == t,
    }
}

fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => py_dumps(v),
    }
}

fn truthy(v: Option<&Value>) -> bool {
    !crate::llm::is_falsy(v)
}

/// Source: hooks.md:420 - default timeouts: 600 s for command and http, 30 s for prompt; 30 s on UserPromptSubmit,
/// PreModelSwitch and PostModelSwitch; SessionEnd hooks share 1.5 s, raised by a per-hook timeout up to 60 s
/// (hooks.md:3790-3793, CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS overrides it).
/// RS-09: Require finite positive numbers clamped to a safe upper bound so `Duration::from_secs_f64` can never panic.
pub fn handler_timeout(event: &str, h: &Map<String, Value>) -> f64 {
    const MAX_HOOK_TIMEOUT_S: f64 = 3600.0;
    let ty = h.get("type").and_then(Value::as_str).unwrap_or("command");
    let own = h.get("timeout")
        .and_then(|t| t.as_f64().or_else(|| t.as_str().and_then(|s| s.trim().parse().ok())))
        .filter(|t| t.is_finite() && *t > 0.0)
        .map(|t| t.min(MAX_HOOK_TIMEOUT_S));
    if event == "SessionEnd" {
        let env = std::env::var("CLAUDE_CODE_SESSIONEND_HOOKS_TIMEOUT_MS").ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| (v / 1000.0).min(60.0));
        return own.map(|t| t.min(60.0)).or(env).unwrap_or(1.5);
    }
    if let Some(t) = own {
        // LOG-01-062: a prompt / agent hook timeout under 1 s counts as 1 s
        return if ty == "prompt" || ty == "agent" { t.max(PROMPT_MIN_TIMEOUT_S) } else { t };
    }
    if ty == "prompt" {
        return 30.0;
    }
    if ["UserPromptSubmit", "PreModelSwitch", "PostModelSwitch"].contains(&event) { 30.0 } else { 600.0 }
}

/// Source: hooks.md:4129-4170 - a prompt hook's text: `$ARGUMENTS` becomes the input JSON (`\$` stays a literal `$`);
/// without the placeholder the JSON is appended.
pub fn prompt_text(prompt: &str, input: &str) -> String {
    const LIT: &str = "\u{0}DOLLAR\u{0}";
    let p = prompt.replace("\\$", LIT);
    let p = if p.contains("$ARGUMENTS") { p.replace("$ARGUMENTS", input) } else { format!("{p}\n\n{input}") };
    p.replace(LIT, "$")
}

/// Source: hooks.md:4162-4176 - the model's answer {ok, reason, impossible}; None when it is not that JSON.
pub fn parse_verdict(text: &str) -> Option<(bool, String, bool)> {
    let (a, b) = (text.find('{')?, text.rfind('}')?);
    let v: Value = serde_json::from_str(text.get(a..=b)?).ok()?;
    let ok = v.get("ok")?.as_bool()?;
    Some((ok, s_of(v.get("reason")), v.get("impossible").and_then(Value::as_bool).unwrap_or(false)))
}

const PROMPT_HOOK_SYSTEM: &str = "You check one condition for an agent harness. Read the hook input and the rule, then reply with only a JSON \
object: {\"ok\": true} when the action may go ahead or the condition holds, or {\"ok\": false, \"reason\": \"why\"} when it may not. Add \
\"impossible\": true with ok false only when the condition can never be met.";

async fn run_prompt(llm: Option<crate::llm::LlmClient>, slots: Arc<tokio::sync::Semaphore>, text: String, timeout: Duration) -> Raw {
    let Some(llm) = llm else {
        return Raw { code: -1, failure: Some("no model is available for prompt hooks".into()), ..Default::default() };
    };
    let _permit = slots.acquire_owned().await;
    let o = crate::llm::RequestOpts { enable_thinking: Some(false), max_tokens: Some(1024), reasoning_effort: Some("low".into()), ..Default::default() };
    let msgs = [json!({"role": "system", "content": PROMPT_HOOK_SYSTEM}), json!({"role": "user", "content": text})];
    match tokio::time::timeout(timeout, llm.chat(&msgs, &o)).await {
        Err(_) => Raw { code: -1, failure: Some(format!("hook timed out after {:.0}s", timeout.as_secs_f64())), timed_out: true, ..Default::default() },
        Ok(Err(e)) => Raw { code: -1, failure: Some(format!("prompt hook model call failed: {}", head_chars(&e.0, 200))), ..Default::default() },
        Ok(Ok(r)) => match parse_verdict(&r.content) {
            Some(v) => Raw { code: 0, prompt: Some(v), ..Default::default() },
            None => Raw { code: -1, failure: Some("the prompt hook's model did not answer with {\"ok\": ...} JSON".into()), ..Default::default() },
        },
    }
}

fn head_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// RS-02: Validate an HTTP hook URL against SSRF targets (non-http/https schemes, cloud metadata / link-local,
/// private RFC1918/ULA ranges, unspecified addresses, and loopback unless explicitly permitted).
pub fn validate_http_hook_url(raw_url: &str, allow_loopback: bool) -> Result<reqwest::Url, String> {
    let parsed = reqwest::Url::parse(raw_url).map_err(|e| format!("http hook invalid url: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        s => return Err(format!("http hook blocked scheme: {s}")),
    }
    let host = parsed.host_str().ok_or_else(|| "http hook url has no host".to_string())?;
    let host_l = host.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    let is_local_name = host_l == "localhost" || host_l.ends_with(".localhost") || host_l == "metadata.google.internal";
    if is_local_name {
        if host_l == "metadata.google.internal" || !allow_loopback {
            return Err(format!("http hook blocked host: {host}"));
        }
        return Ok(parsed);
    }
    if let Ok(ip) = host_l.parse::<std::net::IpAddr>() {
        let blocked = match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_unspecified()
                    || v4.is_link_local()
                    || v4.is_private()
                    || v4.is_broadcast()
                    || v4.is_multicast()
                    || (v4.is_loopback() && !allow_loopback)
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_unspecified()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00 // fc00::/7 ULA
                    || (v6.segments()[0] & 0xffc0) == 0xfe80 // fe80::/10 link-local
                    || (v6.is_loopback() && !allow_loopback)
                    || v6.to_ipv4_mapped().is_some_and(|v4| {
                        v4.is_unspecified() || v4.is_link_local() || v4.is_private() || (v4.is_loopback() && !allow_loopback)
                    })
            }
        };
        if blocked {
            return Err(format!("http hook blocked private/local address: {host}"));
        }
    }
    Ok(parsed)
}

/// Source: hooks.md:1075-1086 (HTTP response handling): 2xx empty = success with no output; 2xx JSON object = JSON
/// output; any other 2xx body, a non-2xx status or a connection failure = non-blocking error; a timeout cancels it.
async fn run_http(h: Map<String, Value>, body: String, timeout: Duration, deny_env: Vec<String>) -> Raw {
    let url = s_of(h.get("url"));
    if url.is_empty() {
        return Raw { code: -1, failure: Some("http hook has no url".into()), ..Default::default() };
    }
    // RS-02: Block SSRF targets (cloud metadata, RFC1918, non-http/https, and loopback unless explicitly opted in or in unit tests).
    let allow_loopback = cfg!(test)
        || h.get("allowLocalhost").and_then(Value::as_bool) == Some(true)
        || std::env::var("ARCNAVE_ALLOW_LOCAL_HTTP_HOOKS").ok().as_deref() == Some("1");
    if let Err(msg) = validate_http_hook_url(&url, allow_loopback) {
        return Raw { code: -1, failure: Some(msg), ..Default::default() };
    }
    // RS-02: Disable HTTP redirects so a public endpoint cannot 302-redirect into internal/metadata hosts.
    let mut b = reqwest::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none());
    if url.contains("://127.0.0.1") || url.contains("://localhost") || url.contains("://[::1]") {
        b = b.no_proxy();
    }
    let client = match b.build() {
        Ok(c) => c,
        Err(e) => return Raw { code: -1, failure: Some(format!("http hook client: {e}")), ..Default::default() },
    };
    let allowed: Vec<String> = h.get("allowedEnvVars").and_then(Value::as_array).into_iter().flatten()
        .filter_map(Value::as_str).map(String::from).collect();
    let mut req = client.post(&url).header("Content-Type", "application/json").body(body);
    for (k, v) in h.get("headers").and_then(Value::as_object).into_iter().flatten() {
        req = req.header(k.as_str(), interpolate_header_with_deny(&s_of(Some(v)), &allowed, &deny_env));
    }
    match req.send().await {
        Err(e) if e.is_timeout() => Raw { code: -1, failure: Some(format!("hook timed out after {:.0}s", timeout.as_secs_f64())), timed_out: true, ..Default::default() },
        Err(e) => Raw { code: -1, failure: Some(format!("http hook request failed: {}", head_chars(&e.to_string(), 200))), ..Default::default() },
        Ok(mut resp) => {
            let status = resp.status();
            // RS-14: Cap HTTP hook response body reads at 2 MiB to prevent OOM.
            const MAX_HTTP_HOOK_BYTES: usize = 2 * 1024 * 1024;
            let mut buf = Vec::new();
            loop {
                match resp.chunk().await {
                    Ok(Some(chunk)) => {
                        let remain = MAX_HTTP_HOOK_BYTES.saturating_sub(buf.len());
                        if remain == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..chunk.len().min(remain)]);
                    }
                    Ok(None) => break,
                    Err(e) if e.is_timeout() => return Raw { code: -1, failure: Some(format!("hook timed out after {:.0}s", timeout.as_secs_f64())), timed_out: true, ..Default::default() },
                    Err(e) => return Raw { code: -1, failure: Some(format!("http hook response failed: {}", head_chars(&e.to_string(), 200))), ..Default::default() },
                }
            }
            let text = String::from_utf8_lossy(&buf).into_owned();
            if !status.is_success() {
                return Raw { code: -1, failure: Some(format!("http hook returned status {}", status.as_u16())), ..Default::default() };
            }
            match classify(&text) {
                Stdout::Empty => Raw { code: 0, ..Default::default() },
                Stdout::Json(_) => Raw { code: 0, out: text, ..Default::default() },
                _ => Raw { code: -1, failure: Some("http hook returned a body that is not a JSON object".into()), ..Default::default() },
            }
        }
    }
}

/// Source: hooks.md:4174-4186 - what a prompt hook's `ok: false` does, per event, as the JSON output a command hook
/// would print for the same effect.
fn verdict_output(event: &str, ok: bool, reason: &str, continue_on_block: bool) -> Map<String, Value> {
    if ok {
        return Map::new();
    }
    let r = if reason.is_empty() { "a prompt hook did not allow this" } else { reason };
    let v = match event {
        "Stop" | "SubagentStop" | "UserPromptSubmit" => json!({"decision": "block", "reason": r}),
        "PostToolBatch" => json!({"decision": "block", "reason": r}),
        "PreToolUse" if continue_on_block => json!({"hookSpecificOutput": {"permissionDecision": "deny", "permissionDecisionReason": r}}),
        "PreToolUse" => json!({"hookSpecificOutput": {"permissionDecision": "deny", "permissionDecisionReason": r}, "continue": false, "stopReason": r}),
        "PostToolUse" if continue_on_block => json!({"decision": "block", "reason": r}),
        "PostToolUse" => json!({"continue": false, "stopReason": r}),
        "PostToolUseFailure" => json!({"hookSpecificOutput": {"additionalContext": r}}),
        _ => json!({}), // PermissionRequest / PermissionDenied: ok false has no effect
    };
    v.as_object().cloned().unwrap_or_default()
}

/// Running fold of the decisions of an event's handlers.
#[derive(Default)]
struct Fold {
    reasons: Vec<String>,
    asks: Vec<String>,
    decisions: Vec<String>,
    /// the notice name: "<Event>" or "<Event>:<tool>" on tool events (hooks.md:877, 884)
    label: String,
    /// SDK-23-57: PreToolUse handlers that did not respond before their timeout
    timeouts: Vec<String>,
}

/// CC2-09-18, LOG-01-311: a handler's identity - its event, type and command (with `args`), url or prompt.
fn handler_id(event: &str, h: &Map<String, Value>) -> String {
    let ty = h.get("type").and_then(Value::as_str).unwrap_or("command");
    let what = match ty {
        "http" => s_of(h.get("url")),
        "prompt" => s_of(h.get("prompt")),
        _ => format!("{}\u{0}{}", s_of(h.get("command")), h.get("args").map(Value::to_string).unwrap_or_default()),
    };
    format!("{event}\u{0}{ty}\u{0}{what}")
}

/// CC2-08-63: the exec-form argument vector, or None for the shell form.
fn exec_args(h: &Map<String, Value>) -> Option<Vec<String>> {
    h.get("args").and_then(Value::as_array).map(|a| a.iter().map(|v| s_of(Some(v))).collect())
}

/// CC2-09-26: the first stderr line of a failed run.
fn first_line(err: &str) -> String {
    splitlines(strip(err)).first().map(|l| head_chars(l, 300)).unwrap_or_default()
}

/// CC2-08-115: the parse message of stdout that is not one JSON object.
fn json_error(out: &str) -> String {
    match serde_json::from_str::<Value>(strip(out)) {
        Err(e) => e.to_string(),
        Ok(_) => "several JSON values on stdout".into(),
    }
}

impl CommandHooks {
    pub fn new(config: std::collections::BTreeMap<String, Vec<Value>>, session_id: &str, cwd: &str, transcript_path: &str,
               data_dir: &str) -> Self {
        Self { config, session_id: session_id.into(), cwd: cwd.into(), transcript_path: transcript_path.into(),
               data_dir: data_dir.into(), spill_n: Default::default(), permission_mode: std::sync::Mutex::new("default".into()),
               llm: std::sync::Mutex::new(None), agent: std::sync::Mutex::new(None), async_out: Default::default(),
               prompt_slots: Arc::new(tokio::sync::Semaphore::new(PROMPT_PARALLEL)), deny_env: Default::default(),
               effort: Default::default(), once_done: Default::default(), abort: Default::default(), closing: Default::default() }
    }

    /// SDK-30-186: the effort level (low / medium / high / xhigh / max) sent as `effort: {level}`; "" removes it.
    pub fn set_effort(&self, level: &str) {
        *self.effort.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(level.trim().to_string()).filter(|l| !l.is_empty());
    }

    /// W023-25: the user stopped - kill the process trees of the command hooks that are running now. Hooks started
    /// later are not affected.
    pub fn interrupt(&self) {
        let old = std::mem::replace(&mut *self.abort.lock().unwrap_or_else(std::sync::PoisonError::into_inner), Arc::new(AtomicBool::new(false)));
        old.store(true, Ordering::SeqCst);
    }

    /// LOG-01-D028: the session ends - kill pending async hooks.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }

    pub fn active(&self, event: &str) -> bool {
        self.config.get(event).is_some_and(|v| !v.is_empty())
    }

    pub fn set_mode(&self, mode: &str) {
        *self.permission_mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = mode.into();
    }

    /// Context and systemMessage text from async hooks that finished since the last call: (event, text).
    pub fn take_async(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *self.async_out.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    /// The handlers of `event` whose matcher fits `key` (the tool name, or the event's matcher field). Handler types
    /// an event does not run are skipped with a warning (`agent` is experimental, `mcp_tool` needs MCP: hooks.md:409-410).
    pub fn commands(&self, event: &str, key: Option<&str>) -> Vec<Map<String, Value>> {
        self.select(event, key, None).0
    }

    fn select(&self, event: &str, key: Option<&str>, if_ok: Option<&(dyn Fn(&str) -> bool + Sync)>) -> (Vec<Map<String, Value>>, Vec<Value>) {
        let (mut out, mut skipped) = (vec![], vec![]);
        let mut seen = HashSet::new();
        let key = if NO_MATCHER.contains(&event) { None } else { key };
        for entry in self.config.get(event).into_iter().flatten() {
            let Some(e) = entry.as_object() else { continue };
            if !matches(e.get("matcher"), key, event) {
                continue;
            }
            for h in e.get("hooks").and_then(Value::as_array).into_iter().flatten() {
                let Some(h) = h.as_object() else { continue };
                let ty = h.get("type").and_then(Value::as_str).unwrap_or("command");
                let ok_type = match ty {
                    "command" => !crate::llm::is_falsy(h.get("command")),
                    // Source: hooks.md:4118 - SessionStart runs only command (and mcp_tool) hooks
                    "http" => event != "SessionStart" && truthy(h.get("url")),
                    // Source: hooks.md:4080-4096
                    "prompt" => PROMPT_EVENTS.contains(&event) && truthy(h.get("prompt")),
                    _ => false,
                };
                if !ok_type {
                    if matches!(ty, "agent" | "mcp_tool" | "prompt" | "http") {
                        skipped.push(json!({"event": event, "type": ty, "skipped": format!("{ty} hooks are not run on {event} by this harness")}));
                    }
                    continue;
                }
                // Source: hooks.md:419 - `if` is evaluated only on tool events; elsewhere a hook with `if` does not run
                if let Some(cond) = h.get("if").and_then(Value::as_str).filter(|c| !c.trim().is_empty()) {
                    if !TOOL_EVENTS.contains(&event) {
                        continue;
                    }
                    if let Some(f) = if_ok {
                        if !f(cond) {
                            continue;
                        }
                    }
                }
                let id = handler_id(event, h);
                // LOG-01-311: a `once: true` handler that already succeeded is removed
                if truthy(h.get("once")) && self.once_done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&id) {
                    continue;
                }
                // CC2-09-18: identical handlers in one event run once
                if !seen.insert(id) {
                    continue;
                }
                out.push(h.clone());
            }
        }
        (out, skipped)
    }

    /// Hook text over HOOK_OUTPUT_MAX characters goes to <data_dir>/spill/<session>/, the model gets a preview.
    fn cap(&self, text: &str, event: &str) -> String {
        let n = text.chars().count();
        if n <= HOOK_OUTPUT_MAX {
            return text.to_string();
        }
        let k = self.spill_n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let rel = format!("{}/hook-{:03}-{event}.txt", self.session_id, k);
        let p = std::path::Path::new(&self.data_dir).join("spill").join(&rel);
        let where_ = match p.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| std::fs::write(&p, text)) {
            Ok(_) => format!("saved to /spill/{rel}; read it with read(path='/spill/{rel}', offset=..., limit=...)"),
            Err(e) => format!("could not be saved ({:?})", e.kind()),
        };
        format!("{}\n...\n[hook output capped: {n} characters, showing the first {HOOK_PREVIEW}. Full output {where_}]",
                text.chars().take(HOOK_PREVIEW).collect::<String>())
    }

    /// The JSON every handler of `event` receives (hooks.md:152-202): the common fields, then the event's own.
    pub fn payload(&self, event: &str, key: Option<&str>, fields: Map<String, Value>) -> Map<String, Value> {
        let mut payload = Map::new();
        payload.insert("session_id".into(), json!(self.session_id));
        payload.insert("transcript_path".into(), json!(self.transcript_path));
        payload.insert("cwd".into(), json!(self.cwd));
        payload.insert("permission_mode".into(), json!(self.permission_mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()));
        // SDK-30-186: effort {level}
        if let Some(l) = self.effort.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            payload.insert("effort".into(), json!({"level": l}));
        }
        payload.insert("hook_event_name".into(), json!(event));
        if let Some((id, ty)) = self.agent.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            payload.insert("agent_id".into(), json!(id));
            payload.insert("agent_type".into(), json!(ty));
        }
        if let Some(t) = key.filter(|_| TOOL_EVENTS.contains(&event)) {
            payload.insert("tool_name".into(), json!(t));
        }
        payload.extend(fields);
        payload
    }

    pub async fn run(&self, event: &str, key: Option<&str>, fields: Map<String, Value>) -> HookResult {
        self.run_if(event, key, fields, None).await
    }

    /// Run every matching handler of `event` in parallel (hooks.md:403) and fold their outputs by the event's rules.
    /// `if_ok` answers a handler's `if` permission rule against the tool call (tool events only).
    pub async fn run_if(&self, event: &str, key: Option<&str>, fields: Map<String, Value>,
                        if_ok: Option<&(dyn Fn(&str) -> bool + Sync)>) -> HookResult {
        let mut res = HookResult::default();
        let (cmds, skipped) = self.select(event, key, if_ok);
        res.runs.extend(skipped);
        if cmds.is_empty() {
            return res;
        }
        let stdin = py_dumps(&Value::Object(self.payload(event, key, fields)));
        // start every handler first, then collect in configuration order
        enum Job {
            Sync(tokio::task::JoinHandle<Raw>),
            Async,
        }
        let mut jobs = vec![];
        let abort = self.abort.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        // CC2-08-67: path placeholders are substituted into an exec-form command and each argument as plain strings
        let sub = |s: &str| s.replace("${CLAUDE_PROJECT_DIR}", &self.cwd);
        for h in &cmds {
            let ty = h.get("type").and_then(Value::as_str).unwrap_or("command").to_string();
            let timeout = Duration::from_secs_f64(handler_timeout(event, h));
            match ty.as_str() {
                "http" => {
                    let (h2, body) = (h.clone(), stdin.clone());
                    let deny = self.deny_env.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                    jobs.push(Job::Sync(tokio::spawn(run_http(h2, body, timeout, deny))));
                }
                "prompt" => {
                    let text = prompt_text(&s_of(h.get("prompt")), &stdin);
                    let llm = self.llm.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                    jobs.push(Job::Sync(tokio::spawn(run_prompt(llm, self.prompt_slots.clone(), text, timeout))));
                }
                _ => {
                    let args = exec_args(h).map(|a| a.iter().map(|x| sub(x)).collect::<Vec<String>>());
                    let command = if args.is_some() { sub(&s_of(h.get("command"))) } else { s_of(h.get("command")) };
                    // CC2-08-64, GH2-22-20: asyncRewake also runs in the background
                    let rewake = h.get("asyncRewake").and_then(Value::as_bool) == Some(true);
                    if h.get("async").and_then(Value::as_bool) == Some(true) || rewake {
                        // Source: hooks.md:4263, 4297-4299 - runs in the background; its additionalContext and
                        // systemMessage reach Claude on the next turn; decision fields have no effect
                        let (out, ev, si, cwd) = (self.async_out.clone(), event.to_string(), stdin.clone(), self.cwd.clone());
                        let deny = self.deny_env.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                        // hooks.md:4290 - timeout is not enforced on async hooks, but it is on asyncRewake
                        let limit = if rewake { timeout } else { Duration::from_secs_f64(ASYNC_CAP_S) };
                        let (closing, once) = (self.closing.clone(), truthy(h.get("once")).then(|| (self.once_done.clone(), handler_id(event, h))));
                        tokio::task::spawn_blocking(move || {
                            // LOG-01-D028: close() kills a pending async hook
                            let (code, o, e) = exec_hook_with(&command, args.as_deref(), &si, limit, Some(&cwd), &deny, &[closing]);
                            if code == 0 {
                                if let Some((set, id)) = once {
                                    set.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id);
                                }
                            }
                            if rewake && code == 2 {
                                // CC2-08-64: exit 2 wakes Claude with stderr, or stdout if stderr is empty, as a reminder
                                let t = if strip(&e).is_empty() { strip(&o).to_string() } else { strip(&e).to_string() };
                                if !t.is_empty() {
                                    out.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((ev.clone(), escape_reminder_tags(&t)));
                                }
                                return;
                            }
                            let d = match classify(&o) {
                                Stdout::Json(d) => Some(d),
                                _ => o.lines().map(str::trim).filter(|l| l.starts_with('{') && l.ends_with('}'))
                                    .find_map(|l| serde_json::from_str::<Value>(l).ok().and_then(|v| v.as_object().cloned())),
                            };
                            if let Some(d) = d {
                                let hso = d.get("hookSpecificOutput").and_then(Value::as_object).cloned().unwrap_or_default();
                                let mut got = vec![];
                                for c in [d.get("additionalContext"), hso.get("additionalContext"), d.get("systemMessage")] {
                                    // Source: hooks.md:4301 - a field with the wrong type is dropped
                                    if let Some(s) = c.and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                                        got.push((ev.clone(), escape_reminder_tags(s)));
                                    }
                                }
                                out.lock().unwrap_or_else(std::sync::PoisonError::into_inner).extend(got);
                            }
                        });
                        jobs.push(Job::Async);
                    } else {
                        let (si, cwd, deny) = (stdin.clone(), self.cwd.clone(), self.deny_env.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone());
                        let abort = abort.clone();
                        jobs.push(Job::Sync(tokio::task::spawn_blocking(move || {
                            // W023-25: interrupt() kills this run's process tree
                            let (code, out, err) = exec_hook_with(&command, args.as_deref(), &si, timeout, Some(&cwd), &deny, &[abort]);
                            let timed_out = code == -1 && err.starts_with("hook timed out");
                            let cancelled = code == -1 && err == "hook cancelled";
                            Raw { code, out, err, timed_out, cancelled, ..Default::default() }
                        })));
                    }
                }
            }
        }
        let label = match key.filter(|_| TOOL_EVENTS.contains(&event)) {
            Some(k) => format!("{event}:{k}"),
            None => event.to_string(),
        };
        let mut fold = Fold { label, ..Default::default() };
        for (h, job) in cmds.iter().zip(jobs) {
            let ty = h.get("type").and_then(Value::as_str).unwrap_or("command");
            let mut rec = Map::new();
            rec.insert("event".into(), json!(event));
            match ty {
                "http" => rec.insert("url".into(), json!(head_chars(&s_of(h.get("url")), 200))),
                "prompt" => rec.insert("prompt".into(), json!(head_chars(&s_of(h.get("prompt")), 200))),
                _ => rec.insert("command".into(), json!(head_chars(&s_of(h.get("command")), 200))),
            };
            let raw = match job {
                Job::Async => {
                    rec.insert("async".into(), json!(true));
                    res.runs.push(Value::Object(rec));
                    continue;
                }
                Job::Sync(j) => j.await.unwrap_or_else(|_| Raw { code: -1, err: "hook failed: worker panicked".into(), ..Default::default() }),
            };
            self.fold_one(event, h, raw, &mut rec, &mut fold, &mut res);
            res.runs.push(Value::Object(rec));
        }
        self.finish(event, fold, res)
    }

    fn fold_one(&self, event: &str, h: &Map<String, Value>, raw: Raw, rec: &mut Map<String, Value>, fold: &mut Fold, res: &mut HookResult) {
        let ty = h.get("type").and_then(Value::as_str).unwrap_or("command");
        let code = raw.code;
        rec.insert("exit".into(), json!(code));
        let block_on_fail = h.get("onFailure").and_then(Value::as_str).unwrap_or("continue").eq_ignore_ascii_case("block");
        let mut failure = String::new();
        // CC2-08-111, CC2-09-26: the text after "<hook name> hook error: " when the run failed
        let mut notice: Option<String> = None;
        if raw.cancelled {
            // W023-25: the event was abandoned by the user's stop; nothing of this run applies
            rec.insert("cancelled".into(), json!(true));
            return;
        }
        let name = head_chars(&s_of(h.get("command").or(h.get("url")).or(h.get("prompt"))), 80);
        if raw.timed_out {
            res.timed_out = true;
            // CC2-08-532: the notice names the hook and the timeout that fired; its output is discarded
            notice = Some(format!("Hook \"{name}\" did not respond before its timeout ({:.0}s); its output was discarded",
                                  handler_timeout(event, h)));
        }
        let missing_file = code == 2 && MISSING_FILE_EVENTS.contains(&event) && strip(&raw.out).is_empty()
            && raw.err.contains("No such file or directory");
        if let Some((ok, reason, impossible)) = &raw.prompt {
            // Source: hooks.md:4174 - on Stop / SubagentStop `impossible` lets the turn end
            if !ok && *impossible && (event == "Stop" || event == "SubagentStop") {
                res.impossible = true;
            } else {
                let cob = h.get("continueOnBlock").and_then(Value::as_bool).unwrap_or(false);
                let d = verdict_output(event, *ok, reason, cob);
                self.apply_json(event, &d, false, fold, res);
            }
            rec.insert("ok".into(), json!(ok));
        } else if let Some(f) = raw.failure.clone() {
            failure = f;
        } else if missing_file {
            // CC2-08-113: exit 2, empty stdout, stderr says a file is missing: the hook never ran - non-blocking error
            failure = format!("exit code {code}");
            notice = Some(format!("Failed with non-blocking status code: {}", first_line(&raw.err)));
            rec.insert("stderr".into(), json!(head_chars(strip(&raw.err), 500)));
        } else if code == 2 && !DISCARD_ALL.contains(&event) {
            // Source: hooks.md:847-857, 1047-1080 - exit 2: blocking error; JSON on stdout is still read, and a JSON
            // blocking decision's reason replaces stderr
            let e = strip(&raw.err).to_string();
            let data = match classify(&raw.out) { Stdout::Json(d) => Some(d), _ => None };
            let n_before = fold.reasons.len();
            if let Some(d) = &data {
                if event != "PermissionRequest" {
                    self.apply_json(event, d, true, fold, res);
                }
            }
            let json_reason = fold.reasons.len() > n_before;
            if EXIT2_BLOCKS.contains(&event) || EXIT2_TO_CLAUDE.contains(&event) {
                res.blocked = true;
                if !json_reason {
                    fold.reasons.push(if e.is_empty() { "blocked by a hook (no reason given)".to_string() } else { e });
                }
                if event == "PreToolUse" || event == "PreModelSwitch" {
                    fold.decisions.push("deny".into());
                }
            } else if EXIT2_TO_USER.contains(&event) && !e.is_empty() {
                res.system_messages.push(format!("{event} hook error: {e}"));
            } else if event.starts_with("Worktree") {
                failure = format!("exit code {code}");
            }
        } else if code == 0 && event == "WorktreeCreate" && ty != "http" {
            // Source: hooks.md:3406 - a command hook's stdout is the worktree path, never JSON
            res.stdout.push(raw.out.clone());
        } else if code == 0 {
            match classify(&raw.out) {
                Stdout::Json(d) => {
                    if ty == "http" && event == "WorktreeCreate" {
                        // Source: hooks.md:3410 - an HTTP hook returns hookSpecificOutput.worktreePath
                        res.worktree_path = d.get("hookSpecificOutput").and_then(|o| o.get("worktreePath")).and_then(Value::as_str).map(String::from);
                    }
                    if !DISCARD_ALL.contains(&event) {
                        self.apply_json(event, &d, false, fold, res);
                    }
                }
                Stdout::Bad => {
                    failure = "its output is not valid JSON".into();
                    // CC2-08-115: the notice carries the parse message
                    notice = Some(format!("Hook output is not valid JSON: {}", json_error(&raw.out)));
                }
                Stdout::Text(t) => {
                    res.stdout.push(t.clone());
                    if STDOUT_CONTEXT.contains(&event) {
                        res.context.push(escape_reminder_tags(&t));
                    }
                }
                Stdout::Empty => {}
            }
        } else {
            // Source: hooks.md:816 - another exit code with valid JSON: the fields alone decide, unless the hook's
            // failure blocks the action, when the run counts as a failure instead
            let parsed = if code != -1 { classify(&raw.out) } else { Stdout::Empty };
            match parsed {
                Stdout::Json(d) if !block_on_fail && !DISCARD_ALL.contains(&event) => self.apply_json(event, &d, false, fold, res),
                p => {
                    let e = strip(&raw.err);
                    let line = first_line(e);
                    failure = if code == -1 {
                        if line.is_empty() { "no stderr".into() } else { line.clone() }
                    } else if code == 127 && event == "PreToolUse" {
                        // W005-3: exit 127 - the command was not found, so the hook's check may not have run
                        "exit code 127: the hook command was not found, so its check may not have run".into()
                    } else {
                        format!("exit code {code}")
                    };
                    if notice.is_none() {
                        notice = Some(match p {
                            // CC2-09-26: invalid or unparsable JSON - the notice carries the parse message
                            Stdout::Bad => format!("Hook output is not valid JSON: {}", json_error(&raw.out)),
                            _ if code == -1 => failure.clone(),
                            // CC2-09-26: plain or empty stdout - the first stderr line
                            _ => {
                                let l = if line.is_empty() { "No stderr output".to_string() } else { line.clone() };
                                if code == 127 && event == "PreToolUse" {
                                    format!("Failed with non-blocking status code: {l} (the hook command was not found, so its check may not have run)")
                                } else {
                                    format!("Failed with non-blocking status code: {l}")
                                }
                            }
                        });
                    }
                    rec.insert("stderr".into(), json!(head_chars(e, 500)));
                }
            }
            if event.starts_with("Worktree") && failure.is_empty() {
                failure = format!("exit code {code}");
            }
        }
        if !failure.is_empty() {
            res.failed = true;
            rec.insert("failed".into(), json!(failure));
            // Source: hooks.md:982-996 - onFailure "block" makes a failure do what exit 2 does on the event (on
            // PermissionRequest it denies); never on Stop / SubagentStop
            let blocks = block_on_fail && !FAIL_OPEN_EVENTS.contains(&event);
            if !DISCARD_ALL.contains(&event) {
                let n = notice.clone().unwrap_or_else(|| failure.clone());
                res.notices.push(if blocks { format!("{} hook error: [{name}]: {n}; blocking because onFailure is \"block\"", fold.label) }
                                 else { format!("{} hook error: {n}", fold.label) });
            }
            if !blocks && raw.timed_out && event == "PreToolUse" {
                // SDK-23-57: a PreToolUse timeout blocks the call unless another hook denied; the turn continues
                fold.timeouts.push(format!("PreToolUse hook \"{name}\" did not respond before its timeout ({:.0}s)", handler_timeout(event, h)));
            }
            if blocks {
                let why = if raw.timed_out {
                    let t = handler_timeout(event, h);
                    format!("Hook \"{name}\" timed out after {t:.0}s; blocking because onFailure is \"block\"")
                } else {
                    format!("Hook \"{name}\" failed; blocking because onFailure is \"block\": {failure}")
                };
                if event == "PermissionRequest" {
                    res.permission = Some(PermDecision { behavior: "deny".into(), message: why, ..Default::default() });
                } else {
                    res.blocked = true;
                    fold.reasons.push(why);
                    if event == "PreToolUse" || event == "PreModelSwitch" {
                        fold.decisions.push("deny".into());
                    }
                }
            }
        }
        // LOG-01-311 (hooks.md:429): a `once` handler is removed after its first successful run; a run that fails,
        // blocks with exit 2 or times out stays
        if truthy(h.get("once")) && failure.is_empty() && code == 0 && !raw.timed_out && raw.prompt.as_ref().is_none_or(|p| p.0) {
            self.once_done.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(handler_id(event, h));
        }
    }

    /// Apply one JSON output object (hooks.md:1088-1285). `exit2`: the hook also exited 2.
    fn apply_json(&self, event: &str, d: &Map<String, Value>, exit2: bool, fold: &mut Fold, res: &mut HookResult) {
        let hso = d.get("hookSpecificOutput").and_then(Value::as_object).cloned().unwrap_or_default();
        // Source: hooks.md:1129-1130 - continue: false stops Claude; stopReason is shown to the user
        if d.get("continue") == Some(&Value::Bool(false)) && !DISCARD_SYS.contains(&event) {
            res.stop = Some(s_of(d.get("stopReason")));
        }
        // Source: hooks.md:1132 - systemMessage: a warning shown to the user
        if !DISCARD_SYS.contains(&event) {
            if let Some(m) = d.get("systemMessage").and_then(Value::as_str).filter(|m| !m.trim().is_empty()) {
                res.system_messages.push(m.to_string());
            }
        }
        let legacy = d.get("decision").and_then(Value::as_str).unwrap_or("");
        match event {
            "PreToolUse" | "PreModelSwitch" => {
                // Source: hooks.md:2091-2095, 2116 - permissionDecision; the deprecated "approve" / "block" map to
                // allow / deny; PreModelSwitch also cancels on a top-level block (hooks.md:3671)
                let pd = hso.get("permissionDecision").and_then(Value::as_str).map(String::from).or_else(|| match legacy {
                    "approve" => Some("allow".into()),
                    "block" => Some("deny".into()),
                    _ => None,
                });
                let pd = pd.filter(|p| ["allow", "deny", "ask", "defer"].contains(&p.as_str()) && !(event == "PreModelSwitch" && p == "defer"));
                if let Some(p) = pd {
                    let first = [hso.get("permissionDecisionReason"), d.get("reason")];
                    let r = first.into_iter().find(|v| truthy(*v)).map(s_of).unwrap_or_default();
                    match p.as_str() {
                        "deny" => {
                            res.blocked = true;
                            fold.reasons.push(if r.is_empty() { "blocked by a hook (no reason given)".into() } else { r });
                        }
                        "ask" | "defer" => fold.asks.push(r),
                        _ => {}
                    }
                    fold.decisions.push(p.clone());
                    // Source: hooks.md:2093 - updatedInput replaces the whole input; ignored for "defer"
                    if event == "PreToolUse" && p != "defer" && !exit2 {
                        if let Some(u) = hso.get("updatedInput").and_then(Value::as_object) {
                            res.updated_input = Some(u.clone());
                        }
                    }
                } else if event == "PreToolUse" && !exit2 {
                    if let Some(u) = hso.get("updatedInput").and_then(Value::as_object) {
                        res.updated_input = Some(u.clone());
                    }
                }
            }
            "PermissionRequest" => {
                // Source: hooks.md:2286-2292 - decision.behavior allow / deny with updatedInput, message, interrupt
                if let Some(dec) = hso.get("decision").and_then(Value::as_object) {
                    let behavior = dec.get("behavior").and_then(Value::as_str).unwrap_or("");
                    if behavior == "allow" || behavior == "deny" {
                        let p = PermDecision {
                            behavior: behavior.into(),
                            message: s_of(dec.get("message")),
                            interrupt: behavior == "deny" && dec.get("interrupt").and_then(Value::as_bool) == Some(true),
                            updated_input: dec.get("updatedInput").and_then(Value::as_object).cloned().filter(|_| behavior == "allow"),
                        };
                        // a deny from any hook wins over an allow
                        if res.permission.as_ref().is_none_or(|q| q.behavior != "deny") {
                            res.permission = Some(p);
                        }
                    }
                }
            }
            _ => {
                if legacy == "block" && DECISION_BLOCK.contains(&event) {
                    res.blocked = true;
                    let r = s_of(d.get("reason"));
                    fold.reasons.push(if r.is_empty() { "blocked by a hook (no reason given)".into() } else { r });
                }
                if event == "UserPromptSubmit" && hso.get("suppressOriginalPrompt").and_then(Value::as_bool) == Some(true) {
                    res.suppress_prompt = true;
                }
                if event == "PostToolUse" {
                    // Source: hooks.md:2410-2411 - updatedToolOutput (or updatedMCPToolOutput) replaces what Claude sees
                    if let Some(u) = hso.get("updatedToolOutput").or(hso.get("updatedMCPToolOutput")).filter(|v| !v.is_null()) {
                        res.updated_output = Some(u.clone());
                    }
                }
            }
        }
        // Source: hooks.md:2094 - additionalContext is ignored with "defer"; hooks.md:3671 PreModelSwitch has none
        let deferred = hso.get("permissionDecision").and_then(Value::as_str) == Some("defer");
        if !NO_CONTEXT.contains(&event) && !deferred {
            for c in [d.get("additionalContext"), hso.get("additionalContext")] {
                if truthy(c) {
                    // Fix SA-H1 (security audit 2026-11-25) + Source: hooks.md:1171
                    res.context.push(escape_reminder_tags(&s_of(c)));
                }
            }
        }
    }

    fn finish(&self, event: &str, fold: Fold, mut res: HookResult) -> HookResult {
        // Source: hooks.md:2097 (PreToolUse) and 3694 (PreModelSwitch) - deny > defer > ask > allow; this harness has a
        // user to ask, so defer is treated as ask
        // SDK-23-57: a PreToolUse hook that timed out blocks the call when no other hook denied it
        let mut fold = fold;
        if event == "PreToolUse" && !res.blocked && !fold.timeouts.is_empty() {
            res.blocked = true;
            fold.reasons = std::mem::take(&mut fold.timeouts);
            fold.decisions.push("deny".into());
        }
        let has = |x: &str| fold.decisions.iter().any(|d| d == x);
        if !res.blocked && (has("ask") || has("defer")) {
            res.ask = true;
            let a: Vec<String> = fold.asks.into_iter().filter(|a| !a.is_empty()).collect();
            res.ask_reason = self.cap(&a.join("\n"), event);
        }
        res.allow = !res.blocked && !res.ask && has("allow");
        res.reason = self.cap(&fold.reasons.join("\n"), event);
        let ctx = std::mem::take(&mut res.context);
        res.context = ctx.iter().map(|c| self.cap(c, event)).collect();
        res.system_messages = std::mem::take(&mut res.system_messages).iter().map(|c| self.cap(c, event)).collect();
        for m in &res.system_messages {
            // Source: hooks.md:150 - systemMessage surfaces a message to the user
            crate::events::bus().emit(&self.session_id, "hook_message", crate::data!("event" => event, "text" => m.clone()));
        }
        res.notices = std::mem::take(&mut res.notices).iter().map(|c| self.cap(c, event)).collect();
        for m in &res.notices {
            // CC2-08-111, W004-35, W005-4: a hook failure is shown to the user, not only written to the trajectory
            crate::events::bus().emit(&self.session_id, "hook_message", crate::data!("event" => event, "kind" => "error", "text" => m.clone()));
        }
        res
    }

    /// A hook the caller does not wait for (Notification, SessionEnd, StopFailure: output ignored).
    pub fn fire_and_forget(self: &Arc<Self>, event: &str, key: Option<&str>, fields: Map<String, Value>) {
        if !self.active(event) {
            return;
        }
        let (me, ev, k) = (self.clone(), event.to_string(), key.map(String::from));
        tokio::spawn(async move {
            let _ = me.run(&ev, k.as_deref(), fields).await;
        });
    }
}

/// Source: hooks.md:3040-3046 - StopFailure's `error` type, read from the error text.
pub fn stop_failure_type(err: &str) -> &'static str {
    let e = err.to_lowercase();
    if e.contains("429") || e.contains("rate limit") || e.contains("rate_limit") {
        "rate_limit"
    } else if e.contains("401") || e.contains("403") || e.contains("unauthorized") || e.contains("api key") {
        "authentication_failed"
    } else if e.contains("max_tokens") || e.contains("max output") {
        "max_output_tokens"
    } else if e.contains("404") || e.contains("model not found") || e.contains("model_not_found") {
        "model_not_found"
    } else if e.contains("400") || e.contains("invalid request") {
        "invalid_request"
    } else if e.contains("500") || e.contains("502") || e.contains("503") || e.contains("529") || e.contains("overloaded") {
        "server_error"
    } else {
        "unknown"
    }
}

/// Source: hooks.md:3406-3408 - a WorktreeCreate command hook's path: the last non-empty stdout line, ANSI codes
/// stripped; relative paths resolve against the directory the hook ran in.
pub fn worktree_path_of(stdout: &str, cwd: &str) -> Option<String> {
    static ANSI: OnceLock<Regex> = OnceLock::new();
    let rx = ANSI.get_or_init(|| Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*(\x07|\x1b\\)").unwrap());
    let clean = rx.replace_all(stdout, "");
    let line = clean.lines().map(str::trim).rfind(|l| !l.is_empty())?.to_string();
    let p = std::path::Path::new(&line);
    let full = if p.is_absolute() { p.to_path_buf() } else { std::path::Path::new(cwd).join(p) };
    // collapse . and .. segments
    let mut out = std::path::PathBuf::new();
    for c in full.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    Some(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_p2;

#[cfg(test)]
mod audit_tests {
    use super::*;

    #[test]
    fn http_hook_env_and_ssrf_blocked_rs_02() {
        assert!(is_denied_hook_env("ARCNAVE_API_KEY", &[]));
        assert!(is_denied_hook_env("BRIDGE_TOKEN", &[]));
        assert!(is_denied_hook_env("AWS_SECRET_ACCESS_KEY", &["AWS_SECRET_ACCESS_KEY".into()]));
        assert!(!is_denied_hook_env("PUBLIC_HEADER_TAG", &["AWS_SECRET_ACCESS_KEY".into()]));

        assert!(validate_http_hook_url("http://169.254.169.254/latest/meta-data/", false).is_err());
        assert!(validate_http_hook_url("http://127.0.0.1:8080/hook", false).is_err());
        assert!(validate_http_hook_url("http://localhost/hook", false).is_err());
        assert!(validate_http_hook_url("http://10.0.0.5/hook", false).is_err());
        assert!(validate_http_hook_url("http://192.168.1.1/hook", false).is_err());
        assert!(validate_http_hook_url("file:///etc/passwd", false).is_err());
        assert!(validate_http_hook_url("https://hooks.example.com/notify", false).is_ok());
    }

    #[test]
    fn handler_timeout_rejects_non_finite_and_clamps_rs_09() {
        let mut h = Map::new();
        h.insert("timeout".into(), json!("inf"));
        let t = handler_timeout("PreToolUse", &h);
        assert!(t.is_finite() && t > 0.0 && t <= 3600.0);
        let _ = Duration::from_secs_f64(t);

        h.insert("timeout".into(), json!("NaN"));
        let t2 = handler_timeout("PreToolUse", &h);
        assert!(t2.is_finite() && t2 > 0.0);

        h.insert("timeout".into(), json!(1e30));
        let t3 = handler_timeout("PreToolUse", &h);
        assert_eq!(t3, 3600.0);
    }

    #[test]
    fn deadline_pacing_note_fires_once_at_65pct_only_with_finite_deadline() {
        let mut s = Settings::default();
        s.budget.budget_notes = false;
        let s = Arc::new(s);

        // No deadline and no configured wall -> never fires.
        let mut s0 = (*s).clone();
        s0.budget.max_wall_s = 0;
        let s0 = Arc::new(s0);
        let mut h_unbounded = Hooks::new(s0.clone(), HookState::new(&s0, "standard", None));
        h_unbounded.s.t0 = Instant::now() - Duration::from_secs(500);
        assert!(h_unbounded.deadline_pacing_note().is_none());

        // Only the configured wall (budget.max_wall_s, no caller deadline) -> fires at 65% of it.
        let mut cfg = (*s).clone();
        cfg.budget.max_wall_s = 840;
        let cfg = Arc::new(cfg);
        let mut hw = Hooks::new(cfg.clone(), HookState::new(&cfg, "standard", None));
        hw.s.t0 = Instant::now() - Duration::from_secs(500);
        assert!(hw.deadline_pacing_note().is_none());
        hw.s.t0 = Instant::now() - Duration::from_secs(560);
        let iv = hw.deadline_pacing_note().expect("configured wall alone should pace");
        assert!(iv.note.contains("About 280s remain"), "{}", iv.note);

        // Finite deadline (240s, max_wall_s=210s): silent before 65% (<136.5s), fires once at 70%.
        let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", Some(240.0)));
        h.s.t0 = Instant::now() - Duration::from_secs(100);
        assert!(h.deadline_pacing_note().is_none());

        h.s.t0 = Instant::now() - Duration::from_secs(150);
        let iv = h.deadline_pacing_note().expect("should fire once at 65%+");
        assert_eq!(iv.name, "deadline_pacing");
        assert_eq!(iv.control, "continue");
        assert!(iv.note.contains("verify") || iv.note.contains("verified"), "{}", iv.note);
        // One-shot: second call returns None.
        assert!(h.deadline_pacing_note().is_none());
    }

    #[test]
    fn final_save_pacing_fires_once_at_85pct_of_the_wall() {
        let mut cfg = Settings::default();
        cfg.budget.budget_notes = false;
        cfg.budget.max_wall_s = 840;
        let cfg = Arc::new(cfg);
        let mut h = Hooks::new(cfg.clone(), HookState::new(&cfg, "standard", None));
        h.s.t0 = Instant::now() - Duration::from_secs(700);
        assert!(h.final_save_pacing_note().is_none(), "83%: not yet");
        h.s.t0 = Instant::now() - Duration::from_secs(720);
        let iv = h.final_save_pacing_note().expect("fires at 85%+");
        assert!(iv.note.contains("About 120s remain") && iv.note.contains("path the task asks for"), "{}", iv.note);
        assert!(h.final_save_pacing_note().is_none(), "one-shot");
        let mut u = Settings::default();
        u.budget.budget_notes = false;
        u.budget.max_wall_s = 0;
        let u = Arc::new(u);
        let mut hu = Hooks::new(u.clone(), HookState::new(&u, "standard", None));
        hu.s.t0 = Instant::now() - Duration::from_secs(5000);
        assert!(hu.final_save_pacing_note().is_none(), "no wall, no cue");
    }

    #[test]
    fn early_deliverable_pacing_fires_once_at_40pct_only_when_no_files_written() {
        let mut s = Settings::default();
        s.budget.budget_notes = false;
        let s = Arc::new(s);

        // No deadline and no configured wall -> never fires.
        let mut s0 = (*s).clone();
        s0.budget.max_wall_s = 0;
        let s0 = Arc::new(s0);
        let mut h_unbounded = Hooks::new(s0.clone(), HookState::new(&s0, "standard", None));
        h_unbounded.s.t0 = Instant::now() - Duration::from_secs(500);
        assert!(h_unbounded.early_deliverable_pacing_note(0).is_none());

        // Only the configured wall (budget.max_wall_s=840, no caller deadline) -> fires at 40% of it.
        let mut cfg = (*s).clone();
        cfg.budget.max_wall_s = 840;
        let cfg = Arc::new(cfg);
        let mut hw = Hooks::new(cfg.clone(), HookState::new(&cfg, "standard", None));
        hw.s.t0 = Instant::now() - Duration::from_secs(400);
        assert!(hw.early_deliverable_pacing_note(0).is_some());

        // Finite deadline (240s, max_wall_s=210s): silent before 40% (<84s).
        let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", Some(240.0)));
        h.s.t0 = Instant::now() - Duration::from_secs(60);
        assert!(h.early_deliverable_pacing_note(0).is_none());

        // At 45% (95s), stays silent when a file has already been written.
        h.s.t0 = Instant::now() - Duration::from_secs(95);
        assert!(h.early_deliverable_pacing_note(1).is_none());

        // At 45% with 0 files written -> fires once.
        let iv = h.early_deliverable_pacing_note(0).expect("should fire once at 40%+ with 0 files written");
        assert_eq!(iv.name, "early_deliverable_pacing");
        assert_eq!(iv.control, "continue");
        assert!(iv.note.contains("no deliverable file"), "{}", iv.note);
        // One-shot: second call returns None.
        assert!(h.early_deliverable_pacing_note(0).is_none());

        // Past 65% window -> stays silent (deadline_pacing_note handles >=65%).
        let mut h_late = Hooks::new(s.clone(), HookState::new(&s, "standard", Some(240.0)));
        h_late.s.t0 = Instant::now() - Duration::from_secs(150);
        assert!(h_late.early_deliverable_pacing_note(0).is_none());
    }
}
