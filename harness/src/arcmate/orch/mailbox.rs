//! O3 durable mailbox. Rows live in `orch_mail` keyed by `msg_id` (INSERT OR IGNORE = dedup on send). Delivery is
//! take -> deliver -> ack: `take` moves rows to `inflight` with a lease; a crash before `ack` leaves them inflight
//! and they return to `pending` when the lease expires (or at start-up via `recover`). Receivers dedup by msg_id
//! (process workers: `inbox/<msg_id>.json` is written idempotently; runtime agents: the `[orch:<msg_id>]` tag is
//! checked in the runtime's mail table), so at-least-once delivery is effectively once.
//!
//! Attachments are copied at send time into `<orch>/mailbox/<msg_id>/` (directories as `<name>.tgz`), so a sender
//! can delete its files and the receiver still gets them.

use super::db::{f, i, s, Orch, Worker};
use crate::sqlite::Val;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct NewMsg {
    pub msg_id: Option<String>,
    pub from: String,
    pub to: String,
    pub priority: String,
    pub kind: String,
    pub text: String,
    pub attachments: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Mail {
    pub msg_id: String,
    pub from: String,
    pub to: String,
    pub priority: i64,
    pub kind: String,
    pub text: String,
    pub attachments: Vec<String>,
    pub state: String,
    pub attempts: i64,
    pub ts: f64,
}

impl Mail {
    pub fn json(&self) -> Value {
        json!({"msg_id": self.msg_id, "from": self.from, "to": self.to, "priority": prio_name(self.priority), "kind": self.kind,
               "text": super::clip(&self.text, 600), "attachments": self.attachments, "state": self.state, "attempts": self.attempts})
    }
}

pub fn prio(p: &str) -> i64 {
    match p.to_lowercase().as_str() { "high" | "urgent" | "2" => 2, "low" | "0" => 0, _ => 1 }
}
pub fn prio_name(p: i64) -> &'static str {
    match p { 2 => "high", 0 => "low", _ => "normal" }
}

const COLS: &str = "msg_id, from_w, to_w, priority, kind, text, attachments, state, attempts, ts";

fn row(r: &[Val]) -> Mail {
    Mail { msg_id: s(&r[0]), from: s(&r[1]), to: s(&r[2]), priority: i(&r[3]), kind: s(&r[4]), text: s(&r[5]),
           attachments: serde_json::from_str(&s(&r[6])).unwrap_or_default(), state: s(&r[7]), attempts: i(&r[8]), ts: f(&r[9]) }
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c)) && !id.contains("..")
}

