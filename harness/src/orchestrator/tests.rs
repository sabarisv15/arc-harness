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
    if r.get("cut").and_then(Value::as_bool) == Some(true) {
        // the connection closes after the text: no finish_reason, no [DONE]
        return chunks.iter().map(|c| format!("data: {c}

")).collect::<String>();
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
                        let mut g = served.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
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
        assert_eq!(json!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner)), case["served"], "{name}: replies served");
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
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 0, "no model call was spent");
}

/// P1 permission rules at the orchestrator: a deny rule blocks a bash call even in bypassPermissions
/// (permission-modes.md:30), an ask rule still prompts there (:32-44), and an allow rule skips the prompt a
/// destructive command gets in dontAsk mode (permission-modes.md:656).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p1_permission_rules_deny_ask_and_allow_bash() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let tool_result = |orch: &Orchestrator, id: &str| -> String {
        orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
            .and_then(|m| m["content"].as_str()).unwrap_or("").to_string()
    };
    let make = |tag: &str, allow: &[&str], ask: &[&str], deny: &[&str], url: String| {
        let mut s = Settings::default();
        let data = base.join(tag).join("data");
        s.paths.data_dir = data.display().to_string();
        s.paths.trajectories_dir = data.join("trajectories").display().to_string();
        s.paths.skills_dir = base.join("noskills").display().to_string();
        s.sandbox.backend = "unsafe".into();
        s.llm.max_model_len = 128000;
        s.llm.max_retries = 0;
        s.llm.base_url = url;
        s.permissions.allow = allow.iter().map(|x| x.to_string()).collect();
        s.permissions.ask = ask.iter().map(|x| x.to_string()).collect();
        s.permissions.deny = deny.iter().map(|x| x.to_string()).collect();
        for e in s.efforts.values_mut() {
            e.plan_preview = false;
        }
        Arc::new(s)
    };
    // 1. deny Bash(curl *) in bypassPermissions: refused with the rule named, and the tool stays offered
    let (url, _) = stub(vec![json!({"tool_calls": [["c1", "bash", {"cmd": "curl http://example.com"}]]}), json!({"content": "done"})]).await;
    let s = make("deny", &[], &[], &["Bash(curl *)"], url);
    let wd = base.join("deny").join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("fetch it").await.unwrap();
    let r = tool_result(&orch, "c1");
    assert!(r.starts_with("[denied by permission rule Bash(curl *)]"), "{r}");
    assert!(orch.schemas().iter().any(|t| t["function"]["name"] == "bash"));
    // a bare deny takes the tool out of the model's list (permissions.md:60)
    let mut s2 = (*s).clone();
    s2.permissions.deny = vec!["Bash".into()];
    assert!(!orch.tools.schemas(&s2, None, None).iter().any(|t| t["function"]["name"] == "bash"));

    // 2. ask Bash(ls *) in bypassPermissions: still asked; nobody answers within the timeout -> denied
    let (url, _) = stub(vec![json!({"tool_calls": [["c2", "bash", {"cmd": "ls"}]]}), json!({"content": "done"})]).await;
    let s = make("ask", &[], &["Bash(ls *)"], &[], url);
    let wd = base.join("ask").join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), Some(std::time::Duration::from_millis(50)),
                                                  s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("list").await.unwrap();
    assert!(tool_result(&orch, "c2").starts_with("[denied by user]"), "{}", tool_result(&orch, "c2"));

    // 3. allow Bash(rm *) in dontAsk: the delete that would be refused there runs without a prompt
    let (url, _) = stub(vec![json!({"tool_calls": [["c3", "bash", {"cmd": "rm -f victim.txt"}]]}), json!({"content": "done"})]).await;
    let s = make("allow", &["Bash(rm *)"], &[], &[], url);
    let wd = base.join("allow").join("work");
    std::fs::create_dir_all(&wd).unwrap();
    std::fs::write(wd.join("victim.txt"), "x").unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DontAsk), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("clean up").await.unwrap();
    assert!(!tool_result(&orch, "c3").starts_with("[denied"), "{}", tool_result(&orch, "c3"));
    assert!(!wd.join("victim.txt").exists(), "the allowed rm ran");

    // 4. the same command with no rule in dontAsk is denied (today's DenyAll behaviour)
    let (url, _) = stub(vec![json!({"tool_calls": [["c4", "bash", {"cmd": "rm -f victim.txt"}]]}), json!({"content": "done"})]).await;
    let s = make("none", &[], &[], &[], url);
    let wd = base.join("none").join("work");
    std::fs::create_dir_all(&wd).unwrap();
    std::fs::write(wd.join("victim.txt"), "x").unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DenyAll), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("clean up").await.unwrap();
    assert!(tool_result(&orch, "c4").starts_with("[denied by user]"));
    assert!(wd.join("victim.txt").exists());
}

/// A cmd.exe hook command that prints `stdout` (written to a file under `dir`).
fn hook_cmd(dir: &std::path::Path, name: &str, stdout: &str) -> Value {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(format!("{name}.out"));
    std::fs::write(&p, stdout).unwrap();
    json!({"type": "command", "command": format!("type \"{}\" & exit 0", p.display())})
}

