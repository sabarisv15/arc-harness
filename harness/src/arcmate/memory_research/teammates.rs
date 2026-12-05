//! Item 32: teammate discovery + structured handoff.
//!
//! A teammate is another ArcMate session (its own /root agent, workspace and history) or an external teammate
//! reachable through an adapter. The directory merges live core sessions with a local registry
//! (`teammates.json`: name, session, capabilities, description). Discovery ranks by capability/description match,
//! then availability (idle first). A handoff sends a validated context brief (the receiving agent starts with no
//! shared conversation, so goal/context/done-criteria are required) as `teammate_handoff` mail, and is tracked
//! in `handoffs.jsonl` until the receiver acks/finishes it.

use super::{append_jsonl, clip, new_id, now_s, read_json, read_jsonl, relevance, write_json, write_jsonl, Intel};
use serde_json::{json, Value};

pub const KIND: &str = "teammate_handoff";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Brief {
    pub goal: String,
    pub context: String,
    pub done_when: String,
    pub constraints: String,
    pub artifacts: Vec<String>,
    pub reply_to: String,
}

impl Brief {
    pub fn from(a: &Value) -> Brief {
        Brief { goal: super::arg_str(a, "goal"), context: super::arg_str(a, "context"), done_when: super::arg_str(a, "done_when"),
                constraints: super::arg_str(a, "constraints"),
                artifacts: a["artifacts"].as_array().map(|x| x.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default(),
                reply_to: super::arg_str(a, "reply_to") }
    }
    /// The context-brief contract: missing pieces are named so the sender fixes them before anything is sent.
    pub fn validate(&self) -> Result<(), String> {
        let mut miss = vec![];
        if self.goal.trim().len() < 8 {
            miss.push("goal (what to achieve, one sentence)");
        }
        if self.context.trim().len() < 20 {
            miss.push("context (facts, paths, decisions so far: the receiver has none of your conversation)");
        }
        if self.done_when.trim().is_empty() {
            miss.push("done_when (how the receiver knows it is finished)");
        }
        if miss.is_empty() { Ok(()) } else { Err(format!("handoff brief incomplete: {}", miss.join("; "))) }
    }
    pub fn render(&self, id: &str, from: &str) -> String {
        let mut s = format!("HANDOFF {id} from {from}\nGoal: {}\nContext: {}\nDone when: {}\n", self.goal.trim(), self.context.trim(), self.done_when.trim());
        if !self.constraints.trim().is_empty() {
            s += &format!("Constraints: {}\n", self.constraints.trim());
        }
        if !self.artifacts.is_empty() {
            s += &format!("Artifacts: {}\n", self.artifacts.join(", "));
        }
        s += &format!("Reply: when done (or blocked) call message_session(session=\"{}\") with the result, quoting {id}.",
                      if self.reply_to.is_empty() { from } else { &self.reply_to });
        s
    }
}

fn registry_path(i: &Intel) -> std::path::PathBuf {
    i.path("teammates.json")
}

pub fn registry(i: &Intel) -> Vec<Value> {
    read_json(&registry_path(i)).and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

/// Register/update a teammate profile (name unique).
pub fn register(i: &Intel, name: &str, session: &str, capabilities: &[String], description: &str, transport: &str) -> Result<Value, String> {
    if name.trim().is_empty() || session.trim().is_empty() {
        return Err("name and session are required".into());
    }
    let mut all = registry(i);
    all.retain(|t| t["name"] != json!(name));
    let t = json!({"name": name, "session": session, "capabilities": capabilities, "description": description,
                   "transport": if transport.is_empty() { "local" } else { transport }, "updated": now_s()});
    all.push(t.clone());
    write_json(&registry_path(i), &Value::Array(all))?;
    Ok(t)
}

/// Directory = registry + live sessions (title as description). `sessions` rows: {id,title,project,status}.
pub fn directory(i: &Intel, sessions: &[Value], me: &str) -> Vec<Value> {
    let mut out = registry(i);
    for s in sessions {
        let id = s["id"].as_str().unwrap_or("");
        if id.is_empty() || id == me || out.iter().any(|t| t["session"] == json!(id)) {
            continue;
        }
        out.push(json!({"name": format!("session:{id}"), "session": id, "capabilities": [],
                        "description": s["title"].as_str().unwrap_or(""), "project": s["project"], "status": s["status"], "transport": "local"}));
    }
    for t in out.iter_mut() {
        if t.get("status").is_none() {
            let st = sessions.iter().find(|s| s["id"] == t["session"]).map(|s| s["status"].clone()).unwrap_or(json!("unknown"));
            t["status"] = st;
        }
    }
    // the caller's own live session is not a teammate; explicitly registered entries stay (marked self)
    out.retain(|t| t["session"] != json!(me) || t["transport"] != json!("local"));
    for t in out.iter_mut() {
        if t["session"] == json!(me) {
            t["self"] = json!(true);
        }
    }
    out
}

/// Rank teammates for a need (capability words). Score = match, +0.15 when idle.
pub fn discover(dir: &[Value], need: &str, limit: usize) -> Vec<Value> {
    let mut v: Vec<(f64, Value)> = dir.iter().map(|t| {
        let caps = t["capabilities"].as_array().map(|a| a.iter().filter_map(|c| c.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        let hay = format!("{} {} {} {}", t["name"].as_str().unwrap_or(""), caps, caps, t["description"].as_str().unwrap_or(""));
        let mut s = if need.trim().is_empty() { 0.5 } else { relevance(need, &hay) };
        if t["status"] == json!("idle") {
            s += 0.15;
        }
        (s, t.clone())
    }).filter(|(s, _)| need.trim().is_empty() || *s > 0.2).collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    v.into_iter().take(limit.max(1)).map(|(s, mut t)| {
        t["score"] = json!((s * 100.0).round() / 100.0);
        t["description"] = json!(clip(t["description"].as_str().unwrap_or(""), 120));
        t
    }).collect()
}

/// Delivery adapter: the local runtime (other session's /root) or an external channel.
pub trait Transport {
    fn deliver(&self, session: &str, from: &str, text: &str) -> Result<String, String>;
}

/// External/offline teammates: an inbox file per session (a remote adapter polls/forwards it).
pub struct InboxTransport(pub std::path::PathBuf);

impl Transport for InboxTransport {
    fn deliver(&self, session: &str, from: &str, text: &str) -> Result<String, String> {
        let p = self.0.join(format!("{}.jsonl", super::safe(session)));
        append_jsonl(&p, &json!({"ts": now_s(), "from": from, "kind": KIND, "text": text}))?;
        Ok(format!("queued in {}", p.display()))
    }
}

pub struct RuntimeTransport(pub std::sync::Arc<crate::arcmate::runtime::Runtime>);

impl Transport for RuntimeTransport {
    fn deliver(&self, session: &str, from: &str, text: &str) -> Result<String, String> {
        let r = &self.0;
        if !r.store.session_exists(session) {
            let project = "";
            r.store.ensure_session(session, project, "");
        }
        r.open_session(session, None, "")?;
        let id = r.deliver(session, "/root", from, "high", KIND, text)?;
        Ok(format!("mail {id} delivered to {session}/root"))
    }
}

pub fn handoff(i: &Intel, t: &dyn Transport, to_session: &str, brief: &Brief) -> Result<Value, String> {
    brief.validate()?;
    let id = new_id("ho");
    let from = format!("session:{}", i.id.session);
    let text = brief.render(&id, &i.id.session);
    let res = t.deliver(to_session, &from, &text)?;
    let rec = json!({"id": id, "ts": now_s(), "from": i.id.session, "to": to_session, "goal": brief.goal, "status": "sent", "delivery": res});
    append_jsonl(&i.path("handoffs.jsonl"), &rec)?;
    Ok(rec)
}

/// Mark a handoff acked/done/failed (by the receiver, or the sender after verifying).
pub fn update(i: &Intel, id: &str, status: &str, note: &str) -> Result<Value, String> {
    if !["acked", "done", "failed", "cancelled"].contains(&status) {
        return Err("status must be acked|done|failed|cancelled".into());
    }
    let p = i.path("handoffs.jsonl");
    let mut rows = read_jsonl(&p);
    let r = rows.iter_mut().find(|r| r["id"] == json!(id)).ok_or_else(|| format!("no handoff {id}"))?;
    r["status"] = json!(status);
    r["note"] = json!(note);
    r["updated"] = json!(now_s());
    let out = r.clone();
    write_jsonl(&p, &rows)?;
    Ok(out)
}

pub fn list(i: &Intel, open_only: bool) -> Vec<Value> {
    read_jsonl(&i.path("handoffs.jsonl")).into_iter().filter(|r| !open_only || matches!(r["status"].as_str(), Some("sent") | Some("acked"))).collect()
}
