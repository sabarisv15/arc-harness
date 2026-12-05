//! The area's model-facing tools (deferred: found with tool_catalog, called with use_tool / exec). Outputs are short
//! lines, not raw JSON dumps; schemas of connector tools are fetched lazily.

use super::channels::Address;
use super::store::{Auth, ConnState, Kind};
use super::{hub, Hub};
use crate::arcmate::ext::{ExtCall, ExtTool};
use crate::arcmate::runtime::Runtime;
use serde_json::{json, Map, Value};
use std::sync::Arc;

fn s<'a>(a: &'a Map<String, Value>, k: &str) -> &'a str {
    a.get(k).and_then(Value::as_str).unwrap_or("")
}

fn st(d: &str) -> Value {
    json!({"type": "string", "description": d})
}

fn obj(props: Value, req: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": req})
}

fn allowed(r: &Runtime, session: &str, id: &str) -> Result<(), String> {
    crate::arcmate::ext::allowed(r, session, "connector", id)
}

/// One concise line per connector.
pub fn line(v: &Value) -> String {
    let accts = v["accounts"].as_array().map(|a| format!(" accounts: {}", a.iter().map(|x| format!("{}{}({})", x["id"].as_str().unwrap_or(""),
        if x["default"] == true { "*" } else { "" }, x["status"].as_str().unwrap_or(""))).collect::<Vec<_>>().join(", "))).unwrap_or_default();
    format!("{} [{}] {}: {}{accts}", v["connector_id"].as_str().unwrap_or(""), v["kind"].as_str().unwrap_or(""),
            v["status"].as_str().unwrap_or(""), v["description"].as_str().unwrap_or(""))
}

pub fn discovery(h: &Hub, query: &str, limit: usize) -> String {
    let rows = h.store_lock().search(query, limit);
    if rows.is_empty() {
        return format!("no connector matches '{query}'. Try other words, or ask the user where the data lives.");
    }
    let mut out: Vec<String> = rows.iter().map(line).collect();
    out.push("Next: connect_connector for DISCONNECTED/OUTDATED ones; CONNECTED ones: connector_tools / connector_call (cli kind: use bash).".into());
    out.join("\n")
}

/// The connect card: OAuth URL, secure form link, CLI login hint, or connected at once.
pub async fn connect(r: &Arc<Runtime>, h: &Hub, session: &str, id: &str, account: &str, force: bool) -> Result<String, String> {
    allowed(r, session, id)?;
    let def = h.store_lock().def(id).cloned().ok_or_else(|| format!("unknown connector {id}; use connector_discovery"))?;
    let account = if account.is_empty() { "default".to_string() } else { super::super::memory::slug(account) };
    let current = h.store_lock().account(id, Some(&account)).map(|a| a.state);
    if current == Some(ConnState::Connected) && !force {
        return Ok(format!("{id} account {account} is already CONNECTED (force_reauth=true to sign in again)."));
    }
    let base = super::base_url(r);
    let (method, text, extra) = match &def.auth {
        Auth::None => {
            h.store_lock().upsert_account(id, &account, "", ConnState::Connected, None)?;
            return Ok(format!("{id} needs no sign-in; account {account} is CONNECTED."));
        }
        Auth::CliLogin { hint } => {
            if let Kind::Cli { bin, auth_check, auth_ok, .. } = &def.kind {
                let (st, _) = super::cli::probe(bin, auth_check, auth_ok).await;
                h.store_lock().upsert_account(id, "cli", bin, st, None)?;
                if st == ConnState::Connected {
                    return Ok(format!("{bin} is installed and signed in; {id} is CONNECTED. Use it via bash."));
                }
            }
            ("cli_login", format!("To connect {}, sign the CLI in on this machine: {hint}", def.name), json!({"hint": hint}))
        }
        Auth::Oauth => {
            let cfg = super::mcp_bridge::server_config(&def, &account, h)?;
            let s = super::questions::oauth_settings(r);
            super::mcp_bridge::restore_tokens(h, &s, id, &account, &cfg.url);
            let url = crate::mcp_oauth::start(&s, &cfg).await.map_err(|e| format!("{id} sign-in could not start: {e}"))?;
            h.oauth.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(cfg.name.clone(), (id.to_string(), account.clone(), session.to_string()));
            h.store_lock().upsert_account(id, &account, "", if current.is_some() { ConnState::Outdated } else { ConnState::Disconnected }, None)?;
            ("oauth", format!("Connect {} (account {account}): sign in here: {url}", def.name), json!({"auth_url": url}))
        }
        Auth::Form { fields } => {
            let fid = h.forms.create(super::questions::Form { connector: id.into(), account: account.clone(), fields: fields.clone(),
                session: session.into(), created: super::store::now(), purpose: def.description.clone() });
            let url = format!("{base}/v1/connectors/forms/{fid}");
            ("form", format!("Connect {} (account {account}): enter the details in this secure form (link valid 10 minutes; the values \
                              are never shown to the assistant): {url}", def.name),
             json!({"form_url": url, "fields": fields.iter().map(|f| json!({"name": f.name, "label": f.label, "secret": f.secret})).collect::<Vec<_>>()}))
        }
    };
    let mut d = crate::data!("connector_id" => id, "name" => def.name, "account" => account, "method" => method);
    if let Value::Object(m) = extra {
        d.extend(m);
    }
    crate::events::bus().emit(session, "arcmate_connect_card", d);
    r.post(session, "connect_card", &text, &[]);
    Ok(format!("A connect card for {id} ({method}) was shown to the user. End your turn; a [connector] mail arrives when it is connected."))
}

