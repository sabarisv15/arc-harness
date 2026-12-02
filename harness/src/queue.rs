//! Port of harness/queue.py: the durable task queue and scheduler (SQLite, the Python harness's own file and schema).
//! Job kinds have handlers (agent_task, ingest, consolidate_memory); schedules are one-shot (run_at) or every_s;
//! watch folders add a job per new file.
//!
//! Fix over Python (Q1): a job whose payload cannot be read is marked failed; Python's get() raised outside the
//! handler's try, so the job stayed "running" until the next restart.

use crate::events::bus;
use crate::sqlite::{Db, Val};
use crate::trajectory::now_s;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const MIN_EVERY_S: f64 = 60.0;

pub type HandlerFuture = Pin<Box<dyn Future<Output = Result<Value, String>> + Send>>;
pub type Handler = Arc<dyn Fn(Value) -> HandlerFuture + Send + Sync>;

/// None stays None; anything else must be a finite number that is not negative (a bool is not a number).
pub fn number(v: &Value, name: &str) -> Result<Option<f64>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.is_finite() && f >= 0.0 => Ok(Some(f)),
            _ => Err(format!("{name} must be a number of seconds (not negative), got {}", crate::llm::py_dumps(v))),
        },
        other => Err(format!("{name} must be a number of seconds (not negative), got {}", py_repr(other))),
    }
}

fn py_repr(v: &Value) -> String {
    match v {
        Value::String(s) => crate::pystr::repr(s),
        Value::Bool(b) => if *b { "True".into() } else { "False".into() },
        other => crate::llm::py_dumps(other),
    }
}

fn new_id(n: usize) -> String {
    uuid::Uuid::new_v4().simple().to_string()[..n].to_string()
}

pub struct Queue {
    pub db_path: String,
    db: Mutex<Db>,
    handlers: Mutex<HashMap<String, Handler>>,
    running: AtomicBool,
}

fn txt(v: &Val) -> Value {
    v.to_json()
}

