//! Stability S2/S3: crash-safe side effects.
//!
//! * Outbox. Every tool with an outside effect (the configured `safety.idempotent_tools`: user-channel posts,
//!   notifications, mail, deploys, spawning helpers, mailing agents) runs through [`guard`]. A call gets two keys
//!   inside the current turn: a hash of its arguments, and the arguments' words for near-duplicate matching (a re-run
//!   turn may rephrase the same message). Before
//!   running, a `pending` row is committed (SQLite WAL, `synchronous=FULL`) and appended to
//!   `<home>/outbox/journal.ndjson` with fsync; afterwards it becomes `done` with the result. A turn that a crash cut
//!   short keeps its turn id when it is re-run, and the re-run is told which effects already happened; a call matching
//!   one (same arguments, or word overlap >= 0.8) finds its row: `done` returns the saved result
//!   without repeating the effect; `pending` (the crash hit mid-send) is treated as possibly sent and is never repeated
//!   automatically (at-most-once). Failed calls may be retried.
//! * Turn ids survive restarts: `inflight.<orch_sid>` holds the turn id, its input and the ids of the mail it took,
//!   so a requeued turn reuses the id and the taken mail is not delivered twice.
//! * Automations fire through keyed mail (`dkey` = automation id + scheduled time): a crash between delivering and
//!   advancing the schedule cannot make it fire twice, and a schedule that was down for hours fires once, not N times
//!   (cron's next run is computed from now).

use super::store::{now, Store};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS outbox (key TEXT PRIMARY KEY, turn TEXT, agent TEXT, tool TEXT, ord INTEGER, args_hash TEXT,
  status TEXT, result TEXT, ts REAL, done_ts REAL, args TEXT DEFAULT '');
CREATE INDEX IF NOT EXISTS outbox_turn ON outbox(turn, tool);
";

/// Called once from `Store::open`: outbox table, mail dedup key, stronger fsync.
pub fn init(st: &Store) {
    let _ = st.exec_batch("PRAGMA synchronous=FULL;");
    let _ = st.exec_batch(SCHEMA);
    // older databases: add the dedup key column (an error just means it is already there)
    let _ = st.exec_batch("ALTER TABLE mail ADD COLUMN dkey TEXT;");
    let _ = st.exec_batch("ALTER TABLE outbox ADD COLUMN args TEXT DEFAULT '';");
    let _ = st.exec_batch("CREATE UNIQUE INDEX IF NOT EXISTS mail_dkey ON mail(dkey) WHERE dkey IS NOT NULL;");
}

pub fn hash(s: &str) -> String {
    sha1_smol::Sha1::from(s).digest().to_string()[..16].to_string()
}

/// Arguments in a stable order (serde_json maps are sorted), so the same call hashes the same.
pub fn canon(a: &serde_json::Map<String, Value>) -> String {
    let v: std::collections::BTreeMap<_, _> = a.iter().collect();
    serde_json::to_string(&v).unwrap_or_default()
}

// ------------------------------------------------------------------ turn ids

#[derive(Default)]
struct TurnState {
    id: String,
    ords: HashMap<String, i64>,
}

fn turns() -> &'static Mutex<HashMap<String, TurnState>> {
    static T: std::sync::OnceLock<Mutex<HashMap<String, TurnState>>> = std::sync::OnceLock::new();
    T.get_or_init(Default::default)
}

/// Start a turn for `orch_sid`: reuse a requeued turn's id if one is waiting, else a new one. Returns the id.
pub fn begin_turn(st: &Store, orch_sid: &str) -> String {
    let rk = format!("resume_turn.{orch_sid}");
    let id = st.kv_get(&rk).filter(|x| !x.is_empty()).unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
    st.kv_del(&rk);
    turns().lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(orch_sid.to_string(), TurnState { id: id.clone(), ords: HashMap::new() });
    id
}

pub fn current_turn(orch_sid: &str) -> Option<String> {
    turns().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(orch_sid).map(|t| t.id.clone())
}

fn next_ord(orch_sid: &str, tool: &str) -> (String, i64) {
    let mut g = turns().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let t = g.entry(orch_sid.to_string()).or_insert_with(|| TurnState { id: format!("adhoc-{orch_sid}"), ords: HashMap::new() });
    let n = t.ords.entry(tool.to_string()).or_insert(0);
    *n += 1;
    (t.id.clone(), *n)
}

// ------------------------------------------------------------------ journal

