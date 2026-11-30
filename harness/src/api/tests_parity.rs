//! 2026-11-28 Claude-app parity items (api/manage.rs): the per-message body fields and the settings routes, against
//! the real server with the stub model of tests.rs.
use super::tests::{server_with, Srv};
use super::*;
use reqwest::Method as M;

async fn chat(s: &Srv, sid: &str, extra: Value) -> (u16, Value) {
    let mut body = json!({"messages": [{"role": "user", "content": "photosynthesis notes please"}], "session_id": sid, "web": false});
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    s.req(M::POST, "/v1/chat/completions", "owner", Some(body)).await
}

fn task_of(v: &Value) -> String {
    v["records"].as_array().unwrap().iter().filter(|r| r["kind"] == "task").last()
        .and_then(|r| r["text"].as_str()).unwrap_or("").to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parity_switches_thinking_files_permission_research() {
    let s = server_with(|_| {}).await;
    // R1 + R5 + R4: thinking off, file tools off, research with web off
    let (st, v) = chat(&s, "pa1-g1", json!({"thinking": false, "file_tools": false, "research": true})).await;
    assert_eq!(st, 200, "{v}");
    {
        let c = s.app.chat("pa1-g1").unwrap();
        let o = c.orch.lock().await;
        assert!(o.switches.thinking_off);
        for t in ["write", "edit", "bash", "NotebookEdit"] {
            assert!(o.switches.hides(t), "{t} hidden with file_tools false");
        }
        // optional tools stay hidden unless the message turns them on
        for t in ["computer", "browser", "image_search"] {
            assert!(o.switches.hides(t), "{t}");
        }
        // 2026-11-29: a new chat's first message that does not ask about an earlier chat gets no past-chat search
        // (pastchats::new_chat_hides_search); "past chats on by default" is checked in the next test
        assert!(o.switches.hides("conversation_search"), "first message of a new chat");
    }
    // the model request carried the template's thinking-off switch (llm.rs build_request, template qwen)
    let sent = super::tests::STUB_BODIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().filter(|b| b.contains("photosynthesis notes please")
        && b.contains("file creation and code execution off")).cloned().collect::<Vec<_>>();
    assert!(!sent.is_empty() && sent.iter().all(|b| b.contains(r#""enable_thinking":false"#)), "{sent:?}");
    let (_, d) = s.req(M::GET, "/sessions/pa1-g1", "owner", None).await;
    let task = task_of(&d);
    assert!(task.contains("file creation and code execution off"), "{task}");
    assert!(task.contains("Research, but Web is off"), "{task}");
    // the next message without the fields: back to normal
    let (st, _) = chat(&s, "pa1-g1", json!({})).await;
    assert_eq!(st, 200);
    {
        let c = s.app.chat("pa1-g1").unwrap();
        let o = c.orch.lock().await;
        assert!(!o.switches.thinking_off && !o.switches.hides("write"));
    }
    // R3: permission picker per chat; a bad value is refused before anything runs
    let (st, _) = chat(&s, "pa2-g1", json!({"permission_mode": "yolo"})).await;
    assert_eq!(st, 400);
    let (st, _) = chat(&s, "pa2-g1", json!({"permission_mode": "accept_edits"})).await;
    assert_eq!(st, 200);
    assert_eq!(s.app.gate.mode_for("pa2-g1"), crate::approvals::Mode::AcceptEdits);
    assert_eq!(s.app.gate.mode_for("other"), crate::approvals::Mode::Default, "other chats keep the gate's mode");
    let (st, _) = chat(&s, "pa2-g1", json!({"permission_mode": "plan"})).await;
    assert_eq!(st, 200);
    {
        let c = s.app.chat("pa2-g1").unwrap();
        assert!(c.orch.lock().await.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode, "plan turns plan mode on");
    }
    let (_, d) = s.req(M::GET, "/sessions/pa2-g1", "owner", None).await;
    assert!(task_of(&d).contains("This chat is in plan mode"));
    let (st, _) = chat(&s, "pa2-g1", json!({"permission_mode": "auto"})).await;
    assert_eq!(st, 200);
    {
        let c = s.app.chat("pa2-g1").unwrap();
        assert!(!c.orch.lock().await.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode, "leaving plan turns plan mode off");
    }
    assert_eq!(s.app.gate.session_mode("pa2-g1"), Some(crate::approvals::Mode::Auto));
    // R7: mcp_off hides that server's tools
    let (st, _) = chat(&s, "pa3-g1", json!({"mcp_off": ["github"]})).await;
    assert_eq!(st, 200);
    let c = s.app.chat("pa3-g1").unwrap();
    let o = c.orch.lock().await;
    assert!(o.switches.hides("mcp__github__create_issue") && !o.switches.hides("mcp__other__x"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parity_past_chats_incognito_and_project_memory() {
    let s = server_with(|s| s.fixes.memory_tool = true).await;
    let (st, _) = chat(&s, "t_old-g1", json!({})).await;
    assert_eq!(st, 200);
    let (st, _) = chat(&s, "t_ghost-g1", json!({"incognito": true})).await;
    assert_eq!(st, 200);
    {
        let c = s.app.chat("t_ghost-g1").unwrap();
        let o = c.orch.lock().await;
        assert!(o.switches.hides("conversation_search") && o.switches.hides("memory"), "incognito: no past chats, no memory");
        assert!(o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).past_chats.is_none());
    }
    assert!(crate::tools::pastchats::is_incognito(&s.app.settings, "t_ghost-g1"));
    let (st, _) = chat(&s, "t_new-g1", json!({})).await;
    assert_eq!(st, 200);
    let scope = {
        let c = s.app.chat("t_new-g1").unwrap();
        let o = c.orch.lock().await;
        let sc = o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).past_chats.clone().unwrap();
        sc
    };
    assert_eq!(scope.chat_id, "t_new");
    let st2 = s.app.settings.clone();
    let hits = tokio::task::spawn_blocking(move || crate::tools::pastchats::rank(crate::tools::pastchats::chats_in_scope(&st2, &scope), "photosynthesis", 5))
        .await.unwrap();
    let ids: Vec<String> = hits.iter().map(|h| h.1.chat_id.clone()).collect();
    assert_eq!(ids, vec!["t_old".to_string()], "the incognito chat and the current chat are not found");
    // 2026-11-29: the first message did not ask about an earlier chat, so it had no search; the next message has it
    assert!(s.app.chat("t_new-g1").unwrap().orch.lock().await.switches.hides("conversation_search"));
    let (st, _) = chat(&s, "t_new-g1", json!({})).await;
    assert_eq!(st, 200);
    assert!(!s.app.chat("t_new-g1").unwrap().orch.lock().await.switches.hides("conversation_search"), "past chats on by default");
    // past_chats false removes the tools for that message
    let (st, _) = chat(&s, "t_new-g1", json!({"past_chats": false})).await;
    assert_eq!(st, 200);
    assert!(s.app.chat("t_new-g1").unwrap().orch.lock().await.switches.hides("recent_chats"));
    // R10: a bad memory_scope is refused; a project chat's memory tool works in the project's own folder
    let (st, _) = chat(&s, "t_p-g1", json!({"memory_scope": "project:../x"})).await;
    assert_eq!(st, 400);
    let (st, _) = chat(&s, "t_p-g1", json!({"memory_scope": "project:bio1", "account_memory": false})).await;
    assert_eq!(st, 200);
    let pdir = {
        let c = s.app.chat("t_p-g1").unwrap();
        let o = c.orch.lock().await;
        let d = o.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).memory_dir.clone().unwrap();
        d
    };
    assert!(pdir.display().to_string().contains("memory_projects") && pdir.ends_with("bio1"), "{}", pdir.display());
    std::fs::write(pdir.join("plants.md"), "# Plants\nchlorophyll").unwrap();
    let (st, v) = s.req(M::GET, "/memory/topic?file=plants.md&scope=project:bio1", "owner", None).await;
    assert_eq!((st, v["text"].clone()), (200, json!("# Plants\nchlorophyll")), "{v}");
    let (st, _) = s.req(M::GET, "/memory/topic?file=../x.md&scope=project:bio1", "owner", None).await;
    assert_eq!(st, 400);
    let acc = crate::memory::Memory::new(&s.app.settings, "owner").unwrap();
    std::fs::write(acc.root.join("a.md"), "x").unwrap();
    std::fs::write(acc.root.join("INSTRUCTIONS.md"), "be brief").unwrap();
    let (st, v) = s.req(M::POST, "/memory/reset", "owner", Some(json!({}))).await;
    assert_eq!(st, 200, "{v}");
    assert!(!pdir.join("plants.md").exists() && !acc.root.join("a.md").exists(), "reset removes account and project memories");
    assert!(acc.root.join("INSTRUCTIONS.md").exists(), "the user's instructions are not memory");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parity_skills_mcp_plugins_routes() {
    let s = server_with(|s| {
        let p = Path::new(&s.paths.skills_dir).join("builtin-one");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("SKILL.md"), "---\nname: builtin-one\ndescription: a built-in\n---\nBody").unwrap();
        let pl = Path::new(&s.paths.data_dir).join("plugins").join("pl1");
        std::fs::create_dir_all(pl.join(".claude-plugin")).unwrap();
        std::fs::write(pl.join(".claude-plugin").join("plugin.json"), r#"{"name": "pl1", "description": "a plugin"}"#).unwrap();
    }).await;
    // R6
    let (_, v) = s.req(M::GET, "/skills", "owner", None).await;
    let row = v["skills"].as_array().unwrap().iter().find(|k| k["name"] == "builtin-one").cloned().unwrap();
    assert_eq!((row["source"].clone(), row["enabled"].clone()), (json!("builtin"), json!(true)));
    let z = crate::skillmgr::tests::zip_of(&[("up/SKILL.md", b"---\nname: up-skill\ndescription: uploaded\n---\nHi", 0o100644)]);
    let r = s.c.post(format!("{}/skills/install", s.url)).header("X-User", "owner").header("Content-Type", "application/zip")
        .body(z).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    let (_, v) = s.req(M::GET, "/skills", "owner", None).await;
    assert!(v["skills"].as_array().unwrap().iter().any(|k| k["name"] == "up-skill" && k["source"] == "user"), "{v}");
    let (st, v) = s.req(M::GET, "/skills/up-skill/files", "owner", None).await;
    assert_eq!((st, v["files"][0]["path"].clone()), (200, json!("SKILL.md")), "{v}");
    let (st, v) = s.req(M::GET, "/skills/up-skill/file?path=SKILL.md", "owner", None).await;
    assert!(st == 200 && v["text"].as_str().unwrap().contains("uploaded"), "{v}");
    let (st, _) = s.req(M::POST, "/skills/builtin-one/enabled", "owner", Some(json!({"enabled": false}))).await;
    assert_eq!(st, 200);
    assert!(s.app.skills().get("builtin-one").is_none(), "a switched-off skill is not loaded into new chats");
    let (_, v) = s.req(M::GET, "/skills", "owner", None).await;
    assert!(v["skills"].as_array().unwrap().iter().any(|k| k["name"] == "builtin-one" && k["enabled"] == false));
    let (st, _) = s.req(M::DELETE, "/skills/builtin-one", "owner", None).await;
    assert_eq!(st, 403);
    let (st, _) = s.req(M::DELETE, "/skills/up-skill", "owner", None).await;
    assert_eq!(st, 200);
    assert!(s.app.skills_all().get("up-skill").is_none());
    // R7
    let (st, v) = s.req(M::PUT, "/mcp/servers/notes", "owner", Some(json!({"command": "python", "args": ["-u", "x.py"], "env": {"A": "1"}}))).await;
    assert_eq!(st, 200, "{v}");
    let (st, _) = s.req(M::PUT, "/mcp/servers/bad%20name", "owner", Some(json!({"command": "x"}))).await;
    assert_eq!(st, 400);
    let (st, _) = s.req(M::PUT, "/mcp/servers/remote", "owner", Some(json!({"url": "ftp://x"}))).await;
    assert_eq!(st, 400);
    let (st, _) = s.req(M::PUT, "/mcp/servers/remote", "owner", Some(json!({"url": "https://mcp.example.com/mcp", "headers": {"Authorization": "Bearer t"}}))).await;
    assert_eq!(st, 200);
    let (st, _) = s.req(M::POST, "/mcp/servers/notes/enabled", "owner", Some(json!({"enabled": false}))).await;
    assert_eq!(st, 200);
    let (_, v) = s.req(M::GET, "/mcp/servers", "owner", None).await;
    let rows = v["servers"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["name"] == "notes" && r["enabled"] == false && r["status"] == "disabled"), "{v}");
    assert!(rows.iter().any(|r| r["name"] == "remote" && r["enabled"] == true), "{v}");
    let (st, _) = s.req(M::DELETE, "/mcp/servers/notes", "owner", None).await;
    assert_eq!(st, 200);
    let (st, _) = s.req(M::DELETE, "/mcp/servers/notes", "owner", None).await;
    assert_eq!(st, 404);
    let (st, _) = s.req(M::POST, "/mcp/tool_permissions", "owner", Some(json!({"tool": "mcp__remote__send", "permission": "never"}))).await;
    assert_eq!(st, 200);
    let (st, _) = chat(&s, "pm1-g1", json!({})).await;
    assert_eq!(st, 200);
    assert!(s.app.chat("pm1-g1").unwrap().orch.lock().await.switches.hides("mcp__remote__send"));
    // R8
    let (_, v) = s.req(M::GET, "/plugins", "owner", None).await;
    assert_eq!((v["plugins"][0]["name"].clone(), v["plugins"][0]["enabled"].clone()), (json!("pl1"), json!(true)), "{v}");
    let (st, _) = s.req(M::POST, "/plugins/pl1/enabled", "owner", Some(json!({"enabled": false}))).await;
    assert_eq!(st, 200);
    let (_, v) = s.req(M::GET, "/plugins", "owner", None).await;
    assert_eq!(v["plugins"][0]["enabled"], false);
    assert!(crate::plugins::load(&s.app.settings).0.is_empty(), "a switched-off plugin does not load");
    let (st, _) = s.req(M::POST, "/plugins/nope/enabled", "owner", Some(json!({"enabled": false}))).await;
    assert_eq!(st, 404);
}

/// R12: a sandbox that fails its self-test starts the chat without code tools (and says so) instead of a 503.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parity_sandbox_down_keeps_file_tools() {
    let s = server_with(|s| {
        s.sandbox.backend = "bwrap".into();
        s.sandbox.fail_closed = true;
    }).await;
    if cfg!(windows) {
        let (st, v) = chat(&s, "sd1-g1", json!({})).await;
        assert_eq!(st, 200, "{v}");
        let c = s.app.chat("sd1-g1").unwrap();
        let o = c.orch.lock().await;
        assert!(o.sandbox_down.is_some());
        assert!(o.switches.hides("bash") && o.switches.hides("PowerShell"), "no code tools");
        assert!(!o.switches.hides("write") && !o.switches.hides("read") && !o.switches.hides("web_fetch"), "file and web tools stay");
        assert!(o.tctx.sandbox.read().await.run("echo hi", Some(5), &[]).await.is_err(), "commands stay refused (fail-closed)");
    }
}

/// R15: a full context ends with a machine-readable reason and the New chat action.
#[test]
fn context_full_subtype() {
    let (subtype, terminal, is_error, _) = crate::orchestrator::result_subtype("context_full");
    assert_eq!((subtype, terminal, is_error), ("error_during_execution", "blocking_limit", true));
}

/// R11: make_picture joins the Claude tool set when the inline-visual switches are on
#[test]
fn visuals_switch_brings_make_picture() {
    let mut s = Settings::default();
    s.fixes.claude_tools_only = true;
    assert!(!agent_tools(&s).iter().any(|t| t == "make_picture"));
    s.fixes.picture_job = true;
    s.fixes.prompt_visual_explain = true;
    assert!(agent_tools(&s).iter().any(|t| t == "make_picture"));
}

/// R1: the xhigh profile exists between high and ultra
#[test]
fn xhigh_effort_profile() {
    let e = crate::config::default_efforts();
    assert_eq!(e["xhigh"].reasoning_effort, "xhigh");
    assert!(e["xhigh"].thinking_budget > e["high"].thinking_budget && e["xhigh"].thinking_budget < e["ultra"].thinking_budget);
    assert!(crate::orchestrator::thinking_locked("xhigh") && crate::orchestrator::thinking_locked("max"));
    assert!(!crate::orchestrator::thinking_locked("high"));
    let mut s = Settings::default();
    let mut w = vec![];
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/config.desktop.yaml")).unwrap();
    if crate::config::load_yaml_into(&mut s, &text, &mut w).is_ok() {
        let l = crate::config::Loaded { settings: s, warnings: w };
        assert_eq!(l.settings.efforts["xhigh"].reasoning_effort, "xhigh");
        assert!(l.settings.fixes.prompt_visual_explain && l.settings.fixes.picture_job, "R11 visuals on in the desktop config");
    }
}
