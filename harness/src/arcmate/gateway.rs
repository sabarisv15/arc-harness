//! The model gateway: an in-process OpenAI-compatible endpoint on 127.0.0.1 that every ArcMate model call goes
//! through (`/<endpoint id>/<agent tag>/v1/chat/completions`). The harness's LLM client talks to it unchanged.
//! What it adds (items 6, 38, 60): one exact usage ledger booked per call (session/agent from the tag), hard spend
//! caps per endpoint, retries with backoff for 429 / 5xx / network errors, short-lived egress credentials
//! (`credential_handle`), and the Anthropic Messages wire conversion with prompt-cache breakpoints.
//! Behaviour differs only by `protocol` and `caps` flags, never by model name.
//! Resilience (S5, `resilience.rs`): full-jitter backoff honouring Retry-After, a per-endpoint circuit breaker, a
//! config-only fallback endpoint (an id, or `auto` = any other endpoint whose caps cover the request), per-attempt
//! timeouts, and panic isolation: a request that panics answers 500 and the gateway keeps serving.

#[path = "resilience.rs"]
pub mod resilience;

use super::config::ModelEndpoint;
use super::http::{self, Body};
use super::store::Store;
use hyper::Response;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

struct Gw {
    models: Vec<ModelEndpoint>,
    store: Arc<Store>,
    /// endpoint id -> (proxy url, fetched at)
    proxies: Mutex<HashMap<String, (String, Instant)>>,
    clients: Mutex<HashMap<String, reqwest::Client>>,
    spend_lock: tokio::sync::Mutex<()>,
}

static GW: OnceLock<Arc<Gw>> = OnceLock::new();
const PROXY_TTL: Duration = Duration::from_secs(9 * 60);

pub async fn start(models: Vec<ModelEndpoint>, _home: PathBuf, store: Arc<Store>) -> Result<String, String> {
    let gw = Arc::new(Gw { models, store, proxies: Mutex::new(HashMap::new()), clients: Mutex::new(HashMap::new()),
                           spend_lock: tokio::sync::Mutex::new(()) });
    let _ = GW.set(gw.clone());
    let l = http::bind("127.0.0.1:0").await?;
    let addr = l.local_addr().map_err(|e| e.to_string())?;
    http::serve(l, Arc::new(move |req| {
        let gw = gw.clone();
        Box::pin(async move { handle(gw, req).await })
    }));
    Ok(format!("http://{addr}"))
}

/// Spent so far on an endpoint (from the persistent ledger).
pub fn spent(model_id: &str) -> f64 {
    GW.get().map(|g| g.store.model_cost(model_id)).unwrap_or(0.0)
}

fn err(status: u16, msg: &str) -> Response<Body> {
    http::json(status, &json!({"error": {"message": msg, "type": "arcmate_gateway"}}))
}

/// Breaker state per endpoint and the retry policy (for `/health`).
pub fn status() -> Value {
    resilience::status()
}

async fn handle(gw: Arc<Gw>, req: hyper::Request<hyper::body::Incoming>) -> Response<Body> {
    // a bug on the provider path must never take the daemon (or this connection) down: run the request in its own
    // task and turn a panic into an error response the turn can report
    let store = gw.store.clone();
    match tokio::spawn(handle_inner(gw, req)).await {
        Ok(r) => r,
        Err(e) => {
            let what = if e.is_panic() { "panicked" } else { "was cancelled" };
            store.diag("", "llm_gateway_panic", &format!("request {what}"));
            err(500, &format!("the model gateway hit an internal error (request {what}); the turn can be retried"))
        }
    }
}

async fn handle_inner(gw: Arc<Gw>, req: hyper::Request<hyper::body::Incoming>) -> Response<Body> {
    let path = req.uri().path().to_string();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    // <ep>/<tag>/v1/chat/completions  |  <ep>/<tag>/v1/models
    if parts.len() < 4 || parts[2] != "v1" {
        return err(404, "not found");
    }
    let (ep_id, tag) = (parts[0].to_string(), parts[1].to_string());
    let Some(ep) = gw.models.iter().find(|m| m.id == ep_id).cloned() else { return err(404, "unknown endpoint") };
    if parts[3] == "models" {
        return http::json(200, &json!({"object": "list", "data": [{"id": ep.model, "object": "model", "max_model_len": ep.caps.max_context}]}));
    }
    if parts[3..] != ["chat", "completions"] {
        return err(404, "not found");
    }
    let Ok((_, b)) = http::body_bytes(req, 64 << 20).await else { return err(400, "body") };
    let Ok(body) = serde_json::from_slice::<Value>(&b) else { return err(400, "body is not JSON") };
    #[cfg(test)]
    if body["__test_panic"] == true {
        panic!("injected provider-path panic");
    }
    let want_stream = body["stream"].as_bool().unwrap_or(false);
    let (session, agent) = match tag.split_once("--") {
        Some((s, a)) => (s.to_string(), format!("/root/{}", a.replace('_', "/"))),
        None if tag == "helper" => (String::new(), "helper".to_string()),
        None => (tag.clone(), "/root".to_string()),
    };
    let fb_body = (!ep.fallback.is_empty()).then(|| body.clone());
    let mut res = call(&gw, &ep, body, &session, &agent).await;
    // fallback (item 60 / S5): an endpoint that stays down after its retries, or whose breaker is open, hands the
    // same request to its configured fallback
    if let (Err((code, m)), Some(b)) = (&res, fb_body) {
        if !matches!(*code, 400 | 402 | 413) {
            if let Some(fb) = pick_fallback(&gw.models, &ep, &b) {
                gw.store.diag(&session, "llm_fallback", &format!("{} -> {}: {m}", ep.id, fb.id));
                res = call(&gw, &fb, b, &session, &agent).await;
            }
        }
    }
    match res {
        Err((code, m)) => {
            let mut r = err(code, &m);
            // an open breaker tells the harness client when the next probe can go out, so its own retry lands then
            if let Some(w) = (code == 503).then(|| resilience::retry_in(&ep.id)).flatten() {
                if let Ok(h) = hyper::header::HeaderValue::from_str(&format!("{}", w.ceil().max(1.0) as u64)) {
                    r.headers_mut().insert(hyper::header::RETRY_AFTER, h);
                }
            }
            r
        }
        Ok(v) if want_stream => {
            let (tx, rx) = tokio::sync::mpsc::channel(8);
            tokio::spawn(async move {
                for f in sse_frames(&v) {
                    if tx.send(f).await.is_err() {
                        break;
                    }
                }
            });
            http::sse(rx)
        }
        Ok(v) => http::json(200, &v),
    }
}

