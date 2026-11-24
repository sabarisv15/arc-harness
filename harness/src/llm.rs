//! OpenAI-compatible model client (port of harness/llm.py): vLLM (templates qwen / nemotron) and Alibaba Model Studio
//! (template dashscope: DeepSeek V4.1 Flash, qwen4-max-preview).
//!
//! Same request bodies as the Python client (checked against golden outputs from it, tests/fixtures), same retry
//! policy (Claude Code errors page: connection errors, 408/409/429/5xx retried, 0.5 s doubling to 32 s, Retry-After
//! honoured up to 60 s), same 5-minute stream idle watchdog, same "stream cut:" error for a reply cut mid-stream.
//!
//! Transport: one reqwest client per process keeps its connections (the Anthropic SDK / httpx "use one Client"
//! practice the Python pool was written after); hyper retries a request on a pooled connection the peer had closed
//! before anything was sent (the httpcore rule the Python pool implemented by hand).
//!
//! Fixes over the Python version (reproduced first, see BUGS.md):
//!  - L1 template dashscope strips the harness's private content-part keys (`_label`, `_tokens`) before the request
//!    goes to the cloud API, as normalize_messages already did for vLLM (Python sent local file labels to Alibaba).
//!  - L2 a Stop now also ends a retry wait and a non-streamed call: the future is dropped, the sleep and the HTTP
//!    request with it (Python's worker thread slept out the backoff and read a non-streamed reply to its end).
//! Kept as Python has it, on purpose: a last SSE line with no newline at the end of the body is dropped (WHATWG
//! HTML, server-sent events: "If the file ends in the middle of an event ... the incomplete event is not dispatched"),
//! so a body that stops there is a cut stream.

use crate::config::{EffortProfile, Settings};
use futures_util::StreamExt;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const STREAM_CUT: &str = "stream cut:";
pub const RETRY_BASE_S: f64 = 0.5;
pub const RETRY_CAP_S: f64 = 32.0;
pub const RETRY_AFTER_MAX_S: f64 = 60.0;
pub const STREAM_IDLE_S: f64 = 300.0;
pub const LOG_ROTATE_BYTES: u64 = 200 * 1024 * 1024;
const POOL_MAX_IDLE: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Map<String, Value>,
}

#[derive(Debug, Clone, Default)]
pub struct LlmResult {
    pub content: String,
    pub reasoning: String,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub reasoning_tokens: i64,
    pub latency_s: f64,
    pub ttft_s: f64,
    pub raw: Value,
    pub logprobs: Option<Value>,
    /// usage.prompt_tokens_details.cached_tokens; None = the server did not report it
    pub cached_tokens: Option<i64>,
    pub aborted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlmError(pub String);

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for LlmError {}

impl LlmError {
    pub fn is_stream_cut(&self) -> bool {
        self.0.starts_with(STREAM_CUT)
    }
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Reasoning(String),
    Content(String),
    ToolCall { id: String, name: String, arguments: Map<String, Value> },
}

/// Per-call knobs (Python build_request keyword arguments). Empty strings and 0 for max_tokens mean "not given", as
/// Python's `x or default` did.
#[derive(Debug, Clone, Default)]
pub struct RequestOpts {
    pub tools: Option<Vec<Value>>,
    pub effort: Option<EffortProfile>,
    pub reasoning_effort: Option<String>,
    pub thinking_budget: Option<i64>,
    pub max_tokens: Option<i64>,
    pub enable_thinking: Option<bool>,
    pub temperature: Option<f64>,
    pub stream: bool,
    pub logprobs: bool,
    pub top_logprobs: i64,
    pub model: Option<String>,
    pub extra: Option<Map<String, Value>>,
    pub tool_choice: Option<Value>,
}

// ------------------------------------------------------------------ message shaping

fn py_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(false)) => String::new(),
        Some(Value::Number(n)) if n.as_f64() == Some(0.0) => String::new(),
        Some(other) => py_dumps(other),
    }
}

pub fn is_falsy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) | Some(Value::Bool(false)) => true,
        Some(Value::String(s)) => s.is_empty(),
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        Some(Value::Array(a)) => a.is_empty(),
        Some(Value::Object(o)) => o.is_empty(),
        _ => false,
    }
}

fn strip_private(p: &Value) -> Value {
    match p {
        Value::Object(o) => Value::Object(o.iter().filter(|(k, _)| !k.starts_with('_'))
            .map(|(k, v)| (k.clone(), v.clone())).collect()),
        other => other.clone(),
    }
}

fn role(m: &Value) -> Option<&str> {
    m.get("role").and_then(|r| r.as_str())
}

