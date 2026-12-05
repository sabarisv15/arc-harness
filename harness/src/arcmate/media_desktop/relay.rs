//! A command relay between the agent and a remote client that polls over HTTP (long-poll), used by the local-browser
//! extension (item 21) and the paired phone (item 27). Pattern: the same request/response correlation as the Chrome
//! DevTools protocol (`{id, method, params}` -> `{id, result | error}`), carried over long-poll HTTP so it works
//! through any proxy and needs no WebSocket dependency.
//!
//! Wire protocol (all JSON, every request carries the channel token as `?t=` or `Authorization: Bearer`):
//!  - `GET  /relay/<channel>/poll?client=<info>` -> 200 `{"id","action","args"}` or 204 after ~25 s with nothing queued
//!  - `POST /relay/<channel>/result` body `{"id", "ok": bool, "result": any, "error": str}`
//!  - `POST /relay/<channel>/hello`  body `{"client": "...", "caps": [...]}` (optional; marks the client connected)

use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::sync::{oneshot, Notify};

pub const POLL_WAIT: Duration = Duration::from_secs(25);
pub const ONLINE_WINDOW: Duration = Duration::from_secs(40);

#[derive(Default)]
struct Chan {
    queue: VecDeque<Value>,
    pending: HashMap<String, oneshot::Sender<Value>>,
    last_seen: Option<Instant>,
    hello: Value,
    seq: u64,
}

#[derive(Default)]
pub struct Hub {
    chans: Mutex<HashMap<String, Chan>>,
    notify: Notify,
}

impl Hub {
    fn with<R>(&self, ch: &str, f: impl FnOnce(&mut Chan) -> R) -> R {
        let mut g = self.chans.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        f(g.entry(ch.to_string()).or_default())
    }

    /// Whether a client polled this channel recently.
    pub fn online(&self, ch: &str) -> bool {
        self.with(ch, |c| c.last_seen.map(|t| t.elapsed() < ONLINE_WINDOW).unwrap_or(false))
    }

    pub fn hello_info(&self, ch: &str) -> Value {
        self.with(ch, |c| c.hello.clone())
    }

    pub fn hello(&self, ch: &str, info: Value) {
        self.with(ch, |c| {
            c.last_seen = Some(Instant::now());
            c.hello = info;
        });
    }

    /// Send one command and wait for the client's answer.
    pub async fn call(&self, ch: &str, action: &str, args: Value, timeout: Duration) -> Result<Value, String> {
        let (tx, rx) = oneshot::channel();
        let id = self.with(ch, |c| {
            c.seq += 1;
            let id = format!("c{}", c.seq);
            c.queue.push_back(json!({"id": id, "action": action, "args": args}));
            c.pending.insert(id.clone(), tx);
            id
        });
        self.notify.notify_waiters();
        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(v)) => {
                if v.get("ok").and_then(Value::as_bool).unwrap_or(true) {
                    Ok(v.get("result").cloned().unwrap_or(Value::Null))
                } else {
                    Err(v.get("error").and_then(Value::as_str).unwrap_or("client error").to_string())
                }
            }
            _ => {
                self.with(ch, |c| {
                    c.pending.remove(&id);
                    c.queue.retain(|q| q["id"] != id.as_str());
                });
                Err(format!("no answer from the {ch} client within {}s (is it connected?)", timeout.as_secs()))
            }
        }
    }

    /// The client's long poll: the next queued command, or None after `wait`.
    pub async fn poll(&self, ch: &str, wait: Duration) -> Option<Value> {
        let deadline = Instant::now() + wait;
        loop {
            let notified = self.notify.notified();
            if let Some(c) = self.with(ch, |c| {
                c.last_seen = Some(Instant::now());
                c.queue.pop_front()
            }) {
                return Some(c);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            let _ = tokio::time::timeout(left, notified).await;
        }
    }

    /// The client's answer to command `id`.
    pub fn result(&self, ch: &str, v: Value) -> bool {
        let id = v.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        self.with(ch, |c| {
            c.last_seen = Some(Instant::now());
            c.pending.remove(&id).map(|tx| tx.send(v).is_ok()).unwrap_or(false)
        })
    }
}
