//! Pure-Rust native port of `tools/model-adapter/adapter.py`.
//!
//! Translates between Anthropic Messages (`/v1/messages`) and OpenAI Chat Completions
//! (`/v1/chat/completions`) with:
//! - Strict loopback `Host` header validation (`SEC-16`).
//! - Optional constant-time Bearer / `x-api-key` authentication (`SEC-16`).
//! - Hard 20 MiB request body cap (`413`).
//! - Bounded concurrency semaphore and exponential backoff with jitter on 429/502/503/504 (`M-11`).
//! - Per-conversation bounded LRU thinking/signature cache (`AD-01`) preventing cross-session leaks
//!   and unbounded memory growth.

use bytes::Bytes;
use futures_util::StreamExt;
use http_body_util::{combinators::BoxBody, BodyExt, Full, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::{HeaderMap, Method, Request, Response};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::convert::Infallible;
use std::hash::Hash;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Semaphore};
use uuid::Uuid;

pub type Body = BoxBody<Bytes, Infallible>;
pub const DEFAULT_MAX_BODY_BYTES: usize = 20 * 1024 * 1024;
pub const DEFAULT_MAX_CONCURRENCY: usize = 16;
pub const DEFAULT_CACHE_CAPACITY: usize = 2048;
const MAX_RETRIES: u32 = 3;

#[derive(Debug, Clone)]
pub struct AdapterConfig {
    pub bind_host: String,
    pub port: u16,
    pub upstream_base_url: String,
    pub upstream_api_key: String,
    pub default_model: String,
    pub adapter_api_key: Option<String>,
    pub max_body_bytes: usize,
    pub max_concurrency: usize,
}

impl AdapterConfig {
    pub fn from_env(settings: &crate::config::Settings) -> Self {
        let bind_host = std::env::var("ADAPTER_HOST")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "127.0.0.1".into());
        let port = std::env::var("ADAPTER_PORT")
            .ok()
            .and_then(|s| s.trim().parse::<u16>().ok())
            .unwrap_or(18100);
        let upstream_base_url = std::env::var("ADAPTER_UPSTREAM_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| settings.llm.base_url.trim_end_matches('/').to_string());
        let upstream_api_key = std::env::var("ADAPTER_UPSTREAM_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| settings.llm.api_key.clone());
        let default_model = std::env::var("ADAPTER_DEFAULT_MODEL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| settings.llm.model.clone());
        let adapter_api_key = std::env::var("ADAPTER_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let max_body_bytes = std::env::var("ADAPTER_MAX_BODY_BYTES")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(DEFAULT_MAX_BODY_BYTES);
        let max_concurrency = std::env::var("ADAPTER_MAX_CONCURRENT")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(DEFAULT_MAX_CONCURRENCY);

        Self {
            bind_host,
            port,
            upstream_base_url,
            upstream_api_key,
            default_model,
            adapter_api_key,
            max_body_bytes,
            max_concurrency,
        }
    }
}

// ------------------------------------------------------------------ Bounded LRU Cache (AD-01)

/// Generic bounded LRU map preventing unbounded growth and cross-conversation leaks (`AD-01`).
#[derive(Debug, Clone)]
pub struct BoundedLru<K, V> {
    capacity: usize,
    order: VecDeque<K>,
    map: HashMap<K, V>,
}

impl<K: Eq + Hash + Clone, V> BoundedLru<K, V> {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            order: VecDeque::with_capacity(cap),
            map: HashMap::with_capacity(cap),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn clear(&mut self) {
        self.order.clear();
        self.map.clear();
    }

    fn touch(&mut self, key: &K) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.clone());
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        if self.map.contains_key(key) {
            self.touch(key);
            self.map.get(key)
        } else {
            None
        }
    }

    pub fn insert(&mut self, key: K, value: V) {
        if self.map.contains_key(&key) {
            self.map.insert(key.clone(), value);
            self.touch(&key);
            return;
        }
        while self.map.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }
}

/// Conversation-scoped thinking/signature cache: `(conv_key, tool_use_id) -> thinking blocks`.
pub type ThinkingCache = BoundedLru<(String, String), Vec<Value>>;

// ------------------------------------------------------------------ Security & Retry Helpers

/// Strict loopback Host header validator rejecting `[::1]evil.com` and missing/invalid hosts (`SEC-16`).
pub fn is_loopback_host(host: &str) -> bool {
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return false;
    }
    static LOOPBACK_RE: OnceLock<Regex> = OnceLock::new();
    let re = LOOPBACK_RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:localhost|127\.0\.0\.1|\[::1\])(?::(\d{1,5}))?$").unwrap()
    });
    let Some(caps) = re.captures(host) else {
        return false;
    };
    if let Some(port_m) = caps.get(1) {
        let Ok(port) = port_m.as_str().parse::<u32>() else {
            return false;
        };
        if port == 0 || port > 65535 {
            return false;
        }
    }
    true
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Validate optional Bearer or `x-api-key` header using constant-time comparison (`SEC-16`).
pub fn check_auth(headers: &HeaderMap, expected_key: Option<&str>) -> bool {
    let Some(expected) = expected_key.map(str::trim).filter(|s| !s.is_empty()) else {
        return true;
    };
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        let trimmed = auth.trim();
        if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("bearer ") {
            let tok = trimmed[7..].trim();
            if constant_time_eq(tok.as_bytes(), expected.as_bytes()) {
                return true;
            }
        }
    }
    if let Some(xkey) = headers.get("x-api-key").and_then(|v| v.to_str().ok()) {
        if constant_time_eq(xkey.trim().as_bytes(), expected.as_bytes()) {
            return true;
        }
    }
    false
}

