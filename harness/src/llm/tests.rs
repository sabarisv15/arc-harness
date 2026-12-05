use super::*;
use crate::config::{load_yaml_into, Settings};
use std::sync::atomic::Ordering;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden.json")).unwrap()
}

// ---------------------------------------------------------------- differential tests against the Python harness

#[test]
fn estimate_tokens_matches_python() {
    for c in golden()["estimate_tokens"].as_array().unwrap() {
        let t = c["text"].as_str().unwrap();
        assert_eq!(estimate_tokens(t), c["expected"].as_i64().unwrap(), "{t:?}");
    }
}

#[test]
fn parse_tool_args_matches_python() {
    for c in golden()["parse_tool_args"].as_array().unwrap() {
        assert_eq!(Value::Object(parse_tool_args(&c["raw"])), c["expected"], "{}", c["raw"]);
    }
}

#[test]
fn normalize_messages_matches_python() {
    for c in golden()["normalize_messages"].as_array().unwrap() {
        let msgs = c["messages"].as_array().unwrap();
        assert_eq!(Value::Array(normalize_messages(msgs)), c["expected"], "{}", c["messages"]);
    }
}

fn opts_from(o: &Value) -> RequestOpts {
    RequestOpts {
        tools: o.get("tools").and_then(|t| t.as_array()).cloned(),
        effort: o.get("effort").map(|e| serde_json::from_value(e.clone()).unwrap()),
        reasoning_effort: o.get("reasoning_effort").and_then(|v| v.as_str()).map(String::from),
        thinking_budget: o.get("thinking_budget").and_then(|v| v.as_i64()),
        max_tokens: o.get("max_tokens").and_then(|v| v.as_i64()),
        enable_thinking: o.get("enable_thinking").and_then(|v| v.as_bool()),
        temperature: o.get("temperature").and_then(|v| v.as_f64()),
        stream: o.get("stream").and_then(|v| v.as_bool()).unwrap_or(false),
        logprobs: o.get("logprobs").and_then(|v| v.as_bool()).unwrap_or(false),
        top_logprobs: o.get("top_logprobs").and_then(|v| v.as_i64()).unwrap_or(0),
        model: o.get("model").and_then(|v| v.as_str()).map(String::from),
        extra: o.get("extra").and_then(|v| v.as_object()).cloned(),
        tool_choice: o.get("tool_choice").cloned(),
        deadline: None,
    }
}

#[test]
fn build_request_matches_python() {
    std::env::remove_var("ARCNAVE_BAD_WORDS");
    let g = golden();
    let cases = g["build_request"].as_array().unwrap();
    assert!(cases.len() > 200);
    for c in cases {
        let mut s = Settings::default();
        load_yaml_into(&mut s, c["yaml"].as_str().unwrap(), &mut vec![]).unwrap();
        let model = s.llm.model.clone();
        let o = opts_from(&c["opts"]);
        let got = build_request(&s, &model, c["messages"].as_array().unwrap(), &o);
        // one intended divergence from Python (2026-11-29, dashscope_sends_the_calls_own_thinking_budget): on the
        // dashscope template a call's own thinking budget is sent as thinking_budget instead of the effort level
        let mut expected = c["expected"].clone();
        if s.llm.template == "dashscope" && expected["enable_thinking"] == true {
            if let (Some(tb), Some(mt)) = (o.thinking_budget.filter(|b| *b > 0), expected["max_tokens"].as_i64()) {
                let e = expected.as_object_mut().unwrap();
                e.remove("reasoning_effort");
                e.insert("thinking_budget".into(), json!(1024i64.max(tb.min(mt - 1))));
            } else {
                // Intended divergence: DS_EFFORT now maps "medium" -> "medium" (DashScope supports medium directly)
                // instead of silently escalating standard/medium effort to "high".
                let eff_in = o.reasoning_effort.as_deref()
                    .filter(|v| !v.is_empty())
                    .or_else(|| o.effort.as_ref().map(|e| e.reasoning_effort.as_str()).filter(|v| !v.is_empty()))
                    .unwrap_or(s.llm.default_effort.as_str());
                let ml = o.model.as_deref().unwrap_or(&model).to_lowercase();
                let q4 = ml.starts_with("qwen4") || ml.starts_with("qwen-4");
                if !q4 && (eff_in.is_empty() || eff_in == "medium") && expected.get("reasoning_effort") == Some(&json!("high")) {
                    expected.as_object_mut().unwrap().insert("reasoning_effort".into(), json!("medium"));
                }
            }
        }
        assert_eq!(got, expected, "\nyaml: {}\nopts: {}\nmessages: {}", c["yaml"], c["opts"], c["messages"]);
    }
}