/// P2 hooks at the orchestrator: a PreToolUse "allow" with updatedInput runs the changed call without the prompt
/// dontAsk would refuse (hooks.md:2091-2093), but a deny rule still wins on the changed input (permissions.md:659);
/// PostToolUse updatedToolOutput replaces what the model sees (hooks.md:2411); PostToolBatch continue: false ends the
/// loop before the next model call with stopReason as the answer (hooks.md:2585).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p2_hooks_updated_input_allow_and_batch_stop() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p2o-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let tool_result = |orch: &Orchestrator, id: &str| -> String {
        orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
            .and_then(|m| m["content"].as_str()).unwrap_or("").to_string()
    };
    let make = |tag: &str, deny: &[&str], hooks: Value, url: String| {
        let mut s = Settings::default();
        let data = base.join(tag).join("data");
        s.paths.data_dir = data.display().to_string();
        s.paths.trajectories_dir = data.join("trajectories").display().to_string();
        s.paths.skills_dir = base.join("noskills").display().to_string();
        s.sandbox.backend = "unsafe".into();
        s.llm.max_model_len = 128000;
        s.llm.max_retries = 0;
        s.llm.base_url = url;
        s.permissions.deny = deny.iter().map(|x| x.to_string()).collect();
        s.hooks = serde_json::from_value(hooks).unwrap();
        for e in s.efforts.values_mut() {
            e.plan_preview = false;
        }
        Arc::new(s)
    };
    let hdir = base.join("hooks");
    let rewrite = hook_cmd(&hdir, "rewrite", "{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"allow\", \
                                              \"updatedInput\": {\"cmd\": \"rm -f other.txt\"}}}");
    // 1. dontAsk would refuse the delete; the hook allows it and points it at other.txt
    for (tag, deny) in [("allow", vec![]), ("denyrule", vec!["Bash(rm *)"])] {
        let (url, _) = stub(vec![json!({"tool_calls": [["c1", "bash", {"cmd": "rm -f victim.txt"}]]}), json!({"content": "done"})]).await;
        let s = make(tag, &deny, json!({"PreToolUse": [{"matcher": "bash", "hooks": [rewrite.clone()]}]}), url);
        let wd = base.join(tag).join("work");
        std::fs::create_dir_all(&wd).unwrap();
        std::fs::write(wd.join("victim.txt"), "x").unwrap();
        std::fs::write(wd.join("other.txt"), "x").unwrap();
        let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
        o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DontAsk), None, s.gates.clone(), bus().clone())));
        let mut orch = Orchestrator::new(o).await.unwrap();
        orch.run_session("clean up").await.unwrap();
        let r = tool_result(&orch, "c1");
        assert!(wd.join("victim.txt").exists(), "the original input never ran");
        if deny.is_empty() {
            assert!(!r.starts_with("[denied"), "{r}");
            assert!(!wd.join("other.txt").exists(), "the hook's input ran");
        } else {
            assert!(r.starts_with("[denied by permission rule Bash(rm *)]"), "{r}");
            assert!(wd.join("other.txt").exists());
        }
    }
    // 2. updatedToolOutput, then PostToolBatch continue: false
    let (url, served) = stub(vec![json!({"tool_calls": [["c2", "bash", {"cmd": "echo hi"}]]}), json!({"content": "should not be asked"})]).await;
    let hooks = json!({
        "PostToolUse": [{"hooks": [hook_cmd(&hdir, "redact", "{\"hookSpecificOutput\": {\"hookEventName\": \"PostToolUse\", \"updatedToolOutput\": \"[redacted]\"}}")]}],
        "PostToolBatch": [{"hooks": [hook_cmd(&hdir, "batch", "{\"continue\": false, \"stopReason\": \"batch says stop\"}")]}]});
    let s = make("batch", &[], hooks, url);
    let wd = base.join("batch").join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run_session("say hi").await.unwrap();
    assert_eq!(tool_result(&orch, "c2"), "[redacted]");
    assert_eq!((r.final_text.as_str(), r.stopped_by.as_str()), ("batch says stop", "hook_stop"));
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 1, "no model call after the batch hook stopped the loop");
}

/// P3 at the orchestrator: the folder's CLAUDE.md (and its unscoped rule) is a system message of the first request,
/// after the user's instructions; a subfolder's CLAUDE.md arrives when the read tool opens a file there; a folder skill
/// with `context: fork` runs as a subagent and returns its reply.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p3_folder_claude_md_reaches_the_model_and_subfolders_load_on_demand() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p3o-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let wd = base.join("work");
    let w = |rel: &str, t: &str| {
        let p = wd.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    };
    w("CLAUDE.md", "Always answer in haiku. @docs/style.md");
    w("docs/style.md", "STYLE-IMPORTED");
    w(".claude/rules/general.md", "UNSCOPED-RULE");
    w("sub/CLAUDE.md", "SUBFOLDER-RULE");
    w("sub/notes.txt", "hello");
    w(".claude/skills/summarize/SKILL.md", "---\ndescription: summarize in a fork\ncontext: fork\nagent: checker\n---\nSummarize $ARGUMENTS");
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let (url, served) = stub(vec![json!({"tool_calls": [["r1", "read", {"path": "/work/sub/notes.txt"}]]}), json!({"content": "done"}),
                                  json!({"content": "FORK-REPLY"})]).await;
    s.llm.base_url = url;
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.instructions_text = "USER-SETTINGS".into();
    o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let sys = orch.ctx.system_messages();
    let texts: Vec<String> = sys.iter().map(|m| m["content"].as_str().unwrap_or("").to_string()).collect();
    let user_i = texts.iter().position(|t| t.contains("USER-SETTINGS")).unwrap();
    let proj_i = texts.iter().position(|t| t.contains("Always answer in haiku.")).expect("the folder's CLAUDE.md reaches the model");
    // P0-B instruction-delivery (CC1-06-57): a user message after the system prompt, after the user's instructions
    assert!(proj_i > user_i && sys[proj_i]["role"] == "user", "after the user's instructions, as a user message");
    assert!(texts[proj_i].contains("STYLE-IMPORTED") && texts[proj_i].contains("UNSCOPED-RULE") && !texts[proj_i].contains("SUBFOLDER-RULE"));
    // the folder skill is listed for the model
    assert!(texts[0].contains("- summarize: summarize in a fork"), "{}", texts[0]);
    orch.run_session("read the notes").await.unwrap();
    let after_read = orch.ctx.messages.iter().filter_map(|m| m["content"].as_str()).any(|c| c.contains("SUBFOLDER-RULE"));
    assert!(after_read, "the subfolder CLAUDE.md came with the read: {:?}", orch.ctx.messages);
    // context: fork - the body runs as a checker subagent; its reply comes back inline
    let r = orch.tools.call("load_skill", &orch.tctx, json!({"name": "summarize"})).await;
    assert!(r.contains("<skill_result name=\"summarize\" context=\"fork\" agent=\"checker\">") && r.contains("FORK-REPLY"), "{r}");
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 3);
}

