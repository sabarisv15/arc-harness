//! The model gateway: an in-process OpenAI-compatible endpoint on 127.0.0.1 that every ArcMate model call goes
//! through (`/<endpoint id>/<agent tag>/v1/chat/completions`). The harness's LLM client talks to it unchanged.
//! What it adds (items 6, 38, 60): one exact usage ledger booked per call (session/agent from the tag), hard spend
//! caps per endpoint, retries with backoff for 429 / 5xx / network errors, short-lived egress credentials
//! (`credential_handle`), and the Anthropic Messages wire conversion with prompt-cache breakpoints.
//! Behaviour differs only by `protocol` and `caps` flags, never by model name.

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

async fn handle(gw: Arc<Gw>, req: hyper::Request<hyper::body::Incoming>) -> Response<Body> {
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
    let want_stream = body["stream"].as_bool().unwrap_or(false);
    let (session, agent) = match tag.split_once("--") {
        Some((s, a)) => (s.to_string(), format!("/root/{}", a.replace('_', "/"))),
        None if tag == "helper" => (String::new(), "helper".to_string()),
        None => (tag.clone(), "/root".to_string()),
    };
    let fb_body = (!ep.fallback.is_empty()).then(|| body.clone());
    let mut res = call(&gw, &ep, body, &session, &agent).await;
    // fallback model (item 60): an endpoint that stays down after its retries hands the same request to its fallback
    if let (Err((code, m)), Some(b)) = (&res, fb_body) {
        if !matches!(*code, 400 | 402 | 413) {
            if let Some(fb) = gw.models.iter().find(|x| x.id == ep.fallback && x.id != ep.id).cloned() {
                gw.store.diag(&session, "llm_fallback", &format!("{} -> {}: {m}", ep.id, fb.id));
                res = call(&gw, &fb, b, &session, &agent).await;
            }
        }
    }
    match res {
        Err((code, m)) => err(code, &m),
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

/// One non-streamed OpenAI-shaped chat completion through the endpoint, with retries, caps and booking.
async fn call(gw: &Gw, ep: &ModelEndpoint, mut body: Value, session: &str, agent: &str) -> Result<Value, (u16, String)> {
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
    let mut delay = 1.0f64;
    let mut last = (502u16, String::new());
    for attempt in 0..5 {
        let client = client_for(gw, ep).await.map_err(|e| (502, e))?;
        let mut rq = client.post(&url).json(&payload).timeout(Duration::from_secs(600));
        for (k, v) in &headers {
            rq = rq.header(k, v);
        }
        match rq.send().await {
            Ok(r) => {
                let st = r.status().as_u16();
                let text = r.text().await.unwrap_or_default();
                if st < 300 {
                    let v: Value = serde_json::from_str(&text).map_err(|e| (502, format!("upstream sent non-JSON: {e}")))?;
                    let out = if ep.protocol == "anthropic" { from_anthropic(&v) } else { v };
                    book(gw, ep, &out, session, agent);
                    return Ok(out);
                }
                last = (st, format!("upstream HTTP {st}: {}", super::redact::redact(&text.chars().take(600).collect::<String>())));
                if st == 401 || st == 403 || st == 407 {
                    // a short-lived egress credential may have expired: fetch a fresh one and retry once more
                    gw.proxies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&ep.id);
                    if attempt >= 2 {
                        break;
                    }
                } else if !(st == 429 || st >= 500 || st == 408) {
                    break;
                }
            }
            Err(e) => last = (502, format!("upstream unreachable: {}", super::redact::redact(&e.to_string()))),
        }
        tokio::time::sleep(Duration::from_secs_f64(delay)).await;
        delay = (delay * 2.0).min(20.0);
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
    let out = tokio::process::Command::new("pplx").args(["credentials", "run", handle, "--", "printenv", "HTTPS_PROXY"])
        .output().await.map_err(|e| format!("pplx: {e}"))?;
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
                last["content"].as_array_mut().unwrap().extend(blocks);
                return;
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
}
