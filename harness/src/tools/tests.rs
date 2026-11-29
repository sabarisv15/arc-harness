use super::*;
use crate::config::Settings;
use crate::events::EventBus;
use crate::sandbox::Sandbox;
use serde_json::Value;
use std::time::{Duration, UNIX_EPOCH};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_phase2b.json")).unwrap()
}

fn setup_json() -> Value {
    serde_json::from_str(include_str!("../../tools/phase2b_setup.json")).unwrap()
}

fn b64(s: &str) -> Vec<u8> {
    // small base64 decoder (standard alphabet), enough for the fixture
    let t = |c: u8| -> u32 {
        match c { b'A'..=b'Z' => (c - b'A') as u32, b'a'..=b'z' => (c - b'a' + 26) as u32, b'0'..=b'9' => (c - b'0' + 52) as u32,
                  b'+' => 62, b'/' => 63, _ => 0 }
    };
    let bytes: Vec<u8> = s.bytes().filter(|c| *c != b'=' && !c.is_ascii_whitespace()).collect();
    let mut out = vec![];
    for ch in bytes.chunks(4) {
        let n = ch.iter().enumerate().fold(0u32, |acc, (i, c)| acc | (t(*c) << (18 - 6 * i)));
        out.push((n >> 16) as u8);
        if ch.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if ch.len() > 3 {
            out.push(n as u8);
        }
    }
    out
}

struct Env {
    ctx: ToolContext,
    wd: String,
    data: String,
}

fn make_env(tag: &str, with_skills: bool) -> Env {
    make_env_with(tag, with_skills, |_| {})
}

