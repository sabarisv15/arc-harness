//! Channel adapters (item 51): web, CLI, Telegram, Slack and a generic HTTPS webhook behind one `Channel` interface.
//! An inbound message is bound to an ArcMate session (`<channel>-<chat>`); every assistant message posted to that
//! session goes back to the channel, chat and thread the request came from (see `forward_loop`).
//! Base URLs are configurable (`extensions.connectors.telegram_api`, `slack_api`) so tests run against a local mock.

use super::vault::Vault;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Where a reply goes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Address {
    pub channel: String,
    /// chat id (telegram), channel id (slack), recipient (email/webhook), session (web)
    pub chat: String,
    /// thread / reply-to id, when the channel has threads
    #[serde(default)]
    pub thread: String,
    /// connector account whose credentials send it
    #[serde(default)]
    pub account: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Inbound {
    pub from: Address,
    pub user: String,
    pub text: String,
}

pub trait Channel: Send + Sync {
    fn name(&self) -> &'static str;
    /// Send text; returns the channel's message id.
    fn send<'a>(&'a self, to: &'a Address, text: &'a str) -> Fut<'a, Result<String, String>>;
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build().unwrap_or_default()
}

/// Split long text at line boundaries under `max` chars (Telegram 4096, Slack ~40k; keep chunks readable).
pub fn chunks(text: &str, max: usize) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for line in text.split_inclusive('\n') {
        if cur.chars().count() + line.chars().count() > max && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        if line.chars().count() > max {
            let cs: Vec<char> = line.chars().collect();
            for c in cs.chunks(max) {
                out.push(c.iter().collect());
            }
        } else {
            cur.push_str(line);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

// ------------------------------------------------------------------ CLI and web

/// Prints to stdout (or collects into `sink` for tests).
#[derive(Default)]
pub struct CliChannel {
    pub sink: Option<Arc<Mutex<Vec<String>>>>,
}

impl Channel for CliChannel {
    fn name(&self) -> &'static str {
        "cli"
    }
    fn send<'a>(&'a self, to: &'a Address, text: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            match &self.sink {
                Some(s) => s.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(format!("{}: {text}", to.chat)),
                None => println!("[{}] {text}", if to.chat.is_empty() { "arcmate" } else { &to.chat }),
            }
            Ok(String::new())
        })
    }
}

/// The web app: an event on the session's stream (the app shows it; the session's own messages already appear there).
pub struct WebChannel;

impl Channel for WebChannel {
    fn name(&self) -> &'static str {
        "web"
    }
    fn send<'a>(&'a self, to: &'a Address, text: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            let ev = crate::events::bus().emit(&to.chat, "arcmate_notification", crate::data!("text" => text));
            Ok(ev["seq"].to_string())
        })
    }
}

// ------------------------------------------------------------------ Telegram (Bot API)

pub struct Telegram {
    pub api: String,
    pub vault: Arc<Vault>,
}

impl Telegram {
    fn token(&self, to: &Address) -> Result<String, String> {
        let h = if to.account.is_empty() { "cred:telegram/default".to_string() } else { format!("cred:telegram/{}", to.account) };
        self.vault.field(&h, "bot_token").ok_or_else(|| "telegram is not connected (no bot token); use connect_connector".into())
    }

    /// One getUpdates long-poll; returns inbound messages and the next offset.
    pub async fn poll(&self, account: &str, offset: i64, wait_s: u64) -> Result<(Vec<Inbound>, i64), String> {
        let to = Address { channel: "telegram".into(), account: account.into(), ..Default::default() };
        let tok = self.token(&to)?;
        let r = http().get(format!("{}/bot{tok}/getUpdates", self.api.trim_end_matches('/')))
            .query(&[("offset", offset.to_string()), ("timeout", wait_s.to_string())])
            .timeout(std::time::Duration::from_secs(wait_s + 15)).send().await.map_err(|e| self.vault.redact(&e.to_string()))?;
        let v: Value = r.json().await.map_err(|e| e.to_string())?;
        if v["ok"] != json!(true) {
            return Err(format!("telegram: {}", v["description"].as_str().unwrap_or("error")));
        }
        let mut next = offset;
        let mut out = vec![];
        for u in v["result"].as_array().cloned().unwrap_or_default() {
            next = next.max(u["update_id"].as_i64().unwrap_or(0) + 1);
            if let Some(mut m) = telegram_update(&u) {
                m.from.account = account.into();
                out.push(m);
            }
        }
        Ok((out, next))
    }
}

