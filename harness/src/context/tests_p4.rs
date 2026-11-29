//! P4: manual compaction (commands.md:72, context-window.md:89), PreCompact/PostCompact trigger "manual"
//! (hooks.md:3489-3547) and the partial summaries of rewind (checkpointing.md:37-38).
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A summariser that says whether the focus text reached its system prompt.
async fn focus_stub() -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let (mut buf, mut tmp) = (vec![], [0u8; 65536]);
                loop {
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                }
                let t = String::from_utf8_lossy(&buf);
                let saw = t.contains("Additional instructions for this summary:\\nfocus on FOCUS-XYZ");
                let hook = t.contains("HOOK-EXTRA");
                let users = t.contains("second question");
                // told the user's messages are kept elsewhere (wrong when they are only inside the text)
                let elsewhere = t.contains("kept verbatim elsewhere") || t.contains("kept separately, verbatim");
                let body = json!({"choices": [{"message": {"content": format!("SUMMARY focus={saw} hook={hook} users={users} elsewhere={elsewhere}")},
                                               "finish_reason": "stop"}], "usage": {}}).to_string();
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    base
}

fn chat() -> Vec<Value> {
    vec![
        json!({"role": "user", "content": "first question"}),
        json!({"role": "assistant", "content": "first answer ".repeat(40)}),
        json!({"role": "user", "content": "second question"}),
        json!({"role": "assistant", "content": "second answer ".repeat(40)}),
        json!({"role": "user", "content": "third question"}),
        json!({"role": "assistant", "content": "third answer"}),
    ]
}

async fn setup() -> (Context, LlmClient) {
    let mut s = Settings::default();
    s.llm.base_url = focus_stub().await;
    s.llm.max_retries = 0;
    let s = Arc::new(s);
    let mut c = Context::new(s.clone(), "SYSTEM", "", "", "", "");
    c.messages = chat();
    (c, LlmClient::new(s))
}

#[tokio::test]
async fn p4_manual_compact_focus_reaches_summarizer() {
    let (mut c, llm) = setup().await;
    assert!(c.pre_compact_as("manual", Some("  focus on FOCUS-XYZ ")).await);
    assert_eq!(c.summary_extra, "focus on FOCUS-XYZ");
    let len = c.messages.len();
    c.summarize_span(&llm, 0, len, true).await.unwrap();
    assert!(c.last_summary.contains("focus=true") && c.last_summary.contains("elsewhere=true"), "{}", c.last_summary);
    // the user's messages stay verbatim, in front of the summary
    let users: Vec<&str> = c.messages.iter().filter(|m| is_typed_user(m)).map(text_of).collect();
    assert_eq!(users, vec!["first question", "second question", "third question"]);
    assert!(is_summary(c.messages.last().unwrap()));
    // automatic compaction has no focus
    assert!(c.pre_compact().await);
    assert_eq!(c.summary_extra, "");
}

#[tokio::test]
async fn p4_summarize_from_and_upto() {
    // from turn 2: messages before it stay; the user's messages from there are inside the summary
    let (mut c, llm) = setup().await;
    let len = c.messages.len();
    c.summarize_span(&llm, 2, len, false).await.unwrap();
    assert_eq!(c.messages.len(), 3);
    assert_eq!(c.messages[..2], chat()[..2]);
    assert!(is_summary(&c.messages[2]) && text_of(&c.messages[2]).contains("users=true"), "{}", text_of(&c.messages[2]));
    // 2026-11-29 bug: the summarizer was told the user's messages were kept elsewhere, so it left them out
    assert!(text_of(&c.messages[2]).contains("elsewhere=false"), "{}", text_of(&c.messages[2]));
    // up to turn 3: the later messages stay as they were
    let (mut c, llm) = setup().await;
    c.summarize_span(&llm, 0, 4, true).await.unwrap();
    let n = c.messages.len();
    assert_eq!(c.messages[n - 2..], chat()[4..]);
    assert!(is_summary(&c.messages[2]) && text_of(&c.messages[0]) == "first question" && text_of(&c.messages[1]) == "second question");
}

#[cfg(windows)]
#[tokio::test]
async fn p4_precompact_manual_trigger_and_custom_instructions() {
    let d = std::env::temp_dir().join(format!("arc-p4-hooks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let input = d.join("input.json");
    let out = d.join("out.txt");
    std::fs::write(&out, "HOOK-EXTRA").unwrap();
    // matcher "manual" (hooks.md:3489-3494): the hook keeps its JSON input and prints summary instructions
    let cmd = format!("findstr \"^\" > \"{}\" & type \"{}\"", input.display(), out.display());
    let mut cfg = std::collections::BTreeMap::new();
    cfg.insert("PreCompact".to_string(), vec![json!({"matcher": "manual", "hooks": [{"type": "command", "command": cmd}]})]);
    let h = crate::hooks::CommandHooks::new(cfg, "p4-hooks", &d.display().to_string(), "t.jsonl", &d.join("data").display().to_string());
    let (mut c, _) = setup().await;
    c.cmd_hooks = Some(Arc::new(h));
    assert!(c.pre_compact().await);
    assert_eq!(c.summary_extra, "", "an auto compaction does not match `manual`");
    assert!(!input.exists());
    assert!(c.pre_compact_as("manual", Some("focus on FOCUS-XYZ")).await);
    assert_eq!(c.summary_extra, "focus on FOCUS-XYZ\n\nHOOK-EXTRA");
    let v: Value = serde_json::from_str(std::fs::read_to_string(&input).unwrap().trim()).unwrap();
    assert_eq!((v["trigger"].as_str(), v["custom_instructions"].as_str()), (Some("manual"), Some("focus on FOCUS-XYZ")), "{v}");
    let _ = std::fs::remove_file(&input);
    assert!(c.pre_compact_as("manual", None).await);
    let v: Value = serde_json::from_str(std::fs::read_to_string(&input).unwrap().trim()).unwrap();
    assert_eq!(v["custom_instructions"], Value::Null, "hooks.md:3504: null when nothing is passed");
}
