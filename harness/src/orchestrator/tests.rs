//! The orchestrator against tools/gen_fixtures_orch.py: the same scripted replies, served by an HTTP stub here and by a
//! fake client in Python; the conversation, the results and the files must be the same.
use super::*;
use crate::approvals::Mode;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_orch.json")).unwrap()
}

pub(super) fn sse_for(r: &Value, k: usize) -> String {
    let mut chunks = vec![];
    if let Some(t) = r.get("reasoning").and_then(Value::as_str) {
        chunks.push(json!({"choices": [{"index": 0, "delta": {"reasoning_content": t}, "finish_reason": null}]}));
    }
    if let Some(t) = r.get("content").and_then(Value::as_str).filter(|t| !t.is_empty()) {
        chunks.push(json!({"choices": [{"index": 0, "delta": {"content": t}, "finish_reason": null}]}));
    }
    let calls = r.get("tool_calls").and_then(Value::as_array).cloned().unwrap_or_default();
    for (i, c) in calls.iter().enumerate() {
        chunks.push(json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": i, "id": c[0], "type": "function",
            "function": {"name": c[1], "arguments": py_dumps(&c[2])}}]}, "finish_reason": null}]}));
    }
    let finish = r.get("finish").and_then(Value::as_str).unwrap_or(if calls.is_empty() { "stop" } else { "tool_calls" });
    let pt = r.get("prompt_tokens").and_then(Value::as_i64).unwrap_or(1000 + 100 * k as i64);
    let ct = r.get("completion_tokens").and_then(Value::as_i64).unwrap_or(50);
    chunks.push(json!({"choices": [{"index": 0, "delta": {}, "finish_reason": finish}], "usage": {"prompt_tokens": pt, "completion_tokens": ct}}));
    chunks.iter().map(|c| format!("data: {c}\n\n")).collect::<String>() + "data: [DONE]\n\n"
}

/// Serves the replies in order to /chat/completions (SSE when stream=true); /models is a 404 (window from the config).
async fn stub(replies: Vec<Value>) -> (String, Arc<std::sync::Mutex<usize>>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let served = Arc::new(std::sync::Mutex::new(0usize));
    let s2 = served.clone();
    let replies = Arc::new(replies);
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let (served, replies) = (s2.clone(), replies.clone());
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
                let t = String::from_utf8_lossy(&buf).into_owned();
                let first = t.lines().next().unwrap_or("").to_string();
                let resp = if first.contains("/chat/completions") {
                    let k = {
                        let mut g = served.lock().unwrap();
                        *g += 1;
                        *g
                    };
                    let r = replies.get(k - 1).cloned().unwrap_or_else(|| json!({"content": "(no more scripted replies)"}));
                    let stream = t.contains("\"stream\":true") || t.contains("\"stream\": true");
                    if stream {
                        let body = sse_for(&r, k);
                        format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                    } else {
                        let body = json!({"choices": [{"message": {"content": r.get("content").cloned().unwrap_or(json!(""))}, "finish_reason": "stop"}],
                                          "usage": {"prompt_tokens": 1000 + 100 * k, "completion_tokens": 50}}).to_string();
                        format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                    }
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                };
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    (base, served)
}

fn set(s: &mut Settings, path: &str, v: &Value) {
    match path {
        "budget.max_tool_calls_per_step" => s.budget.max_tool_calls_per_step = v.as_i64().unwrap(),
        "budget.parallel_read_only" => s.budget.parallel_read_only = v.as_bool().unwrap(),
        "budget.max_steps" => s.budget.max_steps = v.as_i64().unwrap(),
        "workspace_files" => s.workspace_files = v.as_bool().unwrap(),
        "fixes.truncation_guard" => s.fixes.truncation_guard = v.as_bool().unwrap(),
        other => panic!("unknown setting {other}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn orchestrator_matches_python_with_a_scripted_model() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let g = golden();
    let base = std::env::temp_dir().join(format!("arc-orch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for (name, case) in g.as_object().unwrap() {
        let sc = &case["scenario"];
        let mut s = Settings::default();
        let data = base.join(name).join("data");
        s.paths.data_dir = data.display().to_string();
        s.paths.trajectories_dir = data.join("trajectories").display().to_string();
        s.paths.workspaces_dir = data.join("workspaces").display().to_string();
        s.paths.memory_dir = data.join("memory").display().to_string();
        s.paths.skills_dir = base.join("noskills").display().to_string();
        s.sandbox.backend = "unsafe".into();
        s.llm.max_model_len = 128000;
        s.llm.max_retries = 0;
        for (k, v) in sc["settings"].as_object().unwrap() {
            set(&mut s, k, v);
        }
        let (url, served) = stub(sc["replies"].as_array().unwrap().clone()).await;
        s.llm.base_url = url;
        let s = Arc::new(s);
        let wd = base.join(name).join("work");
        std::fs::create_dir_all(&wd).unwrap();
        for (f, t) in sc.get("files").and_then(Value::as_object).cloned().unwrap_or_default() {
            std::fs::write(wd.join(f), t.as_str().unwrap()).unwrap();
        }
        let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
        o.session_id = Some(format!("s_{name}"));
        if sc.get("subagents").and_then(Value::as_bool) == Some(true) {
            o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
        }
        o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
        let mut orch = Orchestrator::new(o).await.unwrap();
        for q in sc["queued"].as_array().unwrap() {
            orch.control.queue_message(q.as_str().unwrap());
        }
        let mut results = vec![];
        for t in sc["tasks"].as_array().unwrap() {
            let r = orch.run_session(t.as_str().unwrap()).await.unwrap();
            results.push(json!({"final": r.final_text, "steps": r.steps, "tool_calls": r.tool_calls, "stopped_by": r.stopped_by,
                                "interventions": r.interventions, "prompt_tokens": r.prompt_tokens, "completion_tokens": r.completion_tokens}));
        }
        let want = case["messages"].as_array().unwrap();
        for (i, (m, w)) in orch.ctx.messages.iter().zip(want).enumerate() {
            assert_eq!(m, w, "{name}: message {i}");
        }
        assert_eq!(orch.ctx.messages.len(), want.len(), "{name}: message count");
        assert_eq!(json!(results), case["results"], "{name}: results");
        assert_eq!(json!(*served.lock().unwrap()), case["served"], "{name}: replies served");
        let mut files = Map::new();
        let mut stack = vec![wd.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                if e.file_name() == ".git" {
                    continue;
                }
                if e.path().is_dir() {
                    stack.push(e.path());
                } else {
                    let rel = e.path().strip_prefix(&wd).unwrap().to_string_lossy().replace('\\', "/");
                    files.insert(rel, json!(std::fs::read_to_string(e.path()).unwrap_or_default()));
                }
            }
        }
        assert_eq!(Value::Object(files), case["files"], "{name}: files");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sa1_bad_output_file_is_refused_before_the_subagent_runs() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-sa1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").display().to_string();
    s.paths.trajectories_dir = base.join("data").join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    let (url, served) = stub(vec![json!({"content": "child reply"}), json!({"content": "child reply"})]).await;
    s.llm.base_url = url;
    let s = Arc::new(s);
    std::fs::create_dir_all(base.join("work")).unwrap();
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
    let orch = Orchestrator::new(o).await.unwrap();
    let r = orch.tools.call("run_subagent", &orch.tctx, json!({"kind": "research", "task": "find x", "output_file": "/etc/out.md"})).await;
    assert!(r.starts_with("[error] output_file '/etc/out.md' cannot be used"), "{r}");
    assert_eq!(*served.lock().unwrap(), 0, "no model call was spent");
}
