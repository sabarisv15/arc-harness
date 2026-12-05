//! ArcMate area `connectors` (inventory items 15, 16, 25, 51, 52, 81, 82, 83). Plugs in through `super::ext`.
//!
//! | item | what                                                         | where                       |
//! |------|--------------------------------------------------------------|-----------------------------|
//! | 15   | connector registry, discovery, connect card, MCP client      | store, catalog, mcp_bridge  |
//! | 16   | structured user questions + secure credential-entry form API | questions, `forms` routes    |
//! | 25   | notifications through connectors, with confirmation          | tools::send_notification    |
//! | 51   | channel adapters (web, CLI, Telegram, Slack, webhook)        | channels                    |
//! | 52   | inbound webhooks as triggers                                 | webhooks                    |
//! | 81   | multi-account, default account, CONNECTED/.. states          | store, mcp_bridge (OAuth)   |
//! | 82   | CLI connectors + `<clis>` context block                      | cli                         |
//! | 83   | premium data providers as connector plugins                  | premium                     |

pub mod catalog;
pub mod channels;
pub mod cli;
pub mod mcp_bridge;
pub mod premium;
pub mod questions;
pub mod store;
pub mod tools;
pub mod vault;
pub mod webhooks;

use super::ext::{BoxFut, ExtRequest, ExtResponse, ExtTool, Extension};
use super::runtime::Runtime;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// Everything the area keeps for one ArcMate home.
pub struct Hub {
    pub dir: PathBuf,
    pub store: Mutex<store::Store>,
    pub vault: Arc<vault::Vault>,
    pub mcp: tokio::sync::Mutex<HashMap<String, Vec<crate::mcp::McpTool>>>,
    pub router: Arc<channels::Router>,
    pub hooks: webhooks::Hooks,
    pub data: Vec<premium::Manifest>,
    pub forms: questions::Forms,
    pub waiting: questions::Waiting,
    /// OAuth sign-ins in flight: server name -> (connector, account, session)
    pub oauth: Mutex<HashMap<String, (String, String, String)>>,
    /// last context block sent per session (sent again only when it changes)
    ctx_sent: Mutex<HashMap<String, String>>,
    pub telegram_api: String,
    pub slack_api: String,
}

impl Hub {
    pub fn open(dir: PathBuf) -> Hub {
        Self::open_with(dir, "https://api.telegram.org", "https://slack.com/api")
    }

    pub fn open_with(dir: PathBuf, telegram_api: &str, slack_api: &str) -> Hub {
        let _ = std::fs::create_dir_all(&dir);
        let vault = Arc::new(vault::Vault::open(&dir));
        for h in vault.handles() {
            for f in vault.fields_of(&h) {
                if let Some(v) = vault.field(&h, &f) {
                    super::redact::register_secret(&v);
                }
            }
        }
        let mut st = store::Store::open(&dir);
        // MCP servers dropped as `<home>/connectors/<id>.json` ({kind:'mcp', command|url, args, env}) join the catalog
        if let Some(parent) = dir.parent() {
            for e in std::fs::read_dir(parent).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
                let p = e.path();
                let Some(v) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { continue };
                let id = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if v["kind"] == "mcp" && st.def(&id).is_none() {
                    let env = v["env"].as_object().map(|m| m.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap_or("").to_string())).collect())
                        .unwrap_or_default();
                    let strs = |x: &serde_json::Value| x.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
                    let d = store::ConnectorDef { id: id.clone(), name: v["name"].as_str().unwrap_or(&id).into(),
                        description: v["description"].as_str().unwrap_or("MCP server").into(),
                        kind: store::Kind::Mcp { transport: v["transport"].as_str().unwrap_or("").into(), command: v["command"].as_str().unwrap_or("").into(),
                                                 args: strs(&v["args"]), url: v["url"].as_str().unwrap_or("").into(), env },
                        auth: if v["url"].is_string() && v["oauth"] != false { store::Auth::Oauth } else { store::Auth::None }, keywords: strs(&v["keywords"]) };
                    st.defs.push(d);
                }
            }
        }
        // a CLI's sign-in from an earlier run is not trusted until it is probed again (start() re-checks at once)
        let cli_ids: Vec<String> = st.defs.iter().filter(|d| matches!(d.kind, store::Kind::Cli { .. })).map(|d| d.id.clone()).collect();
        for id in cli_ids {
            if st.account(&id, Some("cli")).is_some() {
                let _ = st.set_state(&id, "cli", store::ConnState::TemporarilyUnavailable, "sign-in not checked yet", None);
            }
        }
        let router = Arc::new(channels::Router::new(&dir, vault.clone(), telegram_api, slack_api));
        let data = premium::load(&dir.parent().map(|p| p.join("data")).unwrap_or_else(|| dir.join("data")));
        Hub { hooks: webhooks::Hooks::open(&dir), store: Mutex::new(st), vault, mcp: Default::default(), router, data,
              forms: Default::default(), waiting: Default::default(), oauth: Default::default(), ctx_sent: Default::default(), dir,
              telegram_api: telegram_api.into(), slack_api: slack_api.into() }
    }

    pub fn store_lock(&self) -> MutexGuard<'_, store::Store> {
        self.store.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn manifest(&self, provider: &str) -> Option<&premium::Manifest> {
        self.data.iter().find(|m| m.id == provider)
    }

    /// The compact per-session context: connected CLIs and connectors (only when it changed for this session).
    pub fn context_for(&self, session: &str) -> Option<String> {
        let block = {
            let mut st = self.store_lock();
            let clis = cli::context_block(&mut st);
            let defs = st.defs.clone();
            let on = |st: &mut store::Store, d: &store::ConnectorDef| st.state(&d.id) == store::ConnState::Connected;
            let conn: Vec<String> = defs.iter().filter(|d| !matches!(d.kind, store::Kind::Cli { .. } | store::Kind::Data { .. }))
                .filter(|d| on(&mut st, d)).map(|d| d.id.clone()).collect();
            let data: Vec<String> = defs.iter().filter(|d| matches!(d.kind, store::Kind::Data { .. }))
                .filter(|d| on(&mut st, d)).map(|d| d.id.clone()).collect();
            let mut b = clis;
            if !conn.is_empty() {
                b += &format!("\nConnected connectors: {} (use connector_tools / connector_call; others via connector_discovery).", conn.join(", "));
            }
            if !data.is_empty() {
                b += &format!("\nData connectors: {} (prefer connector_tools / connector_call over raw HTTP for these sources).", data.join(", "));
            }
            b.trim().to_string()
        };
        let mut g = self.ctx_sent.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if block.is_empty() || g.get(session) == Some(&block) {
            return None;
        }
        g.insert(session.to_string(), block.clone());
        Some(block)
    }
}

