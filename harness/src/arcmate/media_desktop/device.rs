//! Item 27: device tools for the user's phone (the Teammate android device tools: alarm, reminder, calendar, call,
//! SMS, open app/URL, notification, screenshot, tap/swipe/type). Routing rule (policy 17): phone actions go here,
//! never to the sandbox. One `DeviceBackend` trait, two working backends, picked in this order:
//!  1. `relay`: the ArcMate phone app paired to the area host (relay.rs channel `phone`); it executes each action
//!     with the platform APIs (AlarmClock intents, CalendarContract, SmsManager...) and answers `{ok, result}`.
//!  2. `adb`: an Android device over ADB (`adb devices` shows it): intents via `am start`, input via `input`,
//!     screenshots via `screencap`.
//!
//! Actions that reach other people or change the user's schedule (call, sms, alarm, reminder, calendar_event) ask
//! the user first (confirmation gate), unless `extensions.media_desktop.phone_confirm` is false.

use super::host;
use super::{b, i, img_marker, opt, out, s, which, Cx, Spec};
use super::super::ext::Args;
use base64::Engine;
use serde_json::{json, Value};
use std::process::Command;
use std::time::Duration;

pub const CH: &str = "phone";
pub const ACTIONS: &[&str] = &["status", "pair", "alarm", "reminder", "calendar_event", "call", "sms", "open_url", "open_app", "notify",
    "screenshot", "tap", "swipe", "type", "key", "location"];
pub const CONSEQUENTIAL: &[&str] = &["alarm", "reminder", "calendar_event", "call", "sms"];

/// `adb` argument lists for one action (None = the backend can't do it).
pub fn adb_args(action: &str, a: &Args) -> Option<Vec<String>> {
    let v = |x: &[&str]| Some(x.iter().map(|s| s.to_string()).collect::<Vec<String>>());
    let st = |k: &str| s(a, k);
    match action {
        "alarm" => {
            let (h, m) = parse_hm(&st("when"))?;
            let mut x = vec!["shell".to_string(), "am".into(), "start".into(), "-a".into(), "android.intent.action.SET_ALARM".into(),
                             "--ei".into(), "android.intent.extra.alarm.HOUR".into(), h.to_string(), "--ei".into(),
                             "android.intent.extra.alarm.MINUTES".into(), m.to_string(), "--ez".into(), "android.intent.extra.alarm.SKIP_UI".into(), "true".into()];
            if !st("title").is_empty() {
                x.extend(["--es".into(), "android.intent.extra.alarm.MESSAGE".into(), shell_quote(&st("title"))]);
            }
            Some(x)
        }
        "calendar_event" | "reminder" => v(&["shell", "am", "start", "-a", "android.intent.action.INSERT", "-d", "content://com.android.calendar/events",
                                             "--es", "title", &shell_quote(&st("title")), "--es", "description", &shell_quote(&st("text"))]),
        "call" => v(&["shell", "am", "start", "-a", "android.intent.action.CALL", "-d", &format!("tel:{}", digits(&st("to")))]),
        "sms" => v(&["shell", "am", "start", "-a", "android.intent.action.SENDTO", "-d", &format!("smsto:{}", digits(&st("to"))),
                     "--es", "sms_body", &shell_quote(&st("text"))]),
        "open_url" => v(&["shell", "am", "start", "-a", "android.intent.action.VIEW", "-d", &shell_quote(&st("url"))]),
        "open_app" => v(&["shell", "monkey", "-p", &st("package"), "-c", "android.intent.category.LAUNCHER", "1"]),
        "tap" => v(&["shell", "input", "tap", &i(a, "x")?.to_string(), &i(a, "y")?.to_string()]),
        "swipe" => v(&["shell", "input", "swipe", &i(a, "x")?.to_string(), &i(a, "y")?.to_string(), &i(a, "x2")?.to_string(), &i(a, "y2")?.to_string(), "300"]),
        "type" => v(&["shell", "input", "text", &st("text").replace(' ', "%s")]),
        "key" => v(&["shell", "input", "keyevent", &st("key")]),
        "notify" => v(&["shell", "cmd", "notification", "post", "-S", "bigtext", "-t", &shell_quote(&st("title")), "arcmate", &shell_quote(&st("text"))]),
        "screenshot" => v(&["exec-out", "screencap", "-p"]),
        _ => None,
    }
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect()
}

/// "07:30", "7:30 pm", "19:05" -> (h, m)
pub fn parse_hm(w: &str) -> Option<(u32, u32)> {
    let l = w.trim().to_lowercase();
    let pm = l.ends_with("pm");
    let am = l.ends_with("am");
    let core = l.trim_end_matches("pm").trim_end_matches("am").trim();
    let core = core.rsplit(['t', ' ']).next().unwrap_or(core);
    let mut it = core.split(':');
    let mut h: u32 = it.next()?.trim().parse().ok()?;
    let m: u32 = it.next().map(|x| x.trim().get(..2).unwrap_or(x.trim()).parse().unwrap_or(0)).unwrap_or(0);
    if pm && h < 12 {
        h += 12;
    }
    if am && h == 12 {
        h = 0;
    }
    (h < 24 && m < 60).then_some((h, m))
}

