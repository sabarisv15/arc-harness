//! Port of harness/api.py: the HTTP API on the same routes (hyper instead of Starlette). OpenAI-compatible
//! /v1/models and /v1/chat/completions (SSE chunks, tool steps as reasoning_content lines), and the harness routes:
//! /events, /approve, /ingest, /docs, /search, /verdict, /tasks, /sessions (+ cancel, send_now, rewind, compact, checkpoints, context), /memory, /pii,
//! /health, the UI.
//!
//! Fixes over Python (BUGS.md A1-A10, API2): a JSON body that is not an object is a 400 (A1); a scheduled ingest may not
//! write a protected scope, and /ingest writes only the caller's scope (A2, A6); /search k is checked and capped (A3);
//! Windows device names are refused as session ids (A4); documents, search and attachments are the caller's own scope
//! or a protected (shared) one (A6); a session keeps its folder and a message naming another is refused (A7); a message
//! without "web" has Web off (A8, CLAUDE.md "Stay offline"); verdict n_samples is capped (A9); the first /events
//! subscriber of a session that nobody opened claims it for their user (A10); a request from a web page (an Origin that
//! is not this server) or with a Host that is not this machine is refused (API2: MCP transport security, validate Origin
//! against DNS rebinding). A5 (X-User is not authentication) is unchanged and flagged for the owner.

use crate::approvals::ApprovalGate;
use crate::config::Settings;
use crate::data;
use crate::events::{bus, sse_format};
use crate::gates::{neutralise_markers, scan_pii};
use crate::index::Index;
use crate::ingest::{manifest_summary, Ingestor};
use crate::llm::{is_falsy, py_dumps, LlmClient, RequestOpts};
use crate::memory::Memory;
use crate::orchestrator::{OrchOpts, Orchestrator, RunControl, RunResult};
use crate::pytext::{py, pyfmt};
use crate::queue::{HandlerFuture, Queue, MIN_EVERY_S};
use crate::skills::SkillRegistry;
use crate::trajectory::{now_s, summarize_session, Trajectory};
use crate::verdict::{extract_key, Verdict};
use crate::workspace::{AnyWorkspace, FolderWorkspace, Workspace};
use bytes::Bytes;
use http_body_util::{combinators::BoxBody, BodyExt, Full, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::{HeaderMap, Method, Request, Response};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) mod manage;
use manage::{chat_memory_text, MsgSwitches, CHAT_OPTIONAL_TOOLS};

pub type Body = BoxBody<Bytes, Infallible>;
/// R9: Claude's chat upload limit, 30 MB per file (Claude Help Center ha-8241126.txt:32); was 200 MB. The request may
/// be up to 1 MB more (the multipart framing), see handle().
pub const MAX_UPLOAD_BYTES: usize = 30 * 1024 * 1024;
pub const MAX_JSON_BYTES: usize = 64 * 1024 * 1024;
pub const STREAM_CLAIM_S: f64 = 30.0;
pub const HEALTH_TTL_S: f64 = 60.0;
pub const SEARCH_K_MAX: i64 = 50;
pub const VERDICT_SAMPLES_MAX: i64 = 8;
pub const WIDGET_CSP: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; webrtc 'block'";
/// The chat's tools: AGENT_TOOLS, or with fixes.claude_tools_only Claude Code's set (tools::claude): no Arcnave-only
/// tool, the Task tools in place of todo_write, and its other built-in tools, the rarely used ones behind tool_search.
pub fn agent_tools(s: &crate::config::Settings) -> Vec<String> {
    if s.fixes.claude_tools_only {
        let mut v: Vec<String> = crate::tools::claude::CLAUDE_AGENT_TOOLS.iter().map(|t| t.to_string()).collect();
        // R11 2026-11-28 owner: inline visuals back on (overriding the 2026-11-22 removal): make_picture joins Claude
        // Code's set when fixes.picture_job and prompt_visual_explain are on (Claude inline visuals, ha-13979539.txt:1-5)
        if s.fixes.picture_job && s.fixes.prompt_visual_explain {
            v.push("make_picture".into());
        }
        // 2026-12-05: the headless browser (tools/browser.rs, Playwright MCP's model, which Claude Code has as an MCP
        // server); its `available` check drops it where node / Playwright / Chromium are missing or web.browser is off
        v.push("web_browser".into());
        return v;
    }
    AGENT_TOOLS.iter().map(|t| t.to_string()).chain(["web_browser".to_string()]).collect()
}

pub const AGENT_TOOLS: [&str; 19] = ["tool_search", "bash", "read", "write", "edit", "grep", "glob", "view_pages", "load_skill", "todo_write", "ask_user",
    "confirm_action", "run_subagent", "wide_research", "check_page", "web_fetch", "web_search", "render_animation", "make_picture"];

// ---------------------------------------------------------------- responses

fn full(b: impl Into<Bytes>) -> Body {
    Full::new(b.into()).map_err(|n| match n {}).boxed()
}

fn json_resp(status: u16, v: Value) -> Response<Body> {
    Response::builder().status(status).header("content-type", "application/json").body(full(py_dumps(&v))).unwrap()
}

fn text_resp(status: u16, ctype: &str, t: String) -> Response<Body> {
    Response::builder().status(status).header("content-type", ctype).body(full(t)).unwrap()
}

fn err_obj(status: u16, message: &str, kind: &str) -> Response<Body> {
    json_resp(status, json!({"error": {"message": message, "type": kind}}))
}

fn forbidden() -> Response<Body> {
    err_obj(403, "this session belongs to another user", "forbidden")
}

fn bad_session_id() -> Response<Body> {
    err_obj(400, "invalid session_id (use letters, digits, '_', '-', '.'; at most 80 characters)", "invalid_session_id")
}

/// SSE comment line sent while no event flows (HTML Living Standard, server-sent events: lines starting with ":" are
/// comments clients ignore; the spec suggests one "every 15 seconds or so" so proxies keep the connection open).
pub const SSE_KEEPALIVE: &str = ": keepalive\n\n";

/// Keepalive interval for SSE responses: ARCNAVE_SSE_KEEPALIVE_S (default 15 s, 0 = off).
fn sse_keepalive_interval() -> Option<Duration> {
    let s = std::env::var("ARCNAVE_SSE_KEEPALIVE_S").ok().and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(15.0);
    (s > 0.0).then(|| Duration::from_secs_f64(s))
}

/// The frames of an SSE response: each channel message, plus a keepalive comment after `keepalive` without one.
/// Bug from benchmark logs: long reasoning / tool phases sent no bytes on /v1/chat/completions, so idle-timeout
/// proxies and clients dropped the stream.
fn sse_frames(rx: tokio::sync::mpsc::Receiver<String>, keepalive: Option<Duration>)
              -> impl futures_util::Stream<Item = String> + Send {
    futures_util::stream::unfold(rx, move |mut rx| async move {
        match keepalive {
            Some(d) => match tokio::time::timeout(d, rx.recv()).await {
                Ok(Some(s)) => Some((s, rx)),
                Ok(None) => None,
                Err(_) => Some((SSE_KEEPALIVE.to_string(), rx)),
            },
            None => rx.recv().await.map(|s| (s, rx)),
        }
    })
}

/// The TCP peer of a request (set by the listener; absent for in-process requests).
#[derive(Debug, Clone, Copy)]
pub struct PeerAddr(pub std::net::SocketAddr);

/// Requests per minute per user: ARCNAVE_RATE_LIMIT_PER_MIN when set and valid, else rate_limit.per_user_per_min
/// (0 = off).
pub fn rate_limit_per_min(cfg: &crate::config::RateLimitConfig, env: Option<&str>) -> usize {
    env.and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or_else(|| cfg.per_user_per_min.max(0) as usize)
}

/// A request is not rate-limited when its user is in rate_limit.exempt_users, or when rate_limit.exempt_loopback
/// is on and it came from a loopback peer.
pub fn rate_limit_exempt(cfg: &crate::config::RateLimitConfig, user: &str, peer: Option<std::net::IpAddr>) -> bool {
    cfg.exempt_users.iter().any(|u| u == user)
        || (cfg.exempt_loopback && peer.is_some_and(|ip| match ip {
            std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
            v4 => v4.is_loopback(),
        }))
}

/// An SSE response fed from a channel.
fn sse(rx: tokio::sync::mpsc::Receiver<String>) -> Response<Body> {
    let stream = futures_util::StreamExt::map(sse_frames(rx, sse_keepalive_interval()),
                                              |s| Ok::<_, Infallible>(Frame::data(Bytes::from(s))));
    Response::builder().status(200).header("content-type", "text/event-stream; charset=utf-8").header("cache-control", "no-cache")
        .body(StreamBody::new(stream).boxed()).unwrap()
}

// ---------------------------------------------------------------- helpers ported from api.py

static SESSION_ID: OnceLock<Regex> = OnceLock::new();

/// A plain name, never a path; Windows device names refused (A4: a session "NUL" wrote its trajectory to the null device).
pub fn valid_session_id(sid: &str) -> bool {
    let rx = SESSION_ID.get_or_init(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_.-]{0,79}$").unwrap());
    if !rx.is_match(sid) {
        return false;
    }
    let stem = sid.split('.').next().unwrap_or("").to_uppercase();
    let dev = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    !dev
}

pub fn date_note(d: Option<(i32, u32, u32)>) -> String {
    let (y, m, day) = d.unwrap_or_else(today);
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let wd = weekday(y, m, day);
    format!("[Today's date: {} {day} {} {y}.]", DAYS[wd], MONTHS[(m - 1) as usize])
}

/// Local date (Python datetime.date.today()).
#[cfg(windows)]
fn today() -> (i32, u32, u32) {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    (t.wYear as i32, t.wMonth as u32, t.wDay as u32)
}

#[cfg(unix)]
fn today() -> (i32, u32, u32) {
    let off = unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        tm.tm_gmtoff
    };
    civil((now_s() as i64 + off).div_euclid(86400))
}