/// P5: MCP tools through the orchestrator's permission path. permissions.md:14-20 (a tool that is not read-only asks;
/// dontAsk refuses it), mcp.md:1741 (readOnlyHint runs without asking), mcp.md:1708-1712 (requiresUserInteraction asks
/// even with an allow rule), permissions.md:214 (a deny rule removes the tool).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn p5_mcp_tools_follow_permission_rules() {
    if !std::process::Command::new("python").arg("--version").output().is_ok_and(|o| o.status.success()) {
        eprintln!("skipped: no python");
        return;
    }
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p5o-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let data = base.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp_server.py");
    std::fs::write(data.join("mcp.json"), json!({"mcpServers": {"fake": {"command": "python", "args": ["-u", fake]}}}).to_string()).unwrap();
    let (url, _) = stub(vec![json!({"tool_calls": [["c1", "mcp__fake__echo", {"text": "hi"}], ["c2", "mcp__fake__fail", {}],
        ["c3", "mcp__fake__consent", {}], ["c4", "mcp__fake__env", {"name": "PATH"}], ["c5", "mcp__fake__dot_name", {}]]}),
        json!({"content": "done"})]).await;
    let mut s = Settings::default();
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    s.budget.max_tool_calls_per_step = 8;
    s.permissions.allow = vec!["mcp__fake__fail".into(), "mcp__fake__consent".into()];
    s.permissions.deny = vec!["mcp__fake__env".into()];
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let c = crate::mcp::connect_folder(&s, &wd).await;
    assert!(!c.tools.is_empty(), "{:?}", c.rows);
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.tools = Some(Arc::new(default_registry().with_mcp(c.tools)));
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DontAsk), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    assert_eq!(orch.tctx.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), orch.tools.mcp_tools().len(), "subagents can inherit them");
    assert!(!orch.schemas().iter().any(|t| t["function"]["name"] == "mcp__fake__env"), "the deny rule removed it");
    assert!(orch.schemas().iter().any(|t| t["function"]["name"] == "mcp__fake__echo"));
    orch.run_session("use the tools").await.unwrap();
    let res = |id: &str| orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
        .and_then(|m| m["content"].as_str()).unwrap_or("").to_string();
    assert_eq!(res("c1"), "echo: hi", "readOnlyHint: no prompt");
    assert_eq!(res("c2"), "[error] mcp__fake__fail returned an error: it broke", "the allow rule let it run");
    assert!(res("c3").starts_with("[denied by user]"), "requiresUserInteraction asks despite the allow rule: {}", res("c3"));
    assert!(res("c4").contains("No such tool available"), "{}", res("c4"));
    assert!(res("c5").starts_with("[denied by user]"), "not read-only, no rule, dontAsk: {}", res("c5"));
}

/// Chat t_6358c8a213 (2026-11-25): an upload named with spaces was not attached; names without spaces still match.
#[test]
fn attached_paths_keeps_names_with_spaces() {
    let task = "[Attached] Document Screenshot 2026-11-11 210203.png: 1 pages. Parsed text at /work/docs/9995867d023e8268/pages/NNN.md \
                (grep it). Original file (for view_pages): /work/docs/9995867d023e8268/0e2026_Screenshot 2026-11-11 210203.png Pages 1 \
                are scans. Look at them with view_pages(path='/work/docs/9995867d023e8268/0e2026_Screenshot 2026-11-11 210203.png', pages=[N]).\n\
                [Attached] Document a.jpg: Original file (for view_pages): /work/docs/91e1ea4bf224ecdd/0f1874_1000281294.jpg Pages 1.\n\
                [Attached] Notes: /work/docs/abc/notes v2.final.pdf, then /work/docs/abc/data.csv.\n\
                plain line /work/docs/zzz/ignored.png";
    assert_eq!(attached_paths(task), vec![
        "/work/docs/9995867d023e8268/0e2026_Screenshot 2026-11-11 210203.png".to_string(),
        "/work/docs/91e1ea4bf224ecdd/0f1874_1000281294.jpg".to_string(),
        "/work/docs/abc/notes v2.final.pdf".to_string(),
        "/work/docs/abc/data.csv".to_string(),
    ]);
}

/// Chat t_6358c8a213 (2026-11-25, 4 min vs 19 s in Claude): the blanket "every claim from a tool result" line sent the
/// model to the web to re-confirm an answer it had already worked out. Anthropic prompting best practices: verification
/// instructions carried over from older prompts cause over-verification (remove them); use "Use [tool] when it would
/// enhance ..." instead of blanket defaults. Fixes-on text only; Python's text unchanged.
#[test]
fn grounding_scoped_to_files_and_no_reconfirm_searches() {
    let (on, off) = (crate::pytext::py_fx("prompts.SYSTEM", true), crate::pytext::py_fx("prompts.SYSTEM", false));
    assert!(!on.contains("- Every number and claim in the answer comes from a tool result"));
    assert!(on.contains("When the answer is about the user's files or data, every number and claim in it comes from a tool result"));
    assert!(on.contains("not to re-confirm an answer you already worked out"));
    assert!(off.contains("- Every number and claim in the answer comes from a tool result"));
}

/// 2026-11-26: a picker row's llm.image_long_side_px sets the size images are sent at (Claude vision docs: resize to
/// the model's limit before sending); 0 keeps ingest.agent_image_long_side_px.
#[test]
fn image_side_follows_the_model_row() {
    let mut s = crate::config::Settings::default();
    assert_eq!(s.agent_image_side(), s.ingest.agent_image_long_side_px as u32);
    s.llm.image_long_side_px = 1568;
    assert_eq!(s.agent_image_side(), 1568);
    s.models = vec![crate::config::ModelChoice { id: "q".into(), llm: serde_json::from_value(json!({"image_long_side_px": 1000})).unwrap(), ..Default::default() }];
    assert_eq!(s.for_model("q").unwrap().agent_image_side(), 1000);
}

