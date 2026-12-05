//! O4 supervision. One `tick` (every few seconds from the Extension's start loop, or on demand):
//! 1. ingest process workers' outboxes (mail, checkpoints, done items, usage, final reports) and runtime activity;
//! 2. liveness: an exited worker is done (exit 0) or dead; a dead worker's port, lock files and leases are reclaimed
//!    and broadcast, then it is rerun with skip-done (up to `max_attempts`) or escalated;
//! 3. checkpoints: an overdue checkpoint pings the worker (again every `ping_grace_s`), each ping is a miss; after
//!    `max_misses` (default 2) the user is told; the same for a passed deadline;
//! 4. stalls: no message / tool call / usage for `stall_s` pings, a second stall counts as a miss;
//! 5. leaked locks: port entries and lock files past their TTL held by a dead pid are reclaimed + broadcast;
//! 6. the mailbox pump delivers pending mail (take -> deliver -> ack).

use super::db::{Orch, Worker};
use super::mailbox::{self, Mail, NewMsg};
use super::spawn::{self, Liveness};
use crate::arcmate::runtime::Runtime;
use crate::sqlite::Val;
use serde_json::{json, Value};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct SupCfg {
    pub max_misses: i64,
    pub ping_grace_s: f64,
    pub max_attempts: i64,
    pub auto_rerun: bool,
    pub lease_s: f64,
}

impl Default for SupCfg {
    fn default() -> Self {
        Self { max_misses: 2, ping_grace_s: 300.0, max_attempts: 3, auto_rerun: true, lease_s: 60.0 }
    }
}

const LIVE: &[&str] = &["starting", "running", "stalled"];

fn mail(o: &Orch, to: &str, kind: &str, prio: &str, text: &str) {
    let _ = mailbox::send(o, NewMsg { from: "orch".into(), to: to.into(), priority: prio.into(), kind: kind.into(), text: text.into(), ..Default::default() });
}

fn escalate(o: &Orch, w: &Worker, why: &str) {
    o.event(&w.name, "escalated", why);
    let to = if w.session.is_empty() { "user".to_string() } else { format!("user@{}", w.session) };
    mail(o, &to, "escalation", "high", &format!("Worker {} needs attention: {why}", w.display));
}

/// Tell every live worker (e.g. a lock was reclaimed).
pub fn broadcast(o: &Orch, kind: &str, text: &str) {
    for w in o.workers().into_iter().filter(|w| LIVE.contains(&w.status.as_str())) {
        mail(o, &w.name, kind, "low", text);
    }
}

