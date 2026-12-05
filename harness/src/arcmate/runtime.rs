//! The ArcMate runtime: sessions, the team of agents, their mailboxes and turns. Each agent (the session's /root and
//! every helper under it) is one harness `Orchestrator` — ArcMate does not have its own agent loop. What ArcMate adds
//! around the loop: a persistent identity, the user channel, mail-driven turns (user messages, helper reports,
//! automations and webhooks all arrive as mail), interrupts, a concurrency limit, durable state and resume.

use super::config::{ArcMateConfig, ModelEndpoint};
use super::prompt;
use super::store::{now, Store};
use crate::approvals::{ApprovalGate, Mode};
use crate::config::Settings;
use crate::events::bus;
use crate::orchestrator::{OrchOpts, Orchestrator, RunControl};
use crate::skills::SkillRegistry;
use crate::tools::ToolRegistry;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::{Notify, Semaphore};

static RT: OnceLock<Arc<Runtime>> = OnceLock::new();

/// The process's runtime (set once by `Runtime::start`).
pub fn rt() -> Option<&'static Arc<Runtime>> {
    RT.get()
}

pub struct Agent {
    pub session: String,
    pub path: String,
    pub parent: String,
    pub orch_sid: String,
    pub name: Mutex<String>,
    pub task: Mutex<String>,
    pub model: String,
    pub effort: String,
    pub workdir: String,
    pub status: Mutex<String>,
    orch: tokio::sync::Mutex<Option<Orchestrator>>,
    control: Mutex<Option<Arc<RunControl>>>,
    wake: Notify,
    cancel: Notify,
    pub busy: AtomicBool,
    /// this turn already mailed the parent (so the final answer is not mailed twice)
    pub mailed_parent: AtomicBool,
    /// this turn already sent the user a `final` message
    pub sent_final: AtomicBool,
    pub turns: AtomicI64,
    pub tool_calls: AtomicI64,
    pub tokens: AtomicI64,
    pub last_result: Mutex<String>,
    pub closed: AtomicBool,
    tctx: Mutex<Option<Arc<crate::tools::ToolContext>>>,
    pub created: f64,
}