/// Send (idempotent by msg_id). Returns (msg_id, duplicate).
pub fn send(o: &Orch, m: NewMsg) -> Result<(String, bool), String> {
    let id = m.msg_id.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| format!("m-{}", uuid::Uuid::new_v4().simple()));
    if !safe_id(&id) {
        return Err(format!("bad msg_id {id:?}: letters, digits, - _ . : only"));
    }
    if m.to.is_empty() {
        return Err("`to` is required (a worker name, `orch`, `user` or an agent path)".into());
    }
    if !o.q("SELECT 1 FROM orch_mail WHERE msg_id=?", &[id.as_str().into()])?.is_empty() {
        return Ok((id, true));
    }
    let mut copied = vec![];
    if !m.attachments.is_empty() {
        let dir = o.dir.join("mailbox").join(id.replace(':', "_"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for a in &m.attachments {
            let p = PathBuf::from(a);
            if super::evidence::is_holdout(o, &p) {
                return Err(format!("attachment {a} is a holdout path and cannot be sent"));
            }
            let name = p.file_name().map(|x| x.to_string_lossy().to_string()).ok_or(format!("bad attachment {a}"))?;
            if p.is_dir() {
                let dst = dir.join(format!("{name}.tgz"));
                super::tar::write_tgz(&p, &dst)?;
                copied.push(dst.display().to_string());
            } else if p.is_file() {
                let dst = dir.join(&name);
                std::fs::copy(&p, &dst).map_err(|e| format!("{a}: {e}"))?;
                copied.push(dst.display().to_string());
            } else {
                return Err(format!("attachment {a} does not exist"));
            }
        }
    }
    let n = o.x(&format!("INSERT OR IGNORE INTO orch_mail ({COLS}) VALUES (?,?,?,?,?,?,?,'pending',0,?)"),
                &[id.as_str().into(), m.from.as_str().into(), m.to.as_str().into(), prio(&m.priority).into(),
                  if m.kind.is_empty() { "message" } else { m.kind.as_str() }.into(), m.text.as_str().into(),
                  json!(copied).to_string().into(), super::now().into()])?;
    Ok((id, n == 0))
}

/// Crash recovery: everything in flight goes back to pending (receivers dedup).
pub fn recover(o: &Orch) -> i64 {
    o.x("UPDATE orch_mail SET state='pending', lease=0 WHERE state='inflight'", &[]).unwrap_or(0)
}

/// Take up to `n` pending messages for `to` (highest priority first) under a lease of `lease_s`.
pub fn take(o: &Orch, to: &str, n: i64, lease_s: f64) -> Result<Vec<Mail>, String> {
    let t = super::now();
    o.x("UPDATE orch_mail SET state='pending' WHERE state='inflight' AND lease < ?", &[t.into()])?;
    let rows = o.q(&format!("SELECT {COLS} FROM orch_mail WHERE to_w=? AND state='pending' ORDER BY priority DESC, rowid LIMIT ?"),
                   &[to.into(), n.into()])?;
    let v: Vec<Mail> = rows.iter().map(|r| row(r)).collect();
    for m in &v {
        o.x("UPDATE orch_mail SET state='inflight', attempts=attempts+1, lease=? WHERE msg_id=? AND state='pending'",
            &[(t + lease_s).into(), m.msg_id.as_str().into()])?;
    }
    Ok(v)
}

pub fn ack(o: &Orch, ids: &[String]) {
    for id in ids {
        let _ = o.x("UPDATE orch_mail SET state='delivered', delivered_ts=? WHERE msg_id=?", &[super::now().into(), id.as_str().into()]);
    }
}

pub fn get(o: &Orch, id: &str) -> Option<Mail> {
    o.q(&format!("SELECT {COLS} FROM orch_mail WHERE msg_id=?"), &[id.into()]).ok()?.first().map(|r| row(r))
}

pub fn list(o: &Orch, worker: &str, state: &str, limit: i64) -> Vec<Mail> {
    let mut sql = format!("SELECT {COLS} FROM orch_mail WHERE 1=1");
    let mut p: Vec<Val> = vec![];
    if !worker.is_empty() {
        sql += " AND (to_w=? OR from_w=?)";
        p.push(worker.into());
        p.push(worker.into());
    }
    if !state.is_empty() {
        sql += " AND state=?";
        p.push(state.into());
    }
    sql += " ORDER BY rowid DESC LIMIT ?";
    p.push(limit.into());
    o.q(&sql, &p).unwrap_or_default().iter().map(|r| row(r)).collect()
}

// ------------------------------------------------------------------ worker side (process workers)

/// Ingest a process worker's `outbox/*.json` (`{"msg_id"?, "to"?, "kind"?, "text", "priority"?, "attachments"?, ...}`).
/// Each file becomes a mailbox row (msg_id = the field or the file stem, so a re-ingest after a crash dedups) and is
/// then removed. Returns the newly accepted messages with their raw JSON (for side effects).
pub fn ingest_outbox(o: &Orch, w: &Worker) -> Vec<(Mail, Value)> {
    let dir = w.orch_dir().join("outbox");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json")).collect();
    files.sort();
    let mut out = vec![];
    for p in files {
        let Ok(t) = std::fs::read_to_string(&p) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&t) else {
            // partially written: leave it for the next pass unless it is old
            if std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|e| e.as_secs() > 60) {
                o.event(&w.name, "bad_outbox", &p.display().to_string());
                let _ = std::fs::remove_file(&p);
            }
            continue;
        };
        let stem = p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
        let id = v["msg_id"].as_str().map(String::from).unwrap_or_else(|| format!("{}:{}", w.name, stem));
        let atts = v["attachments"].as_array().map(|a| a.iter().filter_map(|x| x.as_str())
            .map(|x| if Path::new(x).is_absolute() { x.to_string() } else { Path::new(&w.workdir).join(x).display().to_string() }).collect())
            .unwrap_or_default();
        let nm = NewMsg { msg_id: Some(id), from: w.name.clone(), to: v["to"].as_str().unwrap_or("orch").to_string(),
                          priority: v["priority"].as_str().unwrap_or("normal").to_string(), kind: v["kind"].as_str().unwrap_or("message").to_string(),
                          text: v["text"].as_str().map(String::from).unwrap_or_else(|| v.to_string()), attachments: atts };
        match send(o, nm) {
            Ok((id, dup)) => {
                if !dup {
                    if let Some(m) = get(o, &id) {
                        out.push((m, v));
                    }
                }
                let _ = std::fs::remove_file(&p);
            }
            Err(e) => {
                o.event(&w.name, "outbox_error", &format!("{}: {e}", p.display()));
                let _ = std::fs::rename(&p, p.with_extension("rejected"));
            }
        }
    }
    if !out.is_empty() {
        o.touch(&w.name);
    }
    out
}

/// Deliver a message into a process worker's `inbox/<msg_id>.json` (atomic, idempotent).
pub fn write_inbox(w: &Worker, m: &Mail) -> Result<(), String> {
    let dir = w.orch_dir().join("inbox");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = m.msg_id.replace(':', "_");
    let tmp = dir.join(format!(".{name}.tmp"));
    std::fs::write(&tmp, m.json().to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(format!("{name}.json"))).map_err(|e| e.to_string())
}

/// The text a runtime agent receives (with the dedup tag and attachment paths).
pub fn render(m: &Mail) -> String {
    let mut t = m.text.clone();
    if !m.attachments.is_empty() {
        t += &format!("\n\nAttached files: {}", m.attachments.join(", "));
    }
    format!("{t}\n[orch:{}]", m.msg_id)
}
