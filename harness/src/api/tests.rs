//! api.rs: helpers against tools/gen_fixtures_api.py, then the real server on a random port with a stub model.
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_api.json")).unwrap()
}

#[test]
fn helpers_match_python() {
    let g = golden();
    let a4: Vec<String> = serde_json::from_value(g["a4"].clone()).unwrap();
    for (sid, want) in g["sids"].as_object().unwrap() {
        if a4.contains(sid) {
            assert!(!valid_session_id(sid), "A4: {sid} is a Windows device name");
        } else {
            assert_eq!(json!(valid_session_id(sid)), *want, "{sid:?}");
        }
    }
    let dates: Vec<String> = [(2026, 11, 15), (2024, 2, 29), (2000, 1, 1), (2027, 12, 31)].iter().map(|d| date_note(Some(*d))).collect();
    assert_eq!(json!(dates), g["date"]);
    let names: Vec<String> = ["pdf", "tamil-explain", "chart"].iter().map(|s| s.to_string()).collect();
    for c in g["skill"].as_array().unwrap() {
        let (f, t) = split_skill_command(c[0].as_str().unwrap(), &names);
        assert_eq!(json!([f, t]), c[1], "{}", c[0]);
    }
    assert_eq!(chunk("chatcmpl-x", 1700000000, "arcnave", json!({"content": "தமிழ் \"q\""}), None), g["chunk"].as_str().unwrap());
    assert_eq!(chunk("chatcmpl-x", 1700000000, "arcnave", json!({}), Some("stop")), g["chunk_stop"].as_str().unwrap());
    assert_eq!(completion("c", 1, "arcnave", "hi", 10, 5, Some(3)), g["completion"]);
    let shorts: Vec<String> = [json!({"path": "/work/a.md"}), json!({"cmd": "x".repeat(200)}), Value::Null, json!({"t": "தமிழ்".repeat(30)})]
        .iter().map(short).collect();
    assert_eq!(json!(shorts), g["short"]);
    let body = b"--XyZ\r\nContent-Disposition: form-data; name=\"scope\"\r\n\r\nowner\r\n--XyZ\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a b.txt\"\r\nContent-Type: text/plain\r\n\r\nline1\r\nline2\r\n--XyZ--\r\n";
    let parts = parse_multipart("multipart/form-data; boundary=XyZ", body).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!((parts[0].name.as_str(), parts[0].data.as_slice()), ("scope", b"owner".as_slice()));
    assert_eq!((parts[1].filename.as_deref(), parts[1].data.as_slice()), (Some("a b.txt"), b"line1\r\nline2".as_slice()));
}

/// Every request the stub models received (tests_parity.rs checks what a switch sent).
pub(super) static STUB_BODIES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A model that answers every chat call with "Answer: <n>" (streamed or not).
async fn model_stub() -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            n += 1;
            let k = n;
            tokio::spawn(async move {
                let (mut buf, mut tmp) = (vec![], vec![0u8; 1 << 16]);
                loop {
                    let m = s.read(&mut tmp).await.unwrap_or(0);
                    if m == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..m]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                }
                let t = String::from_utf8_lossy(&buf).into_owned();
                STUB_BODIES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(t.clone());
                let resp = if t.starts_with("GET") {
                    let b = json!({"data": [{"id": "m", "max_model_len": 128000}]}).to_string();
                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())
                } else if t.contains("\"stream\":true") || t.contains("\"stream\": true") {
                    let b = format!("data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                        json!({"choices": [{"index": 0, "delta": {"content": format!("Answer: {k}")}, "finish_reason": null}]}),
                        json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 100, "completion_tokens": 5}}));
                    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())
                } else {
                    let b = json!({"choices": [{"message": {"content": format!("Answer: {k}")}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 100, "completion_tokens": 5}}).to_string();
                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())
                };
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    base
}

pub(super) struct Srv {
    pub(super) url: String,
    pub(super) c: reqwest::Client,
    pub(super) app: Arc<App>,
}

impl Srv {
    pub(super) async fn req(&self, m: reqwest::Method, path: &str, user: &str, body: Option<Value>) -> (u16, Value) {
        let mut r = self.c.request(m, format!("{}{path}", self.url)).header("X-User", user);
        if let Some(b) = body {
            r = r.json(&b);
        }
        let resp = r.send().await.unwrap();
        let st = resp.status().as_u16();
        let t = resp.text().await.unwrap_or_default();
        (st, serde_json::from_str(&t).unwrap_or(Value::String(t)))
    }
}

async fn server() -> Srv {
    server_with(|_| {}).await
}