/// Side effects of a worker's message (`raw` = its JSON when it came from an outbox file).
pub fn on_message(o: &Orch, w: &Worker, m: &Mail, raw: &Value) {
    let t = super::now();
    match m.kind.as_str() {
        "checkpoint" => {
            let label = raw["label"].as_str().map(String::from).unwrap_or_else(|| m.text.trim().to_string());
            let n = o.x("UPDATE orch_checkpoints SET met=? WHERE worker=? AND label=? AND met=0", &[t.into(), w.name.as_str().into(), label.as_str().into()]).unwrap_or(0);
            o.event(&w.name, "checkpoint", &format!("{label}{}", if n == 0 { " (unscheduled)" } else { "" }));
        }
        "done" => {
            let items: Vec<String> = raw["items"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_else(|| m.text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect());
            mark_done(w, &items);
        }
        "usage" => {
            if let Err(e) = super::ledger::record_json(o, &w.name, raw) {
                o.event(&w.name, "usage_error", &e);
            }
        }
        "final" | "report" => {
            o.set_status(&w.name, "done");
            o.event(&w.name, "final", &super::clip(&m.text, 300));
        }
        _ => {}
    }
    if m.to == "orch" {
        mailbox::ack(o, std::slice::from_ref(&m.msg_id));
    }
}

pub fn mark_done(w: &Worker, items: &[String]) {
    let mut cur = w.done_list();
    for i in items {
        if !cur.contains(i) {
            cur.push(i.clone());
        }
    }
    let _ = std::fs::write(w.orch_dir().join("done.txt"), cur.join("\n") + "\n");
}

fn runtime_activity(o: &Orch, r: &Arc<Runtime>, w: &Worker) {
    if let Some(a) = r.agent(&w.session, &w.agent_path()) {
        use std::sync::atomic::Ordering::SeqCst;
        let n = a.turns.load(SeqCst) + a.tool_calls.load(SeqCst);
        if w.meta["activity_n"].as_i64() != Some(n) {
            let mut m = w.meta.clone();
            m["activity_n"] = json!(n);
            let _ = o.x("UPDATE orch_workers SET meta=?, last_activity=? WHERE name=?", &[m.to_string().into(), super::now().into(), w.name.as_str().into()]);
        }
    }
    super::ledger::sync_runtime(o, &r.store, &w.name, &w.session, &w.agent_path());
}

/// Reclaim what a dead worker held: its port entry, its lock files, its guard leases. Returns what was freed.
fn reclaim_for(o: &Orch, r: Option<&Arc<Runtime>>, w: &Worker) -> Vec<String> {
    let mut freed = vec![];
    if super::ports::Ports::new(&o.dir).release(&w.name).unwrap_or(0) > 0 {
        freed.push(format!("port:{}", w.port));
    }
    for e in std::fs::read_dir(o.dir.join("locks")).into_iter().flatten().flatten() {
        let v: Value = std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
        if v["owner"] == w.name.as_str() && std::fs::remove_file(e.path()).is_ok() {
            freed.push(format!("lock:{}", e.path().file_stem().and_then(|x| x.to_str()).unwrap_or("")));
        }
    }
    if let Some(r) = r {
        if !w.session.is_empty() {
            let held = r.store.q("SELECT resource FROM leases WHERE session=? AND owner=?", &[w.session.as_str().into(), w.agent_path().into()]).unwrap_or_default();
            if !held.is_empty() {
                let _ = r.store.x("DELETE FROM leases WHERE session=? AND owner=?", &[w.session.as_str().into(), w.agent_path().into()]);
                freed.extend(held.iter().map(|x| format!("lease:{}", super::db::s(&x[0]))));
            }
        }
    }
    freed
}

/// One supervision pass. Returns the actions taken.
pub fn tick(o: &Orch, r: Option<&Arc<Runtime>>, cfg: &SupCfg) -> Vec<Value> {
    let t = super::now();
    let mut acts = vec![];
    for w0 in o.workers().into_iter().filter(|w| LIVE.contains(&w.status.as_str()) || w.status == "done") {
        // 1. inputs
        for (m, raw) in mailbox::ingest_outbox(o, &w0) {
            on_message(o, &w0, &m, &raw);
        }
        if let Some(r) = r {
            if w0.launch["kind"] == "runtime" {
                runtime_activity(o, r, &w0);
            }
        }
        let Some(w) = o.worker(&w0.name) else { continue };
        if w.status == "done" {
            // a process that reported final may still be exiting; reap it, free its port
            if w.launch["kind"] == "process" && matches!(spawn::poll(o, r, &w), Liveness::Exited(_)) {
                let _ = super::ports::Ports::new(&o.dir).release(&w.name);
            }
            continue;
        }
        // 2. liveness
        if let Liveness::Exited(code) = spawn::poll(o, r, &w) {
            if code == Some(0) {
                o.set_status(&w.name, "done");
                let _ = super::ports::Ports::new(&o.dir).release(&w.name);
                acts.push(json!({"worker": w.name, "action": "done", "exit": 0}));
                continue;
            }
            let freed = reclaim_for(o, r, &w);
            o.set_status(&w.name, "dead");
            o.event(&w.name, "dead", &format!("exit {code:?}; freed {}", freed.join(", ")));
            if !freed.is_empty() {
                broadcast(o, "lock_reclaimed", &format!("{} died; reclaimed {}", w.name, freed.join(", ")));
            }
            acts.push(json!({"worker": w.name, "action": "dead", "exit": code, "reclaimed": freed}));
            if cfg.auto_rerun && w.attempt < cfg.max_attempts {
                match spawn::rerun(o, r, &w.name, None) {
                    Ok(nw) => acts.push(json!({"worker": w.name, "action": "rerun", "attempt": nw.attempt, "skip_done": w.done_list().len()})),
                    Err(e) => {
                        escalate(o, &w, &format!("died and could not be rerun: {e}"));
                        acts.push(json!({"worker": w.name, "action": "escalate", "why": e}));
                    }
                }
            } else {
                escalate(o, &w, &format!("died (exit {code:?}) after {} attempt(s); done so far: {}", w.attempt, w.done_list().len()));
                acts.push(json!({"worker": w.name, "action": "escalate", "why": "dead, attempts used"}));
            }
            continue;
        }
        // 3. checkpoints
        let due = o.q("SELECT label, due, pinged FROM orch_checkpoints WHERE worker=? AND met=0 AND due < ? ORDER BY due",
                      &[w.name.as_str().into(), t.into()]).unwrap_or_default();
        let mut misses = w.misses;
        for c in &due {
            let (label, pinged) = (super::db::s(&c[0]), super::db::f(&c[2]));
            if pinged == 0.0 || t - pinged >= cfg.ping_grace_s {
                misses += 1;
                let _ = o.x("UPDATE orch_checkpoints SET pinged=? WHERE worker=? AND label=?", &[t.into(), w.name.as_str().into(), label.as_str().into()]);
                mail(o, &w.name, "checkpoint_missed", "high", &format!("Checkpoint `{label}` is overdue. Report your status now (orch_report \
                     kind=checkpoint label={label}), or say what blocks you."));
                o.event(&w.name, "checkpoint_missed", &label);
                acts.push(json!({"worker": w.name, "action": "ping", "checkpoint": label, "misses": misses}));
            }
        }
        // 4. stall
        let idle = t - w.last_activity;
        if w.stall_s > 0.0 && idle > w.stall_s {
            let last_ping = w.meta["stall_pinged"].as_f64().unwrap_or(0.0);
            if last_ping < w.last_activity || t - last_ping > w.stall_s {
                let mut m = w.meta.clone();
                m["stall_pinged"] = json!(t);
                if last_ping >= w.last_activity {
                    misses += 1;
                }
                let _ = o.x("UPDATE orch_workers SET meta=?, status='stalled' WHERE name=?", &[m.to_string().into(), w.name.as_str().into()]);
                mail(o, &w.name, "stall", "high", &format!("No activity for {}s. Report progress or blockers now.", idle.round()));
                o.event(&w.name, "stall", &format!("idle {}s", idle.round()));
                acts.push(json!({"worker": w.name, "action": "stall_ping", "idle_s": idle.round()}));
            }
        } else if w.status == "stalled" {
            o.set_status(&w.name, "running");
        }
        if misses != w.misses {
            let _ = o.x("UPDATE orch_workers SET misses=? WHERE name=?", &[misses.into(), w.name.as_str().into()]);
        }
        if misses >= cfg.max_misses && w.escalated == 0 {
            let _ = o.x("UPDATE orch_workers SET escalated=1 WHERE name=?", &[w.name.as_str().into()]);
            escalate(o, &w, &format!("missed {misses} checkpoint/stall pings"));
            acts.push(json!({"worker": w.name, "action": "escalate", "why": "misses"}));
        }
        // deadline
        if w.deadline > 0.0 && t > w.deadline && w.meta["deadline_escalated"].is_null() {
            let mut m = w.meta.clone();
            m["deadline_escalated"] = json!(t);
            let _ = o.x("UPDATE orch_workers SET meta=? WHERE name=?", &[m.to_string().into(), w.name.as_str().into()]);
            escalate(o, &w, &format!("deadline passed; {} item(s) done", w.done_list().len()));
            acts.push(json!({"worker": w.name, "action": "escalate", "why": "deadline"}));
        }
    }
    // 5. leaked ports / lock files (dead pid, past TTL)
    let mut leaked: Vec<String> = super::ports::Ports::new(&o.dir).reclaim_dead().unwrap_or_default().into_iter()
        .map(|(p, ow)| format!("port:{p} ({ow})")).collect();
    leaked.extend(super::ports::reclaim_locks(&o.dir).into_iter().map(|(l, ow)| format!("lock:{l} ({ow})")));
    if !leaked.is_empty() {
        o.event("", "lock_leak", &leaked.join(", "));
        broadcast(o, "lock_reclaimed", &format!("reclaimed leaked {}", leaked.join(", ")));
        acts.push(json!({"action": "reclaim", "what": leaked}));
    }
    // 6. delivery
    let n = pump(o, r, cfg.lease_s);
    if n > 0 {
        acts.push(json!({"action": "delivered", "n": n}));
    }
    acts
}

/// Deliver pending mail. Returns how many were delivered.
pub fn pump(o: &Orch, r: Option<&Arc<Runtime>>, lease_s: f64) -> usize {
    let tos: Vec<String> = o.q("SELECT DISTINCT to_w FROM orch_mail WHERE state IN ('pending','inflight')", &[]).unwrap_or_default()
        .iter().map(|x| super::db::s(&x[0])).collect();
    let mut n = 0;
    for to in tos {
        if to == "orch" {
            // worker -> orchestrator mail is consumed at ingest; anything left is acked
            let ids: Vec<String> = mailbox::take(o, &to, 100, lease_s).unwrap_or_default().into_iter().map(|m| m.msg_id).collect();
            mailbox::ack(o, &ids);
            continue;
        }
        let msgs = mailbox::take(o, &to, 50, lease_s).unwrap_or_default();
        let mut ok = vec![];
        for m in msgs {
            if deliver_one(o, r, &to, &m).is_ok() {
                ok.push(m.msg_id.clone());
            }
        }
        n += ok.len();
        mailbox::ack(o, &ok);
    }
    n
}

fn deliver_one(o: &Orch, r: Option<&Arc<Runtime>>, to: &str, m: &Mail) -> Result<(), String> {
    // the user: the session's channel when there is one, else <orch>/user_inbox.jsonl (deduped by msg_id)
    if to == "user" || to.starts_with("user@") {
        let session = to.strip_prefix("user@").unwrap_or("");
        if let (Some(r), false) = (r, session.is_empty()) {
            let tag = format!("[orch:{}]", m.msg_id);
            let seen = !r.store.q("SELECT 1 FROM messages WHERE session=? AND text LIKE ?", &[session.into(), format!("%{tag}%").into()])?.is_empty();
            if !seen {
                r.post(session, "notice", &mailbox::render(m), &[]);
            }
            return Ok(());
        }
        let p = o.dir.join("user_inbox.jsonl");
        if std::fs::read_to_string(&p).unwrap_or_default().contains(&format!("\"msg_id\":\"{}\"", m.msg_id)) {
            return Ok(());
        }
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p).map_err(|e| e.to_string())?;
        return writeln!(f, "{}", m.json()).map_err(|e| e.to_string());
    }
    if let Some(w) = o.worker(to) {
        return match w.launch["kind"].as_str() {
            Some("runtime") => {
                let r = r.ok_or("no runtime")?;
                let tag = format!("[orch:{}]", m.msg_id);
                let seen = !r.store.q("SELECT 1 FROM mail WHERE session=? AND to_path=? AND text LIKE ?",
                                      &[w.session.as_str().into(), w.agent_path().into(), format!("%{tag}%").into()])?.is_empty();
                if !seen {
                    r.deliver(&w.session, &w.agent_path(), &m.from, mailbox::prio_name(m.priority).replace("normal", "low").as_str(), &m.kind, &mailbox::render(m))?;
                }
                Ok(())
            }
            _ => mailbox::write_inbox(&w, m),
        };
    }
    // an agent path (e.g. the worker's parent /root) in the sender's session
    if to.starts_with("/root") {
        let r = r.ok_or("no runtime")?;
        let session = o.worker(&m.from).map(|w| w.session).filter(|s| !s.is_empty()).ok_or("sender has no session")?;
        let tag = format!("[orch:{}]", m.msg_id);
        let seen = !r.store.q("SELECT 1 FROM mail WHERE session=? AND to_path=? AND text LIKE ?", &[session.as_str().into(), to.into(), format!("%{tag}%").into()])?.is_empty();
        if !seen {
            r.deliver(&session, to, &m.from, mailbox::prio_name(m.priority).replace("normal", "low").as_str(), &m.kind, &mailbox::render(m))?;
        }
        return Ok(());
    }
    Err(format!("unknown recipient {to}"))
}

