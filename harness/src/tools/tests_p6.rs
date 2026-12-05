//! P6: tool fixes from the Claude rule survey (rule ids per test): path characters, special files, safe replace,
//! job output ([killed], byte cap, UTF-8 cuts), glob deadline, web_fetch host / length / failure cache / cap, image cap.
use super::*;
use crate::config::Settings;
use crate::sandbox::Sandbox;
use std::time::{Duration, Instant};

fn base(tag: &str) -> PathBuf {
    let b = std::env::temp_dir().join(format!("arc-p6t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(b.join("wd")).unwrap();
    std::fs::create_dir_all(b.join("data")).unwrap();
    b
}

fn ctx_at(b: &Path, backend: &str) -> ToolContext {
    let mut s = Settings::default();
    s.paths.data_dir = b.join("data").to_string_lossy().into_owned();
    let s = Arc::new(s);
    let wd = b.join("wd");
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some(backend), None);
    sb.ok = true;
    sb.tested = true;
    let mut ctx = ToolContext::new(s, sb, "p6sess");
    ctx.workdir = wd.display().to_string();
    ctx
}

/// CC1-21-43 / LOG-01-215 (NUL byte), W006-65 / CC1-21-39 (bidi and C0 characters)
#[tokio::test]
async fn file_tools_refuse_nul_and_hidden_characters() {
    let b = base("chars");
    let ctx = ctx_at(&b, "native");
    let reg = default_registry();
    for tool in ["read", "write", "edit", "grep"] {
        let args = match tool {
            "grep" => json!({"pattern": "x", "path": "a\u{0}.txt"}),
            "write" => json!({"path": "a\u{0}.txt", "content": "x"}),
            "edit" => json!({"path": "a\u{0}.txt", "old": "x", "new": "y"}),
            _ => json!({"path": "a\u{0}.txt"}),
        };
        let r = reg.call(tool, &ctx, args).await;
        assert_eq!(r, "[error] path contains a NUL byte; remove it and try again.", "{tool}");
    }
    let r = reg.call("write", &ctx, json!({"path": "evil\u{202e}txt.exe", "content": "x"})).await;
    assert!(r.starts_with("[error] the path evil\u{fffd}txt.exe contains hidden text-direction"), "{r}");
    assert!(!b.join("wd").join("evil\u{202e}txt.exe").exists());
    let r = reg.call("read", &ctx, json!({"path": "a\u{7}b.txt"})).await;
    assert!(r.contains("a\u{fffd}b.txt") && r.contains("control characters"), "{r}");
    assert!(path_chars_refused("notes/plain name.md").is_none());
}

/// LOG-01-D101: device names (Windows) are refused before anything is opened; a FIFO too (Unix)
#[tokio::test]
async fn read_refuses_devices_and_pipes() {
    let b = base("dev");
    let ctx = ctx_at(&b, "native");
    let reg = default_registry();
    if cfg!(windows) {
        for name in ["NUL", "con.txt", "COM1", "lpt9.log", "aux"] {
            let r = reg.call("read", &ctx, json!({"path": name})).await;
            assert!(r.contains("is a device, pipe or other special file"), "{name}: {r}");
        }
        assert!(!reserved_device_name(Path::new("COM10")) && !reserved_device_name(Path::new("console.txt")));
    }
    #[cfg(unix)]
    {
        let fifo = b.join("wd").join("pipe");
        if std::process::Command::new("mkfifo").arg(&fifo).status().is_ok_and(|s| s.success()) {
            let r = reg.call("read", &ctx, json!({"path": "pipe"})).await;
            assert!(r.contains("is a device, pipe or other special file"), "{r}");
        }
    }
    std::fs::write(b.join("wd").join("ok.txt"), "fine\n").unwrap();
    let r = reg.call("read", &ctx, json!({"path": "ok.txt"})).await;
    assert!(r.contains("fine"), "{r}");
}

/// LOG-01c-071 / LOG2E-W25-08: a write that fails part-way leaves the original whole and no temp file; normal
/// write and edit (BOM kept) are unchanged
#[tokio::test]
async fn write_and_edit_replace_through_a_temp_file() {
    let b = base("atomic");
    let wd = b.join("wd");
    let f = wd.join("keep.txt");
    std::fs::write(&f, "original text\n").unwrap();
    assert!(fs::replace_file_with(&f, b"new half", true).is_err());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "original text\n");
    let left: Vec<_> = std::fs::read_dir(&wd).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "no temp file left: {left:?}");
    fs::replace_file(&f, b"replaced\n").unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "replaced\n");

    let ctx = ctx_at(&b, "native");
    let reg = default_registry();
    std::fs::write(wd.join("bom.txt"), b"\xef\xbb\xbfalpha beta\n").unwrap();
    let r = reg.call("read", &ctx, json!({"path": "bom.txt"})).await;
    assert!(r.contains("alpha beta"), "{r}");
    let r = reg.call("edit", &ctx, json!({"path": "bom.txt", "old": "beta", "new": "gamma"})).await;
    assert!(r.starts_with("edited bom.txt"), "{r}");
    assert_eq!(std::fs::read(wd.join("bom.txt")).unwrap(), b"\xef\xbb\xbfalpha gamma\n");
    let r = reg.call("write", &ctx, json!({"path": "bom.txt", "content": "delta\n"})).await;
    assert!(r.starts_with("replaced bom.txt") && r.contains("kept the file's"), "{r}");
    assert_eq!(std::fs::read(wd.join("bom.txt")).unwrap(), b"\xef\xbb\xbfdelta\n");
    let r = reg.call("edit", &ctx, json!({"path": "bom.txt", "old": "delta", "new": "epsilon"})).await;
    assert!(r.starts_with("edited bom.txt"), "the read stamp follows the write: {r}");
    let r = reg.call("write", &ctx, json!({"path": "sub/new.txt", "content": "fresh"})).await;
    assert!(r.starts_with("created sub/new.txt"), "{r}");
    let names: Vec<String> = std::fs::read_dir(&wd).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(!names.iter().any(|n| n.contains(".arc-tmp-")), "{names:?}");
}

