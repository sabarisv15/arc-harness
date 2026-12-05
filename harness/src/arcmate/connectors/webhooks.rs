//! Inbound webhooks as triggers (item 52): POST /v1/connectors/hooks/<name>. Each subscription names its source and
//! how requests are authenticated: GitHub (X-Hub-Signature-256 HMAC-SHA256), Slack (v0 signing secret, 5-minute
//! window), Telegram (secret-token header) or generic (HMAC-SHA256 in X-Signature-256, or X-Arcmate-Token). Unsigned or
//! badly signed requests are rejected. A verified request becomes a `Trigger`: it fires the core event automations
//! (`webhook:<name>`) and, when the subscription is bound to a session, wakes that session's agent with a short summary.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let sha = crate::mcp_oauth::sha256;
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&sha(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    inner.extend_from_slice(msg);
    let ih = sha(&inner);
    let mut outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    outer.extend_from_slice(&ih);
    sha(&outer)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Constant-time comparison.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Subscription {
    pub name: String,
    /// github | slack | telegram | generic
    pub source: String,
    /// event types to accept (empty = all), e.g. ["pull_request", "push"]
    #[serde(default)]
    pub events: Vec<String>,
    /// session whose /root is woken (empty: only event automations fire)
    #[serde(default)]
    pub session: String,
    /// what the agent should do when it fires
    #[serde(default)]
    pub prompt: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub name: String,
    pub source: String,
    pub event: String,
    pub summary: String,
}

pub struct Hooks {
    path: PathBuf,
    pub subs: Mutex<BTreeMap<String, Subscription>>,
}

pub fn header<'a>(h: &'a [(String, String)], name: &str) -> Option<&'a str> {
    h.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

impl Hooks {
    pub fn open(dir: &std::path::Path) -> Hooks {
        let path = dir.join("webhooks.json");
        let subs = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Hooks { path, subs: Mutex::new(subs) }
    }

    fn save(&self, s: &BTreeMap<String, Subscription>) {
        let _ = std::fs::write(&self.path, serde_json::to_string_pretty(s).unwrap_or_default());
    }

    pub fn add(&self, sub: Subscription) -> Result<(), String> {
        if sub.name.is_empty() || sub.name.len() > 64 || !sub.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err("webhook name: letters, digits, - or _".into());
        }
        if !["github", "slack", "telegram", "generic"].contains(&sub.source.as_str()) {
            return Err("source: github, slack, telegram or generic".into());
        }
        let mut g = self.subs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        g.insert(sub.name.clone(), sub);
        self.save(&g);
        Ok(())
    }

    pub fn remove(&self, name: &str) -> bool {
        let mut g = self.subs.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let had = g.remove(name).is_some();
        self.save(&g);
        had
    }

    pub fn get(&self, name: &str) -> Option<Subscription> {
        self.subs.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(name).cloned()
    }

    pub fn list(&self) -> Vec<Subscription> {
        self.subs.lock().unwrap_or_else(std::sync::PoisonError::into_inner).values().cloned().collect()
    }
}

/// Verify a request against the subscription's secret. `now` is unix seconds (Slack replay window).
pub fn verify(sub: &Subscription, secret: &str, headers: &[(String, String)], body: &[u8], now: u64) -> Result<(), String> {
    if secret.is_empty() {
        return Err("this webhook has no secret configured".into());
    }
    let sig_ok = |given: Option<&str>, prefix: &str, msg: &[u8]| {
        given.and_then(|g| g.strip_prefix(prefix)).is_some_and(|g| same(&g.to_lowercase(), &hex(&hmac_sha256(secret.as_bytes(), msg))))
    };
    let ok = match sub.source.as_str() {
        "github" => sig_ok(header(headers, "x-hub-signature-256"), "sha256=", body),
        "slack" => {
            let ts = header(headers, "x-slack-request-timestamp").unwrap_or("");
            let t: u64 = ts.parse().map_err(|_| "missing Slack timestamp")?;
            if now.abs_diff(t) > 300 {
                return Err("Slack request is older than 5 minutes (replay)".into());
            }
            let mut base = format!("v0:{ts}:").into_bytes();
            base.extend_from_slice(body);
            sig_ok(header(headers, "x-slack-signature"), "v0=", &base)
        }
        "telegram" => header(headers, "x-telegram-bot-api-secret-token").is_some_and(|t| same(t, secret)),
        _ => sig_ok(header(headers, "x-signature-256"), "sha256=", body)
            || header(headers, "x-arcmate-token").is_some_and(|t| same(t, secret)),
    };
    if ok { Ok(()) } else { Err("bad or missing webhook signature".into()) }
}