/// Notifications (item 25): confirmation unless already authorized for this channel + recipient.
pub async fn notify(r: &Arc<Runtime>, h: &Hub, session: &str, a: &Map<String, Value>) -> Result<String, String> {
    let channel = s(a, "channel");
    let text = s(a, "text");
    if text.trim().is_empty() {
        return Err("text is empty".into());
    }
    let to_default = h.router.binding(session).filter(|b| b.channel == channel).map(|b| b.chat);
    let chat = if s(a, "to").is_empty() {
        to_default.or_else(|| h.vault.field(&format!("cred:{channel}/{}", if s(a, "account").is_empty() { "default" } else { s(a, "account") }), "chat_id"))
            .unwrap_or_default()
    } else { s(a, "to").to_string() };
    if channel != "web" && channel != "cli" {
        allowed(r, session, channel)?;
    }
    let to = Address { channel: channel.into(), chat: if channel == "web" && chat.is_empty() { session.into() } else { chat.clone() },
                       thread: s(a, "thread").into(), account: s(a, "account").into() };
    if to.chat.is_empty() && channel != "webhook" {
        return Err(format!("no recipient: give `to` (a {channel} chat/channel id)"));
    }
    let key = format!("notify:{channel}:{}", to.chat);
    let pre = r.store.kv_get(&format!("connectors.{key}")).is_some() || r.gate.always_allowed(session, &key);
    if !pre {
        let preview: String = text.chars().take(400).collect();
        let details = format!("Send via {channel} to {}:\n{preview}", if to.chat.is_empty() { "(configured endpoint)" } else { &to.chat });
        let ok = match h.router.binding(session).filter(|b| b.channel != "web" && b.channel != "cli") {
            Some(back) => {
                let q = format!("Confirm: {details}\nReply yes to send, or no.");
                let ans = super::questions::ask_channel(h, session, &back, &q, 900).await?.unwrap_or_default();
                matches!(ans.trim().to_lowercase().as_str(), "yes" | "y" | "ok" | "send" | "confirm")
            }
            None => {
                let ans = r.gate.confirm_noted(session, "send_notification", &details, true, Some(vec![key.clone()])).await;
                ans.ok
            }
        };
        if !ok {
            return Ok("[denied] the user did not confirm; nothing was sent.".into());
        }
        if a.get("remember") == Some(&json!(true)) {
            r.store.kv_set(&format!("connectors.{key}"), "1");
        }
    }
    let id = h.router.send(&to, text).await.map_err(|e| {
        if let Some(st) = ConnState::from_error(&e) {
            let acc = if to.account.is_empty() { "default" } else { &to.account };
            let _ = h.store_lock().set_state(channel, acc, st, &e, None);
        }
        e
    })?;
    r.store.diag(session, "notification_sent", &format!("{channel} -> {}", to.chat));
    Ok(format!("sent via {channel}{}", if id.is_empty() { String::new() } else { format!(" (id {id})") }))
}

