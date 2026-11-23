use super::*;
use serde_json::{json, Value};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_phase2.json")).unwrap()
}

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("arc-sbx-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    resolve(&d)
}

fn settings(data: &Path) -> Arc<Settings> {
    let mut s = Settings::default();
    s.paths.data_dir = data.to_string_lossy().into_owned();
    Arc::new(s)
}

#[test]
fn path_helpers_match_python() {
    let g = golden();
    for c in g["to_bash"].as_array().unwrap() {
        assert_eq!(to_bash(c["p"].as_str().unwrap()), c["expected"].as_str().unwrap());
    }
    for c in g["from_bash"].as_array().unwrap() {
        assert_eq!(from_bash_os(c["p"].as_str().unwrap(), true), c["expected"].as_str().unwrap(), "{}", c["p"]);
    }
    for c in g["truncate"].as_array().unwrap() {
        let (s, t) = truncate(c["s"].as_str().unwrap(), c["limit"].as_u64().unwrap() as usize);
        assert_eq!(json!([s, t]), c["expected"]);
    }
}

#[test]
fn runs_isolated_and_libreoffice_match_python() {
    let g = golden();
    for c in g["runs_isolated"].as_array().unwrap() {
        assert_eq!(runs_isolated_words(c["cmd"].as_str().unwrap()), c["expected"].as_bool().unwrap(), "{:?}", c["cmd"]);
    }
    for c in g["libreoffice"].as_array().unwrap() {
        assert_eq!(Sandbox::runs_libreoffice(c["cmd"].as_str().unwrap()), c["expected"].as_bool().unwrap(), "{:?}", c["cmd"]);
    }
}

#[test]
fn sh_quote_like_shlex() {
    assert_eq!(sh_quote("abc/d.e"), "abc/d.e");
    assert_eq!(sh_quote(""), "''");
    assert_eq!(sh_quote("it's"), "'it'\"'\"'s'");
    assert_eq!(sh_quote("/d/a b"), "'/d/a b'");
}

#[test]
fn work_paths_stay_inside() {
    let d = tmpdir("paths");
    let s = settings(&d.join("data"));
    let mut sb = Sandbox::new(s.clone(), &d.join("wd").to_string_lossy(), Some("unsafe"), None);
    sb.ok = true;
    assert_eq!(sb.host_path("/work/a/b.txt").unwrap(), resolve(&d.join("wd").join("a").join("b.txt")));
    assert!(sb.host_path("/work/../wd2/x").is_err()); // a sibling sharing the prefix
    assert!(sb.host_path("/etc/passwd").is_err());
    assert!(sb.host_path("/spill/s1/001-bash.txt").unwrap().starts_with(resolve(&d.join("data").join("spill"))));
    assert!(sb.host_path("/spill/../x").is_err());
}

#[cfg(windows)]
#[test]
fn native_paths() {
    let d = tmpdir("native");
    let s = settings(&d.join("data"));
    let wd = d.join("My Folder");
    let mut sb = Sandbox::new(s, &wd.to_string_lossy(), Some("native"), None);
    sb.scratch = Some(d.join("scratch"));
    std::fs::create_dir_all(d.join("scratch")).unwrap();
    let real = resolve(&wd.join("notes.txt"));
    assert_eq!(sb.host_path("/work/notes.txt").unwrap(), real);
    assert_eq!(sb.host_path("notes.txt").unwrap(), real);
    assert_eq!(sb.host_path(&real.to_string_lossy()).unwrap(), real);
    assert_eq!(sb.host_path(&to_bash(&real.to_string_lossy())).unwrap(), real); // /c/.../notes.txt
    // S2: another case of the same folder is the same folder on Windows
    assert!(sb.host_path(&real.to_string_lossy().to_uppercase()).is_ok());
    assert!(sb.host_path(r"C:\Windows\win.ini").is_err());
    assert!(sb.host_path("/work/../outside.txt").is_err());
    assert!(sb.host_path("/work/scratchpad/n.md").unwrap().starts_with(resolve(&d.join("scratch"))));
    assert!(sb.host_path("/work/rows/p1.txt").unwrap().starts_with(resolve(&d.join("scratch"))));
    assert!(sb.host_path("/work/.skills/pdf/SKILL.md").unwrap().starts_with(resolve(&sb.skills_root())));
}

