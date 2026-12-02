//! P0-D (2026-11-28): the remote MCP transports for the MCP client (mcp.rs). Written from the MCP specification
//! (modelcontextprotocol.io, "Transports", protocol 2025-06-18, the version mcp.rs negotiates; and 2024-11-05 for the
//! old HTTP+SSE transport) and the Claude Code MCP docs (docs/reference/anthropic-raw/inv/raw/CC-20261125/mcp.md:83-109).
//! No code was copied.
//!
//! Streamable HTTP (2025-06-18):
//!  - every client message is a new POST to the endpoint, with `Accept: application/json, text/event-stream`; the
//!    answer to a request is either one JSON object or an SSE stream whose events carry JSON-RPC messages, and "the
//!    client MUST support both these cases"; a notification or response the server accepts gets 202;
//!  - a `Mcp-Session-Id` returned with the InitializeResult is sent on every later request; a 404 for a request that
//!    carried it means the session ended, and the client "MUST start a new session by sending a new InitializeRequest";
//!    at the end the client "SHOULD send an HTTP DELETE" with the header (a 405 answer is accepted);
//!  - `MCP-Protocol-Version: <negotiated version>` on every request after initialization;
//!  - requests the server sends inside a stream are answered by POST (only ping is served, as on stdio).
//!
//! Old HTTP+SSE (2024-11-05) and the switch to it: when the POSTed InitializeRequest fails with a 4xx, GET the URL
//! expecting an SSE stream whose first event is `endpoint`; from then on POST every message to that URI and read the
//! server's messages as SSE `message` events. Claude Code: "tries the HTTP transport first and switches to SSE when the
//! server doesn't accept it" (mcp.md:97); `type: "sse"` goes to the old transport directly.
//! Not done here: the optional GET stream for server-initiated messages, Last-Event-ID resumption, WebSocket.
//! 2026-11-28 M1: OAuth (mcp_oauth.rs): `Authorization: Bearer` on every request (MCP authorization, "Token
//! Requirements"); a 401 is refreshed and retried once, else the server needs sign-in; a 403 insufficient_scope names
//! the scope (mcp.md:1076-1085, 1257); a 401 / 403 to the POSTed initialize is not the old-transport switch.

use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Pending = Arc<Mutex<HashMap<i64, tokio::sync::oneshot::Sender<Value>>>>;

/// CC2-10-104: one JSON body or one SSE event over 16 MiB stops the reading and fails the request.
pub const MAX_MESSAGE: usize = 16 * 1024 * 1024;

fn too_big() -> String {
    format!("the server's answer is over 16 MiB ({MAX_MESSAGE} bytes) in one JSON body or SSE event, so reading stopped and \
             the request failed (servers should page large results)")
}

/// The body of a JSON answer, failing past MAX_MESSAGE (CC2-10-104).
pub(crate) async fn read_capped(resp: reqwest::Response, cap: usize) -> Result<Vec<u8>, String> {
    use futures_util::StreamExt;
    if resp.content_length().is_some_and(|n| n as usize > cap) {
        return Err(too_big());
    }
    let mut out = vec![];
    let mut st = resp.bytes_stream();
    while let Some(c) = st.next().await {
        let c = c.map_err(|e| format!("the answer was cut: {e}"))?;
        if out.len() + c.len() > cap {
            return Err(too_big());
        }
        out.extend_from_slice(&c);
    }
    Ok(out)
}

pub(crate) fn client() -> &'static reqwest::Client {
    static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    // W016-23, W006-31: a redirect is not followed, so headers that hold secrets never go to another host (the 3xx is
    // reported as the server's answer)
    C.get_or_init(|| reqwest::Client::builder().connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none()).build().unwrap_or_default())
}

/// One SSE event: (event name, data); data lines joined with "\n" (WHATWG server-sent events).
#[derive(Default)]
pub struct SseParser {
    buf: String,
    event: String,
    data: Vec<String>,
}

impl SseParser {
    /// CC2-10-104: the bytes of the event being read (its data so far and the unfinished line).
    pub fn pending_len(&self) -> usize {
        self.buf.len() + self.data.iter().map(|d| d.len() + 1).sum::<usize>()
    }

    /// CC2-10-104: feed, failing when one event is over `cap`.
    pub fn feed_capped(&mut self, chunk: &str, cap: usize) -> Result<Vec<(String, String)>, String> {
        let ev = self.feed(chunk);
        if self.pending_len() > cap || ev.iter().any(|(_, d)| d.len() > cap) {
            return Err(too_big());
        }
        Ok(ev)
    }

    pub fn feed(&mut self, chunk: &str) -> Vec<(String, String)> {
        self.buf.push_str(chunk);
        let mut out = vec![];
        while let Some(i) = self.buf.find('\n') {
            let line: String = self.buf[..i].trim_end_matches('\r').to_string();
            self.buf.drain(..=i);
            if line.is_empty() {
                if !self.data.is_empty() {
                    let ev = if self.event.is_empty() { "message".to_string() } else { std::mem::take(&mut self.event) };
                    out.push((ev, self.data.join("\n")));
                }
                self.event.clear();
                self.data.clear();
            } else if let Some(v) = line.strip_prefix("data:") {
                self.data.push(v.strip_prefix(' ').unwrap_or(v).to_string());
            } else if let Some(v) = line.strip_prefix("event:") {
                self.event = v.trim().to_string();
            }
        }
        out
    }
}

enum Mode {
    Streamable,
    /// the old transport: the POST endpoint from the `endpoint` event
    Legacy(String),
}