/// Structured questions (item 16): 1-3 questions with options; answers by question header.
pub async fn ask(r: &Arc<Runtime>, h: &Hub, session: &str, a: &Map<String, Value>) -> Result<String, String> {
    let qs = a.get("questions").and_then(Value::as_array).cloned().unwrap_or_default();
    if qs.is_empty() || qs.len() > 3 {
        return Err("questions: 1 to 3 items".into());
    }
    let mut answers = Map::new();
    let back = h.router.binding(session).filter(|b| b.channel != "web" && b.channel != "cli");
    for (i, q) in qs.iter().enumerate() {
        let key = q["header"].as_str().filter(|x| !x.is_empty()).map(String::from).unwrap_or_else(|| format!("q{}", i + 1));
        let (text, opts, multi) = super::questions::render_question(q);
        let ans = match &back {
            Some(to) => super::questions::ask_channel(h, session, to, &text, 900).await?.map(|t| super::questions::parse_choice(&t, &opts, multi)),
            None => r.gate.ask(session, q["question"].as_str().unwrap_or(""), &opts, multi, q["header"].as_str().unwrap_or(""), "").await,
        };
        match ans {
            Some(v) => answers.insert(key, v),
            None => return Ok(json!({"answered": false, "answers": answers, "note": "no answer (not interactive or timed out); proceed on the most likely reading"}).to_string()),
        };
    }
    Ok(json!({"answered": true, "answers": answers}).to_string())
}