/// Qwen3.8's chat template accepts exactly one system message, at the start. Leading system messages are merged;
/// later ones (harness notes, summaries, memory) are sent as user turns tagged [Harness note]; consecutive user turns
/// are merged; private content-part keys stay local; earlier thinking goes back under both field names.
pub fn normalize_messages(messages: &[Value]) -> Vec<Value> {
    let mut i = 0;
    let mut head = vec![];
    while i < messages.len() && role(&messages[i]) == Some("system") {
        head.push(py_str(messages[i].get("content")));
        i += 1;
    }
    let mut out: Vec<Value> = vec![];
    if !head.is_empty() {
        out.push(json!({"role": "system", "content": head.join("\n\n")}));
    }
    for m in &messages[i..] {
        if role(m) == Some("system") {
            let mut c = py_str(m.get("content"));
            if !c.starts_with('[') {
                c = format!("[Harness note] {c}");
            }
            out.push(json!({"role": "user", "content": c}));
        } else if let Some(parts) = m.get("content").and_then(|c| c.as_array()) {
            let mut mm = m.clone();
            mm["content"] = Value::Array(parts.iter().map(strip_private).collect());
            out.push(mm);
        } else if role(m) == Some("assistant") && !is_falsy(m.get("reasoning_content")) && is_falsy(m.get("reasoning")) {
            let mut mm = m.clone();
            mm["reasoning"] = m["reasoning_content"].clone();
            out.push(mm);
        } else {
            out.push(m.clone());
        }
    }
    let mut merged: Vec<Value> = vec![];
    for m in out {
        let both_user = merged.last().map(|p| role(p) == Some("user")).unwrap_or(false) && role(&m) == Some("user");
        if both_user {
            let prev = merged.last().unwrap();
            let (pc, mc) = (prev.get("content"), m.get("content"));
            let (p_str, m_str) = (pc.map(|v| v.is_string()).unwrap_or(false), mc.map(|v| v.is_string()).unwrap_or(false));
            let (p_list, m_list) = (pc.map(|v| v.is_array()).unwrap_or(false), mc.map(|v| v.is_array()).unwrap_or(false));
            if p_str && m_str {
                let t = format!("{}\n\n{}", pc.unwrap().as_str().unwrap(), mc.unwrap().as_str().unwrap());
                *merged.last_mut().unwrap() = json!({"role": "user", "content": t});
                continue;
            }
            if p_list || m_list {
                let parts = |c: Option<&Value>| -> Vec<Value> {
                    match c {
                        Some(Value::Array(a)) => a.clone(),
                        other => vec![json!({"type": "text", "text": py_str(other)})],
                    }
                };
                let mut all = parts(pc);
                all.extend(parts(mc));
                *merged.last_mut().unwrap() = json!({"role": "user", "content": all});
                continue;
            }
        }
        merged.push(m);
    }
    merged
}

fn is_image_part(p: &Value) -> bool {
    matches!(p.get("type").and_then(|t| t.as_str()), Some("image_url" | "image" | "input_image"))
}

/// True when any message carries an image part (llm.vision_temperature applies).
pub fn has_image(messages: &[Value]) -> bool {
    messages.iter().any(|m| m.get("content").and_then(|c| c.as_array())
        .map(|parts| parts.iter().any(is_image_part)).unwrap_or(false))
}

/// The request body for the log with image parts replaced by their size (audit F02: never store binary payloads).
pub fn log_body(body: &Value) -> Value {
    let Some(msgs) = body.get("messages").and_then(|m| m.as_array()) else { return body.clone() };
    let out: Vec<Value> = msgs.iter().map(|m| {
        let Some(parts) = m.get("content").and_then(|c| c.as_array()) else { return m.clone() };
        let parts: Vec<Value> = parts.iter().map(|p| {
            if is_image_part(p) {
                let n = p.get("image_url").and_then(|u| u.get("url")).and_then(|u| u.as_str()).map(|s| s.chars().count())
                    .unwrap_or(0);
                json!({"type": p.get("type").cloned().unwrap_or(Value::Null), "omitted_bytes": n})
            } else {
                p.clone()
            }
        }).collect();
        let mut mm = m.clone();
        mm["content"] = Value::Array(parts);
        mm
    }).collect();
    let mut b = body.clone();
    b["messages"] = Value::Array(out);
    b
}

fn now_s() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// fixes.full_trace: one request body (images as their size) per line in <data_dir>/llm_requests.jsonl, rotated to .1
/// past LOG_ROTATE_BYTES; a logging failure never fails a call.
pub fn log_request(data_dir: &str, path: &str, body: &Value) {
    use std::io::Write;
    let _ = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        let p = std::path::Path::new(data_dir).join("llm_requests.jsonl");
        if std::fs::metadata(&p).map(|m| m.len() > LOG_ROTATE_BYTES).unwrap_or(false) {
            let _ = std::fs::rename(&p, p.with_extension("jsonl.1"));
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p)?;
        let line = json!({"ts": now_s(), "path": path, "body": log_body(body)});
        writeln!(f, "{line}")
    })();
}

/// json.dumps(v, ensure_ascii=False): ", " and ": " separators, as the Python harness wrote them.
pub fn py_dumps(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(py_dumps).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!("{{{}}}", o.iter()
            .map(|(k, v)| format!("{}: {}", Value::String(k.clone()), py_dumps(v))).collect::<Vec<_>>().join(", ")),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            if f == f.trunc() && f.abs() < 1e16 { format!("{f:.1}") } else { format!("{f}") }
        }
        other => other.to_string(),
    }
}

/// json.dumps(v) with Python's defaults (ensure_ascii=True): py_dumps with every non-ASCII character as \uXXXX
/// (surrogate pairs above U+FFFF), as the Python harness stores tool-call arguments.
pub fn py_dumps_ascii(v: &Value) -> String {
    let mut out = String::new();
    for c in py_dumps(v).chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut b = [0u16; 2];
            for u in c.encode_utf16(&mut b) {
                out.push_str(&format!("\\u{:04x}", u));
            }
        }
    }
    out
}