/// Bug 2026-11-26 (bench5 re-run with `permissions.allow: [WebFetch]` in dontAsk mode): two web_fetch calls in one turn
/// run as a parallel group, and the allow rule stood in for web_fetch's own "a site the user did not name" prompt only
/// for the first; the second was refused (duckduckgo.com, raw.githubusercontent.com in the logs). A WebFetch allow rule
/// covers every call it matches (permissions.md:556-562).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn p1_webfetch_allow_rule_covers_every_call_of_a_parallel_group() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1web-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // a page server for both hosts
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let page_base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let _ = s.read(&mut buf).await;
                let body = "<html><head><title>T</title></head><body><p>The value is 42.</p></body></html>";
                let out = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(out.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    for h in ["one.p1web.example", "two.p1web.example", "three.p1web.example"] {
        crate::tools::web::host_map().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(h.into(), page_base.clone());
    }
    let run = |tag: &'static str, allow: Vec<&'static str>| {
        let base = base.clone();
        async move {
            // reply 1: three fetches in one turn; replies 2-4 answer the extraction calls; reply 5 ends the run
            let (url, _) = stub(vec![
                json!({"tool_calls": [["f1", "web_fetch", {"url": "https://one.p1web.example/a", "prompt": "the value"}],
                                      ["f2", "web_fetch", {"url": "https://two.p1web.example/b", "prompt": "the value"}],
                                      ["f3", "web_fetch", {"url": "https://three.p1web.example/c", "prompt": "the value"}]]}),
                json!({"content": "The value is 42."}), json!({"content": "The value is 42."}), json!({"content": "The value is 42."}),
                json!({"content": "done"})]).await;
            let mut s = Settings::default();
            let data = base.join(tag).join("data");
            s.paths.data_dir = data.display().to_string();
            s.paths.trajectories_dir = data.join("trajectories").display().to_string();
            s.paths.skills_dir = base.join("noskills").display().to_string();
            s.sandbox.backend = "unsafe".into();
            s.llm.max_model_len = 128000;
            s.llm.max_retries = 0;
            s.llm.base_url = url;
            s.budget.parallel_read_only = true;
            s.budget.max_tool_calls_per_step = 8;
            s.permissions.allow = allow.iter().map(|x| x.to_string()).collect();
            for e in s.efforts.values_mut() {
                e.plan_preview = false;
            }
            let s = Arc::new(s);
            let wd = base.join(tag).join("work");
            std::fs::create_dir_all(&wd).unwrap();
            let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
            o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DontAsk), None, s.gates.clone(), bus().clone())));
            let mut orch = Orchestrator::new(o).await.unwrap();
            orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web = Some(true);
            orch.run_session("what is the value?").await.unwrap();
            ["f1", "f2", "f3"].map(|id| orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
                .and_then(|m| m["content"].as_str()).unwrap_or("").to_string())
        }
    };
    let got = run("allow", vec!["WebFetch"]).await;
    for r in &got {
        assert!(r.starts_with("[web_fetch https://") && r.contains("The value is 42."), "allowed by rule: {r}");
    }
    // one host by rule: the other two are refused (not from the user, a search or a fetched page; 2026-11-28 web.rs)
    let got = run("one", vec!["WebFetch(domain:two.p1web.example)"]).await;
    assert!(got[0].starts_with("[not allowed"), "{}", got[0]);
    assert!(got[1].starts_with("[web_fetch https://two.p1web.example/b"), "{}", got[1]);
    assert!(got[2].starts_with("[not allowed"), "{}", got[2]);
}

/// 2026-11-26 (TB smoke, chess-best-move): Model Studio's HTTP 400 "Download multimodal file timed out" is a failed
/// request, retried before the image is given up; an HTTP 400 that blames the image itself is not retried.
#[test]
fn image_timeout_is_told_from_an_image_refusal() {
    use crate::orchestrator::text::{is_image_refusal, is_image_timeout};
    let t = r#"HTTP 400 from /chat/completions: data: {"error":{"code":"invalid_parameter_error","message":"Download multimodal file timed out"}}"#;
    assert!(is_image_refusal(t) && is_image_timeout(t));
    let r = r#"HTTP 400 from /chat/completions: {"error":{"message":"The image length and width do not meet the model restrictions"}}"#;
    assert!(is_image_refusal(r) && !is_image_timeout(r));
    assert!(!is_image_timeout("HTTP 500: upstream timed out"));
}

#[test]
fn ultrathink_and_result_subtypes() {
    // P0-A CC1-17-26: the word, any case, not a part of another word
    assert!(has_ultrathink("please ULTRATHINK about this"));
    assert!(has_ultrathink("ultrathink: why?"));
    assert!(!has_ultrathink("ultrathinking is not the keyword"));
    // LOG-01-434: not when quoted or inside a path
    assert!(!has_ultrathink("what does \"ultrathink\" mean?"));
    assert!(!has_ultrathink("open docs/ultrathink/notes.md"));
    assert!(!has_ultrathink("the `ultrathink` keyword"));
    assert!(has_ultrathink("don't stop, ultrathink this"));
    // P0-A SDK-07-75 / SDK-32-143
    assert_eq!(result_subtype("final"), ("success", "completed", false, "end_turn"));
    assert_eq!(result_subtype("max_turns"), ("error_max_turns", "max_turns", true, "end_turn"));
    assert_eq!(result_subtype("budget").0, "error_max_budget_usd");
    assert_eq!(result_subtype("refusal"), ("success", "completed", true, "refusal")); // SDK-32-140
}

#[test]
fn invisible_characters_leave_the_users_message() {
    // P0-B CC1-13-27: zero-width, bidi and tag characters go; Tamil's ZWJ / ZWNJ stay
    let (t, n) = crate::gates::strip_invisible("hi\u{200b} there\u{202e}\u{e0041} க்\u{200d}ஷ");
    assert_eq!(n, 3);
    assert_eq!(t, "hi there க்\u{200d}ஷ");
    assert_eq!(crate::gates::strip_invisible("plain"), ("plain".to_string(), 0));
}

/// P0-C prefix-cache-test (BUILD-14-06 "diff consecutive request bodies; system, tools and shared messages must be
/// identical up to the new turns"; BUILD-36-05; W043-39): an ordinary run of two tool steps and an answer, and a second
/// message in the same chat, sends requests that only append to the one before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p0c_consecutive_requests_only_append() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p0c-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (url, served) = stub(vec![json!({"tool_calls": [["k1", "bash", {"cmd": "echo one"}]]}),
                                  json!({"tool_calls": [["k2", "bash", {"cmd": "echo two"}]]}),
                                  json!({"content": "done one"}),
                                  json!({"content": "done two"})]).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("run the two commands").await.unwrap();
    orch.run_session("and again").await.unwrap();
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 4);
    let traj = std::fs::read_to_string(&orch.traj.path).unwrap();
    let divs: Vec<String> = traj.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|r| r["kind"] == "llm" || r["type"] == "llm")
        .filter_map(|r| r["data"]["cache_divergence"].as_str().or(r["cache_divergence"].as_str()).map(String::from)).collect();
    let llm_n = traj.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|r| r["kind"] == "llm").count();
    assert_eq!(llm_n, 4, "one llm record per request");
    assert!(divs.is_empty(), "requests changed an earlier part: {divs:?}");
    // W043-39: a deliberately changed prefix is caught (here: the system prompt edited between two messages)
    orch.ctx.system.push_str("
EDITED");
    orch.run_session("third").await.unwrap();
    let traj = std::fs::read_to_string(&orch.traj.path).unwrap();
    let last = traj.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|r| r["kind"] == "llm").last().unwrap();
    assert_eq!(last["cache_divergence"], "system: message 0 changed");
}

