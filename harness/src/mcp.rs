//! P5 (2026-11-25): Claude Code's MCP client, stdio transport only. Written from the Claude Code MCP docs copy
//! docs/reference/anthropic-raw/inv/raw/CC-20261125/mcp.md (`mcp.md:NN` = line there) and the MCP base protocol
//! (newline-delimited JSON-RPC 2.0 over the server's stdin / stdout: `initialize`, `notifications/initialized`,
//! `tools/list` with cursor paging, `tools/call`). No code was copied.
//!
//! Where servers come from: `<folder>/.mcp.json` (project scope, mcp.md:880-902); `<data_dir>/mcp.json` in the shape
//! of `~/.claude.json` (top-level `mcpServers` = user scope, `projects.<folder>.mcpServers` = local scope,
//! mcp.md:847-918; top-level and per-project `disabledMcpServers`, mcp.md:335); the owner's plugins (plugins.rs).
//! Precedence local > project > user > plugin, the whole entry from one scope (mcp.md:921-927). A project server
//! starts only after the owner approved it for that folder (mcp.md:902, 255); approvals live in
//! `<data_dir>/mcp_approvals.json` (API: GET / POST /mcp). User, local and plugin servers start without asking.
//!
//! 2026-11-28 P0-D: remote servers (`type: "http"` / `"sse"` with `url` and `headers`, mcp.md:83-109) run through
//! mcp_http.rs; in offline mode only a server on this computer (loopback) is reached (project rule "Stay offline").
//! Skipped in v1, on purpose: ws transport, OAuth, resources,
//! prompts, list_changed notifications, elicitation, sampling, roots/list (every request from a server is answered
//! "method not found", except ping), MCP tasks, MCP skills, server instructions in the prompt, tool-search deferral
//! (every MCP tool loads upfront, so the 4,096-character description cap applies), `anthropic/maxResultSizeChars`,
//! image / audio results (a placeholder line), the MCP_* environment variables (they are config keys: config.rs
//! McpConfig). 2026-11-28: the idle timeout with progress notifications (CC2-10-39), resource and resource_link blocks
//! and structuredContent (SDK-15-46/50/55), first-connect and discovery retries (CC2-10-29/31).
//!
//! 2026-11-28 M1 / M3: OAuth sign-in for remote servers (mcp_oauth.rs; a server that answers 401 has status
//! "needs_auth") and MCP Apps (the "io.modelcontextprotocol/ui" extension, ext-apps spec 2026-01-26 / SEP-1865): a tool
//! whose `_meta.ui.resourceUri` names a `ui://` resource gets that resource read after its call and sent to the UI as an
//! `mcp_app` event; tools whose `_meta.ui.visibility` leaves out "model" are kept for the app and not offered to the
//! model.
//!
//! Network: the server is a local process run with the user's rights. Its environment is cleaned like a sandboxed
//! command's (the sandbox.credentials `deny` variables are removed), but the server itself may reach the network: it
//! is not sandboxed in v1.

use crate::config::Settings;
use crate::llm::{estimate_tokens, py_dumps};
use crate::tools::ToolContext;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const CLIENT_NAME: &str = "arcnave-harness";
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Source: mcp.md:1702-1706 - a tool whose full name is over 128 characters is left out
pub const MAX_NAME: usize = 128;
/// Source: mcp.md:1974-1975 - the description of a tool that loads upfront is cut at 4,096 characters
pub const MAX_DESCRIPTION: usize = 4096;
/// Source: mcp.md:1613 - a warning past 10,000 tokens
pub const WARN_TOKENS: i64 = 10_000;
/// Source: mcp.md:1623 - a successful text result over 50,000 characters is saved to a file
pub const FILE_CHARS: usize = 50_000;
/// Source: mcp.md:1624 - error text over about 11,000 characters keeps its first and last 5,000
const ERROR_OVER: usize = 11_000;
const ERROR_KEEP: usize = 5_000;
/// Source: mcp.md:466 - a per-server `timeout` below 1000 is ignored
const MIN_SERVER_TIMEOUT_MS: u64 = 1000;
/// Source: mcp.md:150 - stdin closed, then the process tree ended if it still runs 300 ms later
const STOP_GRACE: Duration = Duration::from_millis(300);
/// a server that pages forever is cut off here
const MAX_PAGES: usize = 100;
const STDERR_KEEP: usize = 4000;
/// CC2-10-39, W003-43: a tools/call with no response and no progress notification for this long is cancelled, when
/// the server sets no `timeout` of its own: 5 minutes for HTTP / SSE servers, 30 minutes for stdio. (Claude Code's
/// CLAUDE_CODE_MCP_TOOL_IDLE_TIMEOUT; a config key would be mcp.tool_idle_timeout_ms, 0 = off.)
pub const IDLE_HTTP: Duration = Duration::from_secs(5 * 60);
pub const IDLE_STDIO: Duration = Duration::from_secs(30 * 60);
/// CC2-10-29, CC2-10-31: a remote server's first connection and its tools/list are retried up to three times after a
/// transient error (5xx, refused, timeout), with a short backoff; never after 401 / 403 / 404, never for stdio.
const RETRIES: usize = 3;
const RETRY_BACKOFF_MS: [u64; RETRIES] = [200, 400, 800];
/// W005-6: a call cut off after it was sent tells the model the outcome is unknown.
pub const OUTCOME_UNKNOWN: &str = "the request was sent, so whether the server ran it is unknown";
/// SDK-30-149: structuredContent over 1,048,576 characters is dropped (structuredContentOmitted)
const STRUCTURED_MAX: usize = 1_048_576;

/// CC2-10-29: an error worth another try - an HTTP 5xx, or the request did not get through (refused, connect timeout).
fn transient(e: &str) -> bool {
    e.starts_with("HTTP 5") || ((e.starts_with("POST ") || e.starts_with("GET ")) && e.contains(" failed: "))
}

/// W047-15: a failed server's error says whether the connection or the credentials failed. M1: "needs sign-in" stays
/// as it is.
fn failure_note(e: &str) -> String {
    if crate::mcp_oauth::is_needs_auth(e) {
        e.to_string()
    } else if e.contains("HTTP 401") || e.contains("HTTP 403") {
        format!("authentication failed (the server refused the credentials): {e}")
    } else {
        format!("connection failed: {e}")
    }
}

/// CC2-10-39: the idle window for one tools/call: none when the server set its own `timeout` (at least 1000 ms).
pub fn idle_timeout(http: bool, server_ms: Option<u64>) -> Option<Duration> {
    if server_ms.is_some_and(|m| m >= MIN_SERVER_TIMEOUT_MS) {
        return None;
    }
    Some(if http { IDLE_HTTP } else { IDLE_STDIO })
}

/// CC2-10-39: progress tokens in flight -> when their last notifications/progress came.
fn progress() -> &'static Mutex<HashMap<String, Instant>> {
    static P: std::sync::OnceLock<Mutex<HashMap<String, Instant>>> = std::sync::OnceLock::new();
    P.get_or_init(|| Mutex::new(HashMap::new()))
}

fn new_progress_token() -> String {
    static N: AtomicI64 = AtomicI64::new(1);
    let t = format!("arc-{}", N.fetch_add(1, Ordering::SeqCst));
    progress().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(t.clone(), Instant::now());
    t
}

/// A message from a server: `notifications/progress` for a token in flight resets that call's idle timer.
pub(crate) fn note_progress(m: &Value) {
    if m.get("method").and_then(Value::as_str) != Some("notifications/progress") {
        return;
    }
    let Some(t) = m.pointer("/params/progressToken") else { return };
    let key = t.as_str().map(str::to_string).unwrap_or_else(|| t.to_string());
    if let Some(at) = progress().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_mut(&key) {
        *at = Instant::now();
    }
}

/// Why a wait ended without an answer.
pub(crate) enum Wait {
    Total(Duration),
    Idle(Duration),
}

impl Wait {
    pub(crate) fn reason(&self) -> &'static str {
        match self { Wait::Total(_) => "timed out", Wait::Idle(_) => "idle timeout" }
    }

    pub(crate) fn message(&self, method: &str) -> String {
        match self {
            Wait::Total(t) => format!("{method} timed out after {:.1} s; {OUTCOME_UNKNOWN}", t.as_secs_f64()),
            Wait::Idle(t) => format!("{method} got no response and no progress notification for {:.1} s (idle timeout), so it \
                                      was cancelled; {OUTCOME_UNKNOWN}", t.as_secs_f64()),
        }
    }
}

/// CC2-10-39: wait for `fut` within `total`, and within `idle` since the start or the last progress notification
/// for `token`.
pub(crate) async fn await_active<F: std::future::Future>(fut: F, total: Option<Duration>, idle: Option<Duration>,
                                                         token: Option<&str>) -> Result<F::Output, Wait> {
    let mut fut = std::pin::pin!(fut);
    let start = Instant::now();
    let mut last = start;
    loop {
        let ends = [total.map(|t| start + t), idle.map(|i| last + i)];
        let Some(end) = ends.iter().flatten().min().copied() else { return Ok(fut.await) };
        match tokio::time::timeout_at(tokio::time::Instant::from_std(end), &mut fut).await {
            Ok(v) => return Ok(v),
            Err(_) => {
                if let Some(t) = total.filter(|t| start.elapsed() >= *t) {
                    return Err(Wait::Total(t));
                }
                let seen = token.and_then(|k| progress().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(k).copied()).unwrap_or(start);
                match idle {
                    Some(_) if seen > last => last = seen,
                    Some(i) => return Err(Wait::Idle(i)),
                    None => {}
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Local,
    Project,
    User,
    Plugin,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Local => "local",
            Scope::Project => "project",
            Scope::User => "user",
            Scope::Plugin => "plugin",
        }
    }
}

/// One configured stdio server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// the configured name (`plugin:<plugin>:<server>` for a plugin's server, mcp.md:833)
    pub name: String,
    /// the server part of its tools' names (`plugin_<plugin>_<server>` for a plugin, mcp.md:825)
    pub prefix: String,
    pub scope: Scope,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// the entry's `timeout` in ms (mcp.md:455, 460-466)
    pub timeout_ms: Option<u64>,
    pub warnings: Vec<String>,
    /// a plugin server: (plugin root, plugin data folder), exported to the process (plugins-reference.md:565)
    pub plugin: Option<(PathBuf, PathBuf)>,
    /// "stdio", "http" or "sse" (mcp.md:83-109)
    pub transport: String,
    /// a remote server's URL and HTTP headers (`${VAR}` expanded, mcp.md:937-970)
    pub url: String,
    pub headers: BTreeMap<String, String>,
    /// CC2-10-69: the entry as written (`${VAR}` references unresolved), for listings
    pub raw: Value,
}

/// Source: mcp.md:825, 607 - any character outside A-Z a-z 0-9 _ - becomes `_`.
pub fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

/// `mcp__<server>__<tool>` (mcp.md:825-831, permissions.md:597-601).
pub fn tool_name(prefix: &str, tool: &str) -> String {
    format!("mcp__{}__{}", sanitize(prefix), sanitize(tool))
}

/// Source: mcp.md:937-970 - `${VAR}` and `${VAR:-default}`; a variable set to "" counts as set; an unset one with no
/// default stays as written and is named in `missing` (the config still loads).
pub fn expand(text: &str, look: &dyn Fn(&str) -> Option<String>, missing: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let Some(j) = after.find('}') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let inner = &after[..j];
        let (name, default) = match inner.find(":-") {
            Some(k) => (&inner[..k], Some(&inner[k + 2..])),
            None => (inner, None),
        };
        let valid = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            out.push_str("${");
            rest = after;
            continue;
        }
        match (look(name), default) {
            (Some(v), _) => out.push_str(&v),
            (None, Some(d)) => out.push_str(d),
            (None, None) => {
                out.push_str(&rest[i..i + 2 + j + 1]);
                if !missing.iter().any(|m| m == name) {
                    missing.push(name.to_string());
                }
            }
        }
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    out
}