/// The call's arguments as an object. Text that is not a JSON object becomes {"_raw": <text>} (the tool registry then
/// returns INVALID_JSON so the model can retry); an object encoded twice is decoded; trailing junk after the first
/// object is dropped.
pub fn parse_tool_args(raw: &Value) -> Map<String, Value> {
    let raw_map = |s: String| -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("_raw".into(), Value::String(s));
        m
    };
    if let Value::Object(o) = raw {
        return o.clone();
    }
    if is_falsy(Some(raw)) {
        return Map::new();
    }
    let Value::String(s) = raw else { return raw_map(py_dumps(raw)) };
    let first: Result<Value, ()> = (|| {
        let mut v: Value = serde_json::from_str(s).map_err(|_| ())?;
        if let Value::String(inner) = &v {
            if inner.trim_start().starts_with('{') {
                v = serde_json::from_str(inner).map_err(|_| ())?;
            }
        }
        Ok(v)
    })();
    match first {
        Ok(Value::Object(o)) => o,
        Ok(_) => raw_map(s.clone()),
        Err(()) => {
            // salvage the first JSON object (Qwen occasionally emits trailing junk)
            if let Some(start) = s.find('{') {
                let mut depth = 0i64;
                for (i, ch) in s[start..].char_indices() {
                    if ch == '{' {
                        depth += 1;
                    } else if ch == '}' {
                        depth -= 1;
                        if depth == 0 {
                            return match serde_json::from_str::<Value>(&s[start..start + i + 1]) {
                                Ok(Value::Object(o)) => o,
                                _ => raw_map(s.clone()),
                            };
                        }
                    }
                }
            }
            raw_map(s.clone())
        }
    }
}

// base_urls whose server has sent usage.prompt_tokens_details at least once: after that an absent field means 0
fn details_seen() -> &'static Mutex<HashSet<String>> {
    static S: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashSet::new()))
}

pub fn cached_from_usage(usage: &Value, server: &str) -> Option<i64> {
    if let Some(c) = usage.get("prompt_tokens_details").and_then(|d| d.as_object()).and_then(|d| d.get("cached_tokens"))
        .filter(|c| !c.is_null())
    {
        details_seen().lock().unwrap().insert(server.to_string());
        return Some(as_int(c));
    }
    if details_seen().lock().unwrap().contains(server) { Some(0) } else { None }
}

fn as_int(v: &Value) -> i64 {
    v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).unwrap_or(0)
}

fn usage_into(res: &mut LlmResult, usage: &Value, server: &str) {
    res.prompt_tokens = usage.get("prompt_tokens").map(as_int).unwrap_or(0);
    res.completion_tokens = usage.get("completion_tokens").map(as_int).unwrap_or(0);
    res.reasoning_tokens = usage.get("completion_tokens_details").and_then(|d| d.get("reasoning_tokens"))
        .map(as_int).unwrap_or(0);
    res.cached_tokens = cached_from_usage(usage, server);
}

// ------------------------------------------------------------------ request building

const DS_EFFORT: [(&str, &str); 5] = [("low", "low"), ("medium", "high"), ("high", "high"), ("xhigh", "max"), ("max", "max")];
// Claude Code runs an unsupported level as the highest supported level below it (model-config docs)
const Q4_EFFORT: [(&str, &str); 5] = [("low", "low"), ("medium", "medium"), ("high", "medium"), ("xhigh", "xhigh"),
                                      ("max", "xhigh")];

fn lookup(table: &[(&str, &str)], k: &str, default: &str) -> String {
    table.iter().find(|(a, _)| *a == k).map(|(_, b)| b.to_string()).unwrap_or_else(|| default.to_string())
}

/// Harness effort names (low | medium | high | xhigh | max) to the only values Hy4's chat template accepts.
fn hy4_effort(eff: &str) -> &'static str {
    match eff {
        "xhigh" | "max" => "max",
        "no_think" => "no_think",
        _ => "high",
    }
}

/// Harness effort names to Inkling 2 Mini's chat_template.jinja `effort_map` keys (none | minimal | low | medium |
/// high | xhigh | max; any other string raises). No-think = "none" (effort 0.0): the template has no enable_thinking,
/// and the card says the minimum does not switch reasoning off completely.
fn inkling_effort(eff: &str) -> &'static str {
    match eff {
        "no_think" | "none" => "none",
        "minimal" => "minimal",
        "low" => "low",
        "high" => "high",
        "xhigh" => "xhigh",
        "max" => "max",
        _ => "medium",
    }
}

fn nonempty(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|s| !s.is_empty())
}