/// LOG-02a-066: the head / tail cut never splits a UTF-8 character; CC1-15-41: head and tail are read by seeking
#[test]
fn read_capped_cuts_on_character_boundaries() {
    let b = base("capped");
    let p = b.join("out.txt");
    let text = "தமிழ்".repeat(400); // 3-byte characters
    std::fs::write(&p, &text).unwrap();
    for limit in [100, 101, 102, 103, 999] {
        let r = shell::read_capped(&p, limit);
        assert!(!r.contains('\u{fffd}'), "limit {limit}: {r}");
        assert!(r.contains("...[truncated "), "{limit}");
    }
    std::fs::write(&p, "short").unwrap();
    assert_eq!(shell::read_capped(&p, 100), "short");
    std::fs::write(&p, "ab".repeat(10)).unwrap();
    assert_eq!(shell::read_capped(&p, 10), "ababa\n...[truncated 10 chars]...\nbabab");
}

/// LOG-02a-063: a killed job's output file ends with [killed]; CC1-13-12 / CC1-15-41 / LOG-01-105: past the output
/// cap (small here) a job is stopped with a note
#[tokio::test]
async fn jobs_end_with_killed_line_and_stop_at_the_output_cap() {
    let b = base("jobs");
    let ctx = ctx_at(&b, "native");
    let reg = default_registry();
    let r = reg.call("bash", &ctx, json!({"cmd": "echo one; sleep 30", "run_in_background": true})).await;
    assert!(r.starts_with("started background job job1"), "{r}");
    tokio::time::sleep(Duration::from_millis(800)).await;
    let k = reg.call("bash", &ctx, json!({"kill": "job1"})).await;
    assert_eq!(k, "[job job1 killed]");
    let out = ctx.jobs.lock().await.jobs["job1"].out_path.clone();
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.ends_with("\n[killed]\n"), "{text:?}");

    ctx.jobs.lock().await.out_cap = 2000;
    let r = reg.call("bash", &ctx, json!({"cmd": "for i in $(seq 1 3000); do echo line$i; done; sleep 30", "run_in_background": true})).await;
    assert!(r.starts_with("started background job job2"), "{r}");
    let t = Instant::now();
    let mut p = String::new();
    while t.elapsed() < Duration::from_secs(20) {
        p = reg.call("bash", &ctx, json!({"poll": "job2", "wait_s": 1})).await;
        if p.contains("(killed)") {
            break;
        }
    }
    assert!(p.contains("(killed)"), "{p}");
    let out = ctx.jobs.lock().await.jobs["job2"].out_path.clone();
    let text = std::fs::read_to_string(&out).unwrap();
    assert!(text.contains("[output passed the 2000 bytes limit, so the command was stopped]") && text.ends_with("\n[killed]\n"), "{}", &text[text.len().saturating_sub(200)..]);
    assert_eq!(ctx.jobs.lock().await.kill_all(), 0);
}