pub struct HttpConn {
    pub url: String,
    headers: BTreeMap<String, String>,
    session: Mutex<Option<String>>,
    protocol: Mutex<Option<String>>,
    mode: Mutex<Mode>,
    pending: Pending,
    next: AtomicI64,
    pub alive: Arc<AtomicBool>,
    reader: Mutex<Option<tokio::task::JoinHandle<()>>>,
    init_params: Mutex<Value>,
    /// M1: the OAuth access token sent as `Authorization: Bearer` (never logged)
    auth: Mutex<Option<String>>,
    /// M1: set for a server that signs in with OAuth (no Authorization header of its own)
    oauth: Option<OAuthLink>,
    /// M1: the WWW-Authenticate value of the last 401 / 403
    challenge: Mutex<Option<String>>,
}

/// M1: what a connection needs to refresh its token and flag "needs sign-in".
pub struct OAuthLink {
    pub settings: Arc<crate::config::Settings>,
    pub server: String,
}

/// The host (lowercase, no brackets) and port of a URL; the port defaults to 80 / 443 by scheme.
/// P3-07: parses via reqwest::Url and rejects backslash authority confusion or userinfo (`@`).
pub fn url_host_port(url: &str) -> (String, Option<u16>) {
    if url.contains('\\') {
        return (String::new(), None);
    }
    let Ok(u) = reqwest::Url::parse(url) else {
        return (String::new(), None);
    };
    if !matches!(u.scheme(), "http" | "https") || !u.username().is_empty() || u.password().is_some() {
        return (String::new(), None);
    }
    let host = u.host_str().unwrap_or("").trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    (host, u.port_or_known_default())
}

/// CC2-10-18: errors name a server by scheme://host:port only (never the path or query, where a key may sit).
fn origin(url: &str) -> String {
    crate::mcp::url_origin(url)
}

/// A local server (loopback) that offline mode still allows.
pub fn is_local(url: &str) -> bool {
    let (host, _) = url_host_port(url);
    matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1") || host.ends_with(".localhost")
}

/// SEC-8: resolve and validate a legacy SSE `endpoint` event URL against the server's base URL.
/// Enforces strict same-origin (scheme, host, port) and rejects userinfo, backslashes, or cross-origin SSRF.
pub(crate) fn validate_legacy_endpoint(base: &str, endpoint: &str) -> Result<String, String> {
    let ep = endpoint.trim();
    if ep.is_empty() || ep.contains('\\') || ep.chars().any(|c| c.is_control()) {
        return Err("legacy SSE endpoint is empty or contains invalid characters".into());
    }
    let base_u = reqwest::Url::parse(base).map_err(|e| format!("invalid MCP base URL: {e}"))?;
    let resolved = base_u.join(ep).map_err(|e| format!("invalid legacy SSE endpoint: {e}"))?;
    if !matches!(resolved.scheme(), "http" | "https") {
        return Err(format!("legacy SSE endpoint scheme {:?} is not allowed", resolved.scheme()));
    }
    if !resolved.username().is_empty() || resolved.password().is_some() {
        return Err("legacy SSE endpoint must not contain userinfo".into());
    }
    let same_scheme = resolved.scheme().eq_ignore_ascii_case(base_u.scheme());
    let same_host = resolved.host_str().map(|h| h.to_ascii_lowercase()) == base_u.host_str().map(|h| h.to_ascii_lowercase());
    let same_port = resolved.port_or_known_default() == base_u.port_or_known_default();
    if !(same_scheme && same_host && same_port) {
        return Err(format!(
            "legacy SSE endpoint origin {} does not match MCP server origin {} (cross-origin endpoint refused)",
            origin(resolved.as_str()),
            origin(base)
        ));
    }
    if !is_local(base) {
        if let Some(why) = crate::netguard::url_private_or_local(resolved.as_str()) {
            return Err(format!("legacy SSE endpoint refused by netguard: {why}"));
        }
    }
    Ok(resolved.to_string())
}

impl HttpConn {
    pub fn new(url: &str, headers: BTreeMap<String, String>, legacy_only: bool) -> Arc<Self> {
        Self::with_oauth(url, headers, legacy_only, None, None)
    }

    /// M1: a connection that sends `token` and refreshes it through `oauth`.
    pub fn with_oauth(url: &str, headers: BTreeMap<String, String>, legacy_only: bool, oauth: Option<OAuthLink>, token: Option<String>) -> Arc<Self> {
        Arc::new(Self { url: url.to_string(), headers, session: Mutex::new(None), protocol: Mutex::new(None),
                        mode: Mutex::new(if legacy_only { Mode::Legacy(String::new()) } else { Mode::Streamable }),
                        pending: Arc::new(Mutex::new(HashMap::new())), next: AtomicI64::new(1),
                        alive: Arc::new(AtomicBool::new(true)), reader: Mutex::new(None), init_params: Mutex::new(Value::Null),
                        auth: Mutex::new(token), oauth, challenge: Mutex::new(None) })
    }

    /// M1: whether a token is being sent.
    pub fn has_token(&self) -> bool {
        self.auth.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some()
    }

