//! Item 16 and the HTTP side of 15/51/52: structured user questions (web/CLI through the approval gate, chat
//! channels in-thread), the secure credential-entry form (one-time id, 10 min TTL, values go to the vault and never
//! to the model), the OAuth callback, inbound channel messages and webhook delivery.

use super::channels::{Address, Inbound};
use super::store::{Auth, ConnState, FormField};
use super::Hub;
use crate::arcmate::ext::{BoxFut, ExtRequest, ExtResponse};
use crate::arcmate::runtime::Runtime;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

pub const FORM_TTL: u64 = 600;

#[derive(Clone, Debug)]
pub struct Form {
    pub connector: String,
    pub account: String,
    pub fields: Vec<FormField>,
    pub session: String,
    pub created: u64,
    pub purpose: String,
}

#[derive(Default)]
pub struct Forms(Mutex<HashMap<String, Form>>);

impl Forms {
    pub fn create(&self, f: Form) -> String {
        let id = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
        let mut g = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let t = super::store::now();
        g.retain(|_, x| t.saturating_sub(x.created) < FORM_TTL);
        g.insert(id.clone(), f);
        id
    }
    pub fn peek(&self, id: &str) -> Option<Form> {
        let g = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        g.get(id).filter(|f| super::store::now().saturating_sub(f.created) < FORM_TTL).cloned()
    }
    fn take(&self, id: &str) -> Option<Form> {
        let f = self.peek(id)?;
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(id);
        Some(f)
    }
}

/// Sessions waiting for the user's next chat-channel message (a question asked in-channel).
#[derive(Default)]
pub struct Waiting(Mutex<HashMap<String, tokio::sync::oneshot::Sender<String>>>);

/// Ask on a chat channel and wait for the reply in the same chat.
pub async fn ask_channel(hub: &Hub, session: &str, to: &Address, text: &str, timeout_s: u64) -> Result<Option<String>, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    hub.waiting.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(session.to_string(), tx);
    hub.router.send(to, text).await?;
    let r = tokio::time::timeout(std::time::Duration::from_secs(timeout_s), rx).await;
    hub.waiting.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(session);
    Ok(r.ok().and_then(|x| x.ok()))
}

/// Approval requests (core `ask_user` questions, confirmations) raised in a session bound to a chat channel are asked in
/// that chat too, so a Telegram/Slack user can answer them; whichever side answers first wins.
pub async fn approval_bridge(r: Arc<Runtime>, hub: Arc<Hub>) {
    let mut sub = crate::events::bus().subscribe("*", false, 0, None);
    let seen: Arc<Mutex<std::collections::HashSet<String>>> = Default::default();
    let locks: Arc<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = Default::default();
    while let Some(ev) = sub.next().await {
        if ev["type"] != "approval_request" {
            continue;
        }
        let (Some(rid), Some(session)) = (ev["request_id"].as_str(), ev["session"].as_str()) else { continue };
        let Some((text, opts, multi, confirm)) = bridge_text(&ev) else { continue };
        let Some(to) = hub.router.binding(session).filter(|b| b.channel != "web" && b.channel != "cli") else { continue };
        if !seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(rid.to_string()) {
            continue;
        }
        let (r, hub, rid, session) = (r.clone(), hub.clone(), rid.to_string(), session.to_string());
        let lock = locks.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(session.clone()).or_default().clone();
        tokio::spawn(async move {
            let _one_at_a_time = lock.lock().await;
            if !r.gate.pending_for(&session).contains(&rid) {
                return; // answered elsewhere meanwhile
            }
            let Ok(Some(reply)) = ask_channel(&hub, &session, &to, &text, 900).await else { return };
            let v = if confirm { json!(matches!(reply.trim().to_lowercase().as_str(), "yes" | "y" | "ok" | "approve" | "confirm" | "send")) }
                    else { parse_choice(&reply, &opts, multi) };
            if !r.gate.resolve(&rid, v, None) {
                // already answered on another surface: treat the chat reply as a normal message
                let _ = r.user_message(&session, &reply, &[]);
            }
        });
    }
}