/// Returns true for transient upstream HTTP statuses eligible for retry (`M-11`).
pub fn is_retryable_status(status: u16) -> bool {
    matches!(status, 429 | 502 | 503 | 504)
}

/// Exponential backoff with deterministic/jittered delay in milliseconds (`M-11`).
pub fn retry_backoff_ms(attempt: u32, retry_after_secs: Option<f64>) -> u64 {
    if let Some(ra) = retry_after_secs {
        if ra.is_finite() && ra > 0.0 {
            return (ra.clamp(0.1, 30.0) * 1000.0) as u64;
        }
    }
    let base_ms = 500u64.saturating_mul(1u64 << attempt.min(5));
    let jitter_ms = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis() as u64)
        .unwrap_or(137))
        % 400;
    (base_ms + jitter_ms).min(15_000)
}

fn derive_conv_key(req: &Value, headers: &HeaderMap) -> String {
    if let Some(sid) = headers
        .get("x-session-id")
        .or_else(|| headers.get("x-conversation-id"))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return format!("hdr:{}", &sid[..sid.len().min(128)]);
    }
    if let Some(sid) = req
        .get("metadata")
        .and_then(|m| m.get("session_id").or_else(|| m.get("user_id")))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return format!("meta:{}", &sid[..sid.len().min(128)]);
    }
    if let Some(u) = req.get("user").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        return format!("usr:{}", &u[..u.len().min(128)]);
    }
    let sys = req
        .get("system")
        .map(|v| v.to_string())
        .unwrap_or_default();
    let first_msg = req
        .get("messages")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .map(|v| v.to_string())
        .unwrap_or_default();
    let mut sha = sha1_smol::Sha1::new();
    sha.update(sys.as_bytes());
    sha.update(b"\0");
    sha.update(first_msg.as_bytes());
    format!("fp:{}", &sha.digest().to_string()[..20])
}

// ------------------------------------------------------------------ Anthropic <-> OpenAI Translation

