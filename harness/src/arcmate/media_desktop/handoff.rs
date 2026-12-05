//! Items 20 + 76: handing the screen to the user for a login without saved credentials, a 2FA code, a payment
//! entry or a human check the agent must not solve. Same flow as a Teammate `share_desktop(request_input)`: the agent
//! starts a handoff, the user gets a link (posted to the user channel) to a page with the live screen (MJPEG from the
//! virtual desktop, or the browser session's last screenshot), can click and type into it, and presses Done with an
//! optional note. Done wakes the agent with a `handoff_done` mail; `wait` also blocks (bounded) until then.
//! Each handoff has its own random key in its URL; the key also unlocks that display's stream and input.

use super::host::{self, HostState};
use super::{i, opt, out, s, Cx, Spec};
use super::super::ext::Args;
use hyper::body::Incoming;
use hyper::{Request, Response};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const KINDS: &[&str] = &["login", "2fa", "payment", "captcha", "confirm", "other"];

fn dir(root: &Path) -> PathBuf {
    root.join("handoffs")
}

pub fn load(root: &Path, id: &str) -> Option<Value> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    std::fs::read(dir(root).join(format!("{id}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn save(root: &Path, h: &Value) {
    let id = h["id"].as_str().unwrap_or("x");
    let _ = super::write_private(&dir(root).join(format!("{id}.json")), serde_json::to_vec_pretty(h).unwrap().as_slice());
}

/// The waker of each live handoff (the agent context to mail on Done).
fn wakers() -> &'static Mutex<HashMap<String, Cx>> {
    static W: OnceLock<Mutex<HashMap<String, Cx>>> = OnceLock::new();
    W.get_or_init(Default::default)
}

/// Whether `key` unlocks `display` (a pending handoff on that display).
pub fn key_allows(root: &Path, key: &str, display: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(dir(root)) else { return false };
    rd.flatten().filter_map(|e| std::fs::read(e.path()).ok()).filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
        .any(|h| h["key"] == key && h["status"] == "pending" && h["display"].as_str() == Some(display))
}

pub fn start(st: &HostState, cx: Option<&Cx>, kind: &str, reason: &str, display: Option<&str>, shot: Option<&str>) -> Value {
    let id = super::rand_token()[..12].to_string();
    let key = super::rand_token();
    let kind = if KINDS.contains(&kind) { kind } else { "other" };
    let h = json!({"id": id, "key": key, "kind": kind, "reason": reason, "display": display, "screenshot": shot,
                   "status": "pending", "created": super::now_s(), "session": cx.map(|c| c.session.clone())});
    save(&st.root, &h);
    let url = format!("{}/handoff/{id}?k={key}", st.base());
    if let Some(cx) = cx {
        wakers().lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(id.clone(), cx.clone());
        let what = match kind {
            "login" => "sign in", "2fa" => "enter the verification code", "payment" => "enter the payment details",
            "captcha" => "complete the human check", _ => "take over",
        };
        cx.post("handoff", &format!("Please {what} here: {url}\n{reason}\nPress Done on that page when finished."));
    }
    json!({"id": id, "url": url, "status": "pending"})
}

pub fn finish(root: &Path, id: &str, status: &str, note: &str) -> bool {
    let Some(mut h) = load(root, id) else { return false };
    if h["status"] != "pending" {
        return false;
    }
    h["status"] = json!(status);
    h["note"] = json!(note.chars().take(500).collect::<String>());
    h["finished"] = json!(super::now_s());
    save(root, &h);
    if let Some(cx) = wakers().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(id) {
        cx.wake("handoff_done", &format!("handoff {id} ({}) {status}. User note: {note}", h["kind"].as_str().unwrap_or("")));
    }
    true
}

pub async fn wait(root: &Path, id: &str, timeout: Duration) -> Value {
    let t0 = Instant::now();
    loop {
        match load(root, id) {
            None => return json!({"error": "no such handoff"}),
            Some(h) if h["status"] != "pending" => return json!({"id": id, "status": h["status"], "note": h["note"]}),
            _ => {}
        }
        if t0.elapsed() >= timeout {
            return json!({"id": id, "status": "pending", "note": "still with the user; end your turn, a handoff_done mail wakes you"});
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
}

fn page(h: &Value, key: &str) -> String {
    let id = h["id"].as_str().unwrap_or("");
    let view = if let Some(d) = h["display"].as_str() {
        format!(r#"<img id="scr" src="/desktop/{d}/stream?k={key}" style="max-width:100%;border:1px solid #ccc;cursor:crosshair">
<div><input id="t" placeholder="type text" size="40"><button onclick="send({{action:'type',text:t.value}});t.value=''">Type</button>
<button onclick="send({{action:'key',key:'Return'}})">Enter</button><button onclick="send({{action:'key',key:'Tab'}})">Tab</button>
<button onclick="send({{action:'key',key:'BackSpace'}})">Backspace</button></div>
<script>
const scr=document.getElementById('scr');
function send(b){{fetch('/desktop/{d}/input?k={key}',{{method:'POST',body:JSON.stringify(b)}})}}
scr.onclick=e=>{{const r=scr.getBoundingClientRect();send({{action:'click',x:Math.round((e.clientX-r.left)*scr.naturalWidth/r.width),y:Math.round((e.clientY-r.top)*scr.naturalHeight/r.height)}})}};
</script>"#)
    } else if h["screenshot"].is_string() {
        format!(r#"<img src="/handoff/{id}/shot?k={key}" style="max-width:100%;border:1px solid #ccc">"#)
    } else {
        String::new()
    };
    let reason = html_escape::encode_text(h["reason"].as_str().unwrap_or("")).to_string();
    let status = h["status"].as_str().unwrap_or("");
    format!(r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>ArcMate handoff</title>
<style>body{{font-family:system-ui,sans-serif;margin:16px;color:#111;background:#fff}}button{{margin:4px;padding:6px 12px}}</style></head><body>
<h2>ArcMate needs you: {kind}</h2><p>{reason}</p><p>Status: <b id="st">{status}</b></p>{view}
<form method="post" action="/handoff/{id}/done?k={key}"><input name="note" placeholder="note for ArcMate (optional)" size="40">
<button type="submit">Done, hand back</button></form>
<form method="post" action="/handoff/{id}/cancel?k={key}"><button type="submit">I can't do this</button></form></body></html>"#,
            kind = h["kind"].as_str().unwrap_or(""))
}

pub async fn http(st: &HostState, req: Request<Incoming>, id: &str, sub: &str, q: &HashMap<String, String>) -> Response<host::Body> {
    let Some(h) = load(&st.root, id) else { return host::resp(404, "text/plain", "no such handoff") };
    let key = q.get("k").cloned().unwrap_or_default();
    if key.is_empty() || h["key"] != key.as_str() {
        return host::resp(403, "text/plain", "bad key");
    }
    match sub {
        "" => host::resp(200, "text/html; charset=utf-8", page(&h, &key)),
        "shot" => match h["screenshot"].as_str().and_then(|p| std::fs::read(p).ok()) {
            Some(b) => host::resp(200, "image/png", b),
            None => host::resp(404, "text/plain", "no screenshot"),
        },
        "done" | "cancel" => {
            let body = host::body_bytes(req).await;
            let form = String::from_utf8_lossy(&body).to_string();
            let note = form.split('&').find_map(|kv| kv.strip_prefix("note=")).map(|v| host::unquote(&v.replace('+', " "))).unwrap_or_default();
            let ok = finish(&st.root, id, if sub == "done" { "done" } else { "declined" }, &note);
            host::resp(200, "text/html; charset=utf-8", format!("<!doctype html><p>{}</p>", if ok { "Thanks, ArcMate continues now." } else { "This handoff is already closed." }))
        }
        _ => host::resp(404, "text/plain", "not found"),
    }
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let st = host::for_cx(&cx).await?;
    let id = s(&a, "id");
    let r = match s(&a, "action").as_str() {
        "start" | "" => {
            let display = opt(&a, "display").or_else(|| super::desktop::active_display(&cx.home));
            let shot = opt(&a, "screenshot").map(|p| cx.path(&p).display().to_string());
            start(&st, Some(&cx), &s(&a, "kind"), &s(&a, "reason"), display.as_deref(), shot.as_deref())
        }
        "wait" => wait(&st.root, &id, Duration::from_secs(i(&a, "timeout_s").unwrap_or(120).clamp(1, 600) as u64)).await,
        "status" => load(&st.root, &id).map(|h| json!({"id": id, "status": h["status"], "note": h["note"], "kind": h["kind"]}))
            .unwrap_or(json!({"error": "no such handoff"})),
        "cancel" => json!({"ok": finish(&st.root, &id, "cancelled", "cancelled by the agent")}),
        o => return Err(format!("unknown action {o}")),
    };
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("handoff", "desktop", "Hand the screen to the user (login without saved credentials, 2FA, payment entry, unsolvable human check). \
      They get a live link; Done wakes you with a handoff_done mail. wait blocks up to timeout_s.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["start", "wait", "status", "cancel"]},
        "kind": {"type": "string", "enum": KINDS}, "reason": {"type": "string"}, "id": {"type": "string"},
        "display": {"type": "string", "description": "X display like :99 (default: the active virtual desktop)"},
        "screenshot": {"type": "string"}, "timeout_s": {"type": "integer"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