fn make_env_with(tag: &str, with_skills: bool, tune: impl FnOnce(&mut Settings)) -> Env {
    let base = std::env::temp_dir().join(format!("arc-tools-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let wd = base.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    let setup = setup_json();
    for f in setup["files"].as_array().unwrap() {
        let p = wd.join(f["path"].as_str().unwrap());
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let data = if let Some(b) = f.get("b64") { b64(b.as_str().unwrap()) }
                   else if let Some(r) = f.get("repeat") { r.as_str().unwrap().repeat(f["times"].as_u64().unwrap() as usize).into_bytes() }
                   else { f["text"].as_str().unwrap().as_bytes().to_vec() };
        std::fs::write(&p, data).unwrap();
    }
    for f in setup["files"].as_array().unwrap() {
        let p = wd.join(f["path"].as_str().unwrap());
        let t = UNIX_EPOCH + Duration::from_secs(f["mtime"].as_u64().unwrap());
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(t).unwrap();
    }
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    tune(&mut s);
    let s = Arc::new(s);
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    sb.tested = true;
    let workdir = sb.workdir.clone();
    let mut ctx = ToolContext::new(s.clone(), sb, if with_skills { "sess2" } else { "sess1" });
    ctx.events = Some(EventBus::new(100));
    if with_skills {
        ctx.skills = Some(Arc::new(SkillRegistry::new(Path::new(r"D:\arcnave\harness\skills"))));
    }
    let data = crate::sandbox::resolve(Path::new(&s.paths.data_dir)).to_string_lossy().into_owned();
    Env { ctx, wd: workdir, data }
}

fn norm(e: &Env, s: &str) -> String {
    let mut s = s.to_string();
    for (a, b) in [(e.wd.clone(), "<WD>"), (e.wd.replace('\\', "/"), "<WD>"), (e.data.clone(), "<DATA>"), (e.data.replace('\\', "/"), "<DATA>")] {
        s = s.replace(&a, b);
    }
    s
}

#[tokio::test]
async fn transcript_matches_python() {
    let g = golden();
    let e = make_env("transcript", false);
    let reg = default_registry();
    let mut mismatches = vec![];
    for (i, c) in g["calls"].as_array().unwrap().iter().enumerate() {
        let tool = c["tool"].as_str().unwrap();
        let got = norm(&e, &reg.call(tool, &e.ctx, c["args"].clone()).await);
        let want = c["result"].as_str().unwrap().to_string();
        let args = c["args"].to_string();
        // the intended differences (BUGS.md), each checked on its own terms
        if tool == "no_such_tool" {
            assert!(got.starts_with("[error] unknown tool: no_such_tool. Available: read, write, edit, grep, glob, bash"), "{got}");
            assert!(!got.contains("check_page"), "T1: {got}");
            continue;
        }
        if tool == "read" && args.contains("kvbfederal.pdf") {
            let note = "[note] data/kvbfederal.pdf does not exist; opened data/kvbfedral.pdf (the only close name). Copy that exact path next time.\n";
            assert_eq!(got, format!("{note}{want}"), "T2");
            continue;
        }
        if tool == "edit" && args.contains('\u{fffd}') {
            assert!(want.starts_with("edited") && got.starts_with("[error] the new text for notes.txt contains U+FFFD"), "T3: {got}");
            continue;
        }
        if tool == "grep" && args.contains("(a+)+$") {
            // Python refused the pattern; Rust runs it (linear time) and finds "gamma" in crlf.txt
            assert!(want.contains("repeats a group") && got.starts_with("/work/crlf.txt"), "T4: {got}");
            continue;
        }
        if tool == "grep" && args.contains("(unclosed") {
            assert!(got.starts_with("[error] bad regex '(unclosed': ") && got.ends_with("Escape special characters such as ( ) [ ] . + with a backslash."), "{got}");
            continue;
        }
        // after T3 notes.txt keeps line 9 ("line9 of the notes"), so later results that show that file follow it
        let mut want = want.replace("/work/notes.txt-9-bad \u{fffd} text the notes", "/work/notes.txt:9:line9 of the notes")
            .replace("/work/notes.txt  (195 B)", "/work/notes.txt  (191 B)");
        if tool == "grep" && c["args"]["output_mode"] == "count" {
            want = want.replace("/work/notes.txt:7\n", "/work/notes.txt:8\n").replace("[total: 3011 ", "[total: 3012 ");
        }
        // files written within one clock tick have equal mtimes; their order is then the folder order on either side
        let same = if tool == "glob" {
            let mut a: Vec<&str> = got.lines().collect();
            let mut b: Vec<&str> = want.lines().collect();
            a.sort();
            b.sort();
            a == b
        } else { got == want };
        if !same {
            mismatches.push(format!("#{i} {tool} {args}\n--- python\n{want}\n--- rust\n{got}"));
        }
    }
    assert!(mismatches.is_empty(), "{} mismatches:\n\n{}", mismatches.len(), mismatches.join("\n\n"));
    // the files after the calls (T3: line 9 of notes.txt is not garbled in Rust)
    for (path, data) in g["after"].as_object().unwrap() {
        let mut want = b64(data.as_str().unwrap());
        if path == "notes.txt" {
            want = String::from_utf8(want).unwrap().replace("bad \u{fffd} text the notes", "line9 of the notes").into_bytes();
        }
        let got = std::fs::read(Path::new(&e.wd).join(path)).unwrap_or_default();
        assert_eq!(String::from_utf8_lossy(&got), String::from_utf8_lossy(&want), "{path}");
    }
    for (rel, text) in g["spill"].as_object().unwrap() {
        let got = std::fs::read_to_string(Path::new(&e.data).join("spill").join(rel)).unwrap();
        assert_eq!(got, text.as_str().unwrap(), "spill {rel}");
    }
}

#[test]
fn schemas_match_python() {
    let g = golden();
    let s = Settings::default();
    let reg = default_registry();
    for (name, want) in g["schemas"].as_object().unwrap() {
        assert_eq!(&reg.get(name).unwrap().schema(&s, None), want, "{name}");
    }
}

#[tokio::test]
async fn load_skill_matches_python() {
    if !Path::new(r"D:\arcnave\harness\skills").exists() {
        return;
    }
    let g = golden();
    let e = make_env("skill", true);
    let reg = default_registry();
    let name = g["load_skill"]["name"].as_str().unwrap();
    let first = norm(&e, &reg.call("load_skill", &e.ctx, json!({"name": name})).await);
    assert_eq!(first, g["load_skill"]["first"].as_str().unwrap());
    let again = norm(&e, &reg.call("load_skill", &e.ctx, json!({"name": name})).await);
    assert_eq!(again, g["load_skill"]["again"].as_str().unwrap());
    assert!(Path::new(&e.wd).join(".skills").join(name).join("SKILL.md").exists());
}

#[test]
fn helpers_match_python() {
    let g = golden();
    for c in g["pages"].as_array().unwrap() {
        match fs::parse_pages(&c["in"]) {
            Ok(v) => assert_eq!(json!(v), c["out"], "{}", c["in"]),
            Err(_) => assert!(c.get("error").is_some(), "{}", c["in"]),
        }
    }
    for c in g["views"].as_array().unwrap() {
        let got = fs::bash_view_target(c["cmd"].as_str().unwrap()).map(|(a, b)| json!([a, b])).unwrap_or(Value::Null);
        assert_eq!(got, c["out"], "{}", c["cmd"]);
    }
    for c in g["braces"].as_array().unwrap() {
        assert_eq!(json!(fs::brace_expand(c["p"].as_str().unwrap())), c["out"]);
    }
    for c in g["coerce"].as_array().unwrap() {
        let (fixed, ok) = coerce(&c["v"], &c["spec"]);
        assert_eq!(ok, c["ok"].as_bool().unwrap(), "{c}");
        if ok {
            assert_eq!(fixed, c["fixed"], "{c}");
        }
    }
}

#[tokio::test]
async fn spill_is_per_chat() {
    let e = make_env("spill", false);
    let sp = Path::new(&e.data).join("spill");
    for d in ["sess1", "sess1-subres2", "other"] {
        std::fs::create_dir_all(sp.join(d)).unwrap();
        std::fs::write(sp.join(d).join("a.txt"), "x").unwrap();
    }
    let reg = default_registry();
    assert!(reg.call("read", &e.ctx, json!({"path": "/spill/sess1/a.txt"})).await.contains("1| x"));
    assert!(reg.call("read", &e.ctx, json!({"path": "/spill/sess1-subres2/a.txt"})).await.contains("1| x"));
    let other = reg.call("read", &e.ctx, json!({"path": "/spill/other/a.txt"})).await;
    assert!(other.contains("is not one of this chat's saved outputs"), "{other}");
}

#[cfg(windows)]
#[tokio::test]
async fn bash_runs_moves_polls_and_kills() {
    if crate::sandbox::git_bash().is_empty() {
        return;
    }
    let base = std::env::temp_dir().join(format!("arc-bash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &base.join("wd").to_string_lossy(), Some("native"), None);
    sb.ok = true;
    sb.tested = true;
    std::fs::write(base.join("wd").join("a.txt"), "hello file\n").unwrap();
    let ctx = ToolContext::new(s, sb, "b1");
    let reg = default_registry();
    let r = reg.call("bash", &ctx, json!({"cmd": "echo out; echo err >&2; exit 2"})).await;
    assert!(r.starts_with("out\n[stderr]\nerr\n[exit 2 in "), "{r}");
    // `command` alias; cat counts as reading the file, so write may replace it
    let r = reg.call("bash", &ctx, json!({"command": "cat a.txt"})).await;
    assert!(r.starts_with("hello file\n[exit 0"), "{r}");
    let w = reg.call("write", &ctx, json!({"path": "a.txt", "content": "new\n"})).await;
    assert!(w.starts_with("replaced a.txt"), "{w}");
    // still running at its timeout: moved to the background, then polled and killed
    let r = reg.call("bash", &ctx, json!({"cmd": "echo started; sleep 30; echo late", "timeout_s": 2})).await;
    assert!(r.contains("was moved to the background as job job1") && r.contains("/spill/b1/jobs/job1.out"), "{r}");
    let p = reg.call("bash", &ctx, json!({"poll": "job1", "wait_s": 1})).await;
    assert!(p.contains("started") && p.contains("[job job1 running"), "{p}");
    let k = reg.call("bash", &ctx, json!({"kill": "job1"})).await;
    assert_eq!(k, "[job job1 killed]");
    tokio::time::sleep(Duration::from_millis(500)).await;
    let p = reg.call("bash", &ctx, json!({"poll": "job1", "wait_s": 1})).await;
    assert!(p.contains("(killed)"), "{p}");
    // a sleep command is stopped at its timeout (S3: within seconds)
    let t = std::time::Instant::now();
    let r = reg.call("bash", &ctx, json!({"cmd": "sleep 20", "timeout_s": 1})).await;
    assert!(r.contains("TIMEOUT") && t.elapsed() < Duration::from_secs(6), "{r} {:?}", t.elapsed());
    // background job + run-end kill_all
    let r = reg.call("bash", &ctx, json!({"cmd": "sleep 40", "run_in_background": true})).await;
    assert!(r.starts_with("started background job job2"), "{r}");
    assert_eq!(ctx.jobs.lock().await.kill_all(), 1);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(ctx.jobs.lock().await.orphans(), 0);
}

#[test]
fn every_tool_schema_matches_python() {
    // tools/gen_fixtures_schemas.py: all tools, with the browser and the picture job on (check_page, make_picture)
    let g: Value = serde_json::from_str(include_str!("../../tests/fixtures/python_golden_schemas.json")).unwrap();
    let mut s = Settings::default();
    s.browser.python = "python".into();
    s.fixes.picture_job = true;
    // 2026-11-29: the fixture pins bash's flag-on text (cd carries over, exit notes); off brings back the earlier sentences
    s.fixes.cwd_job_progress_notes = true;
    let reg = crate::subagents::registry_with_subagents();
    for (name, want) in g["schemas"].as_object().unwrap() {
        let t = reg.get(name).unwrap_or_else(|| panic!("no Rust tool {name}"));
        let mut got = t.schema(&s, None);
        // Rust-only additions (the owner: harness changes go in the Rust harness only): run_subagent.description,
        // Claude's Agent tool's 3-5 word name for the UI (SDK-32-181), 2026-11-19
        if name == "run_subagent" {
            if let Some(p) = got.pointer_mut("/function/parameters/properties").and_then(Value::as_object_mut) {
                p.remove("description");
                // 2026-11-28 CC2-02-66, CC2-02-71: per-call model (Rust-only)
                p.remove("model");
            }
        }
        if name == "make_picture" {
            // 2026-11-20 owner: picture only on request (Rust-only wording)
            if let Some(d) = got.pointer_mut("/function/description") {
                *d = Value::String(d.as_str().unwrap().replace(" in the background, only when the user asks for a picture or says the explanation was not clear (a concept doubt or a real-life example alone is no reason): ", " in the background: "));
            }
            // 2026-11-29: lang "tanglish" for Tamil typed in English letters (Rust-only; owner rule Tanglish gets Tanglish)
            if let Some(l) = got.pointer_mut("/function/parameters/properties/lang") {
                *l = serde_json::json!({"type": "string", "enum": ["ta", "en"], "description": "ta for a Tamil or Tanglish question, else en"});
            }
            // 2026-11-29: the plan names its one claim first (Rust-only wording, external.rs PIC_PLAN_DESC)
            if let Some(d) = got.pointer_mut("/function/parameters/properties/plan/description") {
                assert_eq!(d.as_str(), Some(crate::tools::external::PIC_PLAN_DESC));
                *d = Value::String(crate::tools::external::PIC_PLAN_DESC_OLD.into());
            }
        }
        if name == "run_subagent" {
            // 2026-11-20 ENG1-07-17: one subagent per independent part (Rust-only wording)
            if let Some(d) = got.pointer_mut("/function/description") {
                *d = Value::String(d.as_str().unwrap().replace(crate::subagents::DESC_PARTS_NEW, crate::subagents::DESC_PARTS_OLD));
            }
        }
        if name == "web_fetch" {
            // 2026-11-21 LOG-01-024 (Claude Code 2.1.69): files are saved under /work/downloads (Rust-only wording)
            if let Some(d) = got.pointer_mut("/function/description") {
                *d = Value::String(d.as_str().unwrap().replace(crate::tools::web::DESC_FILES, ""));
            }
        }
        assert_eq!(&got, want, "{name}");
    }
}

#[test]
fn run_subagent_is_never_deferred() {
    // 2026-11-20: deferred behind tool_search, the model never found it for a two-paper exam (chat t_af8b2fe2e4)
    assert!(!misc::DEFERRED.iter().any(|(n, _)| *n == "run_subagent"));
    assert!(!misc::match_deferred("select:run_subagent").contains(&"run_subagent"));
    assert!(misc::DEFERRED.iter().any(|(n, _)| *n == "wide_research"));
}

/// Claude Code tools reference, Bash "Output limits": a failure comes inline up to about 10,000 characters, past that as
/// a head-and-tail excerpt with no file path; exit 1 of grep and the like is a valid result.
#[tokio::test]
async fn failed_bash_output_keeps_head_and_tail() {
    let long = format!("START{}END", "x".repeat(30_000));
    let ex = super::shell::failure_excerpt(&format!("{long}
[exit 2 in 0.1s]"));
    assert!(ex.starts_with("START") && ex.ends_with("END
[exit 2 in 0.1s]"), "{}", &ex[..60]);
    assert!(ex.contains("[output cut: 30025 characters; showing the first 5000 and the last 5000, 20025 omitted."), "{ex}");
    assert_eq!(super::shell::failure_excerpt("short
[exit 1 in 0.0s]"), "short
[exit 1 in 0.0s]");
    let e = make_env_with("failout", false, |s| s.fixes.budget_context_fixes = true);
    let reg = default_registry();
    let cmd = "printf HEAD; printf 'y%.0s' $(seq 1 40000); echo TAIL; exit 3";
    let r = reg.call("bash", &e.ctx, json!({"cmd": cmd})).await;
    assert!(r.starts_with("HEAD") && r.contains("TAIL") && r.contains("[exit 3") && r.contains("[output cut: "), "{}", &r[..r.len().min(300)]);
    assert!(!r.contains("/spill/"), "a failure names no file");
    // a command that succeeded keeps the A22 preview + file path
    let ok = reg.call("bash", &e.ctx, json!({"cmd": "printf HEAD; printf 'y%.0s' $(seq 1 200000); echo TAIL"})).await; // (same output, exit 0)
    assert!(ok.contains("/spill/") && !ok.contains("TAIL"), "{}", &ok[..ok.len().min(300)]);
    // with the fixes off nothing changes
    let e0 = make_env("failout0", false);
    let r0 = reg.call("bash", &e0.ctx, json!({"cmd": cmd})).await;
    assert!(!r0.contains("[output cut: "), "{}", &r0[..r0.len().min(300)]);
}

/// Claude Code tools reference, Read "Large files" (v2.1.296): allow_large reads past the usual limits, sized to the
/// room left in the context window.
#[tokio::test]
async fn read_allow_large_is_sized_to_the_context_room() {
    let e = make_env_with("large", false, |s| s.fixes.budget_context_fixes = true);
    let big: String = (0..9000).map(|i| format!("line {i} {}
", "w".repeat(40))).collect();
    std::fs::write(Path::new(&e.wd).join("big.txt"), &big).unwrap();
    assert!(big.len() > 256 * 1024);
    let reg = default_registry();
    let no = reg.call("read", &e.ctx, json!({"path": "/work/big.txt"})).await;
    assert!(no.contains("over the 256 KB limit"), "{}", &no[..200]);
    // the window is not known yet: allow_large changes nothing
    let unk = reg.call("read", &e.ctx, json!({"path": "/work/big.txt", "allow_large": true})).await;
    assert!(unk.contains("over the 256 KB limit"), "{}", &unk[..200]);
    e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).context_room = Some(900_000);
    let all = reg.call("read", &e.ctx, json!({"path": "/work/big.txt", "allow_large": true})).await;
    assert!(all.contains("line 8999 ") && all.contains("[lines 1-9000 of 9000]") && !all.contains("output capped"), "{}", &all[all.len() - 200..]);
    let rng = reg.call("read", &e.ctx, json!({"path": "/work/big.txt", "offset": 2, "limit": 8000, "allow_large": true})).await;
    assert!(rng.contains("line 8000 ") && rng.contains("[lines 2-8001 of 9000"), "{}", &rng[rng.len() - 200..]);
    // little room left: the usual limits apply again
    e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).context_room = Some(10_000);
    let small = reg.call("read", &e.ctx, json!({"path": "/work/big.txt", "allow_large": true})).await;
    assert!(small.contains("over the 256 KB limit"), "{}", &small[..200]);
    // the parameter is offered only with the fixes on
    let has = |s: &Settings| crate::tools::default_registry().schemas(s, None, None).iter().any(|t| t["function"]["name"] == "read" && !t["function"]["parameters"]["properties"]["allow_large"].is_null());
    assert!(has(&e.ctx.settings) && !has(&Settings::default()));
}

fn claude_env(tag: &str) -> Env {
    make_env_with(tag, false, |s| {
        s.fixes.claude_tools_only = true;
        s.fixes.defer_tools = true;
    })
}

/// Claude Code "Track todos": TaskCreate gives an id, TaskUpdate moves the status, "deleted" removes the task; the list
/// is mirrored into the chat's todos (the app's Plan card).
#[tokio::test]
async fn task_tools_keep_the_list_and_mirror_it_into_todos() {
    let e = claude_env("tasks");
    let reg = default_registry();
    let r = reg.call("TaskCreate", &e.ctx, json!({"subject": "Read the statement", "activeForm": "Reading the statement"})).await;
    assert!(r.starts_with("Task #1 created: Read the statement (0/1 done)"), "{r}");
    reg.call("TaskCreate", &e.ctx, json!({"subject": "Write the summary"})).await;
    // Claude Code repairs id / task_id to taskId; a numeric id works too
    let r = reg.call("TaskUpdate", &e.ctx, json!({"task_id": 1, "status": "in_progress"})).await;
    assert!(r.starts_with("Task updated: #1 [>] Read the statement (0/2 done)."), "{r}");
    let todos = e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).todos.clone();
    assert_eq!(todos, vec![json!({"content": "Reading the statement", "status": "in_progress"}), json!({"content": "Write the summary", "status": "pending"})]);
    let r = reg.call("TaskUpdate", &e.ctx, json!({"taskId": "#1", "status": "completed"})).await;
    assert!(r.contains("#1 [x] Read the statement (1/2 done)"), "{r}");
    assert_eq!(reg.call("TaskList", &e.ctx, json!({})).await, "#1 [x] Read the statement\n#2 [ ] Write the summary");
    assert!(reg.call("TaskGet", &e.ctx, json!({"taskId": "2"})).await.contains("subject: Write the summary\nstatus: pending"));
    let r = reg.call("TaskUpdate", &e.ctx, json!({"taskId": "2", "status": "deleted"})).await;
    assert!(r.starts_with("Task #2 deleted: Write the summary (1/1 done)"), "{r}");
    assert!(reg.call("TaskUpdate", &e.ctx, json!({"taskId": "9", "status": "completed"})).await.starts_with("[error] no task with id '9'. Tasks: #1"));
    assert!(reg.call("TaskUpdate", &e.ctx, json!({"taskId": "1", "status": "done"})).await.starts_with("[error] status must be"));
    assert!(reg.call("TaskCreate", &e.ctx, json!({"subject": " "})).await.starts_with("[error] TaskCreate needs subject"));
}

/// Claude Code "NotebookEdit tool behavior": replace (clears a code cell's outputs), insert after a cell or at the
/// start, delete; by cell_id.
#[tokio::test]
async fn notebook_edit_changes_one_cell() {
    let e = claude_env("nb");
    let nb = json!({"cells": [
        {"cell_type": "markdown", "id": "aa11", "metadata": {}, "source": ["# Title\n"]},
        {"cell_type": "code", "id": "bb22", "metadata": {}, "execution_count": 3, "outputs": [{"output_type": "stream", "text": ["4\n"]}], "source": ["print(2+2)\n"]}],
        "metadata": {}, "nbformat": 4, "nbformat_minor": 5});
    let path = Path::new(&e.wd).join("a.ipynb");
    std::fs::write(&path, serde_json::to_string(&nb).unwrap()).unwrap();
    let reg = default_registry();
    let unread = reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "cell_id": "bb22", "new_source": "print(3)"})).await;
    assert!(unread.starts_with("[error] read /work/a.ipynb before changing it"), "{unread}");
    reg.call("read", &e.ctx, json!({"path": "/work/a.ipynb"})).await;
    let r = reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "cell_id": "bb22", "new_source": "x = 1\nprint(x)"})).await;
    assert!(r.starts_with("Replaced cell 1 of /work/a.ipynb. Its saved outputs were cleared"), "{r}");
    let r = reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "cell_id": "aa11", "edit_mode": "insert", "cell_type": "markdown", "new_source": "note"})).await;
    assert!(r.starts_with("Inserted a markdown cell at position 1 of /work/a.ipynb (id "), "{r}");
    let r = reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "edit_mode": "insert", "cell_type": "code", "new_source": "import os"})).await;
    assert!(r.starts_with("Inserted a code cell at position 0"), "{r}");
    assert!(reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "edit_mode": "insert", "new_source": "x"})).await.starts_with("[error] insert needs cell_type"));
    let r = reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "cell_id": "aa11", "edit_mode": "delete"})).await;
    assert!(r.starts_with("Deleted cell 1 of /work/a.ipynb (3 cells left)"), "{r}");
    assert!(reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/a.ipynb", "cell_id": "zz", "new_source": "x"})).await.starts_with("[error] no cell 'zz'"));
    let got: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let cells = got["cells"].as_array().unwrap();
    assert_eq!(cells.iter().map(|c| c["cell_type"].as_str().unwrap()).collect::<Vec<_>>(), ["code", "markdown", "code"]);
    assert_eq!(cells[0]["source"], json!(["import os"]));
    assert_eq!(cells[1]["source"], json!(["note"]));
    assert_eq!(cells[2]["source"], json!(["x = 1\n", "print(x)"]));
    assert_eq!(cells[2]["outputs"], json!([]));
    assert!(cells[2]["execution_count"].is_null());
    assert!(cells.iter().all(|c| c["id"].is_string()));
    assert!(reg.call("NotebookEdit", &e.ctx, json!({"notebook_path": "/work/notes.txt", "cell_id": "0", "new_source": "x"})).await.starts_with("[error]"));
}