/// What a request needs from an endpoint: tools, images, a rough context size (chars / 4).
fn needs(body: &Value) -> (bool, bool, i64) {
    let tools = body["tools"].as_array().is_some_and(|t| !t.is_empty());
    let msgs = body["messages"].as_array().cloned().unwrap_or_default();
    let vision = msgs.iter().any(|m| m["content"].as_array().is_some_and(|c| c.iter().any(|p| p["type"] == "image_url")));
    let size = body["messages"].to_string().len() as i64 / 4;
    (tools, vision, size)
}

/// The fallback named in config: an endpoint id, or `auto` = the first other endpoint (config order) whose caps
/// cover the request and whose breaker is not open. Never chosen by model name.
pub fn pick_fallback(models: &[ModelEndpoint], ep: &ModelEndpoint, body: &Value) -> Option<ModelEndpoint> {
    let (tools, vision, size) = needs(body);
    let fits = |m: &ModelEndpoint| m.id != ep.id && (!tools || m.caps.tools) && (!vision || m.caps.vision)
        && (m.caps.max_context <= 0 || size < m.caps.max_context);
    if ep.fallback == "auto" {
        return models.iter().filter(|m| fits(m)).find(|m| resilience::state(&m.id) != resilience::State::Open).cloned();
    }
    models.iter().find(|m| m.id == ep.fallback && m.id != ep.id).cloned()
}

/// One upstream attempt's outcome.
enum Try {
    Done(Value),
    /// worth retrying (429, 5xx, connect error, timeout, a cut or garbled response); seconds from Retry-After
    Transient(u16, String, Option<f64>),
    /// the egress credential may have expired
    Auth(u16, String),
    /// the endpoint answered; the request itself is wrong (400, 404, 413 ...)
    Fatal(u16, String),
}

async fn attempt(client: &reqwest::Client, url: &str, payload: &Value, headers: &[(String, String)], ep: &ModelEndpoint,
                 timeout: Duration) -> Try {
    let mut rq = client.post(url).json(payload).timeout(timeout);
    for (k, v) in headers {
        rq = rq.header(k, v);
    }
    let fut = async {
        let r = match rq.send().await {
            Ok(r) => r,
            Err(e) if e.is_timeout() => return Try::Transient(504, format!("no response within {:.0}s", timeout.as_secs_f64()), None),
            Err(e) => return Try::Transient(502, format!("upstream unreachable: {}", super::redact::redact(&e.to_string())), None),
        };
        let st = r.status().as_u16();
        let ra = resilience::retry_after(r.headers().get("retry-after").and_then(|v| v.to_str().ok()), std::time::SystemTime::now());
        let text = match r.text().await {
            Ok(t) => t,
            // the connection dropped (or timed out) while the body was arriving
            Err(e) => return Try::Transient(502, format!("upstream response cut mid-way: {}", super::redact::redact(&e.to_string())), ra),
        };
        let snippet = || super::redact::redact(&text.chars().take(600).collect::<String>());
        if st < 300 {
            return match serde_json::from_str::<Value>(&text) {
                Ok(v) if v.is_object() => Try::Done(if ep.protocol == "anthropic" { from_anthropic(&v) } else { v }),
                _ => Try::Transient(502, format!("upstream sent an incomplete or non-JSON response ({} bytes)", text.len()), ra),
            };
        }
        let m = format!("upstream HTTP {st}: {}", snippet());
        if st == 401 || st == 403 || st == 407 {
            Try::Auth(st, m)
        } else if resilience::transient_status(st) {
            Try::Transient(st, m, ra)
        } else {
            Try::Fatal(st, m)
        }
    };
    // belt and braces: reqwest's timeout covers the body too, this also bounds anything else in the attempt
    match tokio::time::timeout(timeout + Duration::from_millis(250), fut).await {
        Ok(t) => t,
        Err(_) => Try::Transient(504, format!("no response within {:.0}s", timeout.as_secs_f64()), None),
    }
}

/// One non-streamed OpenAI-shaped chat completion through the endpoint, with retries, caps and booking.
async fn call(gw: &Gw, ep: &ModelEndpoint, body: Value, session: &str, agent: &str) -> Result<Value, (u16, String)> {
    call_with(gw, ep, body, session, agent, &resilience::policy()).await
}

