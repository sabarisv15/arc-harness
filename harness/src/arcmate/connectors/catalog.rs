//! Built-in connector catalog. Users add more with `Store::add_custom` (or `arcmate connectors add <json>`).

use super::store::{Auth, ConnectorDef, FormField, Kind};
use std::collections::BTreeMap;

fn f(name: &str, label: &str, secret: bool) -> FormField {
    FormField { name: name.into(), label: label.into(), secret }
}

fn d(id: &str, name: &str, desc: &str, kind: Kind, auth: Auth, kw: &[&str]) -> ConnectorDef {
    ConnectorDef { id: id.into(), name: name.into(), description: desc.into(), kind, auth,
                   keywords: kw.iter().map(|s| s.to_string()).collect() }
}

fn mcp_http(url: &str) -> Kind {
    Kind::Mcp { transport: "http".into(), command: String::new(), args: vec![], url: url.into(), env: BTreeMap::new() }
}

pub fn builtin() -> Vec<ConnectorDef> {
    vec![
        d("github", "GitHub", "Repositories, issues, pull requests and CI via the gh CLI.",
          Kind::Cli { bin: "gh".into(), auth_check: vec!["gh".into(), "auth".into(), "token".into()], auth_ok: String::new(),
                      usage: "Use `gh` and `git` via bash.".into() },
          Auth::CliLogin { hint: "Run `gh auth login` in a terminal.".into() }, &["git", "pr", "repo", "code", "issues", "ci"]),
        d("google_drive", "Google Drive", "Drive, Docs, Sheets and Slides via the gws CLI.",
          Kind::Cli { bin: "gws".into(), auth_check: vec!["gws".into(), "auth".into(), "status".into()],
                      auth_ok: "/credential_source!=none".into(), usage: "Use `gws` via bash.".into() },
          Auth::CliLogin { hint: "Run `gws auth login`.".into() }, &["docs", "sheets", "slides", "files", "google"]),
        d("notion", "Notion", "Pages and databases through Notion's hosted MCP server.", mcp_http("https://mcp.notion.com/mcp"),
          Auth::Oauth, &["notes", "wiki", "pages", "database"]),
        d("linear", "Linear", "Issues and projects through Linear's hosted MCP server.", mcp_http("https://mcp.linear.app/mcp"),
          Auth::Oauth, &["issues", "tickets", "project", "tracker"]),
        d("slack", "Slack", "Send and receive Slack messages (bot token + signing secret).",
          Kind::Channel { channel: "slack".into() },
          Auth::Form { fields: vec![f("bot_token", "Bot token (xoxb-...)", true), f("signing_secret", "Signing secret", true)] },
          &["chat", "messages", "notify", "team", "channel"]),
        d("telegram", "Telegram", "Send and receive Telegram messages through a bot.", Kind::Channel { channel: "telegram".into() },
          Auth::Form { fields: vec![f("bot_token", "Bot token from @BotFather", true), f("chat_id", "Default chat id", false)] },
          &["chat", "messages", "notify", "phone", "mobile"]),
        d("webhook", "Generic webhook", "Post notifications to any HTTPS endpoint (e.g. a Zapier or ntfy URL).",
          Kind::Channel { channel: "webhook".into() },
          Auth::Form { fields: vec![f("url", "Endpoint URL", true)] }, &["notify", "http", "zapier", "ntfy", "push"]),
        d("alpha_vantage", "Alpha Vantage", "Stock quotes, daily prices and FX rates (premium market data).",
          Kind::Data { provider: "alpha_vantage".into() }, Auth::Form { fields: vec![f("api_key", "API key", true)] },
          &["market", "stock", "price", "quote", "finance", "fx"]),
        d("openalex", "OpenAlex", "Scholarly works, authors and citations (research database).", Kind::Data { provider: "openalex".into() },
          Auth::None, &["research", "papers", "citations", "academic", "scholar"]),
        d("crossref", "Crossref", "DOI metadata for scholarly publications.", Kind::Data { provider: "crossref".into() }, Auth::None,
          &["research", "doi", "papers", "journal"]),
    ]
}