/// (chat text, options, multi, is_confirm) for an approval request; None for kinds a chat cannot answer.
pub fn bridge_text(ev: &Value) -> Option<(String, Vec<String>, bool, bool)> {
    let action = ev["action"].as_str().unwrap_or("");
    let details = ev["details"].as_str().unwrap_or("");
    match ev["kind"].as_str()? {
        "question" => {
            let q = json!({"question": if ev["header"].as_str().unwrap_or("").is_empty() { action.to_string() }
                                       else { format!("{}: {action}", ev["header"].as_str().unwrap_or("")) },
                           "options": ev["options"].clone(), "multi_select": ev["multi_select"] == true});
            let (mut t, o, m) = render_question(&q);
            if !details.is_empty() {
                t += &format!("\n{details}");
            }
            Some((t, o, m, false))
        }
        "confirm" => Some((format!("Confirm: {action}{}\nReply yes or no.", if details.is_empty() { String::new() } else { format!("\n{details}") }),
                           vec![], false, true)),
        _ => None,
    }
}

/// The user's reply to a numbered question: option labels (by number or text) or free text.
pub fn parse_choice(reply: &str, options: &[String], multi: bool) -> Value {
    let picks: Vec<String> = reply.split([',', ' ', ';']).filter(|s| !s.trim().is_empty()).filter_map(|p| {
        let p = p.trim();
        p.parse::<usize>().ok().and_then(|n| options.get(n.wrapping_sub(1)).cloned())
            .or_else(|| options.iter().find(|o| o.eq_ignore_ascii_case(p)).cloned())
    }).collect();
    let whole = options.iter().find(|o| o.eq_ignore_ascii_case(reply.trim())).cloned();
    match (whole, picks.is_empty(), multi) {
        (Some(w), _, false) => json!(w),
        (Some(w), _, true) => json!([w]),
        (None, false, true) => json!(picks),
        (None, false, false) if picks.len() == 1 => json!(picks[0]),
        _ => json!(reply.trim()),
    }
}

/// Question text for a chat channel.
pub fn render_question(q: &Value) -> (String, Vec<String>, bool) {
    let opts: Vec<String> = q["options"].as_array().map(|a| a.iter().filter_map(|o| o["label"].as_str().or(o.as_str()).map(String::from)).collect())
        .unwrap_or_default();
    let multi = q["multi_select"] == true;
    let mut t = q["question"].as_str().unwrap_or("").to_string();
    for (i, o) in q["options"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let label = o["label"].as_str().or(o.as_str()).unwrap_or("");
        let d = o["description"].as_str().map(|d| format!(" - {d}")).unwrap_or_default();
        t += &format!("\n{}. {label}{d}", i + 1);
    }
    if !opts.is_empty() {
        t += if multi { "\n(reply with one or more numbers, or your own answer)" } else { "\n(reply with a number, or your own answer)" };
    }
    (t, opts, multi)
}

/// An inbound chat message: answers a waiting question, or becomes a user message in its bound session.
pub fn inbound(r: &Arc<Runtime>, hub: &Hub, m: Inbound) -> Result<String, String> {
    let sid = hub.router.bind(&m.from);
    if let Some(tx) = hub.waiting.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&sid) {
        let _ = tx.send(m.text.clone());
        return Ok(sid);
    }
    let text = if m.user.is_empty() { m.text.clone() } else { format!("[{} via {}] {}", m.user, m.from.channel, m.text) };
    r.user_message(&sid, &text, &[])?;
    Ok(sid)
}

