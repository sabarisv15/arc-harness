//! In-process event bus (port of harness/events.py). Every harness action emits an event; the API streams them over
//! SSE to the UI. Each event of a session carries a rising `seq` (the SSE id, Last-Event-ID on reconnect) that starts
//! at the clock in milliseconds, so it keeps rising after the history was dropped or the process restarted.
//!
//! Change from Python: a history snapshot and a new subscription are taken under one lock, so an event emitted in
//! between can be neither lost nor delivered twice (Python relied on the single-threaded event loop for that).

use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

fn now_s() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

#[derive(Default)]
struct Inner {
    subs: HashMap<String, Vec<(u64, UnboundedSender<Value>)>>,
    hist: HashMap<String, VecDeque<Value>>,
    seq: HashMap<String, i64>,
    top: i64,
    next_id: u64,
}

pub struct EventBus {
    inner: Mutex<Inner>,
    history: usize,
}

/// A subscriber's queue (Python attach()).
pub struct Queue {
    session: String,
    id: u64,
    rx: UnboundedReceiver<Value>,
    bus: Arc<EventBus>,
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.bus.detach_id(&self.session, self.id);
    }
}

/// Events of one session until its session_end (Python subscribe()).
pub struct Subscription {
    replay: VecDeque<Value>,
    end_after_replay: bool,
    q: Queue,
    done: bool,
}

impl Subscription {
    pub async fn next(&mut self) -> Option<Value> {
        if self.done {
            return None;
        }
        if let Some(ev) = self.replay.pop_front() {
            return Some(ev);
        }
        if self.end_after_replay {
            self.done = true;
            return None;
        }
        let ev = self.q.rx.recv().await?;
        if ev.get("type").and_then(|t| t.as_str()) == Some("session_end") {
            self.done = true;
        }
        Some(ev)
    }
}

impl EventBus {
    pub fn new(history: usize) -> Arc<Self> {
        Arc::new(Self { inner: Mutex::new(Inner::default()), history })
    }

    pub fn emit(&self, session: &str, type_: &str, data: Map<String, Value>) -> Value {
        let mut g = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let now_ms = (now_s() * 1000.0) as i64;
        let seq = g.seq.get(session).copied().filter(|s| *s != 0).unwrap_or_else(|| now_ms.max(g.top)) + 1;
        g.seq.insert(session.to_string(), seq);
        g.top = g.top.max(seq);
        let mut ev = Map::new();
        ev.insert("ts".into(), json!(now_s()));
        ev.insert("session".into(), json!(session));
        ev.insert("type".into(), json!(type_));
        ev.insert("seq".into(), json!(seq));
        for (k, v) in data {
            ev.insert(k, v);
        }
        let ev = Value::Object(ev);
        let h = g.hist.entry(session.to_string()).or_default();
        h.push_back(ev.clone());
        while h.len() > self.history {
            h.pop_front();
        }
        for key in [session, "*"] {
            if let Some(list) = g.subs.get(key) {
                for (_, tx) in list {
                    let _ = tx.send(ev.clone());
                }
            }
        }
        ev
    }

    /// Register a subscriber now (so a run's first events are not lost) and return its queue.
    pub fn attach(self: &Arc<Self>, session: &str) -> Queue {
        let mut g = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.attach_locked(&mut g, session)
    }

    fn attach_locked(self: &Arc<Self>, g: &mut Inner, session: &str) -> Queue {
        let (tx, rx) = unbounded_channel();
        g.next_id += 1;
        let id = g.next_id;
        g.subs.entry(session.to_string()).or_default().push((id, tx));
        Queue { session: session.to_string(), id, rx, bus: self.clone() }
    }

    fn detach_id(&self, session: &str, id: u64) {
        let mut g = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(list) = g.subs.get_mut(session) {
            list.retain(|(i, _)| *i != id);
        }
    }