fn journal(st: &Store, rec: &Value) {
    let p = st.home.join("outbox").join("journal.ndjson");
    let _ = std::fs::create_dir_all(p.parent().unwrap_or(&st.home));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{rec}");
        let _ = f.sync_data();
    }
    // keep it bounded: rotate at 20 MB (rename is atomic; one old file kept)
    if std::fs::metadata(&p).map(|m| m.len() > 20 << 20).unwrap_or(false) {
        let _ = std::fs::rename(&p, p.with_extension("ndjson.1"));
    }
}

// ------------------------------------------------------------------ outbox guard

pub enum Gate {
    /// Not seen before: run it, then call [`finish`] with this key.
    Run(String),
    /// Already happened (or may have): return this text instead of running.
    Skip(String),
}

/// Check the outbox before running an effectful tool.
pub fn guard(st: &Store, orch_sid: &str, agent: &str, tool: &str, args: &str) -> Gate {
    let (turn, ord) = next_ord(orch_sid, tool);
    let ah = hash(args);
    let key = hash(&format!("{orch_sid}|{turn}|{tool}|{ord}|{ah}"));
    let rows = st.q("SELECT key,status,result,args_hash,args FROM outbox WHERE turn=? AND tool=? AND status IN ('done','pending','unknown') ORDER BY ts",
                    &[turn.as_str().into(), tool.into()]).unwrap_or_default();
    let mine = words(args);
    let hit = rows.iter().find(|r| super::store::s(&r[3]) == ah)
        .or_else(|| rows.iter().find(|r| jaccard(&mine, &words(&super::store::s(&r[4]))) >= 0.8));
    if let Some(r) = hit {
        let (k, status, result) = (super::store::s(&r[0]), super::store::s(&r[1]), super::store::s(&r[2]));
        journal(st, &json!({"ts": now(), "ev": "dedup", "key": k, "tool": tool, "status": status}));
        return Gate::Skip(match status.as_str() {
            "done" => format!("[already done before a restart; not repeated] {result}"),
            _ => {
                let _ = st.x("UPDATE outbox SET status='unknown' WHERE key=?", &[k.as_str().into()]);
                format!("[not repeated] this {tool} call was started just before a service restart and may already have \
                         taken effect, so it was not run again. Check its effect (chat, outbox, site) before deciding to repeat it.")
            }
        });
    }
    let t = now();
    let short: String = args.chars().take(4000).collect();
    let _ = st.x("INSERT OR REPLACE INTO outbox(key,turn,agent,tool,ord,args_hash,status,result,ts,done_ts,args) VALUES(?,?,?,?,?,?,'pending','',?,0,?)",
                 &[key.as_str().into(), turn.as_str().into(), agent.into(), tool.into(), ord.into(), ah.as_str().into(), t.into(), short.as_str().into()]);
    journal(st, &json!({"ts": t, "ev": "pending", "key": key, "turn": turn, "tool": tool, "ord": ord, "args": ah}));
    Gate::Run(key)
}

fn words(s: &str) -> std::collections::BTreeSet<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

fn jaccard(a: &std::collections::BTreeSet<String>, b: &std::collections::BTreeSet<String>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    a.intersection(b).count() as f64 / a.union(b).count().max(1) as f64
}

/// What a cut-short turn already did, for the re-run's note (empty when nothing).
pub fn turn_summary(st: &Store, turn: &str) -> String {
    let rows = st.q("SELECT tool,status,args,result FROM outbox WHERE turn=? AND status IN ('done','pending','unknown') ORDER BY ts",
                    &[turn.into()]).unwrap_or_default();
    rows.iter().map(|r| {
        let (tool, status, args, res) = (super::store::s(&r[0]), super::store::s(&r[1]), super::store::s(&r[2]), super::store::s(&r[3]));
        let a: String = args.chars().take(300).collect();
        let res: String = res.chars().take(200).collect();
        if status == "done" { format!("- {tool} {a} -> {res}") } else { format!("- {tool} {a} -> (started; may have taken effect)") }
    }).collect::<Vec<_>>().join("\n")
}

/// Record the outcome. Errors free the slot so a retry may run; successes are kept for dedup.
pub fn finish(st: &Store, key: &str, res: &Result<String, String>) {
    match res {
        Ok(out) => {
            let short: String = out.chars().take(2000).collect();
            let _ = st.x("UPDATE outbox SET status='done', result=?, done_ts=? WHERE key=?", &[short.as_str().into(), now().into(), key.into()]);
            journal(st, &json!({"ts": now(), "ev": "done", "key": key}));
        }
        Err(e) => {
            let _ = st.x("UPDATE outbox SET status='failed', result=?, done_ts=? WHERE key=?", &[e.as_str().into(), now().into(), key.into()]);
            journal(st, &json!({"ts": now(), "ev": "failed", "key": key}));
        }
    }
}

