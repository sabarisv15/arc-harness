//! Items 18 + 80: deploy a website or a web app with a backend, with env secrets, preview URLs and versioned redeploy.
//!
//! Modeled on how static hosts and PaaS platforms version deploys (Netlify / Vercel "immutable deploys": every deploy
//! is a new numbered version with its own preview URL, the production URL points at the current one, rollback = point
//! back at an older one). Locally:
//!  - `<home>/deploy/<name>/v<N>/` an immutable copy of the project at deploy time (no .git, target, __pycache__)
//!  - `<home>/deploy/<name>/site.json` {kind, current, versions[]}; `secrets.json` (0600) {KEY: value}
//!  - static: served by host.rs at `/sites/<name>/` (current) and `/sites/<name>/v<N>/` (preview of any version)
//!  - app: the start command runs in the version dir with `PORT`, `HOST=127.0.0.1`, `BASE_PATH=/apps/<name>` and the
//!    secrets as env vars; host.rs proxies `/apps/<name>/` to it. Redeploy starts the new version, waits for its port,
//!    swaps the route, then stops the old process (no downtime). Rollback restarts an older version the same way.
//!  - adapter: `$ARCMATE_DEPLOY_CMD` (an external publisher, e.g. a script around a host's CLI) is run as
//!    `<cmd> <name> <version_dir> <kind>`; the last http(s) URL it prints becomes the public URL of that version.
//!
//! Secret values are never returned in tool output or logs (only key names).

use super::host::{self, HostState};
use super::{b, i, opt, out, s, write_private, Cx, Spec};
use super::super::ext::Args;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const SKIP: &[&str] = &[".git", "target", "__pycache__", ".venv", ".DS_Store"];
const MAX_COPY_BYTES: u64 = 512 << 20;

pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 48 && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !n.starts_with('-')
}

fn site_dir(root: &Path, name: &str) -> PathBuf {
    root.join("deploy").join(name)
}