// ------------------------------------------------------------------ O3 operations on workers

pub fn interrupt(o: &Orch, r: Option<&Arc<Runtime>>, name: &str, text: &str) -> Result<String, String> {
    let w = o.worker(name).ok_or(format!("no worker {name}"))?;
    let (id, _) = mailbox::send(o, NewMsg { from: "orch".into(), to: name.into(), priority: "high".into(), kind: "interrupt".into(),
                                            text: if text.is_empty() { "Stop the current step and wait for instructions.".into() } else { text.into() }, ..Default::default() })?;
    match w.launch["kind"].as_str() {
        Some("runtime") => {
            if let Some(r) = r {
                let _ = r.interrupt(&w.session, &w.agent_path(), false);
            }
        }
        Some("process") =>
        {
            #[cfg(unix)]
            if super::pid_alive(w.pid) {
                unsafe {
                    libc::kill(-(w.pid as libc::pid_t), libc::SIGINT);
                }
            }
        }
        _ => {}
    }
    o.event(name, "interrupt", text);
    pump(o, r, 60.0);
    Ok(format!("interrupted {name} (msg {id})"))
}

pub fn follow_up(o: &Orch, r: Option<&Arc<Runtime>>, name: &str, text: &str, priority: &str, msg_id: Option<String>, attachments: Vec<String>) -> Result<(String, bool), String> {
    o.worker(name).ok_or(format!("no worker {name}"))?;
    let res = mailbox::send(o, NewMsg { msg_id, from: "orch".into(), to: name.into(), priority: if priority.is_empty() { "high".into() } else { priority.into() },
                                        kind: "follow_up".into(), text: text.into(), attachments })?;
    pump(o, r, 60.0);
    Ok(res)
}