pub(super) async fn server_with(edit: impl FnOnce(&mut Settings)) -> Srv {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-api-{}-{}", std::process::id(), hex(4)));
    let _ = std::fs::remove_dir_all(&base);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let mut s = Settings::default();
    let data = base.join("data");
    s.paths.data_dir = data.display().to_string();
    for (f, d) in [("workspaces", "workspaces"), ("trajectories", "trajectories"), ("memory", "memory"), ("uploads", "uploads")] {
        let p = data.join(d).display().to_string();
        match f {
            "workspaces" => s.paths.workspaces_dir = p,
            "trajectories" => s.paths.trajectories_dir = p,
            "memory" => s.paths.memory_dir = p,
            _ => s.paths.uploads_dir = p,
        }
    }
    s.paths.index_db = data.join("index.sqlite").display().to_string();
    s.paths.queue_db = data.join("queue.sqlite").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.base_url = model_stub().await;
    s.llm.model = "m".into();
    s.llm.max_retries = 0;
    s.port = port as i64;
    edit(&mut s);
    let app = App::new(Arc::new(s)).unwrap();
    tokio::spawn(serve_listener(app.clone(), l));
    Srv { url: format!("http://127.0.0.1:{port}"), c: reqwest::Client::new(), app }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn server_routes_and_fixes() {
    let s = server().await;
    use reqwest::Method as M;
    let (st, v) = s.req(M::GET, "/v1/models", "owner", None).await;
    assert_eq!((st, v["data"][0]["id"].clone()), (200, json!("arcnave")));
    // a non-streamed chat: the run goes through the orchestrator and the stub model
    let body = json!({"messages": [{"role": "user", "content": "photosynthesis enna?"}], "session_id": "s1", "web": false});
    let (st, v) = s.req(M::POST, "/v1/chat/completions", "owner", Some(body.clone())).await;
    assert_eq!(st, 200, "{v}");
    let content = v["choices"][0]["message"]["content"].as_str().unwrap();
    assert!(content.starts_with("Answer: ") && content.contains("--- Receipt ---"), "{content}");
    assert_eq!(v["arcnave"]["session_id"], "s1");
    // the same session from another user
    let (st, _) = s.req(M::POST, "/v1/chat/completions", "ravi", Some(body.clone())).await;
    assert_eq!(st, 403);
    // a streamed chat: SSE chunks, content, receipt as reasoning, stop, [DONE]
    let r = s.c.post(format!("{}/v1/chat/completions", s.url)).header("X-User", "owner")
        .json(&json!({"messages": [{"role": "user", "content": "inno oru kelvi"}], "session_id": "s1", "stream": true})).send().await.unwrap();
    let sse_text = r.text().await.unwrap();
    assert!(sse_text.contains("\"content\": \"Answer: "), "{sse_text}");
    assert!(sse_text.contains("--- Receipt ---") && sse_text.contains("\"finish_reason\": \"stop\"") && sse_text.ends_with("data: [DONE]\n\n"), "{sse_text}");
    // sessions, detail, rewind
    let (_, v) = s.req(M::GET, "/sessions", "owner", None).await;
    assert_eq!(v["sessions"][0]["id"], "s1");
    let (_, v) = s.req(M::GET, "/sessions", "ravi", None).await;
    assert_eq!(v["sessions"], json!([]));
    let (st, v) = s.req(M::GET, "/sessions/s1", "owner", None).await;
    assert!(st == 200 && v["records"].as_array().unwrap().len() > 3);
    let (st, v) = s.req(M::POST, "/sessions/s1/rewind", "owner", Some(json!({"user_turn": 2}))).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["conversation"]["kept_count"], 3, "{v}"); // the first message, its plan, its answer
    assert_eq!(v["files"]["ok"], true, "{v}");
    // A1 / A4 / A3 / A9
    let r = s.c.post(format!("{}/memory", s.url)).header("X-User", "owner").header("content-type", "application/json").body("[\"x\"]").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 400);
    let (st, _) = s.req(M::POST, "/v1/chat/completions", "owner", Some(json!({"messages": [], "session_id": "NUL"}))).await;
    assert_eq!(st, 400);
    let (st, _) = s.req(M::GET, "/search?scope=owner&q=x&k=abc", "owner", None).await;
    assert_eq!(st, 400);
    // A6: another user's scope
    let (st, _) = s.req(M::GET, "/docs?scope=ravi", "owner", None).await;
    assert_eq!(st, 403);
    let (st, _) = s.req(M::GET, "/docs?scope=syllabus", "owner", None).await;
    assert_eq!(st, 200);
    // memory
    let (st, _) = s.req(M::POST, "/memory", "owner", Some(json!({"fact": "likes physics", "user_claim": false}))).await;
    assert_eq!(st, 200);
    let (_, v) = s.req(M::GET, "/memory", "owner", None).await;
    assert!(v.as_str().unwrap().contains("- likes physics"));
    // ingest (multipart) into the caller's scope, then search and attach it
    let form = b"--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"notes.txt\"\r\nContent-Type: text/plain\r\n\r\nChlorophyll absorbs sunlight in the leaf.\n\r\n--B--\r\n";
    let r = s.c.post(format!("{}/ingest", s.url)).header("X-User", "owner").header("content-type", "multipart/form-data; boundary=B")
        .body(form.to_vec()).send().await.unwrap();
    let m: Value = r.json().await.unwrap();
    assert_eq!(m["file"], "notes.txt", "{m}");
    let (_, v) = s.req(M::GET, "/search?scope=owner&q=chlorophyll", "owner", None).await;
    assert_eq!(v["hits"][0]["doc"], "notes.txt", "{v}");
    let r = s.c.post(format!("{}/ingest", s.url)).header("X-User", "owner").header("content-type", "multipart/form-data; boundary=B")
        .body(b"--B\r\nContent-Disposition: form-data; name=\"scope\"\r\n\r\nravi\r\n--B\r\nContent-Disposition: form-data; name=\"file\"; filename=\"x.txt\"\r\n\r\nx\r\n--B--\r\n".to_vec()).send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403, "A6: no writing into another user's scope");
    // tasks: owner-only list, A2 protected scope, bad numbers
    let (st, v) = s.req(M::POST, "/tasks", "owner", Some(json!({"kind": "consolidate_memory", "run_at": 4102444800.0}))).await;
    assert_eq!(st, 200, "{v}");
    let (_, v) = s.req(M::GET, "/tasks", "owner", None).await;
    assert_eq!(v["jobs"].as_array().unwrap().len(), 1);
    let (_, v) = s.req(M::GET, "/tasks", "ravi", None).await;
    assert_eq!(v["jobs"], json!([]));
    let up = s.app.settings.paths.uploads_dir.clone();
    let (st, _) = s.req(M::POST, "/tasks", "owner", Some(json!({"kind": "ingest", "payload": {"file": format!("{up}/x.pdf"), "scope": "syllabus"}}))).await;
    assert_eq!(st, 403, "A2");
    let (st, _) = s.req(M::POST, "/tasks", "owner", Some(json!({"kind": "agent_task", "every_s": 5}))).await;
    assert_eq!(st, 400);
    // A10: the first events subscriber of a new session claims it
    let r = s.c.get(format!("{}/events/newsess", s.url)).header("X-User", "owner").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200);
    drop(r);
    let (st, _) = s.req(M::POST, "/v1/chat/completions", "ravi", Some(json!({"messages": [{"role": "user", "content": "hi"}], "session_id": "newsess"}))).await;
    assert_eq!(st, 403, "A10");
    // API2: a web page's request and a rebinding Host are refused
    let r = s.c.post(format!("{}/memory", s.url)).header("Origin", "https://evil.example").header("content-type", "text/plain")
        .body("{\"fact\": \"planted\"}").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    let r = s.c.get(format!("{}/memory", s.url)).header("Host", "attacker.example").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 403);
    let r = s.c.get(format!("{}/memory", s.url)).header("Origin", s.url.clone()).header("X-User", "owner").send().await.unwrap();
    assert_eq!(r.status().as_u16(), 200, "the server's own page may call it");
    // health
    let (st, v) = s.req(M::GET, "/health", "owner", None).await;
    assert_eq!(st, 200);
    assert_eq!(v["ok"], true, "{v}");
    let (st, _) = s.req(M::GET, "/nope", "owner", None).await;
    assert_eq!(st, 404);
}

