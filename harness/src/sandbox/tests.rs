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

/// P1: settings and permission rules merged into the srt settings (sandboxing.md:686-700, 407; permissions.md:568-575).
#[test]
fn p1_srt_extra_merges_settings_and_rules() {
    let mut s = Settings::default();
    s.sandbox.filesystem.allow_write = vec!["~/.kube".into(), "/tmp/build/**".into(), "./src/*".into()];
    s.sandbox.filesystem.deny_read = vec!["~/.aws".into(), r"C:\secrets".into()];
    s.sandbox.denied_domains = vec!["evil.com".into()];
    s.sandbox.credentials.files = vec![crate::config::CredentialEntry { path: "~/.ssh/".into(), ..Default::default() }];
    s.sandbox.credentials.env_vars = vec![crate::config::CredentialEntry { name: "GITHUB_TOKEN".into(), ..Default::default() },
                                          crate::config::CredentialEntry { name: "NPM_TOKEN".into(), mode: "mask".into(), ..Default::default() }];
    s.permissions.allow = vec!["Edit(/out/**)".into(), "WebFetch(domain:docs.rs)".into()];
    s.permissions.deny = vec!["Read(.env)".into(), "Edit(./locked)".into(), "WebFetch(domain:*.bad.io)".into(), "Read(!x)".into()];
    s.permissions.additional_directories = vec![r"E:\extra".into()];
    s.permissions.config_dir = r"D:\cfg".into();
    let x = srt_extra(&s, r"D:\proj", r"C:\Users\me", true);
    assert_eq!(x.allow_write, vec!["/mnt/c/Users/me/.kube", "/tmp/build", "/mnt/e/extra", "/mnt/d/cfg/out"]);
    assert_eq!(x.deny_read, vec!["/mnt/c/Users/me/.aws", "/mnt/c/secrets", "/mnt/c/Users/me/.ssh", "/mnt/d/proj/**/.env"]);
    assert_eq!(x.deny_write, vec!["/mnt/d/proj/locked"]);
    assert_eq!(x.allow_read, vec!["/mnt/e/extra"]);
    assert_eq!(x.allowed_domains, vec!["docs.rs"]);
    assert_eq!(x.denied_domains, vec!["evil.com", "*.bad.io"]);
    assert_eq!(x.unset_env, vec!["GITHUB_TOKEN", "NPM_TOKEN"]); // CC2-17-81: mask enforced as deny
    // Web off: allow rules add no host (offline rule); denials stay
    let x = srt_extra(&s, r"D:\proj", r"C:\Users\me", false);
    assert!(x.allowed_domains.is_empty() && x.denied_domains.len() == 2);
    // defaults add nothing (today's srt settings unchanged)
    assert_eq!(srt_extra(&Settings::default(), r"D:\proj", r"C:\Users\me", true), SrtExtra::default());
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
    let ai = p.argv.windows(3).any(|w| w[0] == "--setenv" && w[1] == "AI_AGENT" && w[2] == "arcnave");
    assert!(ai, "W017-49: {:?}", p.argv);
    assert_eq!(&p.argv[p.argv.len() - 3..], &["/bin/sh".to_string(), "-lc".into(), "ls".into()]);
    sb.network = true; // web_domains ["*"]: the proxy is needed and not ported
    assert!(sb.prepare("ls", &[]).unwrap_err().0.contains("proxy"));
}

