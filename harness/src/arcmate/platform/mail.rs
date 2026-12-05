//! Items 41 and 44: background mail rules. Mail is classed "news" (results, questions, blockers, failures: wakes the
//! receiver) or "lifecycle" (acks, "starting", heartbeats, status pings with nothing new: delivered at low priority,
//! no acknowledgement expected). User, task and automation mail is never downgraded. Org rules from
//! `extensions.platform.mail_rules: [{kind, from, contains, class}]` run first.

use serde_json::Value;

const NEVER_LIFECYCLE: &[&str] = &["user", "task", "automation", "handoff", "result", "error", "question", "event"];
const LIFECYCLE_KINDS: &[&str] = &["ack", "lifecycle", "heartbeat", "started", "spawned", "status", "progress_ping", "closed"];

fn news_markers(t: &str) -> bool {
    ["?", "error", "fail", "blocked", "blocker", "done", "finished", "complete", "result", "found", "attached", "here is", "here's",
     "report", "need", "cannot", "can't", "decide", "approve", "deadline", "patch", "http", "/", "|"]
        .iter().any(|m| t.contains(m))
}

fn lifecycle_text(t: &str) -> bool {
    let short = t.split_whitespace().count() <= 14;
    let ack = ["ack", "acknowledged", "got it", "on it", "will do", "starting", "started", "working on it", "noted", "thanks", "thank you",
               "ok", "okay", "roger", "received", "still working", "in progress", "heartbeat", "alive"]
        .iter().any(|m| t == *m || t.starts_with(&format!("{m} ")) || t.starts_with(&format!("{m},")) || t.starts_with(&format!("{m}.")) || t.starts_with(&format!("{m}!")) || t == format!("{m}."));
    short && ack && !news_markers(t)
}

/// Org rules first; then kind; then text.
pub fn classify(kind: &str, from: &str, text: &str, rules: &Value) -> Option<&'static str> {
    let t = text.trim().to_lowercase();
    for r in rules.as_array().cloned().unwrap_or_default() {
        let m = |k: &str, v: &str| r.get(k).and_then(Value::as_str).map(|p| super::rbac::glob(p, v)).unwrap_or(true);
        let c = r.get("contains").and_then(Value::as_str).map(|c| t.contains(&c.to_lowercase())).unwrap_or(true);
        if m("kind", kind) && m("from", from) && c {
            return match r.get("class").and_then(Value::as_str) { Some("lifecycle") => Some("lifecycle"), Some("news") => Some("news"), _ => None };
        }
    }
    if NEVER_LIFECYCLE.contains(&kind) {
        return Some("news");
    }
    if LIFECYCLE_KINDS.contains(&kind) {
        return Some("lifecycle");
    }
    if t.is_empty() || lifecycle_text(&t) {
        return Some("lifecycle");
    }
    Some("news")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn classes() {
        let n = Value::Null;
        assert_eq!(classify("message", "/root/a", "On it, starting now.", &n), Some("lifecycle"));
        assert_eq!(classify("message", "/root/a", "ack", &n), Some("lifecycle"));
        assert_eq!(classify("message", "/root/a", "Thanks!", &n), Some("lifecycle"));
        assert_eq!(classify("message", "/root/a", "Done: report at /work/r.md, 3 sources", &n), Some("news"));
        assert_eq!(classify("message", "/root/a", "Got it, but which repo should I use?", &n), Some("news"));
        assert_eq!(classify("message", "/root/a", "Build failed with error E0425", &n), Some("news"));
        assert_eq!(classify("heartbeat", "/root/a", "still here", &n), Some("lifecycle"));
        assert_eq!(classify("task", "/root", "ok", &n), Some("news"), "task mail is never downgraded");
        assert_eq!(classify("user", "user", "thanks", &n), Some("news"));
        let rules = json!([{"from": "automation:*", "contains": "no change", "class": "lifecycle"}]);
        assert_eq!(classify("automation", "automation:pr1", "CI: no change since last check", &rules), Some("lifecycle"));
    }
}