fn s<'a>(v: &'a Value, p: &str) -> &'a str {
    v.pointer(p).and_then(Value::as_str).unwrap_or("")
}

/// A concise one-paragraph summary of a GitHub / generic event (the raw body is not put in context).
pub fn summarize(source: &str, event: &str, v: &Value, raw: &[u8]) -> String {
    match (source, event) {
        ("github", "pull_request") => format!("PR #{} {} in {}: \"{}\" by {} ({}){}", v["number"], s(v, "/action"), s(v, "/repository/full_name"),
            s(v, "/pull_request/title"), s(v, "/sender/login"), s(v, "/pull_request/html_url"),
            if v.pointer("/pull_request/merged") == Some(&json!(true)) { " [merged]" } else { "" }),
        ("github", "push") => format!("push to {} in {} by {}: {} commit(s), head \"{}\"", s(v, "/ref"), s(v, "/repository/full_name"),
            s(v, "/pusher/name"), v["commits"].as_array().map(|c| c.len()).unwrap_or(0), s(v, "/head_commit/message").lines().next().unwrap_or("")),
        ("github", "issues") | ("github", "issue_comment") => format!("{} {} on #{} in {}: \"{}\" by {}{}", event, s(v, "/action"), v["issue"]["number"],
            s(v, "/repository/full_name"), s(v, "/issue/title"), s(v, "/sender/login"),
            v.pointer("/comment/body").and_then(Value::as_str).map(|b| format!(": {}", b.chars().take(300).collect::<String>())).unwrap_or_default()),
        ("github", "workflow_run") => format!("workflow_run {} in {}: \"{}\" -> {} (branch {}, attempt {}, \"{}\", {})", s(v, "/action"),
            s(v, "/repository/full_name"), s(v, "/workflow_run/name"), v.pointer("/workflow_run/conclusion").and_then(Value::as_str).unwrap_or("pending"),
            s(v, "/workflow_run/head_branch"), v.pointer("/workflow_run/run_attempt").map(|x| x.to_string()).unwrap_or_else(|| "?".into()),
            s(v, "/workflow_run/display_title"), s(v, "/workflow_run/html_url")),
        ("github", "check_suite") => format!("check_suite {} in {}: {} -> {} (branch {})", s(v, "/action"), s(v, "/repository/full_name"),
            s(v, "/check_suite/app/name"), v.pointer("/check_suite/conclusion").and_then(Value::as_str).unwrap_or("pending"), s(v, "/check_suite/head_branch")),
        ("github", e) => format!("GitHub {e} {} in {}", s(v, "/action"), s(v, "/repository/full_name")),
        _ => {
            let t = if v.is_null() { String::from_utf8_lossy(raw).to_string() } else { v.to_string() };
            t.chars().take(1500).collect()
        }
    }
}

/// Verify and turn one request into a trigger. Ok(None): accepted but filtered out (event not subscribed, ping).
pub fn handle(sub: &Subscription, secret: &str, headers: &[(String, String)], body: &[u8], now: u64) -> Result<Option<Trigger>, String> {
    verify(sub, secret, headers, body, now)?;
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let event = match sub.source.as_str() {
        "github" => header(headers, "x-github-event").unwrap_or("unknown").to_string(),
        "slack" => v["event"]["type"].as_str().or(v["type"].as_str()).unwrap_or("event").to_string(),
        "telegram" => "message".into(),
        _ => header(headers, "x-event-type").or(v["event"].as_str()).unwrap_or("event").to_string(),
    };
    if event == "ping" || (!sub.events.is_empty() && !sub.events.iter().any(|e| e == &event)) {
        return Ok(None);
    }
    let summary = summarize(&sub.source, &event, &v, body);
    Ok(Some(Trigger { name: sub.name.clone(), source: sub.source.clone(), event, summary }))
}

