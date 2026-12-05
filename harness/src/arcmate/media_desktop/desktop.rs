//! Item 20: desktop use on a virtual X display (Xvfb + xdotool + ImageMagick `import` screenshots), modeled on the
//! computer-use action set (screenshot, click, double_click, right_click, move, drag, type, key, scroll, cursor) the
//! harness's Windows `computer` tool already follows. Screenshots are scaled to at most 1280 px wide and click
//! coordinates are scaled back (same rule as tools/desktop.rs). Vision models get the screenshot image; others get
//! the window list and the focused window title as a text fallback.
//! Screen share: `share` returns a view-only MJPEG URL (`/desktop/<display>/stream?k=<share key>`); a handoff key
//! also allows input. State (display, pid, scale, share key) is in `<home>/desktop.json`.

use super::host::{self, HostState};
use super::{b, i, img_marker, opt, out, s, which, Cx, Spec};
use super::super::ext::Args;
use bytes::Bytes;
use hyper::body::Incoming;
use hyper::{Request, Response};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use super::providers::run_timeout;
use std::time::Duration;

pub const MAX_W: u32 = 1280;

fn state_path(home: &Path) -> PathBuf {
    home.join("desktop.json")
}

pub fn state(home: &Path) -> Value {
    std::fs::read(state_path(home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}))
}

fn save_state(home: &Path, v: &Value) {
    let _ = super::write_private(&state_path(home), serde_json::to_vec_pretty(v).unwrap().as_slice());
}

fn pid_alive(pid: i64) -> bool {
    pid > 0 && Path::new(&format!("/proc/{pid}")).exists()
}

/// The running virtual display, if any.
pub fn active_display(home: &Path) -> Option<String> {
    let st = state(home);
    let d = st["display"].as_str()?.to_string();
    (pid_alive(st["pid"].as_i64().unwrap_or(0)) || display_up(&d)).then_some(d)
}

pub fn display_up(d: &str) -> bool {
    let probe = |p: &str, a: &[&str]| {
        let mut c = Command::new(p);
        c.env("DISPLAY", d).args(a);
        run_timeout(c, Duration::from_secs(5)).map(|o| o.status.success()).unwrap_or(false)
    };
    probe("xdpyinfo", &[])
        || Path::new(&format!("/tmp/.X11-unix/X{}", d.trim_start_matches(':'))).exists() && which("xdotool")
            && probe("xdotool", &["getmouselocation"])
}