/// P2: a UserPromptSubmit hook that blocks refuses the message with its reason and the original prompt
/// (hooks.md:1567-1607); one that passes adds its stdout as context and the run goes on (hooks.md:1571-1574).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn p2_user_prompt_submit_blocks_or_adds_context() {
    let dir = std::env::temp_dir().join(format!("arc-p2api-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("ups.out");
    std::fs::write(&out, "{\"decision\": \"block\", \"reason\": \"no homework answers\"}").unwrap();
    // the hook blocks only prompts that mention "homework" (findstr / grep exits 0 on a match)
    let cmd = if cfg!(windows) {
        format!("findstr /C:homework >nul && (type \"{}\" & exit 0) || (echo Course: physics & exit 0)", out.display())
    } else {
        format!("grep -q homework && (cat \"{}\"; exit 0) || (echo Course: physics; exit 0)", out.display())
    };
    let s = server_with(|s| {
        s.hooks = serde_json::from_value(json!({"UserPromptSubmit": [{"hooks": [{"type": "command", "command": cmd}]}]})).unwrap();
    }).await;
    use reqwest::Method as M;
    let body = json!({"messages": [{"role": "user", "content": "do my homework"}], "session_id": "ups1", "web": false});
    let (st, v) = s.req(M::POST, "/v1/chat/completions", "owner", Some(body)).await;
    assert_eq!(st, 200, "{v}");
    let content = v["choices"][0]["message"]["content"].as_str().unwrap();
    assert!(content.contains("blocked by a UserPromptSubmit hook: no homework answers") && content.contains("Original prompt: do my homework"), "{content}");
    assert_eq!(v["arcnave"]["hook_blocked"], true);
    let body = json!({"messages": [{"role": "user", "content": "what is light?"}], "session_id": "ups2", "web": false});
    let (st, v) = s.req(M::POST, "/v1/chat/completions", "owner", Some(body)).await;
    assert_eq!(st, 200, "{v}");
    assert!(v["choices"][0]["message"]["content"].as_str().unwrap().starts_with("Answer: "), "{v}");
    let chat = s.app.chat("ups2").unwrap();
    let o = chat.orch.lock().await;
    assert!(o.ctx.messages.iter().any(|m| m["role"] == "user" && m["content"].as_str().is_some_and(|c|
        c.contains("[Harness note] UserPromptSubmit hook: Course: physics"))), "the hook's stdout went with the prompt");
}

/// P5: GET / POST /mcp (mcp.md:902, 255): a project server of the chat's folder is approved, started and its tools join
/// the open chat; a deny stops it and takes them out. A plugin's skill reaches /skills as `<plugin>:<skill>` (plugins.md:37).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn p5_mcp_endpoint_approves_project_servers() {
    let s = server_with(|s| {
        let p = Path::new(&s.paths.data_dir).join("plugins").join("p1").join("skills").join("hello");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("SKILL.md"), "---\ndescription: say hello\n---\nHello.").unwrap();
    }).await;
    use reqwest::Method as M;
    let (_, v) = s.req(M::GET, "/skills", "owner", None).await;
    assert!(v["skills"].as_array().unwrap().iter().any(|k| k["name"] == "p1:hello" && k["source"] == "plugin"), "{v}");
    let body = json!({"messages": [{"role": "user", "content": "hi"}], "session_id": "m1", "web": false});
    let (st, v) = s.req(M::POST, "/v1/chat/completions", "owner", Some(body)).await;
    assert_eq!(st, 200, "{v}");
    let (st, v) = s.req(M::GET, "/mcp?session_id=m1", "owner", None).await;
    assert_eq!((st, v["servers"].clone()), (200, json!([])), "{v}");
    let (st, _) = s.req(M::GET, "/mcp?session_id=m1", "ravi", None).await;
    assert_eq!(st, 403);
    let wd = s.app.chat("m1").unwrap().workdir.clone();
    let fake = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fake_mcp_server.py");
    std::fs::write(Path::new(&wd).join(".mcp.json"), json!({"mcpServers": {"proj": {"command": "python", "args": ["-u", fake]}}}).to_string()).unwrap();
    let (st, v) = s.req(M::POST, "/mcp", "owner", Some(json!({"session_id": "m1", "server": "proj", "decision": "maybe"}))).await;
    assert_eq!(st, 400, "{v}");
    let (st, v) = s.req(M::POST, "/mcp", "owner", Some(json!({"session_id": "m1", "server": "nope", "decision": "approve"}))).await;
    assert_eq!(st, 400, "{v}");
    let (st, v) = s.req(M::POST, "/mcp", "owner", Some(json!({"session_id": "m1", "server": "proj", "decision": "approve"}))).await;
    assert_eq!(st, 200, "{v}");
    let python = std::process::Command::new("python").arg("--version").output().is_ok_and(|o| o.status.success());
    if python {
        assert_eq!(v["status"], "connected", "{v}");
        assert!(v["tools"].as_array().unwrap().iter().any(|t| t == "mcp__proj__echo"), "{v}");
        let chat = s.app.chat("m1").unwrap();
        assert!(chat.orch.lock().await.tools.mcp_tool("mcp__proj__echo").is_some(), "the tools joined the open chat");
        let (_, v) = s.req(M::GET, "/mcp?session_id=m1", "owner", None).await;
        assert!(v["servers"].as_array().unwrap().iter().any(|r| r["name"] == "proj" && r["status"] == "connected"), "{v}");
    }
    let (st, v) = s.req(M::POST, "/mcp", "owner", Some(json!({"session_id": "m1", "server": "proj", "decision": "deny"}))).await;
    assert_eq!((st, v["status"].clone()), (200, json!("denied")), "{v}");
    let chat = s.app.chat("m1").unwrap();
    assert!(chat.orch.lock().await.tools.mcp_tools().is_empty(), "a denied server's tools leave the chat");
    assert_eq!(crate::mcp::approval(&s.app.settings, Path::new(&wd), "proj"), Some(false));
}