/// CC2-24-108: glob discovery stops at its deadline and says the list is partial
#[test]
fn glob_walk_stops_at_its_deadline() {
    let b = base("glob");
    std::fs::create_dir_all(b.join("wd").join("x").join("y")).unwrap();
    std::fs::write(b.join("wd").join("x").join("y").join("f.txt"), "1").unwrap();
    let (hits, late) = fs::path_glob(&b.join("wd"), "**/*.txt", Instant::now());
    assert!(late && hits.is_empty());
    let (hits, late) = fs::path_glob(&b.join("wd"), "**/*.txt", Instant::now() + Duration::from_secs(20));
    assert!(!late && hits.len() == 1, "{hits:?}");
}

/// MA-04-18 / W048-7 local-only suffixes; W004-37 URL length; LOG-02a-083 failure cache; TOOLS-19-16 / W038-9 cap
#[tokio::test]
async fn web_fetch_hosts_length_failure_cache_and_cap() {
    for h in ["printer.local", "db.corp.internal", "box.localdomain", "x.invalid", "A.LOCAL"] {
        let (_, e) = web::check_url(&format!("https://{h}/page"));
        assert!(e.contains("are local-only"), "{h}: {e}");
    }
    assert!(web::check_url("https://example.com/local").1.is_empty());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h2 = hits.clone();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            h2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut buf = vec![0u8; 4096];
            let _ = s.read(&mut buf).await;
            let _ = s.write_all(b"HTTP/1.1 500 X\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx").await;
            let _ = s.shutdown().await;
        }
    });
    web::host_map().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert("failcache.example".into(), format!("http://{addr}"));
    let b = base("web");
    let ctx = ctx_at(&b, "unsafe");
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web = Some(true);
    let reg = default_registry();
    let r = reg.call("web_fetch", &ctx, json!({"url": "https://failcache.example/p", "prompt": "x"})).await;
    assert_eq!(r, "[error] web_fetch: https://failcache.example/p returned HTTP 500.");
    let r = reg.call("web_fetch", &ctx, json!({"url": "https://failcache.example/p", "prompt": "x"})).await;
    assert!(r.starts_with("[error] web_fetch: https://failcache.example/p returned HTTP 500.\n[this URL failed ")
            && r.contains("not fetched again"), "{r}");
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1, "the failed page was not fetched again");
    let long = format!("https://example.com/{}", "a".repeat(2000));
    let r = reg.call("web_fetch", &ctx, json!({"url": long, "prompt": "x"})).await;
    assert!(r.contains("URLs over 2000 characters are refused"), "{r}");
    assert_eq!(ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web_fetches, 3, "failed calls count");
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web_fetches = web::FETCH_MAX_PER_SESSION;
    let r = reg.call("web_fetch", &ctx, json!({"url": "https://failcache.example/p", "prompt": "x"})).await;
    assert!(r.starts_with("[web_fetch limit] This chat has used its 200 page fetches."), "{r}");
}

