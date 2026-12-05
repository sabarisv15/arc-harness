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
    pub body: Vec<u8>,
}

impl ExtRequest {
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
}

/// The registered areas, one line each. Each worker owns `src/arcmate/<area>/`.
fn areas() -> Vec<Box<dyn Extension>> {
    vec![
        super::connectors::extension(),
        super::media_desktop::extension(),
        super::memory_research::extension(),
        super::platform::extension(),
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