pub fn all() -> Vec<ExtTool> {
    vec![
        ExtTool::new("connector_discovery", "connectors",
            "Search connectors (MCP apps, CLIs, chat channels, premium data) with status CONNECTED/DISCONNECTED/QUOTA_EXHAUSTED/OUTDATED and accounts.",
            obj(json!({"query": st("service name or task, e.g. 'stock prices'"), "limit": {"type": "integer"}}), &["query"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                Ok(discovery(&h, s(&c.args, "query"), c.args.get("limit").and_then(Value::as_u64).unwrap_or(8) as usize))
            }),
        ExtTool::new("connect_connector", "connectors",
            "Show the user a connect card (OAuth sign-in, secure credential form or CLI login) for a connector; returns before they act.",
            obj(json!({"connector_id": st("id from connector_discovery"), "account": st("account name for a second account"),
                       "force_reauth": {"type": "boolean"}}), &["connector_id"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                connect(&c.runtime, &h, &c.agent.session, s(&c.args, "connector_id"), s(&c.args, "account"), c.args.get("force_reauth") == Some(&json!(true))).await
            }).root_only(),
        ExtTool::new("set_default_connector_account", "connectors", "Make one of a connector's accounts the default.",
            obj(json!({"connector_id": st(""), "account": st("account id")}), &["connector_id", "account"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                let (id, acc) = (s(&c.args, "connector_id"), s(&c.args, "account"));
                h.store_lock().set_default(id, acc)?;
                Ok(format!("{id}: default account is now {acc}"))
            }),
        ExtTool::new("connector_tools", "connectors",
            "List a connected connector's tools (names + one line); with tool=<name>, that tool's argument schema.",
            obj(json!({"connector_id": st(""), "tool": st("optional tool name"), "account": st("")}), &["connector_id"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                let id = s(&c.args, "connector_id");
                allowed(&c.runtime, &c.agent.session, id)?;
                let def = h.store_lock().def(id).cloned().ok_or_else(|| format!("unknown connector {id}"))?;
                match &def.kind {
                    Kind::Mcp { .. } => super::mcp_bridge::list(&h, &c.runtime.base, id, Some(s(&c.args, "account")), Some(s(&c.args, "tool"))).await,
                    Kind::Data { provider } => super::premium::describe(h.manifest(provider).ok_or("provider manifest missing")?, Some(s(&c.args, "tool"))),
                    Kind::Cli { bin, usage, .. } => Ok(format!("{id} is a CLI connector: {usage} Run `{bin} --help` for commands.")),
                    Kind::Channel { channel } => Ok(format!("{id} is a channel: use send_notification with channel={channel}.")),
                }
            }),
        ExtTool::new("connector_call", "connectors",
            "Call a tool of a connected MCP or premium-data connector (see connector_tools for names and arguments).",
            obj(json!({"connector_id": st(""), "tool": st("tool or endpoint name"), "args": {"type": "object"}, "account": st("")}), &["connector_id", "tool"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                let id = s(&c.args, "connector_id");
                allowed(&c.runtime, &c.agent.session, id)?;
                let args = c.args.get("args").and_then(Value::as_object).cloned().unwrap_or_default();
                let def = h.store_lock().def(id).cloned().ok_or_else(|| format!("unknown connector {id}"))?;
                match &def.kind {
                    Kind::Mcp { .. } => super::mcp_bridge::call(&h, &c.runtime.base, id, Some(s(&c.args, "account")), s(&c.args, "tool"), args).await,
                    Kind::Data { provider } => data_call(&h, id, provider, s(&c.args, "account"), s(&c.args, "tool"), &args, &def.auth).await,
                    _ => Err(format!("{id} has no callable tools (see connector_tools)")),
                }
            }),
        ExtTool::new("send_notification", "connectors",
            "Send a message to a person or channel via telegram, slack, webhook, web or cli. Asks the user to confirm unless they already \
             authorized this recipient; remember=true keeps that authorization (e.g. for automations).",
            obj(json!({"channel": {"type": "string", "enum": ["telegram", "slack", "webhook", "web", "cli"]}, "to": st("chat/channel id (default: the connected default)"),
                       "text": st("message"), "thread": st("reply-to/thread id"), "account": st(""), "remember": {"type": "boolean"}}), &["channel", "text"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                notify(&c.runtime, &h, &c.agent.session, &c.args).await
            }),
        ExtTool::new("request_user_input", "connectors",
            "Ask the user 1-3 structured questions with options (multi_select allowed); waits for the answers. Use only for facts or choices only the user has.",
            obj(json!({"questions": {"type": "array", "maxItems": 3, "items": {"type": "object", "properties": {
                "question": st(""), "header": st("short key"), "multi_select": {"type": "boolean"},
                "options": {"type": "array", "items": {"type": "object", "properties": {"label": st(""), "description": st("")}, "required": ["label"]}}},
                "required": ["question"]}}}), &["questions"]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                ask(&c.runtime, &h, &c.agent.session, &c.args).await
            }).root_only(),
        ExtTool::new("subscribe_webhook", "connectors",
            "Create (or list/delete) an inbound webhook that wakes this session: source github|slack|telegram|generic, optional event filter. \
             The signing secret is shown to the user, not to you.",
            obj(json!({"action": {"type": "string", "enum": ["create", "list", "delete"]}, "name": st("webhook name"),
                       "source": {"type": "string", "enum": ["github", "slack", "telegram", "generic"]},
                       "events": {"type": "array", "items": {"type": "string"}}, "prompt": st("what to do when it fires")}), &[]),
            |c: ExtCall| async move {
                let h = hub(&c.runtime);
                subscribe(&c.runtime, &h, &c.agent.session, &c.args)
            }).root_only(),
    ]
}

async fn data_call(h: &Hub, id: &str, provider: &str, account: &str, tool: &str, args: &Map<String, Value>, auth: &Auth) -> Result<String, String> {
    let m = h.manifest(provider).ok_or("provider manifest missing")?.clone();
    let acc = h.store_lock().account(id, (!account.is_empty()).then_some(account));
    let needs_key = matches!(auth, Auth::Form { .. });
    let acc = match acc {
        Some(a) => a,
        None if !needs_key => h.store_lock().upsert_account(id, "default", "", ConnState::Connected, None)?,
        None => return Err(format!("{id} is DISCONNECTED: call connect_connector first")),
    };
    match acc.state {
        ConnState::QuotaExhausted => return Err(format!("{id} is QUOTA_EXHAUSTED until <t:{}>; try later or another account", acc.quota_reset_at.unwrap_or(0))),
        ConnState::Outdated | ConnState::Disconnected if needs_key => return Err(format!("{id} is {}: call connect_connector", acc.state.as_str())),
        _ => {}
    }
    let key = acc.credential.as_deref().and_then(|h2| h.vault.field(h2, "api_key"));
    if let Err(e) = super::premium::count_call(&h.dir, id, &acc.id, m.per_day) {
        let _ = h.store_lock().set_state(id, &acc.id, ConnState::QuotaExhausted, &e, Some(86_400 - super::store::now() % 86_400));
        return Err(e);
    }
    match super::premium::call(&m, tool, args, key.as_deref()).await {
        super::premium::Outcome::Ok(t) => Ok(t),
        super::premium::Outcome::Quota(e) => {
            let _ = h.store_lock().set_state(id, &acc.id, ConnState::QuotaExhausted, &e, Some(3600));
            Err(format!("{e}; {id} is QUOTA_EXHAUSTED"))
        }
        super::premium::Outcome::Auth(e) => {
            let _ = h.store_lock().set_state(id, &acc.id, ConnState::Outdated, &e, None);
            Err(format!("{e}; {id} is OUTDATED, reconnect with connect_connector"))
        }
        super::premium::Outcome::Err(e) => Err(e),
    }
}

fn subscribe(r: &Arc<Runtime>, h: &Hub, session: &str, a: &Map<String, Value>) -> Result<String, String> {
    let base = super::base_url(r);
    match s(a, "action") {
        "list" => Ok(h.hooks.list().iter().map(|x| format!("{} [{}] events={:?} -> {}/v1/connectors/hooks/{}", x.name, x.source, x.events, base, x.name))
            .collect::<Vec<_>>().join("\n")),
        "delete" => {
            let _ = h.vault.delete(&super::questions::hook_secret_handle(s(a, "name")));
            Ok(if h.hooks.remove(s(a, "name")) { "deleted".into() } else { "no such webhook".into() })
        }
        _ => {
            let name = super::super::memory::slug(s(a, "name"));
            let source = if s(a, "source").is_empty() { "generic" } else { s(a, "source") };
            let events = a.get("events").and_then(Value::as_array).map(|e| e.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            h.hooks.add(super::webhooks::Subscription { name: name.clone(), source: source.into(), events, session: session.into(),
                                                        prompt: s(a, "prompt").into(), created_at: super::store::now() })?;
            let secret = format!("{}", uuid::Uuid::new_v4().simple());
            h.vault.put(&super::questions::hook_secret_handle(&name), std::collections::BTreeMap::from([("secret".to_string(), secret.clone())]))?;
            super::super::redact::register_secret(&secret);
            let url = format!("{base}/v1/connectors/hooks/{name}");
            let how = match source {
                "github" => "GitHub: repo Settings > Webhooks > Add webhook, content type application/json, paste the secret.",
                "slack" => "Slack: use this as the Event Subscriptions request URL; the secret is the app's signing secret (replace it with yours via the form if needed).",
                "telegram" => "Telegram: setWebhook with this URL and secret_token set to the secret.",
                _ => "Send POST requests with header X-Arcmate-Token: <secret> or X-Signature-256: sha256=<hmac>.",
            };
            // the secret goes to the user only (not into the tool result)
            r.post(session, "webhook_secret", &format!("Webhook {name} URL: {url}\nSecret: {secret}\n{how}"), &[]);
            Ok(format!("webhook {name} ({source}) created at {url}; the secret and setup steps were shown to the user. It wakes this session when it fires."))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_valid_and_lines_concise() {
        let t = all();
        assert_eq!(t.len(), 8);
        for x in &t {
            assert_eq!(x.parameters["type"], "object");
            assert!(x.description.len() < 300, "{} description too long", x.name);
        }
        let total: usize = t.iter().map(|x| x.parameters.to_string().len() + x.description.len()).sum();
        assert!(total < 5000, "schemas stay small: {total}");
        let h = Hub::open(std::env::temp_dir().join(format!("arcmate-tools-{}", uuid::Uuid::new_v4())));
        h.store_lock().upsert_account("alpha_vantage", "work", "", ConnState::Connected, None).unwrap();
        h.store_lock().upsert_account("alpha_vantage", "personal", "", ConnState::QuotaExhausted, None).unwrap();
        let d = discovery(&h, "stock market", 3);
        assert!(d.contains("alpha_vantage [data] CONNECTED") && d.contains("work*(CONNECTED), personal(QUOTA_EXHAUSTED)"), "{d}");
    }

    #[tokio::test]
    async fn data_connector_states_and_quota() {
        let h = Hub::open(std::env::temp_dir().join(format!("arcmate-data-{}", uuid::Uuid::new_v4())));
        let auth = h.store_lock().def("alpha_vantage").unwrap().auth.clone();
        let e = data_call(&h, "alpha_vantage", "alpha_vantage", "", "quote", &Map::new(), &auth).await.unwrap_err();
        assert!(e.contains("DISCONNECTED"), "{e}");
        h.store_lock().upsert_account("alpha_vantage", "default", "", ConnState::QuotaExhausted, None).unwrap();
        h.store_lock().set_state("alpha_vantage", "default", ConnState::QuotaExhausted, "429", Some(500)).unwrap();
        let e = data_call(&h, "alpha_vantage", "alpha_vantage", "", "quote", &Map::new(), &auth).await.unwrap_err();
        assert!(e.contains("QUOTA_EXHAUSTED"), "{e}");
    }
}