fn flatten_anthropic_text(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .filter_map(|item| match item {
                Value::String(s) => Some(s.clone()),
                Value::Object(obj) => {
                    let kind = obj.get("type").and_then(Value::as_str).unwrap_or("");
                    if kind == "text" {
                        obj.get("text").and_then(Value::as_str).map(ToString::to_string)
                    } else { obj.get("text").and_then(Value::as_str).map(|t| t.to_string()) }
                }
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Convert an Anthropic Messages API request JSON into an OpenAI Chat Completions request JSON.
pub fn anthropic_to_openai(
    req: &Value,
    default_model: &str,
    conv_key: &str,
    cache: &mut ThinkingCache,
) -> Result<Value, String> {
    let obj = req
        .as_object()
        .ok_or_else(|| "request body must be a JSON object".to_string())?;
    let model = obj
        .get("model")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(default_model);

    let mut out_msgs: Vec<Value> = Vec::new();

    // System prompt (string or array of content blocks)
    if let Some(sys) = obj.get("system") {
        let sys_text = flatten_anthropic_text(sys);
        if !sys_text.is_empty() {
            out_msgs.push(json!({"role": "system", "content": sys_text}));
        }
    }

    let messages = obj
        .get("messages")
        .and_then(Value::as_array)
        .ok_or_else(|| "messages must be a JSON array".to_string())?;

    for msg in messages {
        let Some(mobj) = msg.as_object() else {
            continue;
        };
        let role = mobj.get("role").and_then(Value::as_str).unwrap_or("user");
        let content = mobj.get("content").unwrap_or(&Value::Null);

        if let Some(s) = content.as_str() {
            out_msgs.push(json!({"role": role, "content": s}));
            continue;
        }

        let Some(blocks) = content.as_array() else {
            out_msgs.push(json!({"role": role, "content": flatten_anthropic_text(content)}));
            continue;
        };

        let mut text_or_img_parts: Vec<Value> = Vec::new();
        let mut tool_calls: Vec<Value> = Vec::new();
        let mut tool_results: Vec<Value> = Vec::new();
        let mut thinking_blocks: Vec<Value> = Vec::new();
        let mut has_image = false;

        for blk in blocks {
            if let Some(s) = blk.as_str() {
                if !s.is_empty() {
                    text_or_img_parts.push(json!({"type": "text", "text": s}));
                }
                continue;
            }
            let Some(bobj) = blk.as_object() else {
                continue;
            };
            let btype = bobj.get("type").and_then(Value::as_str).unwrap_or("");
            match btype {
                "text" => {
                    if let Some(t) = bobj.get("text").and_then(Value::as_str) {
                        text_or_img_parts.push(json!({"type": "text", "text": t}));
                    }
                }
                "image" => {
                    has_image = true;
                    if let Some(src) = bobj.get("source").and_then(Value::as_object) {
                        let stype = src.get("type").and_then(Value::as_str).unwrap_or("");
                        if stype == "base64" {
                            let mt = src
                                .get("media_type")
                                .and_then(Value::as_str)
                                .unwrap_or("image/png");
                            let data = src.get("data").and_then(Value::as_str).unwrap_or("");
                            text_or_img_parts.push(json!({
                                "type": "image_url",
                                "image_url": {"url": format!("data:{mt};base64,{data}")}
                            }));
                        } else if let Some(url) = src.get("url").and_then(Value::as_str) {
                            text_or_img_parts.push(json!({
                                "type": "image_url",
                                "image_url": {"url": url}
                            }));
                        }
                    }
                }
                "thinking" | "redacted_thinking" => {
                    thinking_blocks.push(blk.clone());
                }
                "tool_use" => {
                    let id = bobj
                        .get("id")
                        .and_then(Value::as_str)
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("call_{}", &Uuid::new_v4().simple().to_string()[..12]));
                    let name = bobj.get("name").and_then(Value::as_str).unwrap_or("");
                    let input = bobj.get("input").cloned().unwrap_or_else(|| json!({}));
                    let args_str = serde_json::to_string(&input).unwrap_or_else(|_| "{}".into());
                    if !thinking_blocks.is_empty() {
                        cache.insert((conv_key.to_string(), id.clone()), thinking_blocks.clone());
                    }
                    tool_calls.push(json!({
                        "id": id,
                        "type": "function",
                        "function": {"name": name, "arguments": args_str}
                    }));
                }
                "tool_result" => {
                    let tid = bobj.get("tool_use_id").and_then(Value::as_str).unwrap_or("");
                    let res_text = bobj
                        .get("content")
                        .map(flatten_anthropic_text)
                        .unwrap_or_default();
                    tool_results.push(json!({
                        "role": "tool",
                        "tool_call_id": tid,
                        "content": res_text
                    }));
                }
                _ => {
                    if let Some(t) = bobj.get("text").and_then(Value::as_str) {
                        text_or_img_parts.push(json!({"type": "text", "text": t}));
                    }
                }
            }
        }

        if role == "assistant" {
            let mut m = Map::new();
            m.insert("role".into(), json!("assistant"));
            if text_or_img_parts.is_empty() {
                m.insert("content".into(), Value::Null);
            } else if !has_image {
                let joined = text_or_img_parts
                    .iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n");
                m.insert("content".into(), json!(joined));
            } else {
                m.insert("content".into(), Value::Array(text_or_img_parts));
            }
            if !thinking_blocks.is_empty() {
                let reasoning = thinking_blocks
                    .iter()
                    .filter_map(|b| b.get("thinking").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n");
                if !reasoning.is_empty() {
                    m.insert("reasoning_content".into(), json!(reasoning));
                }
            }
            if !tool_calls.is_empty() {
                // Attach cached thinking signature if available on first tool call
                if let Some(first_id) = tool_calls[0].get("id").and_then(Value::as_str) {
                    if let Some(cached) = cache.get(&(conv_key.to_string(), first_id.to_string())) {
                        if !m.contains_key("reasoning_content") {
                            let reasoning = cached
                                .iter()
                                .filter_map(|b| b.get("thinking").and_then(Value::as_str))
                                .collect::<Vec<_>>()
                                .join("\n");
                            if !reasoning.is_empty() {
                                m.insert("reasoning_content".into(), json!(reasoning));
                            }
                        }
                    }
                }
                m.insert("tool_calls".into(), Value::Array(tool_calls));
            }
            out_msgs.push(Value::Object(m));
        } else {
            for tr in tool_results {
                out_msgs.push(tr);
            }
            if !text_or_img_parts.is_empty() {
                let content_val = if !has_image {
                    let joined = text_or_img_parts
                        .iter()
                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("\n");
                    json!(joined)
                } else {
                    Value::Array(text_or_img_parts)
                };
                out_msgs.push(json!({"role": role, "content": content_val}));
            }
        }
    }

    let mut out = Map::new();
    out.insert("model".into(), json!(model));
    out.insert("messages".into(), Value::Array(out_msgs));

    if let Some(mt) = obj.get("max_tokens").and_then(Value::as_u64) {
        out.insert("max_tokens".into(), json!(mt));
    }
    if let Some(temp) = obj.get("temperature") {
        out.insert("temperature".into(), temp.clone());
    }
    if let Some(tp) = obj.get("top_p") {
        out.insert("top_p".into(), tp.clone());
    }
    if let Some(stops) = obj.get("stop_sequences") {
        out.insert("stop".into(), stops.clone());
    }
    if let Some(stream) = obj.get("stream").and_then(Value::as_bool) {
        out.insert("stream".into(), json!(stream));
    }
    if let Some(tools) = obj.get("tools").and_then(Value::as_array) {
        let oa_tools: Vec<Value> = tools
            .iter()
            .filter_map(|t| {
                let tobj = t.as_object()?;
                let name = tobj.get("name").and_then(Value::as_str)?;
                let desc = tobj.get("description").and_then(Value::as_str).unwrap_or("");
                let params = tobj
                    .get("input_schema")
                    .cloned()
                    .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
                Some(json!({
                    "type": "function",
                    "function": {
                        "name": name,
                        "description": desc,
                        "parameters": params
                    }
                }))
            })
            .collect();
        if !oa_tools.is_empty() {
            out.insert("tools".into(), Value::Array(oa_tools));
        }
    }
    if let Some(tc) = obj.get("tool_choice").and_then(Value::as_object) {
        match tc.get("type").and_then(Value::as_str).unwrap_or("") {
            "auto" => {
                out.insert("tool_choice".into(), json!("auto"));
            }
            "any" => {
                out.insert("tool_choice".into(), json!("required"));
            }
            "tool" => {
                if let Some(name) = tc.get("name").and_then(Value::as_str) {
                    out.insert(
                        "tool_choice".into(),
                        json!({"type": "function", "function": {"name": name}}),
                    );
                }
            }
            _ => {}
        }
    }

    Ok(Value::Object(out))
}

/// Convert an OpenAI Chat Completions JSON response into an Anthropic Messages JSON response.
pub fn openai_to_anthropic(
    resp: &Value,
    model: &str,
    conv_key: &str,
    cache: &mut ThinkingCache,
) -> Value {
    let choice = resp
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first());
    let msg = choice.and_then(|c| c.get("message"));

    let mut content: Vec<Value> = Vec::new();
    let mut thinking_blocks: Vec<Value> = Vec::new();

    if let Some(reasoning) = msg
        .and_then(|m| m.get("reasoning_content").or_else(|| m.get("reasoning")))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        let tb = json!({
            "type": "thinking",
            "thinking": reasoning,
            "signature": format!("sig_{}", &Uuid::new_v4().simple().to_string()[..16])
        });
        thinking_blocks.push(tb.clone());
        content.push(tb);
    }

    if let Some(text) = msg
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        content.push(json!({"type": "text", "text": text}));
    }

    let mut has_tool_use = false;
    if let Some(tcs) = msg
        .and_then(|m| m.get("tool_calls"))
        .and_then(Value::as_array)
    {
        for tc in tcs {
            let id = tc
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("toolu_{}", &Uuid::new_v4().simple().to_string()[..12]));
            let func = tc.get("function");
            let name = func
                .and_then(|f| f.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let args_raw = func
                .and_then(|f| f.get("arguments"))
                .and_then(Value::as_str)
                .unwrap_or("{}");
            let input: Value = serde_json::from_str(args_raw).unwrap_or_else(|_| json!({}));
            if !thinking_blocks.is_empty() {
                cache.insert((conv_key.to_string(), id.clone()), thinking_blocks.clone());
            }
            content.push(json!({
                "type": "tool_use",
                "id": id,
                "name": name,
                "input": input
            }));
            has_tool_use = true;
        }
    }

    let finish = choice
        .and_then(|c| c.get("finish_reason"))
        .and_then(Value::as_str)
        .unwrap_or("stop");
    let stop_reason = if has_tool_use || finish == "tool_calls" {
        "tool_use"
    } else if finish == "length" {
        "max_tokens"
    } else {
        "end_turn"
    };

    let usage = resp.get("usage");
    let input_tokens = usage
        .and_then(|u| u.get("prompt_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let output_tokens = usage
        .and_then(|u| u.get("completion_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    let msg_id = resp
        .get("id")
        .and_then(Value::as_str)
        .map(|s| format!("msg_{}", s.trim_start_matches("chatcmpl-")))
        .unwrap_or_else(|| format!("msg_{}", &Uuid::new_v4().simple().to_string()[..16]));

    json!({
        "id": msg_id,
        "type": "message",
        "role": "assistant",
        "model": resp.get("model").and_then(Value::as_str).unwrap_or(model),
        "content": content,
        "stop_reason": stop_reason,
        "stop_sequence": Value::Null,
        "usage": {
            "input_tokens": input_tokens,
            "output_tokens": output_tokens
        }
    })
}

// ------------------------------------------------------------------ HTTP Server

struct AdapterState {
    cfg: AdapterConfig,
    client: reqwest::Client,
    sem: Arc<Semaphore>,
    cache: Mutex<ThinkingCache>,
}

fn full_body(b: impl Into<Bytes>) -> Body {
    Full::new(b.into()).map_err(|n| match n {}).boxed()
}

fn json_resp(status: u16, v: Value) -> Response<Body> {
    let body = serde_json::to_string(&v).unwrap_or_else(|_| "{}".into());
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(full_body(body))
        .unwrap()
}

fn sse_resp(rx: mpsc::Receiver<String>) -> Response<Body> {
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv()
            .await
            .map(|s| (Ok::<_, Infallible>(Frame::data(Bytes::from(s))), rx))
    });
    Response::builder()
        .status(200)
        .header("content-type", "text/event-stream; charset=utf-8")
        .header("cache-control", "no-cache")
        .body(http_body_util::BodyExt::boxed(StreamBody::new(stream)))
        .unwrap()
}

async fn read_body_capped(req: Request<Incoming>, max_bytes: usize) -> Result<Bytes, u16> {
    if let Some(cl) = req
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
    {
        if cl > max_bytes {
            return Err(413);
        }
    }
    let mut body = req.into_body();
    let mut out = Vec::new();
    while let Some(frame_res) = body.frame().await {
        let frame = frame_res.map_err(|_| 400u16)?;
        if let Ok(data) = frame.into_data() {
            if out.len().saturating_add(data.len()) > max_bytes {
                return Err(413);
            }
            out.extend_from_slice(&data);
        }
    }
    Ok(Bytes::from(out))
}

async fn post_upstream_with_retry(
    state: &AdapterState,
    url: &str,
    payload: &Value,
) -> Result<reqwest::Response, (u16, String)> {
    let mut last_err = String::from("upstream request failed");
    for attempt in 0..MAX_RETRIES {
        let mut req = state
            .client
            .post(url)
            .header("content-type", "application/json")
            .json(payload);
        if !state.cfg.upstream_api_key.is_empty() && state.cfg.upstream_api_key != "EMPTY" {
            req = req.header("authorization", format!("Bearer {}", state.cfg.upstream_api_key));
        }
        match req.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                if is_retryable_status(status) && attempt + 1 < MAX_RETRIES {
                    let ra = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.trim().parse::<f64>().ok());
                    let _ = resp.bytes().await;
                    tokio::time::sleep(Duration::from_millis(retry_backoff_ms(attempt, ra))).await;
                    last_err = format!("upstream HTTP {status}");
                    continue;
                }
                return Ok(resp);
            }
            Err(e) => {
                last_err = e.to_string();
                if attempt + 1 < MAX_RETRIES {
                    tokio::time::sleep(Duration::from_millis(retry_backoff_ms(attempt, None))).await;
                    continue;
                }
                return Err((502, last_err));
            }
        }
    }
    Err((502, last_err))
}

