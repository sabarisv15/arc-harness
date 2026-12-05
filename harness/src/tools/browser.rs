//! web_browser: a headless Chromium the agent drives in serve / CLI mode (the app's `browser` tool in desktop.rs
//! needs the desktop app). The page model follows Microsoft's Playwright MCP server (the browser tool Claude Code
//! is given in our baseline): `browser_navigate`, `browser_snapshot` (an accessibility snapshot with refs like e12),
//! `browser_click` / `browser_type` / `browser_select_option` / `browser_press_key` on a ref, `browser_tabs`,
//! `browser_wait_for`, `browser_take_screenshot`; here they are one tool with an `action` enum so the schema stays
//! small. The driver is harness/tools/browser_driver.js, one persistent Chromium with one context per chat,
//! JSON lines over stdio. If the driver stops answering it is killed and started again on the next call.

use super::{arg_i64, arg_str, Tool, ToolContext, ToolFuture};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{oneshot, Mutex};

const DRIVER_JS: &str = include_str!("../../tools/browser_driver.js");

pub const ACTIONS: &[&str] = &["navigate", "snapshot", "click", "type", "fill_form", "select", "press", "scroll", "back", "tabs",
    "wait_for", "extract", "screenshot", "download", "close"];
/// Plan mode: looking only, as the app browser allows in plan mode (desktop.rs) — nothing is typed, clicked or saved.
const READ_ACTIONS: &[&str] = &["navigate", "snapshot", "scroll", "back", "tabs", "wait_for", "extract", "screenshot"];
const DEFAULT_TIMEOUT_MS: i64 = 20_000;

/// What the driver needs on this machine: node, the playwright module and a Chromium build.
#[derive(Debug, Clone, PartialEq)]
pub struct Runtime {
    pub node: PathBuf,
    pub env: Vec<(String, String)>,
}

/// Pure detection (tests pass fakes): `node` on PATH, `playwright` or `playwright-core` in a NODE_PATH dir, and a
/// `chromium*` dir under PLAYWRIGHT_BROWSERS_PATH (the layout `npx playwright install` writes).
pub fn detect(get: impl Fn(&str) -> Option<String>, is_file: impl Fn(&Path) -> bool, is_dir: impl Fn(&Path) -> bool,
              list_dir: impl Fn(&Path) -> Vec<String>) -> Option<Runtime> {
    // PATH / NODE_PATH use the platform list separator, and Windows installs `node.exe`.
    let sep = if cfg!(windows) { ';' } else { ':' };
    let names: &[&str] = if cfg!(windows) { &["node.exe", "node"] } else { &["node"] };
    let node = get("ARCNAVE_NODE").map(PathBuf::from).filter(|p| is_file(p)).or_else(|| {
        get("PATH").unwrap_or_default().split(sep).filter(|d| !d.is_empty())
            .flat_map(|d| names.iter().map(move |n| Path::new(d).join(n))).find(|p| is_file(p))
    })?;
    let env = crate::sandbox::detect_host_tool_caches(&get, &is_dir);
    let val = |k: &str| env.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
    let np = val("NODE_PATH")?;
    if !np.split(sep).any(|d| ["playwright", "playwright-core"].iter().any(|m| is_dir(&Path::new(d).join(m)))) {
        return None;
    }
    let pw = val("PLAYWRIGHT_BROWSERS_PATH")?;
    if !list_dir(Path::new(&pw)).iter().any(|n| n.starts_with("chromium")) {
        return None;
    }
    Some(Runtime { node, env })
}

fn runtime() -> Option<&'static Runtime> {
    static RT: OnceLock<Option<Runtime>> = OnceLock::new();
    RT.get_or_init(|| {
        detect(|k| std::env::var(k).ok(), |p| p.is_file(), |p| p.is_dir(), |p| {
            std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
        })
    }).as_ref()
}

/// web.browser: "auto" (default: on when the runtime is found), "on" (the same; the runtime is still needed), "off".
pub(crate) fn available(s: &crate::config::Settings) -> bool {
    s.web.fetch_enabled && !s.web.browser.eq_ignore_ascii_case("off") && runtime().is_some()
}

struct Driver {
    child: tokio::process::Child,
    stdin: tokio::process::ChildStdin,
    pending: Arc<std::sync::Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
}