impl Trigger {
    /// The mail the woken agent reads (untrusted content is marked by the core redact::untrusted).
    pub fn mail(&self, prompt: &str) -> String {
        let body = super::super::redact::untrusted(&self.summary, "webhook");
        format!("Webhook {} ({} {}): {body}{}", self.name, self.source, self.event,
                if prompt.is_empty() { String::new() } else { format!("\nTask: {prompt}") })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(source: &str, events: &[&str]) -> Subscription {
        Subscription { name: "gh".into(), source: source.into(), events: events.iter().map(|s| s.to_string()).collect(),
                       session: String::new(), prompt: String::new(), created_at: 0 }
    }

    fn h(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn hmac_matches_rfc4231() {
        // RFC 4231 test case 2
        assert_eq!(hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
                   "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        // GitHub docs example: secret "It's a Secret to Everybody", payload "Hello, World!"
        assert_eq!(hex(&hmac_sha256(b"It's a Secret to Everybody", b"Hello, World!")),
                   "757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17");
    }

    #[test]
    fn github_signed_events_become_triggers() {
        let body = br#"{"action":"closed","number":7,"pull_request":{"title":"Fix CI","merged":true,"html_url":"https://x/pr/7"},"repository":{"full_name":"o/r"},"sender":{"login":"sab"}}"#;
        let sig = format!("sha256={}", hex(&hmac_sha256(b"topsecret", body)));
        let hd = h(&[("X-GitHub-Event", "pull_request"), ("X-Hub-Signature-256", &sig)]);
        let t = handle(&sub("github", &["pull_request"]), "topsecret", &hd, body, 0).unwrap().unwrap();
        assert_eq!(t.event, "pull_request");
        assert!(t.summary.contains("PR #7 closed in o/r") && t.summary.contains("[merged]"), "{}", t.summary);
        // wrong secret, missing signature, filtered event, ping
        assert!(handle(&sub("github", &[]), "other", &hd, body, 0).is_err());
        assert!(handle(&sub("github", &[]), "topsecret", &h(&[("X-GitHub-Event", "push")]), body, 0).is_err());
        assert!(handle(&sub("github", &["push"]), "topsecret", &hd, body, 0).unwrap().is_none());
        let ping = h(&[("X-GitHub-Event", "ping"), ("X-Hub-Signature-256", &sig)]);
        assert!(handle(&sub("github", &[]), "topsecret", &ping, body, 0).unwrap().is_none());
        assert!(handle(&sub("github", &[]), "", &hd, body, 0).is_err(), "no secret = reject");
        let wr = json!({"action": "completed", "repository": {"full_name": "o/r"}, "workflow_run": {"name": "CI", "conclusion": "failure",
            "head_branch": "main", "run_attempt": 2, "display_title": "bump", "html_url": "https://x/runs/1"}});
        let t = summarize("github", "workflow_run", &wr, b"");
        assert!(t.contains("\"CI\" -> failure (branch main, attempt 2") && t.contains("https://x/runs/1"), "{t}");
    }

    #[test]
    fn slack_telegram_generic_auth() {
        let body = br#"{"type":"event_callback","event":{"type":"message","text":"hi"}}"#;
        let mut base = b"v0:1000:".to_vec();
        base.extend_from_slice(body);
        let sig = format!("v0={}", hex(&hmac_sha256(b"ss", &base)));
        let hd = h(&[("x-slack-request-timestamp", "1000"), ("x-slack-signature", &sig)]);
        assert!(verify(&sub("slack", &[]), "ss", &hd, body, 1100).is_ok());
        assert!(verify(&sub("slack", &[]), "ss", &hd, body, 2000).is_err(), "replay window");
        assert!(verify(&sub("telegram", &[]), "tok", &h(&[("X-Telegram-Bot-Api-Secret-Token", "tok")]), b"{}", 0).is_ok());
        assert!(verify(&sub("telegram", &[]), "tok", &h(&[("X-Telegram-Bot-Api-Secret-Token", "bad")]), b"{}", 0).is_err());
        let t = handle(&sub("generic", &[]), "g1", &h(&[("x-arcmate-token", "g1")]), br#"{"event":"deploy","status":"ok"}"#, 0).unwrap().unwrap();
        assert_eq!(t.event, "deploy");
        assert!(t.mail("check the deploy").contains("Task: check the deploy"));
        let dir = std::env::temp_dir().join(format!("arcmate-hooks-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let hooks = Hooks::open(&dir);
        hooks.add(sub("github", &["push"])).unwrap();
        assert!(hooks.add(Subscription { source: "ftp".into(), ..sub("github", &[]) }).is_err());
        assert_eq!(Hooks::open(&dir).get("gh").unwrap().events, vec!["push"]);
        assert!(hooks.remove("gh"));
    }
}
