//! MCP connectors (item 15): a connector of kind `mcp` is started on first use through the harness MCP client
//! (`crate::mcp`: stdio, streamable HTTP and SSE, OAuth 2.1 with PKCE), cached per (connector, account) and listed
//! lazily: `connector_tools` shows names + one-line descriptions; the full schema is fetched for one tool on demand.
//! Multi-account for OAuth servers (item 81): each account's token file is snapshotted under
//! `<state>/oauth/<connector>/<account>.json` and restored into the harness token store when that account is used.

use super::store::{ConnState, ConnectorDef, Kind};
use super::Hub;
use crate::config::Settings;
use crate::mcp::{McpTool, Scope, ServerConfig};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

pub fn server_config(def: &ConnectorDef, account: &str, hub: &Hub) -> Result<ServerConfig, String> {
    let Kind::Mcp { transport, command, args, url, env } = &def.kind else { return Err(format!("{} is not an MCP connector", def.id)) };
    let handle = hub.store_lock().account(&def.id, Some(account)).and_then(|a| a.credential);
    let mut envs = BTreeMap::new();
    let mut headers = BTreeMap::new();
    // `env` maps NAME -> vault field; a NAME starting with "header:" becomes an HTTP header instead
    for (k, field) in env {
        let v = handle.as_deref().and_then(|h| hub.vault.field(h, field)).unwrap_or_default();
        if v.is_empty() {
            continue;
        }
        super::super::redact::register_secret(&v);
        match k.strip_prefix("header:") {
            Some(h) => {
                headers.insert(h.to_string(), v);
            }
            None => {
                envs.insert(k.clone(), v);
            }
        }
    }
    let transport = if transport.is_empty() { if url.is_empty() { "stdio" } else { "http" } } else { transport.as_str() };
    Ok(ServerConfig { name: format!("arcmate:{}", def.id), prefix: crate::mcp::sanitize(&def.id), scope: Scope::User,
                      command: command.clone(), args: args.clone(), env: envs, timeout_ms: Some(60_000), warnings: vec![],
                      plugin: None, transport: transport.to_string(), url: url.clone(), headers, raw: json!({}) })
}

fn snapshot_path(hub: &Hub, id: &str, account: &str) -> PathBuf {
    hub.dir.join("oauth").join(id).join(format!("{}.json", crate::mcp::sanitize(account)))
}

/// Put this account's saved OAuth tokens in place (before starting), or save the current ones for it (after sign-in).
pub fn restore_tokens(hub: &Hub, s: &Settings, id: &str, account: &str, url: &str) {
    let snap = snapshot_path(hub, id, account);
    if snap.is_file() {
        let live = crate::mcp_oauth::store_file(s, url);
        if let Some(p) = live.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::copy(&snap, &live);
    } else {
        crate::mcp_oauth::drop_tokens(s, url);
    }
}

pub fn save_tokens(hub: &Hub, s: &Settings, id: &str, account: &str, url: &str) -> bool {
    let live = crate::mcp_oauth::store_file(s, url);
    let snap = snapshot_path(hub, id, account);
    if let Some(p) = snap.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    live.is_file() && std::fs::copy(&live, &snap).is_ok()
}

/// Start (or reuse) the server for (connector, account); records the resulting state.
pub async fn ensure(hub: &Hub, s: &Settings, id: &str, account: Option<&str>) -> Result<(String, Vec<McpTool>), String> {
    let def = hub.store_lock().def(id).cloned().ok_or_else(|| format!("unknown connector {id}"))?;
    let acc = hub.store_lock().account(id, account).map(|a| a.id).unwrap_or_else(|| "default".into());
    let key = format!("{id}/{acc}");
    if let Some(t) = hub.mcp.lock().await.get(&key) {
        if t.first().map(|x| x.client.is_alive()).unwrap_or(false) {
            return Ok((acc, t.clone()));
        }
    }
    let cfg = server_config(&def, &acc, hub)?;
    if !cfg.url.is_empty() {
        restore_tokens(hub, s, id, &acc, &cfg.url);
    }
    let folder = hub.dir.clone();
    match tokio::time::timeout(Duration::from_secs(90), crate::mcp::McpClient::start(&cfg, &folder, s)).await
        .unwrap_or_else(|_| Err("MCP server start timed out".into())) {
        Ok(st) => {
            let _ = hub.store_lock().upsert_account(id, &acc, "", ConnState::Connected, None);
            hub.mcp.lock().await.insert(key, st.tools.clone());
            Ok((acc, st.tools))
        }
        Err(e) => {
            let st = if crate::mcp_oauth::is_needs_auth(&e) { ConnState::Outdated }
                     else { ConnState::from_error(&e).unwrap_or(ConnState::TemporarilyUnavailable) };
            let mut g = hub.store_lock();
            if g.account(id, Some(&acc)).is_some() {
                let _ = g.set_state(id, &acc, st, &e, None);
            }
            Err(format!("{id}: {} ({})", super::super::redact::redact(&e), st.as_str()))
        }
    }
}