/// Check a saved credential with the service before calling the account connected.
pub async fn validate(hub: &Hub, connector: &str, handle: &str) -> Result<String, String> {
    let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build().unwrap_or_default();
    let f = |k: &str| hub.vault.field(handle, k).unwrap_or_default();
    match connector {
        "telegram" => {
            let v: Value = c.get(format!("{}/bot{}/getMe", hub.telegram_api, f("bot_token"))).send().await.map_err(|e| hub.vault.redact(&e.to_string()))?
                .json().await.unwrap_or(Value::Null);
            if v["ok"] == true { Ok(format!("bot @{}", v["result"]["username"].as_str().unwrap_or("?"))) } else { Err("Telegram rejected the bot token".into()) }
        }
        "slack" => {
            let v: Value = c.post(format!("{}/auth.test", hub.slack_api)).bearer_auth(f("bot_token")).send().await
                .map_err(|e| hub.vault.redact(&e.to_string()))?.json().await.unwrap_or(Value::Null);
            if v["ok"] == true { Ok(format!("workspace {}", v["team"].as_str().unwrap_or("?"))) } else { Err(format!("Slack rejected the token: {}", v["error"])) }
        }
        _ => Ok(String::new()),
    }
}

/// Store a submitted form and mark the account connected (after validation). Returns the note shown to the user.
pub async fn complete_form(r: Option<&Arc<Runtime>>, hub: &Hub, id: &str, values: BTreeMap<String, String>) -> Result<String, String> {
    let form = hub.forms.peek(id).ok_or("This form link is unknown, already used or expired. Ask the assistant again.")?;
    let mut keep = BTreeMap::new();
    for f in &form.fields {
        let v = values.get(&f.name).map(|v| v.trim().to_string()).unwrap_or_default();
        if v.is_empty() {
            return Err(format!("{} is required", if f.label.is_empty() { &f.name } else { &f.label }));
        }
        super::super::redact::register_secret(&v);
        keep.insert(f.name.clone(), v);
    }
    let handle = format!("cred:{}/{}", form.connector, form.account);
    hub.vault.put(&handle, keep)?;
    let checked = match validate(hub, &form.connector, &handle).await {
        Ok(n) => n,
        Err(e) => {
            let _ = hub.store_lock().upsert_account(&form.connector, &form.account, "", ConnState::Outdated, Some(handle.clone()));
            return Err(e);
        }
    };
    hub.forms.take(id);
    let label = if checked.is_empty() { form.account.clone() } else { checked.clone() };
    hub.store_lock().upsert_account(&form.connector, &form.account, &label, ConnState::Connected, Some(handle))?;
    hub.mcp.lock().await.remove(&format!("{}/{}", form.connector, form.account));
    let note = format!("{} is connected (account {}{}).", form.connector, form.account, if checked.is_empty() { String::new() } else { format!(", {checked}") });
    if let Some(r) = r {
        if !form.session.is_empty() {
            let _ = r.deliver(&form.session, "/root", "connectors", "high", "connector", &format!("{note} Continue the task."));
        }
    }
    Ok(note)
}

fn form_page(id: &str, f: &Form) -> String {
    let esc = |s: &str| html_escape::encode_text(s).to_string();
    let inputs: String = f.fields.iter().map(|x| format!(
        "<label>{}<input name=\"{}\" type=\"{}\" autocomplete=\"off\" required></label>", esc(if x.label.is_empty() { &x.name } else { &x.label }),
        esc(&x.name), if x.secret { "password" } else { "text" })).collect();
    format!("<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>Connect {c}</title>\
<style>body{{font-family:system-ui;max-width:28rem;margin:3rem auto;padding:0 1rem;color:#1b1b1b}}label{{display:block;margin:.8rem 0}}\
input{{display:block;width:100%;padding:.5rem;margin-top:.3rem;border:1px solid #999;border-radius:6px}}button{{padding:.6rem 1.2rem;border:0;\
border-radius:6px;background:#1f5f99;color:#fff}}p{{color:#444}}</style></head><body><h2>Connect {c}</h2><p>{p}</p>\
<p>The values are stored on this machine (owner-only, sealed) and are never shown to the assistant.</p>\
<form method=\"post\" action=\"/v1/connectors/forms/{id}\">{inputs}<button type=\"submit\">Save</button></form></body></html>",
            c = esc(&f.connector), p = esc(&f.purpose))
}

fn html(code: u16, body: String) -> ExtResponse {
    ExtResponse::Bytes(code, "text/html; charset=utf-8".into(), body.into_bytes())
}