impl Agent {
    pub fn tool_context(&self) -> Option<Arc<crate::tools::ToolContext>> {
        self.tctx.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
    pub fn is_root(&self) -> bool {
        self.path == "/root"
    }
    pub fn status(&self) -> String {
        self.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
    fn set_status(&self, st: &Store, s: &str) {
        *self.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = s.into();
        st.set_agent_status(&self.session, &self.path, s);
    }
    pub fn summary(&self) -> Value {
        json!({"path": self.path, "name": *self.name.lock().unwrap_or_else(std::sync::PoisonError::into_inner),
               "status": self.status(), "parent": self.parent, "model": self.model, "effort": self.effort,
               "workdir": self.workdir, "turns": self.turns.load(Ordering::Relaxed),
               "tool_calls": self.tool_calls.load(Ordering::Relaxed), "tokens": self.tokens.load(Ordering::Relaxed),
               "task": self.task.lock().unwrap_or_else(std::sync::PoisonError::into_inner).chars().take(200).collect::<String>()})
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpawnOpts {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub isolated: Option<bool>,
    pub name: Option<String>,
    pub attachments: Vec<String>,
}

pub struct Runtime {
    pub cfg: ArcMateConfig,
    pub base: Arc<Settings>,
    pub store: Arc<Store>,
    pub gate: Arc<ApprovalGate>,
    pub registry: Arc<ToolRegistry>,
    agents: Mutex<HashMap<String, Arc<Agent>>>,
    sem: Arc<Semaphore>,
    settings_cache: Mutex<HashMap<String, Arc<Settings>>>,
    pub bridge_url: Mutex<Option<String>>,
    pub search_url: Mutex<Option<String>>,
    /// per orch session: the last RunResult numbers, for scenario stats
    pub headless: bool,
    pub started: f64,
}

pub fn sid_for(session: &str, path: &str) -> String {
    if path == "/root" {
        return session.to_string();
    }
    let slug: String = path.trim_start_matches("/root/").chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("{session}--{slug}")
}

pub fn valid_session(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') && !s.contains("--")
}

pub fn valid_path(p: &str) -> bool {
    p == "/root" || (p.starts_with("/root/") && p[6..].split('/').all(|seg| !seg.is_empty() && seg.len() <= 40
        && seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')))
}

pub fn depth_of(p: &str) -> usize {
    p.trim_start_matches("/root").split('/').filter(|s| !s.is_empty()).count()
}

impl Runtime {
    /// Build the runtime and install it as the process runtime. `headless`: confirmations follow
    /// `safety.headless_answer` (scripts, tests); otherwise they wait for the user.
    pub async fn start(cfg: ArcMateConfig, base: Settings, headless: bool) -> Result<Arc<Runtime>, String> {
        if let Some(r) = RT.get() {
            return Ok(r.clone());
        }
        let home = cfg.home();
        super::gateway::resilience::configure(&cfg.ext_config("resilience"));
        let store = Arc::new(Store::open(&home)?);
        super::durable::prune(&store, 30.0);
        let mut base = base;
        let hd = home.join("harness");
        base.paths.data_dir = hd.display().to_string();
        base.paths.workspaces_dir = hd.join("workspaces").display().to_string();
        base.paths.trajectories_dir = hd.join("trajectories").display().to_string();
        base.paths.memory_dir = hd.join("memory").display().to_string();
        base.paths.uploads_dir = home.join("files").join("uploads").display().to_string();
        base.paths.index_db = hd.join("index.sqlite").display().to_string();
        base.paths.queue_db = hd.join("queue.sqlite").display().to_string();
        base.offline_mode = false;
        // send-type shell commands always ask. A PreToolUse command hook (not a permission rule) so heredoc and
        // script bodies are checked too (permission rules skip heredoc text).
        if !cfg.safety.send_commands.is_empty() {
            if let Ok(exe) = std::env::current_exe() {
                use base64::Engine;
                let pats = base64::engine::general_purpose::STANDARD_NO_PAD.encode(serde_json::to_string(&cfg.safety.send_commands).unwrap_or_default());
                let cmd = format!("'{}' arcmate send-gate {pats}", exe.display().to_string().replace('\'', "'\\''"));
                base.hooks.entry("PreToolUse".into()).or_default()
                    .push(json!({"matcher": "bash|Bash|Monitor", "hooks": [{"type": "command", "command": cmd, "timeout": 10}]}));
            }
        }
        let _ = base.ensure_dirs();
        let base = Arc::new(base);
        let timeout = (cfg.safety.confirm_timeout_s > 0).then(|| std::time::Duration::from_secs(cfg.safety.confirm_timeout_s));
        let gate = Arc::new(ApprovalGate::new(Some(Mode::AcceptEdits), timeout, base.gates.clone(), bus().clone()));
        let mut reg = crate::tools::default_registry();
        for t in super::tools::tools() {
            reg.register(t);
        }
        super::guard::install(&mut reg);
        let rt = Arc::new(Runtime {
            sem: Arc::new(Semaphore::new(cfg.team.max_concurrent.max(1))),
            cfg, base, store, gate, registry: Arc::new(reg), agents: Mutex::new(HashMap::new()),
            settings_cache: Mutex::new(HashMap::new()), bridge_url: Mutex::new(None), search_url: Mutex::new(None),
            headless, started: now(),
        });
        let _ = RT.set(rt.clone());
        let rt = RT.get().cloned().unwrap();
        let url = super::gateway::start(rt.cfg.models.clone(), rt.cfg.home(), rt.store.clone()).await?;
        *rt.bridge_url.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(url);
        super::creds::prime(&rt);
        super::guard::start(rt.clone());
        super::ext::migrate(&rt.store);
        super::ext::start(&rt);
        if rt.cfg.search != "harness" {
            match super::search::start().await {
                Ok(u) => *rt.search_url.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(u),
                Err(e) => rt.store.diag("", "search_start", &e),
            }
        }
        if headless {
            rt.clone().spawn_headless_answerer();
        }
        rt.clone().spawn_tracer();
        Ok(rt)
    }

    /// Headless runs: answer confirmation requests with `safety.headless_answer` after they were raised (so the
    /// request is real and blocks the tool until answered), and leave questions unanswered.
    fn spawn_headless_answerer(self: Arc<Self>) {
        let ans = self.cfg.safety.headless_answer == "approve";
        let mut sub = bus().subscribe("*", false, 0, None);
        tokio::spawn(async move {
            let mut seen = std::collections::HashSet::new();
            while let Some(ev) = sub.next().await {
                if ev["type"] == "approval_request" && seen.insert(ev["request_id"].as_str().unwrap_or("").to_string()) {
                    let rid = ev["request_id"].as_str().unwrap_or("").to_string();
                    let sess = ev["session"].as_str().unwrap_or("").to_string();
                    let kind = ev["kind"].as_str().unwrap_or("");
                    self.store.diag(&sess, "confirmation_requested", &json!({"action": ev["action"], "kind": kind,
                        "answer": if kind == "confirm" { json!(ans) } else { json!(null) }}).to_string());
                    if kind == "confirm" {
                        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                        self.gate.resolve(&rid, json!(ans), None);
                    } else {
                        self.gate.resolve(&rid, json!({"answers": ["(no answer: headless run; proceed on your best assumption)"]}), None);
                    }
                }
            }
        });
    }

    /// The searchable trace (item 84): every tool call of every agent, redacted, with its session.
    fn spawn_tracer(self: Arc<Self>) {
        let mut sub = bus().subscribe("*", false, 0, None);
        tokio::spawn(async move {
            while let Some(ev) = sub.next().await {
                let t = ev["type"].as_str().unwrap_or("");
                if !matches!(t, "tool_start" | "tool_end" | "approval_request" | "approval_result" | "state_load_error") {
                    continue;
                }
                let sid = ev["session"].as_str().unwrap_or("").to_string();
                if ev.get("subagent").is_some() && t.starts_with("approval") {
                    continue;
                }
                let session = sid.split("--").next().unwrap_or("").to_string();
                let mut d = ev.clone();
                if let Some(o) = d.as_object_mut() {
                    for k in ["ts", "session", "type", "seq"] {
                        o.remove(k);
                    }
                    if let Some(r) = o.get_mut("result").and_then(|v| v.as_str().map(String::from)) {
                        o.insert("result".into(), json!(r.chars().take(600).collect::<String>()));
                    }
                }
                let data = super::redact::redact(&crate::sandbox::truncate(&d.to_string(), 4000).0);
                self.store.add_trace(&session, &sid, t, &data);
            }
        });
    }

    // ------------------------------------------------------------------ models
    pub fn endpoint(&self, id: Option<&str>) -> Option<ModelEndpoint> {
        self.cfg.model(id).cloned()
    }

    /// The harness settings for one endpoint: the base settings with the endpoint's wire fields. Anthropic endpoints
    /// go through the in-process bridge (OpenAI wire in, Messages API out).
    pub fn settings_for(&self, model: Option<&str>) -> Arc<Settings> {
        self.settings_tagged(model, "helper")
    }

    /// `tag` (an agent's orchestrator session) is part of the gateway URL, so every model call is booked to its
    /// session and agent in the usage ledger.
    pub fn settings_tagged(&self, model: Option<&str>, tag: &str) -> Arc<Settings> {
        let Some(ep) = self.endpoint(model) else { return self.base.clone() };
        let key = format!("{}/{tag}", ep.id);
        if let Some(s) = self.settings_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key) {
            return s.clone();
        }
        let mut s = (*self.base).clone();
        s.models.clear();
        s.default_model.clear();
        s.llm.model = ep.model.clone();
        s.llm.max_model_len = ep.caps.max_context;
        if let Some(t) = ep.temperature {
            s.llm.temperature = t;
        }
        if !ep.wire_template.is_empty() {
            s.llm.template = ep.wire_template.clone();
        }
        // every endpoint is reached through the in-process model gateway: retries, spend caps, the exact usage
        // ledger, short-lived egress credentials, and the Anthropic wire conversion live there
        let b = self.bridge_url.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or_default();
        s.llm.base_url = format!("{b}/{}/{tag}/v1", ep.id);
        s.llm.api_key = "EMPTY".into();
        if ep.protocol == "anthropic" {
            s.fixes.explicit_cache = false;
        }
        if let Some(u) = self.search_url.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            s.web.search_url = u;
            s.web.search_start_cmd.clear();
        }
        let s = Arc::new(s);
        self.settings_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(key, s.clone());
        s
    }

    // ------------------------------------------------------------------ skills
    /// user > project > org > builtin (ArcMate packs, then the harness's own skills).
    pub fn skills(&self, project: &str) -> SkillRegistry {
        let home = self.cfg.home();
        let mut dirs: Vec<PathBuf> = vec![home.join("skills")];
        if !project.is_empty() {
            dirs.push(home.join("projects").join(project).join("skills"));
        }
        dirs.push(home.join("org").join("skills"));
        dirs.extend(self.cfg.builtin_skills.iter().map(PathBuf::from));
        dirs.push(PathBuf::from(&self.base.paths.skills_dir));
        let mut r = SkillRegistry::new(&dirs[0]);
        for d in &dirs[1..] {
            r = r.with_user_dir(d);
        }
        r.with_plugins(&super::tools::plugins(&home))
    }

    // ------------------------------------------------------------------ sessions and agents
    pub fn agent(&self, session: &str, path: &str) -> Option<Arc<Agent>> {
        self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&sid_for(session, path)).cloned()
    }
    pub fn agent_by_sid(&self, sid: &str) -> Option<Arc<Agent>> {
        self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(sid).cloned()
    }
    pub fn session_agents(&self, session: &str) -> Vec<Arc<Agent>> {
        let mut v: Vec<Arc<Agent>> = self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).values()
            .filter(|a| a.session == session).cloned().collect();
        v.sort_by(|a, b| a.path.cmp(&b.path));
        v
    }
    pub fn all_agents(&self) -> Vec<Arc<Agent>> {
        self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).values().cloned().collect()
    }
    pub fn live_sessions(&self) -> Vec<String> {
        let mut v: Vec<String> = self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).values()
            .filter(|a| a.is_root()).map(|a| a.session.clone()).collect();
        v.sort();
        v
    }