/// Build the chat/completions body exactly as harness/llm.py VLLMClient.build_request does.
pub fn build_request(settings: &Settings, client_model: &str, messages: &[Value], o: &RequestOpts) -> Value {
    let s = &settings.llm;
    let eff = nonempty(&o.reasoning_effort).map(String::from)
        .unwrap_or_else(|| o.effort.as_ref().map(|e| e.reasoning_effort.clone()).unwrap_or_else(|| s.default_effort.clone()));
    let mt = o.max_tokens.filter(|m| *m != 0).unwrap_or_else(|| o.effort.as_ref().map(|e| e.max_tokens).unwrap_or(32768));
    let mut tb = o.thinking_budget.unwrap_or_else(|| o.effort.as_ref().map(|e| e.thinking_budget).unwrap_or(6000));
    if tb > mt - 256 {
        tb = (mt - 256).max(256); // vLLM issue #55382: the budget must leave room for the answer
    }
    let model = nonempty(&o.model).unwrap_or(client_model).to_string();
    if s.template == "dashscope" {
        return build_dashscope(settings, &model, messages, &eff, mt, o);
    }
    let mut ctk = Map::new();
    let (mut temp, mut top_p, mut presence) = (s.temperature, s.top_p, s.presence_penalty);
    let nemotron = s.template == "nemotron";
    let hy4 = s.template == "hy4";
    let gemma4 = s.template == "gemma4";
    let inkling = s.template == "inkling";
    if inkling {
        // Thinking Machines Inkling 2 Mini (2026-11-23 owner: "official NVFP4 ye podu"). Its chat_template.jinja reads
        // only `reasoning_effort` (default 0.9 = high) and renders every past reasoning_content itself, so no
        // enable_thinking / preserve kwargs. Sampling = generation_config.json (temperature 1.0) in both modes: the
        // card gives no no-think values. vLLM recipe: --reasoning-parser inkling, --tool-call-parser inkling.
        let re = if o.enable_thinking == Some(false) { "none" } else { inkling_effort(&eff) };
        ctk.insert("reasoning_effort".into(), json!(re));
    } else if gemma4 {
        // Google Gemma 4 (2026-11-20 owner: "gemma connect panu best model ah"). Card "Best Practices": thinking is
        // switched only by enable_thinking (the chat template adds <|think|>); there is no effort level, and one
        // sampling set (temperature 1.0, top_p 0.95, top_k 64) for all use cases, so no no-think swap. The template
        // itself drops past thoughts except in tool-call turns, as the card asks.
        ctk.insert("enable_thinking".into(), json!(o.enable_thinking != Some(false)));
    } else if hy4 {
        // Tencent Hy4 flash (2026-11-18 owner: "Rust harness-la podu"). Its chat_template.jinja accepts only
        // reasoning_effort max | high (default) | no_think and raises on any other value; past thinking is kept by
        // `preserved_thinking` (default on when tools are given). Sampling = the card / generation_config.json values
        // (temperature 0.9, top_p 1.0, top_k off) for both modes: the card gives no separate no-think values.
        let re = if o.enable_thinking == Some(false) { "no_think" } else { hy4_effort(&eff) };
        ctk.insert("reasoning_effort".into(), json!(re));
        if settings.fixes.keep_loop_thinking {
            ctk.insert("preserved_thinking".into(), json!(true));
        }
    } else if o.enable_thinking == Some(false) {
        ctk.insert("enable_thinking".into(), json!(false));
        if o.temperature.is_none() {
            temp = s.nothink_temperature.unwrap_or(temp);
            top_p = s.nothink_top_p.unwrap_or(top_p);
            presence = s.nothink_presence_penalty.unwrap_or(presence);
        } else {
            presence = 0.0;
        }
    } else if nemotron {
        ctk.insert("enable_thinking".into(), json!(true));
        if eff == "low" {
            ctk.insert("medium_effort".into(), json!(true));
        }
        if settings.fixes.keep_loop_thinking {
            ctk.insert("truncate_history_thinking".into(), json!(false));
        }
    } else {
        ctk.insert("reasoning_effort".into(), json!(eff));
        if settings.fixes.keep_loop_thinking {
            ctk.insert("preserve_thinking".into(), json!(true));
        }
    }
    if o.temperature.is_none() {
        if let Some(v) = s.vision_temperature {
            if has_image(messages) {
                temp = v;
            }
        }
    }
    let mut req = Map::new();
    req.insert("model".into(), json!(model));
    req.insert("messages".into(), Value::Array(normalize_messages(messages)));
    req.insert("max_tokens".into(), json!(mt));
    req.insert("temperature".into(), json!(o.temperature.unwrap_or(temp)));
    req.insert("top_p".into(), json!(top_p));
    req.insert("stream".into(), json!(o.stream));
    req.insert("chat_template_kwargs".into(), Value::Object(ctk));
    if s.top_k > 0 {
        req.insert("top_k".into(), json!(s.top_k));
    }
    if s.min_p > 0.0 {
        req.insert("min_p".into(), json!(s.min_p)); // vLLM rejects min_p with speculative decoding: only when > 0
    }
    if presence != 0.0 {
        req.insert("presence_penalty".into(), json!(presence));
    }
    // A/B test only: ARCNAVE_BAD_WORDS="Wait,Hmm" blocks those words (vLLM bad_words, with and without a space)
    let bw: Vec<String> = std::env::var("ARCNAVE_BAD_WORDS").unwrap_or_default().split(',')
        .map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect();
    if !bw.is_empty() {
        let mut all = bw.clone();
        all.extend(bw.iter().map(|w| format!(" {w}")));
        req.insert("bad_words".into(), json!(all));
    }
    if !hy4 && !gemma4 && !inkling && o.enable_thinking != Some(false) && s.use_thinking_budget && tb != 0 {
        req.insert("thinking_token_budget".into(), json!(tb));
        req.insert("vllm_xargs".into(), json!({"thinking_token_budget": tb}));
    }
    add_tools_logprobs_extra(&mut req, o);
    Value::Object(req)
}

fn add_tools_logprobs_extra(req: &mut Map<String, Value>, o: &RequestOpts) {
    if let Some(t) = o.tools.as_ref().filter(|t| !t.is_empty()) {
        req.insert("tools".into(), Value::Array(t.clone()));
        let tc = o.tool_choice.clone().filter(|v| !is_falsy(Some(v))).unwrap_or_else(|| json!("auto"));
        req.insert("tool_choice".into(), tc);
    }
    if o.logprobs {
        req.insert("logprobs".into(), json!(true));
        req.insert("top_logprobs".into(), json!(o.top_logprobs.max(1)));
    }
    if let Some(x) = &o.extra {
        for (k, v) in x {
            req.insert(k.clone(), v.clone());
        }
    }
}

/// Explicit prompt cache (2026-11-18 owner: "explicit cache um podu"), Claude Code's breakpoint placement: one
/// `cache_control: {"type": "ephemeral"}` at the end of the system prompt (system prompt and tools, the same in every
/// call of every chat) and one at the end of the last message (the whole chat so far, which the next call starts with).
/// Model Studio's explicit cache takes the marker on a text part of a message's content; the implicit cache missed now
/// and then (hill-image chat 2026-11-18: 0 of 17.8K cached, first token 10.2 s).
fn cache_breakpoints(mut msgs: Vec<Value>) -> Vec<Value> {
    fn mark(m: &mut Value) -> bool {
        let cc = json!({"type": "ephemeral"});
        match m.get_mut("content") {
            Some(Value::String(t)) if !t.is_empty() => {
                let t = std::mem::take(t);
                m["content"] = json!([{"type": "text", "text": t, "cache_control": cc}]);
                true
            }
            Some(Value::Array(parts)) => match parts.iter_mut().rev().find(|p| p["type"] == "text") {
                Some(p) => { p["cache_control"] = cc; true }
                None => false,
            },
            _ => false,
        }
    }
    if let Some(first) = msgs.first_mut() {
        if role(first) == Some("system") {
            mark(first);
        }
    }
    let n = msgs.len();
    for i in (1..n).rev() {
        if role(&msgs[i]) != Some("system") && mark(&mut msgs[i]) {
            break;
        }
    }
    msgs
}

