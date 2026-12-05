//! The orchestrator's durable state: `<home>/orch/orch.sqlite` plus the mailbox / locks / evidence dirs.

use crate::sqlite::{Db, Row, Val};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, OnceLock};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS orch_workers (name TEXT PRIMARY KEY, display TEXT, session TEXT DEFAULT '', parent TEXT DEFAULT '',
  brief TEXT, isolation TEXT, model TEXT DEFAULT '', effort TEXT DEFAULT '', workdir TEXT, port INTEGER DEFAULT 0,
  pid INTEGER DEFAULT 0, status TEXT, attempt INTEGER DEFAULT 1, deadline REAL DEFAULT 0, budget_usd REAL DEFAULT 0,
  stall_s REAL DEFAULT 900, misses INTEGER DEFAULT 0, escalated INTEGER DEFAULT 0, last_activity REAL, created REAL,
  launch TEXT DEFAULT '{}', meta TEXT DEFAULT '{}');
CREATE TABLE IF NOT EXISTS orch_checkpoints (worker TEXT, label TEXT, due REAL, met REAL DEFAULT 0, pinged REAL DEFAULT 0,
  PRIMARY KEY (worker, label));
CREATE TABLE IF NOT EXISTS orch_mail (msg_id TEXT PRIMARY KEY, from_w TEXT, to_w TEXT, priority INTEGER, kind TEXT,
  text TEXT, attachments TEXT DEFAULT '[]', state TEXT DEFAULT 'pending', attempts INTEGER DEFAULT 0, lease REAL DEFAULT 0,
  ts REAL, delivered_ts REAL DEFAULT 0);
CREATE INDEX IF NOT EXISTS orch_mail_to ON orch_mail(to_w, state);
CREATE TABLE IF NOT EXISTS orch_ledger (request_id TEXT PRIMARY KEY, worker TEXT, model TEXT, prompt INTEGER,
  completion INTEGER, cost REAL, ts REAL, source TEXT);
