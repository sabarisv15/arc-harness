//! ArcMate end-to-end against a scripted OpenAI-compatible mock (no network, no keys): a user message goes through
//! the runtime, the harness orchestrator, the model gateway and back to the user channel; the plan tool and usage
//! booking are checked on the way. Run: `cargo test -j 2 --test arcmate_e2e`.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn read_request(s: &mut tokio::net::TcpStream) -> Option<Value> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 65536];
    loop {
        let n = s.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
            let len = head.lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
            while buf.len() < i + 4 + len {
                let n = s.read(&mut tmp).await.ok()?;
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            return serde_json::from_slice(&buf[i + 4..]).ok().or(Some(Value::Null));
        }
    }
}

/// First call: an update_plan tool call. Once a tool result is in the conversation: the final answer.
fn scripted(req: &Value) -> Value {
    let msgs = req["messages"].as_array().cloned().unwrap_or_default();
    let has_tool = msgs.iter().any(|m| m["role"] == "tool");
    let message = if has_tool {
        json!({"role": "assistant", "content": "All done: PLAN-OK"})
    } else {
        json!({"role": "assistant", "content": "", "tool_calls": [{"id": "call_1", "type": "function", "function": {
            "name": "update_plan", "arguments": json!({"plan": [{"step": "think", "status": "completed"},
                                                                {"step": "answer", "status": "in_progress"}]}).to_string()}}]})
    };
    json!({"id": "x", "object": "chat.completion", "model": "mock",
           "choices": [{"index": 0, "message": message, "finish_reason": if has_tool { "stop" } else { "tool_calls" }}],
           "usage": {"prompt_tokens": 100, "completion_tokens": 10, "total_tokens": 110}})
}

async fn mock_llm(calls: Arc<AtomicUsize>) -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let calls = calls.clone();
            tokio::spawn(async move {
                let Some(req) = read_request(&mut s).await else { return };
                let body = if req.get("messages").is_some() {
                    calls.fetch_add(1, Ordering::SeqCst);
                    scripted(&req)
                } else {
                    json!({"object": "list", "data": [{"id": "mock", "object": "model"}]})
                };
                let b = body.to_string();
                let resp = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{b}", b.len());
                let _ = s.write_all(resp.as_bytes()).await;
            });
        }
    });
    port
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn user_message_round_trip_with_plan_and_usage() {
    let calls = Arc::new(AtomicUsize::new(0));
    let port = mock_llm(calls.clone()).await;
    let dir = std::env::temp_dir().join(format!("arcmate-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let hc = concat!(env!("CARGO_MANIFEST_DIR"), "/arcmate/config.linux.yaml");
    let cfg = format!("harness_config: {hc}\nhome: {}\ndefault_model: mock\nsearch: harness\n\
        models:\n  - {{id: mock, protocol: openai, base_url: 'http://127.0.0.1:{port}/v1', model: mock, \
        caps: {{tools: true, max_context: 64000}}, prices: {{input: 1.0, output: 5.0}}}}\n", dir.join("home").display());
    let path = dir.join("arcmate.yaml");
    std::fs::write(&path, cfg).unwrap();
    let f = arc_harness::arcmate::cli::parse(&["--config".to_string(), path.display().to_string()]);
    let r = arc_harness::arcmate::cli::boot(&f, true).await.expect("boot");

    r.user_message("e2e", "Make a plan and answer.", &[]).expect("send");
    assert!(arc_harness::arcmate::cli::wait_quiet(&r, "e2e", 120.0).await, "session did not go quiet");

    let replies: Vec<String> = r.store.messages("e2e", 0).into_iter().filter(|m| m["role"] == "assistant")
        .map(|m| m["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(replies.iter().any(|t| t.contains("PLAN-OK")), "final reply missing: {replies:?}");
    let plan = r.store.plan("e2e", "/root").unwrap_or_default();
    assert_eq!(plan["plan"].as_array().map(|a| a.len()), Some(2), "plan not stored: {plan}");
    assert!(calls.load(Ordering::SeqCst) >= 2, "expected a tool round trip");
    let u = r.store.usage_totals("e2e", 0.0);
    assert!(u["prompt_tokens"].as_i64().unwrap_or(0) >= 200, "usage not booked: {u}");
    assert!(u["cost_usd"].as_f64().unwrap_or(0.0) > 0.0, "cost not computed: {u}");
}