pub fn start_xvfb(home: &Path, w: i64, h: i64) -> Result<String, String> {
    if let Some(d) = active_display(home) {
        return Ok(d);
    }
    if !which("Xvfb") {
        return Err("Xvfb is not installed (apt install xvfb xdotool imagemagick)".into());
    }
    let n = (99..140).find(|n| !Path::new(&format!("/tmp/.X11-unix/X{n}")).exists() && !Path::new(&format!("/tmp/.X{n}-lock")).exists())
        .ok_or("no free display number")?;
    let d = format!(":{n}");
    let mut c = Command::new("setsid");
    c.env(crate::arcmate::hygiene::KEEP_ENV, "1").args(["Xvfb", &d, "-screen", "0", &format!("{w}x{h}x24"), "-nolisten", "tcp", "-ac"])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let child = c.spawn().map_err(|e| format!("cannot start Xvfb: {e}"))?;
    for _ in 0..50 {
        if Path::new(&format!("/tmp/.X11-unix/X{n}")).exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut st = state(home);
    st["display"] = json!(d);
    st["pid"] = json!(child.id());
    st["size"] = json!([w, h]);
    save_state(home, &st);
    Ok(d)
}

pub fn stop(home: &Path) -> bool {
    let st = state(home);
    let pid = st["pid"].as_i64().unwrap_or(0);
    let alive = pid_alive(pid);
    if alive {
        let _ = Command::new("kill").arg(pid.to_string()).status();
    }
    save_state(home, &json!({}));
    alive
}

/// Raw PNG/JPEG of the whole screen.
pub fn capture(d: &str, fmt: &str) -> Result<Vec<u8>, String> {
    let mut c = Command::new("import");
    c.env("DISPLAY", d).args(["-window", "root", &format!("{fmt}:-")]);
    let o = run_timeout(c, Duration::from_secs(30))
        .map_err(|e| format!("ImageMagick import is needed: {e}"))?;
    if !o.status.success() || o.stdout.is_empty() {
        return Err(format!("screenshot failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(o.stdout)
}

/// Screenshot scaled to <= MAX_W; returns (png, scale = real px per screenshot px).
pub fn screenshot(d: &str) -> Result<(Vec<u8>, f64, u32, u32), String> {
    let raw = capture(d, "png")?;
    let im = image::load_from_memory(&raw).map_err(|e| e.to_string())?;
    let (w, h) = (im.width(), im.height());
    if w <= MAX_W {
        return Ok((raw, 1.0, w, h));
    }
    let scale = w as f64 / MAX_W as f64;
    let nh = (h as f64 / scale).round() as u32;
    let small = im.resize_exact(MAX_W, nh, image::imageops::FilterType::Triangle);
    let mut buf = std::io::Cursor::new(vec![]);
    small.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok((buf.into_inner(), scale, MAX_W, nh))
}

pub fn xdo(d: &str, args: &[String]) -> Result<String, String> {
    let mut c = Command::new("xdotool");
    c.env("DISPLAY", d).args(args);
    let o = run_timeout(c, Duration::from_secs(60)).map_err(|e| format!("xdotool is needed: {e}"))?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn windows(d: &str) -> Vec<String> {
    let ids = xdo(d, &["search".into(), "--onlyvisible".into(), "--name".into(), ".".into()]).unwrap_or_default();
    ids.lines().take(20).filter_map(|id| xdo(d, &["getwindowname".into(), id.into()]).ok()).filter(|n| !n.is_empty()).collect()
}

/// One input action. `scale` maps screenshot coordinates back to screen pixels.
pub fn act(d: &str, action: &str, a: &Args, scale: f64) -> Result<String, String> {
    let xy = |kx: &str, ky: &str| -> Result<(String, String), String> {
        let x = i(a, kx).ok_or(format!("{kx} is required"))?;
        let y = i(a, ky).ok_or(format!("{ky} is required"))?;
        Ok((((x as f64) * scale).round().to_string(), ((y as f64) * scale).round().to_string()))
    };
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    match action {
        "click" | "double_click" | "right_click" | "middle_click" => {
            let (x, y) = xy("x", "y")?;
            let (btn, rep) = match action { "right_click" => ("3", "1"), "middle_click" => ("2", "1"), "double_click" => ("1", "2"), _ => ("1", "1") };
            xdo(d, &v(&["mousemove", "--sync", &x, &y, "click", "--repeat", rep, btn]))?;
        }
        "move" => {
            let (x, y) = xy("x", "y")?;
            xdo(d, &v(&["mousemove", "--sync", &x, &y]))?;
        }
        "drag" => {
            let (x, y) = xy("x", "y")?;
            let (x2, y2) = xy("x2", "y2")?;
            xdo(d, &v(&["mousemove", "--sync", &x, &y, "mousedown", "1", "mousemove", "--sync", &x2, &y2, "mouseup", "1"]))?;
        }
        "type" => {
            xdo(d, &v(&["type", "--delay", "12", "--", &s(a, "text")]))?;
        }
        "key" => {
            let k = s(a, "key");
            let k = if k.is_empty() { s(a, "text") } else { k };
            xdo(d, &v(&["key", "--", &k]))?;
        }
        "scroll" => {
            if let (Some(_), Some(_)) = (i(a, "x"), i(a, "y")) {
                let (x, y) = xy("x", "y")?;
                xdo(d, &v(&["mousemove", "--sync", &x, &y]))?;
            }
            let amt = i(a, "amount").unwrap_or(3).clamp(1, 30).to_string();
            let btn = match s(a, "direction").as_str() { "up" => "4", "left" => "6", "right" => "7", _ => "5" };
            xdo(d, &v(&["click", "--repeat", &amt, btn]))?;
        }
        "cursor" => {
            let loc = xdo(d, &v(&["getmouselocation"]))?;
            return Ok(loc);
        }
        o => return Err(format!("unknown action {o}")),
    }
    Ok("ok".into())
}

pub async fn http(st: &HostState, req: Request<Incoming>, display: &str, sub: &str, q: &HashMap<String, String>) -> Response<host::Body> {
    let k = q.get("k").map(String::as_str).unwrap_or("");
    let dst = state(&st.root);
    let view_ok = (!k.is_empty() && dst["share_key"] == k && dst["display"] == display) || q.get("t").map(|t| *t == st.token).unwrap_or(false);
    let input_ok = super::handoff::key_allows(&st.root, k, display) || q.get("t").map(|t| *t == st.token).unwrap_or(false);
    if !(view_ok || input_ok) {
        return host::resp(403, "text/plain", "bad key");
    }
    let d = display.to_string();
    match sub {
        "shot" => match tokio::task::spawn_blocking(move || capture(&d, "png")).await {
            Ok(Ok(b)) => host::resp(200, "image/png", b),
            _ => host::resp(500, "text/plain", "capture failed"),
        },
        "stream" => {
            let (tx, rx) = tokio::sync::mpsc::channel::<Bytes>(2);
            let fps = q.get("fps").and_then(|f| f.parse::<u64>().ok()).unwrap_or(3).clamp(1, 10);
            tokio::spawn(async move {
                loop {
                    let d2 = d.clone();
                    let Ok(Ok(jpg)) = tokio::task::spawn_blocking(move || capture(&d2, "jpeg")).await else { break };
                    let mut part = format!("--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", jpg.len()).into_bytes();
                    part.extend_from_slice(&jpg);
                    part.extend_from_slice(b"\r\n");
                    if tx.send(Bytes::from(part)).await.is_err() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(1000 / fps)).await;
                }
            });
            Response::builder().status(200).header("content-type", "multipart/x-mixed-replace; boundary=frame")
                .header("cache-control", "no-store").body(host::stream_body(rx)).unwrap()
        }
        "input" => {
            if !input_ok {
                return host::resp(403, "text/plain", "view-only link");
            }
            let body = host::body_bytes(req).await;
            let a: Args = serde_json::from_slice(&body).unwrap_or_default();
            let action = s(&a, "action");
            match tokio::task::spawn_blocking(move || act(&d, &action, &a, 1.0)).await {
                Ok(Ok(r)) => host::jresp(200, json!({"ok": true, "r": r})),
                Ok(Err(e)) => host::jresp(400, json!({"error": e})),
                Err(e) => host::jresp(500, json!({"error": e.to_string()})),
            }
        }
        _ => host::resp(404, "text/plain", "not found"),
    }
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let home = cx.home.clone();
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let action = s(&a, "action");
    let disp = || opt(&a, "display").or_else(|| active_display(&home));
    let r = match action.as_str() {
        "start" => {
            let d = start_xvfb(&home, i(&a, "width").unwrap_or(1280), i(&a, "height").unwrap_or(800))?;
            json!({"ok": true, "display": d})
        }
        "stop" => json!({"ok": stop(&home)}),
        "launch" => {
            let d = match disp() { Some(d) => d, None => start_xvfb(&home, 1280, 800)? };
            let cmd = s(&a, "cmd");
            let log = home.join("launch.log");
            let lf = std::fs::File::create(&log).map_err(|e| e.to_string())?;
            let ch = Command::new("setsid").args(["sh", "-c", &cmd]).env("DISPLAY", &d).env(crate::arcmate::hygiene::KEEP_ENV, "1").current_dir(&cx.workdir)
                .stdin(std::process::Stdio::null()).stdout(lf.try_clone().map_err(|e| e.to_string())?).stderr(lf)
                .spawn().map_err(|e| e.to_string())?;
            json!({"ok": true, "display": d, "pid": ch.id()})
        }
        "share" => {
            let d = disp().ok_or("no virtual desktop; action=start first")?;
            let st = host::for_cx(&cx).await?;
            let mut ds = state(&home);
            if !ds["share_key"].is_string() || b(&a, "rotate") {
                ds["share_key"] = json!(super::rand_token());
            }
            save_state(&home, &ds);
            json!({"view_url": format!("{}/desktop/{d}/stream?k={}", st.base(), ds["share_key"].as_str().unwrap()),
                   "note": "view-only live screen; use handoff for the user to take control"})
        }
        "windows" => {
            let d = disp().ok_or("no virtual desktop; action=start first")?;
            json!({"windows": windows(&d)})
        }
        "screenshot" => {
            let d = disp().ok_or("no virtual desktop; action=start first")?;
            return shot(&cx, &home, &d).await;
        }
        other => {
            let d = disp().ok_or("no virtual desktop; action=start first")?;
            let scale = state(&home)["scale"].as_f64().unwrap_or(1.0);
            let (d2, o2, a2) = (d.clone(), other.to_string(), a.clone());
            let r = tokio::task::spawn_blocking(move || act(&d2, &o2, &a2, scale)).await.map_err(|e| e.to_string())??;
            if other == "cursor" {
                return Ok(r);
            }
            if b(&a, "screenshot") {
                tokio::time::sleep(Duration::from_millis(300)).await;
                return shot(&cx, &home, &d).await;
            }
            json!({"ok": true})
        }
    };
    Ok(out(r))
}

async fn shot(cx: &Cx, home: &Path, d: &str) -> Result<String, String> {
    let d2 = d.to_string();
    let (png, scale, w, h) = tokio::task::spawn_blocking(move || screenshot(&d2)).await.map_err(|e| e.to_string())??;
    let mut ds = state(home);
    ds["scale"] = json!(scale);
    save_state(home, &ds);
    let p = cx.workdir.join(".screens").join(format!("screen-{}.png", super::now_s()));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, &png).map_err(|e| e.to_string())?;
    let d3 = d.to_string();
    let wins = tokio::task::spawn_blocking(move || windows(&d3)).await.unwrap_or_default();
    if cx.vision {
        Ok(format!("screenshot {w}x{h} (click in these pixels) {}\n{}\nwindows: {}", p.display(), img_marker(&p), wins.join(" | ")))
    } else {
        Ok(format!("screenshot saved {} ({w}x{h}); this model has no vision. Visible windows: {}", p.display(), wins.join(" | ")))
    }
}

pub fn spec() -> Spec {
    ("computer", "desktop", "Virtual desktop (Xvfb): start, launch cmd, screenshot, click/double_click/right_click/move/drag x y [x2 y2], \
      type text, key (e.g. ctrl+l, Return), scroll direction amount, cursor, windows, share (view-only live URL), stop. \
      Coordinates are screenshot pixels; screenshot=true returns a fresh one after the action.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["start", "stop", "launch", "screenshot", "click", "double_click",
        "right_click", "middle_click", "move", "drag", "type", "key", "scroll", "cursor", "windows", "share"]},
        "x": {"type": "integer"}, "y": {"type": "integer"}, "x2": {"type": "integer"}, "y2": {"type": "integer"},
        "text": {"type": "string"}, "key": {"type": "string"}, "direction": {"type": "string", "enum": ["up", "down", "left", "right"]},
        "amount": {"type": "integer"}, "cmd": {"type": "string"}, "display": {"type": "string"}, "screenshot": {"type": "boolean"},
        "width": {"type": "integer"}, "height": {"type": "integer"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