    pub fn session_workdir(&self, session: &str) -> PathBuf {
        self.cfg.home().join("workspaces").join(session)
    }

    /// The root agent of a session, created (or resumed from disk) on first use.
    pub fn open_session(self: &Arc<Self>, session: &str, model: Option<&str>, project: &str) -> Result<Arc<Agent>, String> {
        if !valid_session(session) {
            return Err("session id: letters, digits, '-' or '_' (no '--'), at most 64".into());
        }
        if let Some(a) = self.agent(session, "/root") {
            return Ok(a);
        }
        let ep = self.endpoint(model).map(|e| e.id).unwrap_or_default();
        let saved = self.store.session(session);
        let model_id = saved.as_ref().and_then(|s| s["model"].as_str()).filter(|m| !m.is_empty()).map(String::from).unwrap_or(ep);
        let project = saved.as_ref().and_then(|s| s["project"].as_str()).map(String::from).unwrap_or(project.to_string());
        self.store.ensure_session(session, &project, &model_id);
        let wd = self.session_workdir(session);
        let _ = std::fs::create_dir_all(wd.join("attachments"));
        let a = self.make_agent(session, "/root", "", "", &model_id, &self.cfg.effort.clone(), &wd.display().to_string(), "ArcMate");
        Ok(a)
    }