/// A Bot API update (from getUpdates or a webhook POST) as an inbound message.
pub fn telegram_update(u: &Value) -> Option<Inbound> {
    let m = u.get("message").or_else(|| u.get("edited_message"))?;
    let text = m["text"].as_str().or(m["caption"].as_str())?.to_string();
    let chat = m["chat"]["id"].as_i64().map(|i| i.to_string()).or(m["chat"]["id"].as_str().map(String::from))?;
    let thread = m["message_id"].as_i64().map(|i| i.to_string()).unwrap_or_default();
    let user = m["from"]["username"].as_str().or(m["from"]["first_name"].as_str()).unwrap_or("").to_string();
    Some(Inbound { from: Address { channel: "telegram".into(), chat, thread, account: String::new() }, user, text })
}

impl Channel for Telegram {
    fn name(&self) -> &'static str {
        "telegram"
    }
    fn send<'a>(&'a self, to: &'a Address, text: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            let tok = self.token(to)?;
            let mut last = String::new();
            for (i, part) in chunks(text, 4000).iter().enumerate() {
                let mut body = json!({"chat_id": to.chat, "text": part});
                if i == 0 && !to.thread.is_empty() {
                    body["reply_parameters"] = json!({"message_id": to.thread.parse::<i64>().unwrap_or(0), "allow_sending_without_reply": true});
                }
                let r = http().post(format!("{}/bot{tok}/sendMessage", self.api.trim_end_matches('/'))).json(&body).send().await
                    .map_err(|e| self.vault.redact(&e.to_string()))?;
                let code = r.status().as_u16();
                let v: Value = r.json().await.unwrap_or(Value::Null);
                if v["ok"] != json!(true) {
                    return Err(format!("telegram HTTP {code}: {}", v["description"].as_str().unwrap_or("send failed")));
                }
                last = v["result"]["message_id"].to_string();
            }
            Ok(last)
        })
    }
}

// ------------------------------------------------------------------ Slack (Web API + Events API)

pub struct Slack {
    pub api: String,
    pub vault: Arc<Vault>,
}

impl Channel for Slack {
    fn name(&self) -> &'static str {
        "slack"
    }
    fn send<'a>(&'a self, to: &'a Address, text: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            let h = format!("cred:slack/{}", if to.account.is_empty() { "default" } else { &to.account });
            let tok = self.vault.field(&h, "bot_token").ok_or("slack is not connected (no bot token); use connect_connector")?;
            let mut last = String::new();
            for part in chunks(text, 3500) {
                let mut body = json!({"channel": to.chat, "text": part});
                if !to.thread.is_empty() {
                    body["thread_ts"] = json!(to.thread);
                }
                let r = http().post(format!("{}/chat.postMessage", self.api.trim_end_matches('/'))).bearer_auth(&tok).json(&body)
                    .send().await.map_err(|e| self.vault.redact(&e.to_string()))?;
                let code = r.status().as_u16();
                let v: Value = r.json().await.unwrap_or(Value::Null);
                if v["ok"] != json!(true) {
                    return Err(format!("slack HTTP {code}: {}", v["error"].as_str().unwrap_or("send failed")));
                }
                last = v["ts"].as_str().unwrap_or("").to_string();
            }
            Ok(last)
        })
    }
}

/// Slack Events API body: Ok(Some(challenge)) for url_verification, Ok(None)+inbound for a user message.
pub fn slack_event(v: &Value) -> (Option<String>, Option<Inbound>) {
    if v["type"] == "url_verification" {
        return (v["challenge"].as_str().map(String::from), None);
    }
    let e = &v["event"];
    let is_msg = e["type"] == "message" || e["type"] == "app_mention";
    if v["type"] != "event_callback" || !is_msg || e.get("bot_id").is_some() || e.get("subtype").is_some() {
        return (None, None);
    }
    let thread = e["thread_ts"].as_str().or(e["ts"].as_str()).unwrap_or("").to_string();
    let text = e["text"].as_str().unwrap_or("").to_string();
    (None, Some(Inbound { from: Address { channel: "slack".into(), chat: e["channel"].as_str().unwrap_or("").into(), thread,
                                          account: String::new() }, user: e["user"].as_str().unwrap_or("").into(), text }))
}

// ------------------------------------------------------------------ generic webhook (ntfy, Zapier, IFTTT ...)

pub struct WebhookOut {
    pub vault: Arc<Vault>,
}

impl Channel for WebhookOut {
    fn name(&self) -> &'static str {
        "webhook"
    }
    fn send<'a>(&'a self, to: &'a Address, text: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            let h = format!("cred:webhook/{}", if to.account.is_empty() { "default" } else { &to.account });
            let url = self.vault.field(&h, "url").ok_or("webhook is not connected (no URL); use connect_connector")?;
            let r = http().post(&url).json(&json!({"text": text, "to": to.chat})).send().await
                .map_err(|e| self.vault.redact(&e.to_string()))?;
            if !r.status().is_success() {
                return Err(format!("webhook HTTP {}", r.status().as_u16()));
            }
            Ok(r.status().as_u16().to_string())
        })
    }
}