/// Settings whose OAuth redirect lands on the ArcMate server (`/mcp/oauth/callback` is one of our public paths).
pub fn oauth_settings(r: &Runtime) -> crate::config::Settings {
    let mut s = (*r.base).clone();
    s.host = r.cfg.server.host.clone();
    s.port = r.cfg.server.port as i64;
    s
}

pub fn route(r: Arc<Runtime>, req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
    let seg: Vec<String> = req.segments.clone();
    let seg_s: Vec<&str> = seg.iter().map(|s| s.as_str()).collect();
    let method = req.method.clone();
    let body = req.body.clone();
    let query = req.query.clone();
    let headers = req.headers.clone();
    let ours = matches!(seg_s.as_slice(), ["v1", "connectors", ..] | ["mcp", "oauth", "callback"]);
    if !ours {
        return None;
    }
    Some(Box::pin(async move {
        let hub = super::hub(&r);
        let seg: Vec<&str> = seg.iter().map(|s| s.as_str()).collect();
        match (method.as_str(), seg.as_slice()) {
            ("GET", ["v1", "connectors"]) => ExtResponse::Json(200, json!({"connectors": hub.store_lock().search("", 500),
                "channels": hub.router.names(), "webhooks": hub.hooks.list().iter().map(|s| json!({"name": s.name, "source": s.source,
                "events": s.events, "session": s.session})).collect::<Vec<_>>()})),
            ("POST", ["v1", "connectors", "inbound", channel]) => {
                let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                let m = Inbound { from: Address { channel: channel.to_string(), chat: v["chat"].as_str().unwrap_or("").into(),
                                                  thread: v["thread"].as_str().unwrap_or("").into(), account: v["account"].as_str().unwrap_or("").into() },
                                  user: v["user"].as_str().unwrap_or("").into(), text: v["text"].as_str().unwrap_or("").into() };
                if m.from.chat.is_empty() || m.text.is_empty() {
                    return ExtResponse::Json(400, json!({"error": "chat and text are required"}));
                }
                match inbound(&r, &hub, m) {
                    Ok(sid) => ExtResponse::Json(200, json!({"session": sid})),
                    Err(e) => ExtResponse::Json(400, json!({"error": e})),
                }
            }
            ("GET", ["v1", "connectors", "forms", id]) => match hub.forms.peek(id) {
                Some(f) => html(200, form_page(id, &f)),
                None => html(404, crate::mcp_oauth::callback_page(false, "This form link is unknown, already used or expired.")),
            },
            ("POST", ["v1", "connectors", "forms", id]) => {
                let values: BTreeMap<String, String> = match serde_json::from_slice::<Value>(&body) {
                    Ok(Value::Object(m)) => m.into_iter().map(|(k, v)| (k, v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))).collect(),
                    _ => crate::pyurl::parse_qsl(&String::from_utf8_lossy(&body)).into_iter().collect(),
                };
                let json_body = serde_json::from_slice::<Value>(&body).is_ok();
                match complete_form(Some(&r), &hub, id, values).await {
                    Ok(note) if json_body => ExtResponse::Json(200, json!({"ok": true, "note": note})),
                    Ok(note) => html(200, crate::mcp_oauth::callback_page(true, &format!("{note} You can close this tab."))),
                    Err(e) if json_body => ExtResponse::Json(400, json!({"ok": false, "error": e})),
                    Err(e) => html(400, crate::mcp_oauth::callback_page(false, &e)),
                }
            }
            ("GET", ["mcp", "oauth", "callback"]) => {
                let q: HashMap<String, String> = crate::pyurl::parse_qsl(&query).into_iter().collect();
                let s = oauth_settings(&r);
                match crate::mcp_oauth::finish(&s, &q).await {
                    Ok((server, url)) => {
                        let pending = hub.oauth.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&server);
                        let Some((id, account, session)) = pending else {
                            return html(200, crate::mcp_oauth::callback_page(true, "Signed in. You can close this tab."));
                        };
                        super::mcp_bridge::save_tokens(&hub, &s, &id, &account, &url);
                        let _ = hub.store_lock().upsert_account(&id, &account, "", ConnState::Connected, None);
                        hub.mcp.lock().await.remove(&format!("{id}/{account}"));
                        if !session.is_empty() {
                            let _ = r.deliver(&session, "/root", "connectors", "high", "connector", &format!("{id} is connected (account {account}). Continue the task."));
                        }
                        html(200, crate::mcp_oauth::callback_page(true, &format!("{id} is connected. You can close this tab.")))
                    }
                    Err(e) => html(400, crate::mcp_oauth::callback_page(false, &e)),
                }
            }
            ("POST", ["v1", "connectors", "hooks", name]) => webhook(&r, &hub, name, &headers, &body),
            _ => ExtResponse::Json(404, json!({"error": "no such connectors route"})),
        }
    }))
}