/// CC1-15-86 / CC1-21-44: an image over 128 MB is refused with advice to resize, before it is read
#[tokio::test]
async fn images_over_128_mb_are_refused() {
    let b = base("img");
    let p = b.join("wd").join("huge.png");
    std::fs::File::create(&p).unwrap().set_len(docs::IMAGE_MAX_BYTES + 1).unwrap();
    let ctx = ctx_at(&b, "native");
    let r = docs::read_media(&ctx, "huge.png", &Value::Null, &Value::Null, &json!(1.0)).await.unwrap();
    assert!(r.contains("over the 128 MB limit for an image. Resize it first"), "{r}");
    let _ = std::fs::remove_file(&p);
}

/// P3 2026-11-28 CC2-24-146: sandbox.script_caps limits how often a command containing the substring runs
#[tokio::test]
async fn script_caps_limit_runs() {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let b = base("scriptcap");
    let mut s = Settings::default();
    s.paths.data_dir = b.join("data").to_string_lossy().into_owned();
    s.sandbox.script_caps.insert("deploy.sh".into(), 1);
    let s = Arc::new(s);
    let wd = b.join("wd");
    let mut sb = Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    sb.tested = true;
    let mut ctx = ToolContext::new(s, sb, "p6cap");
    ctx.workdir = wd.display().to_string();
    let reg = default_registry();
    let first = reg.call("bash", &ctx, json!({"cmd": "echo ./deploy.sh"})).await;
    assert!(!first.contains("not run"), "{first}");
    let second = reg.call("bash", &ctx, json!({"cmd": "echo ./deploy.sh again"})).await;
    assert!(second.contains("may run 1 time(s)"), "{second}");
}

/// unrun_rewrite_note: a script written whole again before it was ever run gets the run-it-now note; once bash has
/// run it (its name in the command), or for small files and non-scripts, no note.
#[tokio::test]
async fn rewriting_an_unrun_script_asks_to_run_it() {
    let b = base("unrun");
    let ctx = ctx_at(&b, "native");
    let reg = default_registry();
    let big = format!("print('x')\n{}", "# pad\n".repeat(400));
    let w = reg.call("write", &ctx, json!({"path": "build.py", "content": big})).await;
    assert!(w.starts_with("created build.py") && !w.contains("[note] This replaced"), "{w}");
    let w = reg.call("write", &ctx, json!({"path": "build.py", "content": big.clone() + "# v2\n"})).await;
    assert!(w.contains("[note] This replaced build.py") && w.contains("edit"), "{w}");
    let r = reg.call("bash", &ctx, json!({"cmd": "true build.py"})).await;
    assert!(r.contains("exit 0"), "{r}");
    let w = reg.call("write", &ctx, json!({"path": "build.py", "content": big.clone() + "# v3\n"})).await;
    assert!(!w.contains("[note] This replaced"), "after a run: {w}");
    // small scripts and non-script files are left alone
    let _ = reg.call("write", &ctx, json!({"path": "t.py", "content": "print(1)\n"})).await;
    let w = reg.call("write", &ctx, json!({"path": "t.py", "content": "print(2)\n"})).await;
    assert!(!w.contains("[note] This replaced"), "{w}");
    let _ = reg.call("write", &ctx, json!({"path": "notes.md", "content": big.clone()})).await;
    let w = reg.call("write", &ctx, json!({"path": "notes.md", "content": big + "more\n"})).await;
    assert!(!w.contains("[note] This replaced"), "{w}");
    let _ = std::fs::remove_dir_all(&b);
}