pub fn rename(o: &Orch, r: Option<&Arc<Runtime>>, name: &str, display: &str) -> Result<String, String> {
    let w = o.worker(name).ok_or(format!("no worker {name}"))?;
    if display.trim().is_empty() || display.len() > 80 {
        return Err("display name must be 1-80 characters".into());
    }
    o.x("UPDATE orch_workers SET display=? WHERE name=?", &[display.into(), name.into()])?;
    if let Some(a) = r.and_then(|r| r.agent(&w.session, &w.agent_path())) {
        *a.name.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = display.to_string();
    }
    o.event(name, "renamed", &format!("{} -> {display}", w.display));
    Ok(format!("{name} is now shown as {display}"))
}

pub fn status(o: &Orch) -> Value {
    let ws: Vec<Value> = o.workers().iter().map(|w| {
        let mut v = w.summary();
        let cps = o.q("SELECT label, due, met FROM orch_checkpoints WHERE worker=? ORDER BY due", &[Val::from(w.name.as_str())]).unwrap_or_default();
        v["checkpoints"] = json!(cps.iter().map(|c| json!({"label": super::db::s(&c[0]), "due": super::db::f(&c[1]).round(),
                                                            "met": super::db::f(&c[2]) > 0.0})).collect::<Vec<_>>());
        v["spent_usd"] = json!((super::ledger::worker_total(o, &w.name) * 1e6).round() / 1e6);
        v
    }).collect();
    json!({"workers": ws, "pending_mail": o.q("SELECT COUNT(*) FROM orch_mail WHERE state!='delivered'", &[]).ok()
        .and_then(|r| r.first().map(|x| super::db::i(&x[0]))).unwrap_or(0)})
}
