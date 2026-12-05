//! A24 (Claude Code changelog regression items l.105, 205, 422, 1287): the 2026-11-17 compaction fixes with
//! fixes.budget_context_fixes on — a missing or cut summary, dense blobs in kept user messages, silent drops, the
//! reserve, the warning before a compaction, restated notes, dropped images and thinking in the kept tail.
use super::*;
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Answers summariser calls with the scripted (content, finish_reason) pairs in order; counts the calls.
async fn scripted(replies: Vec<(&'static str, &'static str)>) -> (String, Arc<Mutex<usize>>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let n = Arc::new(Mutex::new(0usize));
    let n2 = n.clone();
    let replies = Arc::new(replies);
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let (n, replies) = (n2.clone(), replies.clone());
            tokio::spawn(async move {
                let (mut buf, mut tmp) = (vec![], [0u8; 65536]);
                loop {
                    let k = s.read(&mut tmp).await.unwrap_or(0);
                    if k == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..k]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                }
                if !String::from_utf8_lossy(&buf).lines().next().unwrap_or("").contains("/chat/completions") {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found
Content-Length: 0
Connection: close

").await;
                    let _ = s.shutdown().await;
                    return;
                }
                let i = {
                    let mut g = n.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    *g += 1;
                    *g - 1
                };
                let (c, f) = replies.get(i).copied().unwrap_or(("SUMMARY", "stop"));
                let body = json!({"choices": [{"message": {"content": c}, "finish_reason": f}],
                                  "usage": {"prompt_tokens": 500, "completion_tokens": 40}}).to_string();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    (base, n)
}

fn settings(url: &str) -> Settings {
    let mut s = Settings::default();
    s.fixes.budget_context_fixes = true;
    s.llm.base_url = url.into();
    s.llm.max_retries = 0;
    s
}

fn long_chat() -> Vec<Value> {
    let blob = "QUJD".repeat(1500); // 6,000 characters of base64
    let mut m = vec![json!({"role": "user", "content": format!("here is my logo data:image/png;base64,{blob} please describe")})];
    for i in 0..6 {
        m.push(json!({"role": "assistant", "content": "", "tool_calls": [{"id": format!("c{i}"), "type": "function",
                      "function": {"name": "read", "arguments": "{}"}}], "reasoning_content": format!("old thinking {i}")}));
        m.push(json!({"role": "tool", "tool_call_id": format!("c{i}"), "name": "read", "content": "x ".repeat(400)}));
    }
    m.push(json!({"role": "user", "content": [{"type": "text", "text": "[Images from view_pages]"},
                  {"type": "image_url", "image_url": {"url": "data:image/png;base64,AAAA"}, "_label": "kvb.pdf page 3", "_tokens": 900}]}));
    m.push(json!({"role": "system", "content": "[Harness note] The user has denied 2 actions (rm). Stop proposing actions that need approval."}));
    m.push(json!({"role": "assistant", "content": "done part one", "reasoning_content": "turn one thinking"}));
    m.push(json!({"role": "user", "content": "now part two"}));
    m.push(json!({"role": "assistant", "content": "", "tool_calls": [{"id": "c9", "type": "function",
                  "function": {"name": "read", "arguments": "{}"}}], "reasoning_content": "current loop thinking"}));
    m.push(json!({"role": "tool", "tool_call_id": "c9", "name": "read", "content": "y"}));
    m
}

#[tokio::test]
async fn empty_summary_keeps_history_and_cut_summary_is_retried() {
    // l.105: no summary -> ask once more, then keep the conversation (never "(summary unavailable)")
    let (url, n) = scripted(vec![("", "stop"), ("", "stop")]).await;
    let a = Arc::new(settings(&url));
    let llm = LlmClient::new(a.clone());
    let mut c = Context::new(a.clone(), "SYS", "", "", "", "");
    c.messages = long_chat();
    let before = c.messages.clone();
    let r = c.summarize_all_users(&llm, 4).await;
    assert!(r.is_err(), "{r:?}");
    assert_eq!(c.messages, before, "history kept");
    assert_eq!(*n.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 2, "asked twice");
    assert_eq!(c.aux_usage, (1000, 80, 0), "both calls counted");

    // a summary cut at max_tokens is asked for again with a larger cap; the second, complete one is used
    let (url, n) = scripted(vec![("half a summ", "length"), ("FULL SUMMARY", "stop")]).await;
    let a = Arc::new(settings(&url));
    let llm = LlmClient::new(a.clone());
    let mut c = Context::new(a.clone(), "SYS", "", "", "", "");
    c.messages = long_chat();
    c.summarize_all_users(&llm, 4).await.unwrap();
    assert_eq!(*n.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 2);
    let s = c.messages.iter().find(|m| is_summary(m)).unwrap();
    assert!(text_of(s).contains("FULL SUMMARY") && !text_of(s).contains("half a summ"));
}

#[tokio::test]
async fn summary_strips_blobs_restates_notes_names_images_and_drops_old_thinking() {
    let (url, _) = scripted(vec![("SUMMARY", "stop")]).await;
    let a = Arc::new(settings(&url));
    let llm = LlmClient::new(a.clone());
    let mut c = Context::new(a.clone(), "SYS", "", "", "", "");
    c.messages = long_chat();
    c.summarize_all_users(&llm, 4).await.unwrap();
    // l.205: the user's message stays, its base64 blob does not
    let u0 = text_of(&c.messages[0]);
    assert!(u0.starts_with("here is my logo ") && u0.ends_with(" please describe"), "{u0}");
    assert!(u0.contains("[dense data removed at compaction: ") && !u0.contains("QUJDQUJD"), "{u0}");
    // the denial note that was summarized away is restated after the summary
    let k = c.messages.iter().position(is_summary).unwrap();
    assert!(text_of(&c.messages[k + 1]).starts_with("[Harness note] The user has denied 2 actions"));
    // the page image in the summarized part is named for COMPACTED_NOTE
    assert_eq!(c.dropped_images, vec!["kvb.pdf page 3".to_string()]);
    // thinking of the finished turn in the kept tail goes; the loop in progress keeps its own
    let r: Vec<&str> = c.messages.iter().filter_map(|m| m.get("reasoning_content").and_then(Value::as_str)).collect();
    assert_eq!(r, vec!["current loop thinking"]);
}

#[tokio::test]
async fn reserve_warning_forced_compact_and_drop_notes() {
    let (url, _) = scripted(vec![]).await;
    let mut s = settings(&url);
    s.budget.auto_compact = true;
    s.budget.auto_compact_window = 100_000;
    s.budget.auto_compact_reserve_tokens = 33_000;
    s.budget.clear_tool_results_after_tokens = 0;
    s.fixes.clear_warning = true;
    s.fixes.clear_warning_frac = 0.85;
    let a = Arc::new(s);
    let llm = LlmClient::new(a.clone());
    let mut c = Context::new(a.clone(), "SYS", "", "", "", "");
    // A12: an output cap of 64K + margin moves the trigger from 67,000 (100K - 33K) to 50,000 (half the window)
    c.out_reserve = 68_096;
    c.messages = vec![json!({"role": "user", "content": "q"})];
    let info = c.enforce(Some(&llm)).await.unwrap();
    assert_eq!(info["trigger"], json!(50_000));
    // A15: once past 85 % of the trigger, one warning, not repeated
    while c.total_tokens() < 43_000 {
        c.messages.push(json!({"role": "assistant", "content": "plants make food ".repeat(100)}));
    }
    let t = c.total_tokens();
    assert!((42_500..50_000).contains(&t), "{t}");
    let info = c.enforce(Some(&llm)).await.unwrap();
    assert_eq!(info.get("compact_warning"), Some(&json!(true)));
    let info = c.enforce(Some(&llm)).await.unwrap();
    assert!(info.get("compact_warning").is_none());
    // A11: a forced compaction runs below the trigger
    c.messages = long_chat();
    c.force_compact = true;
    let info = c.enforce(Some(&llm)).await.unwrap();
    assert_eq!(info["summarized"], json!(true));
    assert_eq!(info["forced"], json!(true));
    // A19 (l.422): minimal() says that older messages were left out
    c.messages = long_chat();
    c.minimal();
    assert!(c.messages.iter().any(|m| text_of(m).starts_with("[Harness note] To fit the context window, ")));
}

#[test]
fn dense_text_rule() {
    assert_eq!(strip_dense("short base64 QUJD stays"), "short base64 QUJD stays");
    let svg = format!("<svg width=\"10\">{}</svg>", "<path d=\"M0 0\"/>".repeat(200));
    assert_eq!(strip_dense(&format!("a {svg} b")), format!("a [dense data removed at compaction: {} characters] b", svg.len()));
    let prose = "plain words with spaces ".repeat(200);
    assert_eq!(strip_dense(&prose), prose);
}

/// fixes.loop_thinking_keep_last: older steps' thinking of the current turn goes in one batch, the last N stay, a
/// finished turn's thinking is not touched by the count, and Claude models are left as they are.
#[test]
fn loop_thinking_keeps_the_last_steps_and_trims_in_batches() {
    let think = "weighing the next command carefully ".repeat(60);
    let t = estimate_tokens(&think);
    let mk = |model: &str| {
        let mut s = Settings::default();
        s.fixes.keep_loop_thinking = true;
        s.fixes.loop_thinking_keep_last = 2;
        s.fixes.loop_thinking_trim_at_least_tokens = 2 * t - 1; // two older steps make a batch, one does not
        s.llm.template = "dashscope".into();
        s.llm.model = model.into();
        let mut c = Context::new(Arc::new(s), "SYS", "", "", "", "");
        c.messages.clear();
        c.messages.push(json!({"role": "user", "content": "do the task"}));
        c
    };
    let kept = |c: &Context| c.messages.iter().filter(|m| m.get("reasoning_content").is_some()).count();
    let mut c = mk("qwen3.8-flash");
    for i in 0..4 {
        c.add_assistant("", Some(vec![json!({"id": format!("c{i}"), "type": "function",
            "function": {"name": "bash", "arguments": "{}"}})]), &think);
        c.add_tool_result(&format!("c{i}"), "bash", "ok");
    }
    // at the 4th step the 2 older steps make a batch -> trimmed
    assert_eq!(kept(&c), 2, "only the last 2 steps keep their thinking");
    let a: Vec<&Value> = c.messages.iter().filter(|m| role(m) == "assistant").collect();
    assert!(a[0].get("reasoning_content").is_none() && a[3].get("reasoning_content").is_some());
    c.add_assistant("", None, &think);
    assert_eq!(kept(&c), 3, "below the batch size nothing more is trimmed yet");
    // Claude keeps all of it
    let mut c = mk("claude-opus-4-6");
    for _ in 0..5 {
        c.add_assistant("", None, &think);
    }
    assert_eq!(kept(&c), 5);
    // off by default
    let mut s = Settings::default();
    s.llm.template = "dashscope".into();
    let mut c = Context::new(Arc::new(s), "SYS", "", "", "", "");
    for _ in 0..5 {
        c.add_assistant("", None, &think);
    }
    assert_eq!(kept(&c), 5);
}