#[cfg(windows)]
#[test]
fn wsl_prepare_writes_command_and_settings() {
    let d = tmpdir("wsl");
    let s = settings(&d.join("data"));
    let mut sb = Sandbox::new(s, &d.join("wd").to_string_lossy(), Some("native"), Some(true));
    sb.web_hosts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert("example.org".into());
    let p = sb.wsl_prepare("echo hi 'x'", &[("FOO".into(), "a b".into()), ("BAD-NAME".into(), "x".into())], None).unwrap();
    let dir = p.cleanup.clone().unwrap();
    let script = std::fs::read_to_string(dir.join("cmd.sh")).unwrap();
    assert!(script.contains("export FOO='a b'\n") && !script.contains("BAD-NAME"));
    assert!(script.contains("export AI_AGENT=arcnave\n"), "{script}"); // W017-49
    assert!(p.argv.contains(&"--nproc=4096".to_string()), "{:?}", p.argv); // SDK-29-26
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

/// sandbox.auto_allow_deletes applies only to the harness's own git workspaces, never to a folder the user opened.
#[test]
fn in_workspaces_is_true_only_under_the_workspaces_folder() {
    let d = tmpdir("inws");
    let mut s = (*settings(&d.join("data"))).clone();
    let base = d.join("data").join("workspaces");
    std::fs::create_dir_all(base.join("owner").join("t_1")).unwrap();
    std::fs::create_dir_all(d.join("myfolder")).unwrap();
    s.paths.workspaces_dir = base.to_string_lossy().into_owned();
    let s = Arc::new(s);
    let ws = Sandbox::new(s.clone(), &base.join("owner").join("t_1").to_string_lossy(), Some("native"), Some(false));
    assert!(ws.in_workspaces());
    let own = Sandbox::new(s.clone(), &d.join("myfolder").to_string_lossy(), Some("native"), Some(false));
    assert!(!own.in_workspaces());
    let side = Sandbox::new(s, &format!("{}2", base.to_string_lossy()), Some("native"), Some(false));
    assert!(!side.in_workspaces());
}

/// Chat t_befcdb109e (2026-11-17): `cat > /tmp/fed.py` failed in the WSL sandbox ("Read-only file system"). With
/// sandbox.wsl_private_tmp the command gets the chat's own /tmp: a wrapper mounts it before srt, and srt lets /tmp
/// be written.
#[cfg(windows)]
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
    let script = std::fs::read_to_string(dir.join("cmd.sh")).unwrap();
    assert!(script.contains("export HOME=/tmp\n") && script.contains("export TMPDIR=/tmp\n"), "{script}");
    assert!(!dir.join("tmp").exists());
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
    // the environment is not changed here: other tests running alongside need the flag (see unsafe_flag_ok)
    assert!(!unsafe_flag_ok(None) && !unsafe_flag_ok(Some("0")) && !unsafe_flag_ok(Some("true")) && unsafe_flag_ok(Some("1")));
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let mut sb = Sandbox::new(settings(&d.join("data")), &d.join("wd").to_string_lossy(), Some("unsafe"), None);
    assert!(sb.self_test().await, "with the flag the unsafe backend passes");
}

/// Fix SA-P1: Claude Code's protected paths in the work folder are held when present; a config/ folder is not.
#[test]
fn protected_paths_follow_claude_code() {
    let d = tmpdir("prot");
    let wd = d.join("wd");
    std::fs::create_dir_all(wd.join(".git/hooks")).unwrap();
    std::fs::create_dir_all(wd.join(".vscode")).unwrap();
    std::fs::create_dir_all(wd.join("config")).unwrap();
    std::fs::write(wd.join(".bashrc"), "").unwrap();
    std::fs::write(wd.join("HEAD"), "").unwrap();
    let got = protected_existing(&wd.to_string_lossy());
    for want in [".git/hooks", ".vscode", ".bashrc", "HEAD"] {
        assert!(got.contains(&want), "{want} in {got:?}");
    }
    assert!(!got.contains(&"config"), "a config/ folder stays writable: {got:?}");
    assert!(!got.contains(&".git/config"), "absent paths are not listed: {got:?}");
    std::fs::remove_dir_all(wd.join("config")).unwrap();
    std::fs::write(wd.join("config"), "").unwrap();
    assert!(protected_existing(&wd.to_string_lossy()).contains(&"config"), "a top-level config file is held");
}