pub fn manifest(root: &Path, name: &str) -> Value {
    std::fs::read(site_dir(root, name).join("site.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(json!({"name": name, "current": 0, "versions": []}))
}

fn save_manifest(root: &Path, name: &str, m: &Value) -> Result<(), String> {
    let p = site_dir(root, name).join("site.json");
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(p, serde_json::to_vec_pretty(m).unwrap()).map_err(|e| e.to_string())
}

pub fn copy_tree(src: &Path, dst: &Path, budget: &mut u64) -> Result<usize, String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let mut n = 0;
    for e in std::fs::read_dir(src).map_err(|e| format!("{}: {e}", src.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let name = e.file_name();
        if SKIP.contains(&name.to_string_lossy().as_ref()) {
            continue;
        }
        let ft = e.file_type().map_err(|e| e.to_string())?;
        let to = dst.join(&name);
        if ft.is_dir() {
            n += copy_tree(&e.path(), &to, budget)?;
        } else if ft.is_file() {
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            if len > *budget {
                return Err(format!("project is larger than {} MB", MAX_COPY_BYTES >> 20));
            }
            *budget -= len;
            std::fs::copy(e.path(), &to).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// The start command of an app when none is given.
pub fn detect_cmd(dir: &Path) -> Option<String> {
    if let Ok(pj) = std::fs::read(dir.join("package.json")) {
        if serde_json::from_slice::<Value>(&pj).ok().and_then(|v| v["scripts"]["start"].as_str().map(String::from)).is_some() {
            return Some("npm start --silent".into());
        }
    }
    for (f, c) in [("server.js", "node server.js"), ("index.js", "node index.js"), ("app.py", "python3 app.py"),
                   ("main.py", "python3 main.py"), ("server.py", "python3 server.py")] {
        if dir.join(f).is_file() {
            return Some(c.into());
        }
    }
    None
}

pub fn secrets(root: &Path, name: &str) -> serde_json::Map<String, Value> {
    std::fs::read(site_dir(root, name).join("secrets.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn set_secret(root: &Path, name: &str, key: &str, value: Option<&str>) -> Result<(), String> {
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("secret key must be [A-Za-z0-9_]".into());
    }
    let mut m = secrets(root, name);
    match value {
        Some(v) => {
            m.insert(key.into(), Value::String(v.into()));
        }
        None => {
            m.remove(key);
        }
    }
    write_private(&site_dir(root, name).join("secrets.json"), serde_json::to_vec(&m).unwrap().as_slice()).map_err(|e| e.to_string())
}

/// Running backends: (root, name) -> child. kill_on_drop stops them when replaced.
type Procs = Mutex<HashMap<(PathBuf, String), (u32, tokio::process::Child)>>;

fn procs() -> &'static Procs {
    static P: OnceLock<Procs> = OnceLock::new();
    P.get_or_init(Default::default)
}

pub fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).unwrap_or(0)
}

fn tail(p: &Path, n: usize) -> String {
    let t = std::fs::read_to_string(p).unwrap_or_default();
    let lines: Vec<&str> = t.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Start version `v` of app `name` and route it; stops the old process after the swap.
pub async fn start_app(st: &HostState, name: &str, v: u32) -> Result<u16, String> {
    let root = &st.root;
    let m = manifest(root, name);
    let ver = m["versions"].as_array().and_then(|a| a.iter().find(|x| x["v"] == v)).cloned().ok_or(format!("no version {v}"))?;
    let cmd = ver["cmd"].as_str().unwrap_or("").to_string();
    if cmd.is_empty() {
        return Err("app has no start command".into());
    }
    let dir = site_dir(root, name).join(format!("v{v}"));
    let port = free_port();
    let log = site_dir(root, name).join("logs").join(format!("v{v}.log"));
    std::fs::create_dir_all(log.parent().unwrap()).map_err(|e| e.to_string())?;
    let lf = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(&cmd).current_dir(&dir).env(crate::arcmate::hygiene::KEEP_ENV, "1").env("PORT", port.to_string()).env("HOST", "127.0.0.1")
        .env("BASE_PATH", format!("/apps/{name}")).env("ARCMATE_APP_VERSION", v.to_string())
        .stdin(std::process::Stdio::null()).stdout(lf.try_clone().map_err(|e| e.to_string())?).stderr(lf).kill_on_drop(true);
    for (k, val) in secrets(root, name) {
        c.env(k, val.as_str().unwrap_or(""));
    }
    #[cfg(unix)]
    c.process_group(0);
    let mut child = c.spawn().map_err(|e| format!("cannot start `{cmd}`: {e}"))?;
    let t0 = Instant::now();
    let wait = Duration::from_secs(ver["start_timeout_s"].as_u64().unwrap_or(45));
    loop {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            break;
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("app exited ({status}) before listening on $PORT. Log tail:\n{}", tail(&log, 15)));
        }
        if t0.elapsed() > wait {
            let _ = child.kill().await;
            return Err(format!("app did not listen on $PORT={port} within {}s. Log tail:\n{}", wait.as_secs(), tail(&log, 15)));
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    st.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(name.to_string(), (port, v));
    let old = procs().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert((root.clone(), name.to_string()), (v, child));
    if let Some((_, mut o)) = old {
        kill_tree(&mut o).await;
    }
    Ok(port)
}

async fn kill_tree(c: &mut tokio::process::Child) {
    #[cfg(unix)]
    if let Some(pid) = c.id() {
        unsafe {
            libc::kill(-(pid as i32), libc::SIGTERM);
        }
        if tokio::time::timeout(Duration::from_secs(3), c.wait()).await.is_ok() {
            return;
        }
        unsafe {
            libc::kill(-(pid as i32), libc::SIGKILL);
        }
    }
    let _ = c.kill().await;
}

pub async fn stop_app(st: &HostState, name: &str) -> bool {
    st.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(name);
    let p = procs().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&(st.root.clone(), name.to_string()));
    match p {
        Some((_, mut c)) => {
            kill_tree(&mut c).await;
            true
        }
        None => false,
    }
}

/// Restart app backends that were running (current version of every `app` site) when the host starts.
pub async fn restore_apps(st: &HostState) {
    let Ok(rd) = std::fs::read_dir(st.root.join("deploy")) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let m = manifest(&st.root, &name);
        if m["kind"] == "app" && m["running"].as_bool().unwrap_or(false) {
            if let Some(v) = m["current"].as_u64() {
                let _ = start_app(st, &name, v as u32).await;
            }
        }
    }
}

pub fn urls(st: &HostState, name: &str, kind: &str, v: u32) -> (String, String) {
    let base = st.base();
    if kind == "app" {
        (format!("{base}/apps/{name}/"), format!("{base}/apps/{name}/"))
    } else {
        (format!("{base}/sites/{name}/"), format!("{base}/sites/{name}/v{v}/"))
    }
}

fn external_publish(name: &str, dir: &Path, kind: &str) -> Option<Result<String, String>> {
    let cmd = std::env::var("ARCMATE_DEPLOY_CMD").ok().filter(|c| !c.trim().is_empty())?;
    let mut o = std::process::Command::new("sh");
    o.arg("-c").arg(format!("{cmd} \"$0\" \"$1\" \"$2\"")).arg(name).arg(dir).arg(kind);
    let o = super::providers::run_timeout(o, Duration::from_secs(publish_timeout()));
    Some(match o {
        Ok(o) if o.status.success() => {
            let t = String::from_utf8_lossy(&o.stdout);
            t.split_whitespace().rfind(|w| w.starts_with("http://") || w.starts_with("https://")).map(String::from)
                .ok_or_else(|| "external publisher printed no URL".to_string())
        }
        Ok(o) => Err(format!("external publisher failed: {}", String::from_utf8_lossy(&o.stderr).chars().take(400).collect::<String>())),
        Err(e) => Err(e),
    })
}

/// `ARCMATE_DEPLOY_TIMEOUT_S` (default 600 s) bounds the external publisher.
fn publish_timeout() -> u64 {
    std::env::var("ARCMATE_DEPLOY_TIMEOUT_S").ok().and_then(|v| v.parse().ok()).unwrap_or(600)
}

/// Deploy `src` as a new version of `name`.
pub async fn deploy(st: &HostState, name: &str, src: &Path, kind: Option<&str>, cmd: Option<&str>, note: &str,
                    start_timeout_s: Option<i64>) -> Result<Value, String> {
    if !valid_name(name) {
        return Err("name must be lowercase letters, digits and '-' (max 48)".into());
    }
    if !src.is_dir() {
        return Err(format!("{} is not a directory", src.display()));
    }
    let root = &st.root;
    let mut m = manifest(root, name);
    let cmd = cmd.map(String::from).or_else(|| if kind == Some("static") { None } else { detect_cmd(src) });
    let kind = kind.map(String::from).unwrap_or_else(|| if cmd.is_some() { "app".into() } else { "static".into() });
    if kind == "static" && !src.join("index.html").is_file() {
        return Err("a static site needs index.html at its root".into());
    }
    let v = m["versions"].as_array().map(|a| a.iter().filter_map(|x| x["v"].as_u64()).max().unwrap_or(0)).unwrap_or(0) as u32 + 1;
    let vdir = site_dir(root, name).join(format!("v{v}"));
    let mut budget = MAX_COPY_BYTES;
    let files = copy_tree(src, &vdir, &mut budget)?;
    let mut ver = json!({"v": v, "kind": kind, "created": super::now_s(), "files": files, "note": note, "source": src.display().to_string()});
    if let Some(c) = &cmd {
        ver["cmd"] = json!(c);
    }
    if let Some(t) = start_timeout_s {
        ver["start_timeout_s"] = json!(t);
    }
    m["kind"] = json!(kind);
    m["versions"].as_array_mut().unwrap().push(ver);
    save_manifest(root, name, &m)?;
    if kind == "app" {
        if let Err(e) = start_app(st, name, v).await {
            // the failed version stays recorded but the route keeps serving the previous one
            let mut m = manifest(root, name);
            if let Some(x) = m["versions"].as_array_mut().and_then(|a| a.iter_mut().find(|x| x["v"] == v)) {
                x["failed"] = json!(true);
            }
            save_manifest(root, name, &m)?;
            return Err(format!("v{v} failed to start; still serving v{}. {e}", m["current"]));
        }
        m["running"] = json!(true);
    }
    m["current"] = json!(v);
    save_manifest(root, name, &m)?;
    let (url, preview) = urls(st, name, &kind, v);
    let mut r = json!({"ok": true, "name": name, "kind": kind, "version": v, "files": files, "url": url, "preview_url": preview});
    if let Some(pubr) = external_publish(name, &vdir, &kind) {
        match pubr {
            Ok(u) => r["public_url"] = json!(u),
            Err(e) => r["public_error"] = json!(e),
        }
    }
    let keys: Vec<String> = secrets(root, name).keys().cloned().collect();
    if !keys.is_empty() {
        r["secrets"] = json!(keys);
    }
    // verified from the host side (the agent's sandbox may not reach the host's loopback)
    r["check"] = redact(check_url(&url).await, root, name);
    Ok(r)
}

/// Secret values never reach the model, even when an app echoes them.
fn redact(mut v: Value, root: &Path, name: &str) -> Value {
    if let Some(t) = v["text"].as_str() {
        let mut t = t.to_string();
        for (_, val) in secrets(root, name) {
            if let Some(x) = val.as_str().filter(|x| x.len() >= 4) {
                t = t.replace(x, "***");
            }
        }
        v["text"] = json!(t);
    }
    v
}

/// GET `url` from the host: status, size and a short text excerpt.
pub async fn check_url(url: &str) -> Value {
    let c = match reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => return json!({"error": e.to_string()}),
    };
    match c.get(url).send().await {
        Ok(r) => {
            let st = r.status().as_u16();
            let ct = r.headers().get("content-type").and_then(|h| h.to_str().ok()).unwrap_or("").to_string();
            let b = r.text().await.unwrap_or_default();
            let mut txt = String::new();
            let mut tag = false;
            for ch in b.chars() {
                match ch {
                    '<' => tag = true,
                    '>' => { tag = false; txt.push(' '); }
                    c if !tag => txt.push(c),
                    _ => {}
                }
            }
            let txt: String = txt.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(240).collect();
            json!({"status": st, "content_type": ct, "bytes": b.len(), "text": txt})
        }
        Err(e) => json!({"error": e.to_string()}),
    }
}

pub async fn rollback(st: &HostState, name: &str, v: u32) -> Result<Value, String> {
    let mut m = manifest(&st.root, name);
    let ver = m["versions"].as_array().and_then(|a| a.iter().find(|x| x["v"] == v)).cloned().ok_or(format!("no version {v}"))?;
    let kind = ver["kind"].as_str().unwrap_or("static").to_string();
    if kind == "app" {
        start_app(st, name, v).await?;
        m["running"] = json!(true);
    }
    m["current"] = json!(v);
    m["kind"] = json!(kind);
    save_manifest(&st.root, name, &m)?;
    let (url, _) = urls(st, name, &kind, v);
    Ok(json!({"ok": true, "name": name, "current": v, "url": url}))
}

pub fn serve_site(root: &Path, name: &str, rest: &str) -> hyper::Response<host::Body> {
    if !valid_name(name) {
        return host::resp(404, "text/plain", "not found");
    }
    let m = manifest(root, name);
    let (v, rel) = match rest.trim_start_matches('/').split_once('/') {
        Some((first, r)) if first.starts_with('v') && first[1..].parse::<u32>().is_ok() => (first[1..].parse::<u32>().unwrap(), format!("/{r}")),
        _ => (m["current"].as_u64().unwrap_or(0) as u32, rest.to_string()),
    };
    let rel = if rest.trim_start_matches('/').starts_with('v') && !rest.trim_start_matches('/').contains('/')
        && rest.trim_start_matches('/')[1..].parse::<u32>().is_ok() {
        return hyper::Response::builder().status(308).header("location", format!("/sites/{name}{rest}/")).body(host::full("")).unwrap();
    } else { rel };
    if v == 0 {
        return host::resp(404, "text/plain", "no deploy yet");
    }
    host::serve_dir(&site_dir(root, name).join(format!("v{v}")), &rel)
}

pub fn list(st: &HostState) -> Value {
    let mut sites = vec![];
    if let Ok(rd) = std::fs::read_dir(st.root.join("deploy")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let m = manifest(&st.root, &name);
            let kind = m["kind"].as_str().unwrap_or("static").to_string();
            let cur = m["current"].as_u64().unwrap_or(0) as u32;
            let (url, _) = urls(st, &name, &kind, cur);
            let running = st.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&name);
            sites.push(json!({"name": name, "kind": kind, "current": cur, "versions": m["versions"].as_array().map(|a| a.len()).unwrap_or(0),
                              "url": url, "running": if kind == "app" { json!(running) } else { Value::Null }}));
        }
    }
    json!({"sites": sites})
}