#[test]
fn prepare_refuses_after_a_failed_test_and_bwrap_shape() {
    let d = tmpdir("prep");
    let s = settings(&d.join("data"));
    let mut sb = Sandbox::new(s.clone(), &d.join("wd").to_string_lossy(), Some("bwrap"), Some(false));
    sb.ok = false;
    sb.tested = true;
    sb.reason = "bwrap not installed ... ok".into(); // S1: a reason ending in "ok" no longer lets commands through
    assert!(sb.prepare("ls", &[]).is_err());
    sb.ok = true;
    let p = sb.prepare("ls", &[]).unwrap();
    assert!(p.argv.contains(&"--unshare-net".to_string()) && p.argv.contains(&"--clearenv".to_string()));
    assert_eq!(&p.argv[p.argv.len() - 3..], &["/bin/sh".to_string(), "-lc".into(), "ls".into()]);
    sb.network = true; // web_domains ["*"]: the proxy is needed and not ported
    assert!(sb.prepare("ls", &[]).unwrap_err().0.contains("proxy"));
}

#[test]
fn wsl_prepare_writes_command_and_settings() {
    let d = tmpdir("wsl");
    let s = settings(&d.join("data"));
    let mut sb = Sandbox::new(s, &d.join("wd").to_string_lossy(), Some("native"), Some(true));
    sb.web_hosts.lock().unwrap().insert("example.org".into());
    let p = sb.wsl_prepare("echo hi 'x'", &[("FOO".into(), "a b".into()), ("BAD-NAME".into(), "x".into())], None).unwrap();
    let dir = p.cleanup.clone().unwrap();
    let script = std::fs::read_to_string(dir.join("cmd.sh")).unwrap();
    assert!(script.contains("export FOO='a b'\n") && !script.contains("BAD-NAME"));
    assert!(script.ends_with("echo hi 'x'\n"));
    let conf: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    let doms = conf["network"]["allowedDomains"].as_array().unwrap();
    assert!(doms.contains(&json!("pypi.org")) && doms.contains(&json!("example.org")));
    assert_eq!(conf["filesystem"]["denyRead"], json!(["/mnt", "/home", "/root"]));
    if cfg!(windows) {
        assert_eq!(p.argv[0], "wsl.exe");
        assert!(p.argv.iter().any(|a| a == "/usr/local/bin/srt"));
        assert!(p.argv.last().unwrap().ends_with("/cmd.sh"));
    }
    // Web off: no domains; LibreOffice: only the Unix-socket filter is lifted
    sb.network = false;
    let p2 = sb.wsl_prepare("soffice --headless x.docx", &[], None).unwrap();
    let conf2: Value = serde_json::from_str(&std::fs::read_to_string(p2.cleanup.unwrap().join("settings.json")).unwrap()).unwrap();
    assert_eq!(conf2["network"]["allowedDomains"], json!([]));
    assert_eq!(conf2["network"]["allowAllUnixSockets"], json!(true));
    // the switch is off by default: /tmp is not writable and nothing runs before srt
    assert!(!conf["filesystem"]["allowWrite"].as_array().unwrap().contains(&json!("/tmp")));
    assert!(!dir.join("tmpwrap.sh").exists() && !p.argv.iter().any(|a| a.ends_with("/tmpwrap.sh")));
}

