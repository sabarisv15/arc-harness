//! ArcMate extension interface: how feature areas plug into the core without editing it.
//!
//! Each area lives in its own folder `src/arcmate/<area>/` and exposes `pub fn extension() -> Box<dyn Extension>`.
//! The list of areas is `AREAS` below (the only shared line). An extension can contribute:
//!
//! | hook            | what it adds                                                                          |
//! |-----------------|---------------------------------------------------------------------------------------|
//! | `tools()`       | deferred tools (listed by `tool_catalog`, called via `use_tool` / `exec`), with the    |
//! |                 | same confirmation gate (`consequential`) and root-only rule as built-in tools          |
//! | `schema()`      | SQL run once at startup (`CREATE TABLE IF NOT EXISTS ...`) in the ArcMate SQLite store |
//! | `policies()`    | behaviour rules appended to the system prompt's policy layer (one line each)           |
//! | `mail_kinds()`  | mail kinds the area sends via `Runtime::deliver(.., kind, ..)`; `format_mail` renders  |
//! | `format_mail()` | how a mail of one of those kinds is shown to the receiving agent                       |
//! | `route()`       | HTTP endpoints on the serve API (checked after the built-in routes)                    |
//! | `start()`       | background work after the runtime is up (watchers, pollers, daemons)                  |
//!
//! Tools run with an `ExtCall`: the runtime, the calling agent, the arguments and the agent's workdir.

use super::runtime::{Agent, Runtime};
use serde_json::{Map, Value};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

pub type Args = Map<String, Value>;
pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// Everything a tool handler gets.
pub struct ExtCall {
    pub runtime: Arc<Runtime>,
    pub agent: Arc<Agent>,
    pub args: Args,
    /// the agent's working directory (its sandbox workspace)
    pub workdir: String,
}

pub type Handler = Arc<dyn Fn(ExtCall) -> BoxFut<Result<String, String>> + Send + Sync>;

#[derive(Clone)]
pub struct ExtTool {
    pub name: String,
    /// catalog group (searchable word, e.g. "connectors")
    pub group: String,
    pub description: String,
    /// JSON schema of the arguments (an object schema)
    pub parameters: Value,
    pub root_only: bool,
    /// needs the user's confirmation before it acts (the runtime asks; the handler runs only on approval)
    pub consequential: bool,
    pub handler: Handler,
}

impl ExtTool {
    /// `ExtTool::new("name", "group", "desc", json!({...schema...}), |c| async move { Ok("done".into()) })`
    pub fn new<F, Fut>(name: &str, group: &str, description: &str, parameters: Value, f: F) -> Self
    where
        F: Fn(ExtCall) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<String, String>> + Send + 'static,
    {
        let f = Arc::new(f);
        Self { name: name.into(), group: group.into(), description: description.into(), parameters, root_only: false,
               consequential: false, handler: Arc::new(move |c| { let f = f.clone(); Box::pin(async move { f(c).await }) }) }
    }
    pub fn consequential(mut self) -> Self {
        self.consequential = true;
        self
    }
    pub fn root_only(mut self) -> Self {
        self.root_only = true;
        self
    }
}

/// An HTTP request handed to an extension route.
pub struct ExtRequest {
    pub method: String,
    /// path segments, url-decoded (`/v1/connectors/x` -> ["v1", "connectors", "x"])
    pub segments: Vec<String>,
    pub query: String,
    /// request headers, names lowercased
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl ExtRequest {
    pub fn header(&self, name: &str) -> Option<&str> {
        let n = name.to_ascii_lowercase();
        self.headers.iter().find(|(k, _)| *k == n).map(|(_, v)| v.as_str())
    }
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

pub enum ExtResponse {
    Json(u16, Value),
    Bytes(u16, String, Vec<u8>),
}

pub trait Extension: Send + Sync {
    fn name(&self) -> &'static str;
    fn tools(&self) -> Vec<ExtTool> {
        vec![]
    }
    fn schema(&self) -> &'static str {
        ""
    }
    fn policies(&self) -> Vec<String> {
        vec![]
    }
    fn mail_kinds(&self) -> Vec<&'static str> {
        vec![]
    }
    fn format_mail(&self, _from: &str, _kind: &str, _text: &str) -> Option<String> {
        None
    }
    /// Return None when the route is not this extension's.
    fn route(&self, _r: Arc<Runtime>, _req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
        None
    }
    fn start(&self, _r: Arc<Runtime>) {}
    /// Path prefixes served without the bearer token (webhooks, OAuth callbacks, one-time forms); the extension
    /// must authenticate those requests itself (signatures, one-time state).
    fn public_paths(&self) -> Vec<&'static str> {
        vec![]
    }

    // ---- behaviour hooks (cheap, synchronous; defaults do nothing)
    /// Before a file is shared with the user: Err refuses the share with that text; Ok(warnings) are appended.
    fn before_share(&self, _path: &std::path::Path) -> Result<Vec<String>, String> {
        Ok(vec![])
    }
    /// A user message arrives: Some(note) is added to that turn as a system note.
    fn screen_input(&self, _text: &str) -> Option<String> {
        None
    }
    /// Extra per-message context appended to user mail (time, location, language, ...).
    fn turn_context(&self, _r: &Runtime, _session: &str, _user_text: &str) -> Option<String> {
        None
    }
    /// Review of the main agent's final user-facing reply. Some(note) = the runtime shows the note to the model as a
    /// system reminder and lets it revise the reply once (one retry at most per turn).
    fn review_reply(&self, _r: &Runtime, _agent: &Agent, _reply: &str) -> Option<String> {
        None
    }
    /// Reminders queued at the start of each agent turn.
    fn nudges(&self, _r: &Runtime, _agent: &Agent) -> Vec<String> {
        vec![]
    }
    /// Model endpoint id for a helper spawned without an explicit model.
    fn route_model(&self, _r: &Runtime, _task: &str) -> Option<String> {
        None
    }
    /// Access control: kind is "tool" | "skill" | "connector".
    fn allowed(&self, _r: &Runtime, _session: &str, _kind: &str, _name: &str) -> Result<(), String> {
        Ok(())
    }
    /// Mail class: Some("lifecycle") delivers at low priority (no wake, no ack).
    fn mail_class(&self, _kind: &str, _text: &str) -> Option<&'static str> {
        None
    }
}