    /// The configured headers plus the OAuth Bearer token ("authorization MUST be included in every HTTP request").
    fn with_auth(&self, mut r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        for (k, v) in &self.headers {
            r = r.header(k, v);
        }
        if let Some(t) = self.auth.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            r = r.header("Authorization", format!("Bearer {t}"));
        }
        r
    }

    /// M1: a 401 / 403 of an OAuth server: refreshed, retry once (Some(Ok)), or the "needs sign-in" error (Some(Err)).
    async fn auth_failure(&self, e: &str, refreshed: &mut bool) -> Option<Result<(), String>> {
        let link = self.oauth.as_ref()?;
        let ch = self.challenge.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or_default();
        let c = crate::mcp_oauth::parse_challenge(&ch);
        if e.starts_with("HTTP 403") {
            // mcp.md:1257: 403 insufficient_scope fails the call with the scope the server asks for; mcp.md:1059: a
            // 403 to a server not signed in to flags it too
            if c.get("error").map(String::as_str) != Some("insufficient_scope") && self.has_token() {
                return None;
            }
            let txt = if self.has_token() { crate::mcp_oauth::needs_scope_text(&link.server, c.get("scope").map(String::as_str).unwrap_or("")) }
                      else { format!("{} (the server answered HTTP 403)", crate::mcp_oauth::needs_auth_text(&link.server)) };
            crate::mcp_oauth::mark_needs_auth(&link.settings, &self.url, Some(&txt));
            return Some(Err(txt));
        }
        if !e.starts_with("HTTP 401") {
            return None;
        }
        let seen = self.auth.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if !*refreshed && seen.is_some() {
            *refreshed = true;
            // mcp.md:1078: a stored login with a refresh token is refreshed and the request retried once
            if let Ok(t) = crate::mcp_oauth::refresh(&link.settings, &self.url, &self.headers, seen.as_deref()).await {
                *self.auth.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(t);
                return Some(Ok(()));
            }
        }
        let txt = format!("{} (the server answered HTTP 401)", crate::mcp_oauth::needs_auth_text(&link.server));
        crate::mcp_oauth::mark_needs_auth(&link.settings, &self.url, Some(&txt));
        Some(Err(txt))
    }

    fn note_challenge(&self, resp: &reqwest::Response) {
        if matches!(resp.status().as_u16(), 401 | 403) {
            *self.challenge.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = resp.headers().get("www-authenticate").and_then(|v| v.to_str().ok()).map(str::to_string);
        }
    }

    fn post_req(&self, to: &str, body: &Value) -> reqwest::RequestBuilder {
        let mut r = self.with_auth(client().post(to).header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream").body(body.to_string()));
        if let Some(sid) = self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            r = r.header("Mcp-Session-Id", sid);
        }
        if let Some(p) = self.protocol.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
            r = r.header("MCP-Protocol-Version", p);
        }
        r
    }

    fn legacy_endpoint(&self) -> Option<String> {
        match &*self.mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner) {
            Mode::Legacy(e) => Some(e.clone()),
            Mode::Streamable => None,
        }
    }

    /// The initialize handshake (request + notifications/initialized); falls back to the old transport on a 4xx.
    pub async fn initialize(self: &Arc<Self>, params: Value, timeout: Duration) -> Result<Value, String> {
        *self.init_params.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = params.clone();
        if self.legacy_endpoint().is_some() {
            self.open_legacy(timeout).await?;
        }
        let r = match self.request("initialize", params.clone(), Some(timeout)).await {
            // M1: 401 / 403 is a sign-in matter (MCP authorization), not the old transport
            Err(e) if e.starts_with("HTTP 4") && !e.starts_with("HTTP 401") && !e.starts_with("HTTP 403")
                && !crate::mcp_oauth::is_needs_auth(&e) && self.legacy_endpoint().is_none() => {
                // 2025-06-18 "Backwards Compatibility": a 4xx to the POSTed InitializeRequest -> try the old transport
                *self.mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Mode::Legacy(String::new());
                self.open_legacy(timeout).await.map_err(|e2| format!("{e}; the old HTTP+SSE transport failed too: {e2}"))?;
                self.request("initialize", params, Some(timeout)).await?
            }
            other => other?,
        };
        let v = r.get("protocolVersion").and_then(Value::as_str).unwrap_or(crate::mcp::PROTOCOL_VERSION).to_string();
        if self.legacy_endpoint().is_none() {
            *self.protocol.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(v);
        }
        self.notify("notifications/initialized", json!({})).await?;
        Ok(r)
    }

    /// GET the SSE stream, wait for its `endpoint` event, then keep reading `message` events in the background.
    async fn open_legacy(self: &Arc<Self>, timeout: Duration) -> Result<(), String> {
        let req = self.with_auth(client().get(&self.url).header("Accept", "text/event-stream"));
        let resp = tokio::time::timeout(timeout, req.send()).await.map_err(|_| "GET timed out".to_string())?
            .map_err(|e| format!("GET {} failed: {}", origin(&self.url), e.without_url()))?; // CC2-10-18
        if resp.status().as_u16() >= 400 {
            self.note_challenge(&resp);
            return Err(format!("HTTP {} to GET {}", resp.status().as_u16(), origin(&self.url)));
        }
        let mut stream = resp.bytes_stream();
        let mut parser = SseParser::default();
        let (tx, rx) = tokio::sync::oneshot::channel::<String>();
        let me = self.clone();
        let handle = tokio::spawn(async move {
            use futures_util::StreamExt;
            let mut tx = Some(tx);
            while let Some(Ok(chunk)) = stream.next().await {
                // CC2-10-104: an event over 16 MiB ends the stream, which fails the calls waiting on it
                let Ok(events) = parser.feed_capped(&String::from_utf8_lossy(&chunk), MAX_MESSAGE) else { break };
                for (ev, data) in events {
                    if ev == "endpoint" {
                        if let Some(t) = tx.take() {
                            let _ = t.send(data.trim().to_string());
                        }
                    } else if ev == "message" {
                        if let Ok(v) = serde_json::from_str::<Value>(&data) {
                            me.dispatch(v).await;
                        }
                    }
                }
            }
            me.alive.store(false, Ordering::SeqCst);
            me.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        });
        *self.reader.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(handle);
        let ep = tokio::time::timeout(timeout, rx).await.map_err(|_| "no `endpoint` event on the SSE stream".to_string())?
            .map_err(|_| "the SSE stream closed before its `endpoint` event".to_string())?;
        let validated = match validate_legacy_endpoint(&self.url, &ep) {
            Ok(u) => u,
            Err(e) => {
                if let Some(h) = self.reader.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
                    h.abort();
                }
                return Err(e);
            }
        };
        *self.mode.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Mode::Legacy(validated);
        Ok(())
    }

    /// A message from the server: a response wakes its request; a request gets ping answered, others "not supported".
    async fn dispatch(&self, m: Value) {
        crate::mcp::note_progress(&m); // CC2-10-39
        let id = m.get("id").cloned().filter(|i| !i.is_null());
        if let Some(method) = m.get("method").and_then(Value::as_str) {
            if let Some(id) = id {
                let reply = if method == "ping" { json!({"jsonrpc": "2.0", "id": id, "result": {}}) }
                    else { json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("{method} is not supported by this client")}}) };
                let _ = self.send_no_reply(&reply).await;
            }
            return;
        }
        if let Some(k) = id.and_then(|i| i.as_i64().or_else(|| i.as_str().and_then(|s| s.parse().ok()))) {
            if let Some(tx) = self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&k) {
                let _ = tx.send(m);
            }
        }
    }

    /// POST a notification or a response: 202 (or any 2xx) is success.
    async fn send_no_reply(&self, body: &Value) -> Result<(), String> {
        let to = self.legacy_endpoint().unwrap_or_else(|| self.url.clone());
        let r = self.post_req(&to, body).send().await.map_err(|e| format!("POST {} failed: {}", origin(&to), e.without_url()))?; // CC2-10-18
        let st = r.status().as_u16();
        if st >= 400 {
            return Err(format!("HTTP {st} from {}", origin(&to)));
        }
        Ok(())
    }

    pub async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        self.send_no_reply(&json!({"jsonrpc": "2.0", "method": method, "params": params})).await
    }

    pub async fn request(self: &Arc<Self>, method: &str, params: Value, timeout: Option<Duration>) -> Result<Value, String> {
        self.request_idle(method, params, timeout, None, None).await
    }

    /// request() with the idle window of mcp::await_active (CC2-10-39; `token` = the call's progressToken).
    pub async fn request_idle(self: &Arc<Self>, method: &str, params: Value, timeout: Option<Duration>, idle: Option<Duration>,
                              token: Option<&str>) -> Result<Value, String> {
        let mut renewed = false;
        let mut refreshed = false;
        loop {
            let id = self.next.fetch_add(1, Ordering::SeqCst);
            let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params.clone()});
            let fut = self.request_once(id, &msg);
            let r = match crate::mcp::await_active(fut, timeout, idle, token).await {
                Ok(r) => r,
                Err(w) => {
                    self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id);
                    let _ = self.notify("notifications/cancelled", json!({"requestId": id, "reason": w.reason()})).await;
                    return Err(w.message(method));
                }
            };
            match r {
                // 2025-06-18: a 404 to a request that carried Mcp-Session-Id = the session ended -> a new session
                Err(e) if e.starts_with("HTTP 404") && method != "initialize" && !renewed && self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some() => {
                    renewed = true;
                    *self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    *self.protocol.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
                    let p = self.init_params.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
                    Box::pin(self.initialize(p, timeout.unwrap_or(Duration::from_secs(30)))).await?;
                }
                Err(e) if e.starts_with("HTTP 401") || e.starts_with("HTTP 403") => match self.auth_failure(&e, &mut refreshed).await {
                    Some(Ok(())) => continue,
                    Some(Err(t)) => return Err(t),
                    None => return Err(e),
                },
                Err(e) => return Err(e),
                Ok(v) => {
                    if let Some(e) = v.get("error") {
                        let code = e.get("code").map(|c| c.to_string()).unwrap_or_default();
                        return Err(format!("MCP error {code}: {}", e.get("message").and_then(Value::as_str).unwrap_or("(no message)")));
                    }
                    return Ok(v.get("result").cloned().unwrap_or(Value::Null));
                }
            }
        }
    }

    async fn request_once(&self, id: i64, msg: &Value) -> Result<Value, String> {
        if let Some(ep) = self.legacy_endpoint() {
            // old transport: the answer comes on the SSE stream
            let (tx, rx) = tokio::sync::oneshot::channel();
            self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id, tx);
            if let Err(e) = self.send_no_reply(msg).await {
                self.pending.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&id);
                return Err(e);
            }
            let _ = ep;
            // W005-6: the outcome is unknown
            return rx.await.map_err(|_| format!("the MCP server closed the SSE stream before it answered; {}", crate::mcp::OUTCOME_UNKNOWN));
        }
        let resp = self.post_req(&self.url, msg).send().await.map_err(|e| format!("POST {} failed: {}", origin(&self.url), e.without_url()))?; // CC2-10-18
        let st = resp.status().as_u16();
        if st >= 400 {
            self.note_challenge(&resp);
            // P3-12: cap error body reads to 8 KiB instead of unbounded resp.text()
            let raw = read_capped(resp, 8192).await.unwrap_or_default();
            let t: String = String::from_utf8_lossy(&raw).chars().take(300).collect();
            return Err(format!("HTTP {st} from {}: {}", origin(&self.url), crate::applog::redact_secrets(&t)));
        }
        if msg.get("method").and_then(Value::as_str) == Some("initialize") {
            if let Some(sid) = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) {
                *self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(sid.to_string());
            }
        }
        let ctype = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
        if ctype.starts_with("text/event-stream") {
            use futures_util::StreamExt;
            let mut stream = resp.bytes_stream();
            let mut parser = SseParser::default();
            while let Some(chunk) = stream.next().await {
                let chunk = chunk.map_err(|e| format!("the SSE answer was cut: {e}; {}", crate::mcp::OUTCOME_UNKNOWN))?;
                for (_, data) in parser.feed_capped(&String::from_utf8_lossy(&chunk), MAX_MESSAGE)? {
                    let Ok(v) = serde_json::from_str::<Value>(&data) else { continue };
                    for m in if let Value::Array(a) = v { a } else { vec![v] } {
                        if m.get("method").is_none() && m.get("id").and_then(Value::as_i64) == Some(id) {
                            return Ok(m);
                        }
                        self.dispatch(m).await;
                    }
                }
            }
            return Err(format!("the SSE answer ended without the response; {}", crate::mcp::OUTCOME_UNKNOWN));
        }
        let body = read_capped(resp, MAX_MESSAGE).await?;
        let v: Value = serde_json::from_slice(&body).map_err(|e| format!("the answer is not JSON: {e}"))?;
        let msgs = if let Value::Array(a) = v { a } else { vec![v] };
        for m in msgs {
            if m.get("method").is_none() && m.get("id").and_then(Value::as_i64) == Some(id) {
                return Ok(m);
            }
        }
        Err("the answer did not hold the response to the request".into())
    }

    /// End the session: DELETE with Mcp-Session-Id (a 405 is fine), and stop the old transport's stream.
    pub fn stop(self: &Arc<Self>) {
        self.alive.store(false, Ordering::SeqCst);
        if let Some(h) = self.reader.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            h.abort();
        }
        let sid = self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
        if let (Some(sid), Ok(rt)) = (sid, tokio::runtime::Handle::try_current()) {
            let req = self.with_auth(client().delete(&self.url).header("Mcp-Session-Id", sid));
            rt.spawn(async move {
                let _ = tokio::time::timeout(Duration::from_secs(5), req.send()).await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sse_events_and_urls() {
        let mut p = SseParser::default();
        assert!(p.feed("event: endpoint\ndata: /msg?s=1\n").is_empty());
        assert_eq!(p.feed("\ndata: {\"a\":1}\r\n\r\n"), vec![("endpoint".to_string(), "/msg?s=1".to_string()),
                                                          ("message".to_string(), "{\"a\":1}".to_string())]);
        assert_eq!(validate_legacy_endpoint("http://h:9/sse", "/messages?x=1").unwrap(), "http://h:9/messages?x=1");
        assert_eq!(validate_legacy_endpoint("http://h/a/sse", "msg").unwrap(), "http://h/a/msg");
        assert!(validate_legacy_endpoint("http://h/sse", "https://o/m").is_err());
        assert!(is_local("http://127.0.0.1:8123/mcp") && is_local("http://localhost/mcp") && is_local("http://[::1]:1/m"));
        assert!(!is_local("https://mcp.example.com/sse") && !is_local("http://localhost.evil.com/"));
    }

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Read one HTTP request (head + Content-Length body).
    async fn read_req(s: &mut tokio::net::TcpStream) -> (String, String) {
        let (mut buf, mut tmp) = (vec![], [0u8; 16384]);
        loop {
            let n = s.read(&mut tmp).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
            let t = String::from_utf8_lossy(&buf).to_string();
            if let Some(i) = t.find("\r\n\r\n") {
                let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")
                    .map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                if buf.len() >= i + 4 + len {
                    return (t[..i].to_string(), t[i + 4..].to_string());
                }
            }
        }
        (String::from_utf8_lossy(&buf).to_string(), String::new())
    }

    fn resp(status: &str, ctype: &str, extra: &str, body: &str) -> String {
        format!("HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    }

    fn header(low: &str, name: &str) -> String {
        low.lines().find_map(|l| l.strip_prefix(name).map(|v| v.trim().to_string())).unwrap_or_default()
    }

    /// A Streamable HTTP server: JSON for initialize (with a session id), SSE for tools/list (a ping first), JSON for
    /// tools/call; the session "ends" once (404) so the client must initialize again.
    async fn streamable_stub(log: Arc<Mutex<Vec<String>>>) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", l.local_addr().unwrap());
        let ended = Arc::new(AtomicBool::new(false));
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let (log, ended) = (log.clone(), ended.clone());
                tokio::spawn(async move {
                    let (head, body) = read_req(&mut s).await;
                    let low = head.to_lowercase();
                    let (sid, pv) = (header(&low, "mcp-session-id:"), header(&low, "mcp-protocol-version:"));
                    let verb = head.split(' ').next().unwrap_or("").to_string();
                    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                    let m = v["method"].as_str().unwrap_or("").to_string();
                    let accept = low.contains("accept: application/json, text/event-stream");
                    log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(format!("{verb} {m} sid={sid} pv={pv} accept={accept} xtest={}", header(&low, "x-test:")));
                    let id = v["id"].clone();
                    let out = if verb == "DELETE" {
                        resp("200 OK", "text/plain", "", "")
                    } else if m == "initialize" {
                        let n = if ended.load(Ordering::SeqCst) { "s2" } else { "s1" };
                        resp("200 OK", "application/json", &format!("Mcp-Session-Id: {n}\r\n"),
                             &json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": "2025-06-18", "serverInfo": {"name": "stub"}}}).to_string())
                    } else if v.get("id").is_none() || v.get("result").is_some() {
                        resp("202 Accepted", "text/plain", "", "")
                    } else if m == "tools/call" && sid == "s1" && !ended.swap(true, Ordering::SeqCst) {
                        resp("404 Not Found", "text/plain", "", "")
                    } else if m == "tools/list" {
                        let ev1 = json!({"jsonrpc": "2.0", "id": 900, "method": "ping"});
                        let ev2 = json!({"jsonrpc": "2.0", "id": id, "result": {"tools": [{"name": "echo", "inputSchema": {"type": "object"}}]}});
                        resp("200 OK", "text/event-stream", "", &format!("data: {ev1}\n\nevent: message\ndata: {ev2}\n\n"))
                    } else {
                        resp("200 OK", "application/json", "",
                             &json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": format!("ok {sid}")}]}}).to_string())
                    };
                    let _ = s.write_all(out.as_bytes()).await;
                });
            }
        });
        url
    }

    fn http_cfg(url: &str, transport: &str) -> crate::mcp::ServerConfig {
        crate::mcp::ServerConfig { name: "remote".into(), prefix: "remote".into(), scope: crate::mcp::Scope::User,
            command: String::new(), args: vec![], env: BTreeMap::new(), timeout_ms: None, warnings: vec![], plugin: None,
            transport: transport.into(), url: url.into(), headers: BTreeMap::from([("X-Test".to_string(), "1".to_string())]),
            raw: serde_json::Value::Null }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn streamable_http_json_sse_session_and_renewal() {
        let log = Arc::new(Mutex::new(vec![]));
        let url = streamable_stub(log.clone()).await;
        let s = crate::config::Settings::default();
        let st = crate::mcp::McpClient::start(&http_cfg(&url, "http"), std::path::Path::new("."), &s).await.unwrap();
        assert_eq!(st.tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), ["mcp__remote__echo"]);
        // the first call meets the ended session (404): a new initialize, then the call again with the new id
        let r = st.client.request("tools/call", json!({"name": "echo", "arguments": {}}), Some(Duration::from_secs(5))).await.unwrap();
        assert_eq!(r["content"][0]["text"], "ok s2");
        st.client.stop();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let log = log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        assert!(log[0].starts_with("POST initialize sid= pv= accept=true xtest=1"), "{log:?}");
        assert!(log.iter().any(|l| l.starts_with("POST notifications/initialized sid=s1 pv=2025-06-18")), "{log:?}");
        assert!(log.iter().any(|l| l.starts_with("POST tools/list sid=s1 pv=2025-06-18")), "{log:?}");
        assert!(log.iter().any(|l| l.starts_with("POST  sid=s1")), "the ping inside the SSE answer was answered: {log:?}");
        assert_eq!(log.iter().filter(|l| l.starts_with("POST initialize sid= ")).count(), 2, "{log:?}");
        assert!(log.iter().any(|l| l.starts_with("DELETE  sid=s2")), "the session is ended with DELETE: {log:?}");
    }

    /// The old HTTP+SSE transport: POST initialize gets 405, so the client GETs the stream, takes the `endpoint` event
    /// and POSTs there; answers come back as `message` events.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn falls_back_to_the_old_sse_transport() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/sse", l.local_addr().unwrap());
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let rx = Arc::new(tokio::sync::Mutex::new(Some(rx)));
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let (tx, rx) = (tx.clone(), rx.clone());
                tokio::spawn(async move {
                    let (head, body) = read_req(&mut s).await;
                    let first = head.lines().next().unwrap_or("").to_string();
                    if first.starts_with("GET") {
                        let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\nevent: endpoint\ndata: /messages?session=7\n\n").await;
                        let Some(mut rx) = rx.lock().await.take() else { return };
                        while let Some(m) = rx.recv().await {
                            if s.write_all(format!("event: message\ndata: {m}\n\n").as_bytes()).await.is_err() {
                                break;
                            }
                        }
                    } else if first.starts_with("POST /sse") {
                        let _ = s.write_all(resp("405 Method Not Allowed", "text/plain", "", "").as_bytes()).await;
                    } else {
                        let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                        let _ = s.write_all(resp("202 Accepted", "text/plain", "", "").as_bytes()).await;
                        if !v["id"].is_null() && v.get("method").is_some() {
                            let result = match v["method"].as_str().unwrap_or("") {
                                "initialize" => json!({"protocolVersion": "2024-11-05", "serverInfo": {"name": "old"}}),
                                "tools/list" => json!({"tools": [{"name": "old_tool"}]}),
                                _ => json!({"content": [{"type": "text", "text": "old ok"}]}),
                            };
                            let _ = tx.send(json!({"jsonrpc": "2.0", "id": v["id"], "result": result}).to_string());
                        }
                    }
                });
            }
        });
        let s = crate::config::Settings::default();
        let st = crate::mcp::McpClient::start(&http_cfg(&url, "http"), std::path::Path::new("."), &s).await.unwrap();
        assert_eq!(st.tools[0].name, "mcp__remote__old_tool");
        let r = st.client.request("tools/call", json!({"name": "old_tool"}), Some(Duration::from_secs(5))).await.unwrap();
        assert_eq!(r["content"][0]["text"], "old ok");
        st.client.stop();
    }

    #[tokio::test]
    async fn offline_mode_reaches_only_this_computer() {
        let s = crate::config::Settings { offline_mode: true, ..Default::default() };
        let e = crate::mcp::McpClient::start(&http_cfg("https://mcp.example.com/mcp", "http"), std::path::Path::new("."), &s).await.err().unwrap();
        assert!(e.contains("offline"), "{e}");
        // mcp.md:83: a url with no type is reported, not run
        let e = crate::mcp::parse_entry("x", &json!({"url": "http://localhost/mcp"}), crate::mcp::Scope::User, "x", &|_| None).err().unwrap();
        assert!(e.contains("has a \"url\" but no \"type\""), "{e}");
        let c = crate::mcp::parse_entry("x", &json!({"type": "sse", "url": "http://localhost:${P:-9}/sse",
                                                     "headers": {"Authorization": "Bearer ${T:-k}"}}),
                                        crate::mcp::Scope::User, "x", &|_| None).unwrap();
        assert_eq!((c.transport.as_str(), c.url.as_str(), c.headers["Authorization"].as_str()), ("sse", "http://localhost:9/sse", "Bearer k"));
    }

    /// What the scripted stub sends for one request.
    enum Reply {
        Full(String),
        /// keep the connection open and send nothing
        Hang,
        /// an SSE answer: head, then (delay ms, chunk) pieces
        Sse(Vec<(u64, String)>),
    }

    /// A stub whose answer comes from `f(verb, message, n-th time this verb + method was seen)`.
    async fn scripted(f: impl Fn(&str, &Value, usize) -> Reply + Send + Sync + 'static) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", l.local_addr().unwrap());
        let f = Arc::new(f);
        let seen: Arc<Mutex<HashMap<String, usize>>> = Arc::default();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let (f, seen) = (f.clone(), seen.clone());
                tokio::spawn(async move {
                    let (head, body) = read_req(&mut s).await;
                    let verb = head.split(' ').next().unwrap_or("").to_string();
                    let v: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                    let key = format!("{verb} {}", v["method"].as_str().unwrap_or(""));
                    let n = {
                        let mut g = seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        let e = g.entry(key).or_insert(0);
                        *e += 1;
                        *e
                    };
                    match f(&verb, &v, n) {
                        Reply::Full(t) => {
                            let _ = s.write_all(t.as_bytes()).await;
                        }
                        Reply::Hang => tokio::time::sleep(Duration::from_secs(30)).await,
                        Reply::Sse(parts) => {
                            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await;
                            for (ms, c) in parts {
                                tokio::time::sleep(Duration::from_millis(ms)).await;
                                if s.write_all(c.as_bytes()).await.is_err() {
                                    return;
                                }
                            }
                        }
                    }
                });
            }
        });
        url
    }

    /// The usual answers: initialize, 202 for notifications, a one-tool tools/list.
    fn basic(verb: &str, v: &Value) -> Option<Reply> {
        let id = v["id"].clone();
        if verb == "DELETE" || v.get("id").is_none() {
            return Some(Reply::Full(resp("202 Accepted", "text/plain", "", "")));
        }
        let result = match v["method"].as_str().unwrap_or("") {
            "initialize" => json!({"protocolVersion": "2025-06-18", "serverInfo": {"name": "s"}}),
            "tools/list" => json!({"tools": [{"name": "t"}]}),
            _ => return None,
        };
        Some(Reply::Full(resp("200 OK", "application/json", "", &json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string())))
    }

    /// CC2-10-29, CC2-10-31: 503 twice on initialize and once on tools/list, then OK: the server connects. W047-15:
    /// a 401 is not retried and the error names an authentication failure; nothing listening is a connection failure.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn first_connect_and_discovery_retry_transient_errors() {
        let url = scripted(|verb, v, n| {
            let m = v["method"].as_str().unwrap_or("");
            if (m == "initialize" && n <= 2) || (m == "tools/list" && n == 1) {
                return Reply::Full(resp("503 Service Unavailable", "text/plain", "", "busy"));
            }
            basic(verb, v).unwrap_or(Reply::Full(resp("500 Internal Server Error", "text/plain", "", "")))
        }).await;
        let s = crate::config::Settings::default();
        let st = crate::mcp::McpClient::start(&http_cfg(&url, "http"), std::path::Path::new("."), &s).await.unwrap();
        assert_eq!(st.tools[0].name, "mcp__remote__t");
        st.client.stop();

        let count = Arc::new(Mutex::new(0usize));
        let c2 = count.clone();
        let url = scripted(move |_, v, _| {
            if v["method"] == "initialize" {
                *c2.lock().unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
            }
            Reply::Full(resp("401 Unauthorized", "text/plain", "", "no"))
        }).await;
        // M1, mcp.md:1059: a server with no Authorization header of its own that answers 401 needs sign-in; with a
        // configured Authorization header the same 401 is a failed connection (mcp.md:1074)
        let mut s2 = crate::config::Settings::default();
        let tmp = std::env::temp_dir().join(format!("arc-http-{}", uuid::Uuid::new_v4().simple()));
        s2.paths.data_dir = tmp.display().to_string();
        let e = crate::mcp::McpClient::start(&http_cfg(&url, "http"), std::path::Path::new("."), &s2).await.err().unwrap();
        assert!(e.starts_with("remote needs you to sign in: Settings > Connectors") && e.contains("HTTP 401"), "{e}");
        assert_eq!(*count.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 1, "a 401 is not retried");
        assert_eq!(crate::mcp_oauth::status(&s2, &url)["needs_auth"], true);
        let mut with_header = http_cfg(&url, "http");
        with_header.headers.insert("Authorization".into(), "Bearer k".into());
        let e = crate::mcp::McpClient::start(&with_header, std::path::Path::new("."), &s2).await.err().unwrap();
        assert!(e.starts_with("authentication failed") && e.contains("HTTP 401"), "{e}");
        assert_eq!(*count.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 2, "a 401 is not retried");
        let _ = std::fs::remove_dir_all(&tmp);
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}/mcp", l.local_addr().unwrap())
        };
        let e = crate::mcp::McpClient::start(&http_cfg(&dead, "http"), std::path::Path::new("."), &s).await.err().unwrap();
        assert!(e.starts_with("connection failed"), "{e}");
    }

    /// CC2-10-39 over HTTP: no answer and no progress -> cancelled at the idle window; progress events for the call's
    /// progressToken inside the SSE answer keep it alive. CC2-10-104: a JSON body over 16 MiB fails the request.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn http_idle_timeout_progress_and_size_cap() {
        let url = scripted(|verb, v, _| {
            if let Some(r) = basic(verb, v) {
                return r;
            }
            let id = v["id"].clone();
            match v.pointer("/params/arguments/mode").and_then(Value::as_str).unwrap_or("") {
                "hang" => Reply::Hang,
                "big" => Reply::Full(resp("200 OK", "application/json", "", &json!({"jsonrpc": "2.0", "id": id,
                    "result": {"content": [{"type": "text", "text": "x".repeat(MAX_MESSAGE + 10)}]}}).to_string())),
                _ => {
                    let tok = v.pointer("/params/_meta/progressToken").cloned().unwrap_or(Value::Null);
                    let mut parts: Vec<(u64, String)> = (1..=8).map(|i| (150, format!("data: {}\n\n",
                        json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": tok, "progress": i}})))).collect();
                    parts.push((150, format!("data: {}\n\n", json!({"jsonrpc": "2.0", "id": id,
                        "result": {"content": [{"type": "text", "text": format!("done {}", tok.is_string())}]}}))));
                    Reply::Sse(parts)
                }
            }
        }).await;
        let s = crate::config::Settings::default();
        let st = crate::mcp::McpClient::start(&http_cfg(&url, "http"), std::path::Path::new("."), &s).await.unwrap();
        let idle = Some(Duration::from_millis(500));
        let t0 = std::time::Instant::now();
        let e = st.client.request_idle("tools/call", json!({"name": "t", "arguments": {"mode": "hang"}}), None, idle).await.unwrap_err();
        assert!(e.contains("idle timeout") && e.contains("unknown"), "{e}");
        assert!(t0.elapsed() < Duration::from_secs(3));
        let t0 = std::time::Instant::now();
        let r = st.client.request_idle("tools/call", json!({"name": "t", "arguments": {"mode": "progress"}}), None, idle).await.unwrap();
        assert_eq!(r["content"][0]["text"], "done true", "the call carried _meta.progressToken");
        assert!(t0.elapsed() >= Duration::from_millis(1200), "it outlived the idle window: {:?}", t0.elapsed());
        let e = st.client.request("tools/call", json!({"name": "t", "arguments": {"mode": "big"}}), Some(Duration::from_secs(20))).await.unwrap_err();
        assert!(e.contains("over 16 MiB"), "{e}");
        st.client.stop();
        // one SSE event over the cap
        let mut p = SseParser::default();
        assert!(p.feed_capped(&format!("data: {}", "y".repeat(64)), 32).is_err());
        assert!(SseParser::default().feed_capped("data: ok\n\n", 32).is_ok());
    }

    /// W047-16: with Web off for the app (sandbox.network false) only a server on this computer is reached; a host in
    /// sandbox.denied_domains is refused.
    #[tokio::test]
    async fn web_off_and_denied_domains_refuse_remote_servers() {
        let mut s = crate::config::Settings { offline_mode: false, ..Default::default() };
        s.sandbox.network = false;
        let e = crate::mcp::McpClient::start(&http_cfg("https://mcp.example.com/mcp", "http"), std::path::Path::new("."), &s).await.err().unwrap();
        assert!(e.contains("Web is off"), "{e}");
        s.sandbox.network = true;
        s.sandbox.denied_domains = vec!["*.example.com".into()];
        let e = crate::mcp::McpClient::start(&http_cfg("https://mcp.example.com/mcp", "http"), std::path::Path::new("."), &s).await.err().unwrap();
        assert!(e.contains("sandbox.denied_domains"), "{e}");
        // P3-07: userinfo (`@`) is rejected; bracketed IPv6 without userinfo parses cleanly.
        assert_eq!(url_host_port("https://u:p@[::1]:8443/x"), (String::new(), None));
        assert_eq!(url_host_port("https://[::1]:8443/x"), ("::1".to_string(), Some(8443)));
        assert_eq!(url_host_port("http://Mcp.Example.com/x"), ("mcp.example.com".to_string(), Some(80)));
    }

    #[test]
    fn sec_8_legacy_endpoint_enforces_same_origin_and_blocks_ssrf() {
        let base = "https://mcp.example.com/sse";
        assert_eq!(validate_legacy_endpoint(base, "/messages?sid=1").unwrap(), "https://mcp.example.com/messages?sid=1");
        assert!(validate_legacy_endpoint(base, "https://evil.example.com/messages").is_err());
        assert!(validate_legacy_endpoint(base, "http://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_legacy_endpoint(base, "https://mcp.example.com\\@evil.com/x").is_err());
        assert!(validate_legacy_endpoint(base, "http://mcp.example.com/messages").is_err());
    }
}