#[allow(dead_code)]
/// Days since 1970-01-01 -> (year, month, day) (Howard Hinnant's civil_from_days).
fn civil(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

fn weekday(y: i32, m: u32, d: u32) -> usize {
    // 0 = Monday (Sakamoto)
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if m < 3 { y - 1 } else { y };
    let w = (y + y / 4 - y / 100 + y / 400 + t[(m - 1) as usize] + d as i32).rem_euclid(7); // 0 = Sunday
    ((w + 6) % 7) as usize
}

/// Claude Code user-invoked skills: a message that starts with /name loads that skill; the rest is the request.
pub fn split_skill_command(text: &str, names: &[String]) -> (Vec<String>, String) {
    static R: OnceLock<Regex> = OnceLock::new();
    // P3: folder skills and commands also use '_', '.', ':' and capitals (skills.md:470-471)
    let rx = R.get_or_init(|| Regex::new(r"^\s*/([A-Za-z0-9][A-Za-z0-9._:-]*)(\s|$)").unwrap());
    let mut found: Vec<String> = vec![];
    let mut rest = text.to_string();
    while let Some(c) = rx.captures(&rest) {
        let Some(m1) = c.get(1) else { break };
        let n = m1.as_str().to_string();
        if !names.contains(&n) || found.contains(&n) {
            break;
        }
        let end = m1.end();
        found.push(n);
        rest = rest[end..].to_string();
    }
    let t = if found.is_empty() { text.to_string() } else { crate::pystr::strip(&rest).to_string() };
    (found, t)
}

fn content_text(c: Option<&Value>) -> String {
    match c {
        Some(Value::Array(a)) => a.iter().filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
            .map(|p| p.get("text").and_then(Value::as_str).unwrap_or("")).collect::<Vec<_>>().join(" "),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn short(args: &Value) -> String {
    let empty = Value::Object(Map::new());
    let s = py_dumps(if args.is_null() { &empty } else { args });
    let n = s.chars().count();
    s.chars().take(120).collect::<String>() + if n > 120 { "…" } else { "" }
}

fn chunk(cid: &str, created: i64, model: &str, delta: Value, finish: Option<&str>) -> String {
    let p = json!({"id": cid, "object": "chat.completion.chunk", "created": created, "model": model,
                   "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]});
    format!("data: {}\n\n", py_dumps(&p))
}

fn completion(cid: &str, created: i64, model: &str, content: &str, pt: i64, ct: i64, cached: Option<i64>) -> Value {
    let mut usage = json!({"prompt_tokens": pt, "completion_tokens": ct, "total_tokens": pt + ct});
    if let Some(c) = cached {
        usage["prompt_tokens_details"] = json!({"cached_tokens": c});
    }
    json!({"id": cid, "object": "chat.completion", "created": created, "model": model,
           "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}], "usage": usage})
}

fn hex(n: usize) -> String {
    uuid::Uuid::new_v4().simple().to_string()[..n].to_string()
}

fn s_val(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

// ---------------------------------------------------------------- the app

/// One chat: its orchestrator (locked by the run), the handle the API uses while a run holds it, and the run.
pub struct Chat {
    pub orch: Arc<tokio::sync::Mutex<Orchestrator>>,
    pub control: Arc<RunControl>,
    pub workdir: String,
    pub workspace: Arc<AnyWorkspace>,
    run: Mutex<Option<RunHandle>>,
    /// the picker row this chat runs on now ("" = the llm section)
    model: Mutex<String>,
    /// the chat's Claude Code hooks (UserPromptSubmit, model switch and SessionEnd run here, outside a run)
    pub hooks: Arc<crate::hooks::CommandHooks>,
    /// P3: the chat's skills (bundled + its folder's .claude/skills and .claude/commands)
    pub skills: Arc<SkillRegistry>,
    /// P5: one row per MCP server of the chat's folder (status, tools), for GET /mcp
    pub mcp: Mutex<Vec<Value>>,
    /// R7: project servers approved while a turn was running; they start before this chat's next message (M1: also a
    /// server signed in while the chat was open)
    pub mcp_todo: Mutex<Vec<String>>,
    /// M3: the chat's tool context (its MCP tools for POST /mcp/call, without waiting for a running turn)
    pub tctx: Arc<crate::tools::ToolContext>,
}

#[derive(Clone)]
enum Outcome {
    Done(RunResult),
    Error(String),
    Cancelled,
}

struct RunHandle {
    abort: tokio::task::AbortHandle,
    outcome: Arc<Mutex<Option<Outcome>>>,
    #[allow(dead_code)]
    done: Arc<tokio::sync::Notify>,
}

#[derive(Default)]
pub struct ApiMetrics {
    pub requests_total: AtomicU64,
    pub errors_total: AtomicU64,
    pub active_connections: AtomicU64,
    pub chat_completions_total: AtomicU64,
    pub tokens_total: AtomicU64,
}

pub struct App {
    pub settings: Arc<Settings>,
    pub gate: Arc<ApprovalGate>,
    /// every skill (built-in, uploaded, plugins), switched-off ones included; rebuilt when skills change (R6)
    skills: std::sync::RwLock<Arc<SkillRegistry>>,
    pub index: Arc<Index>,
    pub queue: Arc<Queue>,
    chats: Mutex<HashMap<String, Arc<Chat>>>,
    /// Per-session initialization locks to prevent concurrent `sid` init races.
    sid_init: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    session_user: Mutex<HashMap<String, String>>,
    idle_since: Mutex<HashMap<String, f64>>,
    health_cache: Mutex<Option<(f64, String)>>,
    pub idle_evict_s: f64,
    /// Maximum number of idle unsubscribed chats kept warm in memory (0 = unlimited).
    pub max_idle_chats: usize,
    pub ui_dir: PathBuf,
    /// picker row id -> its settings (Settings::for_model), built on first use
    model_cache: Mutex<HashMap<String, Arc<Settings>>>,
    /// Sliding-window rate limiter buckets (key -> timestamps in the last 60s).
    rate_limits: Mutex<HashMap<String, VecDeque<Instant>>>,
    /// Prometheus-style runtime metrics.
    pub metrics: Arc<ApiMetrics>,
}

fn header<'a>(h: &'a HeaderMap, k: &str) -> Option<&'a str> {
    h.get(k).and_then(|v| v.to_str().ok()).filter(|s| !s.is_empty())
}

impl App {
    pub fn new(settings: Arc<Settings>) -> Result<Arc<Self>, String> {
        let _ = settings.ensure_dirs();
        // P5: the owner's plugins (plugins.rs): their hooks join the hook config, their skills the skill registry; their
        // agents and MCP servers are read where those load (subagents::defs_with, mcp::configured)
        let (plugins, pw) = crate::plugins::load(&settings);
        for w in pw.iter().chain(plugins.iter().flat_map(|p| p.warnings.iter())) {
            eprintln!("[arc-harness] plugins: {w}");
        }
        let settings = crate::plugins::with_plugin_hooks(settings, &plugins);
        let gate = Arc::new(ApprovalGate::new(crate::approvals::configured_mode(&settings), None, settings.gates.clone(), bus().clone()));
        let skills = std::sync::RwLock::new(Arc::new(Self::build_skills(&settings, &plugins)));
        let index = Arc::new(Index::open(&settings.paths.index_db, "", "")?);
        let queue = Queue::open(&settings.paths.queue_db)?;
        let idle = std::env::var("ARCNAVE_SESSION_IDLE_S").ok().and_then(|v| v.parse().ok()).unwrap_or(900.0);
        let max_idle_chats = std::env::var("ARCNAVE_MAX_IDLE_CHATS").ok().and_then(|v| v.parse().ok()).unwrap_or(64);
        // the built-in UI: ARCNAVE_UI_DIR, else <install root>/ui (Python: harness/ui)
        let ui_dir = std::env::var_os("ARCNAVE_UI_DIR").filter(|v| !v.is_empty()).map(PathBuf::from)
            .unwrap_or_else(|| crate::config::install_root().join("ui"));
        let app = Arc::new(Self { settings, gate, skills, index, queue, chats: Mutex::new(HashMap::new()),
                                  sid_init: Mutex::new(HashMap::new()), session_user: Mutex::new(HashMap::new()),
                                  idle_since: Mutex::new(HashMap::new()), health_cache: Mutex::new(None), idle_evict_s: idle,
                                  max_idle_chats, ui_dir,
                                  model_cache: Mutex::new(HashMap::new()), rate_limits: Mutex::new(HashMap::new()),
                                  metrics: Arc::new(ApiMetrics::default()) });
        app.register_handlers();
        Ok(app)
    }

    /// R6: built-in skills, then the user's uploads, then the plugins' skills.
    fn build_skills(s: &Settings, plugins: &[crate::plugins::Plugin]) -> SkillRegistry {
        SkillRegistry::new(Path::new(&s.paths.skills_dir)).with_user_dir(&crate::skillmgr::user_dir(s)).with_plugins(plugins)
    }

    /// Every skill, switched-off ones included (GET /skills).
    pub fn skills_all(&self) -> Arc<SkillRegistry> {
        self.skills.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// The skills a new chat loads: every skill but the ones the user switched off (ha-12512180.txt:87).
    pub fn skills(&self) -> Arc<SkillRegistry> {
        let off = crate::skillmgr::disabled(&self.settings);
        let all = self.skills_all();
        if off.is_empty() { all } else { Arc::new(all.without(&off)) }
    }

    fn rebuild_skills(&self) {
        let (plugins, _) = crate::plugins::load(&self.settings);
        *self.skills.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::new(Self::build_skills(&self.settings, &plugins));
    }

    /// The picker row a request names (`arc_model`), else the configured default; ("", base settings) when the config
    /// has no picker. An unknown id is an error, so a chat never runs quietly on another model than the one chosen.
    fn model_settings(&self, asked: Option<&str>) -> Result<(String, Arc<Settings>), String> {
        let id = asked.filter(|x| !x.is_empty()).map(String::from).unwrap_or_else(|| self.settings.default_model.clone());
        if id.is_empty() || self.settings.models.is_empty() {
            return Ok((String::new(), self.settings.clone()));
        }
        if let Some(s) = self.model_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&id) {
            return Ok((id, s.clone()));
        }
        let s = Arc::new(self.settings.for_model(&id).map_err(|e| e.0)?);
        self.model_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id.clone(), s.clone());
        Ok((id, s))
    }

    /// The model client for uploads (page rotation check, scanned-page reading): the picker's default row, like a new
    /// chat. Bug 2026-11-25 (owner: "en intha file romba nerama uploading la iruku?"): ingest still used the base `llm`
    /// (the model VM, stopped after its idle timer), so one 250 KB image took 391 s of connect retries before the
    /// upload finished. Without a picker it stays the base `llm`.
    fn ingest_llm(&self) -> LlmClient {
        let s = self.model_settings(None).map(|(_, s)| s).unwrap_or_else(|_| self.settings.clone());
        // scan_route "image" (Claude's PDF design: nothing is transcribed at upload, the model sees the page at message
        // time) leaves only the upright check as a model call during an upload. It is optional and must not hold the
        // upload: with the model down, llm.max_retries 10 (backoff to 32 s) kept a photo on "Reading the pages…" for
        // minutes (owner's screenshot 2026-11-28, upload 1025fc0f551ec058 with an empty pages/). One try, at most 60 s;
        // when it fails the picture is kept as uploaded. Chats keep their own retries.
        if s.ingest.scan_route == "image" && (s.llm.max_retries > 0 || s.llm.timeout_s > 60 || s.llm.timeout_s <= 0) {
            let mut t = (*s).clone();
            t.llm.max_retries = 0;
            t.llm.timeout_s = if t.llm.timeout_s > 0 { t.llm.timeout_s.min(60) } else { 60 };
            return LlmClient::new(Arc::new(t));
        }
        LlmClient::new(s)
    }

    /// GET /models: the picker rows (no keys, no URLs) and which one a new chat uses.
    fn models_list(&self) -> Response<Body> {
        let rows: Vec<Value> = self.settings.models.iter().map(|m| json!({"id": m.id, "label": m.label, "maker": m.maker, "note": m.note,
            "model": m.llm.get("model").cloned().unwrap_or(Value::Null)})).collect();
        json_resp(200, json!({"default": self.settings.default_model, "models": rows, "efforts": self.settings.efforts.keys().collect::<Vec<_>>()}))
    }

    /// POST /complete {arc_model, messages, max_tokens}: one plain model call, thinking off and no tools (chat titles from
    /// the bridge), on the same model as the chat.
    async fn complete(&self, body: Map<String, Value>) -> Response<Body> {
        // CC2-24-20, W017-18: background work (titles) runs on background_model when one is set
        let bg = Some(self.settings.background_model.as_str()).filter(|b| !b.is_empty());
        let (_, ms) = match self.model_settings(bg.or_else(|| body.get("arc_model").and_then(Value::as_str))) {
            Ok(x) => x,
            Err(e) => return err_obj(400, &e, "unknown_model"),
        };
        let msgs = body.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
        let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(body.get("max_tokens").and_then(Value::as_i64).unwrap_or(64).clamp(1, 4096)),
                              reasoning_effort: Some("low".into()), ..Default::default() };
        match LlmClient::new(ms).chat(&msgs, &o).await {
            Ok(r) => json_resp(200, json!({"content": r.content})),
            Err(e) => err_obj(502, &e.to_string(), "model_error"),
        }
    }

    fn user_of(&self, h: &HeaderMap, body: &Map<String, Value>) -> String {
        let u = header(h, "x-user").map(String::from).or_else(|| s_val(body.get("user"))).unwrap_or_else(|| "local".into());
        u.chars().take(64).collect()
    }

    /// The user of the first session_start record of a session's trajectory (a subagent's: its chat's user).
    fn disk_owner(&self, sid: &str) -> Option<String> {
        if !valid_session_id(sid) {
            return None;
        }
        static SUB: OnceLock<Regex> = OnceLock::new();
        if let Some(c) = SUB.get_or_init(|| Regex::new(r"^(.+)-sub[a-z]{1,3}\d+$").unwrap()).captures(sid) {
            if let Some(p) = self.owner_of(&c[1]) {
                return Some(p);
            }
        }
        let p = Path::new(&self.settings.paths.trajectories_dir).join(format!("{sid}.jsonl"));
        let text = std::fs::read_to_string(p).ok()?;
        text.lines().take(5).filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|r| r.get("kind").and_then(Value::as_str) == Some("session_start"))
            .and_then(|r| s_val(r.get("user")))
    }

    fn owner_of(&self, sid: &str) -> Option<String> {
        if let Some(u) = self.session_user.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(sid) {
            return Some(u.clone());
        }
        self.disk_owner(sid)
    }

    fn owner_ok(&self, h: &HeaderMap, sid: &str, body: &Map<String, Value>) -> bool {
        self.owner_of(sid).is_none_or(|o| o == self.user_of(h, body))
    }

    fn chat(&self, sid: &str) -> Option<Arc<Chat>> {
        self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(sid).cloned()
    }

    fn busy(&self, sid: &str) -> bool {
        self.chat(sid).is_some_and(|c| c.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_some_and(|r| r.outcome.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_none()))
    }

    /// A scope this user may read: their own, or a protected (shared) one such as the syllabus (A6).
    fn scope_ok(&self, user: &str, scope: &str) -> bool {
        scope == user || self.settings.gates.protected_scopes.iter().any(|s| s == scope)
    }

    fn sid_init_lock(&self, sid: &str) -> Arc<tokio::sync::Mutex<()>> {
        let mut map = self.sid_init.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        map.entry(sid.to_string()).or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))).clone()
    }

    fn effective_api_token(&self) -> String {
        if !self.settings.api_token.is_empty() {
            return self.settings.api_token.clone();
        }
        std::env::var("ARCNAVE_API_TOKEN").unwrap_or_default()
    }

    fn check_rate_limit(&self, key: &str, max_per_min: usize) -> bool {
        if max_per_min == 0 {
            return true;
        }
        let now = Instant::now();
        let cutoff = now.checked_sub(Duration::from_secs(60)).unwrap_or(now);
        let mut map = self.rate_limits.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if map.len() > 1024 {
            map.retain(|_, q| q.back().is_some_and(|t| *t >= cutoff));
        }
        let q = map.entry(key.to_string()).or_default();
        while q.front().is_some_and(|t| *t < cutoff) {
            q.pop_front();
        }
        if q.len() >= max_per_min {
            return false;
        }
        q.push_back(now);
        true
    }

    fn metrics_text(&self) -> String {
        let active_chats = self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len();
        format!(
            "# HELP arc_harness_requests_total Total HTTP requests handled\n\
             # TYPE arc_harness_requests_total counter\n\
             arc_harness_requests_total {}\n\
             # HELP arc_harness_errors_total Total HTTP 5xx responses\n\
             # TYPE arc_harness_errors_total counter\n\
             arc_harness_errors_total {}\n\
             # HELP arc_harness_active_connections Current open TCP connections\n\
             # TYPE arc_harness_active_connections gauge\n\
             arc_harness_active_connections {}\n\
             # HELP arc_harness_active_chats Current in-memory chats\n\
             # TYPE arc_harness_active_chats gauge\n\
             arc_harness_active_chats {}\n\
             # HELP arc_harness_chat_completions_total Total chat completion requests\n\
             # TYPE arc_harness_chat_completions_total counter\n\
             arc_harness_chat_completions_total {}\n\
             # HELP arc_harness_tokens_total Total model tokens recorded\n\
             # TYPE arc_harness_tokens_total counter\n\
             arc_harness_tokens_total {}\n",
            self.metrics.requests_total.load(Ordering::Relaxed),
            self.metrics.errors_total.load(Ordering::Relaxed),
            self.metrics.active_connections.load(Ordering::Relaxed),
            active_chats,
            self.metrics.chat_completions_total.load(Ordering::Relaxed),
            self.metrics.tokens_total.load(Ordering::Relaxed),
        )
    }

    // ------------------------------------------------------------ request entry
    pub async fn handle(self: &Arc<Self>, req: Request<Incoming>) -> Response<Body> {
        self.metrics.requests_total.fetch_add(1, Ordering::Relaxed);
        let req_id = header(req.headers(), "x-request-id")
            .filter(|s| !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
            .map(String::from)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let mut resp = self.handle_inner(req).await;
        if resp.status().is_server_error() {
            self.metrics.errors_total.fetch_add(1, Ordering::Relaxed);
        }
        if let Ok(hv) = hyper::header::HeaderValue::from_str(&req_id) {
            resp.headers_mut().insert("x-request-id", hv);
        }
        resp
    }

    async fn handle_inner(self: &Arc<Self>, req: Request<Incoming>) -> Response<Body> {
        if let Some(r) = self.guard(&req) {
            return r;
        }
        let (parts, body) = req.into_parts();
        let path = parts.uri.path().to_string();
        let query: HashMap<String, String> = crate::pyurl::parse_qsl(parts.uri.query().unwrap_or("")).into_iter().collect();
        // M-02: rate-limit heavy endpoints, per user and endpoint (rate_limit.* in YAML; ARCNAVE_RATE_LIMIT_PER_MIN
        // overrides the rate). Bug from benchmark logs: a fixed 120/min returned 429 to local parallel eval workers.
        if matches!(path.as_str(), "/v1/chat/completions" | "/ingest" | "/complete") {
            let env_rpm = std::env::var("ARCNAVE_RATE_LIMIT_PER_MIN").ok();
            let max_rpm = rate_limit_per_min(&self.settings.rate_limit, env_rpm.as_deref());
            let user = header(&parts.headers, "x-user").unwrap_or("local");
            let peer = parts.extensions.get::<PeerAddr>().map(|p| p.0.ip());
            let exempt = rate_limit_exempt(&self.settings.rate_limit, user, peer);
            let client_key = format!("{user}:{path}");
            if !exempt && !self.check_rate_limit(&client_key, max_rpm) {
                return json_resp(429, json!({"error": {"message": "rate limit exceeded; try again shortly", "type": "rate_limited"}}));
            }
        }
        let limit = if path == "/ingest" { MAX_UPLOAD_BYTES + (1 << 20) }
                    else if path == "/skills/install" { crate::skillmgr::MAX_ZIP + (1 << 20) } else { MAX_JSON_BYTES };
        if header(&parts.headers, "content-length").and_then(|v| v.parse::<usize>().ok()).is_some_and(|n| n > limit) {
            return json_resp(413, json!({"error": format!("the upload is larger than the limit of {} MB and was not ingested", MAX_UPLOAD_BYTES >> 20)}));
        }
        let body_timeout_s = std::env::var("ARCNAVE_BODY_TIMEOUT_S").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(60);
        let bytes = match tokio::time::timeout(Duration::from_secs(body_timeout_s), http_body_util::Limited::new(body, limit).collect()).await {
            Ok(Ok(b)) => b.to_bytes(),
            Ok(Err(_)) => return json_resp(413, json!({"error": format!("the request is larger than the limit of {} MB", limit >> 20)})),
            Err(_) => return json_resp(408, json!({"error": {"message": "request body read timed out", "type": "request_timeout"}})),
        };
        let h = &parts.headers;
        let m = &parts.method;
        let seg: Vec<&str> = path.trim_matches('/').split('/').collect();
        match (m, seg.as_slice()) {
            (&Method::GET, ["v1", "models"]) => json_resp(200, json!({"object": "list", "data": [{"id": "arcnave", "object": "model", "owned_by": "arcnave"}]})),
            (&Method::POST, ["v1", "chat", "completions"]) => match self.json_body(&bytes) {
                Ok(b) => self.chat_completions(h, b).await,
                Err(r) => r,
            },
            (&Method::GET, ["events", sid]) => self.events(h, sid),
            (&Method::POST, ["approve"]) => match self.json_body(&bytes) { Ok(b) => self.approve(h, b), Err(r) => r },
            (&Method::POST, ["ingest"]) => self.ingest(h, &bytes).await,
            (&Method::GET, ["docs"]) => self.docs(h, &query),
            (&Method::GET, ["search"]) => self.search(h, &query).await,
            (&Method::POST, ["verdict"]) => match self.json_body(&bytes) { Ok(b) => self.verdict(b).await, Err(r) => r },
            (&Method::GET, ["tasks"]) => json_resp(200, json!({"jobs": self.queue.list(50, Some(&self.user_of(h, &query_map(&query))))})),
            (&Method::POST, ["tasks"]) => match self.json_body(&bytes) { Ok(b) => self.tasks_post(h, b), Err(r) => r },
            (&Method::POST, ["tasks", jid, "cancel"]) => json_resp(200, json!({"ok": self.queue.cancel(jid, Some(&self.user_of(h, &Map::new())))})),
            // APP-37-09: pause, resume and run now for scheduled tasks
            (&Method::POST, ["tasks", jid, "pause"]) => json_resp(200, json!({"ok": self.queue.set_paused(jid, Some(&self.user_of(h, &Map::new())), true)})),
            (&Method::POST, ["tasks", jid, "resume"]) => json_resp(200, json!({"ok": self.queue.set_paused(jid, Some(&self.user_of(h, &Map::new())), false)})),
            (&Method::POST, ["tasks", jid, "run"]) => json_resp(200, json!({"ok": self.queue.run_now(jid, Some(&self.user_of(h, &Map::new())))})),
            (&Method::GET, ["sessions"]) => {
                let user = self.user_of(h, &query_map(&query));
                let me = self.clone();
                json_resp(200, json!({"sessions": tokio::task::spawn_blocking(move || me.sessions_of(&user, 100)).await.unwrap_or_default()}))
            }
            (&Method::POST, ["sessions", sid, "cancel"]) => self.session_cancel(h, sid).await,
            (&Method::POST, ["sessions", sid, "send_now"]) => self.session_send_now(h, sid),
            (&Method::POST, ["sessions", sid, "permission_mode"]) => self.session_perm_mode(h, sid, &bytes),
            // one running subagent of this session (Claude Code: stop a single agent from the agent view)
            (&Method::POST, ["sessions", sid, "subagents", sub, "stop"]) => {
                if !self.owner_ok(h, sid, &Map::new()) { forbidden() } else { json_resp(200, json!({"ok": crate::subagents::stop(sid, sub)})) }
            }
            (&Method::POST, ["sessions", sid, "rewind"]) => self.session_rewind(h, sid, &bytes).await,
            (&Method::POST, ["sessions", sid, "compact"]) => self.session_compact(h, sid, &bytes).await,
            (&Method::GET, ["sessions", sid, "checkpoints"]) => self.session_checkpoints(h, sid, &query_map(&query)).await,
            (&Method::GET, ["sessions", sid, "context"]) => self.session_context(h, sid, &query_map(&query)).await,
            (&Method::GET, ["sessions", sid]) => self.session_detail(h, sid),
            (&Method::DELETE, ["sessions", sid]) => self.session_delete(h, sid).await,
            (&Method::GET, ["files"]) => self.files(h, &query).await,
            (&Method::GET, ["memory"]) => match Memory::new(&self.settings, &self.user_of(h, &query_map(&query))) {
                Ok(mem) => text_resp(200, "text/plain; charset=utf-8", if self.settings.fixes.memory_tool { mem.index_text() } else { mem.inject_text() }),
                Err(e) => err_obj(400, &e, "bad_user"),
            },
            (&Method::POST, ["memory"]) => match self.json_body(&bytes) { Ok(b) => self.memory_post(h, b), Err(r) => r },
            (&Method::POST, ["pii"]) => match self.json_body(&bytes) {
                Ok(b) => {
                    let r = scan_pii(b.get("text").and_then(Value::as_str).unwrap_or(""), self.settings.gates.pii_enabled);
                    json_resp(200, json!({"found": r.found, "redacted": r.redacted, "blocked": r.blocked}))
                }
                Err(r) => r,
            },
            (&Method::GET, ["health"]) => self.health(query.get("model").map(String::as_str)).await,
            (&Method::GET, ["livez"]) => json_resp(200, json!({"status": "ok"})),
            (&Method::GET, ["readyz"]) => json_resp(200, json!({"status": "ready"})),
            (&Method::GET, ["metrics"]) => text_resp(200, "text/plain; version=0.0.4; charset=utf-8", self.metrics_text()),
            // P3: the skills a chat can use, for the UI's `/` menu (argument-hint, user-invocable: skills.md:422-425)
            (&Method::GET, ["skills"]) => {
                let sid = query.get("session_id").cloned().unwrap_or_default();
                let reg = if sid.is_empty() { None } else if !self.owner_ok(h, &sid, &Map::new()) { return forbidden() } else {
                    self.chat(&sid).map(|c| c.skills.clone())
                };
                // R6: rows carry `enabled` and `source` (builtin | user | folder | command | plugin)
                let off = crate::skillmgr::disabled(&self.settings);
                json_resp(200, json!({"skills": reg.unwrap_or_else(|| self.skills_all()).ui_rows_with(&off)}))
            }
            // R6 skills management (ha-12512180.txt:10-30, 82-96)
            (&Method::POST, ["skills", "install"]) => self.skill_install(h, &bytes).await,
            (&Method::POST, ["skills", name, "enabled"]) => self.skill_enabled(name, &bytes),
            (&Method::DELETE, ["skills", name]) => self.skill_delete(name),
            (&Method::GET, ["skills", name, "files"]) => self.skill_files(name),
            (&Method::GET, ["skills", name, "file"]) => self.skill_file(name, &query),
            // R7 connectors (ha-11176164.txt:6-29, 56-91)
            (&Method::GET, ["mcp", "servers"]) => self.mcp_servers(h),
            (&Method::PUT, ["mcp", "servers", name]) => self.mcp_server_put(name, &bytes),
            (&Method::DELETE, ["mcp", "servers", name]) => self.mcp_server_delete(name),
            (&Method::POST, ["mcp", "servers", name, "enabled"]) => self.mcp_server_enabled(name, &bytes),
            (&Method::GET, ["mcp", "tool_permissions"]) => json_resp(200, json!({"tools": crate::mcp::tool_permissions(&self.settings)})),
            // M1 OAuth sign-in (mcp.md:1055-1258), M2 the connectors directory, M3 a rendered MCP App calling its server
            (&Method::POST, ["mcp", "servers", name, "auth", "start"]) => self.mcp_auth_start(name).await,
            (&Method::POST, ["mcp", "servers", name, "logout"]) => self.mcp_logout(name).await,
            (&Method::GET, ["mcp", "oauth", "callback"]) => self.mcp_oauth_callback(&query).await,
            (&Method::GET, ["mcp", "directory"]) => self.mcp_directory(),
            (&Method::POST, ["mcp", "call"]) => match self.json_body(&bytes) { Ok(b) => self.mcp_call(h, b).await, Err(r) => r },
            (&Method::POST, ["mcp", "tool_permissions"]) => self.mcp_tool_permission(&bytes),
            // R8 plugins
            (&Method::GET, ["plugins"]) => json_resp(200, json!({"plugins": crate::plugins::listing(&self.settings)})),
            (&Method::POST, ["plugins", name, "enabled"]) => self.plugin_enabled(name, &bytes),
            // R10 memory reset and one topic
            (&Method::POST, ["memory", "reset"]) => self.memory_reset(h, &bytes),
            (&Method::GET, ["memory", "topic"]) => self.memory_topic(h, &query),
            // P5: the chat folder's MCP servers; approve or deny a project server (mcp.md:902, 255)
            (&Method::GET, ["mcp"]) => self.mcp_get(h, &query),
            (&Method::POST, ["mcp"]) => match self.json_body(&bytes) { Ok(b) => self.mcp_post(h, b).await, Err(r) => r },
            (&Method::GET, ["models"]) => self.models_list(),
            (&Method::POST, ["complete"]) => match self.json_body(&bytes) { Ok(b) => self.complete(b).await, Err(r) => r },
            (&Method::GET, [""]) => match std::fs::read_to_string(self.ui_dir.join("index.html")) {
                Ok(t) => text_resp(200, "text/html; charset=utf-8", t),
                Err(_) => text_resp(200, "text/plain; charset=utf-8", "UI not built".into()),
            },
            (&Method::GET, ["static", rest @ ..]) => self.static_file(rest),
            _ => json_resp(404, json!({"error": "not found"})),
        }
    }

    /// The token gate (settings.api_token or ARCNAVE_API_TOKEN: every route but /health, /livez, /readyz), then API2: Origin and Host checks.
    fn guard(&self, req: &Request<Incoming>) -> Option<Response<Body>> {
        let h = req.headers();
        let path = req.uri().path();
        let tok = self.effective_api_token();
        // M1: the OAuth callback is the browser coming back from the service's sign-in page: it has no API token and
        // no same-origin Origin; it accepts only a state this harness issued (single use, 10 minutes, mcp_oauth.rs)
        let callback = req.method() == Method::GET && path == crate::mcp_oauth::CALLBACK_PATH;
        let probe = matches!(path, "/health" | "/livez" | "/readyz");
        if !tok.is_empty() && !probe && !callback {
            let got = header(h, "x-api-token").map(String::from)
                .or_else(|| {
                    header(h, "authorization").map(|a| {
                        let s = if a.len() >= 7 && a[..7].eq_ignore_ascii_case("bearer ") { &a[7..] } else { a };
                        crate::pystr::strip(s).to_string()
                    })
                })
                .unwrap_or_default();
            // constant-time compare (Python hmac.compare_digest)
            let ok = got.len() == tok.len() && got.bytes().zip(tok.bytes()).fold(0u8, |a, (x, y)| a | (x ^ y)) == 0;
            if !ok {
                return Some(json_resp(401, json!({"error": "unauthorized"})));
            }
        }
        let bound_loopback = matches!(self.settings.host.as_str(), "127.0.0.1" | "localhost" | "::1");
        if bound_loopback {
            if let Some(host) = header(h, "host") {
                if !is_valid_loopback_host(host) {
                    return Some(json_resp(403, json!({"error": {"message": "this harness answers only requests addressed to this computer", "type": "bad_host"}})));
                }
            }
        }
        if let Some(origin) = header(h, "origin").filter(|_| !callback) {
            let u = crate::pyurl::urlsplit(origin);
            let same = u.hostname().is_some_and(|n| bound_loopback && matches!(n.as_str(), "127.0.0.1" | "localhost" | "::1"))
                && u.port().map(i64::from) == Some(self.settings.port);
            if !same {
                return Some(json_resp(403, json!({"error": {"message": "requests from web pages are not accepted", "type": "bad_origin"}})));
            }
        }
        None
    }

    /// A1: a body that is not a JSON object is a 400, not a crash.
    #[allow(clippy::result_large_err)]
    fn json_body(&self, b: &[u8]) -> Result<Map<String, Value>, Response<Body>> {
        if b.is_empty() {
            return Ok(Map::new());
        }
        match serde_json::from_slice::<Value>(b) {
            Ok(Value::Object(o)) => Ok(o),
            Ok(_) => Err(json_resp(400, json!({"error": {"message": "the request body must be a JSON object", "type": "bad_request"}}))),
            Err(e) => Err(json_resp(400, json!({"error": {"message": format!("the request body is not valid JSON: {e}"), "type": "bad_request"}}))),
        }
    }

    // ------------------------------------------------------------ chat
    #[allow(clippy::result_large_err)]
    async fn workspace_of(&self, body: &Map<String, Value>, user: &str) -> Result<AnyWorkspace, Response<Body>> {
        if let Some(f) = body.get("folder").filter(|v| !is_falsy(Some(v))) {
            let folder_path = f.as_str().filter(|p| self.settings.sandbox.backend == "native" && Path::new(p).is_dir());
            let Some(p) = folder_path else {
                let shown: String = f.as_str().map(String::from).unwrap_or_else(|| f.to_string()).chars().take(200).collect();
                return Err(err_obj(400, &format!("this harness cannot work in the folder {shown}"), "bad_folder"));
            };
            // P4: a folder chat's file checkpoints live under <data>/checkpoints (checkpointing.md:13-22)
            let fw = FolderWorkspace::new(p).with_checkpoints(Path::new(&self.settings.paths.data_dir));
            return Ok(AnyWorkspace::Folder(fw));
        }
        let name = s_val(body.get("workspace")).unwrap_or_else(|| "default".into());
        let (s, u) = (self.settings.clone(), user.to_string());
        match tokio::task::spawn_blocking(move || Workspace::for_user(&s, &u, &name)).await {
            Ok(Ok(w)) => Ok(AnyWorkspace::Git(w)),
            Ok(Err(e)) => Err(err_obj(400, &e, "bad_workspace")),
            Err(e) => Err(err_obj(500, &e.to_string(), "error")),
        }
    }

    fn web_on_note(&self, sb: &crate::sandbox::Sandbox) -> String {
        if sb.backend == "native" && sb.isolated && sb.isolation == "wsl" {
            let hosts = &self.settings.sandbox.wsl_web_domains;
            return pyfmt(py("api.WEB_ON_NOTE_WSL"), &[("hosts", if hosts.is_empty() { "none".to_string() } else { hosts.join(", ") }.into())]);
        }
        py("api.WEB_ON_NOTE").to_string()
    }

    fn manifest(&self, h: &str) -> Option<Value> {
        if !Regex::new(r"^[0-9a-f]{16}$").unwrap().is_match(h) {
            return None;
        }
        let d = Path::new(&self.settings.paths.uploads_dir).join(h);
        let mut m: Value = std::fs::read_to_string(d.join("manifest.json")).ok().and_then(|t| serde_json::from_str(&t).ok())?;
        // The stored "dir" is the absolute path at ingest time; a data folder that moved since (D:\arcnave-local →
        // D:\arcnave\data, 2026-11-10) left it pointing nowhere and attachments arrived as empty folders (log 2026-11-16).
        // The manifest's own folder is where the upload is now.
        if let Some(o) = m.as_object_mut() {
            o.insert("dir".into(), Value::String(d.display().to_string()));
        }
        Some(m)
    }

    async fn chat_completions(self: &Arc<Self>, h: &HeaderMap, body: Map<String, Value>) -> Response<Body> {
        let model = s_val(body.get("model")).unwrap_or_else(|| "arcnave".into());
        let user = self.user_of(h, &body);
        let stream = !is_falsy(body.get("stream"));
        let msgs = body.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
        let last_user = msgs.iter().rev().find(|m| m.get("role").and_then(Value::as_str) == Some("user"));
        let text = neutralise_markers(&content_text(last_user.and_then(|m| m.get("content"))));
        let sid = s_val(body.get("session_id")).or_else(|| header(h, "x-session").map(String::from)).unwrap_or_else(|| hex(12));
        if !valid_session_id(&sid) {
            return bad_session_id();
        }
        let effort_req = s_val(body.get("effort")).or_else(|| header(h, "x-effort").map(String::from)).unwrap_or_default();
        let effort = if effort_req.is_empty() { "standard".to_string() } else { effort_req.clone() };
        let model_req = s_val(body.get("arc_model"));
        let (model_id, model_set) = match self.model_settings(model_req.as_deref()) {
            Ok(x) => x,
            Err(e) => return err_obj(400, &e, "unknown_model"),
        };
        let created = now_s() as i64;
        let cid = format!("chatcmpl-{}", hex(12));
        if !self.owner_ok(h, &sid, &body) {
            return forbidden();
        }
        let queue_only = !is_falsy(body.get("queue_only"));
        if queue_only && !self.busy(&sid) {
            return not_busy(&sid);
        }
        // Screen first (screen.rs): started now so it runs beside the chat's set-up, and awaited before the message
        // can reach a model (a new run, or the queue of a running one). No decision = no model call.
        let screen_task = {
            let raw = content_text(last_user.and_then(|m| m.get("content")));
            tokio::spawn(async move { crate::screen::screen(&raw).await })
        };
        // R2 / R10: incognito (no memory, no past-chat search, never found by it: ha-11817273.txt:21-22, 82) and the
        // project memory scope (ha-9519177.txt:54, ha-14116274.txt:25); bad values are refused before anything runs
        let incognito = !is_falsy(body.get("incognito"));
        let project = match s_val(body.get("memory_scope")) {
            None => None,
            Some(v) if v == "account" => None,
            Some(v) => match v.strip_prefix("project:") {
                Some(id) if crate::memory::project_id_ok(id) => Some(id.to_string()),
                _ => return err_obj(400, "memory_scope must be \"account\" or \"project:<id>\" (id: letters, digits, '-' or '_', at most 40)", "bad_memory_scope"),
            },
        };
        let account_memory = body.get("account_memory") != Some(&Value::Bool(false));
        // R3: the message box's permission picker
        let perm_mode = match s_val(body.get("permission_mode")) {
            None => None,
            Some(v) => match crate::approvals::picker_mode(&v) {
                Some(m) => Some(m),
                None => return err_obj(400, "permission_mode must be ask, accept_edits, auto or plan", "bad_permission_mode"),
            },
        };
        let use_memory = body.get("memory") != Some(&Value::Bool(false)) && !incognito;
        let ws = match self.workspace_of(&body, &user).await {
            Ok(w) => w,
            Err(r) => return r,
        };
        let mem = match Memory::new(&self.settings, &user) {
            Ok(m) => m,
            Err(e) => return err_obj(400, &e, "bad_user"),
        };
        let pmem = match project.as_deref().map(|p| Memory::for_project(&self.settings, &user, p)) {
            Some(Ok(m)) => Some(m),
            Some(Err(e)) => return err_obj(400, &e, "bad_memory_scope"),
            None => None,
        };
        self.metrics.chat_completions_total.fetch_add(1, Ordering::Relaxed);
        // Serialize concurrent first-time initialization for the same session_id (prevents duplicate Orchestrators).
        let _sid_guard = self.sid_init_lock(&sid);
        let _sid_lock = _sid_guard.lock().await;
        let chat = match self.chat(&sid) {
            Some(c) => {
                // A7: a chat keeps the folder it was opened in
                if crate::sandbox::resolve(ws.path()) != crate::sandbox::resolve(Path::new(&c.workdir)) {
                    return err_obj(409, &format!("this chat works in {}; start a new chat to work in another folder", c.workdir), "workspace_changed");
                }
                c
            }
            None => {
                let mut o = OrchOpts::new(model_set.clone(), &ws.path().display().to_string());
                o.effort = effort.clone();
                let (reg, mcp_rows) = self.chat_tools(&sid, ws.path()).await;
                o.tools = Some(Arc::new(reg));
                // fixes.memory_tool: the user's chats get the memory tool and the index of the memory folder; a chat
                // started with memory off gets neither (Claude help 11817273: "Claude won't use or add to your memory in
                // that chat"), and scheduled runs and the CLI never list the tool
                let mem_tool = use_memory && model_set.fixes.memory_tool;
                let mut allow = agent_tools(&self.settings);
                if mem_tool {
                    allow.push("memory".into());
                }
                // R2 past chats, R13 computer, R14 browser, R16 image search: in the list, offered per message
                // (ChatSwitches::hidden hides them unless the message turns them on)
                allow.extend(CHAT_OPTIONAL_TOOLS.iter().map(|t| t.to_string()));
                o.tool_allowlist = Some(allow);
                o.skills = Some(self.skills());
                o.memory_text = chat_memory_text(&mem, pmem.as_ref(), use_memory, mem_tool, account_memory);
                o.instructions_text = mem.instructions_text();
                // W004-30: the model is told which MCP tools were left out and why
                if let Some(n) = crate::mcp::excluded_note(&mcp_rows) {
                    o.instructions_text = if o.instructions_text.is_empty() { n } else { format!("{}\n\n{n}", o.instructions_text) };
                }
                // M4, mcp.md:1080: servers that need sign-in are named, with the words to tell the user
                if let Some(n) = crate::mcp::needs_auth_note(&mcp_rows) {
                    o.instructions_text = if o.instructions_text.is_empty() { n } else { format!("{}\n\n{n}", o.instructions_text) };
                }
                o.session_id = Some(sid.clone());
                o.user = user.clone();
                o.approvals = Some(self.gate.clone());
                // R12: a sandbox that fails its self-test starts the chat without code tools instead of a 503
                o.sandbox_down_ok = true;
                let mut orch = match Orchestrator::new(o).await {
                    Ok(x) => x,
                    Err(e) => return err_obj(503, &format!("sandbox unavailable (fail-closed): {e}"), "sandbox_unavailable"),
                };
                if let Some(why) = &orch.sandbox_down {
                    // R12 (ha-14479288.txt:40): the user is told code tools are off, and why
                    bus().emit(&sid, "notice", data!("kind" => "sandbox_down", "reason" => why.clone(),
                        "text" => format!("The code sandbox could not start ({}), so this chat runs without shell and code tools. \
                                          Reading and writing files in the chat's folder and web tools still work.", why.chars().take(200).collect::<String>())));
                }
                orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).effort_name = effort.clone();
                if mem_tool {
                    // R10: a project chat's memory tool works in the project's own folder
                    orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).memory_dir = Some(pmem.as_ref().map(|p| p.root.clone()).unwrap_or_else(|| mem.root.clone()));
                }
                let resumed = match orch.load_state() {
                    Ok(true) => {
                        bus().emit(&sid, "session_resumed", data!("messages" => orch.ctx.messages.len()));
                        true
                    }
                    Ok(false) => false,
                    Err(e) => return json_resp(409, json!({"error": {"message": e.0, "type": "session_state_unreadable", "session_id": sid}})),
                };
                // Source: hooks.md:1294-1300 - SessionStart: "startup" for a new chat, "resume" for one loaded from disk;
                // its context goes with the first request
                let mname = model_set.llm.model.clone();
                orch.session_start_hook(if resumed { "resume" } else { "startup" }, &mname).await;
                // P4: write / edit / NotebookEdit save a path's bytes before its first change in a turn (checkpointing.md:17)
                orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).checkpoints = ws.tool_store(&sid);
                let c = Arc::new(Chat { control: orch.control.clone(), workdir: orch.workdir.clone(), workspace: Arc::new(ws), hooks: orch.cmd_hooks.clone(),
                                        skills: orch.skills.clone(), mcp: Mutex::new(mcp_rows), mcp_todo: Mutex::new(vec![]), tctx: orch.tctx.clone(),
                                        orch: Arc::new(tokio::sync::Mutex::new(orch)), run: Mutex::new(None), model: Mutex::new(model_id.clone()) });
                self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(sid.clone(), c.clone());
                c
            }
        };
        self.session_user.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(sid.clone(), user.clone());
        // the model picker changed mid-chat (claude.ai: a new model takes the next message with the same history); a
        // message queued into a running turn keeps the running model
        if model_req.is_some() && *chat.model.lock().unwrap_or_else(std::sync::PoisonError::into_inner) != model_id {
            if let Ok(mut o) = chat.orch.try_lock() {
                let old_id = chat.model.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                let from = self.model_settings(Some(&old_id)).map(|(_, s)| s.llm.model.clone()).unwrap_or_default();
                let to = model_set.llm.model.clone();
                // Source: hooks.md:3633-3646 - from_model, to_model, requested_model, source ("picker")
                let mut f = Map::new();
                f.insert("from_model".into(), json!(from));
                f.insert("to_model".into(), json!(to));
                f.insert("requested_model".into(), json!(model_id));
                f.insert("source".into(), json!("picker"));
                let hooks = chat.hooks.clone();
                let veto = if hooks.active("PreModelSwitch") {
                    let r = hooks.run("PreModelSwitch", Some(&to), f.clone()).await;
                    o.record_hook_runs(&r.runs);
                    // Source: hooks.md:3671-3700 - exit 2, decision block or deny cancels; "ask" is a refusal outside an
                    // interactive /model; a hook that times out blocks the switch
                    (r.blocked || r.ask || r.timed_out).then(|| {
                        let why = if r.blocked { r.reason.clone() } else if r.ask { r.ask_reason.clone() } else { String::new() };
                        if why.is_empty() { "a PreModelSwitch hook blocked the switch".to_string() } else { why }
                    })
                } else {
                    None
                };
                if let Some(why) = veto {
                    o.traj.record("model_switch_blocked", json!({"old": old_id, "new": model_id, "reason": why}));
                    bus().emit(&sid, "model_switch_blocked", data!("old" => old_id, "new" => model_id.clone(), "reason" => why));
                } else {
                    let old = std::mem::replace(&mut *chat.model.lock().unwrap_or_else(std::sync::PoisonError::into_inner), model_id.clone());
                    o.llm = LlmClient::new(model_set.clone());
                    o.traj.record("model_changed", json!({"old": old, "new": model_id}));
                    bus().emit(&sid, "model_changed", data!("old" => old, "new" => model_id.clone()));
                    if hooks.active("PostModelSwitch") {
                        // Source: hooks.md:3747-3751 - plain stdout or additionalContext goes with the next request
                        let r = hooks.run("PostModelSwitch", Some(&to), f).await;
                        o.record_hook_runs(&r.runs);
                        let notes: Vec<String> = r.context.iter().map(|c| pyfmt(py("prompts.HOOK_NOTE"),
                            &[("event", "PostModelSwitch".into()), ("text", c.clone().into())])).collect();
                        o.hook_carry.extend(notes);
                    }
                }
            }
        }
        if !effort_req.is_empty() {
            if let Ok(mut o) = chat.orch.try_lock() {
                if o.set_effort(Some(&effort_req)) {
                    bus().emit(&sid, "effort_changed", data!("effort" => effort_req.clone()));
                }
            }
        }
        // R1-R16: this message's switches (absent fields = as before); the notes go next to the question
        let web_on = !is_falsy(body.get("web")) && self.settings.sandbox.network;
        let msg = MsgSwitches { incognito, project: project.clone(), use_memory, perm_mode, web: web_on };
        let switch_notes = self.apply_switches(&sid, &user, &chat, &body, &msg).await;
        // /compact [focus] (commands.md:72) starts no turn, so it makes no checkpoint (checkpointing.md:19); it runs
        // after the safety screen below, since its focus text goes to the summarizer model
        let compact_cmd = parse_compact(&text);
        let wsp = chat.workspace.clone();
        let (s2, typed) = (sid.clone(), text.clone());
        let turn = if compact_cmd.is_some() { 0 } else {
            tokio::task::spawn_blocking(move || wsp.checkpoint_prompt(&s2, &typed)).await.unwrap_or(0)
        };
        // P3 skills.md:606-611: only user-invocable skills run from `/name`; the rest of the message is their arguments
        let names = chat.skills.user_names();
        let (mut invoked, text) = split_skill_command(&text, &names);
        let mut skill_args = if invoked.is_empty() { String::new() } else { text.clone() };
        // /goal (Claude Code): set, show or clear this chat's completion condition. Status and clear are answered
        // here with no model call; setting one starts a turn with the condition as the directive.
        let mut text = text;
        if let Some(cmd) = crate::goal::parse_command(&text) {
            let reply = match chat.orch.try_lock() {
                Ok(mut o) => o.goal_command(&cmd),
                Err(_) => Some("This chat is still working. Stop it or wait until it finishes, then send /goal again.".to_string()),
            };
            match (reply, cmd) {
                (Some(reply), _) => {
                    if stream {
                        let (tx, rx) = tokio::sync::mpsc::channel(4);
                        let _ = tx.send(chunk(&cid, created, &model, json!({"content": reply}), None)).await;
                        let _ = tx.send(chunk(&cid, created, &model, json!({}), Some("stop"))).await;
                        let _ = tx.send("data: [DONE]\n\n".into()).await;
                        return sse(rx);
                    }
                    let mut out = completion(&cid, created, &model, &reply, 0, 0, None);
                    out["arcnave"] = json!({"session_id": sid, "goal": true});
                    return json_resp(200, out);
                }
                (None, crate::goal::GoalCmd::Set(c)) => text = crate::goal::directive(&c),
                _ => {}
            }
        }
        for n in body.get("skills").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if names.iter().any(|x| x == n) && !invoked.iter().any(|x| x == n) {
                invoked.push(n.into());
            }
        }
        if skill_args.is_empty() && !invoked.is_empty() {
            skill_args = text.clone(); // the bridge sends the names in `skills` and the rest as the text
        }
        let mut task = format!("{text}\n\n{}", date_note(None));
        // SDK-20-37, LOG-01-D110: a message that starts with an unknown /name says that it did not run
        if invoked.is_empty() {
            if let Some(name) = unknown_command(&text, &names) {
                task.push_str(&format!("\n\n[Harness note] `/{name}` is not a command or skill in this app; nothing ran for it. Treat the message as plain text."));
            }
        }
        // the Web toggle, per message; A8: a message without it has Web off
        {
            let web = !is_falsy(body.get("web")) && self.settings.sandbox.network;
            let o = chat.orch.try_lock();
            let tctx = match &o { Ok(o) => Some(o.tctx.clone()), Err(_) => None };
            if let Some(t) = tctx {
                let mut sb = t.sandbox.write().await;
                sb.network = web;
                t.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web = Some(web);
                let off = if sb.backend == "native" { py("api.WEB_OFF_NOTE_NATIVE") } else { py("api.WEB_OFF_NOTE") };
                let on = crate::prompts::web_note_with_sources(&self.web_on_note(&sb), self.settings.fixes.prompt_web_sources);
                task += &format!("\n\n{}", if web { on } else { off.to_string() });
                if web {
                    task += &format!("\n\n{}", crate::prompts::WEB_SEARCH_WHEN_NOTE);
                    task += &format!("\n\n{}", crate::prompts::WEB_READING_NOTE);
                }
            }
        }
        // 2026-11-28 reply style, near the question (prompts_p0b::REPLY_STYLE_NOTE has the sources)
        if self.settings.fixes.reply_style_note {
            task += &format!("\n\n{}", crate::prompts_p0b::REPLY_STYLE_NOTE);
        }
        if let Some(n) = crate::prompts_p0b::romanized_note(&text) {
            task += &format!("\n\n{n}");
        }
        for n in &switch_notes {
            task += &format!("\n\n{n}");
        }
        // attachments by hash (A6: only the caller's own uploads or a shared scope's), summaries before the question
        let mut docs = vec![];
        for hh in body.get("attachments").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            let Some(m) = self.manifest(hh) else { continue };
            let file = m.get("file").and_then(Value::as_str).unwrap_or("");
            let mine = self.index.has_document(&user, file, hh) || m.get("binary").is_some()
                || self.settings.gates.protected_scopes.iter().any(|s| self.index.has_document(s, file, hh));
            if !mine {
                // not silent for a file of no pages (nothing indexed, so never "mine"): chat t_ad2287d011, 2026-11-28, a
                // locked PDF uploaded before ingest refused those was dropped here and the model said one PDF was attached
                if crate::llm::is_falsy(m.get("binary")) && m.get("pages").and_then(Value::as_u64).unwrap_or(0) == 0 {
                    docs.push(format!("[Attachment failed] {file}: no page of it could be read (a password-protected or damaged \
                                       file), so nothing from it reached this chat. Tell the user, and ask for a copy without a password."));
                }
                continue;
            }
            let ing = Ingestor::new(self.settings.clone(), self.ingest_llm(), self.index.clone());
            let wd = PathBuf::from(&chat.workdir);
            let m2 = m.clone();
            match tokio::task::spawn_blocking(move || ing.link_into_workspace(&m2, &wd)).await {
                Ok(Ok(())) => docs.push(format!("[Attached] {}", manifest_summary(&m))),
                // not silent: the model is told the file did not arrive instead of finding an empty folder
                Ok(Err(e)) => docs.push(format!("[Attachment failed] {file}: it could not be copied into this chat ({e}). Tell the user it did not arrive.")),
                Err(e) => docs.push(format!("[Attachment failed] {file}: {e}. Tell the user it did not arrive.")),
            }
        }
        if !docs.is_empty() {
            task = format!("{}\n\n{task}", docs.join("\n\n"));
        }
        let footer = match screen_task.await.map_err(|e| e.to_string()).and_then(|r| r) {
            Err(e) => return err_obj(503, &format!("the safety screen is not available, so the message was not sent to the model: {e}"), "screen_unavailable"),
            Ok(Some(d)) if d.blocks => {
                // the fixed reply is the answer: nothing goes to the model, nothing is added to a running task
                bus().emit(&sid, "blocked", data!("reply" => d.reply.clone(), "category" => d.category.clone(), "action" => d.action.clone()));
                if stream {
                    let (tx, rx) = tokio::sync::mpsc::channel(4);
                    let _ = tx.send(chunk(&cid, created, &model, json!({"content": d.reply}), None)).await;
                    let _ = tx.send(chunk(&cid, created, &model, json!({}), Some("stop"))).await;
                    let _ = tx.send("data: [DONE]\n\n".into()).await;
                    return sse(rx);
                }
                let mut out = completion(&cid, created, &model, &d.reply, 0, 0, None);
                out["arcnave"] = json!({"session_id": sid, "blocked": true, "category": d.category});
                return json_resp(200, out);
            }
            Ok(Some(d)) if d.sensitive && !d.footer.is_empty() => Some(d.footer),
            Ok(_) => None,
        };
        if let Some(focus) = compact_cmd {
            let (reply, info) = match chat.orch.try_lock() {
                Err(_) => ("This chat is still working. Stop it or wait until it finishes, then send /compact again.".to_string(), Value::Null),
                Ok(mut o) => match o.compact_now(focus.as_deref()).await {
                    Ok(v) if v["summarized"] == json!(true) => (format!("Conversation compacted: about {} tokens before, {} after.",
                                                                       v["tokens_before"], v["tokens_after"]), v),
                    Ok(v) => ("Nothing to compact yet.".to_string(), v),
                    Err(e) => (format!("The conversation was not compacted: {e}"), Value::Null),
                },
            };
            if stream {
                let (tx, rx) = tokio::sync::mpsc::channel(4);
                let _ = tx.send(chunk(&cid, created, &model, json!({"content": reply}), None)).await;
                let _ = tx.send(chunk(&cid, created, &model, json!({}), Some("stop"))).await;
                let _ = tx.send("data: [DONE]\n\n".into()).await;
                return sse(rx);
            }
            let mut out = completion(&cid, created, &model, &reply, 0, 0, None);
            out["arcnave"] = json!({"session_id": sid, "compact": info});
            return json_resp(200, out);
        }
        // UserPromptSubmit (hooks.md:1523-1607): after the safety screen passed, before the message reaches a run or a
        // running run's queue. A block refuses the prompt with the reason shown to the user; context goes with it.
        if chat.hooks.active("UserPromptSubmit") {
            let raw = content_text(last_user.and_then(|m| m.get("content")));
            let mut f = Map::new();
            f.insert("prompt".into(), json!(raw));
            let r = chat.hooks.run("UserPromptSubmit", None, f).await;
            if let Ok(o) = chat.orch.try_lock() {
                o.record_hook_runs(&r.runs);
            }
            if r.blocked || r.stop.is_some() {
                let why = if r.blocked { r.reason.clone() } else { r.stop.clone().unwrap_or_default() };
                let why = if why.trim().is_empty() { "no reason given".to_string() } else { why };
                // Source: hooks.md:1605 - the block message ends with the prompt unless suppressOriginalPrompt is set
                let mut reply = format!("This message was blocked by a UserPromptSubmit hook: {why}");
                if !r.suppress_prompt {
                    reply += &format!("\n\nOriginal prompt: {raw}");
                }
                bus().emit(&sid, "prompt_blocked", data!("reply" => reply.clone(), "event" => "UserPromptSubmit"));
                if stream {
                    let (tx, rx) = tokio::sync::mpsc::channel(4);
                    let _ = tx.send(chunk(&cid, created, &model, json!({"content": reply}), None)).await;
                    let _ = tx.send(chunk(&cid, created, &model, json!({}), Some("stop"))).await;
                    let _ = tx.send("data: [DONE]\n\n".into()).await;
                    return sse(rx);
                }
                let mut out = completion(&cid, created, &model, &reply, 0, 0, None);
                out["arcnave"] = json!({"session_id": sid, "hook_blocked": true});
                return json_resp(200, out);
            }
            for c in &r.context {
                task += &format!("\n\n{}", pyfmt(py("prompts.HOOK_NOTE"), &[("event", "UserPromptSubmit".into()), ("text", c.clone().into())]));
            }
        }
        let busy = self.busy(&sid);
        if queue_only && !busy {
            let (w, s2) = (chat.workspace.clone(), sid.clone());
            let _ = tokio::task::spawn_blocking(move || w.mark_rewind(&s2, turn)).await;
            return not_busy(&sid);
        }
        if busy {
            let waiting = chat.control.queue_message(&task);
            if stream {
                let (tx, rx) = tokio::sync::mpsc::channel(4);
                let note = py("api.QUEUED_NOTE");
                let _ = tx.send(chunk(&cid, created, &model, json!({"reasoning_content": format!("\n{note}\n")}), None)).await;
                let _ = tx.send(chunk(&cid, created, &model, json!({}), Some("stop"))).await;
                let _ = tx.send("data: [DONE]\n\n".into()).await;
                return sse(rx);
            }
            let mut out = completion(&cid, created, &model, py("api.QUEUED_NOTE"), 0, 0, None);
            out["arcnave"] = json!({"session_id": sid, "queued": true, "waiting": waiting});
            return json_resp(200, out);
        }
        let mut q = stream.then(|| bus().attach(&sid));
        if let Some(f) = &footer {
            // an allowed message on a sensitive topic: the helpline line goes under this answer (the UI reads the event)
            bus().emit(&sid, "sensitive_footer", data!("text" => f.clone()));
        }
        let run = self.start_run(&sid, &chat, task.clone(), invoked, skill_args);
        let finish = {
            let (me, chat, task, sid, project) = (self.clone(), chat.clone(), task.clone(), sid.clone(), project.clone());
            move |r: Option<RunResult>| async move {
                let w = chat.workspace.clone();
                let msg = format!("session {sid}: {}", task.chars().take(60).collect::<String>());
                let s3 = sid.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    if let AnyWorkspace::Git(g) = &*w {
                        g.commit(&msg);
                    }
                    w.end_turn(&s3);
                }).await;
                // fixes.memory_tool: no after-the-chat note. Claude help 11817273: "Claude saves memory as a set of
                // individual topics as you chat, rather than summarizing conversations after they end"
                if let (Some(r), true) = (r, use_memory && !me.settings.fixes.memory_tool) {
                    let owner = me.owner_of(&sid).unwrap_or_default();
                    // R10: a project chat's notes go to the project's memory
                    let m = match project.as_deref() { Some(p) => Memory::for_project(&me.settings, &owner, p), None => Memory::new(&me.settings, &owner) };
                    if let Ok(m) = m {
                        m.note_session(&sid, &task, &r.final_text);
                    }
                }
            }
        };
        if !stream {
            run.done.notified().await;
            let out = run.outcome.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            return match out {
                Some(Outcome::Done(r)) => {
                    finish(Some(r.clone())).await;
                    let foot = footer.as_ref().map(|f| format!("\n\n{f}")).unwrap_or_default();
                    let mut o = completion(&cid, created, &model, &format!("{}{foot}\n\n{}", r.final_text, r.receipt), r.prompt_tokens, r.completion_tokens, Some(r.cached_tokens));
                    // P0-A (SDK-07-75 / SDK-07-77 / SDK-32-143): every run end carries its subtype, terminal reason,
                    // is_error, turns, usage and session id, so a client can branch on why it stopped and resume
                    let (subtype, terminal, is_error, stop_reason) = crate::orchestrator::result_subtype(&r.stopped_by);
                    o["arcnave"] = json!({"session_id": sid, "steps": r.steps, "num_turns": r.steps, "tool_calls": r.tool_calls,
                                          "interventions": r.interventions, "files": r.files, "stopped_by": r.stopped_by,
                                          "subtype": subtype, "terminal_reason": terminal, "is_error": is_error, "stop_reason": stop_reason,
                                          "duration_s": r.wall_s, "usage": {"prompt_tokens": r.prompt_tokens,
                                          "completion_tokens": r.completion_tokens, "reasoning_tokens": r.reasoning_tokens,
                                          "cached_tokens": r.cached_tokens}});
                    if r.stopped_by == "length" {
                        o["choices"][0]["finish_reason"] = json!("length");
                    }
                    // R15 (ha-11647753.txt:15-21, 33): a chat whose context is full offers a new chat
                    if r.stopped_by == "context_full" {
                        o["arcnave"]["reason"] = json!("context_full");
                        o["arcnave"]["action"] = json!("new_chat");
                    }
                    json_resp(200, o)
                }
                Some(Outcome::Error(e)) => json_resp(500, json!({"error": {"message": e, "type": "run_error"}})),
                _ => json_resp(499, json!({"error": {"message": "the run was stopped", "type": "cancelled"}})),
            };
        }
        let (tx, rx) = tokio::sync::mpsc::channel::<String>(256);
        let claimed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        {
            // the response body never started (the client was gone before the headers went out): the run stops
            let (claimed, abort) = (claimed.clone(), run.abort.clone());
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs_f64(STREAM_CLAIM_S)).await;
                if !claimed.load(std::sync::atomic::Ordering::SeqCst) {
                    abort.abort();
                }
            });
        }
        let sub_queue = q.take();
        tokio::spawn(async move {
            claimed.store(true, std::sync::atomic::Ordering::SeqCst);
            let mut sub = bus().subscribe(&sid, false, 0, sub_queue);
            let mut gone = false;
            while let Some(ev) = sub.next().await {
                let t = ev.get("type").and_then(Value::as_str).unwrap_or("");
                let s = |k: &str| ev.get(k).map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_default();
                let c = match t {
                    "content" => Some(json!({"content": s("text")})),
                    "tool_start" => Some(json!({"reasoning_content": format!("\n⚙ {}({})\n", s("name"), short(ev.get("args").unwrap_or(&Value::Null)))})),
                    "tool_end" => Some(json!({"reasoning_content": format!("↳ {}\n", s("result").chars().take(300).collect::<String>())})),
                    "hook" => Some(json!({"reasoning_content": format!("\n[harness:{}]\n", s("name"))})),
                    "plan" => Some(json!({"reasoning_content": format!("\nPlan:\n{}\n", s("text"))})),
                    "approval_request" => Some(json!({"reasoning_content": format!("\n⚠ Approval needed [{}]: {} — POST /approve\n", s("request_id"), s("action"))})),
                    "receipt" => Some(json!({"reasoning_content": format!("\n{}", s("text"))})),
                    "run_end" => break,
                    _ => None,
                };
                if let Some(d) = c {
                    if tx.send(chunk(&cid, created, &model, d, None)).await.is_err() {
                        gone = true;
                        break;
                    }
                }
            }
            drop(sub);
            if gone {
                // the client went away before the run ended: nobody can read the answer, so the run stops
                run.abort.abort();
            }
            if run.outcome.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_none() {
                run.done.notified().await;
            }
            let out = run.outcome.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            let r = match out {
                Some(Outcome::Cancelled) | None => {
                    let _ = tx.send(chunk(&cid, created, &model, json!({"reasoning_content": "\n[stopped by the user]\n"}), None)).await;
                    None
                }
                Some(Outcome::Error(e)) => {
                    let _ = tx.send(chunk(&cid, created, &model, json!({"content": format!("\n(The run stopped because of an error: {})", e.chars().take(300).collect::<String>())}), None)).await;
                    None
                }
                Some(Outcome::Done(r)) => {
                    if r.final_text.is_empty() {
                        let _ = tx.send(chunk(&cid, created, &model, json!({"content": "(no final answer; see receipt)"}), None)).await;
                    }
                    if let Some(f) = &footer {
                        let _ = tx.send(chunk(&cid, created, &model, json!({"content": format!("\n\n{f}")}), None)).await;
                    }
                    Some(r)
                }
            };
            finish(r).await;
            let _ = tx.send(chunk(&cid, created, &model, json!({}), Some("stop"))).await;
            let _ = tx.send("data: [DONE]\n\n".into()).await;
        });
        sse(rx)
    }

    /// The run of one message: run_session in its own task; a supervisor records how it ended, closes a stopped
    /// run (on_cancelled), sends run_end, ends the session's waiting approvals and arms the idle eviction.
    fn start_run(self: &Arc<Self>, sid: &str, chat: &Arc<Chat>, task: String, invoked: Vec<String>, skill_args: String) -> Arc<RunHandleShared> {
        self.idle_since.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        let outcome = Arc::new(Mutex::new(None));
        let done = Arc::new(tokio::sync::Notify::new());
        let orch = chat.orch.clone();
        let inner = tokio::spawn(async move {
            let mut o = orch.lock().await;
            o.invoked_skills = invoked;
            o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skill_args = skill_args;
            o.run_session(&task).await
        });
        let abort = inner.abort_handle();
        let h = Arc::new(RunHandleShared { abort: abort.clone(), outcome: outcome.clone(), done: done.clone() });
        *chat.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(RunHandle { abort, outcome: outcome.clone(), done: done.clone() });
        let (me, sid, orch) = (self.clone(), sid.to_string(), chat.orch.clone());
        tokio::spawn(async move {
            let res = match inner.await {
                Ok(Ok(r)) => Outcome::Done(r),
                Ok(Err(e)) => Outcome::Error(e),
                // audit H2 (2026-11-29): a panicking run was shown as "[stopped by the user]". tokio's JoinError tells
                // the two apart (JoinError::is_panic / into_panic); the Claude Agent SDK ends a crashed loop as an
                // error, never as a user stop (result subtype `error_during_execution`, SDK agent-loop.txt:322, 329 in
                // docs/reference/anthropic-raw/inv/raw/SDK). The run is closed like any errored run (stopped_by
                // "error" and a "Run stopped by an error: ..." receipt, which the bridge already turns into an error).
                Err(je) if je.is_panic() => {
                    let msg = crate::applog::panic_text(&*je.into_panic());
                    let err = format!("internal error (the harness crashed: {})", msg.chars().take(300).collect::<String>());
                    crate::applog::error(&format!("run {sid}: {err}"));
                    // closing runs in its own task: a second panic there is caught as a JoinError and the run still ends
                    let (o2, e2) = (orch.clone(), err.clone());
                    if let Err(e) = tokio::spawn(async move { o2.lock().await.on_crashed(&e2).await }).await {
                        crate::applog::error(&format!("run {sid}: closing the crashed run failed too: {e}"));
                    }
                    Outcome::Error(err)
                }
                Err(_) => {
                    orch.lock().await.on_cancelled().await;
                    Outcome::Cancelled
                }
            };
            // R15: run_end says how the run ended; a full context adds reason "context_full" and action "new_chat"
            // (ha-11647753.txt:15-21, 33: Claude offers a new chat when a conversation reaches its context limit)
            let mut end = Map::new();
            match &res {
                Outcome::Done(r) => {
                    end.insert("stopped_by".into(), json!(r.stopped_by));
                    if r.stopped_by == "context_full" {
                        end.insert("reason".into(), json!("context_full"));
                        end.insert("action".into(), json!("new_chat"));
                    }
                }
                Outcome::Error(_) => { end.insert("stopped_by".into(), json!("error")); }
                Outcome::Cancelled => { end.insert("stopped_by".into(), json!("cancelled")); }
            }
            // audit H1: how each run ended goes to the debug log (applog)
            match &res {
                Outcome::Done(r) => crate::applog::info(&format!("run {sid} ended: {} ({} steps, {} tool calls, {:.1} s)",
                                                                 r.stopped_by, r.steps, r.tool_calls, r.wall_s)),
                Outcome::Error(e) => crate::applog::error(&format!("run {sid} ended with an error: {e}")),
                Outcome::Cancelled => crate::applog::info(&format!("run {sid} ended: cancelled")),
            }
            // a run's browser contexts close when it ends, however it ended (tools/browser.rs end_session)
            crate::tools::browser::end_session(&sid).await;
            *outcome.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(res);
            bus().emit(&sid, "run_end", end);
            me.gate.cancel_session(&sid);
            done.notify_waiters();
            done.notify_one();
            me.arm_evict(&sid);
        });
        h
    }

    /// Immediately drop a session from in-memory maps, saving and closing its orchestrator.
    async fn evict_session_now(self: &Arc<Self>, sid: &str) {
        self.idle_since.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        self.session_user.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        self.sid_init.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        let gone = self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        if let Some(c) = gone {
            // Source: hooks.md:3757-3775 - SessionEnd, reason "other"; output ignored
            c.hooks.fire_and_forget("SessionEnd", Some("other"), data!("reason" => "other"));
            self.gate.cancel_session(sid);
            let mut o = c.orch.lock().await;
            o.save_state();
            o.close();
        }
        crate::checkpoints::evict_session(sid);
        bus().drop_session(sid);
    }

    /// After a run: once the session has had no run and no event subscriber for idle_evict_s, drop it from memory.
    /// Also enforces an LRU cap (`max_idle_chats`) on unsubscribed idle sessions to bound memory under burst traffic.
    fn arm_evict(self: &Arc<Self>, sid: &str) {
        let stamp = now_s();
        let to_evict: Vec<String> = {
            let mut idle = self.idle_since.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            idle.insert(sid.to_string(), stamp);
            if self.max_idle_chats > 0 && idle.len() > self.max_idle_chats {
                let mut candidates: Vec<(f64, String)> = idle
                    .iter()
                    .filter(|(k, _)| k.as_str() != sid && !self.busy(k) && bus().subscribers(k) == 0)
                    .map(|(k, v)| (*v, k.clone()))
                    .collect();
                candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                let excess = idle.len().saturating_sub(self.max_idle_chats);
                let victims: Vec<String> = candidates.into_iter().take(excess).map(|(_, k)| k).collect();
                for v in &victims {
                    idle.remove(v);
                }
                victims
            } else {
                Vec::new()
            }
        };
        for victim in to_evict {
            let me = self.clone();
            tokio::spawn(async move {
                if !me.busy(&victim) && bus().subscribers(&victim) == 0 {
                    me.evict_session_now(&victim).await;
                }
            });
        }
        let (me, sid) = (self.clone(), sid.to_string());
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs_f64(me.idle_evict_s)).await;
                if me.idle_since.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&sid) != Some(&stamp) || me.busy(&sid) {
                    return; // a later run started or ended: its own timer decides
                }
                if bus().subscribers(&sid) == 0 {
                    break;
                }
            }
            me.evict_session_now(&sid).await;
        });
    }

    fn events(&self, h: &HeaderMap, sid: &str) -> Response<Body> {
        if !valid_session_id(sid) {
            return bad_session_id();
        }
        let empty = Map::new();
        if !self.owner_ok(h, sid, &empty) {
            return forbidden();
        }
        // A10: the first subscriber of a session nobody opened claims it for their user
        if self.owner_of(sid).is_none() {
            self.session_user.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(sid.to_string(), self.user_of(h, &empty));
        }
        let after = header(h, "last-event-id").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0).max(0);
        let (tx, rx) = tokio::sync::mpsc::channel::<String>(256);
        let sid = sid.to_string();
        tokio::spawn(async move {
            if tx.send(sse_format(&json!({"type": "hello", "session": sid, "ts": now_s()}))).await.is_err() {
                return;
            }
            let mut sub = bus().subscribe(&sid, true, after, None);
            loop {
                tokio::select! {
                    _ = tx.closed() => break,
                    ev = sub.next() => {
                        let Some(ev) = ev else { break };
                        if tx.send(sse_format(&ev)).await.is_err() {
                            break;
                        }
                    }
                }
            }
        });
        sse(rx)
    }

    fn approve(&self, h: &HeaderMap, body: Map<String, Value>) -> Response<Body> {
        let rid = body.get("request_id").and_then(Value::as_str).unwrap_or("").to_string();
        let val = if body.contains_key("answer") { body["answer"].clone() } else {
            match body.get("approved") {
                Some(Value::Bool(b)) => json!(b),
                Some(v) => json!(["1", "true", "yes"].contains(&crate::pystr::strip(&v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).to_lowercase().as_str())),
                None => json!(false),
            }
        };
        // CC2-19-4, LOG-01-326, SDK-12-19: a Yes or No may carry the user's note; a confirm gets {approved, comment}
        let comment = body.get("comment").and_then(Value::as_str).map(str::trim).filter(|c| !c.is_empty());
        let val = match comment {
            Some(c) if self.gate.kind_of(&rid) == Some("confirm") => json!({"approved": val, "comment": c}),
            _ => val,
        };
        let sid = s_val(body.get("session_id")).or_else(|| header(h, "x-session").map(String::from));
        if let Some(s) = &sid {
            if !(valid_session_id(s) && self.owner_ok(h, s, &body)) {
                return forbidden();
            }
        }
        if let Some(asked) = self.gate.owner_of(&rid) {
            if !self.owner_ok(h, &asked, &body) {
                return forbidden();
            }
        }
        json_resp(200, json!({"ok": self.gate.resolve(&rid, val, sid.as_deref())}))
    }

    async fn ingest(&self, h: &HeaderMap, bytes: &Bytes) -> Response<Body> {
        let ctype = header(h, "content-type").unwrap_or("");
        let Some(form) = parse_multipart(ctype, bytes) else { return json_resp(400, json!({"error": "file missing"})) };
        let user = self.user_of(h, &Map::new());
        let field = |k: &str| form.iter().find(|p| p.name == k && p.filename.is_none()).map(|p| String::from_utf8_lossy(&p.data).into_owned()).filter(|s| !s.is_empty());
        let scope = field("scope").unwrap_or_else(|| user.clone());
        let sid = field("session_id").unwrap_or_else(|| "ingest".into());
        if !valid_session_id(&sid) {
            return bad_session_id();
        }
        let force = field("force_vlm").is_some_and(|v| ["1", "true"].contains(&v.to_lowercase().as_str()));
        let Some(up) = form.iter().find(|p| p.name == "file" && p.filename.is_some()) else { return json_resp(400, json!({"error": "file missing"})) };
        if self.settings.gates.protected_scopes.contains(&scope) {
            return json_resp(403, json!({"error": format!("scope '{scope}' cannot be written through the API")}));
        }
        if scope != user {
            // A6: a user writes only their own scope (another user's search would serve the planted text)
            return json_resp(403, json!({"error": format!("scope '{scope}' belongs to another user")}));
        }
        if up.data.len() > MAX_UPLOAD_BYTES {
            return json_resp(413, json!({"error": format!("the file is larger than the upload limit of {} MB and was not ingested", MAX_UPLOAD_BYTES >> 20)}));
        }
        let tmp = Path::new(&self.settings.paths.uploads_dir).join("incoming");
        let _ = std::fs::create_dir_all(&tmp);
        let fname = Path::new(up.filename.as_deref().unwrap_or("")).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty())
            .unwrap_or_else(|| "file".into());
        let dst = tmp.join(format!("{}_{fname}", hex(6)));
        if let Err(e) = std::fs::write(&dst, &up.data) {
            return json_resp(500, json!({"error": e.to_string()}));
        }
        let ing = Ingestor::new(self.settings.clone(), self.ingest_llm(), self.index.clone());
        let r = ing.ingest(&dst, &scope, &sid, force).await;
        let _ = std::fs::remove_file(&dst);
        match r {
            Ok(m) => json_resp(200, m),
            Err(e) if e.starts_with("UnsupportedFormat: ") => json_resp(415, json!({"error": e.trim_start_matches("UnsupportedFormat: ")})),
            Err(e) => json_resp(500, json!({"error": e})),
        }
    }

    fn docs(&self, h: &HeaderMap, q: &HashMap<String, String>) -> Response<Body> {
        let user = self.user_of(h, &Map::new());
        let scope = q.get("scope").cloned().unwrap_or_else(|| "local".into());
        if !self.scope_ok(&user, &scope) {
            return forbidden_scope(&scope);
        }
        let docs: Vec<Value> = self.index.list_documents(&scope).into_iter().map(|(d, n)| json!({"doc": d, "chunks": n})).collect();
        json_resp(200, json!({"scope": scope, "documents": docs}))
    }

    async fn search(&self, h: &HeaderMap, q: &HashMap<String, String>) -> Response<Body> {
        let user = self.user_of(h, &Map::new());
        let scope = q.get("scope").cloned().unwrap_or_else(|| "local".into());
        if !self.scope_ok(&user, &scope) {
            return forbidden_scope(&scope);
        }
        let k = match q.get("k").map(|k| crate::pystr::strip(k).parse::<i64>()) {
            None => 8,
            Some(Ok(k)) if k >= 1 => k.min(SEARCH_K_MAX),
            _ => return json_resp(400, json!({"error": format!("k must be a whole number from 1 to {SEARCH_K_MAX}")})),
        };
        let hits = self.index.search(&scope, q.get("q").map(String::as_str).unwrap_or(""), k as usize, true).await;
        json_resp(200, json!({"hits": hits}))
    }

    async fn verdict(&self, body: Map<String, Value>) -> Response<Body> {
        let v = Verdict::new(LlmClient::new(self.settings.clone()), None, &self.settings.gates.decider_url);
        let s = |k: &str| body.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let key = s_val(body.get("answer_key")).or_else(|| extract_key(&s("user_text")));
        let options: Vec<String> = body.get("options").and_then(Value::as_array).map(|a| a.iter().map(|o| o.as_str().map(String::from).unwrap_or_else(|| o.to_string())).collect()).unwrap_or_default();
        let n = match body.get("n_samples") {
            None | Some(Value::Null) => 3,
            Some(x) => match x.as_i64().or_else(|| x.as_str().and_then(|t| t.trim().parse().ok())) {
                Some(n) => n.clamp(1, VERDICT_SAMPLES_MAX),
                None => return json_resp(400, json!({"error": "n_samples must be a whole number"})),
            },
        };
        let explain = body.get("explain").map(|e| !is_falsy(Some(e))).unwrap_or(true);
        let r = v.run(&s("question"), &options, &s("user_text"), key.as_deref(), n as usize, explain).await.to_json();
        let mut out = Map::new();
        for k in ["answer", "confidence", "votes", "probs", "user_claim", "user_claim_supported", "answer_key", "key_matches", "explanation", "decider"] {
            out.insert(k.into(), r[k].clone());
        }
        json_resp(200, Value::Object(out))
    }

    fn tasks_post(&self, h: &HeaderMap, body: Map<String, Value>) -> Response<Body> {
        let kind = s_val(body.get("kind")).unwrap_or_else(|| "agent_task".into());
        let mut payload = body.get("payload").and_then(Value::as_object).cloned().unwrap_or_default();
        if !self.queue.has_handler(&kind) {
            return json_resp(400, json!({"error": format!("unknown job kind {}", crate::pystr::repr(&kind))}));
        }
        let (run_at, every) = (body.get("run_at").cloned().unwrap_or(Value::Null), body.get("every_s").cloned().unwrap_or(Value::Null));
        for (name, v) in [("run_at", &run_at), ("every_s", &every)] {
            let ok = matches!(v, Value::Null) || v.as_f64().is_some_and(|f| f.is_finite() && f >= 0.0) && !v.is_boolean();
            if !ok {
                let what = if name == "run_at" { "a Unix time in seconds" } else { "a number of seconds" };
                return json_resp(400, json!({"error": format!("{name} must be {what} (a JSON number), got {}", py_dumps(v))}));
            }
        }
        if every.as_f64().is_some_and(|e| e < MIN_EVERY_S) {
            return json_resp(400, json!({"error": format!("every_s must be at least {} seconds, got {}", MIN_EVERY_S as i64, py_dumps(&every))}));
        }
        let user = self.user_of(h, &body);
        if kind == "ingest" {
            let f = crate::sandbox::resolve(Path::new(payload.get("file").and_then(Value::as_str).unwrap_or("")));
            if !crate::sandbox::is_within(&f, &crate::sandbox::resolve(Path::new(&self.settings.paths.uploads_dir))) {
                return json_resp(400, json!({"error": "ingest jobs may only name files under the uploads folder"}));
            }
            // A2: a scheduled ingest may not write a protected scope, nor another user's (A6)
            let scope = s_val(payload.get("scope")).unwrap_or_else(|| "local".into());
            if self.settings.gates.protected_scopes.contains(&scope) || scope != user {
                return json_resp(403, json!({"error": format!("scope '{scope}' cannot be written through the API")}));
            }
        }
        payload.insert("user".into(), json!(user));
        match self.queue.add(&kind, &Value::Object(payload), &run_at, &every, &user) {
            Ok(id) => json_resp(200, json!({"id": id})),
            Err(e) => json_resp(400, json!({"error": e})),
        }
    }

    fn sessions_of(&self, user: &str, limit: usize) -> Vec<Value> {
        let mut out = vec![];
        for p in Trajectory::list_sessions(None, &self.settings) {
            if out.len() >= limit {
                break;
            }
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if self.owner_of(&stem).as_deref() != Some(user) {
                continue;
            }
            let mut s = summarize_session(&p);
            s["id"] = json!(stem);
            out.push(s);
        }
        out
    }

    async fn session_cancel(&self, h: &HeaderMap, sid: &str) -> Response<Body> {
        if !self.owner_ok(h, sid, &Map::new()) {
            return forbidden();
        }
        let abort = self.chat(sid).and_then(|c| c.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().filter(|r| r.outcome.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_none()).map(|r| r.abort.clone()));
        match abort {
            Some(a) => {
                self.gate.cancel_session(sid);
                a.abort();
                json_resp(200, json!({"ok": true}))
            }
            None => json_resp(200, json!({"ok": false})),
        }
    }

    /// 2026-11-28 (owner: "even in auto allow kekuthu"): the picker changed while an answer ran, but the harness kept
    /// the mode the message was sent with. Claude Code switches a running session's mode from its mode selector
    /// ("During a session", permission-modes.md:166-235), and the next tool call follows it (subagents too: the gate's
    /// mode is the chat's). Plan mode changes what the agent may do inside the run, so going in or out of plan still
    /// waits for the next message.
    fn session_perm_mode(&self, h: &HeaderMap, sid: &str, bytes: &Bytes) -> Response<Body> {
        if !self.owner_ok(h, sid, &Map::new()) {
            return forbidden();
        }
        let v: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
        let Some(pm) = v.get("mode").and_then(Value::as_str).and_then(crate::approvals::picker_mode) else {
            return json_resp(400, json!({"error": "mode must be ask, accept_edits, auto or plan"}));
        };
        let prev = self.gate.session_mode(sid).unwrap_or(self.gate.mode);
        if pm == crate::approvals::Mode::Plan || prev == crate::approvals::Mode::Plan {
            return json_resp(200, json!({"ok": false, "next_message": true}));
        }
        if prev != pm {
            self.gate.set_session_mode(sid, Some(pm));
            bus().emit(sid, "permission_mode", data!("mode" => crate::approvals::picker_name(pm), "by" => "picker"));
        }
        json_resp(200, json!({"ok": true, "mode": crate::approvals::picker_name(self.gate.mode_for(sid))}))
    }

    fn session_send_now(&self, h: &HeaderMap, sid: &str) -> Response<Body> {
        if !self.owner_ok(h, sid, &Map::new()) {
            return forbidden();
        }
        let ok = self.busy(sid) && self.chat(sid).is_some_and(|c| c.control.send_now());
        json_resp(200, json!({"ok": ok}))
    }

    fn session_detail(&self, h: &HeaderMap, sid: &str) -> Response<Body> {
        if !valid_session_id(sid) {
            return bad_session_id();
        }
        if !self.owner_ok(h, sid, &Map::new()) {
            return forbidden();
        }
        let p = Path::new(&self.settings.paths.trajectories_dir).join(format!("{sid}.jsonl"));
        if !p.exists() {
            return json_resp(404, json!({"error": "not found"}));
        }
        json_resp(200, json!({"id": sid, "records": Trajectory::read(&p)}))
    }

    /// The chat's orchestrator for an operation outside a run: the open chat's, or one loaded from disk for it.
    #[allow(clippy::result_large_err)]
    async fn held_orch(&self, sid: &str, body: &Map<String, Value>, ws: &AnyWorkspace, user: &str) -> Result<Held, Response<Body>> {
        if let Some(c) = self.chat(sid) {
            return Ok(Held::Live(c.orch.clone().lock_owned().await));
        }
        let mut o = OrchOpts::new(self.settings.clone(), &ws.path().display().to_string());
        o.effort = s_val(body.get("effort")).unwrap_or_else(|| "standard".into());
        o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
        o.tool_allowlist = Some(agent_tools(&self.settings));
        o.skills = Some(self.skills());
        o.session_id = Some(sid.to_string());
        o.user = user.to_string();
        o.approvals = Some(self.gate.clone());
        match Orchestrator::new(o).await {
            Err(e) => Err(err_obj(503, &format!("sandbox unavailable (fail-closed): {e}"), "sandbox_unavailable")),
            Ok(mut orch) => match orch.load_state() {
                Err(e) => {
                    orch.close();
                    Err(json_resp(409, json!({"error": {"message": e.0, "type": "session_state_unreadable", "session_id": sid}})))
                }
                Ok(_) => Ok(Held::Temp(orch)),
            },
        }
    }

    /// Owner, id and idle checks shared by the session operations; the workspace of the session.
    #[allow(clippy::result_large_err)]
    async fn session_op(&self, h: &HeaderMap, sid: &str, body: &Map<String, Value>, idle: bool) -> Result<(String, Arc<AnyWorkspace>), Response<Body>> {
        if !valid_session_id(sid) {
            return Err(bad_session_id());
        }
        if !self.owner_ok(h, sid, body) {
            return Err(forbidden());
        }
        if idle && self.busy(sid) {
            return Err(json_resp(409, json!({"error": "a run is in progress in this session; stop it first"})));
        }
        let user = self.user_of(h, body);
        if let Some(c) = self.chat(sid) {
            return Ok((user, c.workspace.clone()));
        }
        Ok((user.clone(), Arc::new(self.workspace_of(body, &user).await?)))
    }

    /// Rewind (Claude Code checkpointing.md:32-57). `mode`: "code" (files only), "conversation" (history only), "both",
    /// "summarize_from" or "summarize_upto" (a summary of the history from / before that message; files untouched),
    /// with optional `instructions` for a summary (checkpointing.md:55-57). Without `mode` the older flags `files` and
    /// `conversation` (both default true) still decide. `prompt` is the selected message as typed, for the input field
    /// after a conversation restore or summarize-from (checkpointing.md:43; empty for summarize-up-to: :45).
    async fn session_rewind(self: &Arc<Self>, h: &HeaderMap, sid: &str, bytes: &Bytes) -> Response<Body> {
        let body: Map<String, Value> = serde_json::from_slice::<Value>(bytes).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
        if !valid_session_id(sid) {
            return bad_session_id();
        }
        if !self.owner_ok(h, sid, &body) {
            return forbidden();
        }
        let turn = match body.get("user_turn").and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))) {
            Some(t) => t,
            None => return json_resp(400, json!({"error": "user_turn (1-based number of a user message) is required"})),
        };
        if turn < 1 {
            return json_resp(400, json!({"error": "user_turn starts at 1"}));
        }
        let mode = s_val(body.get("mode"));
        // (files, conversation, summarize: Some(from))
        let (files, conv, summarize) = match mode.as_deref() {
            None => (body.get("files") != Some(&Value::Bool(false)), body.get("conversation") != Some(&Value::Bool(false)), None),
            Some("code") => (true, false, None),
            Some("conversation") => (false, true, None),
            Some("both") => (true, true, None),
            Some("summarize_from") => (false, false, Some(true)),
            Some("summarize_upto") => (false, false, Some(false)),
            Some(m) => return json_resp(400, json!({"error": format!("unknown mode {}: use code, conversation, both, summarize_from or summarize_upto", crate::pystr::repr(m))})),
        };
        let instructions = s_val(body.get("instructions"));
        let (user, ws) = match self.session_op(h, sid, &body, true).await {
            Ok(x) => x,
            Err(r) => return r,
        };
        let mut out = json!({"session_id": sid, "user_turn": turn, "mode": mode.clone().unwrap_or_else(|| "legacy".into())});
        let typed = {
            let (w, s2) = (ws.clone(), sid.to_string());
            tokio::task::spawn_blocking(move || w.prompt_of(&s2, turn)).await.ok().flatten()
        };
        if files {
            let (w, s2) = (ws.clone(), sid.to_string());
            out["files"] = tokio::task::spawn_blocking(move || w.rewind_files(&s2, turn)).await.unwrap_or(Value::Null);
        }
        if conv || summarize.is_some() {
            let mut held = match self.held_orch(sid, &body, &ws, &user).await {
                Ok(x) => x,
                Err(r) => return r,
            };
            let key = if conv { "conversation" } else { "summary" };
            let r = match summarize {
                None => held.get().rewind(turn - 1),
                Some(from) => held.get().summarize_turns(turn - 1, from, instructions.as_deref()).await,
            };
            held.done(sid);
            out[key] = match r { Ok(v) => v, Err(e) => json!({"ok": false, "error": e}) };
        }
        let ok_of = |k: &str| out.get(k).and_then(|v| v.get("ok")).and_then(Value::as_bool) == Some(true);
        let done = if mode.is_none() {
            ok_of("files") || ok_of("conversation")
        } else {
            (!files || ok_of("files")) && (!conv || ok_of("conversation")) && (summarize.is_none() || ok_of("summary"))
        };
        // the next message is number `turn` again when the history from that message on is gone
        let cut = if mode.is_none() { done } else { (conv && ok_of("conversation")) || (summarize == Some(true) && ok_of("summary")) };
        if cut {
            let (w, s2) = (ws.clone(), sid.to_string());
            let _ = tokio::task::spawn_blocking(move || w.mark_rewind(&s2, turn)).await;
        }
        if conv || summarize == Some(true) {
            // Source: checkpointing.md:43 - the selected prompt goes back into the input field
            let from_history = out.get("conversation").or_else(|| out.get("summary")).and_then(|v| v.get("message")).and_then(Value::as_str)
                .map(strip_harness_parts);
            out["prompt"] = json!(typed.or(from_history).unwrap_or_default());
        } else {
            out["prompt"] = json!("");
        }
        out["ok"] = json!(done);
        json_resp(if done { 200 } else { 409 }, out)
    }

    /// P5: a chat's tools: the subagent registry plus the MCP tools of the trusted and approved servers of its folder
    /// (mcp.rs). Project servers not yet approved are announced with an `mcp_pending` event (mcp.md:902).
    async fn chat_tools(&self, sid: &str, folder: &Path) -> (crate::tools::ToolRegistry, Vec<Value>) {
        let reg = crate::subagents::registry_with_subagents();
        let c = crate::mcp::connect_folder(&self.settings, folder).await;
        for w in &c.warnings {
            eprintln!("[arc-harness] mcp: {w}");
        }
        if !c.pending.is_empty() {
            bus().emit(sid, "mcp_pending", data!("servers" => c.pending.clone(), "folder" => folder.display().to_string()));
        }
        (reg.with_mcp(c.tools), c.rows)
    }

    /// GET /mcp?session_id=: the MCP servers of the chat's folder with their status (connected, failed, pending,
    /// approved, denied, disabled, trusted). Without a session: the user and plugin servers.
    fn mcp_get(&self, h: &HeaderMap, q: &HashMap<String, String>) -> Response<Body> {
        let sid = q.get("session_id").cloned().unwrap_or_default();
        if sid.is_empty() {
            return json_resp(200, crate::mcp::listing(&self.settings, None));
        }
        if !valid_session_id(&sid) {
            return bad_session_id();
        }
        if !self.owner_ok(h, &sid, &Map::new()) {
            return forbidden();
        }
        match self.chat(&sid) {
            Some(c) => json_resp(200, json!({"folder": c.workdir, "servers": c.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()})),
            None => json_resp(404, json!({"error": "no open chat with this session_id"})),
        }
    }

    /// POST /mcp {session_id, server, decision: approve | deny | reset}: the owner's choice for one project server of the
    /// chat's folder, kept in <data_dir>/mcp_approvals.json. An approved server is started and its tools join the chat
    /// when it is not running a turn; a denied one is stopped and its tools leave.
    async fn mcp_post(&self, h: &HeaderMap, body: Map<String, Value>) -> Response<Body> {
        let sid = s_val(body.get("session_id")).unwrap_or_default();
        if !valid_session_id(&sid) {
            return bad_session_id();
        }
        if !self.owner_ok(h, &sid, &body) {
            return forbidden();
        }
        let Some(chat) = self.chat(&sid) else { return json_resp(404, json!({"error": "no open chat with this session_id"})) };
        let server = s_val(body.get("server")).unwrap_or_default();
        let decision = match s_val(body.get("decision")).unwrap_or_default().as_str() {
            "approve" => Some(true),
            "deny" => Some(false),
            "reset" => None,
            _ => return json_resp(400, json!({"error": "decision must be approve, deny or reset"})),
        };
        let folder = PathBuf::from(&chat.workdir);
        let conf = crate::mcp::configured(&self.settings, Some(&folder));
        if !conf.servers.iter().any(|c| c.name == server && c.scope == crate::mcp::Scope::Project) {
            return json_resp(400, json!({"error": format!("{server:?} is not a server of this folder's .mcp.json (only those need approval)")}));
        }
        if let Err(e) = crate::mcp::set_approval(&self.settings, &folder, &server, decision) {
            return err_obj(500, &e, "error");
        }
        let status = match decision { Some(true) => "approved", Some(false) => "denied", None => "pending" };
        let set_row = |row: Value| {
            let mut rows = chat.mcp.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            rows.retain(|r| r["name"] != json!(server));
            rows.push(row);
        };
        let Ok(mut o) = chat.orch.try_lock() else {
            set_row(json!({"name": server, "scope": "project", "status": status, "tools": []}));
            // R7 (audit: approved project servers never started): approved during a turn = started in this chat before
            // its next message (api/manage.rs apply_switches); a deny or reset takes it off that list
            {
                let mut todo = chat.mcp_todo.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                todo.retain(|x| x != &server);
                if decision == Some(true) {
                    todo.push(server.clone());
                }
            }
            return json_resp(200, json!({"ok": true, "status": status, "note": "a turn is running: the server starts before this chat's next message"}));
        };
        // whatever the decision, this server's tools leave first (a deny or reset stops it: its client is dropped)
        let mut reg = (*o.tools).clone();
        reg.retain_mcp(|m| m.server != server);
        let mut out = json!({"ok": true, "status": status});
        if decision == Some(true) {
            match crate::mcp::connect_one(&self.settings, &folder, &server).await {
                Ok((st, row)) => {
                    out["status"] = json!("connected");
                    out["tools"] = row["tools"].clone();
                    set_row(row);
                    reg = reg.with_mcp(st.tools);
                }
                Err(e) => {
                    out["status"] = json!(crate::mcp::error_status(&e));
                    out["error"] = json!(e);
                    set_row(json!({"name": server, "scope": "project", "status": crate::mcp::error_status(&e), "error": e, "tools": []}));
                }
            }
        } else {
            set_row(json!({"name": server, "scope": "project", "status": status, "tools": []}));
        }
        *o.tctx.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = reg.mcp_tools().to_vec();
        o.tools = Arc::new(reg);
        json_resp(200, out)
    }

    /// `POST /sessions/{id}/compact {instructions?}`: the API form of `/compact [instructions]` (commands.md:72).
    async fn session_compact(self: &Arc<Self>, h: &HeaderMap, sid: &str, bytes: &Bytes) -> Response<Body> {
        let body: Map<String, Value> = serde_json::from_slice::<Value>(bytes).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let (user, ws) = match self.session_op(h, sid, &body, true).await {
            Ok(x) => x,
            Err(r) => return r,
        };
        let mut held = match self.held_orch(sid, &body, &ws, &user).await {
            Ok(x) => x,
            Err(r) => return r,
        };
        let r = held.get().compact_now(s_val(body.get("instructions")).as_deref()).await;
        held.done(sid);
        match r {
            Ok(v) => json_resp(200, v),
            Err(e) => json_resp(409, json!({"ok": false, "error": e})),
        }
    }

    /// `GET /sessions/{id}/checkpoints`: the rewind menu's rows, with `has_code_changes` per checkpoint
    /// (checkpointing.md:32-41).
    async fn session_checkpoints(self: &Arc<Self>, h: &HeaderMap, sid: &str, q: &Map<String, Value>) -> Response<Body> {
        let (_, ws) = match self.session_op(h, sid, q, false).await {
            Ok(x) => x,
            Err(r) => return r,
        };
        let s2 = sid.to_string();
        let rows = tokio::task::spawn_blocking(move || ws.checkpoints(&s2)).await.unwrap_or_default();
        json_resp(200, json!({"session_id": sid, "checkpoints": rows}))
    }

    /// `GET /sessions/{id}/context`: what fills the context window, by part (commands.md:74 `/context`).
    async fn session_context(self: &Arc<Self>, h: &HeaderMap, sid: &str, q: &Map<String, Value>) -> Response<Body> {
        let (user, ws) = match self.session_op(h, sid, q, true).await {
            Ok(x) => x,
            Err(r) => return r,
        };
        let mut held = match self.held_orch(sid, q, &ws, &user).await {
            Ok(x) => x,
            Err(r) => return r,
        };
        let mut v = held.get().context_usage();
        held.done(sid);
        v["session_id"] = json!(sid);
        json_resp(200, v)
    }

    fn memory_post(&self, h: &HeaderMap, body: Map<String, Value>) -> Response<Body> {
        let m = match Memory::new(&self.settings, &self.user_of(h, &body)) {
            Ok(m) => m,
            Err(e) => return err_obj(400, &e, "bad_user"),
        };
        if let Some(f) = body.get("forget").filter(|v| !is_falsy(Some(v))) {
            let f = f.as_str().map(String::from).unwrap_or_else(|| f.to_string());
            return json_resp(200, json!({"removed": m.forget(&f)}));
        }
        let fact = body.get("fact").map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_default();
        let claim = body.get("user_claim").map(|v| !is_falsy(Some(v))).unwrap_or(true);
        m.remember(&fact, claim);
        json_resp(200, json!({"ok": true}))
    }

    /// `model`: the picker row the message box will use. Without it /health probed only the default row, so the UI said
    /// "The model server is not answering" with a hosted row picked whose API answered (owner's screenshot 2026-11-28:
    /// Qwen 3.8 Flash picked, the default VM row down). An unknown id falls back to the default row.
    async fn health(&self, model: Option<&str>) -> Response<Body> {
        let (mid, ms) = model.and_then(|m| self.model_settings(Some(m)).ok())
            .unwrap_or_else(|| self.model_settings(None).unwrap_or_else(|_| (String::new(), self.settings.clone())));
        // W003-35: the reason the model service cannot be reached (HTTP status or error), not only a yes / no
        let llm_error = LlmClient::new(ms.clone()).health_error().await;
        let ok = llm_error.is_none();
        let stale = self.health_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_none_or(|(t, _)| now_s() - t > HEALTH_TTL_S);
        if stale {
            let mut sb = crate::sandbox::Sandbox::new(self.settings.clone(), &Path::new(&self.settings.paths.data_dir).join("_probe").display().to_string(), None, None);
            sb.self_test().await;
            *self.health_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((now_s(), sb.reason.clone()));
        }
        let sb = self.health_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().map(|x| x.1.clone()).unwrap_or_else(|| "unknown".into());
        json_resp(200, json!({"ok": ok, "llm_error": llm_error, "llm": ms.llm.base_url, "model": ms.llm.model, "model_id": mid, "sandbox": sb, "memory_tool": self.settings.fixes.memory_tool,
                              "skills": self.skills().names(), "sessions": self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), "offline_mode": self.settings.offline_mode}))
    }

    fn static_file(&self, rest: &[&str]) -> Response<Body> {
        if rest.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains('\\') || p.contains(':')) {
            return json_resp(404, json!({"error": "not found"}));
        }
        let p = rest.iter().fold(self.ui_dir.clone(), |a, b| a.join(b));
        match std::fs::read(&p) {
            Ok(b) => {
                // fonts and vendored libraries do not change between builds of the UI: the browser keeps them a week;
                // the app's own files are checked again on every load
                let keep = matches!(rest.first(), Some(&"fonts") | Some(&"vendor"));
                let mut r = Response::builder().status(200).header("content-type", content_type_of(&p))
                    .header("cache-control", if keep { "public, max-age=604800, immutable" } else { "no-cache" })
                    .header("x-content-type-options", "nosniff");
                if rest == ["widget.html"] {
                    // the frame the UI shows a model-written picture in: the document itself is sandboxed (no origin, so
                    // no access to the UI or this API) and may load or send nothing. A header, because a browser shell
                    // may refuse to navigate a frame that carries the sandbox attribute (Electron will-frame-navigate).
                    r = r.header("content-security-policy", WIDGET_CSP);
                }
                r.body(full(b)).unwrap()
            }
            Err(_) => json_resp(404, json!({"error": "not found"})),
        }
    }

    /// Remove a chat from the list: its trajectory, saved state and its subagents' trajectories. The workspace files
    /// stay. Refused while a run is going.
    async fn session_delete(&self, h: &HeaderMap, sid: &str) -> Response<Body> {
        if !valid_session_id(sid) {
            return bad_session_id();
        }
        if !self.owner_ok(h, sid, &Map::new()) {
            return forbidden();
        }
        if self.busy(sid) {
            return json_resp(409, json!({"error": "a run is in progress in this session; stop it first"}));
        }
        let gone = self.chats.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        if let Some(c) = gone {
            // Source: hooks.md:3757-3775 - SessionEnd, reason "other"; output ignored
            c.hooks.fire_and_forget("SessionEnd", Some("other"), data!("reason" => "other"));
            self.gate.cancel_session(sid);
            c.orch.lock().await.close();
        }
        self.idle_since.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        self.session_user.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(sid);
        bus().drop_session(sid);
        let dir = PathBuf::from(&self.settings.paths.trajectories_dir);
        let sid = sid.to_string();
        let removed = tokio::task::spawn_blocking(move || {
            let mut n = 0;
            let sub = format!("{sid}-sub");
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let own = name == format!("{sid}.jsonl") || name == format!("{sid}.state.json");
                if (own || name.starts_with(&sub)) && std::fs::remove_file(e.path()).is_ok() {
                    n += 1;
                }
            }
            // 2026-11-26 bench5: %TEMP%\arcnave held 1,181 chat folders (2 GB) because nothing removed them. Claude Code:
            // "Scratchpad files last as long as the session's transcript" (claude-directory, Session scratchpad
            // directory; CC1-03-14), so the chat's scratch folder goes with its trajectory. The id passed
            // valid_session_id, so the path stays inside the harness's own temp folder.
            if n > 0 {
                let _ = std::fs::remove_dir_all(crate::orchestrator::scratch_home(&sid));
            }
            n
        }).await.unwrap_or(0);
        json_resp(if removed > 0 { 200 } else { 404 }, json!({"ok": removed > 0, "removed": removed}))
    }

    /// The files of one of the caller's own workspaces (the built-in UI: what the agent made in a chat).
    /// Without `path`: {"files": [{path, size, mtime}]}, newest first, at most 500; `.git` and dot folders are left out.
    /// With `path`: that file. It is sent with `Content-Security-Policy: sandbox`, so an HTML file the agent wrote
    /// cannot run scripts against this API when the UI shows it; `download=1` makes it a download.
    async fn files(&self, h: &HeaderMap, q: &HashMap<String, String>) -> Response<Body> {
        let not_found = || json_resp(404, json!({"error": "not found"}));
        let user = self.user_of(h, &Map::new());
        let name = q.get("workspace").cloned().unwrap_or_else(|| "default".into());
        let base = crate::sandbox::resolve(Path::new(&self.settings.paths.workspaces_dir));
        let root = base.join(crate::workspace::safe_name(&user)).join(crate::workspace::safe_name(&name));
        if !root.is_dir() {
            return not_found();
        }
        let root = crate::sandbox::resolve(&root);
        if root == base || !crate::sandbox::is_within(&root, &base) {
            return not_found();
        }
        let Some(rel) = q.get("path") else {
            let list = tokio::task::spawn_blocking(move || {
                let mut out: Vec<(f64, Value)> = vec![];
                let mut stack = vec![root.clone()];
                while let Some(d) = stack.pop() {
                    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                        let fname = e.file_name().to_string_lossy().into_owned();
                        let Ok(ft) = e.file_type() else { continue };
                        if fname.starts_with('.') || fname == "__pycache__" || ft.is_symlink() {
                            continue;
                        }
                        if ft.is_dir() {
                            stack.push(e.path());
                        } else if let (Ok(md), Ok(r)) = (e.metadata(), e.path().strip_prefix(&root).map(Path::to_path_buf)) {
                            let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs_f64()).unwrap_or(0.0);
                            let rel: Vec<String> = r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                            out.push((mtime, json!({"path": rel.join("/"), "size": md.len(), "mtime": mtime})));
                        }
                    }
                }
                out.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                out.into_iter().take(500).map(|x| x.1).collect::<Vec<_>>()
            }).await.unwrap_or_default();
            return json_resp(200, json!({"workspace": name, "files": list}));
        };
        let parts: Vec<&str> = rel.split(['/', '\\']).collect();
        if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains(':') || p.starts_with('.')) {
            return not_found();
        }
        // resolve() follows links, so a link that points out of the workspace is caught by is_within
        let p = crate::sandbox::resolve(&parts.iter().fold(root.clone(), |a, b| a.join(b)));
        if !crate::sandbox::is_within(&p, &root) || !p.is_file() {
            return not_found();
        }
        let ct = content_type_of(&p);
        let download = q.get("download").is_some_and(|v| v == "1");
        let fname: String = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into())
            .chars().map(|c| if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' { c } else { '_' }).collect();
        match tokio::task::spawn_blocking(move || std::fs::read(&p)).await {
            Ok(Ok(b)) => Response::builder().status(200).header("content-type", ct)
                .header("content-security-policy", "sandbox").header("x-content-type-options", "nosniff").header("cache-control", "no-cache")
                .header("content-disposition", format!("{}; filename=\"{fname}\"", if download { "attachment" } else { "inline" }))
                .body(full(b)).unwrap(),
            _ => not_found(),
        }
    }

    // ------------------------------------------------------------ queue handlers
    fn register_handlers(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        self.queue.register("agent_task", Arc::new(move |p: Value| {
            let me = me.clone();
            Box::pin(async move {
                let me = me.upgrade().ok_or("the API has stopped")?;
                let user = p.get("user").and_then(Value::as_str).unwrap_or("scheduler").to_string();
                let ws_name = s_val(p.get("workspace")).unwrap_or_else(|| "default".into());
                let (s, u) = (me.settings.clone(), user.clone());
                let ws = tokio::task::spawn_blocking(move || Workspace::for_user(&s, &u, &ws_name)).await.map_err(|e| e.to_string())??;
                let sid = format!("job-{}", hex(8));
                // nobody watches a scheduled job: an action that needs approval is denied instead of waiting forever
                let mut o = OrchOpts::new(me.settings.clone(), &ws.path.display().to_string());
                o.effort = s_val(p.get("effort")).unwrap_or_else(|| "standard".into());
                o.tools = Some(Arc::new(me.chat_tools(&sid, &ws.path).await.0));
                o.tool_allowlist = Some(agent_tools(&me.settings));
                o.skills = Some(me.skills());
                o.session_id = Some(sid.clone());
                o.user = user;
                // BUILD-36-31, GH2-08-43, BUILD-36-30: a scheduled job runs with nobody watching; this paragraph is for
                // such runs only, never for chats
                o.instructions_text = if o.instructions_text.is_empty() { UNATTENDED_NOTE.to_string() }
                                      else { format!("{}\n\n{UNATTENDED_NOTE}", o.instructions_text) };
                o.approvals = Some(Arc::new(ApprovalGate::new(Some(crate::approvals::Mode::DenyAll), None, me.settings.gates.clone(), bus().clone()).headless()));
                let mut orch = Orchestrator::new(o).await.map_err(|e| format!("SandboxUnavailable: {e}"))?;
                let r = orch.run(p.get("task").and_then(Value::as_str).unwrap_or("")).await;
                orch.close();
                bus().drop_session(&sid);
                let r = r?;
                let msg = format!("job {sid}");
                let _ = tokio::task::spawn_blocking(move || ws.commit(&msg)).await;
                Ok(json!({"session": sid, "final": r.final_text.chars().take(2000).collect::<String>(), "steps": r.steps, "files": r.files}))
            }) as HandlerFuture
        }));
        let me = Arc::downgrade(self);
        self.queue.register("ingest", Arc::new(move |p: Value| {
            let me = me.clone();
            Box::pin(async move {
                let me = me.upgrade().ok_or("the API has stopped")?;
                let ing = Ingestor::new(me.settings.clone(), me.ingest_llm(), me.index.clone());
                let f = PathBuf::from(p.get("file").and_then(Value::as_str).ok_or("KeyError: 'file'")?);
                ing.ingest(&f, p.get("scope").and_then(Value::as_str).unwrap_or("local"), "ingest", false).await
            }) as HandlerFuture
        }));
        let me = Arc::downgrade(self);
        self.queue.register("consolidate_memory", Arc::new(move |p: Value| {
            let me = me.clone();
            Box::pin(async move {
                let me = me.upgrade().ok_or("the API has stopped")?;
                let m = Memory::new(&me.settings, p.get("user").and_then(Value::as_str).unwrap_or("local"))?;
                if me.settings.fixes.memory_tool {
                    // the model keeps MEMORY.md as an index now; the nightly rewrite would replace it with a summary
                    return Ok(json!({"memory": m.index_text(), "skipped": "fixes.memory_tool: the model keeps its memory during the chat"}));
                }
                // CC2-24-20: consolidation is background work: background_model, else the picker's default row
                let bg = Some(me.settings.background_model.as_str()).filter(|b| !b.is_empty());
                let ms = me.model_settings(bg).map(|x| x.1).unwrap_or_else(|_| me.settings.clone());
                Ok(json!({"memory": m.consolidate(&LlmClient::new(ms)).await}))
            }) as HandlerFuture
        }));
    }
}