/// P4: rewind modes, the prompt for the input field, checkpoints with has_code_changes, /compact and its API form,
/// the context usage split (checkpointing.md:32-57; commands.md:72-74).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn p4_rewind_modes_compact_and_context() {
    let s = server().await;
    use reqwest::Method as M;
    let say = |t: &str| json!({"messages": [{"role": "user", "content": t}], "session_id": "p4", "web": false});
    for t in ["one: photosynthesis enna?", "two: inno detail ah", "three: Tamil la sollu"] {
        let (st, v) = s.req(M::POST, "/v1/chat/completions", "owner", Some(say(t))).await;
        assert_eq!(st, 200, "{v}");
    }
    let (st, v) = s.req(M::GET, "/sessions/p4/checkpoints", "owner", None).await;
    assert_eq!(st, 200, "{v}");
    let rows = v["checkpoints"].as_array().unwrap();
    assert_eq!(rows.iter().map(|r| r["prompt"].as_str().unwrap()).collect::<Vec<_>>(), vec!["one: photosynthesis enna?", "two: inno detail ah", "three: Tamil la sollu"]);
    assert!(rows.iter().all(|r| r["has_code_changes"] == false), "{v}");
    let (st, _) = s.req(M::GET, "/sessions/p4/checkpoints", "ravi", None).await;
    assert_eq!(st, 403);
    // a file appears in the workspace: every checkpoint now has code to restore
    let wsdir = s.app.chat("p4").unwrap().workdir.clone();
    std::fs::write(Path::new(&wsdir).join("made.txt"), "x").unwrap();
    let (_, v) = s.req(M::GET, "/sessions/p4/checkpoints", "owner", None).await;
    assert_eq!(v["checkpoints"][2]["has_code_changes"], true, "{v}");
    // unknown mode
    let (st, _) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 1, "mode": "everything"}))).await;
    assert_eq!(st, 400);
    // context usage
    let (st, v) = s.req(M::GET, "/sessions/p4/context", "owner", None).await;
    assert_eq!(st, 200, "{v}");
    assert!(v["tokens"]["system"].as_i64().unwrap() > 0 && v["tokens"]["tools"].as_i64().unwrap() > 0 && v["tokens"]["messages"].as_i64().unwrap() > 0, "{v}");
    // summarize up to message 3: later messages stay, input stays empty, files untouched (checkpointing.md:38, 45, 57)
    let (st, v) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 3, "mode": "summarize_upto", "instructions": "keep the Tamil words"}))).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!((v["summary"]["summarized"].as_bool(), v["prompt"].as_str()), (Some(true), Some("")), "{v}");
    assert_eq!(v["summary"]["instructions"], "keep the Tamil words");
    assert!(Path::new(&wsdir).join("made.txt").is_file());
    {
        let o = s.app.chat("p4").unwrap().orch.clone();
        let o = o.lock().await;
        let users: Vec<&str> = o.ctx.messages.iter().filter(|m| m["role"] == "user").filter_map(|m| m["content"].as_str()).collect();
        assert_eq!(users.len(), 3, "the user's messages stay verbatim");
        assert!(o.ctx.messages.iter().any(|m| m["content"].as_str().is_some_and(|c| c.starts_with("[Conversation summary"))));
    }
    // summarize from message 3: its prompt comes back for the input (checkpointing.md:43)
    let (st, v) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 3, "mode": "summarize_from"}))).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["prompt"], "three: Tamil la sollu", "{v}");
    // code only: the file made after checkpoint 2 is gone, the conversation keeps its messages
    let before = s.app.chat("p4").unwrap().orch.lock().await.ctx.messages.len();
    let (st, v) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 2, "mode": "code"}))).await;
    assert_eq!(st, 200, "{v}");
    assert!(!Path::new(&wsdir).join("made.txt").exists(), "{v}");
    assert!(v.get("conversation").is_none() && v["prompt"] == "");
    assert_eq!(s.app.chat("p4").unwrap().orch.lock().await.ctx.messages.len(), before);
    // conversation only: cut before message 2, its prompt back
    let (st, v) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 2, "mode": "conversation"}))).await;
    assert_eq!(st, 200, "{v}");
    assert!(v.get("files").is_none() && v["prompt"] == "two: inno detail ah", "{v}");
    // the next message is number 2 again
    let (st, _) = s.req(M::POST, "/v1/chat/completions", "owner", Some(say("two again"))).await;
    assert_eq!(st, 200);
    let (_, v) = s.req(M::GET, "/sessions/p4/checkpoints", "owner", None).await;
    let prompts: Vec<&str> = v["checkpoints"].as_array().unwrap().iter().map(|r| r["prompt"].as_str().unwrap()).collect();
    assert_eq!(prompts, vec!["one: photosynthesis enna?", "two again"], "{v}");
    // the older flags still work
    let (st, v) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 2, "files": false}))).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!((v["mode"].as_str(), v["prompt"].as_str()), (Some("legacy"), Some("two again")));
    let (st, v) = s.req(M::POST, "/sessions/p4/rewind", "owner", Some(json!({"user_turn": 1, "mode": "both"}))).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!((v["files"]["ok"].as_bool(), v["conversation"]["ok"].as_bool()), (Some(true), Some(true)));
    // /compact as a message and as an endpoint (commands.md:72)
    for t in ["four: chlorophyll", "five: leaves"] {
        let (st, _) = s.req(M::POST, "/v1/chat/completions", "owner", Some(say(t))).await;
        assert_eq!(st, 200);
    }
    let (st, v) = s.req(M::POST, "/v1/chat/completions", "owner", Some(say("/compact focus on chlorophyll"))).await;
    assert_eq!(st, 200, "{v}");
    let reply = v["choices"][0]["message"]["content"].as_str().unwrap();
    assert!(reply.starts_with("Conversation compacted"), "{reply}");
    assert_eq!(v["arcnave"]["compact"]["instructions"], "focus on chlorophyll");
    assert_eq!(v["arcnave"]["compact"]["trigger"], "manual");
    let (_, v) = s.req(M::GET, "/sessions/p4/checkpoints", "owner", None).await;
    assert_eq!(v["checkpoints"].as_array().unwrap().len(), 2, "/compact starts no turn: {v}");
    let (st, _) = s.req(M::POST, "/v1/chat/completions", "owner", Some(say("six: roots"))).await;
    assert_eq!(st, 200);
    let (st, v) = s.req(M::POST, "/sessions/p4/compact", "owner", Some(json!({"instructions": "roots only"}))).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!((v["summarized"].as_bool(), v["trigger"].as_str()), (Some(true), Some("manual")), "{v}");
    let (st, _) = s.req(M::POST, "/sessions/p4/compact", "ravi", Some(json!({}))).await;
    assert_eq!(st, 403);
    assert_eq!(parse_compact("/compaction"), None);
    assert_eq!(parse_compact(" /compact "), Some(None));
    assert_eq!(strip_harness_parts("[Attached] a.pdf\n\nhi there\n\n[Today's date: Monday 1 January 2026.]"), "hi there");
}