async fn call_with(gw: &Gw, ep: &ModelEndpoint, mut body: Value, session: &str, agent: &str, pol: &resilience::Policy)
    -> Result<Value, (u16, String)> {
    if ep.spend_cap_usd > 0.0 {
        let _g = gw.spend_lock.lock().await;
        let s = gw.store.model_cost(&ep.id);
        if s >= ep.spend_cap_usd {
            return Err((402, format!("spend cap reached for {}: ${s:.4} of ${:.2}", ep.id, ep.spend_cap_usd)));
        }
    }
    // a per-task budget (item 38): `cap.<session>` in the kv table, in USD
    if let Some(cap) = gw.store.kv_get(&format!("cap.{session}")).and_then(|c| c.parse::<f64>().ok()) {
        let spent = gw.store.session_cost(session);
        if spent >= cap {
            return Err((402, format!("this task's budget is used up (${spent:.4} of ${cap:.2})")));
        }
    }
    if let Some(o) = body.as_object_mut() {
        o.remove("stream");
        o.remove("stream_options");
        o.insert("model".into(), json!(ep.model));
        if !ep.caps.parallel_tool_calls && o.contains_key("tools") {
            o.insert("parallel_tool_calls".into(), json!(false));
        }
    }
    let (url, payload, headers) = if ep.protocol == "anthropic" {
        let p = to_anthropic(&body, ep);
        let mut h = vec![("anthropic-version".to_string(), "2023-06-01".to_string())];
        let k = ep.api_key();
        if !k.is_empty() {
            h.push(("x-api-key".into(), k));
        }
        (format!("{}/v1/messages", ep.base_url.trim_end_matches('/').trim_end_matches("/v1")), p, h)
    } else {
        let k = ep.api_key();
        let h = if k.is_empty() { vec![] } else { vec![("authorization".to_string(), format!("Bearer {k}"))] };
        (format!("{}/chat/completions", ep.base_url.trim_end_matches('/')), body.clone(), h)
    };
    let started = Instant::now();
    let mut last = (502u16, String::new());
    for n in 0..pol.max_attempts {
        let probe = match resilience::admit(&ep.id) {
            resilience::Admit::Refuse(wait) => {
                if last.1.is_empty() || n > 0 {
                    last = (503, format!("{} is failing (circuit open{}); next try in {wait:.0}s", ep.id,
                                         if last.1.is_empty() { String::new() } else { format!(", last: {}", last.1) }));
                }
                break;
            }
            resilience::Admit::Probe => true,
            resilience::Admit::Go => false,
        };
        let left = pol.total_budget_s - started.elapsed().as_secs_f64();
        if left <= 0.0 {
            if probe {
                resilience::release_probe(&ep.id);
            }
            break;
        }
        let timeout = Duration::from_secs_f64(pol.attempt_timeout_s.min(left).max(0.05));
        let outcome = match client_for(gw, ep).await {
            Ok(client) => attempt(&client, &url, &payload, &headers, ep, timeout).await,
            Err(e) => Try::Transient(502, e, None),
        };
        let retry_after = match outcome {
            Try::Done(out) => {
                resilience::success(&ep.id);
                book(gw, ep, &out, session, agent);
                return Ok(out);
            }
            Try::Fatal(st, m) => {
                // the provider is up; the request is what failed
                resilience::success(&ep.id);
                last = (st, m);
                break;
            }
            Try::Auth(st, m) => {
                if probe {
                    resilience::release_probe(&ep.id);
                }
                // a short-lived egress credential may have expired: fetch a fresh one and retry (twice at most)
                gw.proxies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&ep.id);
                last = (st, m);
                if n >= 2 {
                    break;
                }
                None
            }
            Try::Transient(st, m, ra) => {
                last = (st, m);
                if resilience::failure(&ep.id, &last.1) {
                    gw.store.diag(session, "llm_circuit_open", &format!("{}: {}", ep.id, last.1));
                    break;
                }
                if ra.is_some_and(|r| r > pol.max_retry_after_s) {
                    last.1 = format!("{} (server asks to wait {:.0}s)", last.1, ra.unwrap_or(0.0));
                    break;
                }
                ra
            }
        };
        if n + 1 >= pol.max_attempts {
            break;
        }
        let d = resilience::backoff(pol, n, retry_after);
        if started.elapsed().as_secs_f64() + d.as_secs_f64() >= pol.total_budget_s {
            break;
        }
        tokio::time::sleep(d).await;
    }
    gw.store.diag(session, "llm_error", &format!("{}: {}", ep.id, last.1));
    Err(last)
}

fn book(gw: &Gw, ep: &ModelEndpoint, out: &Value, session: &str, agent: &str) {
    let u = &out["usage"];
    let prompt = u["prompt_tokens"].as_i64().unwrap_or(0);
    let completion = u["completion_tokens"].as_i64().unwrap_or(0);
    let cached = u["prompt_tokens_details"]["cached_tokens"].as_i64().unwrap_or(0);
    let write = u["cache_creation_input_tokens"].as_i64().unwrap_or(0);
    let p = &ep.prices;
    let fresh = (prompt - cached - write).max(0);
    let cost = (fresh as f64 * p.input + cached as f64 * p.cache_read + write as f64 * p.cache_write + completion as f64 * p.output) / 1e6;
    let tc = out["choices"][0]["message"]["tool_calls"].as_array().map(|a| a.len() as i64).unwrap_or(0);
    gw.store.add_call(session, agent, &ep.id, prompt, completion, cached, write, cost, tc);
}