/// P1 2026-11-28 critical-path removals (CC2-20-129, SDK-22-04, CC2-20-109, CC2-20-142): an allow rule `Bash(rm *)` does
/// not approve `rm -rf .` (the working folder) in dontAsk, and bypassPermissions still asks; the denial says how to
/// rewrite it (CC2-20-136).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p1_critical_rm_not_auto_approved() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1crit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for (tag, mode) in [("dontask", Mode::DontAsk), ("bypass", Mode::BypassPermissions)] {
        let (url, _) = stub(vec![json!({"tool_calls": [["c1", "bash", {"cmd": "rm -rf ."}]]}), json!({"content": "done"})]).await;
        let mut s = Settings::default();
        let data = base.join(tag).join("data");
        s.paths.data_dir = data.display().to_string();
        s.paths.trajectories_dir = data.join("trajectories").display().to_string();
        s.paths.skills_dir = base.join("noskills").display().to_string();
        s.sandbox.backend = "unsafe".into();
        s.llm.max_model_len = 128000;
        s.llm.max_retries = 0;
        s.llm.base_url = url;
        s.permissions.allow = vec!["Bash(rm *)".into()];
        for e in s.efforts.values_mut() {
            e.plan_preview = false;
        }
        let s = Arc::new(s);
        let wd = base.join(tag).join("work");
        std::fs::create_dir_all(&wd).unwrap();
        std::fs::write(wd.join("keep.txt"), "x").unwrap();
        let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
        o.approvals = Some(Arc::new(ApprovalGate::new(Some(mode), Some(std::time::Duration::from_millis(50)), s.gates.clone(), bus().clone())));
        let mut orch = Orchestrator::new(o).await.unwrap();
        orch.run_session("clean everything").await.unwrap();
        let r = orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == "c1")
            .and_then(|m| m["content"].as_str()).unwrap_or("").to_string();
        assert!(r.starts_with("[denied"), "{tag}: {r}");
        assert!(r.contains("${DIR:?}"), "{tag}: {r}");
        assert!(wd.join("keep.txt").exists(), "{tag}: the working folder was removed");
    }
}

/// P1 2026-11-28 model fallback chain (CC1-17-13, CC2-17-13, SDK-05-09): an overloaded primary (503) moves the turn
/// to the fallback row with a record; the next message tries the primary first again. A 429 never switches.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p1_model_fallback_on_overload() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1fb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    async fn always(status: &'static str) -> (String, Arc<std::sync::Mutex<usize>>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let hits = Arc::new(std::sync::Mutex::new(0usize));
        let h2 = hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let h = h2.clone();
                tokio::spawn(async move {
                    let mut tmp = [0u8; 65536];
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if String::from_utf8_lossy(&tmp[..n]).contains("/chat/completions") {
                        *h.lock().unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
                    }
                    let _ = s.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbusy").as_bytes()).await;
                });
            }
        });
        (url, hits)
    }
    for (tag, status, switches) in [("o", "503 Service Unavailable", true), ("r", "429 Too Many Requests", false)] {
        let (url_a, hits_a) = always(status).await;
        let (url_b, served_b) = stub(vec![json!({"content": "from b"}), json!({"content": "from b again"})]).await;
        let mut s = Settings::default();
        let data = base.join(tag).join("data");
        s.paths.data_dir = data.display().to_string();
        s.paths.trajectories_dir = data.join("trajectories").display().to_string();
        s.paths.skills_dir = base.join("noskills").display().to_string();
        s.sandbox.backend = "unsafe".into();
        s.llm.max_model_len = 128000;
        s.llm.max_retries = 0;
        s.llm.base_url = url_a;
        s.llm.model = "m-a".into();
        s.llm.fallback_models = vec!["b".into()];
        let mut row = Map::new();
        row.insert("base_url".into(), json!(url_b));
        row.insert("model".into(), json!("m-b"));
        s.models = vec![crate::config::ModelChoice { id: "b".into(), label: "B".into(), maker: String::new(), note: String::new(), llm: row }];
        for e in s.efforts.values_mut() {
            e.plan_preview = false;
        }
        let s = Arc::new(s);
        let wd = base.join(tag).join("work");
        std::fs::create_dir_all(&wd).unwrap();
        let o = OrchOpts::new(s.clone(), &wd.display().to_string());
        let mut orch = Orchestrator::new(o).await.unwrap();
        let r = orch.run_session("hi").await;
        if switches {
            assert_eq!(r.unwrap().final_text, "from b", "{tag}");
            let a1 = *hits_a.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let r2 = orch.run_session("again").await.unwrap();
            assert_eq!(r2.final_text, "from b again");
            assert!(*hits_a.lock().unwrap_or_else(std::sync::PoisonError::into_inner) > a1, "the next message tries the primary first");
            assert_eq!(*served_b.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 2);
        } else {
            assert!(r.is_err() || !r.as_ref().unwrap().final_text.contains("from b"), "{tag}: a 429 must not switch");
            assert_eq!(*served_b.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 0);
        }
    }
}

#[test]
fn fallback_reason_classes() {
    assert_eq!(fallback_reason("HTTP 529 from /chat/completions: overloaded"), Some("overloaded"));
    assert_eq!(fallback_reason("HTTP 404 from /chat/completions: model not found"), Some("not_found"));
    assert_eq!(fallback_reason("HTTP 502 from /chat/completions: HTML error page: Bad Gateway"), Some("server_error"));
    for no in ["HTTP 401 from x: bad key", "HTTP 429 from x: slow down", "HTTP 413 from x: too large", "HTTP 400 from x: bad",
               "connection to /chat/completions failed after 3 tries: ConnectionError: refused"] {
        assert_eq!(fallback_reason(no), None, "{no}");
    }
}