pub struct RunHandleShared {
    abort: tokio::task::AbortHandle,
    outcome: Arc<Mutex<Option<Outcome>>>,
    done: Arc<tokio::sync::Notify>,
}

/// The Content-Type of a file by its extension (UI files and workspace files).
fn content_type_of(p: &Path) -> &'static str {
    match p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "pdf" => "application/pdf",
        "txt" | "md" | "csv" | "tsv" | "log" | "py" | "rs" | "yaml" | "yml" | "toml" | "sh" | "tex" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

fn query_map(q: &HashMap<String, String>) -> Map<String, Value> {
    q.iter().map(|(k, v)| (k.clone(), json!(v))).collect()
}

/// An orchestrator held for one operation: the open chat's (locked), or one loaded from disk and closed after.
#[allow(clippy::large_enum_variant)]
enum Held {
    Live(tokio::sync::OwnedMutexGuard<Orchestrator>),
    Temp(Orchestrator),
}

impl Held {
    fn get(&mut self) -> &mut Orchestrator {
        match self {
            Held::Live(g) => g,
            Held::Temp(o) => o,
        }
    }
    fn done(self, sid: &str) {
        if let Held::Temp(o) = self {
            o.close();
            if bus().subscribers(sid) == 0 {
                bus().drop_session(sid);
            }
        }
    }
}