static HUB: OnceLock<Arc<Hub>> = OnceLock::new();

/// The process-wide hub for the runtime's home (`<home>/connectors/state`).
pub fn hub(r: &Runtime) -> Arc<Hub> {
    HUB.get_or_init(|| {
        let c = r.cfg.ext_config("connectors");
        let tg = c["telegram_api"].as_str().unwrap_or("https://api.telegram.org").to_string();
        let sl = c["slack_api"].as_str().unwrap_or("https://slack.com/api").to_string();
        Arc::new(Hub::open_with(r.cfg.home().join("connectors").join("state"), &tg, &sl))
    }).clone()
}

pub fn base_url(r: &Runtime) -> String {
    if r.cfg.server.public_url.is_empty() {
        format!("http://{}:{}", r.cfg.server.host, r.cfg.server.port)
    } else {
        r.cfg.server.public_url.trim_end_matches('/').to_string()
    }
}

pub struct Area;

impl Extension for Area {
    fn name(&self) -> &'static str {
        "connectors"
    }
    fn tools(&self) -> Vec<ExtTool> {
        tools::all()
    }
    fn policies(&self) -> Vec<String> {
        vec![
            "Connectors: before saying you lack access to a service, check the <clis> block, connector_discovery and connector_tools; \
             connect_connector only shows a card and returns, so end your turn and continue when the [connector] event mail arrives.".into(),
            "Messages to other people or channels go through send_notification, which asks the user to confirm; an authorization the \
             user already gave for the same recipient is reused.".into(),
        ]
    }
    fn mail_kinds(&self) -> Vec<&'static str> {
        vec!["connector", "trigger"]
    }
    fn format_mail(&self, _from: &str, kind: &str, text: &str) -> Option<String> {
        Some(format!("[{kind}] {text}"))
    }
    fn public_paths(&self) -> Vec<&'static str> {
        vec!["/mcp/oauth/callback", "/v1/connectors/hooks/", "/v1/connectors/forms/"]
    }
    fn turn_context(&self, r: &Runtime, session: &str, _user_text: &str) -> Option<String> {
        hub(r).context_for(session)
    }
    fn route(&self, r: Arc<Runtime>, req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
        questions::route(r, req)
    }
    fn start(&self, r: Arc<Runtime>) {
        let h = hub(&r);
        let router = h.router.clone();
        tokio::spawn(channels::forward_loop(router));
        let h2 = h.clone();
        tokio::spawn(async move {
            // sign-in is re-checked every RECHECK_S so `<clis>` and discovery stay true (a CLI can be logged out meanwhile)
            loop {
                cli::refresh(&h2.store).await;
                tokio::time::sleep(std::time::Duration::from_secs(cli::RECHECK_S)).await;
            }
        });
        tokio::spawn(questions::approval_bridge(r.clone(), h.clone()));
        if r.cfg.ext_config("connectors")["telegram_poll"] == true {
            tokio::spawn(questions::telegram_poll_loop(r.clone(), h));
        }
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}