/// Model Studio (DeepSeek page / qwen4-max-preview page): enable_thinking + reasoning_effort top-level, no vLLM-only
/// fields; earlier thinking goes back as reasoning_content only in the current tool loop (DeepSeek) or in every turn
/// (qwen4, preserve_thinking on by default).
fn build_dashscope(settings: &Settings, model: &str, messages: &[Value], eff: &str, mt: i64, o: &RequestOpts) -> Value {
    let s = &settings.llm;
    let ml = model.to_lowercase();
    let q4 = ml.starts_with("qwen4") || ml.starts_with("qwen-4");
    let last_user = messages.iter().rposition(|m| role(m) == Some("user")).map(|i| i as i64).unwrap_or(-1);
    const KEEP: [&str; 7] = ["role", "content", "name", "tool_calls", "tool_call_id", "reasoning_content", "reasoning"];
    let msgs: Vec<Value> = messages.iter().enumerate().map(|(i, m)| {
        let mut mm: Map<String, Value> = m.as_object().map(|o| o.iter().filter(|(k, _)| KEEP.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        let r = mm.remove("reasoning");
        let rc = mm.get("reasoning_content").cloned();
        let keep = role(m) == Some("assistant") && (q4 || i as i64 > last_user)
            && (!is_falsy(rc.as_ref()) || !is_falsy(r.as_ref()));
        if keep {
            let v = if !is_falsy(rc.as_ref()) { rc.unwrap() } else { r.unwrap_or(Value::Null) };
            mm.insert("reasoning_content".into(), v);
        } else {
            mm.remove("reasoning_content");
        }
        // fix L1: the harness's private part keys never leave the machine
        if let Some(Value::Array(parts)) = mm.get("content") {
            let clean: Vec<Value> = parts.iter().map(strip_private).collect();
            mm.insert("content".into(), Value::Array(clean));
        }
        Value::Object(mm)
    }).collect();
    let thinking = o.enable_thinking != Some(false);
    let mut req = Map::new();
    req.insert("model".into(), json!(model));
    let msgs = if settings.fixes.explicit_cache { cache_breakpoints(msgs) } else { msgs };
    req.insert("messages".into(), Value::Array(msgs));
    req.insert("max_tokens".into(), json!(mt));
    if !(q4 && o.temperature.is_none()) {
        req.insert("temperature".into(), json!(o.temperature.unwrap_or(s.temperature)));
    }
    if !q4 {
        req.insert("top_p".into(), json!(s.top_p));
    }
    req.insert("stream".into(), json!(o.stream));
    req.insert("enable_thinking".into(), json!(thinking));
    if thinking {
        let e = if eff.is_empty() { "medium" } else { eff };
        let v = if q4 { lookup(&Q4_EFFORT, e, "medium") } else { lookup(&DS_EFFORT, e, "high") };
        req.insert("reasoning_effort".into(), json!(v));
    }
    if o.stream {
        req.insert("stream_options".into(), json!({"include_usage": true}));
    }
    add_tools_logprobs_extra(&mut req, o);
    Value::Object(req)
}

// ------------------------------------------------------------------ transport

fn http() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .pool_max_idle_per_host(POOL_MAX_IDLE)
            .tcp_keepalive(Duration::from_secs(60))
            .build()
            .expect("http client")
    })
}

fn window_cache() -> &'static Mutex<HashMap<(String, String), i64>> {
    static W: OnceLock<Mutex<HashMap<(String, String), i64>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(HashMap::new()))
}

/// on_retry(attempt, of, wait_s, reason), called before each retry wait so the user sees "Retrying in N s".
pub type OnRetry = Arc<dyn Fn(u32, u32, f64, &str) + Send + Sync>;

#[derive(Clone)]
pub struct LlmClient {
    pub settings: Arc<Settings>,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub timeout_s: u64,
    pub on_retry: Option<OnRetry>,
    window: Arc<Mutex<Option<i64>>>,
}

fn type_name_of(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() { "TimeoutError" } else if e.is_connect() { "ConnectionError" } else { "OSError" }
}

impl LlmClient {
    pub fn new(settings: Arc<Settings>) -> Self {
        let s = &settings.llm;
        Self {
            base_url: s.base_url.clone(),
            model: s.model.clone(),
            api_key: s.api_key.clone(),
            timeout_s: s.timeout_s.max(1) as u64,
            settings,
            on_retry: None,
            window: Arc::new(Mutex::new(None)),
        }
    }

    pub fn with_model(mut self, model: &str) -> Self {
        self.model = model.to_string();
        self
    }

