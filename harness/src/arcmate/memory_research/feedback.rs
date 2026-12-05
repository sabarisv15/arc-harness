//! Item 89: feedback capture. Thumbs up/down and corrections on a reply are stored (feedback.jsonl); a correction
//! becomes a pinned `correction` memory in the right scope (so the next session's context carries it and the
//! consolidation job folds it into the profile); a thumbs-down becomes a diagnostic with the rated reply's excerpt.
//! The core serve API's POST /v1/feedback rows (diagnostics kind "feedback") are ingested by the background loop.

use super::{append_jsonl, clip, new_id, now_s, read_json, read_jsonl, write_json, Intel};
use crate::arcmate::store::Store;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default)]
pub struct Feedback {
    pub rating: String, // up | down | none
    pub message_id: Option<i64>,
    pub correction: String,
    pub comment: String,
    pub tags: Vec<String>,
}

impl Feedback {
    pub fn from(a: &Value) -> Feedback {
        Feedback { rating: a["rating"].as_str().unwrap_or("none").to_lowercase(), message_id: a["message_id"].as_i64(),
                   correction: a["correction"].as_str().unwrap_or("").trim().to_string(), comment: a["comment"].as_str().unwrap_or("").trim().to_string(),
                   tags: a["tags"].as_array().map(|x| x.iter().filter_map(|t| t.as_str().map(String::from)).collect()).unwrap_or_default() }
    }
}

fn message_text(st: &Store, id: i64) -> String {
    st.q("SELECT text FROM messages WHERE id=?", &[id.into()]).ok().and_then(|r| r.first().map(|r| crate::arcmate::store::val_json(&r[0])))
        .and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

pub fn capture(i: &Intel, st: &Store, f: &Feedback) -> Result<Value, String> {
    let rating = match f.rating.as_str() { "up" | "+1" | "thumbs_up" | "good" => "up", "down" | "-1" | "thumbs_down" | "bad" => "down", _ => "none" };
    if rating == "none" && f.correction.is_empty() && f.comment.is_empty() {
        return Err("give a rating (up/down), a correction or a comment".into());
    }
    let id = new_id("fb");
    let reply = f.message_id.map(|m| message_text(st, m)).unwrap_or_default();
    let scope = i.id.project.as_ref().map(|p| format!("project:{p}")).unwrap_or_else(|| "global".into());
    let mut memory_id = Value::Null;
    if !f.correction.is_empty() {
        let correction = crate::arcmate::redact::redact(&f.correction);
        let body = if reply.is_empty() { correction.clone() } else { format!("{correction}\n(About the reply: \"{}\")", clip(&reply, 240)) };
        let mid = st.add_memory(&scope, "correction", &format!("[correction] {}", clip(&correction, 80)), &body, &f.tags.join(","), true, &format!("feedback:{id}"));
        memory_id = json!(mid);
    }
    if rating == "down" {
        super::diag::record(i, "feedback_negative", &format!("message {}: {} | reply: {}", f.message_id.unwrap_or(0),
                                                           if f.comment.is_empty() { &f.correction } else { &f.comment }, clip(&reply, 300)), "medium");
    }
    let rec = json!({"id": id, "ts": now_s(), "session": i.id.session, "user": i.id.user, "project": i.id.project, "rating": rating,
                     "message_id": f.message_id, "correction": f.correction, "comment": f.comment, "tags": f.tags, "memory_id": memory_id});
    append_jsonl(&i.path("feedback.jsonl"), &rec)?;
    Ok(rec)
}

pub fn stats(i: &Intel, since: f64) -> Value {
    let rows: Vec<Value> = read_jsonl(&i.path("feedback.jsonl")).into_iter().filter(|r| r["ts"].as_f64().unwrap_or(0.0) >= since).collect();
    let up = rows.iter().filter(|r| r["rating"] == json!("up")).count();
    let down = rows.iter().filter(|r| r["rating"] == json!("down")).count();
    let corr = rows.iter().filter(|r| !r["correction"].as_str().unwrap_or("").is_empty()).count();
    json!({"up": up, "down": down, "corrections": corr, "satisfaction": if up + down == 0 { Value::Null } else { json!(((up as f64 / (up + down) as f64) * 100.0).round() / 100.0) },
           "recent": rows.iter().rev().take(5).map(|r| json!({"id": r["id"], "rating": r["rating"], "note": clip(&format!("{} {}", r["correction"].as_str().unwrap_or(""), r["comment"].as_str().unwrap_or("")), 100)})).collect::<Vec<_>>()})
}

/// Ingest feedback posted through the core HTTP API (diagnostics rows kind='feedback', JSON detail) once each.
pub fn ingest_core(i: &Intel, st: &Store) -> usize {
    let mark = i.path("feedback_ingest.json");
    let last = read_json(&mark).and_then(|v| v["last_ts"].as_f64()).unwrap_or(0.0);
    let rows = st.q("SELECT session, detail, ts FROM diagnostics WHERE kind='feedback' AND ts>? ORDER BY ts", &[last.into()]).unwrap_or_default();
    let mut n = 0;
    let mut top = last;
    for r in rows {
        let g = |k: usize| crate::arcmate::store::val_json(&r[k]);
        let ts = g(2).as_f64().unwrap_or(0.0);
        top = top.max(ts);
        let body: Value = serde_json::from_str(g(1).as_str().unwrap_or("{}")).unwrap_or(json!({}));
        let mut fb = Feedback::from(&body);
        if fb.rating == "none" {
            if let Some(v) = body["vote"].as_str().or(body["thumbs"].as_str()) {
                fb.rating = v.to_string();
            }
        }
        if fb.correction.is_empty() {
            fb.correction = body["text"].as_str().unwrap_or("").to_string();
        }
        let ii = Intel { root: i.root.clone(), id: super::Identity { session: g(0).as_str().unwrap_or("").to_string(), ..i.id.clone() } };
        if capture(&ii, st, &fb).is_ok() {
            n += 1;
        }
    }
    let _ = write_json(&mark, &json!({"last_ts": top}));
    n
}