fn secret_value(cx: &Cx, a: &Args) -> Result<Option<String>, String> {
    if b(a, "delete") {
        return Ok(None);
    }
    if let Some(e) = opt(a, "from_env") {
        return std::env::var(&e).map(Some).map_err(|_| format!("env var {e} is not set"));
    }
    if let Some(f) = opt(a, "from_file") {
        return std::fs::read_to_string(cx.path(&f)).map(|t| Some(t.trim_end_matches(['\n', '\r']).to_string()))
            .map_err(|e| format!("cannot read secret file: {e}"));
    }
    opt(a, "value").map(Some).ok_or_else(|| "give value, from_env or from_file (or delete=true)".into())
}

fn cur(st: &HostState, name: &str) -> u32 {
    manifest(&st.root, name)["current"].as_u64().unwrap_or(0) as u32
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let st = host::for_cx(&cx).await?;
    let name = s(&a, "name");
    let r = match s(&a, "action").as_str() {
        "deploy" | "" => {
            let dir = cx.path(&opt(&a, "dir").unwrap_or_else(|| ".".into()));
            deploy(&st, &name, &dir, opt(&a, "kind").as_deref(), opt(&a, "cmd").as_deref(), &s(&a, "note"), i(&a, "start_timeout_s")).await
        }
        "rollback" => rollback(&st, &name, i(&a, "version").unwrap_or(0) as u32).await,
        "set_secret" => {
            if !valid_name(&name) {
                return Err("bad name".into());
            }
            let key = s(&a, "key");
            let val = secret_value(&cx, &a)?;
            let del = val.is_none();
            set_secret(&st.root, &name, &key, val.as_deref())?;
            Ok(json!({"ok": true, "key": key, "deleted": del, "note": "applies on next deploy/rollback/restart"}))
        }
        "stop" => {
            let stopped = stop_app(&st, &name).await;
            let mut m = manifest(&st.root, &name);
            m["running"] = json!(false);
            let _ = save_manifest(&st.root, &name, &m);
            Ok(json!({"ok": true, "stopped": stopped}))
        }
        "restart" => {
            let v = cur(&st, &name);
            start_app(&st, &name, v).await.map(|p| json!({"ok": true, "version": v, "backend_port": p}))
        }
        o => Err(format!("unknown action {o}")),
    }?;
    Ok(out(r))
}