/// Claude Code plan mode: no file is changed between EnterPlanMode and an approved ExitPlanMode.
#[tokio::test]
async fn plan_mode_refuses_file_changes() {
    let e = claude_env("plan");
    let reg = default_registry();
    assert!(reg.call("EnterPlanMode", &e.ctx, json!({})).await.starts_with("Plan mode is on."));
    let w = reg.call("write", &e.ctx, json!({"path": "/work/new.txt", "content": "x"})).await;
    assert!(w.starts_with("[plan mode] No file is changed in plan mode."), "{w}");
    assert!(!Path::new(&e.wd).join("new.txt").exists());
    assert!(reg.call("edit", &e.ctx, json!({"path": "/work/notes.txt", "old": "a", "new": "b"})).await.starts_with("[plan mode]"));
    // nobody to approve: the plan is not approved and plan mode stays on
    let x = reg.call("ExitPlanMode", &e.ctx, json!({"plan": "1. change x"})).await;
    assert!(x.starts_with("[denied]"), "{x}");
    assert!(e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode);
    assert!(reg.call("ExitPlanMode", &e.ctx, json!({"plan": " "})).await.starts_with("[error] ExitPlanMode needs plan"));
}

/// tool_search offers Claude Code's deferred tools with the flag on and none of the Arcnave-only ones.
#[tokio::test]
async fn tool_search_lists_the_claude_tools_with_the_flag_on() {
    let e = claude_env("search");
    let reg = default_registry();
    let r = reg.call("tool_search", &e.ctx, json!({"query": "select:Monitor,NotebookEdit,check_page"})).await;
    assert_eq!(r, "Loaded: Monitor, NotebookEdit. They are in your tool list from your next step; call them directly.");
    let r = reg.call("tool_search", &e.ctx, json!({"query": "jupyter notebook"})).await;
    assert!(r.starts_with("Loaded: NotebookEdit."), "{r}");
    let d = reg.schemas(&e.ctx.settings, None, None).into_iter().find(|t| t["function"]["name"] == "tool_search").unwrap();
    let d = d["function"]["description"].as_str().unwrap().to_string();
    assert!(d.contains("- PowerShell:") && d.contains("- ExitPlanMode:") && !d.contains("check_page") && !d.contains("make_picture"), "{d}");
    // with the flag off the new tools are not there at all
    let e0 = make_env("search0", false);
    assert!(reg.call("TaskCreate", &e0.ctx, json!({"subject": "x"})).await.starts_with("[error]"));
}