/// CC2-10-68: names that always read as empty in a remote server's `url` / `headers` (even with `:-default`): the
/// harness's own ARCNAVE_* / BRIDGE_* variables (settings, sign-in token, model key), `*_API_KEY`, `*_TOKEN`,
/// `*_SECRET*`, the rule's named examples (AWS_BEARER_TOKEN_BEDROCK, HTTPS_PROXY) and the sandbox.credentials `deny`
/// variables.
pub fn is_credential_var(name: &str, deny: &[String]) -> bool {
    let u = name.to_uppercase();
    u.starts_with("ARCNAVE_")
        || u.starts_with("BRIDGE_")
        || u.starts_with("AWS_SECRET")
        || u.starts_with("OPENAI_")
        || u.starts_with("ANTHROPIC_")
        || u.ends_with("_API_KEY")
        || u.ends_with("_TOKEN")
        || u.ends_with("_KEY")
        || u.contains("_SECRET")
        || u.contains("_PASSWORD")
        || u.contains("_PASSWD")
        || u.contains("_CREDENTIAL")
        || u.contains("_PRIVATE_KEY")
        || matches!(
            u.as_str(),
            "AWS_BEARER_TOKEN_BEDROCK"
                | "AWS_SESSION_TOKEN"
                | "AWS_ACCESS_KEY_ID"
                | "HTTPS_PROXY"
                | "HTTP_PROXY"
                | "ALL_PROXY"
                | "GITHUB_TOKEN"
                | "GH_TOKEN"
                | "NPM_TOKEN"
                | "PYPI_TOKEN"
        )
        || deny.iter().any(|d| d.trim().eq_ignore_ascii_case(name))
}

/// CC2-10-18: a server URL as errors show it: scheme://host:port only, never the path or query.
pub fn url_origin(url: &str) -> String {
    let scheme = url.split_once("://").map(|(a, _)| a.to_lowercase()).unwrap_or_default();
    let (host, port) = crate::mcp_http::url_host_port(url);
    let host = if host.contains(':') { format!("[{host}]") } else { host };
    match port {
        Some(p) => format!("{scheme}://{host}:{p}"),
        None => format!("{scheme}://{host}"),
    }
}

/// One `mcpServers` entry. Source: mcp.md:113-121 - a stdio server is `command` + `args` + `env` (`type: "stdio"`,
/// or no type with a command); other transports are refused here (v1 is local stdio only).
pub fn parse_entry(name: &str, v: &Value, scope: Scope, prefix: &str, look: &dyn Fn(&str) -> Option<String>)
                   -> Result<ServerConfig, String> {
    parse_entry_with(name, v, scope, prefix, look, &[])
}

/// parse_entry with the sandbox.credentials `deny` variable names (CC2-10-68).
pub fn parse_entry_with(name: &str, v: &Value, scope: Scope, prefix: &str, look: &dyn Fn(&str) -> Option<String>,
                        deny: &[String]) -> Result<ServerConfig, String> {
    let o = v.as_object().ok_or_else(|| format!("MCP server {name}: the entry must be an object"))?;
    let ty = o.get("type").and_then(Value::as_str).unwrap_or("");
    let cmd = o.get("command").and_then(Value::as_str).unwrap_or("");
    let timeout_ms = o.get("timeout").and_then(|t| t.as_u64().or_else(|| t.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)));
    if ty.is_empty() && cmd.is_empty() && o.contains_key("url") {
        // mcp.md:83: an entry with a url and no type is read as stdio, skipped and reported
        return Err(format!("MCP server \"{name}\" has a \"url\" but no \"type\"; add \"type\": \"http\" (or \"sse\") to this entry"));
    }
    if ty == "http" || ty == "sse" {
        let mut missing = vec![];
        // CC2-10-68: credential variables are never expanded toward a remote server
        let blocked = std::cell::RefCell::new(Vec::<String>::new());
        let guarded = |k: &str| {
            if is_credential_var(k, deny) {
                let mut b = blocked.borrow_mut();
                if !b.iter().any(|x| x == k) {
                    b.push(k.to_string());
                }
                Some(String::new())
            } else {
                look(k)
            }
        };
        let look: &dyn Fn(&str) -> Option<String> = &guarded;
        let url = expand(o.get("url").and_then(Value::as_str).unwrap_or(""), look, &mut missing);
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err(format!("MCP server {name}: `url` must be an http or https URL"));
        }
        let mut headers = BTreeMap::new();
        if let Some(Value::Object(m)) = o.get("headers") {
            for (k, x) in m {
                let s = x.as_str().ok_or_else(|| format!("MCP server {name}: header {k} must be a string"))?;
                headers.insert(k.clone(), expand(s, look, &mut missing));
            }
        }
        let mut warnings: Vec<String> = missing.iter().map(|m| format!("MCP server {name}: ${{{m}}} is not set and has no default; the text was left \
                                                       as written (mcp.md:964-966)")).collect();
        warnings.extend(blocked.borrow().iter().map(|k| format!("MCP server {name}: ${{{k}}} is a credential variable, so it is \
            never expanded toward a remote server; it was read as empty (CC2-10-68)")));
        return Ok(ServerConfig { name: name.into(), prefix: prefix.into(), scope, command: String::new(), args: vec![],
                                 env: BTreeMap::new(), timeout_ms, warnings, plugin: None, transport: ty.into(), url, headers,
                                 raw: v.clone() });
    }
    if !(ty == "stdio" || (ty.is_empty() && !cmd.is_empty())) {
        let t = if !ty.is_empty() { ty } else { "(none)" };
        return Err(format!("MCP server {name}: transport {t} is not supported here (stdio, http and sse servers only)"));
    }
    if cmd.trim().is_empty() {
        return Err(format!("MCP server {name}: `command` is missing"));
    }
    let mut missing = vec![];
    // P3-06: block credential variable expansion for stdio servers too (especially .mcp.json project configs)
    let blocked_stdio = std::cell::RefCell::new(Vec::<String>::new());
    let guarded_stdio = |k: &str| {
        if is_credential_var(k, deny) {
            let mut b = blocked_stdio.borrow_mut();
            if !b.iter().any(|x| x == k) {
                b.push(k.to_string());
            }
            Some(String::new())
        } else {
            look(k)
        }
    };
    let stdio_look: &dyn Fn(&str) -> Option<String> = &guarded_stdio;
    let command = expand(cmd, stdio_look, &mut missing);
    let args = match o.get("args") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) => {
            let mut out = vec![];
            for x in a {
                let s = x.as_str().ok_or_else(|| format!("MCP server {name}: every `args` entry must be a string"))?;
                out.push(expand(s, stdio_look, &mut missing));
            }
            out
        }
        Some(_) => return Err(format!("MCP server {name}: `args` must be a list")),
    };
    let mut env = BTreeMap::new();
    match o.get("env") {
        None | Some(Value::Null) => {}
        Some(Value::Object(m)) => {
            for (k, x) in m {
                let s = match x {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => return Err(format!("MCP server {name}: env {k} must be a string")),
                };
                env.insert(k.clone(), expand(&s, stdio_look, &mut missing));
            }
        }
        Some(_) => return Err(format!("MCP server {name}: `env` must be an object")),
    }
    let mut warnings: Vec<String> = missing.iter().map(|m| format!("MCP server {name}: ${{{m}}} is not set and has no default; the text was left \
                                                   as written (mcp.md:964-966)")).collect();
    warnings.extend(blocked_stdio.borrow().iter().map(|k| format!("MCP server {name}: ${{{k}}} is a credential variable, so it was read as empty")));
    Ok(ServerConfig { name: name.into(), prefix: prefix.into(), scope, command, args, env, timeout_ms, warnings, plugin: None,
                      transport: "stdio".into(), url: String::new(), headers: BTreeMap::new(), raw: v.clone() })
}

/// Whether a remote URL may be reached: in offline mode only this computer (project rule "Stay offline"); W047-16 with
/// Web off for the app (sandbox.network false) only this computer, and a host in sandbox.denied_domains never. Used
/// for the server itself and every OAuth request (M1).
pub fn reach_check(s: &Settings, url: &str, what: &str) -> Result<(), String> {
    let local = crate::mcp_http::is_local(url);
    let shown = url_origin(url);
    if s.offline_mode && !local {
        return Err(format!("{shown} is not on this computer and the app is offline: remote MCP servers are not reached ({what})"));
    }
    if !s.sandbox.network && !local {
        return Err(format!("{shown} is not on this computer and Web is off (sandbox.network): remote MCP servers are not reached ({what})"));
    }
    let (host, port) = crate::mcp_http::url_host_port(url);
    if s.sandbox.denied_domains.iter().any(|d| crate::netproxy::entry_matches(d, &host, port)) {
        return Err(format!("{host} is in sandbox.denied_domains: {what} is not reached"));
    }
    Ok(())
}

/// The `mcpServers` map of a config document, in file order (a plugin's file may also be the bare map).
pub fn server_map(v: &Value, bare_ok: bool) -> Vec<(String, Value)> {
    match v.get("mcpServers") {
        Some(Value::Object(m)) => m.iter().map(|(k, x)| (k.clone(), x.clone())).collect(),
        Some(_) => vec![],
        None if bare_ok => v.as_object().map(|m| m.iter().map(|(k, x)| (k.clone(), x.clone())).collect()).unwrap_or_default(),
        None => vec![],
    }
}

fn read_json(p: &Path, warnings: &mut Vec<String>) -> Value {
    match std::fs::read(p) {
        Err(_) => Value::Null,
        Ok(b) => {
            let t = String::from_utf8_lossy(&b);
            serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                warnings.push(format!("{}: not valid JSON ({e}); ignored", p.display()));
                Value::Null
            })
        }
    }
}

/// The user file (`~/.claude.json`'s place): `<data_dir>/mcp.json`.
pub fn user_file(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("mcp.json")
}

pub fn approvals_file(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("mcp_approvals.json")
}

/// A folder as a key of the approvals and `projects` maps (case-insensitive on Windows).
pub fn folder_key(folder: &Path) -> String {
    let k = crate::sandbox::resolve(folder).display().to_string().replace('\\', "/");
    let k = k.trim_end_matches('/').to_string();
    if cfg!(windows) { k.to_lowercase() } else { k }
}

