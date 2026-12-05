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
    c.arg("-c").arg(&cmd).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(false);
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
        "unexpose" => {
            let port = i(&a, "port").unwrap_or(0) as u16;
            let had = st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&port).is_some();
            save(&st);
            json!({"ok": had})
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
            let port = i(&a, "port").unwrap_or(0) as u16;
            let url = opt(&a, "path").unwrap_or_else(|| "/".into());
            let r = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?
                .get(format!("{}/p/{port}{url}", st.base())).send().await;
            match r {
                Ok(r) => json!({"status": r.status().as_u16(), "body_start": r.text().await.unwrap_or_default().chars().take(300).collect::<String>()}),
                Err(e) => json!({"error": e.to_string()}),
            }
        }
        o => return Err(format!("unknown action {o}")),
    };
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("port_expose", "web", "Expose a local server port (started with bash) at a preview URL; list, check, unexpose. public=true uses the tunnel adapter.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["expose", "unexpose", "list", "check"]},
        "port": {"type": "integer"}, "label": {"type": "string"}, "public": {"type": "boolean"}, "path": {"type": "string"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