/// Chat t_befcdb109e (2026-11-17): `cat > /tmp/fed.py` failed in the WSL sandbox ("Read-only file system"). With
/// sandbox.wsl_private_tmp the command gets the chat's own /tmp: a wrapper mounts it before srt, and srt lets /tmp
/// be written.
#[test]
fn wsl_private_tmp_mounts_the_chats_own_tmp_before_srt() {
    let d = tmpdir("wsltmp");
    let mut s = (*settings(&d.join("data"))).clone();
    s.sandbox.wsl_private_tmp = true;
    let mut sb = Sandbox::new(Arc::new(s), &d.join("wd").to_string_lossy(), Some("native"), Some(false));
    // no scratch folder: a throwaway /tmp for this one command
    let p = sb.wsl_prepare("echo hi", &[], None).unwrap();
    let dir = p.cleanup.clone().unwrap();
    let conf: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
    assert!(conf["filesystem"]["allowWrite"].as_array().unwrap().contains(&json!("/tmp")));
    assert_eq!(conf["filesystem"]["denyRead"], json!(["/mnt", "/home", "/root"]));
    let wrap = std::fs::read_to_string(dir.join("tmpwrap.sh")).unwrap();
    assert!(wrap.starts_with("#!/bin/sh\n") && !wrap.contains('\r'));
    assert!(wrap.contains("exec /usr/bin/bwrap --dev-bind / / --bind \"$d\" /tmp -- \"$@\"\n"));
    let pos = |needle: &str| p.argv.iter().position(|a| a == needle || a.ends_with(needle)).unwrap_or(usize::MAX);
    let (sh, wr, srt) = (pos("/bin/sh"), pos("/tmpwrap.sh"), pos("/usr/local/bin/srt"));
    assert!(sh < wr && wr + 2 == srt, "{:?}", p.argv);
    assert_eq!(p.argv[wr + 1], "-");
    assert!(wrap.contains("if [ \"$k\" = \"-\" ]; then exec /usr/bin/bwrap --dev-bind / / --tmpfs /tmp -- \"$@\"; fi\n"));
    assert!(p.argv.last().unwrap().ends_with("/cmd.sh"));
    // a chat with a scratch folder: every command of the chat names the same folder
    sb.scratch = Some(d.join("arcnave").join("t_abc123-g0").join("scratchpad"));
    std::fs::create_dir_all(sb.scratch.as_ref().unwrap()).unwrap();
    for _ in 0..2 {
        let p = sb.wsl_prepare("echo hi", &[], None).unwrap();
        assert_eq!(p.argv[pos("/tmpwrap.sh") + 1], "t_abc123-g0");
    }
    // a name that is not plain letters, digits, _ and - is never passed to the shell
    sb.scratch = Some(d.join("arcnave").join("a b;rm").join("scratchpad"));
    std::fs::create_dir_all(sb.scratch.as_ref().unwrap()).unwrap();
    let p = sb.wsl_prepare("echo hi", &[], None).unwrap();
    assert_eq!(p.argv[pos("/tmpwrap.sh") + 1], "-");
}

#[cfg(windows)]
#[tokio::test]
async fn native_runs_git_bash_and_kills_the_tree_at_the_timeout() {
    if git_bash().is_empty() {
        return; // no Git for Windows on this machine
    }
    let d = tmpdir("run");
    let s = settings(&d.join("data"));
    let mut sb = Sandbox::new(s, &d.join("wd").to_string_lossy(), Some("native"), None);
    sb.ok = true;
    let r = sb.run("echo தமிழ் && pwd && echo err >&2; exit 3", Some(30), &[]).await.unwrap();
    assert_eq!(r.exit_code, 3);
    assert!(r.stdout.contains("தமிழ்"), "{r:?}");
    assert!(r.stdout.contains("/wd"), "{r:?}");
    assert_eq!(r.stderr.trim(), "err");
    // S3: the Python harness took 30.5 s for both (taskkill /T missed Git Bash's children)
    for cmd in ["sleep 30; echo never", "sleep 30 & sleep 30; echo never"] {
        let t = Instant::now();
        let r = sb.run(cmd, Some(2), &[]).await.unwrap();
        assert!(r.timed_out && r.exit_code == 124 && r.stderr.contains("[timeout after 2s]"), "{r:?}");
        assert!(t.elapsed() < Duration::from_secs(6), "{cmd}: took {:?}", t.elapsed());
        assert!(!r.stdout.contains("never"));
    }
    // the harness's own variables do not reach the command
    std::env::set_var("ARCNAVE_SECRET_TEST", "x");
    let r = sb.run("echo \"[${ARCNAVE_SECRET_TEST:-unset}]\"", Some(30), &[]).await.unwrap();
    assert!(r.stdout.contains("[unset]"), "{r:?}");
}

#[tokio::test]
async fn unsafe_backend_needs_the_flag() {
    let d = tmpdir("unsafe");
    let mut sb = Sandbox::new(settings(&d.join("data")), &d.join("wd").to_string_lossy(), Some("unsafe"), None);
    std::env::remove_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX");
    assert!(!sb.self_test().await);
    assert!(sb.reason.contains("ARCNAVE_ALLOW_UNSAFE_SANDBOX"));
}