#[cfg(windows)]
#[tokio::test]
async fn monitor_and_powershell_run() {
    let e = claude_env("mon");
    let reg = default_registry();
    let r = reg.call("Monitor", &e.ctx, json!({"command": "echo first; sleep 1; echo second", "description": "two lines", "timeout_ms": 60000})).await;
    assert!(r.starts_with("Monitor job1 started."), "{r}");
    assert_eq!(e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitors.len(), 1);
    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
    let (out, rc) = e.ctx.jobs.lock().await.drain("job1").unwrap();
    assert!(out.contains("first") && out.contains("second"), "{out}");
    assert_eq!(rc, Some(0));
    let r = reg.call("Monitor", &e.ctx, json!({"command": "sleep 30"})).await;
    assert!(r.starts_with("Monitor job2 started."), "{r}");
    let r = reg.call("TaskStop", &e.ctx, json!({"task_id": "job2"})).await;
    // LOG-01-D122: the result names what it stopped
    assert!(r.starts_with("[job job2 killed] Stopped command: ") && r.contains("sleep 30"), "{r}");
    assert_eq!(e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitors.len(), 1, "the stopped watch is forgotten");
    let p = reg.call("PowerShell", &e.ctx, json!({"command": "Write-Output ('a' + 'b'); exit 0"})).await;
    assert!(p.starts_with("ab\n[exit 0 in "), "{p}");
    let f = reg.call("PowerShell", &e.ctx, json!({"command": "Write-Output oops; exit 5"})).await;
    assert!(f.contains("oops") && f.contains("[exit 5 in "), "{f}");
}