    pub fn build_request(&self, messages: &[Value], o: &RequestOpts) -> Value {
        build_request(&self.settings, &self.model, messages, o)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url.trim_end_matches('/'), path)
    }

    async fn wait_retry(&self, attempt: u32, retries: u32, reason: &str, retry_after: Option<&str>) {
        let mut wait = (RETRY_BASE_S * 2f64.powi(attempt as i32)).min(RETRY_CAP_S);
        if let Some(ra) = retry_after.and_then(|r| r.trim().parse::<f64>().ok()) {
            wait = ra.max(0.0).min(RETRY_AFTER_MAX_S);
        }
        if let Some(cb) = &self.on_retry {
            cb(attempt + 1, retries, (wait * 10.0).round() / 10.0, reason);
        }
        tokio::time::sleep(Duration::from_secs_f64(wait)).await;
    }

    /// POST with retries before any response body is read (so nothing is streamed twice); other 4xx raise at once.
    async fn post(&self, path: &str, body: &Value) -> Result<reqwest::Response, LlmError> {
        if self.settings.fixes.full_trace {
            log_request(&self.settings.paths.data_dir, path, body);
        }
        let data = serde_json::to_vec(body).map_err(|e| LlmError(e.to_string()))?;
        let retries = self.settings.llm.max_retries.max(0) as u32;
        let timeout = Duration::from_secs(self.timeout_s);
        let mut attempt = 0u32;
        loop {
            let send = http().post(self.url(path)).header("Content-Type", "application/json")
                .header("Authorization", format!("Bearer {}", self.api_key)).body(data.clone()).send();
            let resp = match tokio::time::timeout(timeout, send).await {
                Err(_) => Err(("TimeoutError".to_string(), "timed out".to_string())),
                Ok(Err(e)) => Err((type_name_of(&e).to_string(), e.to_string())),
                Ok(Ok(r)) => Ok(r),
            };
            match resp {
                Err((kind, msg)) => {
                    if attempt < retries {
                        let reason: String = format!("{kind}: {msg}").chars().take(120).collect();
                        self.wait_retry(attempt, retries, &reason, None).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(LlmError(format!("connection to {path} failed after {} tries: {kind}: {msg}", attempt + 1)));
                }
                Ok(r) if r.status().as_u16() >= 400 => {
                    let status = r.status().as_u16();
                    let retry_after = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(String::from);
                    let txt = tokio::time::timeout(timeout, r.text()).await.ok().and_then(|t| t.ok()).unwrap_or_default();
                    if matches!(status, 408 | 409 | 429) || status >= 500 {
                        if attempt < retries {
                            self.wait_retry(attempt, retries, &format!("HTTP {status}"), retry_after.as_deref()).await;
                            attempt += 1;
                            continue;
                        }
                    }
                    let t: String = txt.chars().take(2000).collect();
                    return Err(LlmError(format!("HTTP {status} from {path}: {t}")));
                }
                Ok(r) => return Ok(r),
            }
        }
    }

    /// One non-streamed call. Dropping the future (Stop) aborts the HTTP request (fix L2).
    pub async fn chat(&self, messages: &[Value], o: &RequestOpts) -> Result<LlmResult, LlmError> {
        let t0 = Instant::now();
        let mut o = o.clone();
        o.stream = false;
        let body = self.build_request(messages, &o);
        let resp = self.post("/chat/completions", &body).await?;
        let raw = tokio::time::timeout(Duration::from_secs(self.timeout_s), resp.bytes()).await
            .map_err(|_| LlmError("reading /chat/completions timed out".into()))?
            .map_err(|e| LlmError(format!("reading /chat/completions failed: {e}")))?;
        let payload: Value = serde_json::from_slice(&raw)
            .map_err(|e| LlmError(format!("/chat/completions did not return JSON: {e}")))?;
        Ok(self.result_from_payload(payload, t0))
    }

    pub fn result_from_payload(&self, payload: Value, t0: Instant) -> LlmResult {
        let ch = payload.get("choices").and_then(|c| c.as_array()).and_then(|c| c.first()).cloned()
            .unwrap_or_else(|| json!({}));
        let msg = ch.get("message").cloned().filter(|m| m.is_object()).unwrap_or_else(|| json!({}));
        let mut res = LlmResult::default();
        res.content = py_str(msg.get("content"));
        res.reasoning = if !is_falsy(msg.get("reasoning_content")) { py_str(msg.get("reasoning_content")) }
                        else { py_str(msg.get("reasoning")) };
        for tc in msg.get("tool_calls").and_then(|t| t.as_array()).into_iter().flatten() {
            let f = tc.get("function").cloned().unwrap_or_else(|| json!({}));
            let id = tc.get("id").and_then(|i| i.as_str()).filter(|i| !i.is_empty()).map(String::from)
                .unwrap_or_else(|| format!("call_{}", res.tool_calls.len()));
            res.tool_calls.push(ToolCall { id, name: py_str(f.get("name")),
                                           arguments: parse_tool_args(f.get("arguments").unwrap_or(&Value::Null)) });
        }
        res.finish_reason = py_str(ch.get("finish_reason"));
        usage_into(&mut res, payload.get("usage").unwrap_or(&json!({})), &self.base_url);
        if let Some(lp) = ch.get("logprobs").filter(|l| !is_falsy(Some(l))) {
            res.logprobs = lp.get("content").cloned();
        }
        res.latency_s = t0.elapsed().as_secs_f64();
        res.raw = payload;
        res
    }

    /// Streamed call. Events go to `on_event` as they arrive; tool calls after the stream ends (as in Python).
    /// `should_stop()` true aborts the stream early (stall detector, Stop); dropping the future does the same.
    pub async fn stream(&self, messages: &[Value], o: &RequestOpts, should_stop: &(dyn Fn() -> bool + Sync),
                        on_event: &mut (dyn FnMut(StreamEvent) + Send)) -> Result<LlmResult, LlmError> {
        let t0 = Instant::now();
        let mut o = o.clone();
        o.stream = true;
        let mut body = self.build_request(messages, &o);
        body["stream_options"] = json!({"include_usage": true});
        let resp = self.post("/chat/completions", &body).await?;
        let idle = Duration::from_secs_f64((self.timeout_s as f64).min(STREAM_IDLE_S));
        let mut st = SseState::new(&self.base_url, t0);
        let mut bytes = resp.bytes_stream();
        let mut aborted = false;
        let cut = |kind: &str, msg: &str| LlmError(format!("{STREAM_CUT} {kind}: {msg}"));
        loop {
            if should_stop() {
                aborted = true;
                break;
            }
            match tokio::time::timeout(idle, bytes.next()).await {
                Err(_) => return Err(cut("TimeoutError", "timed out")),
                Ok(None) => break,
                Ok(Some(Err(e))) => return Err(cut(type_name_of(&e), &e.to_string())),
                Ok(Some(Ok(chunk))) => {
                    st.feed(&chunk, on_event).map_err(|m| cut("HTTPException", &m))?;
                }
            }
        }
        if !aborted {
            if !st.ended {
                // the body ended with neither [DONE] nor a finish_reason: a connection closed mid-reply
                return Err(cut("IncompleteRead", "IncompleteRead(0 bytes read)"));
            }
        }
        let mut res = st.res;
        for (_, slot) in st.tools {
            let args = parse_tool_args(&Value::String(slot.args));
            on_event(StreamEvent::ToolCall { id: slot.id.clone(), name: slot.name.clone(), arguments: args.clone() });
            res.tool_calls.push(ToolCall { id: slot.id, name: slot.name, arguments: args });
        }
        res.latency_s = t0.elapsed().as_secs_f64();
        res.aborted = aborted;
        res.raw = json!({"aborted": aborted});
        Ok(res)
    }

    /// GET /models (10 s), an error for HTTP >= 400 or a body that is not JSON.
    pub async fn models_raw(&self) -> Result<Vec<Value>, LlmError> {
        let send = http().get(self.url("/models")).header("Authorization", format!("Bearer {}", self.api_key)).send();
        let r = tokio::time::timeout(Duration::from_secs(10), send).await
            .map_err(|_| LlmError("GET /models timed out".into()))?
            .map_err(|e| LlmError(format!("GET /models failed: {e}")))?;
        let status = r.status().as_u16();
        let raw = tokio::time::timeout(Duration::from_secs(10), r.bytes()).await
            .map_err(|_| LlmError("GET /models timed out".into()))?
            .map_err(|e| LlmError(format!("GET /models failed: {e}")))?;
        let head: String = String::from_utf8_lossy(&raw[..raw.len().min(200)]).into_owned();
        if status >= 400 {
            return Err(LlmError(format!("GET /models returned HTTP {status}: {head}")));
        }
        let payload: Value = serde_json::from_slice(&raw)
            .map_err(|_| LlmError(format!("GET /models did not return JSON: {head}")))?;
        Ok(payload.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default())
    }

    pub async fn models(&self) -> Result<Vec<String>, LlmError> {
        Ok(self.models_raw().await?.iter().map(|m| py_str(m.get("id"))).collect())
    }

    /// Served context length (vLLM max_model_len / Anthropic max_input_tokens), cached per process and server; the
    /// config value when the server does not say (a failed lookup is not cached, so the next chat asks again).
    pub async fn context_window(&self) -> i64 {
        if let Some(w) = *self.window.lock().unwrap() {
            return w;
        }
        let key = (self.base_url.clone(), self.model.clone());
        let mut win = window_cache().lock().unwrap().get(&key).copied().unwrap_or(0);
        if win == 0 {
            if let Ok(ms) = self.models_raw().await {
                for m in ms {
                    let w = m.get("max_model_len").filter(|v| !is_falsy(Some(v)))
                        .or_else(|| m.get("max_input_tokens").filter(|v| !is_falsy(Some(v))));
                    if m.get("id").and_then(|i| i.as_str()) == Some(self.model.as_str()) {
                        if let Some(w) = w {
                            win = as_int(w);
                        }
                    }
                }
            }
            if win != 0 {
                window_cache().lock().unwrap().insert(key, win);
            }
        }
        let w = if win != 0 { win } else { self.settings.llm.max_model_len };
        *self.window.lock().unwrap() = Some(w);
        w
    }

    pub async fn healthy(&self) -> bool {
        self.models().await.is_ok()
    }
}