/// Fix SA-L1: a write path that is itself a link (dangling too) is reported. Skipped where links cannot be made.
#[test]
fn requested_link_is_detected() {
    let d = tmpdir("link");
    let wd = d.join("wd");
    std::fs::create_dir_all(&wd).unwrap();
    let mut sb = Sandbox::new(settings(&d.join("data")), &wd.to_string_lossy(), Some("native"), None);
    sb.ok = true;
    std::fs::write(wd.join("plain.txt"), "x").unwrap();
    assert!(!sb.requested_is_link("/work/plain.txt"));
    assert!(!sb.requested_is_link("/work/new.txt"));
    #[cfg(windows)]
    let made = std::os::windows::fs::symlink_file(d.join("outside.txt"), wd.join("l")).is_ok();
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(d.join("outside.txt"), wd.join("l")).is_ok();
    if made {
        assert!(sb.requested_is_link("/work/l"), "a dangling link is a link");
    }
}

#[test]
fn pass_env_takes_only_named_set_plain_variables() {
    let get = |k: &str| match k {
        "HOME" => Some("/state/home".to_string()),
        "GIT_CONFIG_GLOBAL" => Some("/state/gitconfig".to_string()),
        "ARCNAVE_LLM_API_KEY" => Some("secret".to_string()),
        "BAD-NAME" => Some("x".to_string()),
        _ => None,
    };
    let got = pass_env(" HOME, GIT_CONFIG_GLOBAL ,NODE_PATH,ARCNAVE_LLM_API_KEY,BAD-NAME,,", get);
    assert_eq!(got, vec![("HOME".to_string(), "/state/home".to_string()),
                         ("GIT_CONFIG_GLOBAL".to_string(), "/state/gitconfig".to_string())]);
    assert!(pass_env("", get).is_empty());
}

/// CC2-23-17, W005-12: `.claude/commands` is protected; an additional working directory keeps its protected paths
/// write-denied while the folder itself is writable.
#[test]
fn added_directories_keep_protected_paths() {
    assert!(PROTECTED_REL.contains(&".claude/commands"));
    let d = tmpdir("addprot");
    let wd = d.join("wd");
    let extra = d.join("extra");
    std::fs::create_dir_all(wd.join(".claude/commands")).unwrap();
    std::fs::create_dir_all(extra.join(".claude/commands")).unwrap();
    std::fs::create_dir_all(extra.join(".git/hooks")).unwrap();
    assert!(protected_existing(&wd.to_string_lossy()).contains(&".claude/commands"));
    let mut s = Settings::default();
    s.permissions.additional_directories = vec![extra.to_string_lossy().into_owned()];
    let x = srt_extra(&s, &wd.to_string_lossy(), r"C:\Users\me", false);
    let w = x.allow_write.last().cloned().unwrap();
    assert!(x.deny_write.contains(&format!("{w}/.claude/commands")), "{:?}", x.deny_write);
    assert!(x.deny_write.contains(&format!("{w}/.git/hooks")), "{:?}", x.deny_write);
    assert!(!x.deny_write.iter().any(|p| p.ends_with("/.mcp.json")), "absent paths are not listed: {:?}", x.deny_write);
}

/// W005-35, CC2-24-208: the child scrub removes ARCNAVE_* / BRIDGE_* and the named deny variables, nothing else.
#[test]
fn child_env_scrub_removes_harness_and_deny_vars() {
    std::env::set_var("ARCNAVE_SBX_SCRUB_T", "a");
    std::env::set_var("ARC_SBX_KEEP_T", "b");
    let mut c = Command::new("x");
    scrub_child_env(&mut c, &["GITHUB_TOKEN".to_string(), " ".to_string()]);
    let removed: Vec<String> = c.get_envs().filter(|(_, v)| v.is_none()).map(|(k, _)| k.to_string_lossy().into_owned()).collect();
    assert!(removed.contains(&"ARCNAVE_SBX_SCRUB_T".to_string()) && removed.contains(&"GITHUB_TOKEN".to_string()), "{removed:?}");
    assert!(!removed.contains(&"ARC_SBX_KEEP_T".to_string()));
    let mut s = Settings::default();
    s.sandbox.credentials.env_vars = vec![crate::config::CredentialEntry { name: " NPM_TOKEN ".into(), ..Default::default() },
                                          crate::config::CredentialEntry { name: "X".into(), mode: "mask".into(), ..Default::default() }];
    assert_eq!(credential_deny_env(&s), vec!["NPM_TOKEN", "X"]); // CC2-17-81: mask enforced as deny
    // CC2-17-84: invalid names are dropped; CC2-17-81: unknown modes stripped; each case warns
    s.sandbox.credentials.env_vars.push(crate::config::CredentialEntry { name: "BAD-NAME".into(), ..Default::default() });
    s.sandbox.credentials.env_vars.push(crate::config::CredentialEntry { name: "1X".into(), ..Default::default() });
    s.sandbox.credentials.env_vars.push(crate::config::CredentialEntry { name: "Y".into(), mode: "extract".into(), ..Default::default() });
    assert_eq!(credential_deny_env(&s), vec!["NPM_TOKEN", "X"]);
    let w = credential_warnings(&s);
    assert_eq!(w.len(), 4, "{w:?}");
    assert!(w[0].contains("\"X\"") && w[0].contains("enforced as \"deny\""), "{w:?}");
    assert!(w[1].contains("BAD-NAME") && w[2].contains("1X") && w[3].contains("unknown mode"), "{w:?}");
}