/// `/compact [instructions]` (commands.md:72): Some(focus) for the command, None for any other message.
pub fn parse_compact(text: &str) -> Option<Option<String>> {
    let rest = text.trim().strip_prefix("/compact")?;
    if !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None; // e.g. "/compaction"
    }
    let r = rest.trim();
    Some((!r.is_empty()).then(|| r.to_string()))
}

/// A user message as stored in the history carries the harness's own additions after the typed text (the date note,
/// the Web note, hook context); for refilling the input only the typed text is wanted.
pub fn strip_harness_parts(stored: &str) -> String {
    let t = match stored.find("\n\n[Today's date: ") {
        Some(i) => &stored[..i],
        None => stored,
    };
    // attachments go in front: "[Attached] ...\n\n<text>"
    let mut t = t;
    while t.starts_with("[Attached] ") || t.starts_with("[Attachment failed] ") {
        match t.find("\n\n") {
            Some(i) => t = &t[i + 2..],
            None => break,
        }
    }
    t.to_string()
}

fn not_busy(sid: &str) -> Response<Body> {
    json_resp(409, json!({"error": {"message": "no run is going in this session, so the message was not added to one; send it as a normal message (without queue_only)",
                                    "type": "not_busy", "session_id": sid}}))
}

fn forbidden_scope(scope: &str) -> Response<Body> {
    json_resp(403, json!({"error": {"message": format!("scope '{scope}' belongs to another user"), "type": "forbidden"}}))
}