struct Slot {
    id: String,
    name: String,
    args: String,
}

/// SSE parser state for one streamed reply (Python stream_sync's loop body).
struct SseState {
    buf: Vec<u8>,
    res: LlmResult,
    tools: BTreeMap<i64, Slot>,
    first: bool,
    ended: bool,
    server: String,
    t0: Instant,
}

impl SseState {
    fn new(server: &str, t0: Instant) -> Self {
        Self { buf: vec![], res: LlmResult::default(), tools: BTreeMap::new(), first: true, ended: false,
               server: server.to_string(), t0 }
    }

    /// Feed bytes; complete lines are parsed. Err = a server error event inside the stream.
    fn feed(&mut self, chunk: &[u8], on_event: &mut (dyn FnMut(StreamEvent) + Send)) -> Result<(), String> {
        self.buf.extend_from_slice(chunk);
        while let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=i).collect();
            self.line(&line, on_event)?;
        }
        Ok(())
    }

    fn line(&mut self, line: &[u8], on_event: &mut (dyn FnMut(StreamEvent) + Send)) -> Result<(), String> {
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        let Some(data) = line.strip_prefix("data:") else { return Ok(()) };
        let data = data.trim();
        if data == "[DONE]" {
            self.ended = true;
            return Ok(());
        }
        let Ok(ev) = serde_json::from_str::<Value>(data) else { return Ok(()) };
        if let Some(er) = ev.get("error").filter(|e| !is_falsy(Some(e))) {
            if is_falsy(ev.get("choices")) {
                let msg = if er.is_object() { py_str(er.get("message")) } else { py_str(Some(er)) };
                let msg: String = msg.chars().take(300).collect();
                return Err(format!("server error in stream: {msg}"));
            }
        }
        if self.first {
            self.res.ttft_s = self.t0.elapsed().as_secs_f64();
            self.first = false;
        }
        if let Some(u) = ev.get("usage").filter(|u| !is_falsy(Some(u))) {
            let server = self.server.clone();
            usage_into(&mut self.res, u, &server);
        }
        for ch in ev.get("choices").and_then(|c| c.as_array()).into_iter().flatten() {
            let d = ch.get("delta").cloned().unwrap_or_else(|| json!({}));
            let r = if !is_falsy(d.get("reasoning_content")) { py_str(d.get("reasoning_content")) }
                    else { py_str(d.get("reasoning")) };
            if !r.is_empty() {
                self.res.reasoning.push_str(&r);
                on_event(StreamEvent::Reasoning(r));
            }
            let c = py_str(d.get("content"));
            if !c.is_empty() {
                self.res.content.push_str(&c);
                on_event(StreamEvent::Content(c));
            }
            for tc in d.get("tool_calls").and_then(|t| t.as_array()).into_iter().flatten() {
                let tc_id = tc.get("id").and_then(|i| i.as_str()).filter(|i| !i.is_empty()).map(String::from);
                let f = tc.get("function").cloned().unwrap_or_else(|| json!({}));
                let fname = py_str(f.get("name"));
                let idx = match tc.get("index").and_then(|i| i.as_i64()) {
                    Some(i) => i,
                    None => {
                        // a server that sends each call whole, without "index": a new id (or a name when the
                        // current call already has one) starts the next call
                        let last = self.tools.keys().next_back().copied().unwrap_or(-1);
                        let fresh = match self.tools.get(&last) {
                            None => true,
                            Some(cur) => match &tc_id {
                                Some(id) => *id != cur.id,
                                None => !fname.is_empty() && !cur.name.is_empty(),
                            },
                        };
                        if fresh { last + 1 } else { last }
                    }
                };
                let slot = self.tools.entry(idx).or_insert_with(|| Slot {
                    id: tc_id.clone().unwrap_or_else(|| format!("call_{idx}")), name: String::new(), args: String::new() });
                if let Some(id) = tc_id {
                    slot.id = id;
                }
                slot.name.push_str(&fname);
                slot.args.push_str(&py_str(f.get("arguments")));
            }
            let fr = py_str(ch.get("finish_reason"));
            if !fr.is_empty() {
                self.res.finish_reason = fr;
                self.ended = true;
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------ token estimate

fn py_isdigit(ch: char) -> bool {
    use unicode_general_category::{get_general_category, GeneralCategory as G};
    if get_general_category(ch) == G::DecimalNumber {
        return true;
    }
    // Numeric_Type=Digit (Python str.isdigit): superscripts, subscripts, circled / parenthesised / dingbat digits
    matches!(ch as u32, 0xB2 | 0xB3 | 0xB9 | 0x1369..=0x1371 | 0x19DA | 0x2070 | 0x2074..=0x2079 | 0x2080..=0x2089
        | 0x2460..=0x2468 | 0x2474..=0x247C | 0x2488..=0x2490 | 0x24EA | 0x24F5..=0x24FD | 0x24FF | 0x2776..=0x277E
        | 0x2780..=0x2788 | 0x278A..=0x2792 | 0x10A40..=0x10A43 | 0x1F100..=0x1F10A)
}

fn py_isalpha(ch: char) -> bool {
    use unicode_general_category::{get_general_category, GeneralCategory as G};
    matches!(get_general_category(ch), G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter
        | G::ModifierLetter | G::OtherLetter)
}

fn py_isspace(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch as u32, 0x1C..=0x1F)
}

fn is_mark(ch: char) -> bool {
    use unicode_general_category::{get_general_category, GeneralCategory as G};
    matches!(get_general_category(ch), G::NonspacingMark | G::SpacingMark | G::EnclosingMark)
}

/// Cheap token estimate for the served (Qwen) tokenizer, by character class (weights fitted against vLLM /tokenize;
/// Indic ~0.8, CJK ~0.5, other scripts ~0.3 per character). Same numbers as the Python harness.
pub fn estimate_tokens(text: &str) -> i64 {
    if text.is_empty() {
        return 0;
    }
    let (mut digits, mut letters, mut spaces, mut indic, mut wide, mut other, mut total) = (0i64, 0i64, 0i64, 0i64, 0i64, 0i64, 0i64);
    for ch in text.chars() {
        total += 1;
        let o = ch as u32;
        if o < 0x250 {
            if py_isdigit(ch) {
                digits += 1;
            } else if py_isalpha(ch) {
                letters += 1;
            } else if py_isspace(ch) {
                spaces += 1;
            }
        } else if py_isspace(ch) {
            spaces += 1;
        } else if (0x0900..=0x109F).contains(&o) {
            indic += 1;
        } else if (0x2E80..=0x9FFF).contains(&o) || (0xAC00..=0xD7AF).contains(&o) || (0xF900..=0xFAFF).contains(&o)
            || (0xFF00..=0xFFEF).contains(&o) || o >= 0x20000
        {
            wide += 1;
        } else if py_isalpha(ch) || py_isdigit(ch) || is_mark(ch) {
            other += 1;
        }
    }
    let punct = total - digits - letters - spaces - indic - wide - other;
    let f = digits as f64 + letters as f64 * 0.16 + indic as f64 * 0.8 + wide as f64 * 0.5 + other as f64 * 0.3
        + punct as f64 * 1.1 + spaces as f64 * 0.17;
    f as i64 + 1
}

#[cfg(test)]
mod tests;