fn driver_slot() -> &'static Mutex<Option<Driver>> {
    static D: OnceLock<Mutex<Option<Driver>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(None))
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
/// Driver starts so far; a session that last ran on an older one lost its pages and is told so.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn click_counts() -> &'static std::sync::Mutex<HashMap<String, u32>> {
    static C: OnceLock<std::sync::Mutex<HashMap<String, u32>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn session_gens() -> &'static std::sync::Mutex<HashMap<String, u64>> {
    static G: OnceLock<std::sync::Mutex<HashMap<String, u64>>> = OnceLock::new();
    G.get_or_init(Default::default)
}

async fn spawn_driver(rt: &Runtime) -> Result<Driver, String> {
    let dir = crate::sandbox::private_probe_dir();
    let js = crate::sandbox::materialize_script_in_dir(&dir, "browser_driver", DRIVER_JS)
        .ok_or_else(|| format!("could not write the browser driver into {}", dir.display()))?;
    let mut cmd = tokio::process::Command::new(&rt.node);
    cmd.arg(&js).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null()).kill_on_drop(true);
    for (k, v) in &rt.env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start node: {e}"))?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let pending: Arc<std::sync::Mutex<HashMap<u64, oneshot::Sender<Value>>>> = Arc::default();
    let (ready_tx, ready_rx) = oneshot::channel::<Value>();
    pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(0, ready_tx);
    let p2 = pending.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
            let Some(id) = v.get("id").and_then(Value::as_u64) else { continue };
            if let Some(tx) = p2.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id) {
                let _ = tx.send(v);
            }
        }
        // EOF: the driver exited; dropping the senders wakes every waiting call with an error
        p2.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    });
    match tokio::time::timeout(std::time::Duration::from_secs(20), ready_rx).await {
        Ok(Ok(_)) => Ok(Driver { child, stdin, pending }),
        _ => Err("the browser driver did not start".into()),
    }
}

pub const RESTARTED: &str = "[error] web_browser: the browser stopped responding and was restarted; open tabs, \
logins and form state were lost. Navigate to the page again.";

/// Send one request and wait for its reply. On timeout or a crashed driver the process is killed, so the next call
/// starts a fresh one (Playwright MCP likewise relaunches the browser when it closed).
async fn call(req: Map<String, Value>, timeout_ms: i64) -> Result<Value, String> {
    call_opt(req, timeout_ms, true).await
}

/// `spawn` = false: only talk to a driver that is already running (ending a run must not start Chromium).
async fn call_opt(mut req: Map<String, Value>, timeout_ms: i64, spawn: bool) -> Result<Value, String> {
    let rt = runtime().ok_or("[error] web_browser: Chromium or Playwright is not installed on this machine")?;
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    req.insert("id".into(), json!(id));
    req.insert("timeout_ms".into(), json!(timeout_ms));
    let line = format!("{}\n", Value::Object(req));
    let rx = {
        let mut slot = driver_slot().lock().await;
        let dead = match slot.as_mut() {
            Some(d) => d.child.try_wait().ok().flatten().is_some(),
            None => true,
        };
        if dead && !spawn {
            return Err("no browser running".into());
        }
        if dead {
            *slot = Some(spawn_driver(rt).await.map_err(|e| format!("[error] web_browser: {e}"))?);
            GENERATION.fetch_add(1, Ordering::Relaxed);
        }
        let d = slot.as_mut().expect("driver");
        let (tx, rx) = oneshot::channel();
        d.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, tx);
        if d.stdin.write_all(line.as_bytes()).await.is_err() || d.stdin.flush().await.is_err() {
            let _ = d.child.start_kill();
            *slot = None;
            return Err(RESTARTED.into());
        }
        rx
    };
    let wait = std::time::Duration::from_millis((timeout_ms + 15_000) as u64);
    match tokio::time::timeout(wait, rx).await {
        Ok(Ok(v)) => Ok(v),
        _ => {
            let mut slot = driver_slot().lock().await;
            if let Some(mut d) = slot.take() {
                let _ = d.child.start_kill();
                let _ = d.child.wait().await;
            }
            Err(RESTARTED.into())
        }
    }
}

/// The run of chat `sid` ended (done, budget stop, error, panic or cancel; api.rs start_run): close its browser
/// contexts and its subagents' (cookies kept, a note on its next call), so renderers do not outlive the work.
/// Playwright MCP closes its browser context when the client session closes. No-op when no driver is running.
pub async fn end_session(sid: &str) {
    if sid.is_empty() || runtime().is_none() {
        return;
    }
    let mut req = Map::new();
    req.insert("action".into(), json!("end"));
    req.insert("session".into(), json!(sid));
    let _ = call_opt(req, 10_000, false).await;
}