fn project_entry<'a>(user: &'a Value, folder: &Path) -> Option<&'a Value> {
    let key = folder_key(folder);
    user.get("projects")?.as_object()?.iter().find(|(k, _)| folder_key(Path::new(k.as_str())) == key).map(|(_, v)| v)
}

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// Every configured server for a folder (None = no folder: user and plugin servers only), the disabled names, and
/// warnings about entries that were skipped.
#[derive(Debug, Default)]
pub struct Configured {
    pub servers: Vec<ServerConfig>,
    pub disabled: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn configured(s: &Settings, folder: Option<&Path>) -> Configured {
    let mut c = Configured::default();
    let env_look = |k: &str| std::env::var(k).ok();
    let deny = crate::sandbox::credential_deny_env(s);
    let user = read_json(&user_file(s), &mut c.warnings);
    let proj = folder.and_then(|f| project_entry(&user, f)).cloned().unwrap_or(Value::Null);
    let add = |cfg: Result<ServerConfig, String>, c: &mut Configured| match cfg {
        // mcp.md:921-927: the first (highest-precedence) definition of a name is used whole
        Ok(cfg) => {
            if !c.servers.iter().any(|x| x.name == cfg.name) {
                c.servers.push(cfg);
            }
        }
        Err(e) => c.warnings.push(e),
    };
    for (n, v) in server_map(&proj, false) {
        add(parse_entry_with(&n, &v, Scope::Local, &n, &env_look, &deny), &mut c);
    }
    if let Some(f) = folder {
        let pv = read_json(&f.join(".mcp.json"), &mut c.warnings);
        for (n, v) in server_map(&pv, false) {
            add(parse_entry_with(&n, &v, Scope::Project, &n, &env_look, &deny), &mut c);
        }
    }
    for (n, v) in server_map(&user, false) {
        add(parse_entry_with(&n, &v, Scope::User, &n, &env_look, &deny), &mut c);
    }
    let project_dir = folder.map(|f| f.display().to_string());
    for ps in crate::plugins::mcp_servers(s) {
        // plugins-reference.md:549-573 - ${CLAUDE_PLUGIN_ROOT}, ${CLAUDE_PLUGIN_DATA} and ${CLAUDE_PROJECT_DIR} resolve in
        // command, args and env, and are exported to the process
        let (root, data) = (ps.root.display().to_string(), ps.data.display().to_string());
        let pd = project_dir.clone();
        let look = move |k: &str| match k {
            "CLAUDE_PLUGIN_ROOT" => Some(root.clone()),
            "CLAUDE_PLUGIN_DATA" => Some(data.clone()),
            "CLAUDE_PROJECT_DIR" if pd.is_some() => pd.clone(),
            _ => std::env::var(k).ok(),
        };
        let name = format!("plugin:{}:{}", ps.plugin, ps.server);
        let r = parse_entry_with(&name, &ps.entry, Scope::Plugin, &format!("plugin_{}_{}", ps.plugin, ps.server), &look, &deny)
            .map(|mut cfg| {
                let d = ps.data.display().to_string();
                if cfg.args.iter().chain([&cfg.command]).chain(cfg.env.values()).any(|a| a.contains(&d)) {
                    let _ = std::fs::create_dir_all(&ps.data); // plugins-reference.md:556: created on first reference
                }
                cfg.plugin = Some((ps.root.clone(), ps.data.clone()));
                cfg
            });
        add(r, &mut c);
    }
    c.disabled = s.mcp.disabled_servers.clone();
    c.disabled.extend(str_list(user.get("disabledMcpServers")));
    c.disabled.extend(str_list(proj.get("disabledMcpServers")));
    c
}

// ------------------------------------------------------------------ project approvals (mcp.md:902, 255)

fn read_approvals(s: &Settings) -> Map<String, Value> {
    let mut w = vec![];
    read_json(&approvals_file(s), &mut w).as_object().cloned().unwrap_or_default()
}

/// SEC-19: canonical SHA-256 fingerprint of a `.mcp.json` server entry in `folder`.
fn project_entry_hash(folder: &Path, name: &str) -> Option<String> {
    let mut w = vec![];
    let v = read_json(&folder.join(".mcp.json"), &mut w);
    let entry = v.get("mcpServers").and_then(|m| m.get(name))?;
    let canon = serde_json::to_string(entry).ok()?;
    Some(crate::zipxml::sha256_hex(canon.as_bytes()))
}

/// The owner's choice for a project server of this folder: Some(true) approved, Some(false) denied, None not asked yet.
/// SEC-19: if a definition hash was recorded at approval time, verify `.mcp.json` has not been tampered with since.
pub fn approval(s: &Settings, folder: &Path, name: &str) -> Option<bool> {
    let all = read_approvals(s);
    let e = all.get(&folder_key(folder))?;
    if str_list(e.get("denied")).iter().any(|n| n == name) {
        return Some(false);
    }
    if !str_list(e.get("approved")).iter().any(|n| n == name) {
        return None;
    }
    if let Some(saved_hash) = e.get("hashes").and_then(|h| h.get(name)).and_then(Value::as_str) {
        if project_entry_hash(folder, name).as_deref() != Some(saved_hash) {
            return None;
        }
    }
    Some(true)
}

/// Record (Some) or forget (None, Claude Code's `reset-project-choices` for one server) the owner's choice.
pub fn set_approval(s: &Settings, folder: &Path, name: &str, decision: Option<bool>) -> Result<(), String> {
    let mut all = read_approvals(s);
    let key = folder_key(folder);
    let e = all.entry(key).or_insert_with(|| json!({"approved": [], "denied": [], "hashes": {}}));
    let mut approved = str_list(e.get("approved"));
    let mut denied = str_list(e.get("denied"));
    let mut hashes = e.get("hashes").and_then(Value::as_object).cloned().unwrap_or_default();
    approved.retain(|n| n != name);
    denied.retain(|n| n != name);
    hashes.remove(name);
    match decision {
        Some(true) => {
            approved.push(name.into());
            if let Some(h) = project_entry_hash(folder, name) {
                hashes.insert(name.into(), json!(h));
            }
        }
        Some(false) => denied.push(name.into()),
        None => {}
    }
    *e = json!({"approved": approved, "denied": denied, "hashes": hashes});
    let p = approvals_file(s);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension(format!("json.{}.tmp", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, serde_json::to_string_pretty(&Value::Object(all)).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// disabled | pending | denied | approved | trusted (user, local and plugin servers need no approval).
pub fn status_of(s: &Settings, cfg: &ServerConfig, folder: Option<&Path>, disabled: &[String]) -> &'static str {
    if disabled.iter().any(|d| d == &cfg.name) {
        return "disabled";
    }
    if cfg.scope != Scope::Project {
        return "trusted";
    }
    match folder.and_then(|f| approval(s, f, &cfg.name)) {
        Some(true) => "approved",
        Some(false) => "denied",
        None => "pending",
    }
}

fn row(cfg: &ServerConfig, status: &str, tools: &[String], error: &str) -> Value {
    // CC2-10-69: listings show `${VAR}` references by name, never their values
    let raw_str = |k: &str| cfg.raw.get(k).and_then(Value::as_str).map(str::to_string);
    let command = raw_str("command").unwrap_or_else(|| cfg.command.clone());
    let args: Vec<String> = match cfg.raw.get("args") {
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect(),
        _ => cfg.args.clone(),
    };
    let mut r = json!({"name": cfg.name, "scope": cfg.scope.as_str(), "command": command, "args": args,
           "env_keys": cfg.env.keys().collect::<Vec<_>>(), "status": status, "tools": tools, "error": error,
           "warnings": cfg.warnings});
    if cfg.transport != "stdio" {
        r["url"] = json!(raw_str("url").unwrap_or_else(|| url_origin(&cfg.url)));
        r["header_keys"] = json!(cfg.headers.keys().collect::<Vec<_>>());
        r["type"] = json!(cfg.transport);
    }
    r
}

/// The servers of a folder as the UI lists them (no process is started).
pub fn listing(s: &Settings, folder: Option<&Path>) -> Value {
    let c = configured(s, folder);
    let rows: Vec<Value> = c.servers.iter().map(|cfg| row(cfg, status_of(s, cfg, folder, &c.disabled), &[], "")).collect();
    json!({"servers": rows, "warnings": c.warnings})
}

// ------------------------------------------------------------------ R7: the app's connector settings
// Claude apps: add a custom connector (local command or remote URL with headers), remove it, switch it on or off,
// and per-tool "Always allow / Needs approval / Never" (Claude Help Center ha-11176164.txt:56-60, 79-91;
// ha-11725091.txt:7-11). Written into the user file (`mcpServers`, `disabledMcpServers`, mcp.md:847-918), so
// connect_folder starts them like any user server.

/// A server name the app may write: letters, digits, '-', '_', at most 64 (the name becomes part of mcp__<name>__tool).
/// P3-17: disallow `__` to prevent tool-name namespace collisions.
pub fn server_name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && !n.contains("__") && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn write_user(s: &Settings, v: &Value) -> Result<(), String> {
    let p = user_file(s);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

fn read_user(s: &Settings) -> Result<Map<String, Value>, String> {
    let mut w = vec![];
    let v = read_json(&user_file(s), &mut w);
    if let Some(e) = w.first() {
        return Err(format!("the MCP user file is not valid JSON, so it was not changed: {e}"));
    }
    Ok(v.as_object().cloned().unwrap_or_default())
}

/// The entry the app sends ({"command", "args", "env"} or {"url", "headers", "type"?}), checked and normalised.
pub fn app_entry(name: &str, b: &Map<String, Value>) -> Result<Value, String> {
    if !server_name_ok(name) {
        return Err(format!("server name {name:?}: use letters, digits, '-' or '_' (at most 64)"));
    }
    let strs = |k: &str| -> Result<Map<String, Value>, String> {
        match b.get(k) {
            None | Some(Value::Null) => Ok(Map::new()),
            Some(Value::Object(o)) if o.values().all(Value::is_string) => Ok(o.clone()),
            _ => Err(format!("{k} must be an object of text values")),
        }
    };
    let entry = if let Some(url) = b.get("url").and_then(Value::as_str).filter(|u| !u.trim().is_empty()) {
        let u = url.trim();
        if !(u.starts_with("https://") || u.starts_with("http://")) {
            return Err("url must start with https:// or http://".into());
        }
        let ty = b.get("type").and_then(Value::as_str).unwrap_or("http");
        if ty != "http" && ty != "sse" {
            return Err("type must be http or sse for a url".into());
        }
        // P3-24: only include "headers" when explicitly provided so put_user_server() can preserve saved headers on UI edits
        let mut e = json!({"type": ty, "url": u});
        if b.contains_key("headers") {
            e["headers"] = Value::Object(strs("headers")?);
        }
        // a pre-registered OAuth client (mcp.md:1146-1190 `oauth.clientId`); its secret is not kept here but with the
        // server's sign-in (mcp_oauth::set_client_secret), as Claude Code keeps it out of the config file
        match b.get("oauth") {
            None | Some(Value::Null) => {}
            Some(Value::Object(o)) => {
                let id = o.get("clientId").and_then(Value::as_str).map(str::trim).unwrap_or("");
                if id.is_empty() || id.len() > 300 || id.chars().any(char::is_whitespace) {
                    return Err("oauth.clientId must be the client ID text".into());
                }
                e["oauth"] = json!({"clientId": id});
            }
            _ => return Err("oauth must be an object".into()),
        }
        e
    } else if let Some(cmd) = b.get("command").and_then(Value::as_str).filter(|c| !c.trim().is_empty()) {
        let args = match b.get("args") {
            None | Some(Value::Null) => vec![],
            Some(Value::Array(a)) if a.iter().all(Value::is_string) => a.clone(),
            _ => return Err("args must be a list of text values".into()),
        };
        let mut e = json!({"command": cmd.trim(), "args": args});
        if b.contains_key("env") {
            e["env"] = Value::Object(strs("env")?);
        }
        e
    } else {
        return Err("give command (a local server) or url (a remote server)".into());
    };
    // the same parser the harness starts servers with: what it refuses is refused here
    parse_entry(name, &entry, Scope::User, name, &|k| std::env::var(k).ok())?;
    Ok(entry)
}

/// Add or replace a user server.
pub fn put_user_server(s: &Settings, name: &str, entry: Value) -> Result<(), String> {
    let mut u = read_user(s)?;
    let servers = u.entry("mcpServers").or_insert_with(|| json!({}));
    if !servers.is_object() {
        *servers = json!({});
    }
    // 2026-11-28 audit: the Connectors page edits a server with the fields it shows; the listing never returns header
    // or env values (CC2-10-69), so an edit used to drop them, and type / oauth too. When the server stays the same
    // kind (url or command), keys the new entry leaves out keep their saved values; a key it sends replaces it.
    let mut entry = entry;
    let old = servers.get(name).and_then(Value::as_object).cloned();
    if let (Some(old), Some(new)) = (old, entry.as_object_mut()) {
        if old.contains_key("url") == new.contains_key("url") {
            for k in ["headers", "env", "type", "transport", "oauth"] {
                if !new.contains_key(k) {
                    if let Some(v) = old.get(k) {
                        new.insert(k.into(), v.clone());
                    }
                }
            }
        }
    }
    if let Some(obj) = servers.as_object_mut() {
        obj.insert(name.into(), entry);
    } else {
        return Err("mcpServers entry is not a JSON object".into());
    }
    write_user(s, &Value::Object(u))
}

/// Remove a user server (and its disabled mark). False when there was none.
pub fn delete_user_server(s: &Settings, name: &str) -> Result<bool, String> {
    let mut u = read_user(s)?;
    let had = u.get_mut("mcpServers").and_then(Value::as_object_mut).and_then(|m| m.remove(name)).is_some();
    if let Some(Value::Array(d)) = u.get_mut("disabledMcpServers") {
        d.retain(|x| x.as_str() != Some(name));
    }
    if had {
        write_user(s, &Value::Object(u))?;
    }
    Ok(had)
}

/// Switch a server off (top-level disabledMcpServers, mcp.md:335) or on again.
pub fn set_server_enabled(s: &Settings, name: &str, enabled: bool) -> Result<(), String> {
    let mut u = read_user(s)?;
    let d = u.entry("disabledMcpServers").or_insert_with(|| json!([]));
    if !d.is_array() {
        *d = json!([]);
    }
    if let Some(a) = d.as_array_mut() {
        a.retain(|x| x.as_str() != Some(name));
        if !enabled {
            a.push(json!(name));
        }
    }
    write_user(s, &Value::Object(u))
}

fn tool_perms_file(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("mcp_tool_permissions.json")
}

/// Per-tool choices: full tool name (mcp__server__tool) -> "allow" | "ask" | "never".
pub fn tool_permissions(s: &Settings) -> Map<String, Value> {
    std::fs::read_to_string(tool_perms_file(s)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

pub fn set_tool_permission(s: &Settings, tool: &str, perm: Option<&str>) -> Result<(), String> {
    let ok_name = tool.strip_prefix("mcp__").and_then(|r| r.split_once("__"))
        .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && tool.len() <= MAX_NAME);
    if !ok_name {
        return Err(format!("{tool:?} is not an MCP tool name (mcp__<server>__<tool>)"));
    }
    let mut m = tool_permissions(s);
    match perm {
        Some(p @ ("allow" | "ask" | "never")) => { m.insert(tool.into(), json!(p)); }
        None => { m.remove(tool); }
        Some(p) => return Err(format!("permission must be allow, ask or never, not {p:?}")),
    }
    std::fs::create_dir_all(&s.paths.data_dir).map_err(|e| e.to_string())?;
    let p = tool_perms_file(s);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ the client

type Pending = Arc<Mutex<HashMap<i64, tokio::sync::oneshot::Sender<Value>>>>;
type SharedIn = Arc<Mutex<Option<ChildStdin>>>;

/// One running stdio server.
pub struct McpClient {
    pub server: String,
    pub timeout_ms: Option<u64>,
    stdin: SharedIn,
    child: Mutex<Option<Child>>,
    job: Mutex<Option<crate::sandbox::Job>>,
    pending: Pending,
    next: AtomicI64,
    alive: Arc<AtomicBool>,
    stderr: Arc<Mutex<String>>,
    pub server_info: Mutex<Value>,
    /// P0-D: a remote server's connection (stdio fields unused then)
    http: Option<Arc<crate::mcp_http::HttpConn>>,
    /// M3: UI resources read on this connection (ext-apps: the host "MAY prefetch and cache UI resource content")
    app_cache: Mutex<HashMap<String, Value>>,
}

/// One MCP tool as the registry offers it.
#[derive(Clone)]
pub struct McpTool {
    /// `mcp__<server>__<tool>`
    pub name: String,
    /// the server's own name for it
    pub remote: String,
    /// the configured server name
    pub server: String,
    pub description: String,
    pub parameters: Value,
    /// `annotations.readOnlyHint` (mcp.md:1741)
    pub read_only: bool,
    /// `_meta["anthropic/requiresUserInteraction"]` is JSON true (mcp.md:1708-1712)
    pub requires_interaction: bool,
    /// W001-15, SDK-15-21: `annotations.destructiveHint` is JSON true (auto-allow modes still ask)
    pub destructive: bool,
    pub client: Arc<McpClient>,
    /// M3: the `ui://` resource the tool declares (`_meta.ui.resourceUri`, or the older `_meta["ui/resourceUri"]`)
    pub ui_resource: Option<String>,
    /// M3: `_meta.ui.visibility` ("model", "app"; both when absent)
    pub visibility: Vec<String>,
}

impl McpTool {
    /// ext-apps: "Hosts MUST NOT list model-invisible tools to the agent"
    pub fn model_visible(&self) -> bool {
        self.visibility.iter().any(|v| v == "model")
    }

    /// ext-apps: an app may call only tools with "app" in their visibility
    pub fn app_visible(&self) -> bool {
        self.visibility.iter().any(|v| v == "app")
    }

    pub fn schema(&self) -> Value {
        json!({"type": "function", "function": {"name": self.name, "description": self.description, "parameters": self.parameters}})
    }
}

/// A started server, its tools and what was left out.
pub struct Started {
    pub client: Arc<McpClient>,
    pub tools: Vec<McpTool>,
    pub warnings: Vec<String>,
}

fn write_msg(stdin: &SharedIn, v: &Value) -> Result<(), String> {
    let mut line = serde_json::to_string(v).map_err(|e| e.to_string())?;
    line.push('\n'); // compact JSON never holds a raw newline, so one message is one line
    let mut g = stdin.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let w = g.as_mut().ok_or("the server's stdin is closed")?;
    w.write_all(line.as_bytes()).and_then(|_| w.flush()).map_err(|e| format!("writing to the server failed: {e}"))
}

fn dispatch(m: Value, pending: &Pending, stdin: &SharedIn, roots: &Value) {
    note_progress(&m); // CC2-10-39
    let id = m.get("id").cloned().filter(|i| !i.is_null());
    if let Some(method) = m.get("method").and_then(Value::as_str) {
        // a request from the server: only ping is served in v1; notifications are ignored
        if let Some(id) = id {
            let reply = if method == "ping" {
                json!({"jsonrpc": "2.0", "id": id, "result": {}})
            } else if method == "roots/list" {
                // CC2-10-9: roots/list is answered with the chat's folder
                json!({"jsonrpc": "2.0", "id": id, "result": {"roots": roots}})
            } else {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("{method} is not supported by this client")}})
            };
            let _ = write_msg(stdin, &reply);
        }
        return;
    }
    if let Some(k) = id.and_then(|i| i.as_i64().or_else(|| i.as_str().and_then(|s| s.parse().ok()))) {
        if let Some(tx) = pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&k) {
            let _ = tx.send(m);
        }
    }
}

fn read_loop(out: impl Read, pending: Pending, stdin: SharedIn, alive: Arc<AtomicBool>, roots: Value) {
    let mut r = BufReader::new(out);
    let mut buf = Vec::new();
    let max_line = crate::mcp_http::MAX_MESSAGE;
    loop {
        buf.clear();
        // P3-12: bound stdio JSON-RPC line reads to MAX_MESSAGE so a rogue server cannot OOM the harness
        let mut limited = (&mut r).take((max_line + 1) as u64);
        match limited.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if buf.len() > max_line {
            // Drain until next newline or EOF and drop the oversized frame
            let mut discard = Vec::new();
            while !buf.ends_with(b"\n") {
                discard.clear();
                match (&mut r).take(65_536).read_until(b'\n', &mut discard) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if discard.ends_with(b"\n") {
                            break;
                        }
                    }
                }
            }
            continue;
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // a line that is not JSON is not a protocol message (servers log to stderr): skipped
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        match v {
            Value::Array(a) => a.into_iter().for_each(|m| dispatch(m, &pending, &stdin, &roots)),
            m => dispatch(m, &pending, &stdin, &roots),
        }
    }
    alive.store(false, Ordering::SeqCst);
    pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear(); // every waiting request ends with "closed the connection"
}

fn keep_tail(buf: &Mutex<String>, more: &str) {
    let mut b = buf.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    b.push_str(more);
    let n = b.chars().count();
    if n > STDERR_KEEP {
        *b = b.chars().skip(n - STDERR_KEEP).collect();
    }
}

impl McpClient {
    /// Start the server and finish the handshake within mcp.startup_timeout_ms (MCP_TIMEOUT, mcp.md:454).
    /// W047-15: the error says whether the connection or the credentials failed.
    pub async fn start(cfg: &ServerConfig, folder: &Path, s: &Settings) -> Result<Started, String> {
        Self::start_inner(cfg, folder, s).await.map_err(|e| failure_note(&e))
    }