/// 2026-11-26 bench5: (1) a trajectory names the model that served each call (the Agent SDK's init and assistant
/// messages carry the model, SDK-07-03); (2) deleting a chat removes its scratch folder with its trajectory (Claude
/// Code: "Scratchpad files last as long as the session's transcript"); another chat's folder is left alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn trajectory_names_the_model_and_delete_takes_the_scratch_folder() {
    let s = server().await;
    use reqwest::Method as M;
    let sid = format!("scr{}", hex(4));
    let other = format!("scr{}", hex(4));
    let body = json!({"messages": [{"role": "user", "content": "hi"}], "session_id": sid, "web": false});
    let (st, _) = s.req(M::POST, "/v1/chat/completions", "owner", Some(body)).await;
    assert_eq!(st, 200);
    let (st, v) = s.req(M::GET, &format!("/sessions/{sid}"), "owner", None).await;
    assert_eq!(st, 200);
    let llm: Vec<&Value> = v["records"].as_array().unwrap().iter().filter(|r| r["kind"] == "llm").collect();
    assert!(!llm.is_empty() && llm.iter().all(|r| r["model"] == "m"), "{llm:?}");
    let (mine, theirs) = (crate::orchestrator::scratch_home(&sid), crate::orchestrator::scratch_home(&other));
    for d in [&mine, &theirs] {
        std::fs::create_dir_all(d.join("scratchpad")).unwrap();
        std::fs::write(d.join("scratchpad").join("note.txt"), "x").unwrap();
    }
    let (st, v) = s.req(M::DELETE, &format!("/sessions/{sid}"), "owner", None).await;
    assert_eq!((st, v["ok"].clone()), (200, json!(true)), "{v}");
    assert!(!mine.exists(), "the deleted chat's scratch folder is gone");
    assert!(theirs.join("scratchpad").join("note.txt").exists(), "another chat's scratch folder stays");
    let _ = std::fs::remove_dir_all(&theirs);
    // a chat that does not exist removes nothing
    let ghost = crate::orchestrator::scratch_home("scr-ghost-never-ran");
    std::fs::create_dir_all(&ghost).unwrap();
    let (st, _) = s.req(M::DELETE, "/sessions/scr-ghost-never-ran", "owner", None).await;
    assert_eq!(st, 404);
    assert!(ghost.exists(), "no trajectory removed, so no folder removed");
    let _ = std::fs::remove_dir_all(&ghost);
}

