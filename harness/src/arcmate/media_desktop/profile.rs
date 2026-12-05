//! Items 75 + 76: a persistent browser session. Each named profile is a Playwright persistent Chromium context
//! (`launchPersistentContext(userDataDir)`, the same mechanism Chrome profiles use), so cookies and logins survive
//! turns and restarts. Downloads land in `<workdir>/downloads/`; `upload` sets files on an `<input type=file>`.
//! Every page result is checked by captcha.rs; `solve_checkbox` makes the single allowed checkbox attempt and
//! `handoff` hands the page to the user (headed sessions on the virtual desktop get live control; headless ones a
//! screenshot). The driver is `profile_driver.js` (JSON lines over stdio), started on first use and kept alive.

use super::{b, i, img_marker, opt, out, s, Cx, Spec};
use super::super::ext::Args;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;

const DRIVER_JS: &str = include_str!("profile_driver.js");
pub const ACTIONS: &[&str] = &["open", "navigate", "snapshot", "click", "type", "upload", "download", "scroll", "back", "screenshot", "cookies",
    "tabs", "switch_tab", "new_tab", "solve_checkbox", "handoff", "close"];

pub struct Driver {
    child: tokio::process::Child,
    stdin: tokio::process::ChildStdin,
    lines: tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    seq: u64,
    pub headed: Option<String>,
}

type Slot = Arc<Mutex<Option<Driver>>>;

fn drivers() -> &'static std::sync::Mutex<HashMap<PathBuf, Slot>> {
    static D: OnceLock<std::sync::Mutex<HashMap<PathBuf, Slot>>> = OnceLock::new();
    D.get_or_init(Default::default)
}

pub fn valid_profile(p: &str) -> bool {
    !p.is_empty() && p.len() <= 40 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn node_env() -> Vec<(String, String)> {
    let mut np = std::env::var("NODE_PATH").unwrap_or_default();
    for d in ["/usr/local/lib/node_modules", "/usr/lib/node_modules"] {
        if Path::new(d).is_dir() {
            np = if np.is_empty() { d.into() } else { format!("{np}:{d}") };
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        let d = format!("{h}/node_modules");
        if Path::new(&d).is_dir() {
            np = if np.is_empty() { d } else { format!("{np}:{d}") };
        }
    }
    vec![("NODE_PATH".into(), np)]
}

async fn spawn(home: &Path, profile: &str, downloads: &Path, display: Option<&str>) -> Result<Driver, String> {
    let js = home.join("profile_driver.js");
    if std::fs::read_to_string(&js).ok().as_deref() != Some(DRIVER_JS) {
        std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
        std::fs::write(&js, DRIVER_JS).map_err(|e| e.to_string())?;
    }
    let udd = home.join("browser").join(profile).join("user-data");
    let mut c = tokio::process::Command::new("node");
    c.arg(&js).env(crate::arcmate::hygiene::KEEP_ENV, "1").env("ARCMATE_PROFILE_DIR", &udd).env("ARCMATE_DOWNLOADS", downloads)
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).kill_on_drop(true);
    for (k, v) in node_env() {
        c.env(k, v);
    }
    if let Some(d) = display {
        c.env("ARCMATE_HEADED", "1").env("DISPLAY", d);
    }
    let mut child = c.spawn().map_err(|e| format!("cannot start node for the browser: {e}"))?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let lines = BufReader::new(child.stdout.take().ok_or("no stdout")?).lines();
    Ok(Driver { child, stdin, lines, seq: 0, headed: display.map(String::from) })
}

impl Driver {
    pub async fn call(&mut self, mut req: Value, timeout: Duration) -> Result<Value, String> {
        self.seq += 1;
        req["id"] = json!(self.seq);
        let line = format!("{}\n", req);
        self.stdin.write_all(line.as_bytes()).await.map_err(|e| format!("browser driver gone: {e}"))?;
        self.stdin.flush().await.map_err(|e| e.to_string())?;
        let fut = async {
            while let Ok(Some(l)) = self.lines.next_line().await {
                if let Ok(v) = serde_json::from_str::<Value>(&l) {
                    if v["id"] == self.seq {
                        return Ok(v);
                    }
                }
            }
            Err("browser driver exited".to_string())
        };
        let v = tokio::time::timeout(timeout, fut).await.map_err(|_| "browser timed out".to_string())??;
        if v["ok"].as_bool() == Some(true) {
            Ok(v)
        } else {
            Err(v["error"].as_str().unwrap_or("browser error").to_string())
        }
    }
}

/// One call on profile `profile` (driver started or restarted as needed).
pub async fn call(home: &Path, profile: &str, downloads: &Path, display: Option<&str>, req: Value, timeout: Duration) -> Result<Value, String> {
    let key = home.join("browser").join(profile);
    let slot = drivers().lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(key).or_default().clone();
    let mut g = slot.lock().await;
    let restart = match g.as_mut() {
        None => true,
        Some(d) => d.child.try_wait().ok().flatten().is_some() || (display.is_some() && d.headed.as_deref() != display),
    };
    if restart {
        if let Some(mut d) = g.take() {
            let _ = d.call(json!({"action": "quit"}), Duration::from_secs(5)).await;
            let _ = d.child.kill().await;
        }
        *g = Some(spawn(home, profile, downloads, display).await?);
    }
    let r = g.as_mut().unwrap().call(req.clone(), timeout).await;
    if req["action"] == "quit" {
        if let Some(mut d) = g.take() {
            let _ = tokio::time::timeout(Duration::from_secs(5), d.child.wait()).await;
        }
    }
    r
}

pub async fn close(home: &Path, profile: &str) -> bool {
    let key = home.join("browser").join(profile);
    let slot = drivers().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key).cloned();
    let Some(slot) = slot else { return false };
    let mut g = slot.lock().await;
    if let Some(mut d) = g.take() {
        let _ = d.call(json!({"action": "quit"}), Duration::from_secs(10)).await;
        let _ = tokio::time::timeout(Duration::from_secs(5), d.child.wait()).await;
        return true;
    }
    false
}

