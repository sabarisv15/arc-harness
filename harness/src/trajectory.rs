//! Port of harness/trajectory.py: one JSONL file per session, everything the harness did, replayable.

use crate::config::Settings;
use crate::llm::py_dumps;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct Trajectory {
    pub session_id: String,
    pub root: PathBuf,
    pub path: PathBuf,
    started: Instant,
    lock: Arc<Mutex<()>>,
}

/// One lock per file: records from the run and from the API's worker threads must not interleave inside a line.
fn lock_for(p: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut m = LOCKS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    m.entry(p.to_path_buf()).or_default().clone()
}

pub fn now_s() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

impl Trajectory {
    pub fn new(session_id: &str, user: &str, root: Option<&Path>, settings: &Settings) -> std::io::Result<Self> {
        // the API checks session ids; a name with a separator would also put the file outside the folder
        if session_id.is_empty() || session_id.contains(['/', '\\']) || session_id.contains("..") {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("bad session id {session_id:?}")));
        }
        let root = root.map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(&settings.paths.trajectories_dir));
        std::fs::create_dir_all(&root)?;
        let path = root.join(format!("{session_id}.jsonl"));
        let t = Self { session_id: session_id.into(), lock: lock_for(&path), root, path, started: Instant::now() };
        t.record("session_start", json!({"user": user}));
        Ok(t)
    }

    /// {"t": seconds since start (3 decimals), "ts": epoch seconds, "kind": kind, ...data}; data keys win, as dict.update.
    pub fn record(&self, kind: &str, data: Value) {
        // LOG-02a-113, TOOLS-16-24: credential tokens are redacted from the saved transcript
        let mut data = data;
        crate::gates::redact_value(&mut data);
        let t = (self.started.elapsed().as_secs_f64() * 1000.0).round() / 1000.0;
        let mut rec = Map::new();
        rec.insert("t".into(), json!(t));
        rec.insert("ts".into(), json!(now_s()));
        rec.insert("kind".into(), json!(kind));
        if let Value::Object(d) = data {
            for (k, v) in d {
                rec.insert(k, v);
            }
        }
        let line = py_dumps(&Value::Object(rec)) + "\n";
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    /// The records of a file; lines that are not a JSON object (a line cut by a crash) are skipped.
    pub fn read(path: &Path) -> Vec<Map<String, Value>> {
        let Ok(b) = std::fs::read(path) else { return vec![] };
        String::from_utf8_lossy(&b).lines()
            .filter_map(|l| match serde_json::from_str::<Value>(crate::pystr::strip(l)) {
                Ok(Value::Object(o)) => Some(o),
                _ => None,
            })
            .collect()
    }

    /// The *.jsonl files, newest first (a file removed meanwhile is left out).
    pub fn list_sessions(root: Option<&Path>, settings: &Settings) -> Vec<PathBuf> {
        let r = root.map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(&settings.paths.trajectories_dir));
        let mut v: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&r).into_iter().flatten().flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl") && p.is_file())
            .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
            .collect();
        v.sort_by(|a, b| b.0.cmp(&a.0));
        v.into_iter().map(|(_, p)| p).collect()
    }
}

fn num(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Number(n)) => n.as_i64().unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        _ => 0,
    }
}

fn head(v: Option<&Value>, n: usize) -> String {
    v.and_then(Value::as_str).map(|s| s.chars().take(n).collect()).unwrap_or_default()
}

/// Compact stats used by receipts and the sessions list (same keys and order as Python).
pub fn summarize_session(path: &Path) -> Value {
    let (mut steps, mut tool_calls, mut prompt, mut completion, mut reasoning, mut cached) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    let (mut errors, mut approvals) = (0i64, 0i64);
    let mut interventions = vec![];
    let mut files = BTreeSet::new();
    let (mut task, mut user, mut fin) = (String::new(), String::new(), String::new());
    let mut wall = json!(0.0);
    for rec in Trajectory::read(path) {
        match rec.get("kind").and_then(Value::as_str).unwrap_or("") {
            "session_start" => user = rec.get("user").and_then(Value::as_str).unwrap_or("").into(),
            "task" => task = head(rec.get("text"), 300),
            "llm" => {
                steps += 1;
                prompt += num(rec.get("prompt_tokens"));
                completion += num(rec.get("completion_tokens"));
                reasoning += num(rec.get("reasoning_tokens"));
                // the server's cache count when the record has one (GH1-20-168), else the harness estimate
                cached += match rec.get("cached_tokens") {
                    Some(c) if !c.is_null() => num(Some(c)),
                    _ => num(rec.get("cached_est")),
                };
            }
            "tool" => {
                tool_calls += 1;
                let r = match rec.get("result") {
                    Some(Value::String(s)) => s.clone(),
                    Some(v) => py_dumps(v),
                    None => String::new(),
                };
                if r.chars().take(40).collect::<String>().contains("[error]") {
                    errors += 1;
                }
                if let Some(Value::Array(fs)) = rec.get("files") {
                    for f in fs {
                        files.insert(f.as_str().map(String::from).unwrap_or_else(|| f.to_string()));
                    }
                }
            }
            "hook" => interventions.push(rec.get("name").cloned().unwrap_or(Value::Null)),
            "approval" => approvals += 1,
            "final" => fin = head(rec.get("text"), 500),
            _ => {}
        }
        if let Some(t) = rec.get("t") {
            wall = t.clone();
        }
    }
    json!({"steps": steps, "tool_calls": tool_calls, "interventions": interventions, "prompt_tokens": prompt,
           "completion_tokens": completion, "reasoning_tokens": reasoning, "cached_tokens": cached,
           "files": files.into_iter().collect::<Vec<_>>(), "task": task, "user": user, "final": fin,
           "errors": errors, "wall_s": wall, "approvals": approvals})
}