/// P4: write / edit save a path before its first change in a turn; a folder chat restores through them
/// (checkpointing.md:17, 74-76).
#[tokio::test]
async fn p4_file_tools_feed_checkpoints() {
    let e = make_env("p4ck", false);
    let reg = default_registry();
    let ws = crate::workspace::AnyWorkspace::Folder(crate::workspace::FolderWorkspace::new(&e.wd).with_checkpoints(Path::new(&e.data)));
    e.ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).checkpoints = ws.tool_store("sess1");
    let f = Path::new(&e.wd).join("p4new.txt");
    assert_eq!(ws.checkpoint_prompt("sess1", "make a file"), 1);
    let w = reg.call("write", &e.ctx, json!({"path": "/work/p4new.txt", "content": "hello"})).await;
    assert!(f.is_file(), "{w}");
    ws.end_turn("sess1");
    assert_eq!(ws.checkpoint_prompt("sess1", "change it"), 2);
    let r = reg.call("edit", &e.ctx, json!({"path": "/work/p4new.txt", "old": "hello", "new": "bye"})).await;
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "bye", "{r}");
    std::fs::write(&f, "bye and bash").unwrap(); // a later shell change to the tracked file
    ws.end_turn("sess1");
    let rows = ws.checkpoints("sess1");
    assert_eq!((rows[0]["prompt"].as_str(), rows[1]["has_code_changes"].as_bool()), (Some("make a file"), Some(true)), "{rows:?}");
    assert_eq!(ws.rewind_files("sess1", 2)["ok"], true);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "hello");
    let r = ws.rewind_files("sess1", 1);
    assert!(!f.exists() && r["deleted"].as_array().unwrap().len() == 1, "{r}");
    assert_eq!(ws.prompt_of("sess1", 2).as_deref(), Some("change it"));
}