async fn handle_messages(
    state: Arc<AdapterState>,
    headers: HeaderMap,
    body_bytes: Bytes,
) -> Response<Body> {
    let req_json: Value = match serde_json::from_slice(&body_bytes) {
        Ok(v) => v,
        Err(e) => {
            return json_resp(
                400,
                json!({"type": "error", "error": {"type": "invalid_request_error", "message": format!("invalid JSON: {e}")}}),
            );
        }
    };
    let conv_key = derive_conv_key(&req_json, &headers);
    let is_stream = req_json
        .get("stream")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let model = req_json
        .get("model")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(&state.cfg.default_model)
        .to_string();

    let oa_req = {
        let mut cache = state
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match anthropic_to_openai(&req_json, &state.cfg.default_model, &conv_key, &mut cache) {
            Ok(v) => v,
            Err(e) => {
                return json_resp(
                    400,
                    json!({"type": "error", "error": {"type": "invalid_request_error", "message": e}}),
                );
            }
        }
    };

    let url = format!("{}/chat/completions", state.cfg.upstream_base_url);
    let resp = match post_upstream_with_retry(&state, &url, &oa_req).await {
        Ok(r) => r,
        Err((code, msg)) => {
            return json_resp(
                code,
                json!({"type": "error", "error": {"type": "api_error", "message": msg}}),
            );
        }
    };

    let status = resp.status().as_u16();
    if status >= 400 {
        let err_text = resp.text().await.unwrap_or_default();
        return json_resp(
            status,
            json!({"type": "error", "error": {"type": "api_error", "message": err_text}}),
        );
    }

    if !is_stream {
        let oa_resp: Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                return json_resp(
                    502,
                    json!({"type": "error", "error": {"type": "api_error", "message": format!("upstream invalid JSON: {e}")}}),
                );
            }
        };
        let mut cache = state
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let ant = openai_to_anthropic(&oa_resp, &model, &conv_key, &mut cache);
        return json_resp(200, ant);
    }

    // Streaming SSE translation: OpenAI chunks -> Anthropic SSE events
    let (tx, rx) = mpsc::channel::<String>(64);
    tokio::spawn(async move {
        let msg_id = format!("msg_{}", &Uuid::new_v4().simple().to_string()[..16]);
        let start = json!({
            "type": "message_start",
            "message": {
                "id": msg_id,
                "type": "message",
                "role": "assistant",
                "model": model,
                "content": [],
                "stop_reason": Value::Null,
                "stop_sequence": Value::Null,
                "usage": {"input_tokens": 0, "output_tokens": 0}
            }
        });
        let _ = tx
            .send(format!("event: message_start\ndata: {start}\n\n"))
            .await;

        let mut text_started = false;
        let mut stop_reason = "end_turn".to_string();
        let mut buf = String::new();
        let mut byte_stream = resp.bytes_stream();

        while let Some(chunk_res) = byte_stream.next().await {
            let Ok(bytes) = chunk_res else { break };
            buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(nl) = buf.find('\n') {
                let line = buf[..nl].trim().to_string();
                buf.drain(..=nl);
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data == "[DONE]" {
                    break;
                }
                let Ok(ev) = serde_json::from_str::<Value>(data) else {
                    continue;
                };
                let choice = ev
                    .get("choices")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first());
                if let Some(fr) = choice
                    .and_then(|c| c.get("finish_reason"))
                    .and_then(Value::as_str)
                {
                    stop_reason = match fr {
                        "tool_calls" => "tool_use".into(),
                        "length" => "max_tokens".into(),
                        _ => "end_turn".into(),
                    };
                }
                if let Some(delta_txt) = choice
                    .and_then(|c| c.get("delta"))
                    .and_then(|d| d.get("content"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    if !text_started {
                        text_started = true;
                        let blk = json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}});
                        let _ = tx
                            .send(format!("event: content_block_start\ndata: {blk}\n\n"))
                            .await;
                    }
                    let d = json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": delta_txt}});
                    let _ = tx
                        .send(format!("event: content_block_delta\ndata: {d}\n\n"))
                        .await;
                }
            }
        }

        if text_started {
            let stop_blk = json!({"type": "content_block_stop", "index": 0});
            let _ = tx
                .send(format!("event: content_block_stop\ndata: {stop_blk}\n\n"))
                .await;
        }
        let mdelta = json!({"type": "message_delta", "delta": {"stop_reason": stop_reason, "stop_sequence": Value::Null}, "usage": {"output_tokens": 0}});
        let _ = tx
            .send(format!("event: message_delta\ndata: {mdelta}\n\n"))
            .await;
        let mstop = json!({"type": "message_stop"});
        let _ = tx
            .send(format!("event: message_stop\ndata: {mstop}\n\n"))
            .await;
    });

    sse_resp(rx)
}