/// Lazy listing: names and first sentence; with `tool`, that tool's full argument schema.
pub async fn list(hub: &Hub, s: &Settings, id: &str, account: Option<&str>, tool: Option<&str>) -> Result<String, String> {
    let (_, tools) = ensure(hub, s, id, account).await?;
    let tools: Vec<&McpTool> = tools.iter().filter(|t| t.model_visible()).collect();
    if let Some(name) = tool.filter(|t| !t.is_empty()) {
        let t = tools.iter().find(|t| t.remote == name).ok_or_else(|| format!("{id} has no tool {name}"))?;
        return Ok(json!({"tool": t.remote, "description": t.description, "parameters": t.parameters}).to_string());
    }
    let lines: Vec<String> = tools.iter().map(|t| {
        let first = t.description.split(['.', '\n']).next().unwrap_or("").trim();
        format!("{}: {}", t.remote, first.chars().take(100).collect::<String>())
    }).collect();
    Ok(format!("{id} tools ({}); call connector_tools with tool=<name> for its arguments:\n{}", lines.len(), lines.join("\n")))
}

pub async fn call(hub: &Hub, s: &Settings, id: &str, account: Option<&str>, tool: &str, args: Map<String, Value>)
    -> Result<String, String> {
    let (acc, tools) = ensure(hub, s, id, account).await?;
    let t = tools.iter().find(|t| t.remote == tool && t.model_visible()).ok_or_else(|| format!("{id} has no tool {tool}"))?;
    match t.client.request("tools/call", json!({"name": t.remote, "arguments": Value::Object(args)}), Some(Duration::from_secs(120))).await {
        Ok(r) => {
            let (text, is_err) = crate::mcp::result_text(&r);
            let text = super::super::redact::redact(&text);
            if is_err {
                if let Some(st) = ConnState::from_error(&text) {
                    let _ = hub.store_lock().set_state(id, &acc, st, &text, None);
                }
                return Err(crate::mcp::cut_error(&text));
            }
            Ok(crate::sandbox::truncate(&text, 30_000).0)
        }
        Err(e) => {
            if let Some(st) = ConnState::from_error(&e) {
                let _ = hub.store_lock().set_state(id, &acc, st, &e, None);
                hub.mcp.lock().await.remove(&format!("{id}/{acc}"));
            }
            Err(super::super::redact::redact(&e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::store::{Auth, ConnectorDef};
    use super::*;

    const FAKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp_server.py");

    #[tokio::test]
    async fn stdio_mcp_connector_lists_lazily_calls_and_injects_vault_env() {
        if super::super::cli::which("python3").is_none() {
            return;
        }
        let hub = Hub::open(std::env::temp_dir().join(format!("arcmate-mcp-{}", uuid::Uuid::new_v4())));
        let mut env = BTreeMap::new();
        env.insert("FAKE_SECRET_VALUE".to_string(), "token".to_string());
        hub.store_lock().add_custom(ConnectorDef { id: "fake".into(), name: "Fake".into(), description: "fake mcp".into(),
            kind: Kind::Mcp { transport: "stdio".into(), command: "python3".into(), args: vec![FAKE.into()], url: String::new(), env },
            auth: Auth::None, keywords: vec![] }).unwrap();
        hub.vault.put("cred:fake/a1", BTreeMap::from([("token".to_string(), "s3cr3t-value-xyz".to_string())])).unwrap();
        hub.store_lock().upsert_account("fake", "a1", "", ConnState::Connected, Some("cred:fake/a1".into())).unwrap();
        let s = Settings::default();
        let l = list(&hub, &s, "fake", None, None).await.unwrap();
        assert!(l.contains("echo: Echo the text back"), "{l}");
        assert!(!l.contains("inputSchema") && !l.contains("\"properties\""), "listing is lazy: {l}");
        let one = list(&hub, &s, "fake", None, Some("echo")).await.unwrap();
        assert!(one.contains("\"required\""), "{one}");
        let mut a = Map::new();
        a.insert("text".into(), json!("hi there"));
        assert!(call(&hub, &s, "fake", None, "echo", a).await.unwrap().contains("hi there"));
        let mut a = Map::new();
        a.insert("name".into(), json!("FAKE_SECRET_VALUE"));
        let out = call(&hub, &s, "fake", None, "env", a).await.unwrap();
        assert!(!out.contains("s3cr3t-value-xyz"), "secret injected but redacted in output: {out}");
        assert!(out.contains("[REDACTED]"), "{out}");
        assert!(call(&hub, &s, "fake", None, "nope", Map::new()).await.is_err());
        assert_eq!(hub.store_lock().state("fake"), ConnState::Connected);
    }
}
