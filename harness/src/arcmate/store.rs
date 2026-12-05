//! ArcMate's durable state: one SQLite file (`<home>/arcmate.sqlite`, through the harness's run-time-loaded SQLite,
//! sqlite.rs) plus plain files (wiki pages, artifacts, secrets). Everything a restart needs is here: sessions, the
//! user-facing message channel, agents and their mail, plans, memory, automations, artifacts, usage, diagnostics.

use crate::sqlite::{Db, Row, Val};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS sessions (id TEXT PRIMARY KEY, title TEXT, project TEXT DEFAULT '', model TEXT DEFAULT '',
  created REAL, updated REAL, status TEXT DEFAULT 'idle');
CREATE TABLE IF NOT EXISTS messages (id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT, role TEXT, kind TEXT,
  text TEXT, files TEXT DEFAULT '[]', ts REAL);
CREATE INDEX IF NOT EXISTS messages_s ON messages(session, id);
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(text, session UNINDEXED, role UNINDEXED, mid UNINDEXED);
CREATE TABLE IF NOT EXISTS agents (session TEXT, path TEXT, parent TEXT, orch_sid TEXT, task TEXT, status TEXT,
  model TEXT DEFAULT '', effort TEXT DEFAULT '', workdir TEXT, created REAL, updated REAL, PRIMARY KEY (session, path));
CREATE TABLE IF NOT EXISTS mail (id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT, to_path TEXT, from_path TEXT,
  priority TEXT, kind TEXT, text TEXT, delivered INTEGER DEFAULT 0, ts REAL);
CREATE INDEX IF NOT EXISTS mail_to ON mail(session, to_path, delivered);
CREATE TABLE IF NOT EXISTS plans (session TEXT, path TEXT, plan TEXT, explanation TEXT, updated REAL,
  PRIMARY KEY (session, path));
CREATE TABLE IF NOT EXISTS memories (id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT DEFAULT 'user', kind TEXT,
  title TEXT, body TEXT, tags TEXT DEFAULT '', pinned INTEGER DEFAULT 0, source TEXT DEFAULT '', created REAL, updated REAL);
CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(title, body, tags, mid UNINDEXED);
CREATE TABLE IF NOT EXISTS wiki (slug TEXT PRIMARY KEY, scope TEXT DEFAULT 'user', title TEXT, summary TEXT, updated REAL);
CREATE VIRTUAL TABLE IF NOT EXISTS wiki_fts USING fts5(title, body, slug UNINDEXED);
CREATE TABLE IF NOT EXISTS automations (id TEXT PRIMARY KEY, session TEXT, agent TEXT DEFAULT '/root', kind TEXT,
  spec TEXT, prompt TEXT, next_run REAL, last_run REAL DEFAULT 0, enabled INTEGER DEFAULT 1, runs INTEGER DEFAULT 0,
  created REAL, meta TEXT DEFAULT '{}');