async fn handle_chat_completions(state: Arc<AdapterState>, body_bytes: Bytes) -> Response<Body> {
    let req_json: Value = match serde_json::from_slice(&body_bytes) {
        Ok(v) => v,
        Err(e) => {
            return json_resp(
                400,
                json!({"error": {"message": format!("invalid JSON: {e}"), "type": "invalid_request_error"}}),
            );
        }
    };
    let is_stream = req_json
        .get("stream")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let url = format!("{}/chat/completions", state.cfg.upstream_base_url);
    let resp = match post_upstream_with_retry(&state, &url, &req_json).await {
        Ok(r) => r,
        Err((code, msg)) => {
            return json_resp(code, json!({"error": {"message": msg, "type": "api_error"}}));
        }
    };

    let status = resp.status().as_u16();
    if status >= 400 || !is_stream {
        let body = resp.bytes().await.unwrap_or_default();
        return Response::builder()
            .status(status)
            .header("content-type", "application/json")
            .body(full_body(body))
            .unwrap();
    }

    let (tx, rx) = mpsc::channel::<String>(64);
    tokio::spawn(async move {
        let mut byte_stream = resp.bytes_stream();
        while let Some(chunk_res) = byte_stream.next().await {
            let Ok(bytes) = chunk_res else { break };
            if tx
                .send(String::from_utf8_lossy(&bytes).into_owned())
                .await
                .is_err()
            {
                break;
            }
        }
    });
    sse_resp(rx)
}