// ------------------------------------------------------------------ router and session bindings

pub struct Router {
    chans: BTreeMap<&'static str, Arc<dyn Channel>>,
    bindings_path: PathBuf,
    /// session -> where its replies go
    pub bindings: Mutex<BTreeMap<String, Address>>,
}

pub fn session_for(a: &Address) -> String {
    let chat: String = a.chat.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    format!("{}_{}", a.channel, chat)
}

impl Router {
    pub fn new(dir: &std::path::Path, vault: Arc<Vault>, telegram_api: &str, slack_api: &str) -> Router {
        let mut chans: BTreeMap<&'static str, Arc<dyn Channel>> = BTreeMap::new();
        chans.insert("cli", Arc::new(CliChannel::default()));
        chans.insert("web", Arc::new(WebChannel));
        chans.insert("telegram", Arc::new(Telegram { api: telegram_api.into(), vault: vault.clone() }));
        chans.insert("slack", Arc::new(Slack { api: slack_api.into(), vault: vault.clone() }));
        chans.insert("webhook", Arc::new(WebhookOut { vault }));
        let bindings_path = dir.join("channel_bindings.json");
        let bindings = std::fs::read_to_string(&bindings_path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Router { chans, bindings_path, bindings: Mutex::new(bindings) }
    }

    pub fn set(&mut self, c: Arc<dyn Channel>) {
        self.chans.insert(c.name(), c);
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.chans.keys().copied().collect()
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Channel>> {
        self.chans.get(name).cloned()
    }

    pub async fn send(&self, to: &Address, text: &str) -> Result<String, String> {
        let c = self.get(&to.channel).ok_or_else(|| format!("unknown channel {}; channels: {}", to.channel, self.names().join(", ")))?;
        c.send(to, &super::super::redact::redact(text)).await
    }

    /// Bind (or refresh) the session for an inbound message; returns the session id.
    pub fn bind(&self, from: &Address) -> String {
        let sid = session_for(from);
        let mut b = self.bindings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        b.insert(sid.clone(), from.clone());
        let _ = std::fs::write(&self.bindings_path, serde_json::to_string(&*b).unwrap_or_default());
        sid
    }

    pub fn binding(&self, session: &str) -> Option<Address> {
        self.bindings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(session).cloned()
    }

    /// Route one assistant event back to the channel its session is bound to. Returns whether it was sent.
    pub async fn forward(&self, ev: &Value) -> Result<bool, String> {
        if ev["type"] != "arcmate_message" || ev["role"] != "assistant" {
            return Ok(false);
        }
        let Some(to) = ev["session"].as_str().and_then(|s| self.binding(s)) else { return Ok(false) };
        if to.channel == "web" {
            return Ok(false); // the web app already shows the session's messages
        }
        let text = ev["text"].as_str().unwrap_or("").trim();
        if text.is_empty() {
            return Ok(false);
        }
        self.send(&to, text).await.map(|_| true)
    }
}

/// Forward every assistant message of a channel-bound session back to its channel (runs for the process lifetime).
pub async fn forward_loop(router: Arc<Router>) {
    let mut sub = crate::events::bus().subscribe("*", false, 0, None);
    while let Some(ev) = sub.next().await {
        if let Err(e) = router.forward(&ev).await {
            eprintln!("[arcmate connectors] reply to channel failed: {}", super::super::redact::redact(&e));
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A tiny HTTP mock: records (path, body) and answers with `reply(path, body)`.
    pub async fn mock(reply: fn(&str, &Value) -> Value) -> (String, Arc<Mutex<Vec<(String, Value, String)>>>) {
        let seen: Arc<Mutex<Vec<(String, Value, String)>>> = Arc::new(Mutex::new(vec![]));
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let s2 = seen.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = l.accept().await else { break };
                let s3 = s2.clone();
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut buf = vec![];
                    let mut tmp = [0u8; 8192];
                    loop {
                        let n = sock.read(&mut tmp).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        let t = String::from_utf8_lossy(&buf).to_string();
                        if let Some(i) = t.find("\r\n\r\n") {
                            let len = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                            if buf.len() >= i + 4 + len {
                                break;
                            }
                        }
                    }
                    let t = String::from_utf8_lossy(&buf).to_string();
                    let first = t.lines().next().unwrap_or("").to_string();
                    let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
                    let auth = t.lines().find_map(|l| l.to_lowercase().starts_with("authorization:").then(|| l[14..].trim().to_string())).unwrap_or_default();
                    let body: Value = t.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or(Value::Null);
                    let out = reply(&path, &body).to_string();
                    s3.lock().unwrap().push((path, body, auth));
                    let resp = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len());
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });
        (format!("http://{addr}"), seen)
    }

    fn vault() -> Arc<Vault> {
        Arc::new(Vault::open(&std::env::temp_dir().join(format!("arcmate-ch-{}", uuid::Uuid::new_v4()))))
    }

    #[test]
    fn chunking_and_parsing() {
        let c = chunks(&"line\n".repeat(2000), 4000);
        assert!(c.len() == 3 && c.iter().all(|x| x.chars().count() <= 4000));
        assert_eq!(chunks(&"x".repeat(9000), 4000).len(), 3);
        let u = json!({"update_id": 5, "message": {"message_id": 77, "text": "hi", "chat": {"id": -100123}, "from": {"username": "sabari"}}});
        let m = telegram_update(&u).unwrap();
        assert_eq!((m.from.chat.as_str(), m.from.thread.as_str(), m.user.as_str()), ("-100123", "77", "sabari"));
        assert_eq!(session_for(&m.from), "telegram__100123");
        let (ch, _) = slack_event(&json!({"type": "url_verification", "challenge": "abc"}));
        assert_eq!(ch.as_deref(), Some("abc"));
        let (_, m) = slack_event(&json!({"type": "event_callback", "event": {"type": "message", "channel": "C1", "user": "U1", "text": "yo", "ts": "1.2"}}));
        assert_eq!(m.unwrap().from.thread, "1.2");
        let (_, m) = slack_event(&json!({"type": "event_callback", "event": {"type": "message", "bot_id": "B", "text": "echo"}}));
        assert!(m.is_none(), "bot messages are ignored (no reply loops)");
    }

    #[tokio::test]
    async fn telegram_and_slack_send_and_reply_routing() {
        static N: AtomicUsize = AtomicUsize::new(0);
        let (base, seen) = mock(|path, _| {
            N.fetch_add(1, Ordering::SeqCst);
            if path.contains("getUpdates") {
                json!({"ok": true, "result": [{"update_id": 10, "message": {"message_id": 3, "text": "status?", "chat": {"id": 42}, "from": {"first_name": "S"}}}]})
            } else if path.contains("chat.postMessage") {
                json!({"ok": true, "ts": "9.9"})
            } else {
                json!({"ok": true, "result": {"message_id": 501}})
            }
        }).await;
        let v = vault();
        v.put("cred:telegram/default", BTreeMap::from([("bot_token".to_string(), "111:tgtokenvalue".to_string())])).unwrap();
        v.put("cred:slack/default", BTreeMap::from([("bot_token".to_string(), "xoxb-slacktokenvalue".to_string())])).unwrap();
        let dir = std::env::temp_dir().join(format!("arcmate-rt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let router = Router::new(&dir, v.clone(), &base, &base);
        let tg = Telegram { api: base.clone(), vault: v.clone() };
        let (msgs, next) = tg.poll("default", 0, 0).await.unwrap();
        assert_eq!(next, 11);
        let sid = router.bind(&msgs[0].from);
        // an assistant message in that session goes back to the same chat, as a reply to the user's message
        let ev = json!({"type": "arcmate_message", "role": "assistant", "session": sid, "text": "All green."});
        assert!(router.forward(&ev).await.unwrap());
        let sl = Address { channel: "slack".into(), chat: "C9".into(), thread: "1.5".into(), account: String::new() };
        assert_eq!(router.send(&sl, "deploy done").await.unwrap(), "9.9");
        let seen = seen.lock().unwrap().clone();
        let tg_send = seen.iter().find(|(p, _, _)| p.contains("sendMessage")).unwrap();
        assert!(tg_send.0.contains("/bot111:tgtokenvalue/sendMessage"));
        assert_eq!(tg_send.1["chat_id"], "42");
        assert_eq!(tg_send.1["reply_parameters"]["message_id"], 3);
        assert_eq!(tg_send.1["text"], "All green.");
        let sl_send = seen.iter().find(|(p, _, _)| p.contains("chat.postMessage")).unwrap();
        assert_eq!((sl_send.1["channel"].as_str(), sl_send.1["thread_ts"].as_str()), (Some("C9"), Some("1.5")));
        assert_eq!(sl_send.2, "Bearer xoxb-slacktokenvalue");
        // a reload keeps the binding
        assert_eq!(Router::new(&dir, v, &base, &base).binding(&sid).unwrap().chat, "42");
        // unbound sessions and user messages are not forwarded
        assert!(!router.forward(&json!({"type": "arcmate_message", "role": "assistant", "session": "other", "text": "x"})).await.unwrap());
    }
}