/// P1 2026-11-28 (CC1-01-29, CC1-05-33, SDK-19-66): a file read earlier and changed on disk afterwards is reported
/// once per new content; the tool's own edit is not reported; a removed file is reported; the old read stays stale for edit.
#[tokio::test]
async fn changed_since_read_reports_outside_changes_once() {
    let e = make_env("changed", false);
    let reg = default_registry();
    std::fs::write(Path::new(&e.wd).join("a.txt"), "one\n").unwrap();
    std::fs::write(Path::new(&e.wd).join("b.txt"), "bee\n").unwrap();
    assert!(reg.call("read", &e.ctx, json!({"path": "/work/a.txt"})).await.contains("1| one"));
    assert!(reg.call("read", &e.ctx, json!({"path": "/work/b.txt"})).await.contains("1| bee"));
    let mut noted = BTreeMap::new();
    assert!(fs::changed_since_read(&e.ctx, &mut noted).await.is_empty());
    // own edit: stamp follows, nothing reported
    assert!(reg.call("edit", &e.ctx, json!({"path": "/work/b.txt", "old": "bee", "new": "bead"})).await.starts_with("edited"));
    assert!(fs::changed_since_read(&e.ctx, &mut noted).await.is_empty());
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(Path::new(&e.wd).join("a.txt"), "two\n").unwrap();
    assert_eq!(fs::changed_since_read(&e.ctx, &mut noted).await, vec!["/work/a.txt".to_string()]);
    assert!(fs::changed_since_read(&e.ctx, &mut noted).await.is_empty(), "reported once");
    let ed = reg.call("edit", &e.ctx, json!({"path": "/work/a.txt", "old": "one", "new": "x"})).await;
    assert!(ed.contains("changed since you read it"), "{ed}");
    std::fs::remove_file(Path::new(&e.wd).join("b.txt")).unwrap();
    assert_eq!(fs::changed_since_read(&e.ctx, &mut noted).await, vec!["/work/b.txt (removed)".to_string()]);
}