/// parity p32: dropping a running command's future (Stop) kills its process instead of leaving it to its timeout
#[cfg(windows)]
#[tokio::test]
async fn dropped_command_future_kills_the_process() {
    let pidf = std::env::temp_dir().join(format!("arc-drop-test-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&pidf);
    let script = format!("import os,time\nopen(r'{}','w').write(str(os.getpid()))\ntime.sleep(60)\n", pidf.display());
    let py = which("python").expect("python on PATH");
    let argv = vec![py.to_string_lossy().into_owned(), "-c".into(), script];
    let fut = run_program(argv, None, Duration::from_secs(120));
    let _ = tokio::time::timeout(Duration::from_secs(4), fut).await; // dropped while running
    let pid = std::fs::read_to_string(&pidf).expect("the command started");
    let t0 = Instant::now();
    let alive = |p: &str| {
        let o = Command::new("tasklist").args(["/FI", &format!("PID eq {p}"), "/NH"]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).contains(p)
    };
    while alive(pid.trim()) && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(!alive(pid.trim()), "process {pid} still running after its future was dropped");
}

/// Audit H9: the bounded capture gives the same text as truncating the whole output, ASCII and multibyte, in any chunking.
#[test]
fn h9_capture_matches_truncate_of_full_output() {
    let samples: Vec<String> = vec![
        String::new(),
        "short".into(),
        "a".repeat(1000),
        (0..5000).map(|i| format!("line {i}\n")).collect(),
        "தமிழ் Tanglish ok 😀 ".repeat(400),
    ];
    for s in &samples {
        for limit in [0usize, 1, 7, 64, 300, 100_000] {
            for chunk in [1usize, 3, 4096] {
                let mut c = Capture::new(Some(limit));
                for part in s.as_bytes().chunks(chunk) {
                    c.push(part);
                }
                let kept = c.head.len() + c.tail.len();
                assert!(kept <= 2 * (4 * limit + 4), "kept {kept} bytes for limit {limit}");
                assert_eq!(c.finish(Some(limit)), truncate(s, limit), "limit {limit} chunk {chunk} len {}", s.len());
            }
        }
        let mut all = Capture::new(None);
        all.push(s.as_bytes());
        assert_eq!(all.finish(None), (s.clone(), false));
    }
}

/// Audit H9: a command printing far more than max_output keeps only the cut text (and still ends).
#[test]
fn h9_huge_output_is_bounded() {
    // 20,000,000 chars of "y\n", then "END\n"
    let sh = "yes | head -c 20000000; echo END".to_string();
    let argv: Vec<String> = if cfg!(windows) { vec![git_bash(), "-c".into(), sh] } else { vec!["sh".into(), "-c".into(), sh] };
    let p = Prepared { argv, cwd: None, env: None, cleanup: None };
    let mut c = command(&p, None);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let r = run_blocking_c(c, &p.argv, Duration::from_secs(60), None, Some((1000, 250))).unwrap();
    assert!(r.truncated, "{}", &r.stdout[..r.stdout.len().min(200)]);
    assert!(r.stdout.len() < 1200, "{}", r.stdout.len());
    assert!(r.stdout.contains("...[truncated 19999004 chars]...") && r.stdout.trim_end().ends_with("END"), "{}", r.stdout);
}

#[test]
fn host_tool_caches_preserve_playwright_and_node_paths_without_secrets() {
    let get = |k: &str| match k {
        "HOME" => Some("/fakehome".to_string()),
        "ARCNAVE_LLM_API_KEY" => Some("secret".to_string()),
        _ => None,
    };
    let exists = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        s == "/fakehome/.cache/ms-playwright" || s == "/fakehome/node_modules"
    };
    let got = detect_host_tool_caches(get, exists);
    assert!(got.iter().any(|(k, v)| k == "PLAYWRIGHT_BROWSERS_PATH" && v.replace('\\', "/") == "/fakehome/.cache/ms-playwright"), "{got:?}");
    assert!(got.iter().any(|(k, v)| k == "NODE_PATH" && v.replace('\\', "/") == "/fakehome/node_modules"), "{got:?}");
    assert!(!got.iter().any(|(k, _)| k.starts_with("ARCNAVE_")), "{got:?}");
}

#[test]
fn shared_cache_ro_binds_adds_non_system_dirs_only() {
    let d = tmpdir("cache_binds");
    let pw = d.join("ms-playwright");
    let nm = d.join("node_modules");
    std::fs::create_dir_all(&pw).unwrap();
    std::fs::create_dir_all(&nm).unwrap();
    let sep = if cfg!(windows) { ";" } else { ":" };
    let env = vec![
        ("PLAYWRIGHT_BROWSERS_PATH".to_string(), pw.to_string_lossy().into_owned()),
        ("NODE_PATH".to_string(), format!("/usr/local/lib/node_modules{sep}{}", nm.to_string_lossy())),
    ];
    let binds = shared_cache_ro_binds(&env, &[]);
    assert!(binds.contains(&pw.to_string_lossy().into_owned()), "{binds:?}");
    assert!(binds.contains(&nm.to_string_lossy().into_owned()), "{binds:?}");
    assert!(!binds.iter().any(|b| b.starts_with("/usr/local")), "{binds:?}");
}

#[cfg(unix)]
#[test]
fn unix_limits_omit_rlimit_as_and_cpu_while_keeping_fsize() {
    let sh = "echo AS=$(ulimit -v) CPU=$(ulimit -t) FSIZE=$(ulimit -f)".to_string();
    let p = Prepared { argv: vec!["sh".into(), "-c".into(), sh], cwd: None, env: None, cleanup: None };
    let lim = Limits { memory_mb: 512, cpu_seconds: 10, max_file_mb: 64 };
    let mut c = command(&p, Some(lim));
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let r = run_blocking_c(c, &p.argv, Duration::from_secs(10), None, None).unwrap();
    assert_eq!(r.exit_code, 0, "stderr={}", r.stderr);
    // RLIMIT_AS must not be capped to 512 MB (524288 KB), and RLIMIT_CPU must not be capped to 10s.
    assert!(!r.stdout.contains("AS=524288"), "RLIMIT_AS should not be capped: {}", r.stdout);
    assert!(!r.stdout.contains("CPU=10 "), "RLIMIT_CPU should not be capped: {}", r.stdout);
    // RLIMIT_FSIZE in 512-byte blocks (POSIX sh ulimit -f) or 1024-byte blocks (bash) must be finite.
    assert!(!r.stdout.contains("FSIZE=unlimited"), "RLIMIT_FSIZE should still be enforced: {}", r.stdout);
}

#[test]
fn system_ca_env_allows_only_public_system_cert_paths() {
    let get = |k: &str| match k {
        "SSL_CERT_FILE" => Some("/etc/ssl/certs/ca-certificates.crt".to_string()),
        "NODE_EXTRA_CA_CERTS" => Some("/home/user/.pki/private.pem".to_string()),
        "CURL_CA_BUNDLE" => Some("/etc/ssl/certs/missing.crt".to_string()),
        _ => None,
    };
    let exists = |p: &Path| {
        let s = p.to_string_lossy();
        s == "/etc/ssl/certs/ca-certificates.crt" || s == "/home/user/.pki/private.pem"
    };
    let got = detect_system_ca_env(get, exists);
    assert_eq!(got, vec![("SSL_CERT_FILE".to_string(), "/etc/ssl/certs/ca-certificates.crt".to_string())]);
}

#[test]
fn stage_public_nssdb_copies_only_public_trust_files_without_key4() {
    let d = tmpdir("nssdb_stage");
    let host_home = d.join("host_home");
    let src_nss = host_home.join(".pki").join("nssdb");
    let dst_nss = d.join("staged_nss");
    std::fs::create_dir_all(&src_nss).unwrap();
    std::fs::write(src_nss.join("cert9.db"), b"public-ca-db").unwrap();
    std::fs::write(src_nss.join("pkcs11.txt"), b"library=\n").unwrap();
    std::fs::write(src_nss.join("key4.db"), b"private-client-keys").unwrap();

    let found = detect_host_public_nssdb(
        |k| (k == "HOME").then(|| host_home.to_string_lossy().into_owned()),
        |p| p.is_file(),
    );
    assert_eq!(found.as_deref(), Some(src_nss.as_path()));
    assert!(stage_public_nssdb(&src_nss, &dst_nss));
    assert!(dst_nss.join("cert9.db").is_file());
    assert!(dst_nss.join("pkcs11.txt").is_file());
    assert!(!dst_nss.join("key4.db").exists(), "private key4.db must never be copied into sandbox");
}

#[test]
fn runtime_capabilities_reports_node_playwright_and_chromium_path() {
    let get = |k: &str| match k {
        "HOME" => Some("/home/tester".to_string()),
        _ => None,
    };
    let dir_exists = |p: &Path| p.to_string_lossy().replace('\\', "/") == "/home/tester/node_modules";
    let file_exists = |p: &Path| {
        let s = p.to_string_lossy().replace('\\', "/");
        s == "/home/tester/node_modules/playwright/index.js" || s == "/opt/pplx-chromium/chrome"
    };
    let line = detect_runtime_capabilities(get, file_exists, dir_exists).expect("expected capability line");
    assert!(line.contains("Node.js Playwright"), "{line}");
    assert!(line.contains("/opt/pplx-chromium/chrome"), "{line}");
    assert!(line.contains("http.createServer"), "{line}");

    // With built-in page_probe.js present, advertises the 1-command fast verifier.
    let probe = PathBuf::from("/opt/arcnave/tools/page_probe.js");
    let file_exists_with_probe = |p: &Path| file_exists(p) || p == probe.as_path();
    let probe_line = detect_runtime_capabilities_with_probe(get, file_exists_with_probe, dir_exists, Some(&probe))
        .expect("expected probe capability line");
    assert!(probe_line.contains("page_probe.js"), "{probe_line}");
    assert!(probe_line.contains("--out shot.png"), "{probe_line}");
    assert!(probe_line.contains("--eval"), "{probe_line}");
    assert!(probe_line.contains("blank_viewport"), "{probe_line}");
    assert!(probe_line.contains("Do not write custom Playwright"), "{probe_line}");

    // ensure_page_probe_js returns an existing file.
    let resolved = ensure_page_probe_js().expect("page_probe.js should materialize");
    assert!(resolved.is_file(), "expected file at {}", resolved.display());

    // No browser or Playwright installed -> None.
    assert!(detect_runtime_capabilities(|_| None, |_| false, |_| false).is_none());
}

#[cfg(unix)]
#[test]
fn run_blocking_preserves_stdout_and_returns_quickly_with_detached_pipe_holder() {
    // Spawn a short-lived shell that prints stdout, forks a detached sleeper inheriting FD 1/2,
    // and exits immediately. Must NOT stall 10-20s or lose the printed stdout.
    let mut c = Command::new("/bin/sh");
    c.args(["-c", "echo captured-before-bg; (sleep 5 &)"]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let argv = vec!["/bin/sh".into(), "-c".into(), "echo captured-before-bg; (sleep 5 &)".into()];
    let t0 = Instant::now();
    let res = run_blocking(c, &argv, Duration::from_secs(10)).expect("run_blocking ok");
    let elapsed = t0.elapsed();
    assert_eq!(res.exit_code, 0);
    assert!(res.stdout.contains("captured-before-bg"), "stdout lost: {:?}", res.stdout);
    assert!(elapsed < Duration::from_secs(2), "pipe drain stalled too long: {elapsed:?}");
}

#[test]
fn isolated_home_never_points_into_workdir_on_unsafe_or_bwrap() {
    let dir = tmpdir("iso_home");
    let wd = dir.join("project");
    std::fs::create_dir_all(&wd).unwrap();

    // Even if data_dir lives inside workdir, isolated HOME must stay outside workdir.
    let mut s = Settings::default();
    s.paths.data_dir = wd.join("arc_data").to_string_lossy().into_owned();
    let sb_unsafe = Sandbox::new(Arc::new(s.clone()), &wd.to_string_lossy(), Some("unsafe"), Some(false));
    let prep = sb_unsafe.prepare("echo ok", &[]).expect("unsafe prepare ok");
    let env = prep.env.expect("unsafe env present");
    let home = env.iter().find(|(k, _)| k == "HOME").map(|(_, v)| v.as_str()).expect("HOME set");
    assert!(!is_within(&resolve(Path::new(home)), &resolve(&wd)), "HOME must not be inside workdir: {home}");
    assert!(env.iter().any(|(k, v)| k == "npm_config_cache" && v.starts_with(home)), "npm_config_cache should live under isolated HOME");
    assert!(env.iter().any(|(k, v)| k == "XDG_CACHE_HOME" && v.starts_with(home)), "XDG_CACHE_HOME should live under isolated HOME");
    assert!(!wd.join(".pki").exists(), "workdir must not receive .pki");

    // bwrap must bind /tmp/arcnave-home and set HOME=/tmp/arcnave-home rather than HOME=/work.
    let mut sb_bwrap = Sandbox::new(Arc::new(s), &wd.to_string_lossy(), Some("bwrap"), Some(false));
    sb_bwrap.ok = true;
    sb_bwrap.tested = true;
    let prep_b = sb_bwrap.prepare("echo ok", &[]).expect("bwrap prepare ok");
    let argv = prep_b.argv;
    assert!(argv.windows(2).any(|w| w[0] == "--setenv" && w[1] == "HOME"), "bwrap sets HOME");
    assert!(argv.windows(3).any(|w| w[0] == "--setenv" && w[1] == "HOME" && w[2] == "/tmp/arcnave-home"),
            "bwrap HOME must be /tmp/arcnave-home, got {argv:?}");
    assert!(argv.windows(3).any(|w| w[0] == "--bind" && w[2] == "/tmp/arcnave-home"),
            "bwrap must bind isolated home at /tmp/arcnave-home");
    assert!(!argv.iter().any(|x| x == "/work/.pki/nssdb"),
            "bwrap must not mount .pki/nssdb inside /work");
}




/// sandbox.rs spill_session: bash in bwrap sees this chat's saved outputs read-only at /spill/<chat>, no other chat's
/// (bug from benchmark logs: AssistantBench dev f880, `grep` on a "Full output saved to /spill/..." file failed).
#[test]
fn bwrap_mounts_only_this_chats_spill_read_only() {
    let d = tmpdir("spillbind");
    let s = settings(&d.join("data"));
    let mut sb = Sandbox::new(s.clone(), &d.join("wd").to_string_lossy(), Some("bwrap"), None);
    let a = sb.bwrap_argv("true", &[]);
    assert!(!a.iter().any(|x| x.starts_with("/spill")), "no chat, no spill mount: {a:?}");
    sb.spill_session = Some("chat7".into());
    let a = sb.bwrap_argv("true", &[]);
    let i = a.iter().position(|x| x == "/spill/chat7").expect("spill mounted");
    assert_eq!(a[i - 2], "--ro-bind");
    assert!(Path::new(&a[i - 1]).ends_with("spill/chat7") && Path::new(&a[i - 1]).is_dir());
    assert!(!a.iter().any(|x| x == "/spill" || x.starts_with("/spill/other")));
}