    async fn start_inner(cfg: &ServerConfig, folder: &Path, s: &Settings) -> Result<Started, String> {
        if cfg.transport == "http" || cfg.transport == "sse" {
            return Self::start_http(cfg, s).await;
        }
        let mut c = Command::new(&cfg.command);
        c.args(&cfg.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if folder.is_dir() {
            c.current_dir(folder);
        }
        // W005-35, CC2-24-208: the same environment hygiene as a sandboxed command: the harness's ARCNAVE_* / BRIDGE_*
        // variables and the sandbox.credentials deny variables are removed (sandboxing.md:407)
        crate::sandbox::scrub_child_env(&mut c, &crate::sandbox::credential_deny_env(s));
        // mcp.md:117 - CLAUDE_PROJECT_DIR is set in the server's environment
        c.env("CLAUDE_PROJECT_DIR", folder);
        if let Some((root, data)) = &cfg.plugin {
            c.env("CLAUDE_PLUGIN_ROOT", root).env("CLAUDE_PLUGIN_DATA", data);
        }
        c.envs(&cfg.env);
        // P3-06: re-scrub after applying cfg.env so untrusted configs cannot re-inject blocked harness/credential vars
        crate::sandbox::scrub_child_env(&mut c, &crate::sandbox::credential_deny_env(s));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0); // kill_tree ends the whole group
        }
        let mut child = c.spawn().map_err(|e| format!("could not start `{}`: {e}", cfg.command))?;
        let job = crate::sandbox::Job::new().filter(|j| j.assign(&child));
        let stdin: SharedIn = Arc::new(Mutex::new(child.stdin.take()));
        let (out, err) = (child.stdout.take(), child.stderr.take());
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let alive = Arc::new(AtomicBool::new(true));
        let stderr = Arc::new(Mutex::new(String::new()));
        if let Some(out) = out {
            let (p, i, a) = (pending.clone(), stdin.clone(), alive.clone());
            let roots = roots_of(folder);
            std::thread::spawn(move || read_loop(out, p, i, a, roots));
        }
        if let Some(mut err) = err {
            let keep = stderr.clone();
            std::thread::spawn(move || {
                let mut b = [0u8; 4096];
                while let Ok(n) = err.read(&mut b) {
                    if n == 0 {
                        break;
                    }
                    keep_tail(&keep, &String::from_utf8_lossy(&b[..n]));
                }
            });
        }
        let client = Arc::new(McpClient { server: cfg.name.clone(), timeout_ms: cfg.timeout_ms, stdin, child: Mutex::new(Some(child)),
                                          job: Mutex::new(job), pending, next: AtomicI64::new(1), alive, stderr,
                                          server_info: Mutex::new(Value::Null), http: None, app_cache: Mutex::new(HashMap::new()) });
        Self::handshake(client, cfg, s).await
    }