    #[allow(clippy::too_many_arguments)]
    fn make_agent(self: &Arc<Self>, session: &str, path: &str, parent: &str, task: &str, model: &str, effort: &str,
                  workdir: &str, name: &str) -> Arc<Agent> {
        let a = Arc::new(Agent {
            session: session.into(), path: path.into(), parent: parent.into(), orch_sid: sid_for(session, path),
            name: Mutex::new(name.into()), task: Mutex::new(task.into()), model: model.into(), effort: effort.into(),
            workdir: workdir.into(), status: Mutex::new("idle".into()), orch: tokio::sync::Mutex::new(None),
            control: Mutex::new(None), wake: Notify::new(), cancel: Notify::new(), busy: AtomicBool::new(false),
            mailed_parent: AtomicBool::new(false), sent_final: AtomicBool::new(false), turns: AtomicI64::new(0),
            tool_calls: AtomicI64::new(0), tokens: AtomicI64::new(0), last_result: Mutex::new(String::new()),
            closed: AtomicBool::new(false), tctx: Mutex::new(None), created: now(),
        });
        self.store.put_agent(session, path, parent, &a.orch_sid, task, "idle", model, effort, workdir);
        if !parent.is_empty() {
            self.gate.link(&a.orch_sid, &sid_for(session, "/root"));
        }
        self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(a.orch_sid.clone(), a.clone());
        let me = self.clone();
        let ag = a.clone();
        tokio::spawn(async move { me.agent_loop(ag).await });
        a
    }

    /// Spawn a helper under `parent` (Teammate spawn_agent): returns at once; the helper runs its first turn on `task`.
    pub fn spawn(self: &Arc<Self>, session: &str, parent: &str, name: &str, task: &str, o: SpawnOpts) -> Result<Arc<Agent>, String> {
        let path = if name.starts_with("/root/") { name.to_string() } else { format!("{}/{}", parent.trim_end_matches('/'), name) };
        if !valid_path(&path) {
            return Err(format!("bad task path {path}: use letters, digits, '-' or '_' segments under /root"));
        }
        if depth_of(&path) > self.cfg.team.max_depth {
            return Err(format!("agents may nest at most {} levels below /root", self.cfg.team.max_depth));
        }
        if let Some(a) = self.agent(session, &path) {
            if !a.closed.load(Ordering::SeqCst) {
                return Err(format!("{path} already exists ({}); message it instead", a.status()));
            }
        }
        let live = self.session_agents(session).iter().filter(|a| !a.is_root() && !a.closed.load(Ordering::SeqCst)).count();
        if live >= self.cfg.team.max_agents {
            return Err(format!("this session already has {live} helpers (limit {}); interrupt or reuse one", self.cfg.team.max_agents));
        }
        let root = self.agent(session, "/root").ok_or("no such session")?;
        if let Some(m) = &o.model {
            if !self.cfg.models.iter().any(|e| &e.id == m) {
                return Err(format!("unknown model {m}; available: {}", self.cfg.models.iter().map(|e| e.id.as_str()).collect::<Vec<_>>().join(", ")));
            }
        }
        let model = o.model.clone().unwrap_or_else(|| root.model.clone());
        let effort = o.effort.clone().filter(|e| self.base.efforts.contains_key(e)).unwrap_or_else(|| self.cfg.sub_effort.clone());
        let isolated = o.isolated.unwrap_or(self.cfg.team.isolated_workspaces);
        let workdir = if isolated {
            let d = self.session_workdir(session).join(".agents").join(path.trim_start_matches("/root/").replace('/', "_"));
            let _ = std::fs::create_dir_all(&d);
            d.display().to_string()
        } else {
            root.workdir.clone()
        };
        // file transfer into an isolated workspace: attachments are copied in
        let mut copied = vec![];
        for f in &o.attachments {
            if let Some(p) = super::tools::resolve_in(&root.workdir, f) {
                if isolated {
                    let dst = Path::new(&workdir).join(p.file_name().unwrap_or_default());
                    if std::fs::copy(&p, &dst).is_ok() {
                        copied.push(dst.display().to_string());
                    }
                } else {
                    copied.push(p.display().to_string());
                }
            }
        }
        let display = o.name.clone().unwrap_or_else(|| path.rsplit('/').next().unwrap_or("").to_string());
        let a = self.make_agent(session, &path, parent, task, &model, &effort, &workdir, &display);
        let mut text = task.to_string();
        if !copied.is_empty() {
            text += &format!("\n\nAttached files: {}", copied.join(", "));
        }
        let _ = self.deliver(session, &path, parent, "high", "task", &text);
        bus().emit(session, "arcmate_agent", crate::data!("event" => "spawned", "agent" => a.summary()));
        Ok(a)
    }

    /// Put mail in an agent's inbox. High priority wakes an idle agent and is injected into a running turn at its next
    /// step; low priority waits for the agent's next turn.
    pub fn deliver(&self, session: &str, to: &str, from: &str, priority: &str, kind: &str, text: &str) -> Result<i64, String> {
        self.deliver_keyed(None, session, to, from, priority, kind, text)
    }

