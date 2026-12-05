//! Item 84: full trace of every tool call and its raw output, searchable (history_search / history_read over raw
//! tool I/O, not just messages). One JSONL per session under trace/; credentials are redacted before writing.
//! Harness trajectories (kind "tool") can be imported so pre-ArcMate sessions are searchable too.

use super::{append_jsonl, clip, new_id, now_s, read_jsonl, relevance, safe, Intel};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn dir(i: &Intel) -> PathBuf {
    i.path("trace")
}

/// Record one tool call. Returns the trace id (cite it as `trace:<id>`).
pub fn record(i: &Intel, tool: &str, args: &Value, output: &str, ok: bool, ms: u64) -> String {
    let id = new_id("t");
    let mut rec = json!({"id": id, "ts": now_s(), "session": i.id.session, "user": i.id.user,
                         "project": i.id.project, "tool": tool, "args": args, "output": output, "ok": ok, "ms": ms});
    crate::gates::redact_value(&mut rec);
    let _ = append_jsonl(&dir(i).join(format!("{}.jsonl", safe(&i.id.session))), &rec);
    id
}

pub fn import_trajectory(i: &Intel, path: &Path) -> usize {
    let session = path.file_stem().and_then(|s| s.to_str()).unwrap_or("imported").to_string();
    let out = dir(i).join(format!("{}.jsonl", safe(&session)));
    let have: Vec<String> = read_jsonl(&out).iter().filter_map(|r| r.get("src").and_then(|s| s.as_str()).map(String::from)).collect();
    let mut n = 0;
    for (k, r) in read_jsonl(path).iter().enumerate() {
        if r.get("kind").and_then(|x| x.as_str()) != Some("tool") {
            continue;
        }
        let src = format!("{session}#{k}");
        if have.contains(&src) {
            continue;
        }
        let output = match r.get("result") {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        };
        let rec = json!({"id": new_id("t"), "ts": r.get("ts").cloned().unwrap_or(json!(0)), "session": session,
                         "user": i.id.user, "tool": r.get("name").cloned().unwrap_or(json!("?")),
                         "args": r.get("args").cloned().unwrap_or(json!({})), "output": output,
                         "ok": !r.get("blocked").and_then(|b| b.as_bool()).unwrap_or(false), "ms": 0, "src": src});
        let _ = append_jsonl(&out, &rec);
        n += 1;
    }
    n
}

/// Harness trajectory folders to search in place (the runtime's trajectories dir, plus ARCMATE_TRACE_DIRS).
pub fn traj_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var("ARCMATE_TRACE_DIRS").ok().map(|s| s.split(':').filter(|x| !x.is_empty()).map(PathBuf::from).collect()).unwrap_or_default();
    if let Some(r) = crate::arcmate::runtime::rt() {
        v.push(PathBuf::from(&r.base.paths.trajectories_dir));
    }
    v
}

fn looks_failed(out: &str) -> bool {
    let h: String = out.trim_start().chars().take(40).collect::<String>().to_lowercase();
    h.starts_with("[error") || h.starts_with("error") || h.starts_with("[denied") || h.starts_with("[blocked") || h.contains("exit code: 1") || h.starts_with("traceback")
}

/// The last tool records of a trajectory, reading at most `max_bytes` from the end (cheap per-turn checks).
pub fn trajectory_tail(path: &Path, max_bytes: u64, n: usize) -> Vec<Value> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return vec![] };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len <= max_bytes {
        let v = from_trajectory(path);
        let k = v.len().saturating_sub(n);
        return v[k..].to_vec();
    }
    let _ = f.seek(SeekFrom::Start(len - max_bytes));
    let mut buf = Vec::new();
    let _ = f.take(max_bytes).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
    let tmp = std::env::temp_dir().join(format!("mr_tail_{}_{}.jsonl", safe(&stem), std::process::id()));
    // skip the first (partial) line, reuse the parser
    let body: String = text.split_once('\n').map(|x| x.1).unwrap_or("").to_string();
    if std::fs::write(&tmp, body).is_err() {
        return vec![];
    }
    let mut v = from_trajectory(&tmp);
    let _ = std::fs::remove_file(&tmp);
    for r in v.iter_mut() {
        r["id"] = json!(format!("{}~tail", r["id"].as_str().unwrap_or("")));
    }
    let k = v.len().saturating_sub(n);
    v.split_off(k)
}

/// Trajectory file -> trace records (id = tj:<file stem>:<line>, stable across reads).
pub fn from_trajectory(path: &Path) -> Vec<Value> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
    let session = stem.split("--").next().unwrap_or(&stem).to_string();
    read_jsonl(path).into_iter().enumerate().filter(|(_, r)| r.get("kind").and_then(|x| x.as_str()) == Some("tool")).map(|(k, r)| {
        let output = match r.get("result") { Some(Value::String(s)) => s.clone(), Some(v) => v.to_string(), None => String::new() };
        // deferred tools run through use_tool {name, arguments}: index them under their real name
        let (tool, args) = match (r.get("name").and_then(|x| x.as_str()), r.get("args")) {
            (Some("use_tool"), Some(a)) if a["name"].is_string() => (a["name"].clone(), a.get("arguments").cloned().unwrap_or(json!({}))),
            _ => (r.get("name").cloned().unwrap_or(json!("?")), r.get("args").cloned().unwrap_or(json!({}))),
        };
        let ok = !r.get("blocked").and_then(|b| b.as_bool()).unwrap_or(false) && !looks_failed(&output);
        json!({"id": format!("tj:{stem}:{k}"), "ts": r.get("ts").cloned().unwrap_or(json!(0)), "session": session, "agent_sid": stem,
               "tool": tool, "args": args,
               "output": output, "ok": ok, "ms": (r.get("duration_s").and_then(|d| d.as_f64()).unwrap_or(0.0) * 1000.0) as u64})
    }).collect()
}