/// The driver's counts (contexts, pages, parked, rss_mb) for tests and diagnostics; None when no driver runs.
pub async fn driver_stats() -> Option<Value> {
    let mut req = Map::new();
    req.insert("action".into(), json!("stats"));
    call_opt(req, 10_000, false).await.ok()
}

fn limits(s: &crate::config::Settings) -> Value {
    json!({"max_contexts": s.web.browser_max_contexts, "max_tabs": s.web.browser_max_tabs,
           "idle_min": s.web.browser_idle_min, "max_rss_mb": s.web.browser_max_rss_mb})
}

/// Kill the driver (tests use it to check recovery).
#[cfg(test)]
async fn kill_driver() {
    if let Some(d) = driver_slot().lock().await.as_mut() {
        let _ = d.child.start_kill();
        let _ = d.child.wait().await;
    }
}

fn host_of(url: &str) -> String {
    crate::pyurl::urlsplit(url).hostname().unwrap_or_default().trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase()
}

fn norm_url(raw: &str) -> String {
    let s = raw.trim();
    if s.contains("://") || s.eq_ignore_ascii_case("about:blank") { s.to_string() } else { format!("https://{s}") }
}

/// The URL rules of web_fetch (web.rs): a host the user named, one a web_search returned, one linked from a page read
/// in this chat, or one allowed before; the app browser's rules for schemes and local hosts (desktop.rs
/// check_browser_url). Returns the hosts the driver may open although they are private (the user named them).
/// Public map and reference pages the browser opens by URL, like a person typing them (Playwright MCP's
/// browser_navigate takes any URL). Bug from benchmark logs: AssistantBench dev 0ec43718 (gyms near the Mothman
/// Museum), 2026-12-05: google.com/maps was refused, and with web_search degraded the model spent 31 bash calls and
/// 860 s writing its own Playwright scripts (bash has no host rule); Maps showed a gold answer on its first page. Only
/// read paths of hosts no page author controls: no Wayback /save (it fetches a live URL), no Google web search.
pub(crate) fn public_reference(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else { return false };
    if u.scheme() != "https" && u.scheme() != "http" {
        return false;
    }
    let h = u.host_str().unwrap_or("").to_ascii_lowercase();
    let path = u.path();
    let sub = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    match h.as_str() {
        "www.google.com" | "google.com" => path == "/maps" || path.starts_with("/maps/"),
        "maps.google.com" => true,
        "web.archive.org" => path.starts_with("/web/"),
        _ => sub("openstreetmap.org") || sub("wikipedia.org"),
    }
}

fn check_open(ctx: &ToolContext, url: &str) -> Result<Vec<String>, String> {
    let (texts, from_search, allowed) = {
        let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let h = host_of(url);
        (st.user_texts.clone(), st.web_search_hosts.contains(&h), st.web_hosts_allowed.contains(&h))
    };
    super::desktop::check_browser_url(url, texts.as_deref()).map_err(|e| e.replacen("browser:", "web_browser:", 1))?;
    let host = host_of(url);
    let named = texts.as_ref().is_some_and(|t| super::web::user_named(t, &host));
    if let Some(_t) = &texts {
        let always = ctx.approvals.as_ref().is_some_and(|g| g.always_allowed(&ctx.session_id, &format!("web:{host}")));
        if !from_search && !allowed && !always && !named && !public_reference(url) {
            if let Some(r) = super::web::url_gate(&ctx.settings, url, "web_browser") {
                return Err(r);
            }
        }
    }
    if named && crate::netguard::url_private_or_local(url).is_some() {
        return Ok(vec![host]);
    }
    if !named {
        if let Some(why) = crate::netguard::url_private_or_local(url) {
            return Err(format!("[not allowed] web_browser: {why}; a local or private address opens only when the user gives it."));
        }
    }
    Ok(vec![])
}