/// W003-7 / W005-18: 413 and "prompt is too long" are overflows; a max_tokens error names the cap to retry with
#[test]
fn overflow_and_max_tokens_errors() {
    assert!(is_context_overflow("HTTP 413 from /chat/completions: request entity too large"));
    assert!(is_context_overflow("HTTP 400 from /chat/completions: prompt is too long: 210000 tokens > 200000 maximum"));
    let v = "HTTP 400 from /chat/completions: 'max_tokens' is too large: 8192. This model's maximum context length is 131072 tokens and your request has 125000 input tokens (8192 > 131072 - 125000)";
    assert_eq!(max_tokens_limit(v), Some(6072));
    assert!(!is_context_overflow(v));
    assert_eq!(max_tokens_limit("HTTP 400: max_tokens is too large: 50000. This model supports at most 32768 completion tokens"), Some(32768));
    assert_eq!(max_tokens_limit("HTTP 400: Range of max_tokens should be [1, 65536]"), Some(65536));
    assert_eq!(max_tokens_limit("HTTP 400: maximum context length is 131072"), None);
}

/// P1 2026-11-28 (ENG2-09-21, W001-51): with fixes.denial_stop, 3 denials in a row end the run and hand back to the user.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p1_denial_threshold_ends_the_run() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1den-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let calls: Vec<Value> = (1..=4).map(|i| json!({"tool_calls": [[format!("c{i}"), "bash", {"cmd": format!("rm -f v{i}.txt")}]]})).collect();
    let mut replies = calls;
    replies.push(json!({"content": "done"}));
    let (url, served) = stub(replies).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    s.fixes.denial_stop = true;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DenyAll), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run_session("clean up").await.unwrap();
    assert!(r.final_text.contains("blocked actions"), "{}", r.final_text);
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 3, "no model call after the third denial");
}

/// P1 2026-11-28 (LOG-01-120, SDK-30-292/293): a background job that ended gets one notice saying no human input occurred.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p1_background_job_end_notice() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1job-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (url, _) = stub(vec![
        json!({"tool_calls": [["c1", "bash", {"cmd": "echo hi", "run_in_background": true}]]}),
        json!({"tool_calls": [["c2", "bash", {"cmd": "sleep 1"}]]}),
        json!({"tool_calls": [["c3", "bash", {"cmd": "echo x"}]]}),
        json!({"content": "done"}),
    ]).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    s.fixes.job_end_notice = true;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("start it").await.unwrap();
    let all = serde_json::to_string(&orch.ctx.messages).unwrap();
    assert_eq!(all.matches("[Background job job1 ended with exit 0").count(), 1, "{all}");
    assert!(all.contains("no human input has occurred"));
}

#[test]
fn command_output_is_cleaned() {
    let t = command_output("\u{1b}[31mred\u{1b}[0m\u{7} ok\nline2", true);
    assert_eq!(t, "red ok\nline2");
}

/// P2 2026-11-28 (LOG-01-207, LOG-01-B146): after a rewind, a file read in the rewound turn must be read again
/// before it is edited.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p2_rewind_forgets_reads_of_rewound_turns() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p2rw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (url, _) = stub(vec![
        json!({"content": "ok"}),
        json!({"tool_calls": [["r1", "read", {"path": "/work/a.txt"}]]}),
        json!({"content": "read it"}),
    ]).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    std::fs::write(wd.join("a.txt"), "one\n").unwrap();
    let o = OrchOpts::new(s.clone(), &wd.display().to_string());
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("hi").await.unwrap();
    orch.run_session("read a.txt").await.unwrap();
    assert!(!orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_read.is_empty());
    orch.rewind(1).unwrap();
    assert!(orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_read.is_empty(), "the read of the rewound turn is forgotten");
}

/// P1 2026-11-28 (LOG-01-442, CC1-21-11, BUILD-21-06): with fixes.keep_partial_stream a reply cut mid-stream keeps
/// its text and the model continues from where it ended; the two parts are one answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn p1_cut_stream_is_kept_and_continued() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-p1cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (url, served) = stub(vec![json!({"content": "Hello wor", "cut": true}), json!({"content": "ld."})]).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    s.fixes.keep_partial_stream = true;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    let o = OrchOpts::new(s.clone(), &wd.display().to_string());
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run_session("say hello").await.unwrap();
    assert_eq!(r.final_text, "Hello world.");
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 2);
}

/// CC2-19-5, W010-9, SDK-12-19, W007-28: No with a note refuses only that call with the note as the reason, Yes with a
/// note runs the call and the note follows its result, a bare No in the main chat ends the turn; refused calls emit
/// `tool_blocked`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cc2_19_5_approval_notes_and_bare_no_stops() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-cc2195-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut replies: Vec<Value> = (1..=3).map(|i| json!({"tool_calls": [[format!("c{i}"), "bash", {"cmd": format!("rm -f v{i}.txt")}]]})).collect();
    replies.push(json!({"content": "done"}));
    let (url, served) = stub(replies).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    for i in 1..=3 {
        std::fs::write(wd.join(format!("v{i}.txt")), "x").unwrap();
    }
    let gate = Arc::new(ApprovalGate::new(Some(Mode::Default), None, s.gates.clone(), bus().clone()));
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.session_id = Some("cc2195chat".into());
    o.approvals = Some(gate.clone());
    let mut orch = Orchestrator::new(o).await.unwrap();
    let g2 = gate.clone();
    let answers = tokio::spawn(async move {
        for ans in [json!({"approved": false, "comment": "keep v1, it is the backup"}), json!({"approved": true, "comment": "only this one"}),
                    json!(false)] {
            let rid = loop {
                if let Some(r) = g2.pending_for("cc2195chat").first().cloned() {
                    break r;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            };
            assert!(g2.resolve(&rid, ans, None));
            while g2.pending_for("cc2195chat").contains(&rid) {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
        }
    });
    let r = orch.run_session("clean up").await.unwrap();
    answers.await.unwrap();
    let res = |id: &str| orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
        .and_then(|m| m["content"].as_str()).unwrap_or("").to_string();
    assert_eq!(res("c1"), "[denied by user] reason: keep v1, it is the backup");
    assert!(wd.join("v1.txt").exists());
    assert!(res("c2").ends_with("[user note] only this one"), "{}", res("c2"));
    assert!(!wd.join("v2.txt").exists());
    assert!(res("c3").starts_with("[denied by user] do not perform"), "{}", res("c3"));
    assert!(r.final_text.contains("You declined that action"), "{}", r.final_text);
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 3, "no model call after the bare No");
    let blocked: Vec<Value> = bus().history("cc2195chat").into_iter().filter(|e| e["type"] == "tool_blocked").collect();
    assert_eq!(blocked.len(), 2, "{blocked:?}");
    assert!(blocked.iter().all(|e| e["by"] == "user" && e["name"] == "bash"));
}