/// One part of a multipart/form-data body.
pub struct Part {
    pub name: String,
    pub filename: Option<String>,
    pub data: Vec<u8>,
}

/// multipart/form-data (RFC 7578): the parts by their Content-Disposition name / filename.
pub fn parse_multipart(content_type: &str, body: &[u8]) -> Option<Vec<Part>> {
    let b = content_type.split(';').map(str::trim).find_map(|p| p.strip_prefix("boundary="))?.trim_matches('"');
    let delim = format!("--{b}").into_bytes();
    let find = |hay: &[u8], needle: &[u8], from: usize| (from..=hay.len().saturating_sub(needle.len())).find(|&i| hay[i..].starts_with(needle));
    let mut parts = vec![];
    let mut pos = find(body, &delim, 0)? + delim.len();
    loop {
        if body[pos..].starts_with(b"--") {
            break;
        }
        let start = pos + if body[pos..].starts_with(b"\r\n") { 2 } else { 0 };
        let head_end = find(body, b"\r\n\r\n", start)?;
        let head = String::from_utf8_lossy(&body[start..head_end]).into_owned();
        let next = find(body, &[b"\r\n".as_slice(), &delim].concat(), head_end + 4)?;
        let data = body[head_end + 4..next].to_vec();
        let disp = head.lines().find(|l| l.to_lowercase().starts_with("content-disposition"))?.to_string();
        let attr = |k: &str| -> Option<String> {
            let rx = Regex::new(&format!(r#"(?i)(?:^|;)\s*{k}="([^"]*)""#)).ok()?;
            rx.captures(&disp).map(|c| c[1].to_string())
                .or_else(|| Regex::new(&format!(r"(?i)(?:^|;)\s*{k}=([^;\s]+)")).ok()?.captures(&disp).map(|c| c[1].to_string()))
        };
        parts.push(Part { name: attr("name").unwrap_or_default(), filename: attr("filename"), data });
        pos = next + 2 + delim.len();
        if pos > body.len() {
            break;
        }
    }
    Some(parts)
}

/// Serve the API on settings.host:port until the process ends (Python main(): a host other than this machine needs
/// ARCNAVE_API_TOKEN). The queue runs unless ARCNAVE_RUN_QUEUE=0.
pub async fn serve(settings: Arc<Settings>) -> Result<(), String> {
    let s = &settings;
    if !["127.0.0.1", "localhost", "::1"].contains(&s.host.as_str()) && s.api_token.is_empty() {
        return Err(format!("refusing to listen on {} without ARCNAVE_API_TOKEN (set it, or use host 127.0.0.1)", s.host));
    }
    let app = App::new(settings.clone())?;
    if std::env::var("ARCNAVE_RUN_QUEUE").unwrap_or_else(|_| "1".into()) == "1" {
        tokio::spawn(app.queue.clone().run_forever(2.0, 2));
    }
    let addr = format!("{}:{}", s.host, s.port);
    let listener = tokio::net::TcpListener::bind(&addr).await.map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    eprintln!("arc-harness API on http://{addr}");
    crate::applog::info(&format!("API listening on http://{addr}"));
    serve_listener(app, listener).await;
    Ok(())
}

/// Strict `Host` header validator for loopback-bound harness (SEC-10): rejects spoofed suffixes like
/// `[::1]evil.com`, `localhost.evil.com`, or userinfo `@`.
pub fn is_valid_loopback_host(host: &str) -> bool {
    if host.is_empty() || host.contains('@') || host.contains('/') || host.contains('\\') || host.chars().any(char::is_whitespace) {
        return false;
    }
    let valid_port = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok();
    if host.starts_with('[') {
        return if host == "[::1]" {
            true
        } else if let Some(port) = host.strip_prefix("[::1]:") {
            valid_port(port)
        } else {
            false
        };
    }
    let (h, port) = match host.split_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (host, None),
    };
    if !matches!(h.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost") {
        return false;
    }
    port.is_none_or(valid_port)
}

static SHUTDOWN_FLAG: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn handle_shutdown_signal(_sig: libc::c_int) {
    SHUTDOWN_FLAG.store(true, Ordering::SeqCst);
}

fn install_shutdown_signals() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGINT, handle_shutdown_signal as *const () as usize);
        libc::signal(libc::SIGTERM, handle_shutdown_signal as *const () as usize);
    }
}