pub fn hook_secret_handle(name: &str) -> String {
    format!("cred:hook/{name}")
}

fn webhook(r: &Arc<Runtime>, hub: &Hub, name: &str, headers: &[(String, String)], body: &[u8]) -> ExtResponse {
    let Some(sub) = hub.hooks.get(name) else { return ExtResponse::Json(404, json!({"error": "unknown webhook"})) };
    let secret = hub.vault.field(&hook_secret_handle(name), "secret").unwrap_or_default();
    if let Err(e) = super::webhooks::verify(&sub, &secret, headers, body, super::store::now()) {
        r.store.diag("", "webhook_rejected", &format!("{name}: {e}"));
        return ExtResponse::Json(401, json!({"error": e}));
    }
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    match sub.source.as_str() {
        "slack" => {
            let (challenge, msg) = super::channels::slack_event(&v);
            if let Some(c) = challenge {
                return ExtResponse::Bytes(200, "text/plain".into(), c.into_bytes());
            }
            if let Some(m) = msg {
                let _ = inbound(r, hub, m);
            }
            ExtResponse::Json(200, json!({"ok": true}))
        }
        "telegram" => {
            if let Some(m) = super::channels::telegram_update(&v) {
                let _ = inbound(r, hub, m);
            }
            ExtResponse::Json(200, json!({"ok": true}))
        }
        _ => match super::webhooks::handle(&sub, &secret, headers, body, super::store::now()) {
            Ok(Some(t)) => {
                let fired = crate::arcmate::scheduler::fire_event(r, &format!("webhook:{name}"), &t.summary);
                let mut woke = false;
                if !sub.session.is_empty() {
                    woke = r.deliver(&sub.session, "/root", "webhooks", "high", "trigger", &t.mail(&sub.prompt)).is_ok();
                }
                ExtResponse::Json(200, json!({"accepted": true, "event": t.event, "automations_fired": fired, "woke_session": woke}))
            }
            Ok(None) => ExtResponse::Json(200, json!({"accepted": true, "ignored": true})),
            Err(e) => ExtResponse::Json(401, json!({"error": e})),
        },
    }
}