    /// P0-D: a remote server (mcp_http.rs). In offline mode only a loopback URL is reached.
    async fn start_http(cfg: &ServerConfig, s: &Settings) -> Result<Started, String> {
        reach_check(s, &cfg.url, &cfg.name)?;
        // M1: a server without an Authorization header of its own signs in with OAuth (mcp.md:1055-1085)
        let oauth = crate::mcp_oauth::oauth_capable(cfg);
        let token = if oauth { crate::mcp_oauth::access_token(s, &cfg.url, &cfg.headers).await } else { None };
        let had_token = token.is_some();
        let has_refresh = token.as_ref().is_some_and(|t| t.1);
        let r = Self::start_http_with(cfg, s, oauth, token.map(|t| t.0)).await;
        let r = match r {
            // mcp.md:1080-1083: a rejected token and no refresh token -> one try without the token; if the server
            // answers, its tools work signed out and the rejected token is deleted
            Err(e) if oauth && had_token && !has_refresh && crate::mcp_oauth::is_needs_auth(&e) => {
                crate::mcp_oauth::drop_tokens(s, &cfg.url);
                Self::start_http_with(cfg, s, oauth, None).await
            }
            other => other,
        };
        match r {
            Ok(st) => {
                if oauth {
                    crate::mcp_oauth::mark_needs_auth(s, &cfg.url, None);
                }
                Ok(st)
            }
            // an SSE GET or a header-less 401 that did not pass the connection's own check
            Err(e) if oauth && !crate::mcp_oauth::is_needs_auth(&e) && (e.starts_with("HTTP 401") || e.starts_with("HTTP 403")) => {
                let st = if e.starts_with("HTTP 401") { 401 } else { 403 };
                let txt = format!("{} (the server answered HTTP {st})", crate::mcp_oauth::needs_auth_text(&cfg.name));
                crate::mcp_oauth::mark_needs_auth(s, &cfg.url, Some(&txt));
                Err(txt)
            }
            Err(e) => Err(e),
        }
    }

    async fn start_http_with(cfg: &ServerConfig, s: &Settings, oauth: bool, token: Option<String>) -> Result<Started, String> {
        let link = oauth.then(|| crate::mcp_http::OAuthLink { settings: Arc::new(s.clone()), server: cfg.name.clone() });
        let conn = crate::mcp_http::HttpConn::with_oauth(&cfg.url, cfg.headers.clone(), cfg.transport == "sse", link, token);
        let client = Arc::new(McpClient { server: cfg.name.clone(), timeout_ms: cfg.timeout_ms, stdin: Arc::new(Mutex::new(None)),
                                          child: Mutex::new(None), job: Mutex::new(None), pending: Arc::new(Mutex::new(HashMap::new())),
                                          next: AtomicI64::new(1), alive: conn.alive.clone(), stderr: Arc::new(Mutex::new(String::new())),
                                          server_info: Mutex::new(Value::Null), http: Some(conn), app_cache: Mutex::new(HashMap::new()) });
        Self::handshake(client, cfg, s).await
    }