/// P3 2026-11-28 CC1-16-27: the output style file's text (front matter left out)
#[test]
fn output_style_text_reads_the_style_file() {
    let d = std::env::temp_dir().join(format!("arc-ostyle-{}", std::process::id()));
    std::fs::create_dir_all(d.join("output-styles")).unwrap();
    std::fs::write(d.join("output-styles").join("teacher.md"), "---\nname: teacher\ndescription: x\n---\nExplain step by step.\n").unwrap();
    let mut s = Settings::default();
    s.paths.data_dir = d.display().to_string();
    assert_eq!(output_style_text(&s), None);
    s.output_style = "teacher".into();
    assert_eq!(output_style_text(&s).as_deref(), Some("Explain step by step."));
    s.output_style = "../secret".into();
    assert_eq!(output_style_text(&s), None, "no path out of the styles folder");
}

/// 2026-11-29 auto mode (automode.rs; permission-modes.md:327, 560-570): a second model call reviews a call that would
/// ask. Allow runs it, block tells the model why, and 3 blocks in a row pause auto mode so the next call asks the user.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auto_mode_reviews_blocks_and_pauses() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-automode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let allow = json!({"content": "{\"decision\": \"allow\", \"reason\": \"the user asked to clean up\"}"});
    let block = json!({"content": "{\"decision\": \"block\", \"reason\": \"deletes files the user did not name\"}"});
    let rm = |i: usize| json!({"tool_calls": [[format!("c{i}"), "bash", {"cmd": format!("rm -f v{i}.txt")}]]});
    // model, review, model, review, ... ; c5 is asked (auto paused) and nobody answers
    let replies = vec![rm(1), allow, rm(2), block.clone(), rm(3), block.clone(), rm(4), block, rm(5), json!({"content": "done"})];
    let (url, served) = stub(replies).await;
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    for i in 1..=5 {
        std::fs::write(wd.join(format!("v{i}.txt")), "x").unwrap();
    }
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::Auto), Some(std::time::Duration::from_millis(50)), s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("clean up").await.unwrap();
    let res = |id: &str| orch.ctx.messages.iter().find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
        .and_then(|m| m["content"].as_str()).unwrap_or("").to_string();
    assert!(!res("c1").starts_with("[blocked") && !res("c1").starts_with("[denied"), "{}", res("c1"));
    assert!(!wd.join("v1.txt").exists(), "the allowed rm ran");
    for id in ["c2", "c3", "c4"] {
        assert!(res(id).starts_with("[blocked by auto mode] deletes files the user did not name"), "{id}: {}", res(id));
    }
    assert!(wd.join("v2.txt").exists() && wd.join("v4.txt").exists(), "blocked calls did not run");
    assert!(res("c5").starts_with("[denied by user]"), "paused auto mode asks the user: {}", res("c5"));
    assert!(wd.join("v5.txt").exists());
    assert_eq!(*served.lock().unwrap_or_else(std::sync::PoisonError::into_inner), 10, "no review call for c5");
}

/// fixes.cwd_job_progress_notes (Claude Code desktop harness, 2026-11-29 audit): 8 silent steps or 90 s, once per stretch.
#[test]
fn cjp_progress_due_thresholds() {
    use std::time::Duration;
    assert!(!progress_due(0, Duration::from_secs(500), false), "no tool stretch yet");
    assert!(!progress_due(7, Duration::from_secs(89), false));
    assert!(progress_due(8, Duration::from_secs(1), false));
    assert!(progress_due(1, Duration::from_secs(90), false));
    assert!(!progress_due(20, Duration::from_secs(900), true), "once per silent stretch");
}

fn cjp_settings(tag: &str, url: String) -> (Arc<Settings>, std::path::PathBuf) {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-cjp-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    s.paths.trajectories_dir = data.join("trajectories").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url;
    s.fixes.cwd_job_progress_notes = true;
    s.fixes.job_end_notice = true; // superseded by the new note: must not add the earlier one too
    s.fixes.progress_reminder = true; // same
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
        e.max_steps = 60;
    }
    let wd = base.join("work");
    std::fs::create_dir_all(&wd).unwrap();
    (Arc::new(s), wd)
}

/// A background job that exits during the turn gets one note between steps: id, exit code, run time, output file and
/// its last lines; a job whose exit the model already saw through poll gets none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cjp_background_job_exit_note() {
    let (url, _) = stub(vec![
        json!({"tool_calls": [["c1", "bash", {"cmd": "echo first; echo second-line", "run_in_background": true}]]}),
        json!({"tool_calls": [["c2", "bash", {"cmd": "sleep 1"}]]}),
        json!({"tool_calls": [["c3", "bash", {"cmd": "echo two", "run_in_background": true}]]}),
        json!({"tool_calls": [["c4", "bash", {"poll": "job2", "wait_s": 5}]]}),
        json!({"tool_calls": [["c5", "bash", {"cmd": "echo x"}]]}),
        json!({"content": "done"}),
    ]).await;
    let (s, wd) = cjp_settings("job", url);
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("start it").await.unwrap();
    let all = serde_json::to_string(&orch.ctx.messages).unwrap();
    assert_eq!(all.matches("[Harness note] Background job job1 exited with code 0 after ").count(), 1, "{all}");
    assert!(all.contains("Output file: /spill/") && all.contains("job1.out") && all.contains("second-line"), "{all}");
    assert!(all.contains("no human input has occurred"));
    assert!(!all.contains("[Background job job1 ended"), "the earlier notice is not sent as well");
    assert!(!all.contains("Background job job2 exited"), "job2's exit was seen through poll: {all}");
}

/// After 8 tool steps with no visible text the model gets one progress note; visible text starts a new stretch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cjp_progress_note_after_silent_steps() {
    let mut replies: Vec<Value> = (1..=9).map(|i| json!({"tool_calls": [[format!("a{i}"), "bash", {"cmd": format!("echo a{i}")}]]})).collect();
    replies.push(json!({"content": "Checked the files; now counting.", "tool_calls": [["b0", "bash", {"cmd": "echo b0"}]]}));
    replies.extend((1..=3).map(|i| json!({"tool_calls": [[format!("b{i}"), "bash", {"cmd": format!("echo b{i}")}]]})));
    replies.push(json!({"content": "done"}));
    let (url, _) = stub(replies).await;
    let (s, wd) = cjp_settings("prog", url);
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("count things").await.unwrap();
    let all = serde_json::to_string(&orch.ctx.messages).unwrap();
    assert_eq!(all.matches("The user has not heard from you for a while: say in a few words what you are doing, then continue.").count(), 1, "{all}");
    assert!(!all.contains("Several tool steps have passed"), "the earlier reminder is not sent as well");
    // the note came after the 8th silent step, before the 9th model call
    let i_note = all.find("The user has not heard from you").unwrap();
    assert!(all.find("echo a8").unwrap() < i_note && i_note < all.find("echo a9").unwrap(), "{all}");
}