    /// `deliver` with an optional dedup key: mail with a key already in the store is dropped (returns Ok(0)).
    pub fn deliver_keyed(&self, dkey: Option<&str>, session: &str, to: &str, from: &str, priority: &str, kind: &str,
                         text: &str) -> Result<i64, String> {
        let Some(a) = self.agent(session, to) else { return Err(format!("no agent {to} in this session")) };
        if a.closed.load(Ordering::SeqCst) {
            return Err(format!("{to} was interrupted and closed"));
        }
        let priority = if from != "user" && super::ext::mail_class(kind, text) == Some("lifecycle") { "low" } else { priority };
        let id = match dkey {
            None => self.store.add_mail(session, to, from, priority, kind, text),
            Some(k) => match super::durable::add_mail_once(&self.store, k, session, to, from, priority, kind, text) {
                Some(id) => id,
                None => return Ok(0),
            },
        };
        if priority == "high" {
            if a.busy.load(Ordering::SeqCst) {
                let ctl = a.control.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                if let Some(c) = ctl {
                    let formatted = format_mail(from, kind, text, now(), self.cfg.scheduler.utc_offset_min);
                    let key = format!("inflight.{}", a.orch_sid);
                    if let Some(mut v) = self.store.kv_get(&key).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                        v["text"] = json!(format!("{}\n\n{formatted}", v["text"].as_str().unwrap_or("")));
                        if let Some(m) = v["mail"].as_array_mut() {
                            m.push(json!(id));
                        }
                        self.store.kv_set(&key, &v.to_string());
                    }
                    c.queue_message(&formatted);
                    self.store.mark_delivered(&[id]);
                }
            } else {
                a.wake.notify_one();
            }
        }
        Ok(id)
    }

    /// A user message on the session's channel.
    pub fn user_message(self: &Arc<Self>, session: &str, text: &str, files: &[Value]) -> Result<i64, String> {
        let a = self.open_session(session, None, "")?;
        let id = self.store.add_message(session, "user", "user", text, files);
        if self.store.session(session).is_some_and(|s| s["title"].as_str().unwrap_or("").is_empty()) {
            self.store.set_session(session, "title", &text.chars().take(60).collect::<String>());
        }
        let mut t = text.to_string();
        if !files.is_empty() {
            let paths: Vec<String> = files.iter().filter_map(|f| f["path"].as_str().map(String::from)).collect();
            t += &format!("\n\n[attachments saved in your workspace: {}]", paths.join(", "));
        }
        for note in super::ext::screen_input(text) {
            t += &format!("\n\n[system note] {note}");
        }
        for c in super::ext::turn_context(self, session, text) {
            t += &format!("\n[context] {c}");
        }
        self.deliver(session, &a.path, "user", "high", "user", &t)?;
        Ok(id)
    }

    /// interrupt_agent: stop the agent's running turn (it stays usable unless `close`).
    pub fn interrupt(&self, session: &str, path: &str, close: bool) -> Result<String, String> {
        let a = self.agent(session, path).ok_or(format!("no agent {path}"))?;
        let was = a.busy.load(Ordering::SeqCst);
        if was {
            a.cancel.notify_one();
        }
        if close {
            a.closed.store(true, Ordering::SeqCst);
            a.set_status(&self.store, "closed");
            a.wake.notify_one();
        }
        Ok(if was { format!("{path} interrupted") } else { format!("{path} was not running") })
    }

    /// The user-facing channel: store and broadcast one message.
    pub fn post(&self, session: &str, kind: &str, text: &str, files: &[Value]) -> i64 {
        let id = self.store.add_message(session, "assistant", kind, text, files);
        bus().emit(session, "arcmate_message", crate::data!("id" => id, "role" => "assistant", "kind" => kind, "text" => text,
                                                             "files" => Value::Array(files.to_vec())));
        id
    }

    async fn build_orch(self: &Arc<Self>, a: &Agent) -> Result<Orchestrator, String> {
        let sub = !a.is_root();
        let s = self.settings_tagged(Some(&a.model), &a.orch_sid);
        let mut o = OrchOpts::new(s.clone(), &a.workdir);
        o.effort = a.effort.clone();
        o.tools = Some(self.registry.clone());
        o.tool_allowlist = Some(super::tools::allowlist(&self.cfg, sub, depth_of(&a.path) < self.cfg.team.max_depth));
        let project = self.store.session(&a.session).and_then(|v| v["project"].as_str().map(String::from)).unwrap_or_default();
        o.skills = Some(Arc::new(self.skills(&project)));
        o.system_prompt = Some(prompt::system(&self.cfg.profile, sub));
        o.memory_text = if sub { String::new() } else { super::memory::context_block(&self.store, &project) };
        o.session_id = Some(a.orch_sid.clone());
        o.user = "arcmate".into();
        o.approvals = Some(self.gate.clone());
        o.stream_content = false;
        o.sandbox_down_ok = true;
        if sub && self.cfg.team.sub_max_steps > 0 {
            o.max_turns = self.cfg.team.sub_max_steps;
        }
        let mut orch = Orchestrator::new(o).await.map_err(|e| format!("sandbox unavailable: {}", e.0))?;
        match orch.load_state() {
            Ok(true) => bus().emit(&a.session, "arcmate_agent", crate::data!("event" => "resumed", "agent" => a.path.clone(),
                                                                             "messages" => orch.ctx.messages.len())),
            Ok(false) => serde_json::Value::Null,
            Err(e) => return Err(format!("saved state unreadable: {}", e.0)),
        };
        {
            let mut st = orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.web = Some(true);
            st.depth = if sub { 1 } else { 0 };
        }
        *a.control.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(orch.control.clone());
        *a.tctx.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(orch.tctx.clone());
        Ok(orch)
    }

    async fn agent_loop(self: Arc<Self>, a: Arc<Agent>) {
        loop {
            if a.closed.load(Ordering::SeqCst) {
                return;
            }
            let mail = self.store.pending_mail(&a.session, &a.path);
            if !mail.iter().any(|m| m["priority"] == "high") {
                a.wake.notified().await;
                continue;
            }
            let ids: Vec<i64> = mail.iter().filter_map(|m| m["id"].as_i64()).collect();
            let text = mail.iter().map(|m| format_mail(m["from"].as_str().unwrap_or(""), m["kind"].as_str().unwrap_or(""),
                                                       m["text"].as_str().unwrap_or(""), m["ts"].as_f64().unwrap_or(now()),
                                                       self.cfg.scheduler.utc_offset_min))
                .collect::<Vec<_>>().join("\n\n");
            let mut text = text;
            for n in super::ext::nudges(&self, &a) {
                text += &format!("\n\n[reminder] {n}");
            }
            let only_background = mail.iter().all(|m| m["from"] != "user");
            // the turn's input survives a crash: a restart re-delivers it (state is saved only at the turn's end).
            // Written before the mail is marked taken, with the mail ids, so a crash in between neither loses nor
            // doubles it; the turn id is reused by the re-run so its sends are not repeated (durable.rs).
            let key = format!("inflight.{}", a.orch_sid);
            let turn_id = super::durable::begin_turn(&self.store, &a.orch_sid);
            self.store.kv_set(&key, &json!({"text": text, "background": only_background, "turn": turn_id, "mail": ids}).to_string());
            self.store.mark_delivered(&ids);
            self.turn(&a, &text, only_background).await;
            self.store.kv_del(&key);
        }
    }

    async fn turn(self: &Arc<Self>, a: &Arc<Agent>, text: &str, background: bool) {
        let _permit = if a.is_root() { None } else { self.sem.clone().acquire_owned().await.ok() };
        a.busy.store(true, Ordering::SeqCst);
        a.mailed_parent.store(false, Ordering::SeqCst);
        a.sent_final.store(false, Ordering::SeqCst);
        a.set_status(&self.store, "running");
        if a.is_root() {
            self.store.set_session(&a.session, "status", "running");
        }
        bus().emit(&a.session, "arcmate_agent", crate::data!("event" => "turn_start", "agent" => a.path.clone()));
        let mut guard = a.orch.lock().await;
        if guard.is_none() {
            match self.build_orch(a).await {
                Ok(o) => *guard = Some(o),
                Err(e) => {
                    self.store.diag(&a.session, "agent_start_failed", &e);
                    self.finish(a, &format!("[error] could not start: {e}"), false, background).await;
                    return;
                }
            }
        }
        let orch = guard.as_mut().unwrap();
        let t0 = now();
        let res = {
            let fut = orch.run_session(text);
            tokio::select! {
                r = fut => Some(r),
                _ = a.cancel.notified() => None,
            }
        };
        // one revision pass when an extension flags the main agent's final reply (invented URLs, style rules)
        let res = match res {
            Some(Ok(r1)) if a.is_root() && !background && !r1.final_text.trim().is_empty() && !a.sent_final.load(Ordering::SeqCst) => {
                let mut notes = super::ext::review_reply(self, a, &r1.final_text);
                // output contract (item 55): background mail that arrived mid-turn must not swallow the user's reply
                if r1.final_text.trim().ends_with(prompt::NO_REPLY) {
                    notes = vec!["This turn started with a message from the user, so NO_REPLY is not allowed: reply to the \
                                  user now with what you did and the result.".to_string()];
                }
                if notes.is_empty() {
                    Some(Ok(r1))
                } else {
                    self.store.diag(&a.session, "reply_review", &notes.join(" | "));
                    let note = format!("<system-reminder>Before the user sees your reply, fix this and send the corrected \
                                        reply in full (do not mention this check): {}</system-reminder>", notes.join(" "));
                    let fut = orch.run_session(&note);
                    let r2 = tokio::select! { r = fut => Some(r), _ = a.cancel.notified() => None };
                    match r2 {
                        Some(Ok(mut r2)) if !r2.final_text.trim().is_empty() => {
                            r2.tool_calls += r1.tool_calls;
                            r2.steps += r1.steps;
                            r2.prompt_tokens += r1.prompt_tokens;
                            r2.completion_tokens += r1.completion_tokens;
                            r2.cached_tokens += r1.cached_tokens;
                            Some(Ok(r2))
                        }
                        _ => Some(Ok(r1)),
                    }
                }
            }
            other => other,
        };
        let (final_text, ok) = match res {
            None => {
                orch.on_cancelled().await;
                ("[interrupted]".to_string(), false)
            }
            Some(Ok(r)) => {
                a.turns.fetch_add(1, Ordering::Relaxed);
                a.tool_calls.fetch_add(r.tool_calls, Ordering::Relaxed);
                a.tokens.fetch_add(r.prompt_tokens + r.completion_tokens, Ordering::Relaxed);
                // tokens and cost are booked per model call by the gateway; the turn adds its tool calls and steps
                self.store.add_turn(&a.session, &a.path, &a.model, r.tool_calls, r.steps, now() - t0, &r.stopped_by);
                bus().emit(&a.session, "arcmate_usage", crate::data!("agent" => a.path.clone(), "prompt_tokens" => r.prompt_tokens,
                    "completion_tokens" => r.completion_tokens, "cached_tokens" => r.cached_tokens, "tool_calls" => r.tool_calls,
                    "steps" => r.steps, "wall_s" => now() - t0, "stopped_by" => r.stopped_by.clone()));
                if r.stopped_by != "answer" && r.stopped_by != "final" && !r.stopped_by.is_empty() {
                    self.store.diag(&a.session, "turn_stopped", &format!("{} stopped_by {}", a.path, r.stopped_by));
                }
                (r.final_text, true)
            }
            Some(Err(e)) => {
                self.store.diag(&a.session, "turn_failed", &format!("{}: {e}", a.path));
                (format!("[error] {e}"), false)
            }
        };
        orch.save_state();
        drop(guard);
        self.finish(a, &final_text, ok, background).await;
    }

    async fn finish(self: &Arc<Self>, a: &Arc<Agent>, final_text: &str, ok: bool, background: bool) {
        *a.last_result.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = final_text.to_string();
        let ft = final_text.trim();
        if a.is_root() {
            let silent = ft.is_empty() || ft == prompt::NO_REPLY || ft.ends_with(prompt::NO_REPLY) && background;
            if !silent && !a.sent_final.load(Ordering::SeqCst) {
                self.post(&a.session, "final", ft, &[]);
            } else if ft.is_empty() && !background && !a.sent_final.load(Ordering::SeqCst) {
                // output contract (item 55): a user turn always gets a reply
                self.post(&a.session, "final", "I could not finish a reply for that message. Please send it again.", &[]);
                self.store.diag(&a.session, "empty_reply", "root turn ended without a reply");
            }
            self.store.set_session(&a.session, "status", "idle");
        } else if !a.mailed_parent.load(Ordering::SeqCst) || !ok {
            let body = if ft.is_empty() { "(finished without a report)".to_string() } else { ft.to_string() };
            let kind = if ok { "report" } else { "error" };
            let _ = self.deliver(&a.session, &a.parent, &a.path, "high", kind, &body);
        }
        if !a.closed.load(Ordering::SeqCst) {
            a.set_status(&self.store, if ok { "idle" } else { "failed" });
        }
        a.busy.store(false, Ordering::SeqCst);
        bus().emit(&a.session, "arcmate_agent", crate::data!("event" => "turn_end", "agent" => a.path.clone(), "ok" => ok));
    }

    /// Wait until the given agents (all helpers when empty) of a session are idle, or the timeout.
    pub async fn wait_idle(&self, session: &str, paths: &[String], timeout_s: f64) -> bool {
        let end = now() + timeout_s;
        loop {
            let busy = self.session_agents(session).iter().any(|a| (paths.is_empty() && !a.is_root() || paths.contains(&a.path))
                && (a.busy.load(Ordering::SeqCst) || !self.store.pending_mail(session, &a.path).iter().all(|m| m["priority"] == "low")));
            if !busy {
                return true;
            }
            if now() > end {
                return false;
            }
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        }
    }

    /// Everything of a session idle: no agent running and no undelivered high mail.
    pub fn session_quiet(&self, session: &str) -> bool {
        self.session_agents(session).iter().all(|a| !a.busy.load(Ordering::SeqCst)
            && self.store.pending_mail(session, &a.path).iter().all(|m| m["priority"] == "low"))
    }

    /// After a restart: re-open sessions whose agents had undelivered mail or were running, so work continues.
    pub fn resume_all(self: &Arc<Self>) -> Vec<String> {
        let mut out = vec![];
        for s in self.store.sessions(200) {
            let sid = s["id"].as_str().unwrap_or("").to_string();
            let agents = self.store.agents(&sid);
            let was_running = agents.iter().any(|a| a["status"] == "running");
            let pending = self.store.sessions_with_pending_mail().iter().any(|(x, _)| x == &sid);
            if !(was_running || pending) {
                continue;
            }
            let Ok(root) = self.open_session(&sid, None, "") else { continue };
            for ag in &agents {
                let p = ag["path"].as_str().unwrap_or("");
                if p == "/root" || ag["status"] == "closed" || self.agent(&sid, p).is_some() {
                    continue;
                }
                let g = |k: &str| ag[k].as_str().unwrap_or("").to_string();
                let a = self.make_agent(&sid, p, &g("parent"), &g("task"), &g("model"), &g("effort"), &g("workdir"),
                                        p.rsplit('/').next().unwrap_or(""));
                if ag["status"] == "running" {
                    self.requeue_inflight(&sid, p, &a.orch_sid);
                    a.wake.notify_one();
                }
            }
            if agents.iter().any(|a| a["path"] == "/root" && a["status"] == "running") {
                self.requeue_inflight(&sid, "/root", &root.orch_sid);
            }
            root.wake.notify_one();
            for a in self.session_agents(&sid) {
                a.wake.notify_one();
            }
            out.push(sid);
        }
        out
    }

    /// Re-deliver the input of a turn a restart cut short, with a note to check for partial work first.
    fn requeue_inflight(&self, session: &str, path: &str, orch_sid: &str) {
        let key = format!("inflight.{orch_sid}");
        let v: Value = self.store.kv_get(&key).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let text = v["text"].as_str().unwrap_or("");
        let note = "The service restarted while you were working on the message below. Check the workspace for work \
                    already done (files, finished commands) and continue from there; do not redo finished steps.";
        let mut body = if text.is_empty() { note.to_string() } else { format!("{note}\n\n<interrupted_turn>\n{text}\n</interrupted_turn>") };
        if let Some(t) = v["turn"].as_str() {
            let done = super::durable::turn_summary(&self.store, t);
            if !done.is_empty() {
                body += &format!("\n\nAlready done before the restart (do not repeat these; go on with the remaining steps):\n{done}");
            }
        }
        let from = if v["background"].as_bool().unwrap_or(false) || text.is_empty() { "system" } else { "user" };
        // the mail this turn had taken is inside `text`; make sure it is not delivered a second time
        let ids: Vec<i64> = v["mail"].as_array().map(|x| x.iter().filter_map(|i| i.as_i64()).collect()).unwrap_or_default();
        self.store.mark_delivered(&ids);
        if let Some(t) = v["turn"].as_str() {
            self.store.kv_set(&format!("resume_turn.{orch_sid}"), t);
        }
        // keyed so a crash during recovery itself cannot queue the resume twice
        let dk = format!("resume:{orch_sid}:{}", v["turn"].as_str().unwrap_or("none"));
        super::durable::add_mail_once(&self.store, &dk, session, path, from, "high", "resume", &body);
        self.store.kv_del(&key);
    }

    /// Drop a session's live agents (they keep their saved state); the next message rebuilds them from disk, exactly
    /// as after a restart.
    pub fn forget_session(&self, session: &str) {
        for a in self.session_agents(session) {
            a.closed.store(true, Ordering::SeqCst);
            a.wake.notify_one();
        }
        self.agents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|_, a| a.session != session);
    }

    /// Wake an agent that has pending high mail (scheduler, webhooks).
    pub fn poke(&self, session: &str, path: &str) {
        if let Some(a) = self.agent(session, path) {
            a.wake.notify_one();
        }
    }
}