    /// replay: the kept history first (only events with seq above `after`); queue: one from attach().
    pub fn subscribe(self: &Arc<Self>, session: &str, replay: bool, after: i64, queue: Option<Queue>) -> Subscription {
        let mut g = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let q = match queue {
            Some(q) => q,
            None => self.attach_locked(&mut g, session),
        };
        let mut items = VecDeque::new();
        let mut end = false;
        if replay {
            let hist: Vec<Value> = g.hist.get(session).map(|h| h.iter().cloned().collect()).unwrap_or_default();
            for ev in &hist {
                if ev.get("seq").and_then(|s| s.as_i64()).unwrap_or(0) > after {
                    items.push_back(ev.clone());
                }
            }
            // a session that has ended sends nothing more (else its stream stayed open for ever after the replay)
            end = hist.last().and_then(|e| e.get("type")).and_then(|t| t.as_str()) == Some("session_end");
        }
        drop(g);
        let mut sub = Subscription { replay: items, end_after_replay: false, q, done: false };
        if end {
            // events already queued for this subscriber still come first (Python: only when the queue is empty)
            match sub.q.rx.try_recv() {
                Ok(ev) => sub.replay.push_back(ev),
                Err(_) => sub.end_after_replay = true,
            }
        }
        sub
    }

    pub fn history(&self, session: &str) -> Vec<Value> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).hist.get(session).map(|h| h.iter().cloned().collect()).unwrap_or_default()
    }

    /// Forget a session's history once nobody listens; an attached subscriber keeps its queue.
    pub fn drop_session(&self, session: &str) {
        let mut g = self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        g.hist.remove(session);
        g.seq.remove(session);
        if g.subs.get(session).map(|l| l.is_empty()).unwrap_or(true) {
            g.subs.remove(session);
        }
    }

    pub fn subscribers(&self, session: &str) -> usize {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner).subs.get(session).map(|l| l.len()).unwrap_or(0)
    }
}

/// The process's bus (Python `bus`).
pub fn bus() -> &'static Arc<EventBus> {
    static B: OnceLock<Arc<EventBus>> = OnceLock::new();
    B.get_or_init(|| EventBus::new(2000))
}

/// One SSE message: `id: <seq>`, `event: <type>`, `data: <json>` (json.dumps(ensure_ascii=False) spacing).
pub fn sse_format(ev: &Value) -> String {
    let id = match ev.get("seq").filter(|s| !s.is_null()) {
        Some(s) => format!("id: {}\n", crate::llm::py_dumps(s)),
        None => String::new(),
    };
    let t = ev.get("type").and_then(|t| t.as_str()).unwrap_or("message");
    format!("{id}event: {t}\ndata: {}\n\n", crate::llm::py_dumps(ev))
}

#[macro_export]
macro_rules! data {
    ($($k:literal => $v:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut m = serde_json::Map::new();
        $( m.insert($k.to_string(), serde_json::json!($v)); )*
        m
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn replay_after_and_session_end() {
        let b = EventBus::new(3);
        for i in 0..5 {
            b.emit("s", "content", data!("i" => i));
        }
        assert_eq!(b.history("s").len(), 3); // capped
        let seqs: Vec<i64> = b.history("s").iter().map(|e| e["seq"].as_i64().unwrap()).collect();
        assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1));
        let mut sub = b.subscribe("s", true, seqs[0], None);
        assert_eq!(sub.next().await.unwrap()["seq"], seqs[1]);
        assert_eq!(sub.next().await.unwrap()["seq"], seqs[2]);
        b.emit("s", "session_end", Map::new());
        assert_eq!(sub.next().await.unwrap()["type"], "session_end");
        assert!(sub.next().await.is_none());
        // a finished session's replay ends instead of waiting for ever
        let mut late = b.subscribe("s", true, 0, None);
        let mut n = 0;
        while late.next().await.is_some() {
            n += 1;
        }
        assert_eq!(n, 3);
    }

    #[tokio::test]
    async fn seq_keeps_rising_after_drop_and_attach_sees_first_events() {
        let b = EventBus::new(100);
        let s1 = b.emit("x", "a", Map::new())["seq"].as_i64().unwrap();
        b.drop_session("x");
        let s2 = b.emit("x", "a", Map::new())["seq"].as_i64().unwrap();
        assert!(s2 > s1);
        let q = b.attach("y");
        b.emit("y", "first", Map::new());
        let mut sub = b.subscribe("y", false, 0, Some(q));
        assert_eq!(sub.next().await.unwrap()["type"], "first");
        drop(sub);
        assert_eq!(b.subscribers("y"), 0);
    }

    #[test]
    fn sse_matches_python() {
        let g: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2.json")).unwrap();
        assert_eq!(sse_format(&g["sse"]["event"]), g["sse"]["expected"].as_str().unwrap());
    }
}