pub async fn status(cx: Cx, a: Args) -> Result<String, String> {
    let st = host::for_cx(&cx).await?;
    let name = s(&a, "name");
    let r = match s(&a, "action").as_str() {
        "list" | "" => list(&st),
        "versions" => {
            let m = manifest(&st.root, &name);
            json!({"name": name, "current": m["current"], "versions": m["versions"].as_array().map(|v| v.iter().map(|x|
                json!({"v": x["v"], "kind": x["kind"], "note": x["note"], "failed": x.get("failed")})).collect::<Vec<_>>())})
        }
        "secrets" => json!({"keys": secrets(&st.root, &name).keys().collect::<Vec<_>>()}),
        "logs" => {
            let v = i(&a, "version").map(|v| v as u32).unwrap_or_else(|| cur(&st, &name));
            json!({"log": tail(&site_dir(&st.root, &name).join("logs").join(format!("v{v}.log")), i(&a, "lines").unwrap_or(40) as usize)})
        }
        "check" => {
            let m = manifest(&st.root, &name);
            let kind = m["kind"].as_str().unwrap_or("static").to_string();
            let (url, _) = urls(&st, &name, &kind, cur(&st, &name));
            let url = format!("{url}{}", s(&a, "path").trim_start_matches('/'));
            let mut c = redact(check_url(&url).await, &st.root, &name);
            c["url"] = json!(url);
            c
        }
        o => return Err(format!("unknown action {o}")),
    };
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("site_deploy", "web", "Publish a folder as a website (static, needs index.html) or a web app with a backend (start cmd listens on $PORT; \
      secrets become env vars). Every deploy is a new version with a preview URL; rollback switches versions.",
     json!({"type": "object", "properties": {
        "action": {"type": "string", "enum": ["deploy", "rollback", "set_secret", "stop", "restart"]},
        "name": {"type": "string", "description": "site name: a-z 0-9 -"},
        "dir": {"type": "string"}, "kind": {"type": "string", "enum": ["static", "app"]},
        "cmd": {"type": "string", "description": "app start command (auto-detected)"},
        "version": {"type": "integer"}, "note": {"type": "string"},
        "key": {"type": "string"}, "value": {"type": "string"}, "from_env": {"type": "string"}, "from_file": {"type": "string"},
        "delete": {"type": "boolean"}, "start_timeout_s": {"type": "integer"}},
        "required": ["action", "name"]}),
     |c, a| Box::pin(run(c, a)), true)
}

pub fn status_spec() -> Spec {
    ("site_status", "web", "Deployed sites/apps: list, versions, secret key names, app logs, check (fetch a deployed path from the host).",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["list", "versions", "secrets", "logs", "check"]},
        "name": {"type": "string"}, "version": {"type": "integer"}, "path": {"type": "string"}, "lines": {"type": "integer"}}, "required": ["action"]}),
     |c, a| Box::pin(status(c, a)), false)
}