/// P1 2026-11-28 (SDK-32-197): with fixes.grep_totals the paging note gives the total and the limit / offset applied.
#[tokio::test]
async fn grep_paging_note_gives_totals() {
    let e = make_env_with("greptot", false, |s| s.fixes.grep_totals = true);
    for i in 0..5 {
        std::fs::write(Path::new(&e.wd).join(format!("f{i}.txt")), "needle\n").unwrap();
    }
    let r = default_registry().call("grep", &e.ctx, json!({"pattern": "needle", "path": "/work", "head_limit": 2, "offset": 1})).await;
    let all = default_registry().call("grep", &e.ctx, json!({"pattern": "needle", "path": "/work", "head_limit": 0})).await;
    assert!(r.contains("[entries 2-3 of 5 shown (head_limit=2, offset=1); more exist: continue with offset=3"), "{r}
---
{all}");
}

/// LOG-01-223: a write to an existing directory says so; CC1-26-5 / CC1-26-6: a write or edit that adds a risky
/// pattern gets a one-line reminder, once per (pattern, file) in a chat.
#[tokio::test]
async fn log_01_223_directory_write_and_cc1_26_5_security_reminder() {
    let e = claude_env("secrem");
    let reg = default_registry();
    std::fs::create_dir_all(Path::new(&e.wd).join("sub")).unwrap();
    let w = reg.call("write", &e.ctx, json!({"path": "/work/sub", "content": "x"})).await;
    assert!(w.starts_with("[error] /work/sub is a directory"), "{w}");
    let w = reg.call("write", &e.ctx, json!({"path": "/work/a.py", "content": "import os\nos.system(cmd)\nx = ast.literal_eval(s)\n"})).await;
    assert!(w.contains("\nSecurity reminder: /work/a.py now uses os.system("), "{w}");
    assert!(!w.contains("eval("), "literal_eval is not eval: {w}");
    let r = reg.call("edit", &e.ctx, json!({"path": "/work/a.py", "old": "os.system(cmd)", "new": "os.system(cmd2)\nsubprocess.run(c, shell=True)"})).await;
    assert!(r.contains("now uses shell=True") && !r.contains("os.system"), "once per pattern and file: {r}");
    let y = reg.call("write", &e.ctx, json!({"path": "/work/b.py", "content": "yaml.load(f, Loader=yaml.SafeLoader)\n"})).await;
    assert!(!y.contains("Security reminder"), "{y}");
    let g = reg.call("write", &e.ctx, json!({"path": "/work/.github/workflows/ci.yml", "content": "on: push\n"})).await;
    assert!(g.contains("now uses .github/workflows/"), "{g}");
    assert!(crate::tools::fs::risky_hits("x.js", "el.innerHTML = s").contains(&".innerHTML ="));
    assert!(crate::tools::fs::risky_hits("x.js", "if (el.innerHTML == s) {}").is_empty());
}

/// W005-29: tool_search names an MCP tool that is already in the tool list instead of "no match".
#[tokio::test]
async fn w005_29_tool_search_already_loaded() {
    let e = claude_env("tsload");
    let reg = default_registry();
    let r = reg.call("tool_search", &e.ctx, json!({"query": "select:nothing_like_this"})).await;
    assert!(r.starts_with("[no deferred tool matches"), "{r}");
}

// ------------------------------------------------------------------ fixes.cwd_job_progress_notes (2026-11-29)
// Claude Code desktop harness, 2026-11-29 audit: cd carries over in the main chat, inside the folder only.

#[test]
fn cwd_marker_is_taken_out_and_read() {
    let mark = "\u{1e}arc-cwd\u{1f}/work\u{1f}/work/sub\n";
    let (clean, dirs) = shell::take_cwd_marker(&format!("warn\n\n{mark}"));
    assert_eq!(clean, "warn\n");
    assert_eq!(dirs, Some(("/work".into(), "/work/sub".into())));
    let (clean, dirs) = shell::take_cwd_marker(&format!("\n{mark}"));
    assert_eq!((clean.as_str(), dirs.is_some()), ("", true));
    assert_eq!(shell::take_cwd_marker("plain").1, None);
    assert_eq!(shell::strip_cwd_markers(&format!("a\n\n{mark}b\n\n{mark}")), "a\nb\n");
    assert_eq!(shell::rel_inside("/work", "/work"), Some(String::new()));
    assert_eq!(shell::rel_inside("/work", "/work/a/b"), Some("a/b".into()));
    assert_eq!(shell::rel_inside("/work", "/workshop"), None);
    assert_eq!(shell::rel_inside("/work", "/"), None);
    assert_eq!(shell::rel_inside("/d/arcnave", "/d/arcnave/x/"), Some("x".into()));
    // the wrapper does not change which shell a native command goes to (WSL or Git Bash)
    for c in ["python x.py", "powershell -c dir", "cmd.exe /c dir", "ls | grep a && echo 'q\"x'", "cat <<'E'\nhi\nE"] {
        let w = shell::cwd_wrap(c, Some("sub dir"), true);
        assert_eq!(crate::sandbox::runs_isolated_words(&w), crate::sandbox::runs_isolated_words(c), "{c}");
    }
}

#[test]
fn job_tail_lines_are_the_last_ones() {
    let d = std::env::temp_dir().join(format!("arc-tail-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("j.out");
    let body: String = (1..=30).map(|i| format!("line {i}\n")).collect();
    std::fs::write(&p, format!("{body}\n\u{1e}arc-cwd\u{1f}/w\u{1f}/w\n")).unwrap();
    let t = shell::tail_lines(&p, 20);
    assert!(t.starts_with("line 11\n") && t.ends_with("line 30"), "{t}");
    assert!(!t.contains('\u{1e}'));
}

#[test]
fn bash_description_follows_the_flag() {
    let tool = shell::tools().remove(0);
    let mut s = Settings::default();
    let off = tool.schema(&s, None)["function"]["description"].as_str().unwrap().to_string();
    assert!(off.contains("cd and export do not carry over") && !off.contains("you get a note between your steps"), "{off}");
    s.fixes.cwd_job_progress_notes = true;
    let on = tool.schema(&s, None)["function"]["description"].as_str().unwrap().to_string();
    assert!(on.contains("the next call starts") || on.contains("last successful command ended after a cd"), "{on}");
    assert!(on.contains("do not poll it in a loop") && on.contains("bash(poll='<job id>') shows its new output before then"), "{on}");
    s.sandbox.backend = "native".into();
    let nat = tool.schema(&s, None)["function"]["description"].as_str().unwrap().to_string();
    assert!(nat.contains("Each call starts a new shell in the user's folder (bash has no /work;")
            && nat.contains("while that is inside the folder") && !nat.contains("inside /work"), "{nat}");
    s.fixes.cwd_job_progress_notes = false;
    let nat_off = tool.schema(&s, None)["function"]["description"].as_str().unwrap().to_string();
    assert!(nat_off.contains("Each call starts a new shell in the user's folder (bash has no /work; use paths relative to the folder, or the scratch folder's Git Bash path): cd and export"), "{nat_off}");
}

#[tokio::test]
async fn bash_cwd_carries_over_in_the_main_chat() {
    let e = make_env_with("cwdcarry", false, |s| s.fixes.cwd_job_progress_notes = true);
    let reg = default_registry();
    let call = |c: &'static str| reg.call("bash", &e.ctx, json!({"cmd": c}));
    let root = call("pwd").await;
    let root = root.lines().next().unwrap().to_string();
    let r = call("mkdir -p sub/deep && cd sub").await;
    assert!(r.starts_with("[exit 0") && !r.contains('\u{1e}') && !r.contains("[stderr]"), "{r:?}");
    assert!(call("pwd").await.starts_with(&format!("{root}/sub\n")));
    call("cd deep && export FOO=1").await;
    let r = call("pwd; echo \"foo=$FOO\"").await;
    assert!(r.starts_with(&format!("{root}/sub/deep\nfoo=\n")), "variables do not carry over: {r}");
    // a background job starts there too
    let bg = reg.call("bash", &e.ctx, json!({"cmd": "pwd", "run_in_background": true})).await;
    assert!(bg.starts_with("started background job job1"), "{bg}");
    let p = reg.call("bash", &e.ctx, json!({"poll": "job1", "wait_s": 5})).await;
    assert!(p.contains(&format!("{root}/sub/deep")), "{p}");
    // ends outside the folder: back to the root, and the result says so
    let r = call("cd ../../..").await;
    assert!(r.contains("[cwd reset: this command ended outside the folder"), "{r}");
    assert!(call("pwd").await.starts_with(&format!("{root}\n")));
    // a failure sends the next call back to the root
    let r = call("cd sub && false").await;
    assert!(r.contains("[cwd reset: this command failed"), "{r}");
    assert!(call("pwd").await.starts_with(&format!("{root}\n")));
    // a successful cd that later disappears: the next command runs in the root with a note
    call("cd sub/deep").await;
    std::fs::remove_dir_all(Path::new(&e.wd).join("sub")).unwrap();
    let r = call("pwd").await;
    assert!(r.starts_with(&format!("{root}\n")) && r.contains("is not there any more"), "{r}");
    // a subagent (depth 1) keeps starting in the root
    std::fs::create_dir_all(Path::new(&e.wd).join("sub")).unwrap();
    e.ctx.state.lock().unwrap().depth = 1;
    call("cd sub").await;
    assert!(call("pwd").await.starts_with(&format!("{root}\n")));
}

#[tokio::test]
async fn bash_cwd_does_not_carry_with_the_flag_off() {
    let e = make_env("cwdoff", false);
    let reg = default_registry();
    let root = reg.call("bash", &e.ctx, json!({"cmd": "mkdir -p sub; pwd"})).await;
    reg.call("bash", &e.ctx, json!({"cmd": "cd sub"})).await;
    let r = reg.call("bash", &e.ctx, json!({"cmd": "pwd"})).await;
    assert_eq!(r.lines().next(), root.lines().next());
    assert!(e.ctx.jobs.lock().await.cwd.is_none());
}

/// The desktop's backend: Git Bash in the user's folder.
#[cfg(windows)]
#[tokio::test]
async fn bash_cwd_carries_over_in_git_bash() {
    if crate::sandbox::git_bash().is_empty() {
        return;
    }
    let base = std::env::temp_dir().join(format!("arc-cwdnat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").to_string_lossy().into_owned();
    s.fixes.cwd_job_progress_notes = true;
    let s = Arc::new(s);
    let mut sb = Sandbox::new(s.clone(), &base.join("wd").to_string_lossy(), Some("native"), None);
    sb.ok = true;
    sb.tested = true;
    let ctx = ToolContext::new(s, sb, "n1");
    let reg = default_registry();
    let root = reg.call("bash", &ctx, json!({"cmd": "pwd"})).await.lines().next().unwrap().to_string();
    let r = reg.call("bash", &ctx, json!({"cmd": "mkdir -p 'my sub' && cd 'my sub'"})).await;
    assert!(r.starts_with("[exit 0") && !r.contains('\u{1e}'), "{r:?}");
    let r = reg.call("bash", &ctx, json!({"cmd": "pwd"})).await;
    assert!(r.starts_with(&format!("{root}/my sub\n")), "{r}");
    let r = reg.call("bash", &ctx, json!({"cmd": "cd /"})).await;
    assert!(r.contains("ended outside the folder"), "{r}");
    assert!(reg.call("bash", &ctx, json!({"cmd": "pwd"})).await.starts_with(&format!("{root}\n")));
}

// ------------------------------------------------------------------ fixes.background_wake (2026-11-29)

/// The flag-on wording: bash says main-chat jobs outlive the turn and wake it, run_subagent offers run_in_background
/// with the "never state the result before the note" rule. Flag off keeps the fixture's schemas (test above).
#[test]
fn background_wake_schemas() {
    let mut s = Settings::default();
    s.fixes.cwd_job_progress_notes = true;
    s.fixes.background_wake = true;
    let reg = crate::subagents::registry_with_subagents();
    let bash = reg.get("bash").unwrap().schema(&s, None);
    let d = bash.pointer("/function/description").and_then(Value::as_str).unwrap();
    assert!(d.contains("a job keeps running after your turn ends (at most 2 hours") && !d.contains("Jobs are stopped when this task ends."), "{d}");
    let sub = reg.get("run_subagent").unwrap().schema(&s, None);
    let d = sub.pointer("/function/description").and_then(Value::as_str).unwrap();
    assert!(d.ends_with(crate::subagents::BG_DESC), "{d}");
    assert!(!d.to_lowercase().contains("claude"), "no vendor names");
    let p = sub.pointer("/function/parameters/properties/run_in_background").unwrap();
    assert_eq!(p["type"], "boolean");
    assert_eq!(p["default"], false);
    s.fixes.background_wake = false;
    let sub = reg.get("run_subagent").unwrap().schema(&s, None);
    assert!(sub.pointer("/function/parameters/properties/run_in_background").is_none());
}

/// A job past its lifetime is stopped with a line saying why; kill_all_silent marks every job's end as seen.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn background_wake_lifetime_and_silent_stop() {
    let e = make_env_with("bwlife", false, |s| s.fixes.background_wake = true);
    let (reg, ctx) = (default_registry(), &e.ctx);
    let r = reg.call("bash", ctx, json!({"cmd": "sleep 30", "run_in_background": true})).await;
    assert!(r.starts_with("started background job job1"), "{r}");
    {
        let mut j = ctx.jobs.lock().await;
        j.max_life_s = 0.5;
    }
    tokio::time::sleep(Duration::from_millis(800)).await;
    let stopped = ctx.jobs.lock().await.enforce_cap();
    assert_eq!(stopped, vec!["job1".to_string()]);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let ended = ctx.jobs.lock().await.ended_info(&ctx.settings);
    assert!(ended[0].killed && !ended[0].exit_seen);
    let out = std::fs::read_to_string(&ended[0].out_path).unwrap();
    assert!(out.contains("[stopped: background jobs run for at most"), "{out}");
    let r = reg.call("bash", ctx, json!({"cmd": "sleep 30", "run_in_background": true})).await;
    assert!(r.starts_with("started background job job2"), "{r}");
    let mut j = ctx.jobs.lock().await;
    j.max_life_s = 0.0;
    assert_eq!(j.kill_all_silent(), 1);
    drop(j);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut j = ctx.jobs.lock().await;
    assert_eq!(j.orphans(), 0);
    assert!(j.ended_info(&ctx.settings).iter().all(|e| e.exit_seen), "a silent stop reports nothing later");
}
