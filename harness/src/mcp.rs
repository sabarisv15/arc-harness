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
//! Skipped in v1, on purpose: http / sse / ws transports (and their url / headers expansion), OAuth, resources,
//! prompts, list_changed notifications, elicitation, sampling, roots/list (every request from a server is answered
//! "method not found", except ping), MCP tasks, MCP skills, server instructions in the prompt, tool-search deferral
//! (every MCP tool loads upfront, so the 4,096-character description cap applies), `anthropic/maxResultSizeChars`,
//! the 30-minute idle timeout, image / audio / resource results (text content only; the rest becomes a placeholder
//! line), the MCP_* environment variables (they are config keys: config.rs McpConfig).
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

/// One `mcpServers` entry. Source: mcp.md:113-121 - a stdio server is `command` + `args` + `env` (`type: "stdio"`,
/// or no type with a command); other transports are refused here (v1 is local stdio only).
pub fn parse_entry(name: &str, v: &Value, scope: Scope, prefix: &str, look: &dyn Fn(&str) -> Option<String>)
                   -> Result<ServerConfig, String> {
    let o = v.as_object().ok_or_else(|| format!("MCP server {name}: the entry must be an object"))?;
    let ty = o.get("type").and_then(Value::as_str).unwrap_or("");
    let cmd = o.get("command").and_then(Value::as_str).unwrap_or("");
    if !(ty == "stdio" || (ty.is_empty() && !cmd.is_empty())) {
        let t = if !ty.is_empty() { ty } else if o.contains_key("url") { "http" } else { "(none)" };
        return Err(format!("MCP server {name}: transport {t} is not supported here (local stdio servers only)"));
    }
    if cmd.trim().is_empty() {
        return Err(format!("MCP server {name}: `command` is missing"));
    }
    let mut missing = vec![];
    let command = expand(cmd, look, &mut missing);
    let args = match o.get("args") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) => {
            let mut out = vec![];
            for x in a {
                let s = x.as_str().ok_or_else(|| format!("MCP server {name}: every `args` entry must be a string"))?;
                out.push(expand(s, look, &mut missing));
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
                env.insert(k.clone(), expand(&s, look, &mut missing));
            }
        }
        Some(_) => return Err(format!("MCP server {name}: `env` must be an object")),
    }
    let timeout_ms = o.get("timeout").and_then(|t| t.as_u64().or_else(|| t.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)));
    let warnings = missing.iter().map(|m| format!("MCP server {name}: ${{{m}}} is not set and has no default; the text was left \
                                                   as written (mcp.md:964-966)")).collect();
    Ok(ServerConfig { name: name.into(), prefix: prefix.into(), scope, command, args, env, timeout_ms, warnings, plugin: None })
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
        add(parse_entry(&n, &v, Scope::Local, &n, &env_look), &mut c);
    }
    if let Some(f) = folder {
        let pv = read_json(&f.join(".mcp.json"), &mut c.warnings);
        for (n, v) in server_map(&pv, false) {
            add(parse_entry(&n, &v, Scope::Project, &n, &env_look), &mut c);
        }
    }
    for (n, v) in server_map(&user, false) {
        add(parse_entry(&n, &v, Scope::User, &n, &env_look), &mut c);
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
        let r = parse_entry(&name, &ps.entry, Scope::Plugin, &format!("plugin_{}_{}", ps.plugin, ps.server), &look)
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

/// The owner's choice for a project server of this folder: Some(true) approved, Some(false) denied, None not asked yet.
pub fn approval(s: &Settings, folder: &Path, name: &str) -> Option<bool> {
    let all = read_approvals(s);
    let e = all.get(&folder_key(folder))?;
    if str_list(e.get("denied")).iter().any(|n| n == name) {
        return Some(false);
    }
    str_list(e.get("approved")).iter().any(|n| n == name).then_some(true)
}

/// Record (Some) or forget (None, Claude Code's `reset-project-choices` for one server) the owner's choice.
pub fn set_approval(s: &Settings, folder: &Path, name: &str, decision: Option<bool>) -> Result<(), String> {
    let mut all = read_approvals(s);
    let key = folder_key(folder);
    let e = all.entry(key).or_insert_with(|| json!({"approved": [], "denied": []}));
    let mut approved = str_list(e.get("approved"));
    let mut denied = str_list(e.get("denied"));
    approved.retain(|n| n != name);
    denied.retain(|n| n != name);
    match decision {
        Some(true) => approved.push(name.into()),
        Some(false) => denied.push(name.into()),
        None => {}
    }
    *e = json!({"approved": approved, "denied": denied});
    let p = approvals_file(s);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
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
    json!({"name": cfg.name, "scope": cfg.scope.as_str(), "command": cfg.command, "args": cfg.args,
           "env_keys": cfg.env.keys().collect::<Vec<_>>(), "status": status, "tools": tools, "error": error,
           "warnings": cfg.warnings})
}

/// The servers of a folder as the UI lists them (no process is started).
pub fn listing(s: &Settings, folder: Option<&Path>) -> Value {
    let c = configured(s, folder);
    let rows: Vec<Value> = c.servers.iter().map(|cfg| row(cfg, status_of(s, cfg, folder, &c.disabled), &[], "")).collect();
    json!({"servers": rows, "warnings": c.warnings})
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
    pub client: Arc<McpClient>,
}

impl McpTool {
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
    let mut g = stdin.lock().unwrap();
    let w = g.as_mut().ok_or("the server's stdin is closed")?;
    w.write_all(line.as_bytes()).and_then(|_| w.flush()).map_err(|e| format!("writing to the server failed: {e}"))
}

fn dispatch(m: Value, pending: &Pending, stdin: &SharedIn) {
    let id = m.get("id").cloned().filter(|i| !i.is_null());
    if let Some(method) = m.get("method").and_then(Value::as_str) {
        // a request from the server: only ping is served in v1; notifications are ignored
        if let Some(id) = id {
            let reply = if method == "ping" {
                json!({"jsonrpc": "2.0", "id": id, "result": {}})
            } else {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("{method} is not supported by this client")}})
            };
            let _ = write_msg(stdin, &reply);
        }
        return;
    }
    if let Some(k) = id.and_then(|i| i.as_i64().or_else(|| i.as_str().and_then(|s| s.parse().ok()))) {
        if let Some(tx) = pending.lock().unwrap().remove(&k) {
            let _ = tx.send(m);
        }
    }
}