CREATE TABLE IF NOT EXISTS orch_kv (k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE IF NOT EXISTS orch_events (id INTEGER PRIMARY KEY AUTOINCREMENT, worker TEXT, kind TEXT, detail TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS orch_holdout (id TEXT PRIMARY KEY, path TEXT DEFAULT '', note TEXT DEFAULT '');
"#;

pub struct Orch {
    pub dir: PathBuf,
    /// the ArcMate home (`workers/` lives here)
    pub home: PathBuf,
    db: Mutex<Db>,
    /// global cap in USD as f64 bits (0 = no cap); swapped atomically at run time
    pub cap: AtomicU64,
    /// serialises admit-then-record so two workers cannot both pass the cap check
    pub spend: Mutex<()>,
    /// children started by the process launcher (reaped by the supervisor)
    pub children: Mutex<HashMap<String, std::process::Child>>,
}

pub fn s(v: &Val) -> String {
    match v {
        Val::Text(t) => t.clone(),
        Val::Int(i) => i.to_string(),
        Val::Real(f) => f.to_string(),
        _ => String::new(),
    }
}
pub fn f(v: &Val) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
pub fn i(v: &Val) -> i64 {
    v.as_i64().unwrap_or(0)
}

impl Orch {
    pub fn open(home: &Path) -> Result<Self, String> {
        let dir = home.join("orch");
        for d in ["mailbox", "locks", "evidence"] {
            std::fs::create_dir_all(dir.join(d)).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(home.join("workers")).map_err(|e| e.to_string())?;
        let db = Db::open(&dir.join("orch.sqlite").display().to_string())?;
        db.exec_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=3000;")?;
        db.exec_batch(SCHEMA)?;
        let o = Self { dir, home: home.to_path_buf(), db: Mutex::new(db), cap: AtomicU64::new(0f64.to_bits()),
                       spend: Mutex::new(()), children: Mutex::new(HashMap::new()) };
        let cap = o.kv("global_cap_usd").parse::<f64>().unwrap_or(0.0);
        o.cap.store(cap.to_bits(), std::sync::atomic::Ordering::SeqCst);
        Ok(o)
    }

    /// One shared instance per home for the running process.
    pub fn shared(home: &Path) -> Result<Arc<Orch>, String> {
        static ALL: OnceLock<Mutex<HashMap<PathBuf, Arc<Orch>>>> = OnceLock::new();
        let mut m = ALL.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(o) = m.get(home) {
            return Ok(o.clone());
        }
        let o = Arc::new(Orch::open(home)?);
        m.insert(home.to_path_buf(), o.clone());
        Ok(o)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    pub fn q(&self, sql: &str, p: &[Val]) -> Result<Vec<Row>, String> {
        self.lock().query(sql, p)
    }
    pub fn x(&self, sql: &str, p: &[Val]) -> Result<i64, String> {
        self.lock().execute(sql, p)
    }
    /// Several statements in one transaction.
    pub fn tx(&self, stmts: &[(&str, Vec<Val>)]) -> Result<(), String> {
        let db = self.lock();
        db.exec_batch("BEGIN IMMEDIATE")?;
        for (sql, p) in stmts {
            if let Err(e) = db.execute(sql, p) {
                let _ = db.exec_batch("ROLLBACK");
                return Err(e);
            }
        }
        db.exec_batch("COMMIT")
    }

    pub fn kv(&self, k: &str) -> String {
        self.q("SELECT v FROM orch_kv WHERE k=?", &[k.into()]).ok().and_then(|r| r.first().map(|x| s(&x[0]))).unwrap_or_default()
    }
    pub fn set_kv(&self, k: &str, v: &str) {
        let _ = self.x("INSERT OR REPLACE INTO orch_kv (k, v) VALUES (?, ?)", &[k.into(), v.into()]);
    }

    pub fn event(&self, worker: &str, kind: &str, detail: &str) {
        let _ = self.x("INSERT INTO orch_events (worker, kind, detail, ts) VALUES (?,?,?,?)",
                       &[worker.into(), kind.into(), detail.into(), super::now().into()]);
    }
    pub fn events(&self, worker: Option<&str>, limit: i64) -> Vec<Value> {
        let rows = match worker {
            Some(w) => self.q("SELECT worker, kind, detail, ts FROM orch_events WHERE worker=? ORDER BY id DESC LIMIT ?", &[w.into(), limit.into()]),
            None => self.q("SELECT worker, kind, detail, ts FROM orch_events ORDER BY id DESC LIMIT ?", &[limit.into()]),
        };
        rows.unwrap_or_default().iter().map(|r| json!({"worker": s(&r[0]), "kind": s(&r[1]), "detail": s(&r[2]), "ts": f(&r[3]).round()})).collect()
    }

    pub fn worker(&self, name: &str) -> Option<Worker> {
        self.q(&format!("SELECT {WCOLS} FROM orch_workers WHERE name=?"), &[name.into()]).ok()?.first().map(Worker::from_row)
    }
    pub fn workers(&self) -> Vec<Worker> {
        self.q(&format!("SELECT {WCOLS} FROM orch_workers ORDER BY created"), &[]).unwrap_or_default().iter().map(Worker::from_row).collect()
    }
    /// The worker a runtime agent is (by session + agent path).
    pub fn worker_for_agent(&self, session: &str, path: &str) -> Option<Worker> {
        self.workers().into_iter().find(|w| w.session == session && w.agent_path() == path)
    }
    pub fn touch(&self, name: &str) {
        let _ = self.x("UPDATE orch_workers SET last_activity=? WHERE name=?", &[super::now().into(), name.into()]);
    }
    pub fn set_status(&self, name: &str, status: &str) {
        let _ = self.x("UPDATE orch_workers SET status=? WHERE name=?", &[status.into(), name.into()]);
    }
}

pub const WCOLS: &str = "name, display, session, parent, brief, isolation, model, effort, workdir, port, pid, status, attempt, \
    deadline, budget_usd, stall_s, misses, escalated, last_activity, created, launch, meta";

#[derive(Debug, Clone)]
pub struct Worker {
    pub name: String,
    pub display: String,
    pub session: String,
    pub parent: String,
    pub brief: String,
    pub isolation: String,
    pub model: String,
    pub effort: String,
    pub workdir: String,
    pub port: i64,
    pub pid: i64,
    pub status: String,
    pub attempt: i64,
    pub deadline: f64,
    pub budget_usd: f64,
    pub stall_s: f64,
    pub misses: i64,
    pub escalated: i64,
    pub last_activity: f64,
    pub created: f64,
    pub launch: Value,
    pub meta: Value,
}

impl Worker {
    fn from_row(r: &Row) -> Self {
        let j = |v: &Val| serde_json::from_str(&s(v)).unwrap_or(json!({}));
        Self { name: s(&r[0]), display: s(&r[1]), session: s(&r[2]), parent: s(&r[3]), brief: s(&r[4]), isolation: s(&r[5]),
               model: s(&r[6]), effort: s(&r[7]), workdir: s(&r[8]), port: i(&r[9]), pid: i(&r[10]), status: s(&r[11]),
               attempt: i(&r[12]), deadline: f(&r[13]), budget_usd: f(&r[14]), stall_s: f(&r[15]), misses: i(&r[16]),
               escalated: i(&r[17]), last_activity: f(&r[18]), created: f(&r[19]), launch: j(&r[20]), meta: j(&r[21]) }
    }
    /// The runtime agent path (`/root/<name>` under its parent) when launched as an ArcMate agent.
    pub fn agent_path(&self) -> String {
        self.launch["path"].as_str().unwrap_or("").to_string()
    }
    pub fn orch_dir(&self) -> PathBuf {
        Path::new(&self.workdir).join(".orch")
    }
    pub fn done_list(&self) -> Vec<String> {
        read_lines(&self.orch_dir().join("done.txt"))
    }
    pub fn finished(&self) -> bool {
        matches!(self.status.as_str(), "done" | "failed" | "stopped") || self.orch_dir().join("finished").exists()
    }
    pub fn summary(&self) -> Value {
        json!({"name": self.name, "display": self.display, "status": self.status, "isolation": self.isolation, "attempt": self.attempt,
               "workdir": self.workdir, "port": self.port, "pid": self.pid, "model": self.model, "deadline": self.deadline.round(),
               "budget_usd": self.budget_usd, "misses": self.misses, "done": self.done_list().len(),
               "idle_s": (super::now() - self.last_activity).max(0.0).round()})
    }
}

pub fn read_lines(p: &Path) -> Vec<String> {
    std::fs::read_to_string(p).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}