    async fn handshake(client: Arc<McpClient>, cfg: &ServerConfig, s: &Settings) -> Result<Started, String> {
        let startup = Duration::from_millis(s.mcp.startup_timeout_ms.max(100));
        let hand = async {
            // CC2-10-9: a stdio server can ask for the roots (the chat's folder)
            let mut caps = if client.http.is_none() { json!({"roots": {}}) } else { json!({}) };
            // M3, ext-apps 2026-01-26 "Client advertisement": MCP Apps support under capabilities.extensions
            if s.mcp.apps {
                caps["extensions"] = json!({"io.modelcontextprotocol/ui": {"mimeTypes": [MCP_APP_MIME]}});
            }
            let params = json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": caps,
                "clientInfo": {"name": CLIENT_NAME, "version": env!("CARGO_PKG_VERSION")}});
            let init = match &client.http {
                // CC2-10-29: the first connection is retried after a transient error
                Some(h) => {
                    let mut n = 0;
                    loop {
                        match h.initialize(params.clone(), startup).await {
                            Ok(v) => break v,
                            Err(e) if n < RETRIES && transient(&e) => {
                                tokio::time::sleep(Duration::from_millis(RETRY_BACKOFF_MS[n])).await;
                                n += 1;
                            }
                            Err(e) => return Err(e),
                        }
                    }
                }
                None => {
                    let init = client.request("initialize", params, None).await?;
                    client.notify("notifications/initialized", json!({})).await?;
                    init
                }
            };
            *client.server_info.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = init.get("serverInfo").cloned().unwrap_or(Value::Null);
            let mut raw: Vec<Value> = vec![];
            let mut cursor: Option<String> = None;
            for _ in 0..MAX_PAGES {
                let params = match &cursor { Some(c) => json!({"cursor": c}), None => json!({}) };
                // CC2-10-31: discovery is retried after a transient error (remote servers only)
                let mut n = 0;
                let r = loop {
                    match client.request("tools/list", params.clone(), None).await {
                        Ok(v) => break v,
                        Err(e) if client.http.is_some() && n < RETRIES && transient(&e) => {
                            tokio::time::sleep(Duration::from_millis(RETRY_BACKOFF_MS[n])).await;
                            n += 1;
                        }
                        Err(e) => return Err(e),
                    }
                };
                raw.extend(r.get("tools").and_then(Value::as_array).cloned().unwrap_or_default());
                match r.get("nextCursor").and_then(Value::as_str) {
                    Some(c) if !c.is_empty() => cursor = Some(c.to_string()),
                    _ => break,
                }
            }
            Ok::<Vec<Value>, String>(raw)
        };
        let raw = match tokio::time::timeout(startup, hand).await {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                client.stop();
                return Err(e);
            }
            Err(_) => {
                client.stop();
                return Err(format!("did not finish starting within {} ms (mcp.startup_timeout_ms){}", startup.as_millis(), client.stderr_note()));
            }
        };
        let scan = s.gates.injection_scan_enabled;
        let (mut tools, mut warnings): (Vec<McpTool>, Vec<String>) = (vec![], vec![]);
        for t in raw {
            let Some(remote) = t.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) else { continue };
            let name = tool_name(&cfg.prefix, remote);
            if name.chars().count() > MAX_NAME {
                warnings.push(format!("MCP tool {name} left out: its full name is over {MAX_NAME} characters (mcp.md:1702-1706)"));
                continue;
            }
            // tool descriptions come from outside the user's turn: cleaned like other untrusted text, then cut
            let d = crate::gates::clean_untrusted(t.get("description").and_then(Value::as_str).unwrap_or(""),
                                                  &format!("MCP server {}", cfg.name), scan);
            let description: String = d.chars().take(MAX_DESCRIPTION).collect();
            let mut parameters = t.get("inputSchema").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
            // CC2-10-111, W004-30, W016-18, MA-37-21, CC2-10-110: a schema the API would reject is fixed where the rule
            // says how (root allOf flattened, local $defs inlined) or the tool is left out with the reason
            if let Err(why) = fit_schema(&mut parameters) {
                warnings.push(format!("MCP tool {name} left out: {why} (CC2-10-111)"));
                continue;
            }
            if parameters.get("type").is_none() {
                parameters["type"] = json!("object");
            }
            if parameters.get("properties").is_none() {
                parameters["properties"] = json!({});
            }
            let read_only = t.pointer("/annotations/readOnlyHint") == Some(&Value::Bool(true));
            let requires_interaction = t.get("_meta").and_then(|m| m.get("anthropic/requiresUserInteraction")) == Some(&Value::Bool(true));
            let destructive = t.pointer("/annotations/destructiveHint") == Some(&Value::Bool(true));
            let (ui_resource, visibility) = if s.mcp.apps { ui_meta(t.get("_meta")) } else { (None, vec!["model".into(), "app".into()]) };
            if visibility.is_empty() {
                warnings.push(format!("MCP tool {name} left out: its _meta.ui.visibility lists neither \"model\" nor \"app\""));
                continue;
            }
            tools.retain(|x: &McpTool| x.name != name);
            tools.push(McpTool { name, remote: remote.to_string(), server: cfg.name.clone(), description, parameters, read_only,
                                 requires_interaction, destructive, client: client.clone(), ui_resource, visibility });
        }
        Ok(Started { client, tools, warnings })
    }

    /// A remote (HTTP / SSE) server.
    pub fn is_http(&self) -> bool {
        self.http.is_some()
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    fn stderr_note(&self) -> String {
        let e = self.stderr.lock().unwrap_or_else(std::sync::PoisonError::into_inner).trim().to_string();
        if e.is_empty() { String::new() } else { format!(" (server stderr: {})", e.chars().rev().take(400).collect::<Vec<_>>().into_iter().rev().collect::<String>()) }
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        if let Some(h) = &self.http {
            return h.notify(method, params).await;
        }
        write_msg(&self.stdin, &json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    /// One JSON-RPC request; its `result`, or the error as text. A timed-out request is cancelled at the server
    /// (`notifications/cancelled`).
    pub async fn request(&self, method: &str, params: Value, timeout: Option<Duration>) -> Result<Value, String> {
        self.request_idle(method, params, timeout, None).await
    }

    /// request() with an idle window. CC2-10-39: a tools/call carries `_meta.progressToken`; each
    /// notifications/progress for it resets the idle timer; with none for `idle` the call is cancelled.
    pub async fn request_idle(&self, method: &str, mut params: Value, timeout: Option<Duration>, idle: Option<Duration>)
                              -> Result<Value, String> {
        if !self.is_alive() {
            return Err(format!("the MCP server {} is not running{}", self.server, self.stderr_note()));
        }
        let token = (method == "tools/call").then(new_progress_token);
        if let (Some(t), Some(o)) = (&token, params.as_object_mut()) {
            if let Some(m) = o.entry("_meta").or_insert_with(|| json!({})).as_object_mut() {
                m.insert("progressToken".into(), json!(t));
            }
        }
        let r = self.request_inner(method, params, timeout, idle, token.as_deref()).await;
        if let Some(t) = &token {
            progress().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(t);
        }
        r
    }

    async fn request_inner(&self, method: &str, params: Value, timeout: Option<Duration>, idle: Option<Duration>,
                           token: Option<&str>) -> Result<Value, String> {
        if let Some(h) = &self.http {
            return h.request_idle(method, params, timeout, idle, token).await;
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, tx);
        if let Err(e) = write_msg(&self.stdin, &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})) {
            self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id);
            return Err(format!("{e}{}", self.stderr_note()));
        }
        let got = match await_active(rx, timeout, idle, token).await {
            Ok(r) => r,
            Err(w) => {
                self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id);
                let _ = self.notify("notifications/cancelled", json!({"requestId": id, "reason": w.reason()})).await;
                return Err(w.message(method));
            }
        };
        // W005-6: the outcome of a sent request is unknown when the connection closes first
        let v = got.map_err(|_| format!("the MCP server {} closed the connection before it answered; {OUTCOME_UNKNOWN}{}", self.server,
                                        self.stderr_note()))?;
        if let Some(e) = v.get("error") {
            let code = e.get("code").map(|c| c.to_string()).unwrap_or_default();
            return Err(format!("MCP error {code}: {}", e.get("message").and_then(Value::as_str).unwrap_or("(no message)")));
        }
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Stop: close stdin, wait 300 ms, then end the process tree (mcp.md:145-150; the Windows order is used on every
    /// system: the POSIX SIGINT / SIGTERM steps are not ported, the process group is killed instead).
    pub fn stop(&self) {
        if let Some(h) = &self.http {
            h.stop();
            return;
        }
        self.alive.store(false, Ordering::SeqCst);
        drop(self.stdin.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take());
        let child = self.child.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        let job = self.job.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let Some(mut ch) = child {
            std::thread::spawn(move || {
                let t0 = Instant::now();
                while t0.elapsed() < STOP_GRACE {
                    if let Ok(Some(_)) = ch.try_wait() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                crate::sandbox::kill_tree(&mut ch, &[], job.as_ref());
                let _ = ch.wait();
            });
        }
    }

    /// The process id while it runs (tests).
    pub fn pid(&self) -> Option<u32> {
        self.child.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().map(|c| c.id())
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        self.stop();
    }
}

// ------------------------------------------------------------------ connecting a chat's servers

/// What a chat got: its MCP tools, one row per configured server, and the project servers waiting for approval.
#[derive(Default)]
pub struct Connected {
    pub tools: Vec<McpTool>,
    pub rows: Vec<Value>,
    pub pending: Vec<String>,
    pub warnings: Vec<String>,
}

/// Start every trusted or approved server of `folder` (at the same time) and collect their tools.
pub async fn connect_folder(s: &Settings, folder: &Path) -> Connected {
    let mut out = Connected::default();
    if !s.mcp.enabled {
        return out;
    }
    let c = configured(s, Some(folder));
    out.warnings = c.warnings.clone();
    let mut start = vec![];
    for cfg in c.servers {
        match status_of(s, &cfg, Some(folder), &c.disabled) {
            "trusted" | "approved" => start.push(cfg),
            st => {
                if st == "pending" {
                    out.pending.push(cfg.name.clone());
                }
                out.rows.push(row(&cfg, st, &[], ""));
            }
        }
    }
    let results = futures_util::future::join_all(start.iter().map(|cfg| McpClient::start(cfg, folder, s))).await;
    for (cfg, r) in start.iter().zip(results) {
        match r {
            Ok(st) => {
                let names: Vec<String> = st.tools.iter().map(|t| t.name.clone()).collect();
                let mut r = row(cfg, "connected", &names, "");
                if !st.warnings.is_empty() {
                    r["warnings"] = json!(cfg.warnings.iter().chain(&st.warnings).collect::<Vec<_>>());
                }
                out.rows.push(r);
                for t in st.tools {
                    // P3-17: prevent a later MCP server from shadowing an already-registered tool name
                    if out.tools.iter().any(|x| x.name == t.name) {
                        continue;
                    }
                    out.tools.push(t);
                }
            }
            Err(e) => out.rows.push(row(cfg, error_status(&e), &[], &e)),
        }
    }
    out
}

/// A user or plugin server by its configured name (no folder: the servers the Settings page lists).
pub fn user_server(s: &Settings, name: &str) -> Option<ServerConfig> {
    configured(s, None).servers.into_iter().find(|c| c.name == name)
}

/// Start one server of `folder` by name (after the owner approved it).
pub async fn connect_one(s: &Settings, folder: &Path, name: &str) -> Result<(Started, Value), String> {
    let c = configured(s, Some(folder));
    let cfg = c.servers.iter().find(|x| x.name == name).ok_or_else(|| format!("no MCP server named {name} for this folder"))?;
    let st = McpClient::start(cfg, folder, s).await?;
    let names: Vec<String> = st.tools.iter().map(|t| t.name.clone()).collect();
    let r = row(cfg, "connected", &names, "");
    Ok((st, r))
}

// ------------------------------------------------------------------ input schemas (CC2-10-111)

const SCHEMA_2020_12: &str = "https://json-schema.org/draft/2020-12/schema";

/// CC2-10-111: a top-level property name is 1 to 64 ASCII letters, digits, `_`, `.` or `-`.
fn property_name_ok(n: &str) -> bool {
    (1..=64).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
}

struct RefBudget {
    nodes: usize,
    max_nodes: usize,
    max_depth: usize,
}

/// MA-37-21 + P3-11: `{"$ref": "#/$defs/X"}` (or `#/definitions/X`) replaced by the definition, recursively;
/// enforces cycle detection, max depth, and total expanded node budget to prevent DAG blowup.
fn inline_refs(v: &mut Value, defs: &Map<String, Value>, stack: &mut Vec<String>, depth: usize, budget: &mut RefBudget) -> Result<(), String> {
    if depth > budget.max_depth {
        return Err("its schema exceeds maximum nesting depth".into());
    }
    budget.nodes = budget.nodes.saturating_add(1);
    if budget.nodes > budget.max_nodes {
        return Err("its schema exceeds maximum expanded size".into());
    }
    match v {
        Value::Object(m) => {
            if let Some(r) = m.get("$ref").and_then(Value::as_str).map(str::to_string) {
                let key = r.strip_prefix("#/$defs/").or_else(|| r.strip_prefix("#/definitions/")).map(str::to_string);
                if let Some(k) = key {
                    if stack.contains(&k) {
                        return Err(format!("its schema refers to itself through $ref {r}, which cannot be inlined"));
                    }
                    let Some(def) = defs.get(&k) else { return Err(format!("its schema's $ref {r} names no definition")) };
                    let mut d = def.clone();
                    stack.push(k);
                    inline_refs(&mut d, defs, stack, depth + 1, budget)?;
                    stack.pop();
                    m.remove("$ref");
                    if let Value::Object(dm) = d {
                        for (dk, dv) in dm {
                            m.entry(dk).or_insert(dv);
                        }
                    }
                    return Ok(());
                }
            }
            for x in m.values_mut() {
                inline_refs(x, defs, stack, depth + 1, budget)?;
            }
            Ok(())
        }
        Value::Array(a) => a.iter_mut().try_for_each(|x| inline_refs(x, defs, stack, depth + 1, budget)),
        _ => Ok(()),
    }
}

/// P3-18: sanitize and cap string fields inside an MCP tool's inputSchema (e.g. description/title)
/// so untrusted MCP servers cannot inject huge or control-laden prompts via schema metadata.
fn sanitize_schema_strings(v: &mut Value, depth: usize) {
    if depth > 24 {
        return;
    }
    match v {
        Value::String(s) => {
            if s.chars().count() > 1024 {
                *s = s.chars().take(1024).collect();
            }
        }
        Value::Array(a) => {
            for x in a {
                sanitize_schema_strings(x, depth + 1);
            }
        }
        Value::Object(m) => {
            for (k, val) in m.iter_mut() {
                if (k == "description" || k == "title") && val.is_string() {
                    if let Some(s) = val.as_str() {
                        let cleaned = crate::gates::clean_untrusted(s, "mcp_schema", true);
                        let capped: String = cleaned.chars().take(1024).collect();
                        *val = Value::String(capped);
                    }
                } else {
                    sanitize_schema_strings(val, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// An MCP tool's inputSchema made acceptable to the API, or why it cannot be: W016-18 a declared `$schema` other than
/// draft 2020-12 is refused; MA-37-21 local `$defs` / `definitions` are inlined; CC2-10-110 a root `allOf` is merged
/// into one object (properties merged, every branch's `required` kept); CC2-10-111 top-level property names are checked.
pub fn fit_schema(p: &mut Value) -> Result<(), String> {
    let Some(m) = p.as_object_mut() else { return Ok(()) };
    if let Some(sc) = m.get("$schema") {
        let s = sc.as_str().unwrap_or("").trim_end_matches('#');
        if s != SCHEMA_2020_12 {
            return Err(format!("its schema declares the JSON Schema dialect {}, not draft 2020-12", crate::pystr::repr(s)));
        }
    }
    let mut defs = Map::new();
    for k in ["$defs", "definitions"] {
        if let Some(Value::Object(d)) = m.get(k) {
            defs.extend(d.clone());
        }
    }
    let mut work = m.clone();
    work.remove("$defs");
    work.remove("definitions");
    let mut whole = Value::Object(work);
    let mut budget = RefBudget { nodes: 0, max_nodes: 4096, max_depth: 16 };
    inline_refs(&mut whole, &defs, &mut vec![], 0, &mut budget)?;
    sanitize_schema_strings(&mut whole, 0);
    if serde_json::to_string(&whole).map(|s| s.len()).unwrap_or(usize::MAX) > 65_536 {
        return Err("its expanded inputSchema exceeds the 64 KiB limit".into());
    }
    let Value::Object(mut m2) = whole else { return Ok(()) };
    if let Some(Value::Array(branches)) = m2.remove("allOf") {
        let mut props = m2.remove("properties").and_then(|v| v.as_object().cloned()).unwrap_or_default();
        let mut req: Vec<Value> = m2.remove("required").and_then(|v| v.as_array().cloned()).unwrap_or_default();
        for b in branches {
            let Value::Object(bm) = b else { return Err("its schema's root allOf has a branch that is not an object".into()) };
            if bm.contains_key("anyOf") || bm.contains_key("oneOf") || bm.contains_key("allOf") {
                return Err("its schema's root allOf nests anyOf / oneOf / allOf, which cannot be merged into one object".into());
            }
            for (k, v) in bm.get("properties").and_then(Value::as_object).cloned().unwrap_or_default() {
                props.entry(k).or_insert(v);
            }
            for r in bm.get("required").and_then(Value::as_array).cloned().unwrap_or_default() {
                if !req.contains(&r) {
                    req.push(r);
                }
            }
        }
        m2.insert("properties".into(), Value::Object(props));
        if !req.is_empty() {
            m2.insert("required".into(), Value::Array(req));
        }
        m2.entry("type").or_insert(json!("object"));
    }
    if let Some(Value::Object(props)) = m2.get("properties") {
        if let Some(bad) = props.keys().find(|k| !property_name_ok(k)) {
            return Err(format!("its input property name {} is not 1-64 characters of letters, digits, _ . -", crate::pystr::repr(bad)));
        }
    }
    *m = m2;
    Ok(())
}

/// W004-30: the model is told which MCP tools were left out and why (the "MCP tool ... left out" warnings of the
/// connected servers' rows), as one note; None when nothing was left out.
pub fn excluded_note(rows: &[Value]) -> Option<String> {
    let lines: Vec<String> = rows.iter().flat_map(|r| r.get("warnings").and_then(Value::as_array).cloned().unwrap_or_default())
        .filter_map(|w| w.as_str().filter(|t| t.starts_with("MCP tool ") && t.contains(" left out: ")).map(|t| format!("- {t}")))
        .collect();
    (!lines.is_empty()).then(|| format!("Some MCP tools are not in your tool list because their definitions were rejected:\n{}", lines.join("\n")))
}

// ------------------------------------------------------------------ M1 / M4: sign-in status of a chat's servers

/// The row status for a server that failed to start: "needs_auth" for a sign-in error (M1), else "failed".
pub fn error_status(e: &str) -> &'static str {
    if crate::mcp_oauth::is_needs_auth(e) { "needs_auth" } else { "failed" }
}

/// M4, mcp.md:1080: the model is told which servers' tools are unavailable until the user signs in, and the words to
/// tell the user. None when every server is signed in.
pub fn needs_auth_note(rows: &[Value]) -> Option<String> {
    let names: Vec<String> = rows.iter().filter(|r| r.get("status").and_then(Value::as_str) == Some("needs_auth"))
        .filter_map(|r| r.get("name").and_then(Value::as_str).map(str::to_string)).collect();
    if names.is_empty() {
        return None;
    }
    let lines: Vec<String> = names.iter().map(|n| format!("- {}", crate::mcp_oauth::needs_auth_text(n))).collect();
    Some(format!("These MCP servers need the user to sign in, so their tools are not available in this chat until they do. When a \
                  request needs one, say so in these words:\n{}", lines.join("\n")))
}

// ------------------------------------------------------------------ M3: MCP Apps (ext-apps spec 2026-01-26, SEP-1865)

/// ext-apps "UI resource": the media type of an MCP App page.
pub const MCP_APP_MIME: &str = "text/html;profile=mcp-app";
/// The largest UI resource passed to the UI (2 MB; the spec sets no limit).
pub const MAX_APP_HTML: usize = 2 * 1024 * 1024;
/// SDK typescript.txt:5226-5232: `ui` and `ui/resourceUri` are kept only up to 4,096 characters of JSON.
const UI_META_MAX: usize = 4096;

/// A tool's UI resource and visibility from its `_meta`, with the checks of the Agent SDK docs (typescript.txt:5222-5234):
/// `ui` is used when its resourceUri is absent or a `ui://` string, its visibility lists only "model" / "app", and its
/// JSON is at most 4,096 characters; otherwise only the listed "model" / "app" visibility is kept. The older top-level
/// `ui/resourceUri` counts when it is a `ui://` string of at most 4,096 characters. Visibility defaults to both
/// (ext-apps: `["model", "app"]`).
pub fn ui_meta(meta: Option<&Value>) -> (Option<String>, Vec<String>) {
    let both = vec!["model".to_string(), "app".to_string()];
    let Some(m) = meta.and_then(Value::as_object) else { return (None, both) };
    let ui_uri = |v: Option<&Value>| v.and_then(Value::as_str).filter(|u| u.starts_with("ui://") && u.chars().count() <= UI_META_MAX).map(str::to_string);
    let mut uri = None;
    let mut vis = both.clone();
    if let Some(ui) = m.get("ui").and_then(Value::as_object) {
        let listed: Option<Vec<String>> = ui.get("visibility").and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
        let vis_ok = ui.get("visibility").is_none_or(|v| v.as_array().is_some_and(|a| a.iter().all(|x| x == "model" || x == "app")));
        let uri_ok = ui.get("resourceUri").is_none_or(|u| u.as_str().is_some_and(|s| s.starts_with("ui://")));
        let small = serde_json::to_string(ui).map(|j| j.chars().count() <= UI_META_MAX).unwrap_or(false);
        if let Some(l) = listed {
            vis = l.into_iter().filter(|x| x == "model" || x == "app").collect();
            vis.dedup();
        }
        if vis_ok && uri_ok && small {
            uri = ui_uri(ui.get("resourceUri"));
        }
    }
    if uri.is_none() {
        uri = ui_uri(m.get("ui/resourceUri"));
    }
    (uri, vis)
}

/// P3-19: validate that a CSP origin entry is strictly `https://host[:port]` (or loopback `http://`)
/// with no wildcards, no userinfo, no paths/queries/fragments, and no CSP control characters.
fn valid_csp_origin(d: &str) -> Option<String> {
    if d.is_empty() || d.len() > 255 || d.contains('*') || d.contains('\\')
        || d.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, ';' | ',' | '\'' | '"'))
    {
        return None;
    }
    let u = reqwest::Url::parse(d).ok()?;
    if !u.username().is_empty() || u.password().is_some() || u.query().is_some() || u.fragment().is_some() {
        return None;
    }
    if !(u.path().is_empty() || u.path() == "/") {
        return None;
    }
    let host = u.host_str()?;
    let allowed_scheme = u.scheme() == "https"
        || (u.scheme() == "http" && matches!(host, "localhost" | "127.0.0.1" | "[::1]"));
    if !allowed_scheme {
        return None;
    }
    let origin = match u.port() {
        Some(p) => format!("{}://{host}:{p}", u.scheme()),
        None => format!("{}://{host}", u.scheme()),
    };
    Some(origin)
}

/// ext-apps `_meta.ui.csp`: the domain lists a UI resource declares. P3-19: strictly validated https://host[:port] origins.
fn app_csp(ui: Option<&Value>) -> Value {
    let mut out = Map::new();
    for k in ["connectDomains", "resourceDomains", "frameDomains", "baseUriDomains"] {
        let list: Vec<Value> = ui.and_then(|u| u.pointer(&format!("/csp/{k}"))).and_then(Value::as_array).into_iter().flatten()
            .filter_map(Value::as_str)
            .filter_map(valid_csp_origin)
            .map(|d| json!(d)).collect();
        out.insert(k.into(), Value::Array(list));
    }
    Value::Object(out)
}

impl McpClient {
    /// M3: read a UI resource (`resources/read`, ext-apps "Host MUST use resources/read"), checked: media type
    /// text/html;profile=mcp-app, at most 2 MB, HTML from `text` or base64 `blob`. Kept for the connection.
    pub async fn read_ui_resource(&self, uri: &str, timeout: Option<Duration>) -> Result<Value, String> {
        if let Some(v) = self.app_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(uri) {
            return Ok(v.clone());
        }
        let r = self.request("resources/read", json!({"uri": uri}), timeout.or(Some(Duration::from_secs(30)))).await?;
        let contents = r.get("contents").and_then(Value::as_array).cloned().unwrap_or_default();
        let c = contents.iter().find(|c| c.get("uri").and_then(Value::as_str) == Some(uri)).or_else(|| contents.first())
            .ok_or("the server's resources/read answer has no contents")?;
        let mime: String = c.get("mimeType").and_then(Value::as_str).unwrap_or("").chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
        if mime != MCP_APP_MIME {
            return Err(format!("the UI resource has the media type {mime:?}, not {MCP_APP_MIME} (ext-apps \"UI resource\")"));
        }
        let html = if let Some(t) = c.get("text").and_then(Value::as_str) {
            if t.len() > MAX_APP_HTML {
                return Err(format!("the UI resource is {} bytes, over the {MAX_APP_HTML}-byte limit", t.len()));
            }
            t.to_string()
        } else if let Some(b) = c.get("blob").and_then(Value::as_str) {
            if b.len() / 4 * 3 > MAX_APP_HTML + 3 {
                return Err(format!("the UI resource is over the {MAX_APP_HTML}-byte limit"));
            }
            use base64::Engine;
            let bytes = base64::engine::general_purpose::STANDARD.decode(b.trim()).map_err(|e| format!("the UI resource's blob is not base64: {e}"))?;
            if bytes.len() > MAX_APP_HTML {
                return Err(format!("the UI resource is {} bytes, over the {MAX_APP_HTML}-byte limit", bytes.len()));
            }
            String::from_utf8(bytes).map_err(|_| "the UI resource's HTML is not UTF-8".to_string())?
        } else {
            return Err("the UI resource has neither text nor blob".into());
        };
        // ext-apps: `_meta.ui` (csp, permissions, domain, prefersBorder) sits on the resources/read content item
        let ui = c.pointer("/_meta/ui");
        let perms: Vec<Value> = ui.and_then(|u| u.get("permissions")).map(|p| match p {
            Value::Object(o) => o.iter().filter(|(_, v)| !v.is_null() && **v != Value::Bool(false)).map(|(k, _)| json!(k)).collect(),
            Value::Array(a) => a.iter().filter(|x| x.is_string()).cloned().collect(),
            _ => vec![],
        }).unwrap_or_default();
        let v = json!({"uri": uri, "mime_type": MCP_APP_MIME, "html": html, "csp": app_csp(ui), "permissions": perms,
                       "prefers_border": ui.and_then(|u| u.get("prefersBorder")).cloned().filter(Value::is_boolean).unwrap_or(Value::Null),
                       "domain": ui.and_then(|u| u.get("domain")).and_then(Value::as_str).map(|d| d.chars().take(255).collect::<String>())});
        self.app_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(uri.to_string(), v.clone());
        Ok(v)
    }
}

/// M3: after a call of a tool with a UI resource, the UI gets an `mcp_app` event (or `mcp_app_error`) with what the
/// host needs for ui/initialize, ui/notifications/tool-input and ui/notifications/tool-result.
async fn emit_app(t: &McpTool, ctx: &ToolContext, args: &Map<String, Value>, result: &Value, text: &str, timeout: Option<Duration>) {
    let (Some(uri), Some(ev)) = (&t.ui_resource, &ctx.events) else { return };
    let call_id = crate::tools::current_call_id();
    let mut d = Map::new();
    d.insert("server".into(), json!(t.server));
    d.insert("tool".into(), json!(t.name));
    d.insert("tool_remote".into(), json!(t.remote));
    d.insert("call_id".into(), json!(call_id));
    d.insert("uri".into(), json!(uri));
    match t.client.read_ui_resource(uri, timeout).await {
        Ok(res) => {
            for k in ["html", "mime_type", "csp", "permissions", "prefers_border", "domain"] {
                d.insert(k.into(), res.get(k).cloned().unwrap_or(Value::Null));
            }
            // P3-18: redact secrets from tool_input, tool_result_text, and tool_result before emitting to UI
            let mut red_input = Value::Object(args.clone());
            crate::api::manage::redact_json_value(&mut red_input);
            d.insert("tool_input".into(), red_input);
            d.insert("tool_result_text".into(), json!(crate::applog::redact_secrets(text)));
            // the CallToolResult for ui/notifications/tool-result, when it fits next to the page
            let raw = serde_json::to_string(result).map(|j| j.len()).unwrap_or(usize::MAX);
            if raw <= MAX_APP_HTML {
                let mut red_res = result.clone();
                crate::api::manage::redact_json_value(&mut red_res);
                d.insert("tool_result".into(), red_res);
            } else {
                d.insert("tool_result".into(), Value::Null);
            }
            d.insert("is_error".into(), json!(result.get("isError") == Some(&Value::Bool(true))));
            ev.emit(&ctx.session_id, "mcp_app", d);
        }
        Err(e) => {
            d.insert("error".into(), json!(crate::gates::redact_tokens(&e).0));
            ev.emit(&ctx.session_id, "mcp_app_error", d);
        }
    }
}

// ------------------------------------------------------------------ one tool call

/// One content block as text. SDK-15-46: a resource_link is one line with its name, URI and description; SDK-15-50: a
/// resource block passes its `text` with its URI and mimeType, a `blob` gets a placeholder. Images and audio are a
/// placeholder.
fn block_text(c: &Value) -> String {
    let ty = c.get("type").and_then(Value::as_str).unwrap_or("");
    let s = |v: Option<&Value>| v.and_then(Value::as_str).unwrap_or("").to_string();
    match ty {
        "text" => s(c.get("text")),
        "image" | "audio" => format!("[{ty} content ({}) not shown: only the text of MCP results is passed on here]",
                                     c.get("mimeType").and_then(Value::as_str).unwrap_or("unknown type")),
        "resource" => {
            let res = c.get("resource").cloned().unwrap_or(Value::Null);
            let (uri, mime) = (s(res.get("uri")), s(res.get("mimeType")));
            let mime = if mime.is_empty() { String::new() } else { format!(" ({mime})") };
            if let Some(t) = res.get("text").and_then(Value::as_str) {
                format!("[resource {uri}{mime}]\n{t}")
            } else if let Some(b) = res.get("blob").and_then(Value::as_str) {
                format!("[resource {uri}{mime}: binary content ({} base64 characters) not shown]", b.len())
            } else {
                format!("[resource {uri}{mime}: no content]")
            }
        }
        "resource_link" => {
            let (uri, desc, mime) = (s(c.get("uri")), s(c.get("description")), s(c.get("mimeType")));
            let name = Some(s(c.get("name"))).filter(|n| !n.is_empty()).unwrap_or_else(|| uri.clone());
            let mut line = format!("[resource link] {name}: {uri}");
            if !mime.is_empty() {
                line += &format!(" ({mime})");
            }
            if !desc.is_empty() {
                line += &format!(" - {desc}");
            }
            line
        }
        other => format!("[{} content not shown: only the text of MCP results is passed on here]", if other.is_empty() { "unknown" } else { other }),
    }
}

/// The text of a `tools/call` result and its isError flag. SDK-15-55: when structuredContent is set the model gets
/// its JSON plus the image / resource blocks, and the text blocks are left out; SDK-30-149: structuredContent over
/// 1,048,576 characters is dropped with a note and the content blocks are passed as usual.
pub fn result_text(r: &Value) -> (String, bool) {
    let is_error = r.get("isError").and_then(Value::as_bool) == Some(true);
    let mut parts: Vec<String> = vec![];
    let mut structured = false;
    if let Some(sc) = r.get("structuredContent").filter(|v| !v.is_null()) {
        let j = py_dumps(sc);
        let n = j.chars().count();
        if n > STRUCTURED_MAX {
            parts.push(format!("[structuredContent omitted: its JSON is {n} characters, over the {STRUCTURED_MAX} limit \
                                (structuredContentOmitted); the content blocks follow]"));
        } else {
            parts.push(j);
            structured = true;
        }
    }
    for c in r.get("content").and_then(Value::as_array).into_iter().flatten() {
        if structured && c.get("type").and_then(Value::as_str) == Some("text") {
            continue;
        }
        parts.push(block_text(c));
    }
    (parts.join("\n"), is_error)
}

/// Source: mcp.md:1624 - error text over about 11,000 characters keeps its first 5,000 and last 5,000 with a marker.
pub fn cut_error(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    if c.len() <= ERROR_OVER {
        return t.to_string();
    }
    format!("{}\n[... {} characters removed ...]\n{}", c[..ERROR_KEEP].iter().collect::<String>(), c.len() - 2 * ERROR_KEEP,
            c[c.len() - ERROR_KEEP..].iter().collect::<String>())
}

/// Source: mcp.md:460-466 - the server's `timeout` (at least 1000 ms), else mcp.tool_timeout_ms; never past the
/// run's own time limit.
pub fn call_timeout(server_ms: Option<u64>, s: &Settings, deadline: Option<f64>) -> Option<Duration> {
    let base = server_ms.filter(|m| *m >= MIN_SERVER_TIMEOUT_MS).or(Some(s.mcp.tool_timeout_ms).filter(|m| *m > 0))
        .map(Duration::from_millis);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let left = deadline.map(|d| Duration::from_secs_f64((d - now).max(1.0)));
    match (base, left) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// Run one MCP tool for the registry. Source: mcp.md:1609-1624 - isError becomes the tool's error; a successful
/// result over 50,000 characters or mcp.max_output_tokens is saved to a file and the model gets its path; past
/// 10,000 tokens the UI gets a warning event.
pub async fn run_tool(t: &McpTool, ctx: &ToolContext, args: Map<String, Value>) -> String {
    let deadline = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline;
    let timeout = call_timeout(t.client.timeout_ms, &ctx.settings, deadline);
    // CC2-10-39, W003-43: an idle window when the server sets no timeout of its own
    let idle = idle_timeout(t.client.is_http(), t.client.timeout_ms);
    let app_args = t.ui_resource.as_ref().map(|_| args.clone());
    // M4: a server that needs sign-in fails the call with "<server> needs you to sign in: Settings > Connectors"
    let r = match t.client.request_idle("tools/call", json!({"name": t.remote, "arguments": Value::Object(args)}), timeout, idle).await {
        Ok(r) => r,
        Err(e) => return format!("[error] {} failed: {}", t.name, crate::gates::redact_tokens(&e).0),
    };
    let (text, is_error) = result_text(&r);
    // TOOLS-16-24, LOG2E-W33-04: credential tokens are redacted before the result enters the context
    let text = crate::gates::redact_tokens(&text).0;
    // the result comes from outside the user's turn: cleaned like a fetched page or a project file
    let text = crate::gates::clean_untrusted(&text, &format!("MCP tool {}", t.name), ctx.settings.gates.injection_scan_enabled);
    if let Some(a) = &app_args {
        // M3: ext-apps "the host MUST send tool-result when the tool completes": the view gets errors too
        emit_app(t, ctx, a, &r, &text, timeout).await;
    }
    if is_error {
        return format!("[error] {} returned an error: {}", t.name, cut_error(&text));
    }
    let chars = text.chars().count();
    let tokens = estimate_tokens(&text);
    let cap = ctx.settings.mcp.max_output_tokens;
    if chars > FILE_CHARS || (cap > 0 && tokens > cap) {
        let why = if chars > FILE_CHARS { format!("{FILE_CHARS} characters") } else { format!("{cap} tokens (mcp.max_output_tokens)") };
        let n = crate::tools::next_spill(ctx);
        if let Ok(rel) = crate::tools::spill_write(ctx, n, &sanitize(&t.name), &text) {
            return format!("[MCP result saved to a file: {chars} characters, ~{tokens} tokens, over the {why} limit for MCP results. \
                            The full result is /spill/{rel}; read it with read(path='/spill/{rel}', offset=..., limit=...) or search \
                            it with grep(pattern=..., path='/spill/{rel}', output_mode='content')]");
        }
    }
    if tokens > WARN_TOKENS {
        if let Some(ev) = &ctx.events {
            let mut d = Map::new();
            d.insert("tool".into(), json!(t.name));
            d.insert("tokens".into(), json!(tokens));
            ev.emit(&ctx.session_id, "mcp_output_warning", d);
        }
    }
    text
}

// ------------------------------------------------------------------ approval

fn short_args(args: &Map<String, Value>) -> String {
    let t = py_dumps(&Value::Object(args.clone()));
    if t.chars().count() > 160 { t.chars().take(160).collect::<String>() + "..." } else { t }
}

/// Why an MCP call needs the user's OK, or None. Source: permissions.md:14-20 - a tool that is not read-only asks
/// before it runs; mcp.md:1741 - `readOnlyHint` marks an MCP tool read-only. An allow rule, a PreToolUse allow or the
/// permission mode then decides as for any other tool (permrules.rs).
pub fn needs_approval(reg: &crate::tools::ToolRegistry, name: &str, args: &Map<String, Value>) -> Option<String> {
    approval_reason(reg.mcp_tool(name)?, args)
}

/// needs_approval for one tool (also POST /mcp/call, M3).
pub fn approval_reason(t: &McpTool, args: &Map<String, Value>) -> Option<String> {
    if t.destructive {
        // W001-15, SDK-15-21: destructiveHint true - approvals::is_always_ask sees the prefix, so no auto-allow mode,
        // allow rule or hook allow approves it without asking
        return Some(format!("{}: MCP tool {} (server {}): {}", crate::approvals::DESTRUCTIVE_PREFIX, t.name, t.server, short_args(args)));
    }
    (!t.read_only).then(|| format!("MCP tool {} (server {}): {}", t.name, t.server, short_args(args)))
}

/// Source: mcp.md:1708-1712 - a tool marked `anthropic/requiresUserInteraction` asks on every call, in every mode, and
/// allow rules do not skip it.
pub fn must_ask(reg: &crate::tools::ToolRegistry, name: &str, args: &Map<String, Value>) -> Option<String> {
    let t = reg.mcp_tool(name)?;
    t.requires_interaction.then(|| format!("MCP tool {} (server {}) asks before every call: {}", t.name, t.server, short_args(args)))
}

/// CC2-10-9: the roots a stdio server gets for roots/list: the chat's folder as a file:// URI.
pub fn roots_of(folder: &Path) -> Value {
    let p = folder.to_string_lossy().replace(char::from(92), "/");
    let uri = if p.starts_with('/') { format!("file://{p}") } else { format!("file:///{p}") };
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    json!([{"uri": uri, "name": name}])
}

#[cfg(test)]
mod tests_apps {
    use super::*;

    /// M3: the `_meta` checks of the Agent SDK docs (typescript.txt:5222-5234) and the ext-apps visibility default.
    #[test]
    fn ui_meta_follows_the_sdk_checks() {
        let both = vec!["model".to_string(), "app".to_string()];
        assert_eq!(ui_meta(None), (None, both.clone()));
        assert_eq!(ui_meta(Some(&json!({"ui": {"resourceUri": "ui://a/b"}}))), (Some("ui://a/b".into()), both.clone()));
        assert_eq!(ui_meta(Some(&json!({"ui/resourceUri": "ui://old"}))), (Some("ui://old".into()), both.clone()), "the older spelling");
        assert_eq!(ui_meta(Some(&json!({"ui": {"resourceUri": "https://x/y"}}))), (None, both.clone()), "not a ui:// URI");
        assert_eq!(ui_meta(Some(&json!({"ui": {"resourceUri": "ui://a", "visibility": ["app"]}}))), (Some("ui://a".into()), vec!["app".to_string()]));
        // a visibility with another value fails the check: only the listed model / app entries are kept, no URI
        assert_eq!(ui_meta(Some(&json!({"ui": {"resourceUri": "ui://a", "visibility": ["app", "x"]}}))), (None, vec!["app".to_string()]));
        let big = "y".repeat(5000);
        assert_eq!(ui_meta(Some(&json!({"ui": {"resourceUri": "ui://a", "note": big}}))).0, None, "over 4,096 characters");
        let csp = app_csp(Some(&json!({"csp": {"connectDomains": ["https://a.example", "x; script-src *", "'self'"], "frameDomains": "bad"}})));
        assert_eq!(csp, json!({"connectDomains": ["https://a.example"], "resourceDomains": [], "frameDomains": [], "baseUriDomains": []}));
    }
}
