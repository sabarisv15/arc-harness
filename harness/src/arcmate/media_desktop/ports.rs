//! Item 74: exposed ports / local servers with preview URLs. A server the agent starts (bash, detached) on a local
//! port is exposed through the area host at `<base>/p/<port>/` (the same idea as Codespaces / Gitpod port forwarding:
//! a lease per port, a stable preview URL, an explicit unexpose). Leases persist in `<home>/ports.json` and are
//! re-applied when the host starts. Only leased ports are proxied (nothing else on the machine is reachable).
//! Optional `public: true` with `extensions.media_desktop.tunnel_cmd` runs an external tunnel adapter
//! (e.g. `cloudflared tunnel --url http://127.0.0.1:{port}`) and reports the first https URL it prints.

use super::host::{self, HostState};
use super::{b, i, opt, out, s, Cx, Spec};
use super::super::ext::Args;
use serde_json::{json, Value};
use std::time::Duration;

fn leases_path(st: &HostState) -> std::path::PathBuf {
    st.root.join("ports.json")
}

fn save(st: &HostState) {
    let m = st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let v: serde_json::Map<String, Value> = m.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let _ = std::fs::write(leases_path(st), serde_json::to_vec(&v).unwrap());
}

pub fn load(st: &HostState) {
    let v: serde_json::Map<String, Value> = std::fs::read(leases_path(st)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut g = st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for (k, val) in v {
        if let Ok(p) = k.parse::<u16>() {
            g.insert(p, val);
        }
    }
}

pub async fn listening(port: u16) -> bool {
    tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port))).await.map(|r| r.is_ok()).unwrap_or(false)
}

pub async fn expose(st: &HostState, port: u16, label: &str) -> Value {
    if port == st.port {
        return json!({"error": "that is the host's own port"});
    }
    st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(port, json!({"label": label, "since": super::now_s()}));
    save(st);
    let live = listening(port).await;
    let mut r = json!({"ok": true, "port": port, "url": format!("{}/p/{port}/", st.base()), "listening": live});
    if !live {
        r["note"] = json!("nothing listens on this port yet; start the server (bind 127.0.0.1) and the URL will work");
    }
    r
}

async fn tunnel(cmd: &str, port: u16) -> Result<String, String> {
    use tokio::io::AsyncBufReadExt;
    let cmd = cmd.replace("{port}", &port.to_string());
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(&cmd).env(crate::arcmate::hygiene::KEEP_ENV, "1").stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(false);
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let (so, se) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let mut lines = tokio::io::BufReader::new(so).lines();
    let mut elines = tokio::io::BufReader::new(se).lines();
    let re = regex::Regex::new(r"https://[A-Za-z0-9.\-]+[A-Za-z0-9/\-._]*").unwrap();
    let found = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let l = tokio::select! { l = lines.next_line() => l, l = elines.next_line() => l };
            match l {
                Ok(Some(l)) => if let Some(m) = re.find(&l) { return Some(m.as_str().to_string()) },
                _ => return None,
            }
        }
    }).await.ok().flatten();
    std::mem::forget(child); // the tunnel keeps running after this call
    found.ok_or_else(|| "tunnel printed no https URL within 30s".into())
}