async fn client_for(gw: &Gw, ep: &ModelEndpoint) -> Result<reqwest::Client, String> {
    let proxy = if ep.credential_handle.is_empty() { String::new() } else {
        let cur = gw.proxies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&ep.id).cloned();
        match cur {
            Some((u, t)) if t.elapsed() < PROXY_TTL => u,
            _ => {
                let u = fetch_proxy(&ep.credential_handle).await?;
                gw.proxies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(ep.id.clone(), (u.clone(), Instant::now()));
                u
            }
        }
    };
    let key = format!("{}|{}", ep.id, proxy);
    if let Some(c) = gw.clients.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key) {
        return Ok(c.clone());
    }
    let mut b = reqwest::Client::builder().connect_timeout(Duration::from_secs(20));
    if !proxy.is_empty() {
        b = b.proxy(reqwest::Proxy::all(&proxy).map_err(|e| format!("proxy: {}", super::redact::redact(&e.to_string())))?);
    }
    let c = b.build().map_err(|e| e.to_string())?;
    let mut m = gw.clients.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    m.retain(|k, _| !k.starts_with(&format!("{}|", ep.id)));
    m.insert(key, c.clone());
    Ok(c)
}

/// The egress proxy URL for a platform credential handle (it carries a short-lived token; kept in memory only).
async fn fetch_proxy(handle: &str) -> Result<String, String> {
    let out = super::guard::output_timeout(tokio::process::Command::new("pplx").args(["credentials", "run", handle, "--", "printenv", "HTTPS_PROXY"]), 60)
        .await.map_err(|e| format!("pplx: {e}"))?;
    let u = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || u.is_empty() {
        return Err("could not get an egress credential for this endpoint (pplx credentials run failed)".into());
    }
    super::redact::register_secret(&u);
    Ok(u)
}

/// A plain JSON POST (helper calls into the gateway).
pub async fn post_json(url: &str, key: &str, body: &Value, timeout_s: u64) -> Result<Value, String> {
    let c = reqwest::Client::builder().no_proxy().build().map_err(|e| e.to_string())?;
    let mut rq = c.post(url).json(body).timeout(Duration::from_secs(timeout_s));
    if !key.is_empty() && key != "EMPTY" {
        rq = rq.bearer_auth(key);
    }
    let r = rq.send().await.map_err(|e| e.to_string())?;
    let st = r.status();
    let v: Value = r.json().await.map_err(|e| e.to_string())?;
    if !st.is_success() {
        return Err(v["error"]["message"].as_str().unwrap_or("model call failed").to_string());
    }
    Ok(v)
}

// ------------------------------------------------------------------ OpenAI <-> Anthropic

