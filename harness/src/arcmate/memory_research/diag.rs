//! Item 39: self-diagnostics.
//! - record(): issues with severity + a normalised signature (numbers/ids/paths stripped) so repeats cluster;
//!   mirrored into the core `diagnostics` table.
//! - detectors: user frustration in a message, repeated tool failures and identical-call loops in a trace window.
//! - health(): RAM, disk, data dir writable, configured models, recent model errors, schema errors.
//! - report(): clusters with counts, first/last seen and a suggested next step.

use super::{append_jsonl, clip, now_s, read_jsonl, Intel};
use serde_json::{json, Value};

pub fn signature(kind: &str, detail: &str) -> String {
    let re = regex::Regex::new(r"(?i)(/[\w.\-/]+|\b[0-9a-f]{8,}\b|\d+(\.\d+)?)").unwrap();
    let d = re.replace_all(detail, "#").to_string();
    format!("{kind}:{}", clip(&d.to_lowercase(), 80))
}

pub fn record(i: &Intel, kind: &str, detail: &str, severity: &str) -> Value {
    let sev = match severity { "low" | "medium" | "high" | "critical" => severity, _ => "medium" };
    let detail = crate::arcmate::redact::redact(detail);
    let rec = json!({"ts": now_s(), "session": i.id.session, "kind": kind, "severity": sev, "detail": clip(&detail, 2000), "sig": signature(kind, &detail)});
    let _ = append_jsonl(&i.path("diagnostics.jsonl"), &rec);
    if let Some(r) = crate::arcmate::runtime::rt() {
        r.store.diag(&i.id.session, kind, &clip(&detail, 2000));
    }
    rec
}

/// Frustration cues in a user message: (score 0..1, cues).
pub fn frustration(text: &str) -> (f64, Vec<String>) {
    let l = text.to_lowercase();
    let cues = ["doesn't work", "does not work", "not working", "still broken", "still not", "again?", "you keep", "useless",
                "wtf", "this is wrong", "that's wrong", "thats wrong", "i already told you", "i said", "stop doing", "why did you",
                "frustrat", "annoying", "waste of time", "terrible", "seriously"];
    let mut hit: Vec<String> = cues.iter().filter(|c| l.contains(*c)).map(|c| c.to_string()).collect();
    let letters: Vec<char> = text.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() >= 12 && letters.iter().filter(|c| c.is_uppercase()).count() * 10 >= letters.len() * 7 {
        hit.push("ALL CAPS".into());
    }
    if text.contains("!!") || text.contains("??") {
        hit.push("repeated punctuation".into());
    }
    ((hit.len() as f64 / 2.0).min(1.0), hit)
}

/// Tool failure / loop detection over trace records [{tool, args, ok, output}], oldest first.
pub fn tool_issues(trace: &[Value]) -> Vec<Value> {
    let mut out = vec![];
    let mut fails: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    for r in trace {
        if r["ok"] == json!(false) {
            let e = fails.entry(r["tool"].as_str().unwrap_or("?").to_string()).or_default();
            e.0 += 1;
            e.1 = clip(r["output"].as_str().unwrap_or(""), 160);
        }
    }
    for (t, (n, last)) in fails {
        if n >= 3 {
            out.push(json!({"kind": "repeated_tool_failure", "tool": t, "count": n, "last_error": last,
                            "nudge": format!("{t} failed {n} times; stop retrying the same call, read the error and change approach")}));
        }
    }
    let mut run = 1;
    for w in trace.windows(2) {
        if w[0]["tool"] == w[1]["tool"] && w[0]["args"] == w[1]["args"] {
            run += 1;
            if run == 4 {
                out.push(json!({"kind": "call_loop", "tool": w[1]["tool"], "count": run,
                                "nudge": format!("{} was called 4 times with identical arguments; it will not change, do something else", w[1]["tool"].as_str().unwrap_or("?"))}));
            }
        } else {
            run = 1;
        }
    }
    out
}

fn meminfo() -> (i64, i64) {
    let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let g = |k: &str| t.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|x| x.parse::<i64>().ok()).unwrap_or(-1);
    (g("MemTotal:") / 1024, g("MemAvailable:") / 1024)
}

#[cfg(unix)]
fn disk_free_mb(p: &std::path::Path) -> i64 {
    use std::os::unix::ffi::OsStrExt;
    let c = match std::ffi::CString::new(p.as_os_str().as_bytes()) { Ok(c) => c, Err(_) => return -1 };
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return -1;
    }
    (s.f_bavail as i64).saturating_mul(s.f_frsize as i64) / (1024 * 1024)
}