fn served() -> &'static std::sync::Mutex<std::collections::HashMap<u16, tokio::process::Child>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<u16, tokio::process::Child>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// `serve`: run a dev server on the ArcMate host (outside the bash sandbox, whose network namespace the host cannot
/// reach) with $PORT set, wait until it listens, then expose it.
async fn serve(cx: &Cx, st: &HostState, a: &Args) -> Result<Value, String> {
    let cmd = opt(a, "cmd").ok_or("cmd is required (it must listen on $PORT, 127.0.0.1)")?;
    let dir = cx.path(&opt(a, "dir").unwrap_or_else(|| ".".into()));
    if !dir.is_dir() {
        return Err(format!("no folder {}", dir.display()));
    }
    if !cx.confirm("port_expose serve", &format!("run `{cmd}` in {} on the host", dir.display())).await {
        return Err("declined".into());
    }
    let port = i(a, "port").filter(|p| (1024..=65535).contains(p)).map(|p| p as u16).unwrap_or_else(super::deploy::free_port);
    let logs = st.root.join("ports");
    std::fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    let log = logs.join(format!("{port}.log"));
    let lf = std::fs::File::create(&log).map_err(|e| e.to_string())?;
    let mut c = tokio::process::Command::new("sh");
    c.arg("-c").arg(&cmd).current_dir(&dir).env(crate::arcmate::hygiene::KEEP_ENV, "1").env("PORT", port.to_string()).env("HOST", "127.0.0.1").env("BASE_PATH", format!("/p/{port}"))
        .stdin(std::process::Stdio::null()).stdout(lf.try_clone().map_err(|e| e.to_string())?).stderr(lf).kill_on_drop(true);
    #[cfg(unix)]
    c.process_group(0);
    let mut child = c.spawn().map_err(|e| format!("cannot start `{cmd}`: {e}"))?;
    let t0 = std::time::Instant::now();
    let tail = |n: usize| std::fs::read_to_string(&log).unwrap_or_default().lines().rev().take(n).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    while !listening(port).await {
        if let Ok(Some(stt)) = child.try_wait() {
            return Err(format!("server exited ({stt}) before listening on $PORT={port}. Log tail:\n{}", tail(15)));
        }
        if t0.elapsed() > Duration::from_secs(i(a, "start_timeout_s").unwrap_or(30) as u64) {
            stop_served(port);
            let _ = child.kill().await;
            return Err(format!("server did not listen on $PORT={port}. Log tail:\n{}", tail(15)));
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    stop_served(port);
    served().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(port, child);
    let mut r = expose(st, port, &opt(a, "label").unwrap_or_else(|| cmd.chars().take(40).collect())).await;
    r["log"] = json!(log.display().to_string());
    Ok(r)
}

fn stop_served(port: u16) -> bool {
    match served().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&port) {
        Some(c) => {
            #[cfg(unix)]
            if let Some(pid) = c.id() {
                unsafe {
                    libc::kill(-(pid as i32), libc::SIGTERM);
                }
            }
            drop(c);
            true
        }
        None => false,
    }
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let st = host::for_cx(&cx).await?;
    let r = match s(&a, "action").as_str() {
        "expose" | "" => {
            let port = i(&a, "port").filter(|p| (1..=65535).contains(p)).ok_or("port is required")? as u16;
            let mut r = expose(&st, port, &s(&a, "label")).await;
            if b(&a, "public") {
                match cx.conf("tunnel_cmd").or_else(|| std::env::var("ARCMATE_TUNNEL_CMD").ok()) {
                    Some(c) => match tunnel(&c, port).await {
                        Ok(u) => r["public_url"] = json!(u),
                        Err(e) => r["public_error"] = json!(e),
                    },
                    None => r["public_error"] = json!("no tunnel adapter configured (extensions.media_desktop.tunnel_cmd)"),
                }
            }
            r
        }
        "serve" => serve(&cx, &st, &a).await?,
        "unexpose" => {
            let port = i(&a, "port").unwrap_or(0) as u16;
            let had = st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&port).is_some();
            save(&st);
            json!({"ok": had, "stopped_server": stop_served(port)})
        }
        "list" => {
            let m = st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            let mut v = vec![];
            for (p, info) in m {
                v.push(json!({"port": p, "label": info["label"], "url": format!("{}/p/{p}/", st.base()), "listening": listening(p).await}));
            }
            json!({"ports": v, "host": st.base()})
        }
        "check" => {
            // path is relative to the server; a full preview path (/p/<port>/...) or URL is accepted too
            let mut port = i(&a, "port").unwrap_or(0) as u16;
            let mut path = opt(&a, "path").or_else(|| opt(&a, "url")).unwrap_or_else(|| "/".into());
            if let Some(x) = path.strip_prefix(&st.base()) {
                path = x.to_string();
            }
            if let Some(rest) = path.strip_prefix("/p/") {
                let (n, tail) = rest.split_once('/').unwrap_or((rest, ""));
                if let Ok(n) = n.parse::<u16>() {
                    port = n;
                    path = format!("/{tail}");
                }
            }
            if !path.starts_with('/') {
                path = format!("/{path}");
            }
            let url = format!("{}/p/{port}{path}", st.base());
            let mut c = super::deploy::check_url(&url).await;
            c["url"] = json!(url);
            c
        }
        o => return Err(format!("unknown action {o}")),
    };
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("port_expose", "web", "Preview URLs for local servers. serve: run cmd (listens on $PORT) in dir on the host and expose it \
      (use this, not bash, for servers: the bash sandbox has its own network); expose: a port already listening on the host; \
      list, check (fetch from the host), unexpose (stops a served cmd). public=true uses the tunnel adapter.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["serve", "expose", "unexpose", "list", "check"]},
        "cmd": {"type": "string"}, "dir": {"type": "string"}, "port": {"type": "integer"}, "label": {"type": "string"}, "public": {"type": "boolean"}, "path": {"type": "string", "description": "check: path on the server, e.g. /index.html"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