fn text_of(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

fn parts_to_blocks(c: &Value, vision: bool) -> Vec<Value> {
    match c {
        Value::String(s) if !s.is_empty() => vec![json!({"type": "text", "text": s})],
        Value::Array(a) => a.iter().filter_map(|p| match p["type"].as_str() {
            Some("text") => p["text"].as_str().filter(|t| !t.is_empty()).map(|t| json!({"type": "text", "text": t})),
            Some("image_url") => {
                let u = p["image_url"]["url"].as_str().unwrap_or("");
                if !vision {
                    return Some(json!({"type": "text", "text": "[image omitted: this endpoint has no vision]"}));
                }
                if let Some(rest) = u.strip_prefix("data:") {
                    let (mt, data) = rest.split_once(";base64,")?;
                    Some(json!({"type": "image", "source": {"type": "base64", "media_type": mt, "data": data}}))
                } else {
                    Some(json!({"type": "image", "source": {"type": "url", "url": u}}))
                }
            }
            _ => None,
        }).collect(),
        _ => vec![],
    }
}

pub fn to_anthropic(body: &Value, ep: &ModelEndpoint) -> Value {
    let cache = ep.caps.prompt_cache;
    let mut system: Vec<Value> = vec![];
    let mut msgs: Vec<Value> = vec![];
    let push = |msgs: &mut Vec<Value>, role: &str, blocks: Vec<Value>| {
        if blocks.is_empty() {
            return;
        }
        if let Some(last) = msgs.last_mut() {
            if last["role"] == role {
                if let Some(c) = last["content"].as_array_mut() {
                    c.extend(blocks);
                    return;
                }
            }
        }
        msgs.push(json!({"role": role, "content": blocks}));
    };
    for m in body["messages"].as_array().cloned().unwrap_or_default() {
        match m["role"].as_str().unwrap_or("") {
            "system" | "developer" => {
                let t = text_of(&m["content"]);
                if !t.is_empty() {
                    system.push(json!({"type": "text", "text": t}));
                }
            }
            "user" => push(&mut msgs, "user", parts_to_blocks(&m["content"], ep.caps.vision)),
            "assistant" => {
                let mut blocks = parts_to_blocks(&m["content"], false);
                for tc in m["tool_calls"].as_array().cloned().unwrap_or_default() {
                    let args = tc["function"]["arguments"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok())
                        .filter(|v| v.is_object()).unwrap_or(json!({}));
                    blocks.push(json!({"type": "tool_use", "id": tc["id"], "name": tc["function"]["name"], "input": args}));
                }
                push(&mut msgs, "assistant", blocks);
            }
            "tool" => {
                let content = parts_to_blocks(&m["content"], ep.caps.vision);
                let content = if content.is_empty() { vec![json!({"type": "text", "text": "(empty)"})] } else { content };
                push(&mut msgs, "user", vec![json!({"type": "tool_result", "tool_use_id": m["tool_call_id"], "content": content})]);
            }
            _ => {}
        }
    }
    if msgs.first().is_some_and(|m| m["role"] != "user") {
        msgs.insert(0, json!({"role": "user", "content": [{"type": "text", "text": "(continue)"}]}));
    }
    // cache breakpoints: end of the tools, end of the system prompt, and the newest message (moving tail)
    if cache {
        if let Some(l) = system.last_mut() {
            l["cache_control"] = json!({"type": "ephemeral"});
        }
        if let Some(l) = msgs.last_mut().and_then(|m| m["content"].as_array_mut()).and_then(|c| c.last_mut()) {
            l["cache_control"] = json!({"type": "ephemeral"});
        }
    }
    let max = body["max_tokens"].as_i64().or(body["max_completion_tokens"].as_i64()).unwrap_or(ep.caps.max_output).min(ep.caps.max_output).max(1);
    let mut out = Map::new();
    out.insert("model".into(), json!(ep.model));
    out.insert("max_tokens".into(), json!(max));
    out.insert("messages".into(), json!(msgs));
    if !system.is_empty() {
        out.insert("system".into(), json!(system));
    }
    if let Some(t) = body.get("temperature").filter(|t| t.is_number()) {
        out.insert("temperature".into(), t.clone());
    }
    if let Some(st) = body.get("stop") {
        let v = if st.is_string() { json!([st]) } else { st.clone() };
        out.insert("stop_sequences".into(), v);
    }
    let tools: Vec<Value> = body["tools"].as_array().cloned().unwrap_or_default().into_iter().map(|t| {
        let f = &t["function"];
        json!({"name": f["name"], "description": f["description"].as_str().unwrap_or(""),
               "input_schema": if f["parameters"].is_object() { f["parameters"].clone() } else { json!({"type": "object"}) }})
    }).collect();
    if !tools.is_empty() && ep.caps.tools && body["tool_choice"] != "none" {
        let mut tools = tools;
        if cache {
            if let Some(l) = tools.last_mut() {
                l["cache_control"] = json!({"type": "ephemeral"});
            }
        }
        out.insert("tools".into(), json!(tools));
        let mut tc = match &body["tool_choice"] {
            Value::String(s) if s == "required" => json!({"type": "any"}),
            Value::Object(o) if o.get("type").and_then(|t| t.as_str()) == Some("function") => json!({"type": "tool", "name": o["function"]["name"]}),
            _ => json!({"type": "auto"}),
        };
        if body["parallel_tool_calls"] == false || !ep.caps.parallel_tool_calls {
            tc["disable_parallel_tool_use"] = json!(true);
        }
        out.insert("tool_choice".into(), tc);
    }
    Value::Object(out)
}

pub fn from_anthropic(v: &Value) -> Value {
    let mut text = String::new();
    let mut reasoning = String::new();
    let mut calls = vec![];
    for b in v["content"].as_array().cloned().unwrap_or_default() {
        match b["type"].as_str().unwrap_or("") {
            "text" => text += b["text"].as_str().unwrap_or(""),
            "thinking" => reasoning += b["thinking"].as_str().unwrap_or(""),
            "tool_use" => calls.push(json!({"id": b["id"], "type": "function", "function": {"name": b["name"],
                                             "arguments": b["input"].to_string()}})),
            _ => {}
        }
    }
    let finish = match v["stop_reason"].as_str().unwrap_or("") {
        "tool_use" => "tool_calls",
        "max_tokens" => "length",
        _ => "stop",
    };
    let u = &v["usage"];
    let inp = u["input_tokens"].as_i64().unwrap_or(0);
    let cr = u["cache_read_input_tokens"].as_i64().unwrap_or(0);
    let cw = u["cache_creation_input_tokens"].as_i64().unwrap_or(0);
    let mut msg = json!({"role": "assistant", "content": text});
    if !reasoning.is_empty() {
        msg["reasoning_content"] = json!(reasoning);
    }
    if !calls.is_empty() {
        msg["tool_calls"] = json!(calls);
    }
    json!({"id": v["id"], "object": "chat.completion", "model": v["model"],
           "choices": [{"index": 0, "message": msg, "finish_reason": finish}],
           "usage": {"prompt_tokens": inp + cr + cw, "completion_tokens": u["output_tokens"].as_i64().unwrap_or(0),
                     "total_tokens": inp + cr + cw + u["output_tokens"].as_i64().unwrap_or(0),
                     "prompt_tokens_details": {"cached_tokens": cr}, "cache_creation_input_tokens": cw}})
}

/// A finished completion as an SSE stream (for clients that asked for stream=true).
fn sse_frames(v: &Value) -> Vec<String> {
    let id = v["id"].as_str().unwrap_or("chatcmpl-arcmate").to_string();
    let model = v["model"].clone();
    let ch = &v["choices"][0];
    let msg = &ch["message"];
    let mut out = vec![];
    let frame = |delta: Value, finish: Value| format!("data: {}\n\n", json!({"id": id, "object": "chat.completion.chunk", "model": model,
        "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]}));
    out.push(frame(json!({"role": "assistant", "content": ""}), Value::Null));
    if let Some(r) = msg["reasoning_content"].as_str().filter(|r| !r.is_empty()) {
        out.push(frame(json!({"reasoning_content": r}), Value::Null));
    }
    if let Some(t) = msg["content"].as_str().filter(|t| !t.is_empty()) {
        out.push(frame(json!({"content": t}), Value::Null));
    }
    for (i, tc) in msg["tool_calls"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        out.push(frame(json!({"tool_calls": [{"index": i, "id": tc["id"], "type": "function",
                                              "function": {"name": tc["function"]["name"], "arguments": tc["function"]["arguments"]}}]}), Value::Null));
    }
    out.push(frame(json!({}), ch["finish_reason"].clone()));
    out.push(format!("data: {}\n\n", json!({"id": id, "object": "chat.completion.chunk", "model": model, "choices": [], "usage": v["usage"]})));
    out.push("data: [DONE]\n\n".into());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep() -> ModelEndpoint {
        ModelEndpoint { id: "a".into(), protocol: "anthropic".into(), model: "m".into(), ..Default::default() }
    }

    #[test]
    fn openai_to_anthropic_roundtrip() {
        let body = json!({"messages": [
            {"role": "system", "content": "sys"},
            {"role": "user", "content": "hi"},
            {"role": "assistant", "content": "", "tool_calls": [{"id": "t1", "type": "function", "function": {"name": "bash", "arguments": "{\"cmd\":\"ls\"}"}}]},
            {"role": "tool", "tool_call_id": "t1", "content": "a.txt"},
            {"role": "user", "content": "next"}],
            "tools": [{"type": "function", "function": {"name": "bash", "description": "d", "parameters": {"type": "object"}}}],
            "max_tokens": 99999, "parallel_tool_calls": false});
        let a = to_anthropic(&body, &ep());
        assert_eq!(a["system"][0]["text"], "sys");
        assert_eq!(a["system"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(a["messages"][1]["content"][0]["type"], "tool_use");
        assert_eq!(a["messages"][1]["content"][0]["input"]["cmd"], "ls");
        // the tool result and the next user text merge into one user turn
        assert_eq!(a["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(a["messages"][2]["content"][1]["text"], "next");
        assert_eq!(a["max_tokens"], 16000);
        assert_eq!(a["tool_choice"]["disable_parallel_tool_use"], true);
        assert_eq!(a["tools"][0]["cache_control"]["type"], "ephemeral");
        let r = from_anthropic(&json!({"id": "x", "model": "m", "stop_reason": "tool_use",
            "content": [{"type": "text", "text": "ok"}, {"type": "tool_use", "id": "t2", "name": "read", "input": {"path": "a"}}],
            "usage": {"input_tokens": 10, "cache_read_input_tokens": 100, "cache_creation_input_tokens": 5, "output_tokens": 7}}));
        assert_eq!(r["choices"][0]["finish_reason"], "tool_calls");
        assert_eq!(r["usage"]["prompt_tokens"], 115);
        assert_eq!(r["usage"]["prompt_tokens_details"]["cached_tokens"], 100);
        assert!(sse_frames(&r).last().unwrap().contains("[DONE]"));
    }

    // ---------------------------------------------------------------- fault injection (S5)

    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fake provider: request i gets `script[min(i, len-1)]`: "ok", "429:<retry-after>", "500", "cut", "hang", "400".
    async fn fake(script: Vec<&'static str>) -> (String, Arc<AtomicUsize>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let h2 = hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = l.accept().await else { break };
                let i = h2.fetch_add(1, Ordering::SeqCst);
                let act = script[i.min(script.len() - 1)];
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut buf = vec![0u8; 65536];
                    let mut got = vec![];
                    // read the request head and body (content-length)
                    loop {
                        let n = sock.read(&mut buf).await.unwrap_or(0);
                        if n == 0 { break; }
                        got.extend_from_slice(&buf[..n]);
                        let t = String::from_utf8_lossy(&got).to_string();
                        if let Some(hd) = t.find("\r\n\r\n") {
                            let cl = t[..hd].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                            if got.len() >= hd + 4 + cl { break; }
                        }
                    }
                    let ok = r#"{"id":"x","object":"chat.completion","choices":[{"index":0,"message":{"role":"assistant","content":"pong"},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":1}}"#;
                    let resp = |st: &str, extra: &str, body: &str| format!("HTTP/1.1 {st}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n{extra}connection: close\r\n\r\n{body}", body.len());
                    match act {
                        "ok" => { let _ = sock.write_all(resp("200 OK", "", ok).as_bytes()).await; }
                        "500" => { let _ = sock.write_all(resp("500 Internal Server Error", "", r#"{"error":"boom"}"#).as_bytes()).await; }
                        "400" => { let _ = sock.write_all(resp("400 Bad Request", "", r#"{"error":"bad"}"#).as_bytes()).await; }
                        a if a.starts_with("429") => {
                            let ra = a.split(':').nth(1).map(|s| format!("retry-after: {s}\r\n")).unwrap_or_default();
                            let _ = sock.write_all(resp("429 Too Many Requests", &ra, r#"{"error":"slow down"}"#).as_bytes()).await;
                        }
                        "cut" => {
                            // promise the whole body, send a third of it, drop the connection
                            let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n", ok.len());
                            let _ = sock.write_all(head.as_bytes()).await;
                            let _ = sock.write_all(&ok.as_bytes()[..ok.len() / 3]).await;
                            let _ = sock.flush().await;
                            tokio::time::sleep(Duration::from_millis(50)).await;
                            return;
                        }
                        "hang" => { tokio::time::sleep(Duration::from_secs(3600)).await; }
                        _ => {}
                    }
                    let _ = sock.shutdown().await;
                });
            }
        });
        (url, hits)
    }

    fn gw_for(models: Vec<ModelEndpoint>) -> Gw {
        let dir = std::env::temp_dir().join(format!("arcmate-gw-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Gw { models, store: Arc::new(Store::open(&dir).unwrap()), proxies: Mutex::new(HashMap::new()), clients: Mutex::new(HashMap::new()),
             spend_lock: tokio::sync::Mutex::new(()) }
    }

    fn oep(id: &str, url: &str) -> ModelEndpoint {
        let mut m = ModelEndpoint { id: id.into(), protocol: "openai".into(), base_url: url.into(), model: "m".into(), ..Default::default() };
        m.caps.tools = true;
        m
    }

    fn fast() -> resilience::Policy {
        resilience::Policy { max_attempts: 4, base_delay_s: 0.01, max_delay_s: 0.05, attempt_timeout_s: 0.6, total_budget_s: 10.0,
                             ..Default::default() }
    }

    fn req() -> Value {
        json!({"messages": [{"role": "user", "content": "ping"}]})
    }

    #[tokio::test]
    async fn retries_429_500_and_a_cut_response_then_succeeds() {
        let (url, hits) = fake(vec!["429:0", "500", "cut", "ok"]).await;
        let ep = oep("s5-mixed", &url);
        resilience::reset(&ep.id);
        let gw = gw_for(vec![ep.clone()]);
        let v = call_with(&gw, &ep, req(), "s", "/root", &fast()).await.unwrap();
        assert_eq!(v["choices"][0]["message"]["content"], "pong");
        assert_eq!(hits.load(Ordering::SeqCst), 4, "three transient faults retried");
        assert_eq!(resilience::state(&ep.id), resilience::State::Closed);
        assert_eq!(resilience::status()["endpoints"]["s5-mixed"]["consecutive_failures"], 0, "a success resets the count");
    }

    #[tokio::test]
    async fn honours_retry_after() {
        let (url, hits) = fake(vec!["429:1", "ok"]).await;
        let ep = oep("s5-retry-after", &url);
        resilience::reset(&ep.id);
        let gw = gw_for(vec![ep.clone()]);
        let t = Instant::now();
        call_with(&gw, &ep, req(), "s", "/root", &fast()).await.unwrap();
        assert!(t.elapsed() >= Duration::from_millis(950), "waited for Retry-After: {:?}", t.elapsed());
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        // a Retry-After beyond the policy's limit is not slept on
        let (url, hits) = fake(vec!["429:999", "ok"]).await;
        let ep = oep("s5-retry-after-long", &url);
        resilience::reset(&ep.id);
        let t = Instant::now();
        let e = call_with(&gw, &ep, req(), "s", "/root", &fast()).await.unwrap_err();
        assert!(e.0 == 429 && e.1.contains("wait 999s") && t.elapsed() < Duration::from_secs(2), "{e:?}");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_hang_times_out_and_is_retried() {
        let (url, hits) = fake(vec!["hang", "ok"]).await;
        let ep = oep("s5-hang", &url);
        resilience::reset(&ep.id);
        let gw = gw_for(vec![ep.clone()]);
        let t = Instant::now();
        let v = call_with(&gw, &ep, req(), "s", "/root", &fast()).await.unwrap();
        assert_eq!(v["choices"][0]["message"]["content"], "pong");
        assert!(t.elapsed() >= Duration::from_millis(550) && t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        // all attempts hang: a bounded failure, not a stuck turn
        let (url, _) = fake(vec!["hang"]).await;
        let ep = oep("s5-hang-all", &url);
        resilience::reset(&ep.id);
        let p = resilience::Policy { max_attempts: 2, ..fast() };
        let t = Instant::now();
        let e = call_with(&gw, &ep, req(), "s", "/root", &p).await.unwrap_err();
        assert!(e.0 == 504 && e.1.contains("no response within"), "{e:?}");
        assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
    }

    #[tokio::test]
    async fn client_errors_are_not_retried_and_keep_the_breaker_closed() {
        let (url, hits) = fake(vec!["400"]).await;
        let ep = oep("s5-400", &url);
        resilience::reset(&ep.id);
        let gw = gw_for(vec![ep.clone()]);
        let e = call_with(&gw, &ep, req(), "s", "/root", &fast()).await.unwrap_err();
        assert_eq!(e.0, 400);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(resilience::state(&ep.id), resilience::State::Closed);
    }

    #[tokio::test]
    async fn breaker_opens_then_refuses_fast_and_the_fallback_serves() {
        let (bad, bad_hits) = fake(vec!["500"]).await;
        let (good, good_hits) = fake(vec!["ok"]).await;
        let mut a = oep("s5-primary", &bad);
        a.fallback = "s5-backup".into();
        let b = oep("s5-backup", &good);
        resilience::reset(&a.id);
        resilience::reset(&b.id);
        let gw = gw_for(vec![a.clone(), b.clone()]);
        let th = resilience::policy().fail_threshold as usize;
        let p = resilience::Policy { max_attempts: 20, ..fast() };
        let e = call_with(&gw, &a, req(), "s", "/root", &p).await.unwrap_err();
        assert_eq!(bad_hits.load(Ordering::SeqCst), th, "stops retrying when the breaker opens");
        assert_eq!(resilience::state(&a.id), resilience::State::Open);
        assert_eq!(e.0, 500);
        // open: refused without touching the provider
        let t = Instant::now();
        let e = call_with(&gw, &a, req(), "s", "/root", &p).await.unwrap_err();
        assert!(e.0 == 503 && e.1.contains("circuit open"), "{e:?}");
        assert!(t.elapsed() < Duration::from_millis(200));
        assert_eq!(bad_hits.load(Ordering::SeqCst), th);
        // the gateway's fallback choice (config only) then serves the request
        let fb = pick_fallback(&gw.models, &a, &req()).unwrap();
        assert_eq!(fb.id, "s5-backup");
        let v = call_with(&gw, &fb, req(), "s", "/root", &p).await.unwrap();
        assert_eq!(v["choices"][0]["message"]["content"], "pong");
        assert_eq!(good_hits.load(Ordering::SeqCst), 1);
        let st = status();
        assert_eq!(st["endpoints"]["s5-primary"]["state"], "open");
        assert!(st["endpoints"]["s5-primary"]["retry_in_s"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn auto_fallback_is_capability_based() {
        let mut a = oep("p", "http://x");
        a.fallback = "auto".into();
        let mut no_tools = oep("n", "http://x");
        no_tools.caps.tools = false;
        let mut small = oep("s", "http://x");
        small.caps.max_context = 10;
        let ok = oep("k", "http://x");
        let models = vec![a.clone(), no_tools, small, ok];
        let with_tools = json!({"messages": [{"role": "user", "content": "x".repeat(200)}], "tools": [{"type": "function"}]});
        assert_eq!(pick_fallback(&models, &a, &with_tools).unwrap().id, "k", "skips no-tools and too-small endpoints");
        assert_eq!(pick_fallback(&models, &a, &json!({"messages": []})).unwrap().id, "n", "plain chat: first other endpoint");
        let mut none = a.clone();
        none.fallback = String::new();
        assert!(pick_fallback(&models, &none, &with_tools).is_none(), "no fallback unless configured");
    }

    #[tokio::test]
    async fn through_the_http_gateway_panics_answer_500_open_breakers_fall_back_and_it_keeps_serving() {
        let (good, good_hits) = fake(vec!["ok"]).await;
        let mut a = oep("s5-http-primary", "http://127.0.0.1:9/v1");
        a.fallback = "s5-http-backup".into();
        let b = oep("s5-http-backup", &good);
        resilience::reset(&a.id);
        resilience::reset(&b.id);
        let dir = std::env::temp_dir().join(format!("arcmate-gw-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Arc::new(Store::open(&dir).unwrap());
        let base = start(vec![a.clone(), b.clone()], dir.clone(), store.clone()).await.unwrap();
        let c = reqwest::Client::builder().no_proxy().build().unwrap();
        let post = |ep: &str, body: Value| c.post(format!("{base}/{ep}/sess--x/v1/chat/completions")).json(&body).send();
        // 1. a panic on the provider path: an error response, not a dead daemon
        let mut bad = req();
        bad["__test_panic"] = json!(true);
        let r = post("s5-http-backup", bad).await.unwrap();
        assert_eq!(r.status().as_u16(), 500);
        assert!(r.text().await.unwrap().contains("internal error"));
        assert!(store.diagnostics(50).iter().any(|d| d.to_string().contains("llm_gateway_panic")));
        // 2. still serving, streaming included
        let r = post("s5-http-backup", json!({"messages": [{"role": "user", "content": "ping"}], "stream": true})).await.unwrap();
        assert_eq!(r.status().as_u16(), 200);
        assert!(r.text().await.unwrap().contains("[DONE]"));
        // 3. the primary's breaker is open: the request goes to the configured fallback without touching the primary
        for _ in 0..resilience::policy().fail_threshold {
            resilience::failure(&a.id, "test");
        }
        let r = post("s5-http-primary", req()).await.unwrap();
        assert_eq!(r.status().as_u16(), 200);
        let v: Value = r.json().await.unwrap();
        assert_eq!(v["choices"][0]["message"]["content"], "pong");
        assert_eq!(good_hits.load(Ordering::SeqCst), 2);
        assert!(store.diagnostics(50).iter().any(|d| d.to_string().contains("llm_fallback")));
        assert_eq!(status()["endpoints"]["s5-http-primary"]["state"], "open");
        // 4. no fallback configured: a fast 503 with Retry-After = the time to the next probe
        let mut lone = oep("s5-http-lone", "http://127.0.0.1:9/v1");
        lone.fallback = String::new();
        resilience::reset(&lone.id);
        for _ in 0..resilience::policy().fail_threshold {
            resilience::failure(&lone.id, "test");
        }
        let base2 = start(vec![lone], dir.clone(), store.clone()).await.unwrap();
        let r = c.post(format!("{base2}/s5-http-lone/sess--x/v1/chat/completions")).json(&req()).send().await.unwrap();
        assert_eq!(r.status().as_u16(), 503);
        let ra: u64 = r.headers()["retry-after"].to_str().unwrap().parse().unwrap();
        assert!(ra >= 1 && ra as f64 <= resilience::policy().cooldown_s + 1.0, "{ra}");
    }
}