#[cfg(not(unix))]
fn disk_free_mb(_p: &std::path::Path) -> i64 {
    -1
}

/// Health checks. `models` = configured endpoint ids; `recent` = core diagnostics rows (newest first).
pub fn health(i: &Intel, models: &[String], recent: &[Value]) -> Value {
    let mut checks = vec![];
    let (tot, avail) = meminfo();
    checks.push(json!({"check": "ram", "ok": !(0..700).contains(&avail), "detail": format!("{avail} MB available of {tot} MB")}));
    let free = disk_free_mb(&i.root);
    checks.push(json!({"check": "disk", "ok": !(0..1024).contains(&free), "detail": format!("{free} MB free at data root")}));
    let probe = i.path(".probe");
    let w = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    checks.push(json!({"check": "data_dir_writable", "ok": w, "detail": i.root.display().to_string()}));
    checks.push(json!({"check": "models_configured", "ok": !models.is_empty(), "detail": models.join(", ")}));
    let hour = now_s() - 3600.0;
    let errs = recent.iter().filter(|d| d["ts"].as_f64().unwrap_or(0.0) >= hour && d["kind"] == json!("llm_error")).count();
    checks.push(json!({"check": "model_errors_last_hour", "ok": errs < 5, "detail": format!("{errs} llm_error rows")}));
    let schema = recent.iter().filter(|d| d["kind"] == json!("ext_schema")).count();
    checks.push(json!({"check": "extension_schemas", "ok": schema == 0, "detail": format!("{schema} schema errors")}));
    let ok = checks.iter().all(|c| c["ok"] == json!(true));
    json!({"ok": ok, "checks": checks})
}

fn suggestion(kind: &str) -> &'static str {
    match kind {
        "llm_error" => "check the endpoint/credential and rate limits; consider a fallback model",
        "repeated_tool_failure" | "tool_error" => "inspect the tool's last error with trace_read; fix inputs or switch tools",
        "call_loop" => "the agent repeated an identical call; tighten the instructions or add a nudge",
        "user_frustration" => "re-read the user's last messages and feedback; confirm the actual goal",
        "feedback_negative" => "review the rated reply and the correction stored in memory",
        "turn_failed" | "empty_reply" => "look at the session trace around the failure",
        _ => "review details",
    }
}

/// Clustered report over our issues + core diagnostics.
pub fn report(i: &Intel, core: &[Value], since: f64) -> Value {
    let mut rows: Vec<Value> = read_jsonl(&i.path("diagnostics.jsonl"));
    // record() mirrors into the core table: count those once
    let mine: std::collections::HashSet<(String, String)> = rows.iter()
        .map(|r| (r["kind"].as_str().unwrap_or("").to_string(), clip(r["detail"].as_str().unwrap_or(""), 2000))).collect();
    for d in core {
        let kind = d["kind"].as_str().unwrap_or("");
        let detail = d["detail"].as_str().unwrap_or("");
        if mine.contains(&(kind.to_string(), detail.to_string())) {
            continue;
        }
        rows.push(json!({"ts": d["ts"], "session": d["session"], "kind": kind, "severity": "medium", "detail": detail, "sig": signature(kind, detail), "core": true}));
    }
    let mut m: std::collections::BTreeMap<String, Value> = Default::default();
    for r in rows.iter().filter(|r| r["ts"].as_f64().unwrap_or(0.0) >= since) {
        let sig = r["sig"].as_str().unwrap_or("").to_string();
        let ts = r["ts"].as_f64().unwrap_or(0.0);
        let e = m.entry(sig.clone()).or_insert_with(|| json!({"sig": sig, "kind": r["kind"], "count": 0, "first": ts, "last": ts, "example": clip(r["detail"].as_str().unwrap_or(""), 200),
                                                               "sessions": [], "suggest": suggestion(r["kind"].as_str().unwrap_or(""))}));
        e["count"] = json!(e["count"].as_u64().unwrap_or(0) + 1);
        e["first"] = json!(e["first"].as_f64().unwrap_or(ts).min(ts));
        e["last"] = json!(e["last"].as_f64().unwrap_or(ts).max(ts));
        let s = r["session"].clone();
        if let Some(a) = e["sessions"].as_array_mut() {
            if !a.contains(&s) && a.len() < 5 {
                a.push(s);
            }
        }
    }
    let mut v: Vec<Value> = m.into_values().filter(|c| !matches!(c["kind"].as_str(), Some("credential_used") | Some("confirmation_requested"))).collect();
    v.sort_by(|a, b| b["count"].as_u64().cmp(&a["count"].as_u64()));
    json!({"clusters": v.into_iter().take(20).collect::<Vec<_>>()})
}