/// 2026-11-26 bench5 (fixes.prompt_web_sources): with Web on, the message the model gets ends its "[Web is on ...]"
/// note with the name-the-page sentence; with the switch off, or Web off, it does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn web_note_carries_the_sources_sentence_only_with_the_switch() {
    use reqwest::Method as M;
    let sentence = "name the page (its URL) next to anything you took from the web";
    let task_of = |v: &Value| v["records"].as_array().unwrap().iter().find(|r| r["kind"] == "task")
        .and_then(|r| r["text"].as_str()).unwrap_or("").to_string();
    for (on, web, want) in [(true, true, true), (true, false, false), (false, true, false)] {
        let s = server_with(|s| {
            s.fixes.prompt_web_sources = on;
            s.sandbox.network = true;
        }).await;
        let sid = format!("wn{}", hex(4));
        let body = json!({"messages": [{"role": "user", "content": "hi"}], "session_id": sid, "web": web});
        let (st, _) = s.req(M::POST, "/v1/chat/completions", "owner", Some(body)).await;
        assert_eq!(st, 200);
        let (_, v) = s.req(M::GET, &format!("/sessions/{sid}"), "owner", None).await;
        let task = task_of(&v);
        assert_eq!(task.contains(sentence), want, "switch {on}, web {web}: {task}");
        if want {
            let web_note = task.split("\n\n[Web search:").next().unwrap_or("");
            assert!(web_note.trim_end().ends_with("say which one you rely on.]"), "{task}");
        }
        // 2026-11-29: with Web on the search-when note follows the Web note (prompts::WEB_SEARCH_WHEN_NOTE)
        assert_eq!(task.contains("[Web search: when the question needs facts"), web, "web {web}: {task}");
    }
}