pub fn adb_device() -> Option<String> {
    if !which("adb") {
        return None;
    }
    let mut c = Command::new("adb");
    c.arg("devices");
    let o = super::providers::run_timeout(c, Duration::from_secs(15)).ok()?;
    String::from_utf8_lossy(&o.stdout).lines().skip(1).find(|l| l.ends_with("\tdevice")).map(|l| l.split('\t').next().unwrap_or("").to_string())
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let st = host::for_cx(&cx).await?;
    let action = s(&a, "action");
    if !ACTIONS.contains(&action.as_str()) {
        return Err(format!("unknown action {action}"));
    }
    let relay = st.hub.online(CH);
    let adb = if relay { None } else { tokio::task::spawn_blocking(adb_device).await.ok().flatten() };
    match action.as_str() {
        "status" => return Ok(out(json!({"relay_phone": relay, "phone": st.hub.hello_info(CH), "adb_device": adb}))),
        "pair" => {
            let tok = host::channel_token_opt(&st.root, CH, b(&a, "rotate"));
            let page = cx.workdir.join("phone-pairing.txt");
            std::fs::write(&page, format!("ArcMate phone pairing\nhost: {}\nchannel: {CH}\ntoken: {tok}\nprotocol: GET /relay/phone/poll?t=TOKEN, POST /relay/phone/result?t=TOKEN\n", st.base()))
                .map_err(|e| e.to_string())?;
            return Ok(out(json!({"host": st.base(), "pairing_file": page.display().to_string(),
                                 "note": "give this file to the user (it holds the pairing token); do not paste the token in chat"})));
        }
        _ => {}
    }
    if relay.then_some(()).is_none() && adb.is_none() {
        return Err("no phone is connected: pair the ArcMate phone app (phone action=pair) or connect an Android device over adb".into());
    }
    let confirm_on = cx.cfg.get("phone_confirm").and_then(Value::as_bool).unwrap_or(true);
    if confirm_on && CONSEQUENTIAL.contains(&action.as_str()) {
        let what = format!("phone {action}: {}", [s(&a, "to"), s(&a, "when"), s(&a, "title"), s(&a, "text")].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" / "));
        if !cx.confirm(&format!("phone_{action}"), &what).await {
            return Ok("[denied] the user did not approve this phone action".into());
        }
    }
    if relay {
        let mut args = a.clone();
        args.remove("action");
        let v = st.hub.call(CH, &action, Value::Object(args), Duration::from_secs(i(&a, "timeout_s").unwrap_or(45).clamp(5, 180) as u64)).await?;
        if action == "screenshot" {
            if let Some(b64) = v["png_b64"].as_str() {
                return save_shot(&cx, &base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?);
            }
        }
        return Ok(out(json!({"ok": true, "backend": "relay", "result": v})));
    }
    let serial = adb.unwrap();
    let args = adb_args(&action, &a).ok_or(format!("{action} is not available over adb (needs the ArcMate phone app)"))?;
    let o = tokio::task::spawn_blocking(move || {
        let mut c = Command::new("adb");
        c.arg("-s").arg(&serial).args(&args);
        super::providers::run_timeout(c, Duration::from_secs(60))
    }).await.map_err(|e| e.to_string())??;
    if !o.status.success() {
        return Err(format!("adb failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    if action == "screenshot" {
        return save_shot(&cx, &o.stdout);
    }
    Ok(out(json!({"ok": true, "backend": "adb", "out": String::from_utf8_lossy(&o.stdout).chars().take(300).collect::<String>()})))
}

fn save_shot(cx: &Cx, png: &[u8]) -> Result<String, String> {
    let p = cx.workdir.join(".screens").join(format!("phone-{}.png", super::now_s()));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, png).map_err(|e| e.to_string())?;
    Ok(if cx.vision { format!("phone screenshot {}\n{}", p.display(), img_marker(&p)) } else { format!("phone screenshot saved {}", p.display()) })
}

pub fn spec() -> Spec {
    let _ = opt;
    ("phone", "device", "The user's phone (paired ArcMate app or adb): status, pair, alarm when, reminder/calendar_event title when, call to, sms to text, \
      open_url, open_app package, notify, screenshot, tap/swipe x y, type, key, location. Calls/SMS/alarms/calendar ask the user first.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ACTIONS}, "when": {"type": "string"}, "title": {"type": "string"},
        "text": {"type": "string"}, "to": {"type": "string"}, "url": {"type": "string"}, "package": {"type": "string"}, "key": {"type": "string"},
        "x": {"type": "integer"}, "y": {"type": "integer"}, "x2": {"type": "integer"}, "y2": {"type": "integer"}, "rotate": {"type": "boolean"}},
        "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