/// Long-poll every connected Telegram account (when `extensions.connectors.telegram_poll: true`).
pub async fn telegram_poll_loop(r: Arc<Runtime>, hub: Arc<Hub>) {
    let tg = super::channels::Telegram { api: hub.telegram_api.clone(), vault: hub.vault.clone() };
    let mut offsets: HashMap<String, i64> = HashMap::new();
    loop {
        let accounts: Vec<String> = hub.store_lock().recs.get("telegram").map(|r| r.accounts.iter()
            .filter(|a| a.state == ConnState::Connected).map(|a| a.id.clone()).collect()).unwrap_or_default();
        if accounts.is_empty() {
            tokio::time::sleep(std::time::Duration::from_secs(20)).await;
            continue;
        }
        for a in accounts {
            let off = offsets.get(&a).copied().unwrap_or(0);
            match tg.poll(&a, off, 20).await {
                Ok((msgs, next)) => {
                    offsets.insert(a.clone(), next);
                    for m in msgs {
                        let _ = inbound(&r, &hub, m);
                    }
                }
                Err(e) => {
                    if let Some(st) = ConnState::from_error(&e) {
                        let _ = hub.store_lock().set_state("telegram", &a, st, &e, None);
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                }
            }
        }
    }
}

/// Fields of a connector's form (from its Auth).
pub fn form_fields(auth: &Auth) -> Vec<FormField> {
    match auth {
        Auth::Form { fields } => fields.clone(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bridge_renders_questions_and_confirms() {
        let q = json!({"kind": "question", "action": "Beach or hills?", "header": "Trip", "options": ["Beach", "Hills"], "details": ""});
        let (t, o, m, c) = bridge_text(&q).unwrap();
        assert!(t.starts_with("Trip: Beach or hills?\n1. Beach\n2. Hills") && o.len() == 2 && !m && !c, "{t}");
        assert_eq!(parse_choice("2", &o, m), json!("Hills"));
        let (t, _, _, c) = bridge_text(&json!({"kind": "confirm", "action": "send_notification", "details": "to 42"})).unwrap();
        assert!(c && t.contains("to 42") && t.ends_with("yes or no."));
        assert!(bridge_text(&json!({"kind": "plan"})).is_none());
    }

    #[test]
    fn choices_and_rendering() {
        let o = vec!["Daily".to_string(), "Weekly".to_string(), "Never".to_string()];
        assert_eq!(parse_choice("2", &o, false), json!("Weekly"));
        assert_eq!(parse_choice("weekly", &o, false), json!("Weekly"));
        assert_eq!(parse_choice("1, 3", &o, true), json!(["Daily", "Never"]));
        assert_eq!(parse_choice("only on fridays", &o, false), json!("only on fridays"));
        let (t, opts, multi) = render_question(&json!({"question": "How often?", "options": [{"label": "Daily", "description": "9 AM"}, {"label": "Weekly"}]}));
        assert!(t.contains("1. Daily - 9 AM\n2. Weekly") && opts.len() == 2 && !multi, "{t}");
    }

    #[tokio::test]
    async fn credential_form_flow_validates_and_connects() {
        let (base, _seen) = super::super::channels::tests::mock(|path, _| {
            if path.contains("/botGOOD") { json!({"ok": true, "result": {"username": "arc_bot"}}) } else { json!({"ok": false}) }
        }).await;
        let hub = Hub::open_with(std::env::temp_dir().join(format!("arcmate-form-{}", uuid::Uuid::new_v4())), &base, &base);
        let fields = form_fields(&hub.store_lock().def("telegram").unwrap().auth);
        let mk = || Form { connector: "telegram".into(), account: "default".into(), fields: fields.clone(), session: String::new(),
                           created: super::super::store::now(), purpose: "notify".into() };
        let id = hub.forms.create(mk());
        assert!(form_page(&id, &mk()).contains("type=\"password\""));
        // missing field
        assert!(complete_form(None, &hub, &id, BTreeMap::new()).await.is_err());
        // rejected token: account OUTDATED, form still usable
        let bad = BTreeMap::from([("bot_token".to_string(), "BAD:token123".to_string()), ("chat_id".to_string(), "42".to_string())]);
        assert!(complete_form(None, &hub, &id, bad).await.is_err());
        assert_eq!(hub.store_lock().state("telegram"), ConnState::Outdated);
        let good = BTreeMap::from([("bot_token".to_string(), "GOOD:token123".to_string()), ("chat_id".to_string(), "42".to_string())]);
        let note = complete_form(None, &hub, &id, good.clone()).await.unwrap();
        assert!(note.contains("@arc_bot"), "{note}");
        assert_eq!(hub.store_lock().state("telegram"), ConnState::Connected);
        assert!(complete_form(None, &hub, &id, good).await.is_err(), "one-time form");
        assert_eq!(hub.vault.field("cred:telegram/default", "bot_token").as_deref(), Some("GOOD:token123"));
        assert!(!note.contains("GOOD:token123"));
    }
}