#[test]
fn l1_dashscope_strips_private_part_keys() {
    let mut s = Settings::default();
    load_yaml_into(&mut s, "llm:\n  model: qwen4-max-preview\n  template: dashscope\n", &mut vec![]).unwrap();
    let msgs = vec![json!({"role": "user", "content": [
        {"type": "text", "text": "page", "_label": "C:\\Users\\x\\secret.pdf p1"},
        {"type": "image_url", "image_url": {"url": "data:,"}, "_tokens": 99}]})];
    let body = build_request(&s, "qwen4-max-preview", &msgs, &RequestOpts::default());
    let parts = body["messages"][0]["content"].as_array().unwrap();
    assert_eq!(parts[0], json!({"type": "text", "text": "page"}));
    assert_eq!(parts[1], json!({"type": "image_url", "image_url": {"url": "data:,"}}));
    assert!(msgs[0]["content"][0].get("_label").is_some()); // the stored message keeps its metadata
}

#[test]
fn hy4_template_sends_only_values_its_chat_template_accepts() {
    let mut s = Settings::default();
    load_yaml_into(&mut s, "llm:\n  model: hy4-flash\n  template: hy4\n  temperature: 0.9\n  top_p: 1.0\n  top_k: 0\n  use_thinking_budget: true\n",
                   &mut vec![]).unwrap();
    let msgs = user("hi");
    for (eff, want) in [("low", "high"), ("medium", "high"), ("high", "high"), ("xhigh", "max"), ("max", "max")] {
        let o = RequestOpts { reasoning_effort: Some(eff.into()), thinking_budget: Some(4000), ..Default::default() };
        let b = build_request(&s, "hy4-flash", &msgs, &o);
        assert_eq!(b["chat_template_kwargs"]["reasoning_effort"], want, "{eff}");
        assert!(b.get("thinking_token_budget").is_none() && b.get("vllm_xargs").is_none(), "{b}");
        assert!(b["chat_template_kwargs"].get("enable_thinking").is_none() && b.get("top_k").is_none(), "{b}");
        assert_eq!((b["temperature"].as_f64(), b["top_p"].as_f64()), (Some(0.9), Some(1.0)));
    }
    let o = RequestOpts { enable_thinking: Some(false), reasoning_effort: Some("low".into()), ..Default::default() };
    let b = build_request(&s, "hy4-flash", &msgs, &o);
    assert_eq!(b["chat_template_kwargs"]["reasoning_effort"], "no_think");
    assert_eq!(b["temperature"].as_f64(), Some(0.9)); // no qwen no-think sampling swap
    s.fixes.keep_loop_thinking = true;
    let b = build_request(&s, "hy4-flash", &msgs, &RequestOpts::default());
    assert_eq!(b["chat_template_kwargs"]["preserved_thinking"], true);
    assert!(b["chat_template_kwargs"].get("preserve_thinking").is_none());
}

