//! Port of harness/fixes.py (BackgroundJobs is in tools/shell.rs): the note arbiter, the harness-side episode log,
//! the completion gate, the scanned-page check (Z) and the time notes (A). Texts are Python's (py_prompts.json).

use crate::config::FixesConfig;
use crate::pystr::splitlines;
use crate::pytext::{py, pyfmt};
use crate::tools::ScanRec;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- arbiter
pub fn priority(name: &str) -> i64 {
    match name {
        "length_recovery" => 1,
        "reasoning_stall" => 2,
        "loop_warn" | "loop_stop" => 3,
        "completion_gate" => 4,
        "time_90" => 5,
        _ => 9,
    }
}
pub const MAX_AGE: i64 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub name: String,
    pub note: String,
    pub prio: i64,
    pub force: bool,
    pub age: i64,
    pub seq: i64,
}

/// At most ONE blocking note per step: lower priority number wins; a loser waits (at most MAX_AGE steps) unless it
/// carries a control (force), which is never delayed.
#[derive(Debug, Default)]
pub struct NoteArbiter {
    pub queue: Vec<Offer>,
    seq: i64,
    pub dropped: Vec<String>,
    pub deferred: Vec<String>,
}

impl NoteArbiter {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn offer(&mut self, name: &str, note: &str, force: bool) {
        self.seq += 1;
        self.queue.push(Offer { name: name.into(), note: note.into(), prio: priority(name), force, age: 0, seq: self.seq });
    }
    pub fn pending(&self, name: &str) -> bool {
        self.queue.iter().any(|o| o.name == name)
    }
    /// Offers to deliver with the next model call, and the names deferred by a higher priority.
    pub fn take(&mut self) -> (Vec<Offer>, Vec<String>) {
        let Some(wi) = (0..self.queue.len()).min_by_key(|&i| (self.queue[i].prio, self.queue[i].seq)) else {
            return (vec![], vec![]);
        };
        let q = std::mem::take(&mut self.queue);
        let mut out = vec![];
        let mut rest = vec![];
        for (i, o) in q.into_iter().enumerate() {
            if i == wi || o.force { out.push(o) } else { rest.push(o) }
        }
        let mut deferred = vec![];
        for mut o in rest {
            o.age += 1;
            if o.age > MAX_AGE {
                self.dropped.push(o.name);
            } else {
                deferred.push(o.name.clone());
                self.queue.push(o);
            }
        }
        self.deferred.extend(deferred.iter().cloned());
        out.sort_by_key(|o| o.seq);
        (out, deferred)
    }
}

// ---------------------------------------------------------------- harness-side log
#[derive(Debug, Clone)]
pub struct ToolEvent {
    pub step: i64,
    pub tool: String,
    pub args: Map<String, Value>,
    pub result: String,
}

/// What the run did, kept by the harness (not in the model context, so clearing never hides it).
pub struct EpisodeLog {
    pub events: Vec<ToolEvent>,
    pub base: usize,
    pub write_notes: bool,
    pub path: PathBuf,
}

fn py_str_arg(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => if *b { "True".into() } else { String::new() },
        Some(v) => crate::llm::py_dumps(v),
    }
}

fn first_truthy<'a>(a: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    keys.iter().filter_map(|k| a.get(*k)).find(|v| !crate::llm::is_falsy(Some(v)))
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

impl EpisodeLog {
    pub fn new(session_id: &str, state_dir: Option<&Path>, data_dir: &str, write_notes: bool) -> Self {
        let dir = state_dir.map(Path::to_path_buf).unwrap_or_else(|| Path::new(data_dir).join("progress"));
        Self { events: vec![], base: 0, write_notes, path: dir.join(format!("{session_id}.md")) }
    }

    pub fn add(&mut self, step: i64, tool: &str, args: &Map<String, Value>, result: &str) {
        self.events.push(ToolEvent { step, tool: tool.into(), args: args.clone(), result: head(result, 2000) });
        if self.events.len() > 400 {
            self.events.drain(..100);
            self.base = self.base.saturating_sub(100);
        }
        if self.write_notes {
            if let Some(p) = self.path.parent() {
                let _ = std::fs::create_dir_all(p);
            }
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
                let _ = f.write_all((Self::line(self.events.last().unwrap()) + "\n").as_bytes());
            }
        }
    }

    pub fn line(e: &ToolEvent) -> String {
        let what = py_str_arg(first_truthy(&e.args, &["path", "cmd", "poll", "kill", "pattern"]));
        format!("- step {}: {} {} -> {}", e.step, e.tool, head(&what, 100), head(&squash(&e.result), 120))
    }

    pub fn begin_episode(&mut self) {
        self.base = self.events.len();
    }

    pub fn tool_calls(&self) -> usize {
        self.events.len().saturating_sub(self.base)
    }

    /// Index of the last event of this episode whose tool is in `tools`, or -1.
    pub fn last_index(&self, tools: &[&str]) -> i64 {
        (self.base..self.events.len()).rev().find(|&i| tools.contains(&self.events[i].tool.as_str())).map(|i| i as i64).unwrap_or(-1)
    }

    pub fn notes_tail(&self, n: usize) -> String {
        let lines: Vec<String> = match self.write_notes.then(|| std::fs::read_to_string(&self.path)) {
            Some(Ok(t)) => splitlines(&t).into_iter().map(String::from).collect(),
            _ => self.events.iter().map(Self::line).collect(),
        };
        lines[lines.len().saturating_sub(n)..].join("\n")
    }

    pub fn evidence(&self, last_n: usize) -> String {
        self.events[self.events.len().saturating_sub(last_n)..].iter().map(|e| {
            let a = py_str_arg(first_truthy(&e.args, &["cmd", "path"]));
            format!("- {} {}\n  result: {}", e.tool, head(&a, 150), head(&squash(&e.result), 300))
        }).collect::<Vec<_>>().join("\n")
    }
}