impl Queue {
    pub fn open(db_path: &str) -> Result<Arc<Self>, String> {
        if let Some(p) = Path::new(db_path).parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let db = Db::open(db_path)?;
        db.query("PRAGMA journal_mode=WAL", &[])?;
        db.exec_batch("CREATE TABLE IF NOT EXISTS jobs(
            id TEXT PRIMARY KEY, kind TEXT, payload TEXT, status TEXT, run_at REAL, every_s REAL,
            created REAL, started REAL, finished REAL, attempts INTEGER DEFAULT 0, result TEXT, error TEXT, owner TEXT);
            CREATE TABLE IF NOT EXISTS watches(
            id TEXT PRIMARY KEY, folder TEXT, pattern TEXT, kind TEXT, payload TEXT, seen TEXT);")?;
        let cols: Vec<String> = db.query("PRAGMA table_info(jobs)", &[])?.iter().filter_map(|r| r[1].as_str().map(String::from)).collect();
        for (col, typ) in [("series", "TEXT"), ("due", "REAL")] {
            if !cols.iter().any(|c| c == col) {
                db.exec_batch(&format!("ALTER TABLE jobs ADD COLUMN {col} {typ}"))?;
            }
        }
        // occurrences re-inserted before 2026-11-10 lost their owner ("scheduler"): give them their payload's user
        for r in db.query("SELECT id, payload FROM jobs WHERE owner='scheduler'", &[])? {
            let user = r[1].as_str().and_then(|p| serde_json::from_str::<Value>(p).ok())
                .and_then(|v| v.get("user").and_then(Value::as_str).map(String::from)).filter(|u| !u.is_empty());
            if let Some(u) = user {
                db.execute("UPDATE jobs SET owner=? WHERE id=?", &[u.into(), r[0].clone()])?;
            }
        }
        Ok(Arc::new(Self { db_path: db_path.into(), db: Mutex::new(db), handlers: Mutex::new(HashMap::new()), running: AtomicBool::new(false) }))
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// run_at: Unix time of the (first) run, default now; every_s: repeat interval. Both must be numbers.
    pub fn add(&self, kind: &str, payload: &Value, run_at: &Value, every_s: &Value, owner: &str) -> Result<String, String> {
        let run_at = number(run_at, "run_at")?.filter(|x| *x != 0.0).unwrap_or_else(now_s);
        let every_s = number(every_s, "every_s")?.filter(|x| *x != 0.0);
        // CC2-27-22: at most 50 scheduled tasks are waiting per owner
        let waiting = self.db().query("SELECT COUNT(*) AS n FROM jobs WHERE owner=? AND status='pending'", &[owner.into()])
            .ok().and_then(|r| r.first().and_then(|row| match row.first() { Some(crate::sqlite::Val::Int(n)) => Some(*n), _ => None })).unwrap_or(0);
        if waiting >= MAX_WAITING_JOBS {
            return Err(format!("ValueError: {waiting} scheduled tasks are already waiting; the limit is {MAX_WAITING_JOBS}. Cancel one first."));
        }
        let jid = new_id(10);
        self.db().execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner, series, due) VALUES (?,?,?,?,?,?,?,?,?,?)",
            &[jid.clone().into(), kind.into(), crate::llm::py_dumps(payload).into(), "pending".into(), run_at.into(), every_s.into(),
              now_s().into(), owner.into(), every_s.map(|_| jid.clone()).into(), run_at.into()])?;
        Ok(jid)
    }

    pub fn add_watch(&self, folder: &str, pattern: &str, kind: &str, payload: &Value) -> Result<String, String> {
        let wid = new_id(8);
        self.db().execute("INSERT INTO watches(id, folder, pattern, kind, payload, seen) VALUES (?,?,?,?,?,?)",
            &[wid.clone().into(), folder.into(), pattern.into(), kind.into(), crate::llm::py_dumps_ascii(payload).into(), "[]".into()])?;
        Ok(wid)
    }

    /// Cancel a job that has not started and, for a recurring job, its whole series (jid may be any occurrence).
    pub fn cancel(&self, jid: &str, owner: Option<&str>) -> bool {
        let db = self.db();
        let Ok(rows) = db.query("SELECT series, owner FROM jobs WHERE id=?", &[jid.into()]) else { return false };
        let Some(row) = rows.into_iter().next() else { return false };
        if owner.is_some_and(|o| row[1].as_str() != Some(o)) {
            return false;
        }
        let series = row[0].as_str().filter(|s| !s.is_empty()).unwrap_or(jid).to_string();
        let mut n = db.execute("UPDATE jobs SET status='cancelled' WHERE (id=? OR series=?) AND status IN ('pending','scheduled')",
                               &[jid.into(), series.clone().into()]).unwrap_or(0);
        n += db.execute("UPDATE jobs SET every_s=NULL WHERE (id=? OR series=?) AND status='running' AND every_s IS NOT NULL",
                        &[jid.into(), series.into()]).unwrap_or(0);
        n > 0
    }

    /// APP-37-09: pause (pending -> paused) or resume (paused -> pending) a job and the rest of its series; owner-checked
    /// like cancel. A paused job is not picked up, because only pending jobs run.
    pub fn set_paused(&self, jid: &str, owner: Option<&str>, pause: bool) -> bool {
        let db = self.db();
        let Ok(rows) = db.query("SELECT series, owner FROM jobs WHERE id=?", &[jid.into()]) else { return false };
        let Some(row) = rows.into_iter().next() else { return false };
        if owner.is_some_and(|o| row[1].as_str() != Some(o)) {
            return false;
        }
        let series = row[0].as_str().filter(|s| !s.is_empty()).unwrap_or(jid).to_string();
        let (from, to) = if pause { ("pending", "paused") } else { ("paused", "pending") };
        db.execute(&format!("UPDATE jobs SET status='{to}' WHERE (id=? OR series=?) AND status='{from}'"), &[jid.into(), series.into()])
            .unwrap_or(0) > 0
    }

    /// APP-37-09: run a pending job now (its run time set to now); owner-checked.
    pub fn run_now(&self, jid: &str, owner: Option<&str>) -> bool {
        let db = self.db();
        let Ok(rows) = db.query("SELECT owner FROM jobs WHERE id=? AND status='pending'", &[jid.into()]) else { return false };
        let Some(row) = rows.into_iter().next() else { return false };
        if owner.is_some_and(|o| row[0].as_str() != Some(o)) {
            return false;
        }
        db.execute("UPDATE jobs SET run_at=? WHERE id=? AND status='pending'", &[now_s().into(), jid.into()]).unwrap_or(0) > 0
    }

    /// Newest first; with owner, only that owner's jobs.
    pub fn list(&self, limit: i64, owner: Option<&str>) -> Vec<Value> {
        const COLS: [&str; 10] = ["id", "kind", "status", "run_at", "every_s", "attempts", "error", "owner", "created", "series"];
        let (where_, args): (&str, Vec<Val>) = match owner {
            Some(o) => ("WHERE owner=? ", vec![o.into(), limit.into()]),
            None => ("", vec![limit.into()]),
        };
        self.db().query(&format!("SELECT {} FROM jobs {where_}ORDER BY created DESC LIMIT ?", COLS.join(", ")), &args).unwrap_or_default()
            .into_iter().map(|r| Value::Object(COLS.iter().zip(r.iter()).map(|(k, v)| (k.to_string(), txt(v))).collect())).collect()
    }

    pub fn get(&self, jid: &str) -> Option<Map<String, Value>> {
        const COLS: [&str; 12] = ["id", "kind", "payload", "status", "run_at", "every_s", "attempts", "result", "error", "owner", "series", "due"];
        let r = self.db().query(&format!("SELECT {} FROM jobs WHERE id=?", COLS.join(", ")), &[jid.into()]).ok()?.into_iter().next()?;
        let mut d: Map<String, Value> = COLS.iter().zip(r.iter()).map(|(k, v)| (k.to_string(), txt(v))).collect();
        let p = d.get("payload").and_then(Value::as_str).filter(|p| !p.is_empty()).unwrap_or("{}").to_string();
        d.insert("payload".into(), serde_json::from_str(&p).unwrap_or(Value::Null));
        Some(d)
    }

    pub fn register(&self, kind: &str, h: Handler) {
        self.handlers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(kind.into(), h);
    }

    pub fn has_handler(&self, kind: &str) -> bool {
        self.handlers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(kind)
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// One poll: watch folders, then claim and start the due jobs (at most available semaphore permits).
    /// RDT-10: acquires semaphore permits BEFORE claiming jobs in SQLite so jobs are never stuck in `running` waiting on permits.
    pub fn poll_once(self: &Arc<Self>, concurrency: usize, sem: &Arc<tokio::sync::Semaphore>) -> Vec<tokio::task::JoinHandle<()>> {
        self.poll_watches();
        let avail = sem.available_permits().min(concurrency);
        if avail == 0 {
            return vec![];
        }
        let now = now_s();
        let ids: Vec<String> = self.db().query("SELECT id FROM jobs WHERE status='pending' AND run_at<=? ORDER BY run_at LIMIT ?",
                                               &[now.into(), avail.into()]).unwrap_or_default()
            .into_iter().filter_map(|r| r[0].as_str().map(String::from)).collect();
        let mut started = vec![];
        for jid in ids {
            let Ok(permit) = sem.clone().try_acquire_owned() else {
                break;
            };
            let claimed = self.db().execute("UPDATE jobs SET status='running', started=?, attempts=attempts+1 WHERE id=? AND status='pending'",
                                            &[now.into(), jid.clone().into()]).unwrap_or(0);
            if claimed != 1 {
                drop(permit);
                continue; // claimed by another poller already
            }
            let me = self.clone();
            started.push(tokio::spawn(async move {
                let _permit = permit;
                me.run_one_claimed(&jid).await;
            }));
        }
        started
    }

    pub async fn run_forever(self: Arc<Self>, poll_s: f64, concurrency: usize) {
        self.running.store(true, Ordering::SeqCst);
        // a job still marked running was cut off by a restart: run it again (its attempt is already counted)
        let _ = self.db().execute("UPDATE jobs SET status='pending', run_at=? WHERE status='running'", &[now_s().into()]);
        let sem = Arc::new(tokio::sync::Semaphore::new(concurrency.max(1)));
        while self.running.load(Ordering::SeqCst) {
            self.poll_once(concurrency, &sem);
            tokio::time::sleep(std::time::Duration::from_secs_f64(poll_s)).await;
        }
    }

    fn series_cancelled(&self, jid: &str) -> bool {
        match self.db().query("SELECT every_s FROM jobs WHERE id=?", &[jid.into()]).ok().and_then(|r| r.into_iter().next()) {
            None => true,
            Some(r) => r[0].is_null(),
        }
    }

    pub async fn run_one(&self, jid: &str, sem: &tokio::sync::Semaphore) {
        let _permit = sem.acquire().await;
        self.run_one_claimed(jid).await;
    }

    async fn run_one_claimed(&self, jid: &str) {
        let Some(job) = self.get(jid) else { return };
        let kind = job["kind"].as_str().unwrap_or("").to_string();
        let attempts = job["attempts"].as_i64().unwrap_or(0);
        let every = job["every_s"].as_f64().filter(|e| *e != 0.0);
        let h = self.handlers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&kind).cloned();
        bus().emit("queue", "job_start", crate::data!("id" => jid, "kind" => kind.clone()));
        let res = if job["payload"].is_null() {
            Err("ValueError: the job's payload is not valid JSON".to_string())
        } else {
            match h {
                None => Err(format!("RuntimeError: no handler for kind {kind}")),
                Some(h) => h(job["payload"].clone()).await,
            }
        };
        let status = match res {
            Ok(v) => {
                let text: String = crate::llm::py_dumps(&v).chars().take(20000).collect();
                let _ = self.db().execute("UPDATE jobs SET status='done', finished=?, result=? WHERE id=?", &[now_s().into(), text.into(), jid.into()]);
                bus().emit("queue", "job_done", crate::data!("id" => jid, "kind" => kind.clone()));
                "done"
            }
            Err(e) => {
                let mut status = if attempts < 3 && !job["payload"].is_null() { "pending" } else { "failed" };
                if every.is_some() && self.series_cancelled(jid) {
                    status = "cancelled";
                }
                let now = now_s();
                let _ = self.db().execute("UPDATE jobs SET status=?, finished=?, error=?, run_at=? WHERE id=?",
                                          &[status.into(), now.into(), e.clone().into(), (now + 60.0 * attempts as f64).into(), jid.into()]);
                bus().emit("queue", "job_error", crate::data!("id" => jid, "kind" => kind.clone(), "error" => e.chars().take(300).collect::<String>()));
                status
            }
        };
        // the next occurrence once this one is finished for good, planned from this one's planned time
        if let Some(every) = every {
            // W047-33: a run that failed for good records the failure and pauses the schedule (no next run)
            if status == "failed" {
                bus().emit("queue", "job_paused", crate::data!("id" => jid, "kind" => kind.clone()));
            }
            if status != "pending" && status != "failed" && !self.series_cancelled(jid) {
                let now = now_s();
                let base = job["due"].as_f64().filter(|d| *d != 0.0).or(job["run_at"].as_f64().filter(|d| *d != 0.0)).unwrap_or(now);
                let mut nxt = base + every;
                if nxt <= now {
                    nxt += (((now - nxt) / every).floor() + 1.0) * every;
                }
                let series = job["series"].as_str().filter(|s| !s.is_empty()).unwrap_or(jid).to_string();
                let owner = job["owner"].as_str().filter(|s| !s.is_empty()).unwrap_or("local").to_string();
                let _ = self.db().execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner, series, due) VALUES (?,?,?,?,?,?,?,?,?,?)",
                    &[new_id(10).into(), kind.into(), crate::llm::py_dumps_ascii(&job["payload"]).into(), "pending".into(), nxt.into(), every.into(),
                      now.into(), owner.into(), series.into(), nxt.into()]);
            }
        }
    }

    fn poll_watches(&self) {
        let rows = self.db().query("SELECT id, folder, pattern, kind, payload, seen FROM watches", &[]).unwrap_or_default();
        for r in rows {
            let (wid, folder, pattern, kind) = (r[0].as_str().unwrap_or(""), r[1].as_str().unwrap_or(""), r[2].as_str().unwrap_or("*"), r[3].as_str().unwrap_or(""));
            let mut seen: Vec<String> = r[5].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
            let p = Path::new(folder);
            if !p.exists() {
                continue;
            }
            let mut new: Vec<String> = glob_files(p, pattern).into_iter().filter(|f| !seen.contains(f)).collect();
            new.sort();
            for f in new.iter().take(20) {
                let mut pl: Value = r[4].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(json!({}));
                if let Value::Object(o) = &mut pl {
                    o.insert("file".into(), json!(f));
                }
                let _ = self.add(kind, &pl, &Value::Null, &Value::Null, &format!("watch:{wid}"));
                seen.push(f.clone());
            }
            if !new.is_empty() {
                seen.sort();
                let keep = seen[seen.len().saturating_sub(5000)..].to_vec();
                let _ = self.db().execute("UPDATE watches SET seen=? WHERE id=?", &[crate::llm::py_dumps_ascii(&json!(keep)).into(), wid.into()]);
            }
        }
    }
}

/// Files under `root` matching a glob pattern (`*` / `?` within a name, `**` across folders), as full paths.
/// RDT-11: skips symlinks and enforces max depth (16) and file cap (10,000) to avoid symlink loops or DoS.
fn glob_files(root: &Path, pattern: &str) -> Vec<String> {
    const MAX_GLOB_DEPTH: usize = 16;
    const MAX_GLOB_FILES: usize = 10_000;
    let rx = crate::skills::glob_re(pattern);
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        if out.len() >= MAX_GLOB_FILES {
            break;
        }
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if out.len() >= MAX_GLOB_FILES {
                break;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let p = e.path();
            if ft.is_dir() {
                if depth < MAX_GLOB_DEPTH && (pattern.contains("**") || pattern.contains('/')) {
                    stack.push((p, depth + 1));
                }
            } else if ft.is_file() {
                if let Ok(rel) = p.strip_prefix(root) {
                    if rx.is_match(&rel.to_string_lossy().replace('\\', "/")) {
                        out.push(p.display().to_string());
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;

/// CC2-27-22: the most scheduled tasks one owner may have waiting.
pub const MAX_WAITING_JOBS: i64 = 50;