async fn handle_request(state: Arc<AdapterState>, req: Request<Incoming>) -> Response<Body> {
    let host = req
        .headers()
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if !is_loopback_host(host) {
        return json_resp(
            403,
            json!({"error": {"message": "non-loopback Host header rejected", "type": "forbidden"}}),
        );
    }

    let method = req.method().clone();
    let path = req.uri().path().to_string();

    if method == Method::GET && path == "/livez" {
        return json_resp(200, json!({"ok": true}));
    }
    if method == Method::GET && path == "/health" {
        return json_resp(
            200,
            json!({
                "ok": true,
                "model": state.cfg.default_model,
                "upstream": state.cfg.upstream_base_url
            }),
        );
    }

    if !check_auth(req.headers(), state.cfg.adapter_api_key.as_deref()) {
        return json_resp(
            401,
            json!({"error": {"message": "unauthorized", "type": "authentication_error"}}),
        );
    }

    let Ok(_permit) = state.sem.clone().acquire_owned().await else {
        return json_resp(
            503,
            json!({"error": {"message": "adapter overloaded", "type": "overloaded_error"}}),
        );
    };

    let headers = req.headers().clone();
    let body_bytes = match read_body_capped(req, state.cfg.max_body_bytes).await {
        Ok(b) => b,
        Err(413) => {
            return json_resp(
                413,
                json!({"error": {"message": "request body exceeds 20 MiB limit", "type": "request_too_large"}}),
            );
        }
        Err(_) => {
            return json_resp(
                400,
                json!({"error": {"message": "failed to read request body", "type": "invalid_request_error"}}),
            );
        }
    };

    match (method, path.as_str()) {
        (Method::POST, "/v1/messages") => handle_messages(state, headers, body_bytes).await,
        (Method::POST, "/v1/chat/completions") => handle_chat_completions(state, body_bytes).await,
        _ => json_resp(
            404,
            json!({"error": {"message": "not found", "type": "not_found_error"}}),
        ),
    }
}