CREATE TABLE IF NOT EXISTS artifacts (id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT, name TEXT, version INTEGER,
  path TEXT, mime TEXT, size INTEGER, preview TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS credentials (name TEXT PRIMARY KEY, description TEXT, env TEXT, hosts TEXT DEFAULT '',
  created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS usage (id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT, agent TEXT, model TEXT,
  prompt INTEGER, completion INTEGER, cached INTEGER, tool_calls INTEGER, steps INTEGER, cost REAL, ts REAL,
  cache_write INTEGER DEFAULT 0, kind TEXT DEFAULT 'call', wall REAL DEFAULT 0, note TEXT DEFAULT '');
CREATE TABLE IF NOT EXISTS diagnostics (id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT, kind TEXT, detail TEXT, ts REAL);
CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE IF NOT EXISTS trace (id INTEGER PRIMARY KEY AUTOINCREMENT, session TEXT, sid TEXT, type TEXT, data TEXT, ts REAL);
CREATE INDEX IF NOT EXISTS trace_s ON trace(session, id);
"#;

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub struct Store {
    pub home: PathBuf,
    db: Mutex<Db>,
}

pub fn s(v: &Val) -> String {
    match v {
        Val::Text(t) => t.clone(),
        Val::Int(i) => i.to_string(),
        Val::Real(f) => f.to_string(),
        _ => String::new(),
    }
}

pub fn val_json(v: &Val) -> Value {
    match v {
        Val::Text(t) => json!(t),
        Val::Int(i) => json!(i),
        Val::Real(f) => json!(f),
        _ => Value::Null,
    }
}

fn f(v: &Val) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

pub fn i(v: &Val) -> i64 {
    v.as_i64().unwrap_or(0)
}

/// FTS5 query from free text: each word quoted (no operator injection), OR-joined.
pub fn fts_query(q: &str) -> String {
    let words: Vec<String> = q.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.chars().count() > 1)
        .take(12).map(|w| format!("\"{}\"", w.to_lowercase())).collect();
    words.join(" OR ")
}

impl Store {
    pub fn open(home: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
        for d in ["wiki", "files", "secrets", "workspaces", "sites", "skills", "outbox", "plugins"] {
            let _ = std::fs::create_dir_all(home.join(d));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(home.join("secrets"), std::fs::Permissions::from_mode(0o700));
        }
        let db = Db::open(&home.join("arcmate.sqlite").display().to_string())?;
        db.exec_batch("PRAGMA journal_mode=WAL;")?;
        db.exec_batch(SCHEMA)?;
        let st = Self { home: home.to_path_buf(), db: Mutex::new(db) };
        super::durable::init(&st);
        Ok(st)
    }

    /// Run a batch of SQL statements (extension schemas).
    pub fn exec_batch(&self, sql: &str) -> Result<(), String> {
        self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner).exec_batch(sql).map(|_| ())
    }

    pub fn q(&self, sql: &str, p: &[Val]) -> Result<Vec<Row>, String> {
        self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner).query(sql, p)
    }

    pub fn x(&self, sql: &str, p: &[Val]) -> Result<i64, String> {
        self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner).execute(sql, p)
    }

    fn insert(&self, sql: &str, p: &[Val]) -> Result<i64, String> {
        let db = self.db.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        db.execute(sql, p)?;
        Ok(db.last_insert_rowid())
    }

    // ------------------------------------------------------------------ kv
    pub fn kv_get(&self, k: &str) -> Option<String> {
        self.q("SELECT v FROM kv WHERE k=?", &[k.into()]).ok()?.first().map(|r| s(&r[0]))
    }
    pub fn kv_del(&self, k: &str) {
        let _ = self.x("DELETE FROM kv WHERE k=?", &[k.into()]);
    }

    pub fn kv_set(&self, k: &str, v: &str) {
        let _ = self.x("INSERT INTO kv(k,v) VALUES(?,?) ON CONFLICT(k) DO UPDATE SET v=excluded.v", &[k.into(), v.into()]);
    }

    // ------------------------------------------------------------------ sessions + user channel
    pub fn ensure_session(&self, id: &str, project: &str, model: &str) {
        let t = now();
        let _ = self.x("INSERT OR IGNORE INTO sessions(id,title,project,model,created,updated) VALUES(?,?,?,?,?,?)",
                       &[id.into(), "".into(), project.into(), model.into(), t.into(), t.into()]);
    }
    pub fn session_exists(&self, id: &str) -> bool {
        self.q("SELECT 1 FROM sessions WHERE id=?", &[id.into()]).map(|r| !r.is_empty()).unwrap_or(false)
    }
    pub fn set_session(&self, id: &str, field: &str, v: &str) {
        if matches!(field, "title" | "status" | "model" | "project") {
            let _ = self.x(&format!("UPDATE sessions SET {field}=?, updated=? WHERE id=?"), &[v.into(), now().into(), id.into()]);
        }
    }
    pub fn session(&self, id: &str) -> Option<Value> {
        let r = self.q("SELECT id,title,project,model,created,updated,status FROM sessions WHERE id=?", &[id.into()]).ok()?;
        r.first().map(|r| json!({"id": s(&r[0]), "title": s(&r[1]), "project": s(&r[2]), "model": s(&r[3]),
                                 "created": f(&r[4]), "updated": f(&r[5]), "status": s(&r[6])}))
    }
    pub fn sessions(&self, limit: i64) -> Vec<Value> {
        self.q("SELECT id,title,project,model,created,updated,status FROM sessions ORDER BY updated DESC LIMIT ?", &[limit.into()])
            .unwrap_or_default().iter().map(|r| json!({"id": s(&r[0]), "title": s(&r[1]), "project": s(&r[2]),
                "model": s(&r[3]), "created": f(&r[4]), "updated": f(&r[5]), "status": s(&r[6])})).collect()
    }
    pub fn delete_session(&self, id: &str) {
        for t in ["messages", "agents", "mail", "plans", "artifacts"] {
            let _ = self.x(&format!("DELETE FROM {t} WHERE session=?"), &[id.into()]);
        }
        let _ = self.x("DELETE FROM messages_fts WHERE session=?", &[id.into()]);
        let _ = self.x("DELETE FROM automations WHERE session=?", &[id.into()]);
        let _ = self.x("DELETE FROM sessions WHERE id=?", &[id.into()]);
    }

    /// One message on the user channel. kind: user | update | final | question | notice
    pub fn add_message(&self, session: &str, role: &str, kind: &str, text: &str, files: &[Value]) -> i64 {
        let fj = Value::Array(files.to_vec()).to_string();
        let id = self.insert("INSERT INTO messages(session,role,kind,text,files,ts) VALUES(?,?,?,?,?,?)",
                             &[session.into(), role.into(), kind.into(), text.into(), fj.into(), now().into()]).unwrap_or(0);
        let _ = self.x("INSERT INTO messages_fts(text,session,role,mid) VALUES(?,?,?,?)",
                       &[text.into(), session.into(), role.into(), id.into()]);
        let _ = self.x("UPDATE sessions SET updated=? WHERE id=?", &[now().into(), session.into()]);
        id
    }
    pub fn messages(&self, session: &str, after: i64) -> Vec<Value> {
        self.q("SELECT id,role,kind,text,files,ts FROM messages WHERE session=? AND id>? ORDER BY id", &[session.into(), after.into()])
            .unwrap_or_default().iter().map(|r| json!({"id": i(&r[0]), "role": s(&r[1]), "kind": s(&r[2]), "text": s(&r[3]),
                "files": serde_json::from_str::<Value>(&s(&r[4])).unwrap_or(json!([])), "ts": f(&r[5])})).collect()
    }
    /// Conversation-history search across every session (FTS5 bm25).
    pub fn search_history(&self, query: &str, exclude_session: Option<&str>, limit: i64) -> Vec<Value> {
        let fq = fts_query(query);
        if fq.is_empty() {
            return vec![];
        }
        self.q("SELECT session, role, mid, snippet(messages_fts, 0, '[', ']', ' … ', 24) FROM messages_fts WHERE messages_fts MATCH ? \
                ORDER BY bm25(messages_fts) LIMIT ?", &[fq.into(), (limit * 2).into()]).unwrap_or_default().iter()
            .filter(|r| exclude_session.is_none_or(|x| s(&r[0]) != x)).take(limit as usize)
            .map(|r| json!({"session": s(&r[0]), "role": s(&r[1]), "message_id": i(&r[2]), "snippet": s(&r[3])})).collect()
    }

    // ------------------------------------------------------------------ agents + mail
    #[allow(clippy::too_many_arguments)]
    pub fn put_agent(&self, session: &str, path: &str, parent: &str, orch_sid: &str, task: &str, status: &str, model: &str,
                     effort: &str, workdir: &str) {
        let t = now();
        let _ = self.x("INSERT INTO agents(session,path,parent,orch_sid,task,status,model,effort,workdir,created,updated) \
                        VALUES(?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(session,path) DO UPDATE SET task=excluded.task, \
                        status=excluded.status, model=excluded.model, effort=excluded.effort, updated=excluded.updated",
                       &[session.into(), path.into(), parent.into(), orch_sid.into(), task.into(), status.into(), model.into(),
                         effort.into(), workdir.into(), t.into(), t.into()]);
    }
    pub fn set_agent_status(&self, session: &str, path: &str, status: &str) {
        let _ = self.x("UPDATE agents SET status=?, updated=? WHERE session=? AND path=?",
                       &[status.into(), now().into(), session.into(), path.into()]);
    }
    pub fn agents(&self, session: &str) -> Vec<Value> {
        self.q("SELECT path,parent,orch_sid,task,status,model,effort,workdir,updated FROM agents WHERE session=? ORDER BY created",
               &[session.into()]).unwrap_or_default().iter().map(|r| json!({"path": s(&r[0]), "parent": s(&r[1]),
                "orch_sid": s(&r[2]), "task": s(&r[3]), "status": s(&r[4]), "model": s(&r[5]), "effort": s(&r[6]),
                "workdir": s(&r[7]), "updated": f(&r[8])})).collect()
    }
    pub fn add_mail(&self, session: &str, to: &str, from: &str, priority: &str, kind: &str, text: &str) -> i64 {
        self.insert("INSERT INTO mail(session,to_path,from_path,priority,kind,text,ts) VALUES(?,?,?,?,?,?,?)",
                    &[session.into(), to.into(), from.into(), priority.into(), kind.into(), text.into(), now().into()]).unwrap_or(0)
    }
    pub fn pending_mail(&self, session: &str, to: &str) -> Vec<Value> {
        self.q("SELECT id,from_path,priority,kind,text,ts FROM mail WHERE session=? AND to_path=? AND delivered=0 ORDER BY id",
               &[session.into(), to.into()]).unwrap_or_default().iter().map(|r| json!({"id": i(&r[0]), "from": s(&r[1]),
                "priority": s(&r[2]), "kind": s(&r[3]), "text": s(&r[4]), "ts": f(&r[5])})).collect()
    }
    pub fn mark_delivered(&self, ids: &[i64]) {
        for id in ids {
            let _ = self.x("UPDATE mail SET delivered=1 WHERE id=?", &[(*id).into()]);
        }
    }
    /// Sessions with mail nobody took (resume after a restart).
    pub fn sessions_with_pending_mail(&self) -> Vec<(String, String)> {
        self.q("SELECT DISTINCT session, to_path FROM mail WHERE delivered=0", &[]).unwrap_or_default().iter()
            .map(|r| (s(&r[0]), s(&r[1]))).collect()
    }

    // ------------------------------------------------------------------ plans
    pub fn set_plan(&self, session: &str, path: &str, plan: &Value, explanation: &str) {
        let _ = self.x("INSERT INTO plans(session,path,plan,explanation,updated) VALUES(?,?,?,?,?) ON CONFLICT(session,path) \
                        DO UPDATE SET plan=excluded.plan, explanation=excluded.explanation, updated=excluded.updated",
                       &[session.into(), path.into(), plan.to_string().into(), explanation.into(), now().into()]);
    }
    pub fn plan(&self, session: &str, path: &str) -> Option<Value> {
        let r = self.q("SELECT plan, explanation FROM plans WHERE session=? AND path=?", &[session.into(), path.into()]).ok()?;
        r.first().map(|r| json!({"plan": serde_json::from_str::<Value>(&s(&r[0])).unwrap_or(json!([])), "explanation": s(&r[1])}))
    }

    // ------------------------------------------------------------------ memory records
    pub fn add_memory(&self, scope: &str, kind: &str, title: &str, body: &str, tags: &str, pinned: bool, source: &str) -> i64 {
        let t = now();
        let id = self.insert("INSERT INTO memories(scope,kind,title,body,tags,pinned,source,created,updated) VALUES(?,?,?,?,?,?,?,?,?)",
                             &[scope.into(), kind.into(), title.into(), body.into(), tags.into(), (pinned as i64).into(),
                               source.into(), t.into(), t.into()]).unwrap_or(0);
        let _ = self.x("INSERT INTO memories_fts(title,body,tags,mid) VALUES(?,?,?,?)", &[title.into(), body.into(), tags.into(), id.into()]);
        id
    }
    pub fn update_memory(&self, id: i64, title: Option<&str>, body: Option<&str>, tags: Option<&str>, pinned: Option<bool>) -> bool {
        let Some(cur) = self.memory(id) else { return false };
        let g = |k: &str| cur[k].as_str().unwrap_or("").to_string();
        let (t, b, tg) = (title.map(String::from).unwrap_or(g("title")), body.map(String::from).unwrap_or(g("body")),
                          tags.map(String::from).unwrap_or(g("tags")));
        let p = pinned.unwrap_or(cur["pinned"].as_bool().unwrap_or(false));
        let _ = self.x("UPDATE memories SET title=?, body=?, tags=?, pinned=?, updated=? WHERE id=?",
                       &[t.clone().into(), b.clone().into(), tg.clone().into(), (p as i64).into(), now().into(), id.into()]);
        let _ = self.x("DELETE FROM memories_fts WHERE mid=?", &[id.into()]);
        let _ = self.x("INSERT INTO memories_fts(title,body,tags,mid) VALUES(?,?,?,?)", &[t.into(), b.into(), tg.into(), id.into()]);
        true
    }
    pub fn delete_memory(&self, id: i64) -> bool {
        let _ = self.x("DELETE FROM memories_fts WHERE mid=?", &[id.into()]);
        self.x("DELETE FROM memories WHERE id=?", &[id.into()]).unwrap_or(0) > 0
    }
    fn mem_row(r: &Row) -> Value {
        json!({"id": i(&r[0]), "scope": s(&r[1]), "kind": s(&r[2]), "title": s(&r[3]), "body": s(&r[4]), "tags": s(&r[5]),
               "pinned": i(&r[6]) != 0, "updated": f(&r[7])})
    }
    pub fn memory(&self, id: i64) -> Option<Value> {
        self.q("SELECT id,scope,kind,title,body,tags,pinned,updated FROM memories WHERE id=?", &[id.into()]).ok()?.first().map(Self::mem_row)
    }
    pub fn memories(&self, scopes: &[String], limit: i64) -> Vec<Value> {
        self.q("SELECT id,scope,kind,title,body,tags,pinned,updated FROM memories ORDER BY pinned DESC, updated DESC LIMIT ?",
               &[(limit * 4).into()]).unwrap_or_default().iter().map(Self::mem_row)
            .filter(|m| scopes.is_empty() || scopes.iter().any(|s| m["scope"] == json!(s))).take(limit as usize).collect()
    }
    pub fn search_memories(&self, query: &str, limit: i64) -> Vec<Value> {
        let fq = fts_query(query);
        if fq.is_empty() {
            return vec![];
        }
        let ids: Vec<i64> = self.q("SELECT mid FROM memories_fts WHERE memories_fts MATCH ? ORDER BY bm25(memories_fts) LIMIT ?",
                                   &[fq.into(), limit.into()]).unwrap_or_default().iter().map(|r| i(&r[0])).collect();
        ids.into_iter().filter_map(|id| self.memory(id)).collect()
    }

    // ------------------------------------------------------------------ wiki
    pub fn wiki_dir(&self) -> PathBuf {
        self.home.join("wiki")
    }
    pub fn wiki_put(&self, slug: &str, scope: &str, title: &str, body: &str) -> Result<(), String> {
        let p = self.wiki_dir().join(format!("{slug}.md"));
        std::fs::write(&p, format!("# {title}\n\n{body}\n")).map_err(|e| e.to_string())?;
        let summary: String = body.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(160).collect();
        self.x("INSERT INTO wiki(slug,scope,title,summary,updated) VALUES(?,?,?,?,?) ON CONFLICT(slug) DO UPDATE SET \
                scope=excluded.scope, title=excluded.title, summary=excluded.summary, updated=excluded.updated",
               &[slug.into(), scope.into(), title.into(), summary.into(), now().into()])?;
        let _ = self.x("DELETE FROM wiki_fts WHERE slug=?", &[slug.into()]);
        let _ = self.x("INSERT INTO wiki_fts(title,body,slug) VALUES(?,?,?)", &[title.into(), body.into(), slug.into()]);
        Ok(())
    }
    pub fn wiki_get(&self, slug: &str) -> Option<String> {
        std::fs::read_to_string(self.wiki_dir().join(format!("{slug}.md"))).ok()
    }
    pub fn wiki_delete(&self, slug: &str) -> bool {
        let _ = std::fs::remove_file(self.wiki_dir().join(format!("{slug}.md")));
        let _ = self.x("DELETE FROM wiki_fts WHERE slug=?", &[slug.into()]);
        self.x("DELETE FROM wiki WHERE slug=?", &[slug.into()]).unwrap_or(0) > 0
    }
    pub fn wiki_index(&self, limit: i64) -> Vec<Value> {
        self.q("SELECT slug,scope,title,summary,updated FROM wiki ORDER BY updated DESC LIMIT ?", &[limit.into()]).unwrap_or_default()
            .iter().map(|r| json!({"slug": s(&r[0]), "scope": s(&r[1]), "title": s(&r[2]), "summary": s(&r[3]), "updated": f(&r[4])}))
            .collect()
    }
    pub fn wiki_search(&self, query: &str, limit: i64) -> Vec<Value> {
        let fq = fts_query(query);
        if fq.is_empty() {
            return vec![];
        }
        self.q("SELECT slug, title, snippet(wiki_fts, 1, '[', ']', ' … ', 24) FROM wiki_fts WHERE wiki_fts MATCH ? \
                ORDER BY bm25(wiki_fts) LIMIT ?", &[fq.into(), limit.into()]).unwrap_or_default().iter()
            .map(|r| json!({"slug": s(&r[0]), "title": s(&r[1]), "snippet": s(&r[2])})).collect()
    }

    // ------------------------------------------------------------------ automations
    #[allow(clippy::too_many_arguments)]
    pub fn add_automation(&self, id: &str, session: &str, agent: &str, kind: &str, spec: &str, prompt: &str, next_run: f64,
                          meta: &Value) -> Result<(), String> {
        self.x("INSERT INTO automations(id,session,agent,kind,spec,prompt,next_run,created,meta) VALUES(?,?,?,?,?,?,?,?,?)",
               &[id.into(), session.into(), agent.into(), kind.into(), spec.into(), prompt.into(), next_run.into(),
                 now().into(), meta.to_string().into()]).map(|_| ())
    }
    fn auto_row(r: &Row) -> Value {
        json!({"id": s(&r[0]), "session": s(&r[1]), "agent": s(&r[2]), "kind": s(&r[3]), "spec": s(&r[4]), "prompt": s(&r[5]),
               "next_run": f(&r[6]), "last_run": f(&r[7]), "enabled": i(&r[8]) != 0, "runs": i(&r[9]),
               "meta": serde_json::from_str::<Value>(&s(&r[10])).unwrap_or(json!({}))})
    }
    pub fn automations(&self, session: Option<&str>) -> Vec<Value> {
        let sql = "SELECT id,session,agent,kind,spec,prompt,next_run,last_run,enabled,runs,meta FROM automations";
        match session {
            Some(sess) => self.q(&format!("{sql} WHERE session=? ORDER BY created"), &[sess.into()]),
            None => self.q(&format!("{sql} ORDER BY created"), &[]),
        }.unwrap_or_default().iter().map(Self::auto_row).collect()
    }
    pub fn automation(&self, id: &str) -> Option<Value> {
        self.q("SELECT id,session,agent,kind,spec,prompt,next_run,last_run,enabled,runs,meta FROM automations WHERE id=?",
               &[id.into()]).ok()?.first().map(Self::auto_row)
    }
    pub fn due_automations(&self, t: f64) -> Vec<Value> {
        self.q("SELECT id,session,agent,kind,spec,prompt,next_run,last_run,enabled,runs,meta FROM automations \
                WHERE enabled=1 AND kind IN ('cron','once','watch') AND next_run>0 AND next_run<=?", &[t.into()])
            .unwrap_or_default().iter().map(Self::auto_row).collect()
    }
    pub fn event_automations(&self, event: &str) -> Vec<Value> {
        self.q("SELECT id,session,agent,kind,spec,prompt,next_run,last_run,enabled,runs,meta FROM automations \
                WHERE enabled=1 AND kind='event' AND spec=?", &[event.into()]).unwrap_or_default().iter().map(Self::auto_row).collect()
    }
    pub fn automation_ran(&self, id: &str, next_run: f64, enabled: bool) {
        let _ = self.x("UPDATE automations SET last_run=?, next_run=?, enabled=?, runs=runs+1 WHERE id=?",
                       &[now().into(), next_run.into(), (enabled as i64).into(), id.into()]);
    }
    pub fn set_automation_meta(&self, id: &str, meta: &Value) {
        let _ = self.x("UPDATE automations SET meta=? WHERE id=?", &[meta.to_string().into(), id.into()]);
    }
    pub fn set_automation_enabled(&self, id: &str, on: bool) -> bool {
        self.x("UPDATE automations SET enabled=? WHERE id=?", &[(on as i64).into(), id.into()]).unwrap_or(0) > 0
    }
    pub fn delete_automation(&self, id: &str) -> bool {
        self.x("DELETE FROM automations WHERE id=?", &[id.into()]).unwrap_or(0) > 0
    }

    // ------------------------------------------------------------------ artifacts
    pub fn add_artifact(&self, session: &str, name: &str, path: &str, mime: &str, size: i64, preview: &str) -> i64 {
        let v = self.q("SELECT COALESCE(MAX(version),0) FROM artifacts WHERE session=? AND name=?", &[session.into(), name.into()])
            .ok().and_then(|r| r.first().map(|r| i(&r[0]))).unwrap_or(0) + 1;
        let _ = self.insert("INSERT INTO artifacts(session,name,version,path,mime,size,preview,ts) VALUES(?,?,?,?,?,?,?,?)",
                            &[session.into(), name.into(), v.into(), path.into(), mime.into(), size.into(), preview.into(), now().into()]);
        v
    }
    pub fn artifacts(&self, session: &str) -> Vec<Value> {
        self.q("SELECT id,name,version,path,mime,size,preview,ts FROM artifacts WHERE session=? ORDER BY id", &[session.into()])
            .unwrap_or_default().iter().map(|r| json!({"id": i(&r[0]), "name": s(&r[1]), "version": i(&r[2]), "path": s(&r[3]),
                "mime": s(&r[4]), "size": i(&r[5]), "preview": s(&r[6]), "ts": f(&r[7])})).collect()
    }
    pub fn artifact(&self, id: i64) -> Option<Value> {
        let r = self.q("SELECT id,session,name,version,path,mime FROM artifacts WHERE id=?", &[id.into()]).ok()?;
        r.first().map(|r| json!({"id": i(&r[0]), "session": s(&r[1]), "name": s(&r[2]), "version": i(&r[3]), "path": s(&r[4]),
                                 "mime": s(&r[5])}))
    }

    // ------------------------------------------------------------------ credentials (metadata only; values are files)
    pub fn put_credential(&self, name: &str, description: &str, env: &str, hosts: &str) {
        let t = now();
        let _ = self.x("INSERT INTO credentials(name,description,env,hosts,created,updated) VALUES(?,?,?,?,?,?) ON CONFLICT(name) \
                        DO UPDATE SET description=excluded.description, env=excluded.env, hosts=excluded.hosts, updated=excluded.updated",
                       &[name.into(), description.into(), env.into(), hosts.into(), t.into(), t.into()]);
    }
    pub fn credentials(&self) -> Vec<Value> {
        self.q("SELECT name,description,env,hosts,updated FROM credentials ORDER BY name", &[]).unwrap_or_default().iter()
            .map(|r| json!({"handle": format!("cred:{}", s(&r[0])), "name": s(&r[0]), "description": s(&r[1]), "env": s(&r[2]),
                            "hosts": s(&r[3]), "updated": f(&r[4])})).collect()
    }
    pub fn delete_credential(&self, name: &str) -> bool {
        self.x("DELETE FROM credentials WHERE name=?", &[name.into()]).unwrap_or(0) > 0
    }

    // ------------------------------------------------------------------ usage + diagnostics
    #[allow(clippy::too_many_arguments)]
    pub fn add_usage(&self, session: &str, agent: &str, model: &str, prompt: i64, completion: i64, cached: i64, tool_calls: i64,
                     steps: i64, cost: f64) {
        let _ = self.x("INSERT INTO usage(session,agent,model,prompt,completion,cached,tool_calls,steps,cost,ts) VALUES(?,?,?,?,?,?,?,?,?,?)",
                       &[session.into(), agent.into(), model.into(), prompt.into(), completion.into(), cached.into(),
                         tool_calls.into(), steps.into(), cost.into(), now().into()]);
    }
    /// One model call, booked by the gateway (exact provider usage).
    #[allow(clippy::too_many_arguments)]
    pub fn add_call(&self, session: &str, agent: &str, model: &str, prompt: i64, completion: i64, cached: i64, cache_write: i64,
                    cost: f64, tool_calls: i64) {
        let _ = self.x("INSERT INTO usage(session,agent,model,prompt,completion,cached,tool_calls,steps,cost,ts,cache_write,kind) \
                        VALUES(?,?,?,?,?,?,0,1,?,?,?,'call')",
                       &[session.into(), agent.into(), model.into(), prompt.into(), completion.into(), cached.into(),
                         cost.into(), now().into(), cache_write.into()]);
        let _ = tool_calls;
    }
    /// One agent turn: its tool calls and steps (tokens are in the call rows).
    pub fn add_turn(&self, session: &str, agent: &str, model: &str, tool_calls: i64, _steps: i64, wall: f64, note: &str) {
        let _ = self.x("INSERT INTO usage(session,agent,model,prompt,completion,cached,tool_calls,steps,cost,ts,kind,wall,note) \
                        VALUES(?,?,?,0,0,0,?,0,0,?,'turn',?,?)",
                       &[session.into(), agent.into(), model.into(), tool_calls.into(), now().into(), wall.into(), note.into()]);
    }
    /// Totals since `since` (unix time) for a session prefix ('' = all): tokens, cost, tool calls, model calls, turns.
    pub fn usage_totals(&self, session_prefix: &str, since: f64) -> Value {
        let r = self.q("SELECT COALESCE(SUM(prompt),0), COALESCE(SUM(completion),0), COALESCE(SUM(cached),0), COALESCE(SUM(cache_write),0), \
                        COALESCE(SUM(cost),0), COALESCE(SUM(tool_calls),0), COALESCE(SUM(kind='call'),0), COALESCE(SUM(kind='turn'),0) \
                        FROM usage WHERE session LIKE ? AND ts>=?", &[format!("{session_prefix}%").into(), since.into()]).unwrap_or_default();
        let Some(r) = r.first() else { return json!({}) };
        json!({"prompt_tokens": i(&r[0]), "completion_tokens": i(&r[1]), "cached_tokens": i(&r[2]), "cache_write_tokens": i(&r[3]),
               "cost_usd": f(&r[4]), "tool_calls": i(&r[5]), "model_calls": i(&r[6]), "turns": i(&r[7])})
    }
    pub fn model_cost(&self, model: &str) -> f64 {
        self.q("SELECT COALESCE(SUM(cost),0) FROM usage WHERE model=?", &[model.into()]).ok()
            .and_then(|r| r.first().map(|r| f(&r[0]))).unwrap_or(0.0)
    }
    pub fn usage_summary(&self, session: Option<&str>) -> Value {
        let (sql, p): (&str, Vec<Val>) = match session {
            Some(s) => ("SELECT model, SUM(prompt), SUM(completion), SUM(cached), SUM(tool_calls), SUM(steps), SUM(cost), COUNT(*) \
                         FROM usage WHERE session=? GROUP BY model", vec![s.into()]),
            None => ("SELECT model, SUM(prompt), SUM(completion), SUM(cached), SUM(tool_calls), SUM(steps), SUM(cost), COUNT(*) \
                      FROM usage GROUP BY model", vec![]),
        };
        let rows: Vec<Value> = self.q(sql, &p).unwrap_or_default().iter().map(|r| json!({"model": s(&r[0]), "prompt_tokens": i(&r[1]),
            "completion_tokens": i(&r[2]), "cached_tokens": i(&r[3]), "tool_calls": i(&r[4]), "steps": i(&r[5]),
            "cost_usd": f(&r[6]), "turns": i(&r[7])})).collect();
        json!({"by_model": rows})
    }
    pub fn session_cost(&self, session: &str) -> f64 {
        self.q("SELECT COALESCE(SUM(cost),0) FROM usage WHERE session=?", &[session.into()]).ok()
            .and_then(|r| r.first().map(|r| f(&r[0]))).unwrap_or(0.0)
    }
    pub fn add_trace(&self, session: &str, sid: &str, typ: &str, data: &str) {
        let _ = self.x("INSERT INTO trace(session,sid,type,data,ts) VALUES(?,?,?,?,?)", &[session.into(), sid.into(), typ.into(), data.into(), now().into()]);
    }
    pub fn traces(&self, session: &str, typ: &str) -> Vec<Value> {
        self.q("SELECT sid,type,data,ts FROM trace WHERE session=? AND (?='' OR type=?) ORDER BY id", &[session.into(), typ.into(), typ.into()])
            .unwrap_or_default().iter().map(|r| json!({"sid": s(&r[0]), "type": s(&r[1]),
                "data": serde_json::from_str::<Value>(&s(&r[2])).unwrap_or(Value::Null), "ts": f(&r[3])})).collect()
    }
    pub fn diag(&self, session: &str, kind: &str, detail: &str) {
        let _ = self.x("INSERT INTO diagnostics(session,kind,detail,ts) VALUES(?,?,?,?)", &[session.into(), kind.into(), detail.into(), now().into()]);
    }
    pub fn diagnostics(&self, limit: i64) -> Vec<Value> {
        self.q("SELECT session,kind,detail,ts FROM diagnostics ORDER BY id DESC LIMIT ?", &[limit.into()]).unwrap_or_default().iter()
            .map(|r| json!({"session": s(&r[0]), "kind": s(&r[1]), "detail": s(&r[2]), "ts": f(&r[3])})).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("arcmate_store_{tag}_{}", uuid::Uuid::new_v4().simple()));
        let _ = std::fs::create_dir_all(&p);
        p
    }

    #[test]
    fn messages_history_memory_wiki_roundtrip() {
        let st = Store::open(&tmp("rt")).unwrap();
        st.ensure_session("s1", "", "m");
        st.add_message("s1", "user", "user", "my favourite colour is teal", &[]);
        st.ensure_session("s2", "", "m");
        assert_eq!(st.search_history("favourite colour", Some("s2"), 5).len(), 1);
        assert_eq!(st.search_history("favourite colour", Some("s1"), 5).len(), 0);
        let id = st.add_memory("user", "preference", "Colour", "likes teal", "colour", true, "s1");
        assert_eq!(st.search_memories("teal", 5)[0]["id"], json!(id));
        assert!(st.update_memory(id, None, Some("likes navy"), None, None));
        assert!(st.search_memories("teal", 5).is_empty());
        assert_eq!(st.search_memories("navy", 5).len(), 1);
        st.wiki_put("project-x", "user", "Project X", "A Rust harness for students.").unwrap();
        assert_eq!(st.wiki_search("harness", 5)[0]["slug"], json!("project-x"));
        assert!(st.wiki_get("project-x").unwrap().contains("Rust harness"));
    }

    #[test]
    fn mail_and_artifact_versions() {
        let st = Store::open(&tmp("mail")).unwrap();
        let id = st.add_mail("s", "/root", "/root/a", "high", "report", "done");
        assert_eq!(st.pending_mail("s", "/root").len(), 1);
        st.mark_delivered(&[id]);
        assert!(st.pending_mail("s", "/root").is_empty());
        assert_eq!(st.add_artifact("s", "report.md", "/x/1", "text/markdown", 3, "abc"), 1);
        assert_eq!(st.add_artifact("s", "report.md", "/x/2", "text/markdown", 3, "abd"), 2);
    }

    #[test]
    fn fts_query_quotes_words() {
        assert_eq!(fts_query("hello \"world\" OR x"), "\"hello\" OR \"world\" OR \"or\"");
    }
}