/// How a piece of mail reads in the agent's context: stamped with time and sender (items 41, 53).
pub fn format_mail(from: &str, kind: &str, text: &str, ts: f64, off: i64) -> String {
    let when = super::cron::local_string(ts, off);
    if let Some(t) = super::ext::format_mail(from, kind, text) {
        return format!("[{kind} {when} from {from}]\n{t}");
    }
    match (from, kind) {
        ("user", _) => format!("[sent {when}]\n{text}"),
        (_, "task") => format!("[sent {when}] Task from {from}:\n{text}"),
        // item 63: the parent checks a helper's evidence before it reports the work as done
        (f, "report") if f.starts_with("/root/") => format!("[report {when} from {f}]\n{text}\n[check its evidence (files, numbers, \
            commands) before you report this as done]"),
        ("system", _) => format!("[event {when}] {text}"),
        (f, _) if f.starts_with("automation:") => format!("[automation {} fired {when}]\n{text}", &f[11..]),
        (f, _) if f.starts_with("event:") => format!("[event {} {when}]\n{text}", &f[6..]),
        _ => format!("[mail {when} from {from} ({kind})]\n{text}"),
    }
}

pub fn map_of(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// The first send pattern (`*` = anything, across lines) the command matches, also after quotes, commas and brackets
/// are read as spaces (`['gws','gmail','send']` -> `gws gmail send`).
pub fn send_match(patterns: &[String], cmd: &str) -> Option<String> {
    let flat: String = cmd.chars().map(|c| if "'\",[](){}".contains(c) { ' ' } else { c }).collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    patterns.iter().find(|p| {
        let re = format!("(?is)^{}$", p.split('*').map(regex::escape).collect::<Vec<_>>().join(".*"));
        let re = if p.starts_with('*') { re } else { re.replacen("^", "(?:^|[\\n;&|]\\s*)", 1).replacen("(?is)", "(?is)(?:.*)", 1) };
        regex::Regex::new(&re).map(|r| r.is_match(cmd) || r.is_match(&flat)).unwrap_or(false)
    }).cloned()
}

/// `arcmate send-gate <b64 patterns>`: the PreToolUse hook. Reads the hook JSON on stdin and answers "ask" for a
/// send-type command; prints nothing otherwise (allow as usual).
pub fn send_gate_main(arg: &str) -> i32 {
    use base64::Engine;
    use std::io::Read;
    let pats: Vec<String> = base64::engine::general_purpose::STANDARD_NO_PAD.decode(arg.trim()).ok()
        .and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let v: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    let ti = &v["tool_input"];
    let cmd = [&ti["cmd"], &ti["command"]].iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n");
    if let Some(p) = send_match(&pats, &cmd) {
        let short: String = cmd.chars().take(160).collect();
        println!("{}", json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "ask",
                               "permissionDecisionReason": format!("send ({p}): {short}")}}));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_commands_ask() {
        let pats = super::super::config::SafetyConfig::default().send_commands;
        let k = |cmd: &str| send_match(&pats, cmd).is_some();
        assert!(k("gws gmail users messages send --params '{}' --json '{}'"));
        assert!(k("cd x && gws gmail +send --to a@b.c"));
        assert!(k("curl -s https://api.telegram.org/bot1/sendMessage -d x"));
        assert!(k("python3 -c 'import smtplib'"));
        assert!(k("python3 - <<'EOF'\nimport subprocess\nsubprocess.run(['gws','gmail','users','messages','send'])\nEOF"));
        assert!(!k("gws gmail users messages list"));
        assert!(!k("gws --help && which gws"));
        assert!(!k("echo resend > notes.txt"));
    }

    #[test]
    fn paths_and_sids() {
        assert!(valid_path("/root") && valid_path("/root/research-a") && valid_path("/root/a/b"));
        assert!(!valid_path("/root/") && !valid_path("/x") && !valid_path("/root/a b"));
        assert_eq!(depth_of("/root"), 0);
        assert_eq!(depth_of("/root/a/b"), 2);
        assert_eq!(sid_for("s1", "/root"), "s1");
        assert_eq!(sid_for("s1", "/root/a/b"), "s1--a_b");
        assert!(valid_session("abc_1") && !valid_session("a--b") && !valid_session(""));
    }

    #[test]
    fn mail_format() {
        let t = super::super::cron::parse_local("2026-12-05 15:00", 330).unwrap();
        assert!(format_mail("user", "user", "hi", t, 330).starts_with("[sent 2026-12-05 15:00"));
        assert!(format_mail("automation:a1", "automation", "x", t, 330).starts_with("[automation a1 fired"));
        assert!(format_mail("/root/a", "report", "done", t, 330).contains("from /root/a]\ndone\n[check its evidence"));
    }
}