fn all(i: &Intel, session: Option<&str>) -> Vec<Value> {
    let mut v = vec![];
    let mut files: Vec<PathBuf> = vec![];
    for d in std::iter::once(dir(i)).chain(traj_dirs()) {
        if let Ok(rd) = std::fs::read_dir(&d) {
            files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "jsonl").unwrap_or(false)));
        }
    }
    files.sort();
    let own = dir(i);
    for f in files {
        let stem = f.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
        if let Some(s) = session {
            if stem != safe(s) && stem.split("--").next() != Some(s) {
                continue;
            }
        }
        if f.starts_with(&own) { v.extend(read_jsonl(&f)); } else { v.extend(from_trajectory(&f)); }
    }
    v
}

#[derive(Debug, Default, Clone)]
pub struct Query {
    pub text: String,
    pub regex: bool,
    pub tool: Option<String>,
    pub session: Option<String>,
    pub only_errors: bool,
    pub since: Option<f64>,
    pub limit: usize,
}

fn snippet(hay: &str, at: usize, n: usize) -> String {
    let start = hay[..at.min(hay.len())].char_indices().rev().nth(n / 2).map(|(k, _)| k).unwrap_or(0);
    clip(&hay[start..], n)
}

/// Search raw tool I/O. Hits carry id, tool, session, where it matched and a snippet around the match.
pub fn search(i: &Intel, q: &Query) -> Result<Vec<Value>, String> {
    let re = if q.regex { Some(regex::Regex::new(&format!("(?i){}", q.text)).map_err(|e| format!("bad regex: {e}"))?) } else { None };
    let ql = q.text.to_lowercase();
    let mut hits: Vec<(f64, f64, Value)> = vec![];
    for r in all(i, q.session.as_deref()) {
        if let Some(t) = &q.tool {
            if r.get("tool").and_then(|x| x.as_str()) != Some(t.as_str()) {
                continue;
            }
        }
        if q.only_errors && r.get("ok").and_then(|x| x.as_bool()).unwrap_or(true) {
            continue;
        }
        let ts = r.get("ts").and_then(|x| x.as_f64()).unwrap_or(0.0);
        if q.since.map(|s| ts < s).unwrap_or(false) {
            continue;
        }
        let args = r.get("args").map(|a| a.to_string()).unwrap_or_default();
        let out = r.get("output").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let tool = r.get("tool").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let (score, field, pos, hay) = if q.text.is_empty() {
            (1.0, "any", 0, out.clone())
        } else if let Some(re) = &re {
            if let Some(m) = re.find(&out) { (1.0, "output", m.start(), out.clone()) }
            else if let Some(m) = re.find(&args) { (0.9, "args", m.start(), args.clone()) }
            else { continue }
        } else if let Some(p) = out.to_lowercase().find(&ql) {
            (1.0, "output", p, out.clone())
        } else if let Some(p) = args.to_lowercase().find(&ql) {
            (0.9, "args", p, args.clone())
        } else {
            let s = relevance(&q.text, &format!("{tool} {args} {out}"));
            if s < 0.5 {
                continue;
            }
            (s * 0.8, "terms", 0, out.clone())
        };
        let pos = if hay.is_char_boundary(pos) { pos } else { 0 };
        hits.push((score, ts, json!({"id": r["id"], "tool": tool, "session": r["session"], "ok": r["ok"], "ts": ts,
                                      "match": field, "args": clip(&args, 120), "snippet": snippet(&hay, pos, 200),
                                      "output_chars": out.chars().count()})));
    }
    hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal)));
    Ok(hits.into_iter().take(if q.limit == 0 { 10 } else { q.limit }).map(|h| h.2).collect())
}

/// Read one traced call in full (output paged by char offset/limit).
pub fn read(i: &Intel, id: &str, offset: usize, limit: usize) -> Option<Value> {
    let r = all(i, None).into_iter().find(|r| r.get("id").and_then(|x| x.as_str()) == Some(id))?;
    let out = r.get("output").and_then(|x| x.as_str()).unwrap_or("");
    let total = out.chars().count();
    let lim = if limit == 0 { 4000 } else { limit };
    let page: String = out.chars().skip(offset).take(lim).collect();
    let next = if offset + lim < total { json!(offset + lim) } else { Value::Null };
    Some(json!({"id": id, "tool": r["tool"], "session": r["session"], "ts": r["ts"], "ok": r["ok"], "ms": r["ms"],
                "args": r["args"], "output": page, "offset": offset, "total_chars": total, "next_offset": next}))
}

/// Per-session listing (newest first) for history browsing.
pub fn sessions(i: &Intel) -> Vec<Value> {
    let mut m: std::collections::BTreeMap<String, (usize, f64, usize)> = Default::default();
    for r in all(i, None) {
        let s = r.get("session").and_then(|x| x.as_str()).unwrap_or("?").to_string();
        let e = m.entry(s).or_default();
        e.0 += 1;
        e.1 = e.1.max(r.get("ts").and_then(|x| x.as_f64()).unwrap_or(0.0));
        if !r.get("ok").and_then(|x| x.as_bool()).unwrap_or(true) {
            e.2 += 1;
        }
    }
    let mut v: Vec<Value> = m.into_iter().map(|(s, (n, t, e))| json!({"session": s, "calls": n, "errors": e, "last_ts": t})).collect();
    v.sort_by(|a, b| b["last_ts"].as_f64().partial_cmp(&a["last_ts"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    v
}