#[test]
fn inkling_template_sends_only_effort_map_keys() {
    let mut s = Settings::default();
    load_yaml_into(&mut s, "llm:\n  model: inkling-2-mini\n  template: inkling\n  temperature: 1.0\n  top_p: 1.0\n  top_k: 0\n  use_thinking_budget: true\n",
                   &mut vec![]).unwrap();
    s.fixes.keep_loop_thinking = true;
    let msgs = user("hi");
    for (eff, want) in [("low", "low"), ("medium", "medium"), ("high", "high"), ("xhigh", "xhigh"), ("max", "max"), ("odd", "medium")] {
        let o = RequestOpts { reasoning_effort: Some(eff.into()), thinking_budget: Some(4000), ..Default::default() };
        let b = build_request(&s, "inkling-2-mini", &msgs, &o);
        assert_eq!(b["chat_template_kwargs"], json!({"reasoning_effort": want}), "{eff}");
        assert!(b.get("thinking_token_budget").is_none() && b.get("vllm_xargs").is_none(), "{b}");
        assert_eq!((b["temperature"].as_f64(), b["top_p"].as_f64()), (Some(1.0), Some(1.0)));
    }
    let o = RequestOpts { enable_thinking: Some(false), reasoning_effort: Some("high".into()), ..Default::default() };
    let b = build_request(&s, "inkling-2-mini", &msgs, &o);
    assert_eq!(b["chat_template_kwargs"], json!({"reasoning_effort": "none"}));
    assert_eq!(b["temperature"].as_f64(), Some(1.0)); // no qwen no-think sampling swap
}

#[test]
fn gemma4_template_uses_enable_thinking_and_card_sampling() {
    let mut s = Settings::default();
    load_yaml_into(&mut s, "llm:\n  model: gemma-4-31B-it\n  template: gemma4\n  temperature: 1.0\n  top_p: 0.95\n  top_k: 64\n  use_thinking_budget: true\n",
                   &mut vec![]).unwrap();
    let msgs = user("hi");
    let o = RequestOpts { reasoning_effort: Some("high".into()), thinking_budget: Some(4000), ..Default::default() };
    let b = build_request(&s, "gemma-4-31B-it", &msgs, &o);
    assert_eq!(b["chat_template_kwargs"]["enable_thinking"], true);
    assert!(b["chat_template_kwargs"].get("reasoning_effort").is_none(), "{b}");
    assert!(b.get("thinking_token_budget").is_none() && b.get("vllm_xargs").is_none(), "{b}");
    assert_eq!((b["temperature"].as_f64(), b["top_p"].as_f64(), b["top_k"].as_i64()), (Some(1.0), Some(0.95), Some(64)));
    let o = RequestOpts { enable_thinking: Some(false), ..Default::default() };
    let b = build_request(&s, "gemma-4-31B-it", &msgs, &o);
    assert_eq!(b["chat_template_kwargs"]["enable_thinking"], false);
    assert_eq!((b["temperature"].as_f64(), b["top_p"].as_f64()), (Some(1.0), Some(0.95)));
}

#[test]
fn log_body_replaces_images_by_size() {
    let b = json!({"messages": [{"role": "user", "content": [{"type": "image_url", "image_url": {"url": "data:abcd"}},
                                                               {"type": "text", "text": "t"}]}]});
    let l = log_body(&b);
    assert_eq!(l["messages"][0]["content"][0], json!({"type": "image_url", "omitted_bytes": 9}));
    assert_eq!(l["messages"][0]["content"][1]["text"], "t");
}

#[test]
fn cached_tokens_absent_means_zero_once_seen() {
    let srv = "http://cache-test";
    assert_eq!(cached_from_usage(&json!({"prompt_tokens": 5}), srv), None);
    assert_eq!(cached_from_usage(&json!({"prompt_tokens_details": {"cached_tokens": 3}}), srv), Some(3));
    assert_eq!(cached_from_usage(&json!({"prompt_tokens": 5}), srv), Some(0));
}

// ---------------------------------------------------------------- transport against a scripted local server

#[derive(Clone)]
struct Mock {
    base: String,
    hits: Arc<Mutex<Vec<String>>>,
}