/// The registered areas, one line each. Each worker owns `src/arcmate/<area>/`.
fn areas() -> Vec<Box<dyn Extension>> {
    vec![
        super::connectors::extension(),
        super::media_desktop::extension(),
        super::memory_research::extension(),
        super::platform::extension(),
        super::orch::register(),
    ]
}

static EXTS: OnceLock<Vec<Box<dyn Extension>>> = OnceLock::new();
static TOOLS: OnceLock<Vec<ExtTool>> = OnceLock::new();

pub fn all() -> &'static [Box<dyn Extension>] {
    EXTS.get_or_init(areas)
}

pub fn tools() -> &'static [ExtTool] {
    TOOLS.get_or_init(|| all().iter().flat_map(|e| e.tools()).collect())
}

pub fn tool(name: &str) -> Option<&'static ExtTool> {
    tools().iter().find(|t| t.name == name)
}

pub fn policies() -> Vec<String> {
    all().iter().flat_map(|e| e.policies()).collect()
}

pub fn format_mail(from: &str, kind: &str, text: &str) -> Option<String> {
    all().iter().filter(|e| e.mail_kinds().contains(&kind)).find_map(|e| e.format_mail(from, kind, text))
}

/// Run every extension's schema (called by the runtime at startup).
pub fn migrate(store: &super::store::Store) {
    for e in all() {
        let sql = e.schema();
        if !sql.trim().is_empty() {
            if let Err(err) = store.exec_batch(sql) {
                store.diag("", "ext_schema", &format!("{}: {err}", e.name()));
            }
        }
    }
}

pub fn is_public(path: &str) -> bool {
    all().iter().any(|e| e.public_paths().iter().any(|p| path.starts_with(p)))
}

pub fn before_share(path: &std::path::Path) -> Result<Vec<String>, String> {
    let mut w = vec![];
    for e in all() {
        w.extend(e.before_share(path)?);
    }
    Ok(w)
}

pub fn screen_input(text: &str) -> Vec<String> {
    all().iter().filter_map(|e| e.screen_input(text)).collect()
}

pub fn turn_context(r: &Runtime, session: &str, user_text: &str) -> Vec<String> {
    all().iter().filter_map(|e| e.turn_context(r, session, user_text)).collect()
}

pub fn review_reply(r: &Runtime, agent: &Agent, reply: &str) -> Vec<String> {
    all().iter().filter_map(|e| e.review_reply(r, agent, reply)).collect()
}

pub fn nudges(r: &Runtime, agent: &Agent) -> Vec<String> {
    all().iter().flat_map(|e| e.nudges(r, agent)).collect()
}

pub fn route_model(r: &Runtime, task: &str) -> Option<String> {
    all().iter().find_map(|e| e.route_model(r, task))
}

pub fn allowed(r: &Runtime, session: &str, kind: &str, name: &str) -> Result<(), String> {
    for e in all() {
        e.allowed(r, session, kind, name)?;
    }
    Ok(())
}

pub fn mail_class(kind: &str, text: &str) -> Option<&'static str> {
    all().iter().find_map(|e| e.mail_class(kind, text))
}

/// Images an extension tool returns as `[[image:/abs/path]]` lines: attached to the tool result for the model.
pub fn take_images(ctx: &crate::tools::ToolContext, out: String) -> String {
    if !out.contains("[[image:") {
        return out;
    }
    let mut keep = vec![];
    for line in out.lines() {
        let t = line.trim();
        if let Some(p) = t.strip_prefix("[[image:").and_then(|x| x.strip_suffix("]]")) {
            if let Ok(data) = std::fs::read(p) {
                let mime = if p.ends_with(".jpg") || p.ends_with(".jpeg") { "image/jpeg" } else if p.ends_with(".webp") { "image/webp" } else { "image/png" };
                crate::tools::docs::attach_image(ctx, data, mime, p);
                keep.push(format!("[image attached: {p}]"));
                continue;
            }
        }
        keep.push(line.to_string());
    }
    keep.join("\n")
}

pub fn start(r: &Arc<Runtime>) {
    for e in all() {
        e.start(r.clone());
    }
}

pub async fn route(r: Arc<Runtime>, req: &ExtRequest) -> Option<ExtResponse> {
    for e in all() {
        if let Some(f) = e.route(r.clone(), req) {
            return Some(f.await);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn tool_names_are_unique_and_do_not_shadow_core() {
        let core: Vec<String> = super::super::tools::builtin_specs().iter().map(|s| s.name.to_string()).collect();
        let mut seen = std::collections::HashSet::new();
        for t in super::tools() {
            assert!(seen.insert(t.name.clone()), "duplicate ext tool {}", t.name);
            assert!(!core.contains(&t.name), "ext tool {} shadows a built-in", t.name);
            assert_eq!(t.parameters["type"], "object", "{} parameters must be an object schema", t.name);
        }
    }
}