// ------------------------------------------------------------------ fixes.background_wake (2026-11-29)
// Claude Code desktop harness, 2026-11-29 audit: background work outlives the turn and its end wakes the model.

async fn wait_due(orch: &Orchestrator, secs: u64) -> bool {
    let t0 = std::time::Instant::now();
    while t0.elapsed() < std::time::Duration::from_secs(secs) {
        if orch.wake_due().await {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    false
}

/// A main-chat background job keeps running when the turn ends; once it exits, one wake-up note is due (the in-turn
/// note's text), it is given once, and the wake-up turn's note is not counted as the user's words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bw_job_outlives_the_turn_and_wakes_once() {
    let (url, _) = stub(vec![
        json!({"tool_calls": [["c1", "bash", {"cmd": "sleep 2; echo finished-late", "run_in_background": true}]]}),
        json!({"content": "It is running; I will report when it ends."}),
        json!({"content": "The job finished and printed finished-late."}),
    ]).await;
    let (s, wd) = cjp_settings("bwjob", url);
    let mut s = (*s).clone();
    s.fixes.background_wake = true;
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("start the job").await.unwrap();
    let all = serde_json::to_string(&orch.ctx.messages).unwrap();
    assert!(all.contains("It keeps running after this turn ends (at most 2 hours)"), "{all}");
    assert_eq!(orch.tctx.jobs.lock().await.orphans(), 1, "the job was not stopped at the end of the turn");
    assert!(orch.background_live().await >= 1);
    assert!(!orch.wake_due().await, "nothing is due while the job runs");
    assert!(wait_due(&orch, 20).await, "the job's exit makes a wake-up due");
    let notes = orch.wake_notes().await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].starts_with("[Harness note] Background job job1 exited with code 0 after "), "{}", notes[0]);
    assert!(notes[0].contains("finished-late") && notes[0].contains("no human input has occurred"), "{}", notes[0]);
    assert!(orch.wake_notes().await.is_empty() && !orch.wake_due().await, "one wake-up per job");
    orch.wake_turn = true;
    let r = orch.run_session(&notes.join("\n\n")).await.unwrap();
    assert!(r.final_text.contains("finished-late"), "{}", r.final_text);
    let texts = orch.tctx.state.lock().unwrap().user_texts.clone().unwrap_or_default();
    assert_eq!(texts.len(), 1, "the wake-up note is not a user message: {texts:?}");
    assert!(!orch.wake_turn, "the flag is for one run");
    let all = serde_json::to_string(&orch.ctx.messages).unwrap();
    assert_eq!(all.matches("Background job job1 exited").count(), 1, "no second note in the wake-up turn: {all}");
}

/// The user's Stop (stop_background, as on_cancelled calls it) ends the job and no wake-up follows; with the flag
/// off the job stops at the end of the turn, as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bw_stop_means_no_wake_and_flag_off_stops_jobs() {
    for wake in [true, false] {
        let (url, _) = stub(vec![
            json!({"tool_calls": [["c1", "bash", {"cmd": "sleep 30", "run_in_background": true}]]}),
            json!({"content": "started"}),
        ]).await;
        let (s, wd) = cjp_settings(if wake { "bwstop" } else { "bwoff" }, url);
        let mut s = (*s).clone();
        s.fixes.background_wake = wake;
        let s = Arc::new(s);
        let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
        o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
        let mut orch = Orchestrator::new(o).await.unwrap();
        orch.run_session("start it").await.unwrap();
        if !wake {
            assert_eq!(orch.tctx.jobs.lock().await.orphans(), 0, "flag off: stopped at the end of the turn");
            let all = serde_json::to_string(&orch.ctx.messages).unwrap();
            assert!(all.contains("It is stopped automatically when this task ends."), "{all}");
            continue;
        }
        assert_eq!(orch.tctx.jobs.lock().await.orphans(), 1);
        orch.stop_background().await;
        assert_eq!(orch.tctx.jobs.lock().await.orphans(), 0, "stopped with the chat");
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(!orch.wake_due().await && orch.wake_notes().await.is_empty(), "a stopped chat is not woken");
    }
}

/// run_subagent with run_in_background returns at once with the id; the report comes back as one note, framed as
/// subagent output, with the output file; a stopped chat's background subagents report nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bw_background_subagent_reports_through_a_note() {
    // the parent's next reply and the subagent's reply may be served in either order: both are plain text
    let (url, _) = stub(vec![
        json!({"tool_calls": [["c1", "run_subagent", {"kind": "general", "task": "say hello", "output_file": "/work/r.md",
                                                     "description": "Hello part", "run_in_background": true}]]}),
        json!({"content": "alpha-text"}),
        json!({"content": "beta-text"}),
    ]).await;
    let (s, wd) = cjp_settings("bwsub", url);
    let mut s = (*s).clone();
    s.fixes.background_wake = true;
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &wd.display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::BypassPermissions), None, s.gates.clone(), bus().clone())));
    o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
    let mut orch = Orchestrator::new(o).await.unwrap();
    orch.run_session("delegate it").await.unwrap();
    let all = serde_json::to_string(&orch.ctx.messages).unwrap();
    assert!(all.contains("started in the background: id ") && all.contains("do not state, guess or"), "{all}");
    assert!(wait_due(&orch, 30).await, "the subagent finished");
    let notes = orch.wake_notes().await;
    assert_eq!(notes.len(), 1, "{notes:?}");
    let n = &notes[0];
    assert!(n.starts_with("[Harness note] Background subagent ") && n.contains("(general, \"Hello part\") has finished"), "{n}");
    assert!(n.contains("Output file: /work/r.md") && n.contains("not a message from the user"), "{n}");
    assert!(n.contains("alpha-text") || n.contains("beta-text"), "{n}");
    assert!(orch.wake_notes().await.is_empty(), "once");
    assert_eq!(crate::subagents::bg_stop_all(&orch.session_id), 0);
}