async fn web_browser(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    if !ctx.settings.web.fetch_enabled || ctx.settings.web.browser.eq_ignore_ascii_case("off") {
        return Ok("[error] web_browser is turned off in this harness's settings.".into());
    }
    let (web_on, plan) = {
        let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (st.web, st.plan_mode)
    };
    if web_on != Some(true) {
        return Ok(super::web::WEB_OFF.replacen("web_fetch", "web_browser", 1));
    }
    let action = arg_str(&a, "action").unwrap_or_default();
    if !ACTIONS.contains(&action.as_str()) {
        return Ok(format!("[error] web_browser: action must be one of {}", ACTIONS.join(", ")));
    }
    if plan && !READ_ACTIONS.contains(&action.as_str()) {
        return Ok(format!("[plan mode] web_browser: only {} work in plan mode; nothing is typed, clicked or saved.", READ_ACTIONS.join(", ")));
    }
    let mut req = Map::new();
    req.insert("session".into(), json!(ctx.session_id));
    req.insert("action".into(), json!(action));
    req.insert("limits".into(), limits(&ctx.settings));
    for k in ["ref", "text", "value", "key", "direction"] {
        if let Some(v) = arg_str(&a, k).filter(|v| !v.is_empty()) {
            req.insert(k.into(), json!(v));
        }
    }
    for k in ["amount", "index", "offset"] {
        if let Some(v) = arg_i64(&a, k) {
            req.insert(k.into(), json!(v));
        }
    }
    for k in ["submit", "close"] {
        if let Some(v) = a.get(k).and_then(Value::as_bool) {
            req.insert(k.into(), json!(v));
        }
    }
    let needs = |k: &str| matches!((action.as_str(), k), ("click" | "type" | "select", "ref"));
    if needs("ref") && !req.contains_key("ref") {
        return Ok(format!("[error] web_browser: {action} needs ref (an element ref like e12 from the snapshot)"));
    }
    let click_ref = req.get("ref").and_then(Value::as_str).unwrap_or("").to_string();
    if action == "fill_form" {
        match a.get("fields") {
            Some(Value::Array(f)) if !f.is_empty() => {
                req.insert("fields".into(), Value::Array(f.clone()));
            }
            _ => return Ok("[error] web_browser: fill_form needs fields, a list of {\"ref\": \"e5\", \"value\": \"...\"}".into()),
        }
    }
    let mut url = String::new();
    if let Some(u) = arg_str(&a, "url").filter(|u| !u.trim().is_empty()) {
        url = norm_url(&u);
    }
    if action == "navigate" && url.is_empty() {
        return Ok("[error] web_browser: navigate needs url".into());
    }
    if !url.is_empty() && matches!(action.as_str(), "navigate" | "download") {
        match check_open(ctx, &url) {
            Ok(allow) => {
                req.insert("allow_hosts".into(), json!(allow));
            }
            Err(e) => return Ok(e),
        }
        req.insert("url".into(), json!(url));
    }
    let dl = ctx.sandbox.read().await.host_path("/work/downloads").ok();
    if let Some(d) = &dl {
        if !std::fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_symlink()) {
            req.insert("download_dir".into(), json!(d.to_string_lossy()));
        }
    }
    let timeout = arg_i64(&a, "timeout_s").map(|s| s.clamp(1, 120) * 1000).unwrap_or(DEFAULT_TIMEOUT_MS);
    let v = match call(req, timeout).await {
        Ok(v) => v,
        Err(e) => return Ok(e),
    };
    let gen = GENERATION.load(Ordering::Relaxed);
    let prev = session_gens().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(ctx.session_id.clone(), gen);
    let restarted = prev.is_some_and(|p| p != gen);
    if v.get("ok").and_then(Value::as_bool) != Some(true) {
        let err = v.get("error").and_then(Value::as_str).unwrap_or("failed");
        return Ok(crate::gates::clean_untrusted(&format!("[error] web_browser {action}: {err}"), "web_browser", true));
    }
    let page_url = v.get("url").and_then(Value::as_str).unwrap_or_default().to_string();
    let mut text = v.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
    let ph = host_of(&page_url);
    if !ph.is_empty() && page_url.starts_with("http") {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web_hosts_allowed.insert(ph);
    }
    super::web::note_link_hosts(ctx, &text);
    if let Some(f) = v.get("file").and_then(Value::as_str) {
        let name = Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        text = format!("{text}\nSaved to /work/downloads/{name}; read it with the file tools.");
    }
    if let Some(b64) = v.get("image_b64").and_then(Value::as_str) {
        use base64::Engine;
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) {
            super::docs::attach_image(ctx, bytes, "image/jpeg", &format!("web_browser screenshot of {page_url}"));
            text.push_str("\nThe screenshot is attached after this result.");
        }
    }
    // repeated clicks on one control (OpenHands StuckDetector's repeated action, counted per element because the model
    // types between the clicks). Bug from benchmark logs: AssistantBench dev 748899d9, 2026-12-05, the DHL quote
    // button (one ref) was clicked 9 times over 4 minutes while the form showed "Mandatório" alerts
    if action == "click" {
        let r = click_ref.as_str();
        let n = {
            let mut m = click_counts().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if m.len() > 4096 {
                m.clear();
            }
            let c = m.entry(format!("{}\u{1}{page_url}\u{1}{r}", ctx.session_id)).or_insert(0);
            *c += 1;
            *c
        };
        if n == 3 || n == 6 {
            text.push_str(&format!("\n[note] {r} has now been clicked {n} times on this page. If it is not moving on, a field \
                is likely missing or invalid (look for alert or required lines with snapshot), or the site does not work \
                headless; after one fix, try another source or answer with what you have."));
        }
    }
    if restarted && action != "navigate" {
        text = format!("[note] the browser was restarted since the last call; earlier pages and form state were lost.\n{text}");
    }
    Ok(crate::gates::clean_untrusted(&text, "web_browser", true))
}