/// Outbox rows for /health and tests.
pub fn stats(st: &Store) -> Value {
    let rows = st.q("SELECT status, COUNT(*) FROM outbox GROUP BY status", &[]).unwrap_or_default();
    let mut m = serde_json::Map::new();
    for r in rows {
        m.insert(super::store::s(&r[0]), json!(super::store::i(&r[1])));
    }
    Value::Object(m)
}

/// Drop outbox rows older than `days` (bounded storage).
pub fn prune(st: &Store, days: f64) {
    let _ = st.x("DELETE FROM outbox WHERE ts < ?", &[(now() - days * 86400.0).into()]);
}

// ------------------------------------------------------------------ keyed mail

/// Insert mail unless mail with the same dedup key exists (one atomic statement). Returns the new id, or None if it
/// was a duplicate.
pub fn add_mail_once(st: &Store, dkey: &str, session: &str, to: &str, from: &str, priority: &str, kind: &str, text: &str) -> Option<i64> {
    let n = st.x("INSERT OR IGNORE INTO mail(session,to_path,from_path,priority,kind,text,ts,dkey) VALUES(?,?,?,?,?,?,?,?)",
                 &[session.into(), to.into(), from.into(), priority.into(), kind.into(), text.into(), now().into(), dkey.into()]).ok()?;
    if n == 0 {
        return None;
    }
    st.q("SELECT id FROM mail WHERE dkey=?", &[dkey.into()]).ok()?.first().map(|r| super::store::i(&r[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (Store, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("am-dur-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
        (Store::open(&d).unwrap(), d)
    }

    #[test]
    fn resumed_turn_does_not_repeat_sends() {
        let (st, d) = store();
        let sid = "o1";
        let t = begin_turn(&st, sid);
        let Gate::Run(k) = guard(&st, sid, "/root", "send_message", "{\"text\":\"hi\"}") else { panic!() };
        finish(&st, &k, &Ok("sent (message 7)".into()));
        // crash: the turn is requeued with the same id; the model rephrases the same message
        st.kv_set(&format!("resume_turn.{sid}"), &t);
        assert_eq!(begin_turn(&st, sid), t);
        match guard(&st, sid, "/root", "send_message", "{\"text\":\"hi\"}") {
            Gate::Skip(m) => assert!(m.contains("message 7"), "{m}"),
            Gate::Run(_) => panic!("repeated a send"),
        }
        assert!(turn_summary(&st, &t).contains("send_message"));
        // the re-run skipped the finished send and goes on: its next, different send runs even as the first of the turn
        begin_turn(&st, sid);
        assert!(matches!(guard(&st, sid, "/root", "send_message", "{\"text\":\"more\"}"), Gate::Run(_)));
        // near-duplicate (rephrased, word overlap >= 0.8) of a done send in the same turn is not repeated
        let Gate::Run(k2) = guard(&st, sid, "/root", "send_message", "{\"text\":\"the weekly report for project apollo is attached and ready\"}") else { panic!() };
        finish(&st, &k2, &Ok("sent (message 9)".into()));
        assert!(matches!(guard(&st, sid, "/root", "send_message", "{\"text\":\"the weekly report for project apollo is attached and ready now\"}"), Gate::Skip(_)));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn pending_is_at_most_once_and_failures_retry() {
        let (st, d) = store();
        let sid = "o2";
        let t = begin_turn(&st, sid);
        let Gate::Run(_k) = guard(&st, sid, "/root", "send_email", "{\"to\":\"a\"}") else { panic!() };
        // crash before finish
        st.kv_set(&format!("resume_turn.{sid}"), &t);
        begin_turn(&st, sid);
        assert!(matches!(guard(&st, sid, "/root", "send_email", "{\"to\":\"a\"}"), Gate::Skip(_)));
        // failures free the slot
        begin_turn(&st, sid);
        let Gate::Run(k) = guard(&st, sid, "/root", "notify", "{}") else { panic!() };
        finish(&st, &k, &Err("smtp down".into()));
        let t2 = current_turn(sid).unwrap();
        st.kv_set(&format!("resume_turn.{sid}"), &t2);
        begin_turn(&st, sid);
        assert!(matches!(guard(&st, sid, "/root", "notify", "{}"), Gate::Run(_)));
        assert!(st.home.join("outbox/journal.ndjson").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn keyed_mail_once() {
        let (st, d) = store();
        assert!(add_mail_once(&st, "auto:a1:100", "s", "/root", "automation:a1", "high", "automation", "x").is_some());
        assert!(add_mail_once(&st, "auto:a1:100", "s", "/root", "automation:a1", "high", "automation", "x").is_none());
        assert_eq!(st.pending_mail("s", "/root").len(), 1);
        let _ = std::fs::remove_dir_all(d);
    }
}