async fn default_shutdown_signal() {
    install_shutdown_signals();
    loop {
        if SHUTDOWN_FLAG.load(Ordering::SeqCst) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Accept connections on the listener and answer them with the app (HTTP/1.1, bounded concurrency,
/// header read timeout, and graceful shutdown on SIGINT/SIGTERM).
pub async fn serve_listener(app: Arc<App>, listener: tokio::net::TcpListener) {
    serve_listener_with_shutdown(app, listener, default_shutdown_signal()).await;
}

/// Accept connections until `shutdown` resolves, then drain active connections cleanly.
pub async fn serve_listener_with_shutdown<F: std::future::Future<Output = ()>>(
    app: Arc<App>,
    listener: tokio::net::TcpListener,
    shutdown: F,
) {
    let max_conns = std::env::var("ARCNAVE_MAX_CONNS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(256).max(1);
    let conn_sem = Arc::new(tokio::sync::Semaphore::new(max_conns));
    let header_timeout_s = std::env::var("ARCNAVE_HEADER_TIMEOUT_S").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(15).max(1);
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => {
                crate::applog::info("shutdown signal received; draining active connections");
                break;
            }
            accepted = listener.accept() => {
                let Ok((stream, peer)) = accepted else { continue };
                let Ok(permit) = conn_sem.clone().try_acquire_owned() else {
                    crate::applog::warn("connection limit reached; rejecting connection");
                    drop(stream);
                    continue;
                };
                let app = app.clone();
                app.metrics.active_connections.fetch_add(1, Ordering::Relaxed);
                tokio::spawn(async move {
                    let _permit = permit;
                    let metrics = app.metrics.clone();
                    let io = hyper_util::rt::TokioIo::new(stream);
                    let svc = hyper::service::service_fn(move |mut req: Request<Incoming>| {
                        req.extensions_mut().insert(PeerAddr(peer));
                        let app = app.clone();
                        async move {
                            // audit H1: a request that ends in a server error goes to the debug log (applog)
                            let (m, p) = (req.method().clone(), req.uri().path().to_string());
                            let r = app.handle(req).await;
                            if r.status().is_server_error() {
                                crate::applog::error(&format!("HTTP {} for {m} {p}", r.status().as_u16()));
                            }
                            Ok::<_, Infallible>(r)
                        }
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .timer(hyper_util::rt::TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(header_timeout_s))
                        .serve_connection(io, svc)
                        .await;
                    metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
                });
            }
        }
    }
    // Wait briefly (up to 5s) for in-flight connections to drain cleanly.
    let _ = tokio::time::timeout(Duration::from_secs(5), conn_sem.acquire_many(max_conns as u32)).await;
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_oauth;
#[cfg(test)]
mod tests_parity;

/// BUILD-36-31, GH2-08-43, BUILD-36-30: the paragraph for runs nobody watches (scheduled jobs).
pub const UNATTENDED_NOTE: &str = "This task runs unattended: nobody will read or answer you until it is finished. Do not stop to ask a question; when a decision is needed, choose the sensible option, act on it and record what you chose and why. Do not end early with a summary that announces the next step, an offer to continue, a list of decisions that do not block you, or a note that this is a good place to report; carry on until the task is done or truly blocked, and then say what blocked it. A text-only reply is a report, not proof of completion: check your list of steps first, and wait for background commands still running.";

/// SDK-20-37, LOG-01-D110: the name of a `/name` the message starts with that is not a skill or `/goal`; a path such
/// as `/work/a.txt` is not a command.
pub fn unknown_command(text: &str, skills: &[String]) -> Option<String> {
    let t = text.trim_start();
    let rest = t.strip_prefix('/')?;
    let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ':').collect();
    let after = rest[name.len()..].chars().next();
    if name.is_empty() || after.is_some_and(|c| !c.is_whitespace()) || name == "goal" || skills.iter().any(|s| s == &name) {
        return None;
    }
    Some(name)
}