// ---------------------------------------------------------------- M
pub struct CompletionGate {
    pub rejections: i64,
    pub verify_asked: bool,
    pub history: Vec<String>,
}

impl Default for CompletionGate {
    fn default() -> Self {
        Self::new()
    }
}

impl CompletionGate {
    pub fn new() -> Self {
        Self { rejections: 0, verify_asked: false, history: vec![] }
    }

    pub fn cap(&self, fixes: &FixesConfig, late: bool) -> i64 {
        if late { fixes.gate_max_rejections_late } else { fixes.gate_max_rejections }
    }

    /// (check number, note) when the final answer should be rejected, else None.
    pub fn check(&mut self, log: &EpisodeLog, fixes: &FixesConfig, task: &str, loop_stopped: bool, late: bool, keep: usize)
                 -> Option<(i64, String)> {
        if self.rejections >= self.cap(fixes, late) {
            return None;
        }
        let hit = if log.tool_calls() == 0 {
            Some((1, py("fixes.GATE_NO_TOOLS").to_string()))
        } else if loop_stopped {
            return None; // after a loop stop only check (1) applies
        } else {
            let w = log.last_index(&["write", "edit"]);
            if w >= 0 && log.last_index(&["bash"]) < w {
                Some((2, py("fixes.GATE_NO_RUN").to_string()))
            } else if !self.verify_asked {
                self.verify_asked = true;
                let ev = log.evidence(keep.max(1));
                let notes = log.notes_tail(12);
                let extra = format!("{}{}", if ev.is_empty() { String::new() } else { format!("Recent commands and results:\n{ev}") },
                                    if notes.is_empty() { String::new() } else { format!("\nProgress notes:\n{notes}") });
                Some((3, pyfmt(py("fixes.GATE_VERIFY"), &[("task", head(task, 1500).into()), ("evidence", extra.into())])))
            } else {
                None
            }
        };
        if let Some((n, _)) = &hit {
            self.rejections += 1;
            self.history.push(format!("check{n}"));
        }
        hit
    }
}

// ---------------------------------------------------------------- Z
fn page_list(by_file: &BTreeMap<String, Vec<i64>>, order: &[String]) -> String {
    order.iter().filter_map(|f| by_file.get(f).map(|p| (f, p))).map(|(f, p)| {
        let name = Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        format!("{name} page(s) {}", crate::tools::docs::ranges(p))
    }).collect::<Vec<_>>().join("; ")
}

/// (check name, note) when a final answer leaves cut-off pages of a PDF transcribed in this message (run_files)
/// unseen, or claims image verification while some transcribed pages were never looked at; else None.
/// `scan` is in the order the files were first recorded (Python's dict order).
pub fn scan_check(scan: &[(String, ScanRec)], final_text: &str, run_files: &BTreeSet<String>) -> Option<(String, String)> {
    let order: Vec<String> = scan.iter().map(|(f, _)| f.clone()).collect();
    let diff = |a: &BTreeSet<i64>, b: &BTreeSet<i64>| a.difference(b).copied().collect::<Vec<_>>();
    let unseen: BTreeMap<String, Vec<i64>> = scan.iter().filter(|(f, _)| run_files.contains(f))
        .map(|(f, r)| (f.clone(), diff(&r.unclear, &r.seen))).filter(|(_, p)| !p.is_empty()).collect();
    if !unseen.is_empty() {
        return Some(("unclear_unseen".into(), pyfmt(py("fixes.SCAN_UNSEEN_NOTE"), &[("pages", page_list(&unseen, &order).into())])));
    }
    if !crate::repetition::py_re("fixes._IMAGE_CLAIM.re").is_match(final_text) {
        return None;
    }
    let ocr_only: BTreeMap<String, Vec<i64>> = scan.iter().map(|(f, r)| (f.clone(), diff(&r.ocr, &r.seen)))
        .filter(|(_, p)| !p.is_empty()).collect();
    if ocr_only.is_empty() {
        return None;
    }
    let seen: BTreeMap<String, Vec<i64>> = scan.iter().filter(|(_, r)| !r.seen.is_empty())
        .map(|(f, r)| (f.clone(), r.seen.iter().copied().collect())).collect();
    let seen_s = if seen.is_empty() { "none".to_string() } else { page_list(&seen, &order) };
    Some(("image_claim".into(), pyfmt(py("fixes.SCAN_CLAIM_NOTE"), &[("seen", seen_s.into()), ("unseen", page_list(&ocr_only, &order).into())])))
}

// ---------------------------------------------------------------- A
pub const TIME_MARKS: [(f64, &str); 3] = [(0.5, "0.5"), (0.75, "0.75"), (0.9, "0.9")];

/// Time notes at 50/75/90 % of the wall limit.
#[derive(Debug, Default, Clone)]
pub struct TimeNotes {
    done: Vec<f64>,
    pub late_issued: bool,
}

impl TimeNotes {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn due(&mut self, wall: f64, limit: f64) -> Option<(f64, String)> {
        let frac = wall / limit.max(1.0);
        let hit = TIME_MARKS.iter().filter(|(t, _)| frac >= *t && !self.done.contains(t)).last()?;
        for (t, _) in TIME_MARKS.iter().filter(|(t, _)| *t <= hit.0) {
            if !self.done.contains(t) {
                self.done.push(*t);
            }
        }
        let note = pyfmt(py(&format!("fixes.TIME_NOTES[{}]", hit.1)), &[("used", wall.into()), ("limit", limit.into())]);
        Some((hit.0, note))
    }
}
