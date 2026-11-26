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
    assert_eq!(*served.lock().unwrap(), 1, "no model call after the batch hook stopped the loop");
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
    let proj_i = texts.iter().position(|t| t.contains("Always answer in haiku.")).expect("the folder's CLAUDE.md is a system message");
    assert!(proj_i > user_i && sys[proj_i]["role"] == "system", "after the user's instructions");
    assert!(texts[proj_i].contains("STYLE-IMPORTED") && texts[proj_i].contains("UNSCOPED-RULE") && !texts[proj_i].contains("SUBFOLDER-RULE"));
    // the folder skill is listed for the model
    assert!(texts[0].contains("- summarize: summarize in a fork"), "{}", texts[0]);
    orch.run_session("read the notes").await.unwrap();
    let after_read = orch.ctx.messages.iter().filter_map(|m| m["content"].as_str()).any(|c| c.contains("SUBFOLDER-RULE"));
    assert!(after_read, "the subfolder CLAUDE.md came with the read: {:?}", orch.ctx.messages);
    // context: fork - the body runs as a checker subagent; its reply comes back inline
    let r = orch.tools.call("load_skill", &orch.tctx, json!({"name": "summarize"})).await;
    assert!(r.contains("<skill_result name=\"summarize\" context=\"fork\" agent=\"checker\">") && r.contains("FORK-REPLY"), "{r}");
    assert_eq!(*served.lock().unwrap(), 3);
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
    assert_eq!(orch.tctx.mcp_tools.lock().unwrap().len(), orch.tools.mcp_tools().len(), "subagents can inherit them");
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