/// SDK-20-37: an unknown /name is named; paths, skills and /goal are not
#[test]
fn unknown_slash_command() {
    let sk = vec!["pdf".to_string()];
    assert_eq!(unknown_command("/nosuch arg", &sk).as_deref(), Some("nosuch"));
    assert_eq!(unknown_command("/pdf make one", &sk), None);
    assert_eq!(unknown_command("/work/a.txt read it", &sk), None);
    assert_eq!(unknown_command("/goal tests pass", &sk), None);
    assert_eq!(unknown_command("hello /x", &sk), None);
}

#[test]
fn strict_loopback_host_validation() {
    assert!(is_valid_loopback_host("127.0.0.1"));
    assert!(is_valid_loopback_host("127.0.0.1:47900"));
    assert!(is_valid_loopback_host("localhost"));
    assert!(is_valid_loopback_host("LOCALHOST:47900"));
    assert!(is_valid_loopback_host("[::1]"));
    assert!(is_valid_loopback_host("[::1]:47900"));
    // Spoofed/malformed Host headers (SEC-10)
    assert!(!is_valid_loopback_host(""));
    assert!(!is_valid_loopback_host("[::1]evil.com"));
    assert!(!is_valid_loopback_host("[::1].evil.com:47900"));
    assert!(!is_valid_loopback_host("localhost.evil.com"));
    assert!(!is_valid_loopback_host("127.0.0.1.evil.com:47900"));
    assert!(!is_valid_loopback_host("127.0.0.1@evil.com"));
    assert!(!is_valid_loopback_host("evil.com"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn health_probes_metrics_and_request_id() {
    let s = server().await;
    let client = reqwest::Client::new();
    let r = client.get(format!("{}/livez", s.url)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers().get("x-request-id").is_some());
    let r = client.get(format!("{}/readyz", s.url)).header("x-request-id", "trace-abc-123").send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers().get("x-request-id").and_then(|v| v.to_str().ok()), Some("trace-abc-123"));
    let r = client.get(format!("{}/metrics", s.url)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let txt = r.text().await.unwrap();
    assert!(txt.contains("arc_harness_requests_total"), "{txt}");
    assert!(txt.contains("arc_harness_active_connections"), "{txt}");
}

// ---- bug from benchmark logs: fixed 120/min rate limit 429'd local parallel eval workers
#[test]
fn rate_limit_defaults_per_user_and_env_override() {
    let cfg = crate::config::RateLimitConfig::default();
    assert_eq!(cfg.per_user_per_min, 600);
    assert_eq!(rate_limit_per_min(&cfg, None), 600);
    assert_eq!(rate_limit_per_min(&cfg, Some("50")), 50);
    assert_eq!(rate_limit_per_min(&cfg, Some("0")), 0);
    assert_eq!(rate_limit_per_min(&cfg, Some("junk")), 600);
    let off = crate::config::RateLimitConfig { per_user_per_min: 0, ..cfg };
    assert_eq!(rate_limit_per_min(&off, None), 0);
}

#[test]
fn rate_limit_exemptions_for_loopback_and_named_users() {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let lo4 = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let lo6 = Some(IpAddr::V6(Ipv6Addr::LOCALHOST));
    let mapped = Some(IpAddr::V6(Ipv4Addr::LOCALHOST.to_ipv6_mapped()));
    let remote = Some(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)));
    let mut cfg = crate::config::RateLimitConfig::default();
    assert!(!rate_limit_exempt(&cfg, "local", lo4), "loopback is limited unless configured");
    cfg.exempt_loopback = true;
    assert!(rate_limit_exempt(&cfg, "local", lo4));
    assert!(rate_limit_exempt(&cfg, "local", lo6));
    assert!(rate_limit_exempt(&cfg, "local", mapped));
    assert!(!rate_limit_exempt(&cfg, "local", remote));
    assert!(!rate_limit_exempt(&cfg, "local", None));
    cfg.exempt_users = vec!["eval-runner".into()];
    assert!(rate_limit_exempt(&cfg, "eval-runner", remote));
    assert!(!rate_limit_exempt(&cfg, "someone", remote));
}

#[test]
fn rate_limit_settings_load_from_yaml() {
    let mut s = Settings::default();
    let mut warnings = vec![];
    crate::config::load_yaml_into(&mut s, "rate_limit:\n  per_user_per_min: 42\n  exempt_loopback: true\n  exempt_users: [eval]\n", &mut warnings).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(s.rate_limit.per_user_per_min, 42);
    assert!(s.rate_limit.exempt_loopback);
    assert_eq!(s.rate_limit.exempt_users, vec!["eval".to_string()]);
}

// ---- bug from benchmark logs: no bytes on /v1/chat/completions during long reasoning/tool phases
#[tokio::test]
async fn sse_frames_send_keepalive_comment_while_idle() {
    use futures_util::StreamExt as _;
    let (tx, rx) = tokio::sync::mpsc::channel::<String>(4);
    let mut frames = Box::pin(sse_frames(rx, Some(Duration::from_millis(40))));
    tx.send("data: a\n\n".into()).await.unwrap();
    assert_eq!(frames.next().await.unwrap(), "data: a\n\n");
    // nothing sent: a keepalive comment comes instead
    assert_eq!(frames.next().await.unwrap(), SSE_KEEPALIVE);
    assert_eq!(SSE_KEEPALIVE, ": keepalive\n\n");
    tx.send("data: b\n\n".into()).await.unwrap();
    assert_eq!(frames.next().await.unwrap(), "data: b\n\n");
    drop(tx);
    assert!(frames.next().await.is_none(), "stream ends when the channel closes");
}

#[tokio::test]
async fn sse_frames_without_keepalive_only_forward() {
    use futures_util::StreamExt as _;
    let (tx, rx) = tokio::sync::mpsc::channel::<String>(4);
    let mut frames = Box::pin(sse_frames(rx, None));
    tx.send("x".into()).await.unwrap();
    drop(tx);
    assert_eq!(frames.next().await.unwrap(), "x");
    assert!(frames.next().await.is_none());
}