fn run<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(web_browser(ctx, a))
}

pub const DESC: &str = "A headless web browser for pages that need interaction or JavaScript: forms, logins the user \
asked for, search boxes, buttons, paging, menus, downloads. For looking something up, web_search and web_fetch are \
faster; use this when web_fetch cannot get the content or the task needs clicks or typing. navigate opens a URL and \
returns an accessibility snapshot of the page with element refs like [ref=e12]; click, type (text, submit=true presses \
Enter), select (value = option label) act on a ref and return only what changed; fill_form sets several fields at \
once (fields: [{ref, value}], checkboxes take true/false). snapshot shows the whole page again \
(offset pages through long ones); extract returns the main content as Markdown; press sends a key (Enter, Escape, \
ArrowDown); scroll (direction, amount, or ref); back; tabs lists tabs (index switches, close=true closes); wait_for \
waits until text appears; screenshot attaches a JPEG of the visible part (only when the layout or an image matters); \
download saves the file a ref's link starts (or url) into /work/downloads for the file tools. Cookie banners are \
dismissed. Refs change after navigation: use the latest snapshot.";

pub fn tools() -> Vec<Tool> {
    vec![Tool { name: "web_browser", description: DESC.into(), parameters: json!({"type": "object", "properties": {
        "action": {"type": "string", "enum": ACTIONS},
        "url": {"type": "string", "description": "navigate / download: the URL"},
        "ref": {"type": "string", "description": "element ref from the snapshot, e.g. e12"},
        "text": {"type": "string", "description": "type: the text; wait_for: the text to wait for"},
        "submit": {"type": "boolean", "description": "type: press Enter after typing"},
        "fields": {"type": "array", "description": "fill_form: the fields to set", "items": {"type": "object",
            "properties": {"ref": {"type": "string"}, "value": {"type": ["string", "boolean"]}}, "required": ["ref", "value"]}},
        "value": {"type": "string", "description": "select: the option to choose"},
        "key": {"type": "string", "description": "press: the key, e.g. Enter"},
        "direction": {"type": "string", "enum": ["down", "up"]},
        "amount": {"type": "integer", "description": "scroll: screens to scroll (default 1)"},
        "index": {"type": "integer", "description": "tabs: the tab to switch to or close"},
        "close": {"type": "boolean", "description": "tabs: close the tab at index"},
        "offset": {"type": "integer", "description": "snapshot: character position to continue from"},
        "timeout_s": {"type": "integer", "description": "seconds to wait for the action (default 20)"}},
        "required": ["action"]}), run, read_only: false, schema_fn: None, available: Some(available) }]
}

#[cfg(test)]
#[path = "tests_browser.rs"]
mod tests;

/// The short web_browser entry offered until the model first calls it (orchestrator.rs schemas(); Claude Code's
/// deferred MCP tools). The call itself takes every argument of the full schema.
pub fn stub_schema() -> Value {
    json!({"type": "function", "function": {
        "name": "web_browser",
        "description": "Headless browser for pages that need clicks, typing or JavaScript (forms, logins, search boxes, \
paging, downloads); for lookups web_search + web_fetch are faster. Start with action=navigate and url; the full \
action list is offered after the first call.",
        "parameters": {"type": "object", "properties": {
            "action": {"type": "string", "description": "navigate first"},
            "url": {"type": "string"}
        }, "required": ["action"]}
    }})
}