fn save_png(cx: &Cx, b64: &str) -> Result<PathBuf, String> {
    let png = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
    let p = cx.workdir.join(".screens").join(format!("browser-{}-{}.png", super::now_s(), &super::rand_token()[..4]));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, png).map_err(|e| e.to_string())?;
    Ok(p)
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let profile = opt(&a, "profile").unwrap_or_else(|| "default".into());
    if !valid_profile(&profile) {
        return Err("profile: letters, digits, - and _".into());
    }
    let action = s(&a, "action");
    if !ACTIONS.contains(&action.as_str()) {
        return Err(format!("unknown action {action}"));
    }
    let downloads = cx.workdir.join("downloads");
    let home = cx.home.clone();
    if action == "close" {
        return Ok(out(json!({"closed": close(&home, &profile).await})));
    }
    let display = if b(&a, "headed") {
        Some(match super::desktop::active_display(&home) { Some(d) => d, None => super::desktop::start_xvfb(&home, 1280, 800)? })
    } else {
        None
    };
    let timeout = Duration::from_millis(i(&a, "timeout_ms").unwrap_or(30_000).clamp(1000, 120_000) as u64 + 5000);
    if action == "handoff" {
        let shot = call(&home, &profile, &downloads, display.as_deref(), json!({"action": "screenshot"}), timeout).await?;
        let p = save_png(&cx, shot["png_b64"].as_str().unwrap_or(""))?;
        let st = super::host::for_cx(&cx).await?;
        let disp = display.clone().or_else(|| {
            // a session started headed earlier keeps its display
            let key = home.join("browser").join(&profile);
            drivers().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key).and_then(|s| s.try_lock().ok().and_then(|g| g.as_ref().and_then(|d| d.headed.clone())))
        });
        let r = super::handoff::start(&st, Some(&cx), &opt(&a, "kind").unwrap_or_else(|| "login".into()), &s(&a, "reason"), disp.as_deref(),
                                      Some(&p.display().to_string()));
        return Ok(out(r));
    }
    let mut req = Value::Object(a.clone());
    req.as_object_mut().unwrap().remove("profile");
    if action == "upload" {
        let files: Vec<String> = match a.get("files") {
            Some(Value::Array(v)) => v.iter().filter_map(|x| x.as_str()).map(|x| cx.path(x).display().to_string()).collect(),
            Some(Value::String(x)) => vec![cx.path(x).display().to_string()],
            _ => vec![],
        };
        if files.is_empty() || files.iter().any(|f| !Path::new(f).is_file()) {
            return Err("files: existing file paths are required".into());
        }
        req["files"] = json!(files);
    }
    let mut v = call(&home, &profile, &downloads, display.as_deref(), req, timeout).await?;
    if let Some(o) = v.as_object_mut() {
        o.remove("id");
        o.remove("ok");
    }
    if action == "screenshot" {
        let p = save_png(&cx, v["png_b64"].as_str().unwrap_or(""))?;
        return Ok(if cx.vision { format!("screenshot {}\n{}", p.display(), img_marker(&p)) }
                  else { format!("screenshot saved {} (no vision: use snapshot)", p.display()) });
    }
    super::bridge::annotate(&mut v);
    Ok(out(v))
}

pub fn spec() -> Spec {
    ("browser_session", "browser", "Persistent browser profile (cookies/logins survive turns): open/navigate url, snapshot, click ref|selector|text_match, \
      type ref text [submit], upload ref files[], download (ref or url -> downloads/), scroll, back, tabs, screenshot, cookies (counts only), \
      solve_checkbox (one try on a human-check box), handoff (user takes over: login/2FA/payment/captcha), close. headed=true shows it on the virtual desktop.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ACTIONS}, "profile": {"type": "string"}, "url": {"type": "string"},
        "ref": {"type": "string"}, "selector": {"type": "string"}, "text_match": {"type": "string"}, "text": {"type": "string"},
        "submit": {"type": "boolean"}, "files": {"type": "array", "items": {"type": "string"}}, "headed": {"type": "boolean"},
        "kind": {"type": "string"}, "reason": {"type": "string"}, "index": {"type": "integer"}, "dy": {"type": "integer"},
        "full_page": {"type": "boolean"}, "max_text": {"type": "integer"}, "timeout_ms": {"type": "integer"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