fn read_loop(out: impl Read, pending: Pending, stdin: SharedIn, alive: Arc<AtomicBool>) {
    let mut r = BufReader::new(out);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match r.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // a line that is not JSON is not a protocol message (servers log to stderr): skipped
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        match v {
            Value::Array(a) => a.into_iter().for_each(|m| dispatch(m, &pending, &stdin)),
            m => dispatch(m, &pending, &stdin),
        }
    }
    alive.store(false, Ordering::SeqCst);
    pending.lock().unwrap().clear(); // every waiting request ends with "closed the connection"
}

fn keep_tail(buf: &Mutex<String>, more: &str) {
    let mut b = buf.lock().unwrap();
    b.push_str(more);
    let n = b.chars().count();
    if n > STDERR_KEEP {
        *b = b.chars().skip(n - STDERR_KEEP).collect();
    }
}

impl McpClient {
    /// Start the server and finish the handshake within mcp.startup_timeout_ms (MCP_TIMEOUT, mcp.md:454).
    pub async fn start(cfg: &ServerConfig, folder: &Path, s: &Settings) -> Result<Started, String> {
        let mut c = Command::new(&cfg.command);
        c.args(&cfg.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if folder.is_dir() {
            c.current_dir(folder);
        }
        // the same environment hygiene as a sandboxed command: sandbox.credentials deny variables removed (sandboxing.md:407)
        for e in &s.sandbox.credentials.env_vars {
            if e.mode == "deny" && !e.name.trim().is_empty() {
                c.env_remove(e.name.trim());
            }
        }
        // mcp.md:117 - CLAUDE_PROJECT_DIR is set in the server's environment
        c.env("CLAUDE_PROJECT_DIR", folder);
        if let Some((root, data)) = &cfg.plugin {
            c.env("CLAUDE_PLUGIN_ROOT", root).env("CLAUDE_PLUGIN_DATA", data);
        }
        c.envs(&cfg.env);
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
            std::thread::spawn(move || read_loop(out, p, i, a));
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
                                          server_info: Mutex::new(Value::Null) });
        let startup = Duration::from_millis(s.mcp.startup_timeout_ms.max(100));
        let hand = async {
            let init = client.request("initialize", json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                "clientInfo": {"name": CLIENT_NAME, "version": env!("CARGO_PKG_VERSION")}}), None).await?;
            *client.server_info.lock().unwrap() = init.get("serverInfo").cloned().unwrap_or(Value::Null);
            client.notify("notifications/initialized", json!({}))?;
            let mut raw: Vec<Value> = vec![];
            let mut cursor: Option<String> = None;
            for _ in 0..MAX_PAGES {
                let params = match &cursor { Some(c) => json!({"cursor": c}), None => json!({}) };
                let r = client.request("tools/list", params, None).await?;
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
            if parameters.get("type").is_none() {
                parameters["type"] = json!("object");
            }
            if parameters.get("properties").is_none() {
                parameters["properties"] = json!({});
            }
            let read_only = t.pointer("/annotations/readOnlyHint") == Some(&Value::Bool(true));
            let requires_interaction = t.get("_meta").and_then(|m| m.get("anthropic/requiresUserInteraction")) == Some(&Value::Bool(true));
            tools.retain(|x: &McpTool| x.name != name);
            tools.push(McpTool { name, remote: remote.to_string(), server: cfg.name.clone(), description, parameters, read_only,
                                 requires_interaction, client: client.clone() });
        }
        Ok(Started { client, tools, warnings })
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    fn stderr_note(&self) -> String {
        let e = self.stderr.lock().unwrap().trim().to_string();
        if e.is_empty() { String::new() } else { format!(" (server stderr: {})", e.chars().rev().take(400).collect::<Vec<_>>().into_iter().rev().collect::<String>()) }
    }

    fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        write_msg(&self.stdin, &json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    /// One JSON-RPC request; its `result`, or the error as text. A timed-out request is cancelled at the server
    /// (`notifications/cancelled`).
    pub async fn request(&self, method: &str, params: Value, timeout: Option<Duration>) -> Result<Value, String> {
        if !self.is_alive() {
            return Err(format!("the MCP server {} is not running{}", self.server, self.stderr_note()));
        }
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        if let Err(e) = write_msg(&self.stdin, &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})) {
            self.pending.lock().unwrap().remove(&id);
            return Err(format!("{e}{}", self.stderr_note()));
        }
        let got = match timeout {
            None => rx.await,
            Some(t) => match tokio::time::timeout(t, rx).await {
                Ok(r) => r,
                Err(_) => {
                    self.pending.lock().unwrap().remove(&id);
                    let _ = self.notify("notifications/cancelled", json!({"requestId": id, "reason": "timed out"}));
                    return Err(format!("{method} timed out after {:.1} s", t.as_secs_f64()));
                }
            },
        };
        let v = got.map_err(|_| format!("the MCP server {} closed the connection before it answered{}", self.server, self.stderr_note()))?;
        if let Some(e) = v.get("error") {
            let code = e.get("code").map(|c| c.to_string()).unwrap_or_default();
            return Err(format!("MCP error {code}: {}", e.get("message").and_then(Value::as_str).unwrap_or("(no message)")));
        }
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Stop: close stdin, wait 300 ms, then end the process tree (mcp.md:145-150; the Windows order is used on every
    /// system: the POSIX SIGINT / SIGTERM steps are not ported, the process group is killed instead).
    pub fn stop(&self) {
        self.alive.store(false, Ordering::SeqCst);
        drop(self.stdin.lock().unwrap().take());
        let child = self.child.lock().unwrap().take();
        let job = self.job.lock().unwrap().take();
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
        self.child.lock().unwrap().as_ref().map(|c| c.id())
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
                    out.tools.retain(|x| x.name != t.name);
                    out.tools.push(t);
                }
            }
            Err(e) => out.rows.push(row(cfg, "failed", &[], &e)),
        }
    }
    out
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