/// A local HTTP server answering each request with the next scripted response (raw bytes; `None` = sleep 5 s
/// before closing, to hold a stream open). Every response closes its connection.
async fn mock(script: Vec<Vec<Option<&'static str>>>) -> Mock {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let hits = Arc::new(Mutex::new(vec![]));
    let script = Arc::new(Mutex::new(script.into_iter()));
    let h = hits.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = l.accept().await else { return };
            let script = script.clone();
            let h = h.clone();
            tokio::spawn(async move {
                let mut buf = vec![];
                let mut tmp = [0u8; 4096];
                let head_end = loop {
                    let n = sock.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break i + 4;
                    }
                };
                let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                let len = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")
                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                while buf.len() < head_end + len {
                    let n = sock.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                h.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(head.lines().next().unwrap_or("").to_string());
                let parts = script.lock().unwrap_or_else(std::sync::PoisonError::into_inner).next().unwrap_or_else(|| vec![Some(
                    "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 9\r\nConnection: close\r\n\r\nno script")]);
                for p in parts {
                    match p {
                        Some(t) => {
                            let _ = sock.write_all(t.as_bytes()).await;
                            let _ = sock.flush().await;
                        }
                        None => tokio::time::sleep(Duration::from_secs(5)).await,
                    }
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    Mock { base, hits }
}

fn client(base: &str, retries: i64) -> LlmClient {
    let mut s = Settings::default();
    s.llm.base_url = base.to_string();
    s.llm.max_retries = retries;
    s.llm.timeout_s = 20;
    LlmClient::new(Arc::new(s))
}

fn user(t: &str) -> Vec<Value> {
    vec![json!({"role": "user", "content": t})]
}

const SSE_HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

fn json_resp(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len())
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[tokio::test]
async fn retries_5xx_with_retry_after_then_succeeds() {
    let ok = leak(json_resp(r#"{"choices":[{"message":{"content":"hi","tool_calls":[{"id":"c1","function":{"name":"bash","arguments":"{\"cmd\": \"ls\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":7,"completion_tokens":2}}"#));
    let m = mock(vec![
        vec![Some("HTTP/1.1 503 Service Unavailable\r\nRetry-After: 0\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbusy")],
        vec![Some(ok)],
    ]).await;
    let mut c = client(&m.base, 3);
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    c.on_retry = Some(Arc::new(move |a, of, w, r: &str| s2.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((a, of, w, r.to_string()))));
    let r = c.chat(&user("x"), &RequestOpts::default()).await.unwrap();
    assert_eq!((r.content.as_str(), r.finish_reason.as_str(), r.prompt_tokens), ("hi", "tool_calls", 7));
    assert_eq!(r.tool_calls[0].name, "bash");
    assert_eq!(r.tool_calls[0].arguments["cmd"], "ls");
    // LOG-01-440: Retry-After 0 does not undercut the backoff (0.5 s on the first retry, plus up to 25% jitter)
    let got = seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!((got.len(), got[0].0, got[0].1, got[0].3.as_str()), (1, 1, 3, "HTTP 503"));
    assert!(got[0].2 >= 0.5 && got[0].2 <= 0.7, "{got:?}");
    assert_eq!(m.hits.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), 2);
}

#[tokio::test]
async fn client_error_is_not_retried() {
    let m = mock(vec![vec![Some(
        "HTTP/1.1 400 Bad Request\r\nContent-Length: 16\r\nConnection: close\r\n\r\ncontext too long")]]).await;
    let e = client(&m.base, 3).chat(&user("x"), &RequestOpts::default()).await.unwrap_err();
    assert_eq!(e.0, "HTTP 400 from /chat/completions: context too long");
    assert_eq!(m.hits.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), 1);
}

#[tokio::test]
async fn connection_refused_retried_then_reported() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    drop(l);
    let e = client(&base, 1).chat(&user("x"), &RequestOpts::default()).await.unwrap_err();
    assert!(e.0.starts_with("connection to /chat/completions failed after 2 tries"), "{e}");
}

#[tokio::test]
async fn stream_assembles_text_reasoning_tools_usage() {
    let body = concat!(
        "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"think \"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"read\",\"arguments\":\"{\\\"path\\\":\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"/work/x\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"id\":\"b\",\"function\":{\"name\":\"bash\",\"arguments\":\"{}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":11,\"completion_tokens\":4,\"prompt_tokens_details\":{\"cached_tokens\":8}}}\n\n",
        "data: [DONE]\n\n");
    let m = mock(vec![vec![Some(SSE_HEAD), Some(body)]]).await;
    let mut evs = vec![];
    let r = client(&m.base, 0).stream(&user("x"), &RequestOpts::default(), &|| false, &mut |e| evs.push(e)).await.unwrap();
    assert_eq!((r.content.as_str(), r.reasoning.as_str()), ("Hello", "think "));
    assert_eq!((r.prompt_tokens, r.completion_tokens, r.cached_tokens), (11, 4, Some(8)));
    assert_eq!(r.finish_reason, "tool_calls");
    let names: Vec<_> = r.tool_calls.iter().map(|t| (t.id.as_str(), t.name.as_str())).collect();
    assert_eq!(names, vec![("a", "read"), ("b", "bash")]);
    assert_eq!(r.tool_calls[0].arguments["path"], "/work/x");
    assert!(matches!(evs.last(), Some(StreamEvent::ToolCall { .. })));
    assert!(!r.aborted);
}

#[tokio::test]
async fn stream_without_end_is_a_cut() {
    let m = mock(vec![vec![Some(SSE_HEAD), Some("data: {\"choices\":[{\"delta\":{\"content\":\"half a sen\"}}]}\n\n")]]).await;
    let e = client(&m.base, 0).stream(&user("x"), &RequestOpts::default(), &|| false, &mut |_| {}).await.unwrap_err();
    assert!(e.is_stream_cut(), "{e}");
}

#[tokio::test]
async fn server_error_event_is_a_cut() {
    let m = mock(vec![vec![Some(SSE_HEAD), Some("data: {\"error\":{\"message\":\"overloaded\"}}\n\n")]]).await;
    let e = client(&m.base, 0).stream(&user("x"), &RequestOpts::default(), &|| false, &mut |_| {}).await.unwrap_err();
    assert_eq!(e.0, "stream cut: HTTPException: server error in stream: overloaded");
}

#[tokio::test]
async fn last_line_without_newline_is_dropped_as_sse_says() {
    // WHATWG SSE: an incomplete event at the end of the body is not dispatched (same as the Python harness)
    let m = mock(vec![vec![Some(SSE_HEAD), Some("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]")]]).await;
    let e = client(&m.base, 0).stream(&user("x"), &RequestOpts::default(), &|| false, &mut |_| {}).await.unwrap_err();
    assert!(e.is_stream_cut());
}

#[tokio::test]
async fn should_stop_aborts_the_stream() {
    let m = mock(vec![vec![Some(SSE_HEAD), Some("data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\n"), None,
                           Some("data: [DONE]\n\n")]]).await;
    let stop = std::sync::atomic::AtomicBool::new(false);
    let t = Instant::now();
    let r = client(&m.base, 0).stream(&user("x"), &RequestOpts::default(), &|| stop.load(Ordering::SeqCst),
                                      &mut |_| stop.store(true, Ordering::SeqCst)).await.unwrap();
    assert!(r.aborted && r.content == "a");
    assert!(t.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn l2_dropping_a_call_ends_the_retry_wait() {
    let m = mock(vec![vec![Some("HTTP/1.1 503 X\r\nRetry-After: 30\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")]]).await;
    let c = client(&m.base, 5);
    let t = Instant::now();
    let r = tokio::time::timeout(Duration::from_millis(800), c.chat(&user("x"), &RequestOpts::default())).await;
    assert!(r.is_err() && t.elapsed() < Duration::from_secs(2)); // cancelled, not a 30 s sleep
}

#[tokio::test]
async fn context_window_asked_once_per_process() {
    let models = leak(json_resp(r#"{"data":[{"id":"other","max_model_len":1},{"id":"qwen3.8-27b","max_model_len":65536}]}"#));
    let m = mock(vec![vec![Some(models)]]).await;
    let c1 = client(&m.base, 0);
    assert_eq!(c1.context_window().await, 65536);
    let c2 = client(&m.base, 0);
    assert_eq!(c2.context_window().await, 65536);
    assert_eq!(m.hits.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().filter(|h| h.contains("/models")).count(), 1);
}

#[tokio::test]
async fn models_error_status_is_an_error() {
    let m = mock(vec![vec![Some("HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\nConnection: close\r\n\r\n{\"err\":\"no\"}")],
                      vec![Some("HTTP/1.1 401 Unauthorized\r\nContent-Length: 12\r\nConnection: close\r\n\r\n{\"err\":\"no\"}")]]).await;
    let c = client(&m.base, 0);
    assert!(c.models().await.unwrap_err().0.contains("HTTP 401"));
    assert!(!c.healthy().await);
    // a failed lookup falls back to the config value and is not cached for the next client
    let w = client(&m.base, 0).context_window().await;
    assert_eq!(w, 131072);
}

/// 2026-11-26 (Terminal-Bench: single calls of up to 34,770 thinking tokens): llm.max_thinking_tokens caps thinking
/// on the Model Studio template as Claude Code's MAX_THINKING_TOKENS does (at most max_tokens - 1, never below 1,024);
/// the effort level is left out because Model Studio refuses the two together. 0 keeps the request as it was.
#[test]
fn dashscope_thinking_cap_replaces_the_effort_level() {
    let mut s = Settings::default();
    load_yaml_into(&mut s, "llm:\n  model: qwen3.8-flash\n  template: dashscope\n", &mut vec![]).unwrap();
    let o = RequestOpts { max_tokens: Some(64000), ..Default::default() };
    let b = build_request(&s, "qwen3.8-flash", &user("hi"), &o);
    assert!(b.get("thinking_budget").is_none() && b.get("reasoning_effort").is_some());
    s.llm.max_thinking_tokens = 16000;
    let b = build_request(&s, "qwen3.8-flash", &user("hi"), &o);
    assert_eq!(b["thinking_budget"], 16000);
    assert!(b.get("reasoning_effort").is_none() && b["enable_thinking"] == true);
    let b = build_request(&s, "qwen3.8-flash", &user("hi"), &RequestOpts { max_tokens: Some(4000), ..Default::default() });
    assert_eq!(b["thinking_budget"], 3999);
    s.llm.max_thinking_tokens = 100;
    assert_eq!(build_request(&s, "qwen3.8-flash", &user("hi"), &o)["thinking_budget"], 1024);
    let off = RequestOpts { enable_thinking: Some(false), ..Default::default() };
    assert!(build_request(&s, "qwen3.8-flash", &user("hi"), &off).get("thinking_budget").is_none());
}

/// 2026-11-29: a call's own budget (the picture call asks for 3,000) reaches Model Studio as thinking_budget, without
/// the effort level; before, it was dropped and the picture call thought uncapped past its 300 s limit.
#[test]
fn dashscope_sends_the_calls_own_thinking_budget() {
    let mut s = Settings::default();
    load_yaml_into(&mut s, "llm:\n  model: qwen3.8-flash\n  template: dashscope\n", &mut vec![]).unwrap();
    let o = RequestOpts { max_tokens: Some(16000), thinking_budget: Some(3000), ..Default::default() };
    let b = build_request(&s, "qwen3.8-flash", &user("hi"), &o);
    assert_eq!(b["thinking_budget"], 3000);
    assert!(b.get("reasoning_effort").is_none() && b["enable_thinking"] == true);
    s.llm.max_thinking_tokens = 16000;      // the call's own budget wins over the global cap
    assert_eq!(build_request(&s, "qwen3.8-flash", &user("hi"), &o)["thinking_budget"], 3000);
    let off = RequestOpts { enable_thinking: Some(false), thinking_budget: Some(3000), ..Default::default() };
    assert!(build_request(&s, "qwen3.8-flash", &user("hi"), &off).get("thinking_budget").is_none());
}

#[test]
fn empty_200_is_reported_with_its_shape() {
    // P0-A CC1-21-18: HTTP 200 without a model message names content type, body kind and size
    assert!(empty_reply_problem(&json!({"choices": [{"message": {"content": "hi"}}]}), "application/json", 40).is_none());
    let m = empty_reply_problem(&json!({}), "text/html", 12).unwrap();
    assert!(m.contains("empty or malformed response") && m.contains("text/html") && m.contains("12 bytes"), "{m}");
    let m = empty_reply_problem(&json!({"error": {"message": "quota"}}), "application/json", 30).unwrap();
    assert!(m.contains("an error object") && m.contains("quota"), "{m}");
}

#[test]
fn prefix_divergence_names_the_first_edit() {
    // P0-C BUILD-32-01 / BUILD-32-02 / GH1-20-357
    let req = |model: &str, tools: usize, msgs: Value| json!({"model": model, "stream": true, "max_tokens": 10,
        "tools": (0..tools).map(|i| json!({"name": format!("t{i}")})).collect::<Vec<_>>(), "messages": msgs});
    let m = |r: &str, c: &str| json!({"role": r, "content": c});
    let a = req("m", 2, json!([m("system", "S"), m("user", "u1")]));
    let b = req("m", 2, json!([m("system", "S"), m("user", "u1"), m("assistant", "a1"), m("user", "u2")]));
    assert_eq!(prefix_divergence(&a, &b), None, "appending only");
    let mut c = b.clone();
    c["max_tokens"] = json!(99);
    c["stream"] = json!(false);
    assert_eq!(prefix_divergence(&b, &c), None, "parameters outside the prefix");
    assert!(prefix_divergence(&a, &req("n", 2, json!([]))).unwrap().starts_with("model"));
    assert!(prefix_divergence(&a, &req("m", 3, json!([]))).unwrap().starts_with("tools: 2 -> 3"));
    let d = req("m", 2, json!([m("system", "S2"), m("user", "u1")]));
    assert_eq!(prefix_divergence(&a, &d).unwrap(), "system: message 0 changed");
    let e = req("m", 2, json!([m("system", "S"), m("user", "u1 edited"), m("assistant", "a1")]));
    assert_eq!(prefix_divergence(&b, &e).unwrap(), "messages: message 1 (user) of 4 changed");
    let f = req("m", 2, json!([m("system", "S")]));
    assert!(prefix_divergence(&a, &f).unwrap().contains("1 of 2 earlier messages left out"));
}

#[test]
fn served_model_check_allows_aliases_only() {
    // P0-E GH1-20-213 / GH1-20-254
    assert!(!served_model_mismatch("qwen3.8-flash", "qwen3.8-flash"));
    assert!(!served_model_mismatch("qwen3.8-flash", "Qwen3.8-Flash-2026-11-01"));
    assert!(!served_model_mismatch("deepseek-v4", "deepseek/deepseek-v4"));
    assert!(!served_model_mismatch("m", ""));
    assert!(served_model_mismatch("qwen3.8-flash", "qwen3.8-max"));
}


/// CC1-21-6 / LOG-01-440: TLS failures are not retried; CC1-21-9: an HTML error page is shown by its title
#[test]
fn tls_and_html_error_text() {
    assert!(tls_failure("error sending request: client error (Connect): invalid peer certificate: UnknownIssuer"));
    assert!(!tls_failure("error sending request: connection refused"));
    assert_eq!(error_body_text("<!DOCTYPE html><html><head><title> 502 Bad Gateway </title></head><body>x</body></html>"),
               "HTML error page: 502 Bad Gateway");
    assert_eq!(error_body_text("context too long"), "context too long");
}

/// CC2-17-18 effort cap; W007-10 step down
#[test]
fn effort_cap_and_step_down() {
    assert_eq!(cap_effort("max", "high"), "high");
    assert_eq!(cap_effort("low", "high"), "low");
    assert_eq!(cap_effort("xhigh", ""), "xhigh");
    assert_eq!(cap_effort("xhigh", "max"), "xhigh");
    assert_eq!(lower_effort("max"), Some("xhigh"));
    assert_eq!(lower_effort("low"), Some("minimal"));
    assert_eq!(lower_effort("minimal"), None);
    let mut s = Settings::default();
    s.llm.max_effort = "high".into();
    let o = RequestOpts { reasoning_effort: Some("max".into()), ..Default::default() };
    let body = build_request(&s, "m", &[serde_json::json!({"role": "user", "content": "x"})], &o);
    assert!(!body.to_string().contains("\"max\""), "{body}");
}

#[test]
fn cache_breakpoints_skips_tool_role() {
    let msgs = vec![
        serde_json::json!({"role": "system", "content": "sys"}),
        serde_json::json!({"role": "user", "content": "hi"}),
        serde_json::json!({"role": "assistant", "content": "running", "tool_calls": [{"id": "1"}]}),
        serde_json::json!({"role": "tool", "tool_call_id": "1", "content": "tool output"}),
    ];
    let out = cache_breakpoints(msgs);
    assert!(out[0]["content"].is_array(), "system should get cache_control");
    assert!(out[2]["content"].is_array(), "last assistant text should get cache_control");
    assert!(out[3]["content"].is_string(), "tool role content must remain a string");
    assert_eq!(out[3]["content"].as_str(), Some("tool output"));
}

#[test]
fn normalize_messages_handles_consecutive_malformed_user_contents_without_panic() {
    let msgs = vec![
        serde_json::json!({"role": "user", "content": null}),
        serde_json::json!({"role": "user", "content": {"unexpected": 1}}),
        serde_json::json!({"role": "user", "content": [{"type": "text", "text": "ok"}]}),
        serde_json::json!({"role": "user", "content": "tail"}),
    ];
    let out = normalize_messages(&msgs);
    assert!(!out.is_empty());
    assert_eq!(out.last().and_then(|m| m.get("role")).and_then(|r| r.as_str()), Some("user"));
}


// ---- bug from benchmark logs: the in-flight call had no bound tied to the wall budget (max_wall_s=360 -> 480-650 s)

#[tokio::test]
async fn stream_deadline_keeps_partial_text_and_drops_tool_calls() {
    let m = mock(vec![vec![
        Some(SSE_HEAD),
        Some("data: {\"choices\":[{\"delta\":{\"content\":\"partial answer\"}}]}\n\n"),
        Some("data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"cmd\\\": \\\"l\"}}]}}]}\n\n"),
        None,
    ]]).await;
    let o = RequestOpts { deadline: Some(Instant::now() + Duration::from_millis(700)), ..Default::default() };
    let t = Instant::now();
    let r = client(&m.base, 0).stream(&user("x"), &o, &|| false, &mut |_| {}).await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(3), "deadline not honoured: {:?}", t.elapsed());
    assert_eq!(r.finish_reason, FINISH_DEADLINE);
    assert!(r.aborted);
    assert_eq!(r.content, "partial answer");
    assert!(r.tool_calls.is_empty(), "cut tool call arguments must not run");
}

#[tokio::test]
async fn stream_deadline_before_headers_returns_empty_deadline_result() {
    let m = mock(vec![vec![None]]).await;
    let o = RequestOpts { deadline: Some(Instant::now() + Duration::from_millis(400)), ..Default::default() };
    let t = Instant::now();
    let r = client(&m.base, 0).stream(&user("x"), &o, &|| false, &mut |_| {}).await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    assert_eq!(r.finish_reason, FINISH_DEADLINE);
    assert!(r.content.is_empty());
}

#[tokio::test]
async fn chat_deadline_fails_fast() {
    let m = mock(vec![vec![None]]).await;
    let o = RequestOpts { deadline: Some(Instant::now() + Duration::from_millis(400)), ..Default::default() };
    let t = Instant::now();
    let e = client(&m.base, 0).chat(&user("x"), &o).await.unwrap_err();
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
    assert!(e.0.starts_with("deadline"), "{}", e.0);
}

#[tokio::test]
async fn stream_without_deadline_is_unchanged() {
    let m = mock(vec![vec![Some(SSE_HEAD), Some("data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n")]]).await;
    let r = client(&m.base, 0).stream(&user("x"), &RequestOpts::default(), &|| false, &mut |_| {}).await.unwrap();
    assert_eq!((r.content.as_str(), r.finish_reason.as_str(), r.aborted), ("ok", "stop", false));
}