/// Start the native Rust model adapter HTTP/1.1 server.
pub async fn serve(cfg: AdapterConfig) -> Result<(), String> {
    let addr = format!("{}:{}", cfg.bind_host, cfg.port);
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("failed to bind adapter on {addr}: {e}"))?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(900))
        .build()
        .map_err(|e| format!("failed to build upstream HTTP client: {e}"))?;

    let state = Arc::new(AdapterState {
        sem: Arc::new(Semaphore::new(cfg.max_concurrency.max(1))),
        cache: Mutex::new(ThinkingCache::new(DEFAULT_CACHE_CAPACITY)),
        cfg,
        client,
    });

    crate::applog::info(&format!("model adapter listening on http://{addr}"));
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let st = state.clone();
        tokio::spawn(async move {
            let io = hyper_util::rt::TokioIo::new(stream);
            let svc = hyper::service::service_fn(move |req| {
                let st = st.clone();
                async move { Ok::<_, Infallible>(handle_request(st, req).await) }
            });
            let _ = hyper::server::conn::http1::Builder::new()
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(Duration::from_secs(15))
                .serve_connection(io, svc)
                .await;
        });
    }
}

// ------------------------------------------------------------------ Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad01_bounded_lru_eviction_and_conversation_isolation() {
        let mut cache: ThinkingCache = BoundedLru::new(2);
        cache.insert(("conv_a".into(), "tool_1".into()), vec![json!({"type": "thinking", "thinking": "secret A"})]);
        cache.insert(("conv_b".into(), "tool_1".into()), vec![json!({"type": "thinking", "thinking": "secret B"})]);
        assert_eq!(cache.len(), 2);

        // Touch conv_a so conv_b becomes LRU
        let a = cache.get(&("conv_a".into(), "tool_1".into())).unwrap();
        assert_eq!(a[0]["thinking"], "secret A");

        // Inserting conv_c evicts conv_b, keeping conv_a isolated
        cache.insert(("conv_c".into(), "tool_1".into()), vec![json!({"type": "thinking", "thinking": "secret C"})]);
        assert_eq!(cache.len(), 2);
        assert!(cache.get(&("conv_b".into(), "tool_1".into())).is_none());
        assert!(cache.get(&("conv_a".into(), "tool_1".into())).is_some());
        assert!(cache.get(&("conv_c".into(), "tool_1".into())).is_some());
    }

    #[test]
    fn anthropic_to_openai_handles_list_content_and_tools() {
        let mut cache = ThinkingCache::new(16);
        let req = json!({
            "model": "claude-sonnet",
            "system": [{"type": "text", "text": "Be concise."}],
            "max_tokens": 512,
            "tools": [{
                "name": "get_weather",
                "description": "Fetch weather",
                "input_schema": {"type": "object", "properties": {"city": {"type": "string"}}}
            }],
            "messages": [
                {"role": "user", "content": [{"type": "text", "text": "Weather in Chennai?"}]},
                {"role": "assistant", "content": [
                    {"type": "thinking", "thinking": "Need to call get_weather"},
                    {"type": "tool_use", "id": "tu_1", "name": "get_weather", "input": {"city": "Chennai"}}
                ]},
                {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "tu_1", "content": "32C sunny"}
                ]}
            ]
        });

        let oa = anthropic_to_openai(&req, "fallback-model", "conv_1", &mut cache).unwrap();
        assert_eq!(oa["model"], "claude-sonnet");
        assert_eq!(oa["max_tokens"], 512);
        let msgs = oa["messages"].as_array().unwrap();
        assert_eq!(msgs[0]["role"], "system");
        assert_eq!(msgs[0]["content"], "Be concise.");
        assert_eq!(msgs[1]["role"], "user");
        assert_eq!(msgs[1]["content"], "Weather in Chennai?");
        assert_eq!(msgs[2]["role"], "assistant");
        assert_eq!(msgs[2]["tool_calls"][0]["function"]["name"], "get_weather");
        assert_eq!(msgs[3]["role"], "tool");
        assert_eq!(msgs[3]["tool_call_id"], "tu_1");
        assert_eq!(oa["tools"][0]["function"]["name"], "get_weather");
        assert!(cache.get(&("conv_1".into(), "tu_1".into())).is_some());
    }

    #[test]
    fn openai_to_anthropic_converts_reasoning_text_and_tool_calls() {
        let mut cache = ThinkingCache::new(16);
        let resp = json!({
            "id": "chatcmpl-abc123",
            "model": "qwen3.8-27b",
            "choices": [{
                "index": 0,
                "finish_reason": "tool_calls",
                "message": {
                    "role": "assistant",
                    "reasoning_content": "Step 1: check weather",
                    "content": "Let me check that.",
                    "tool_calls": [{
                        "id": "call_99",
                        "type": "function",
                        "function": {"name": "get_weather", "arguments": "{\"city\":\"Madurai\"}"}
                    }]
                }
            }],
            "usage": {"prompt_tokens": 42, "completion_tokens": 18}
        });

        let ant = openai_to_anthropic(&resp, "fallback", "conv_2", &mut cache);
        assert_eq!(ant["type"], "message");
        assert_eq!(ant["stop_reason"], "tool_use");
        assert_eq!(ant["usage"]["input_tokens"], 42);
        assert_eq!(ant["usage"]["output_tokens"], 18);
        let blocks = ant["content"].as_array().unwrap();
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0]["type"], "thinking");
        assert_eq!(blocks[1]["type"], "text");
        assert_eq!(blocks[2]["type"], "tool_use");
        assert_eq!(blocks[2]["input"]["city"], "Madurai");
        assert!(cache.get(&("conv_2".into(), "call_99".into())).is_some());
    }

    #[test]
    fn m11_retryable_status_and_backoff() {
        assert!(is_retryable_status(429));
        assert!(is_retryable_status(502));
        assert!(is_retryable_status(503));
        assert!(is_retryable_status(504));
        assert!(!is_retryable_status(200));
        assert!(!is_retryable_status(400));
        assert!(!is_retryable_status(401));
        assert!(!is_retryable_status(500));

        assert_eq!(retry_backoff_ms(0, Some(2.5)), 2500);
        assert_eq!(retry_backoff_ms(0, Some(999.0)), 30_000);
        let d0 = retry_backoff_ms(0, None);
        assert!((500..=900).contains(&d0));
    }

    #[test]
    fn sec16_loopback_host_validation() {
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("localhost:18100"));
        assert!(is_loopback_host("127.0.0.1:8080"));
        assert!(is_loopback_host("[::1]:18100"));
        assert!(!is_loopback_host(""));
        assert!(!is_loopback_host("[::1]evil.com"));
        assert!(!is_loopback_host("evil.com:18100"));
        assert!(!is_loopback_host("127.0.0.1:99999"));
        assert!(!is_loopback_host("localhost:0"));
    }

    #[test]
    fn sec16_check_auth_bearer_and_x_api_key() {
        let mut headers = HeaderMap::new();
        assert!(check_auth(&headers, None));
        assert!(!check_auth(&headers, Some("secret-token")));

        headers.insert("authorization", "Bearer secret-token".parse().unwrap());
        assert!(check_auth(&headers, Some("secret-token")));
        assert!(!check_auth(&headers, Some("wrong-token")));

        let mut h2 = HeaderMap::new();
        h2.insert("x-api-key", "secret-token".parse().unwrap());
        assert!(check_auth(&h2, Some("secret-token")));
    }
}