// ------------------------------------------------------------------ one tool call

/// The text of a `tools/call` result and its isError flag. Text content only; other content becomes a placeholder.
pub fn result_text(r: &Value) -> (String, bool) {
    let is_error = r.get("isError").and_then(Value::as_bool) == Some(true);
    let mut parts: Vec<String> = vec![];
    for c in r.get("content").and_then(Value::as_array).into_iter().flatten() {
        let ty = c.get("type").and_then(Value::as_str).unwrap_or("");
        parts.push(match ty {
            "text" => c.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
            "image" | "audio" => format!("[{ty} content ({}) not shown: only the text of MCP results is passed on here]",
                                         c.get("mimeType").and_then(Value::as_str).unwrap_or("unknown type")),
            "resource" => format!("[embedded resource {} not shown: only the text of MCP results is passed on here]",
                                  c.pointer("/resource/uri").and_then(Value::as_str).unwrap_or("")),
            "resource_link" => format!("[resource link {} not shown: only the text of MCP results is passed on here]",
                                       c.get("uri").and_then(Value::as_str).unwrap_or("")),
            other => format!("[{} content not shown: only the text of MCP results is passed on here]", if other.is_empty() { "unknown" } else { other }),
        });
    }
    if parts.is_empty() {
        if let Some(sc) = r.get("structuredContent").filter(|v| !v.is_null()) {
            parts.push(py_dumps(sc));
        }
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
    let deadline = ctx.state.lock().unwrap().wall_deadline;
    let timeout = call_timeout(t.client.timeout_ms, &ctx.settings, deadline);
    let r = match t.client.request("tools/call", json!({"name": t.remote, "arguments": Value::Object(args)}), timeout).await {
        Ok(r) => r,
        Err(e) => return format!("[error] {} failed: {e}", t.name),
    };
    let (text, is_error) = result_text(&r);
    // the result comes from outside the user's turn: cleaned like a fetched page or a project file
    let text = crate::gates::clean_untrusted(&text, &format!("MCP tool {}", t.name), ctx.settings.gates.injection_scan_enabled);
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
    let t = reg.mcp_tool(name)?;
    (!t.read_only).then(|| format!("MCP tool {} (server {}): {}", t.name, t.server, short_args(args)))
}

/// Source: mcp.md:1708-1712 - a tool marked `anthropic/requiresUserInteraction` asks on every call, in every mode, and
/// allow rules do not skip it.
pub fn must_ask(reg: &crate::tools::ToolRegistry, name: &str, args: &Map<String, Value>) -> Option<String> {
    let t = reg.mcp_tool(name)?;
    t.requires_interaction.then(|| format!("MCP tool {} (server {}) asks before every call: {}", t.name, t.server, short_args(args)))
}
