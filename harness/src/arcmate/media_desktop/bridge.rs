//! Item 21: local-browser bridge. The user's own Chrome (their logins) runs the ArcMate extension in `extension/`
//! (MV3 service worker), which long-polls the area host over the relay protocol (relay.rs, channel `browser`) and
//! executes tab actions with chrome.tabs / chrome.scripting. Server side = this tool + host.rs relay routes.
//! `install` writes the unpacked extension with a config.json (host URL + channel token) for "Load unpacked";
//! `pair` shows the host and rotates the token on request. Every page result is checked for human checks / login /
//! 2FA / payment forms (captcha.rs) and carries an advice note.

use super::host;
use super::{b, i, img_marker, opt, out, s, Cx, Spec};
use super::super::ext::Args;
use base64::Engine;
use serde_json::{json, Value};
use std::time::Duration;

pub const CH: &str = "browser";
pub const FILES: &[(&str, &str)] = &[
    ("manifest.json", include_str!("extension/manifest.json")),
    ("background.js", include_str!("extension/background.js")),
    ("popup.html", include_str!("extension/popup.html")),
    ("popup.js", include_str!("extension/popup.js")),
];
const FORWARD: &[&str] = &["tabs", "open", "navigate", "snapshot", "click", "type", "scroll", "back", "close", "screenshot"];

pub fn install(dir: &std::path::Path, base: &str, token: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (n, body) in FILES {
        std::fs::write(dir.join(n), body)?;
    }
    super::write_private(&dir.join("config.json"), json!({"host": base, "token": token}).to_string().as_bytes())
}

/// Add the human-check advice to a page result.
pub fn annotate(v: &mut Value) {
    if !v.is_object() {
        return;
    }
    let frames: Vec<String> = v["frames"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let els = v["elements"].as_array().cloned().unwrap_or_default();
    if let Some(n) = super::captcha::note(&super::captcha::detect(&frames, v["text"].as_str().unwrap_or(""), &els)) {
        v["checks"] = n;
    }
    if let Some(o) = v.as_object_mut() {
        o.remove("frames");
    }
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let st = host::for_cx(&cx).await?;
    let action = s(&a, "action");
    match action.as_str() {
        "status" | "" => {
            return Ok(out(json!({"connected": st.hub.online(CH), "client": st.hub.hello_info(CH)})));
        }
        "pair" | "install" => {
            let tok = host::channel_token_opt(&st.root, CH, b(&a, "rotate"));
            let mut r = json!({"host": st.base(), "connected": st.hub.online(CH)});
            if action == "install" {
                let dir = cx.path(&opt(&a, "dir").unwrap_or_else(|| "arcmate-extension".into()));
                install(&dir, &st.base(), &tok).map_err(|e| e.to_string())?;
                r["extension_dir"] = json!(dir.display().to_string());
                r["steps"] = json!("chrome://extensions > Developer mode > Load unpacked > this folder (config.json holds the pairing token; share the folder only with the user)");
            } else {
                r["note"] = json!("token is in the extension's config.json (action=install); not shown here");
            }
            return Ok(out(r));
        }
        x if FORWARD.contains(&x) => {}
        o => return Err(format!("unknown action {o}")),
    }
    if !st.hub.online(CH) {
        return Err("the user's browser is not connected. Ask them to install/enable the ArcMate extension (local_browser action=install), \
                    or use the sandbox browser instead".into());
    }
    if matches!(action.as_str(), "navigate" | "open") && opt(&a, "url").is_none() {
        return Err("url is required".into());
    }
    let mut args = a.clone();
    args.remove("action");
    let timeout = Duration::from_secs(i(&a, "timeout_s").unwrap_or(40).clamp(5, 120) as u64);
    let mut v = st.hub.call(CH, &action, Value::Object(args), timeout).await?;
    if action == "screenshot" {
        let b64 = v["png_b64"].as_str().unwrap_or("");
        let png = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
        let p = cx.workdir.join(".screens").join(format!("browser-{}.{}", super::now_s(), if v["format"] == "jpeg" { "jpg" } else { "png" }));
        std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&p, png).map_err(|e| e.to_string())?;
        return Ok(if cx.vision { format!("screenshot {}\n{}", p.display(), img_marker(&p)) }
                  else { format!("screenshot saved {} (no vision: use snapshot for text)", p.display()) });
    }
    annotate(&mut v);
    Ok(out(v))
}

pub fn spec() -> Spec {
    ("local_browser", "browser", "Use the user's own Chrome (their logins) through the ArcMate extension: status, install/pair, tabs, open/navigate url, \
      snapshot (text + element refs), click ref, type ref text [submit], scroll, back, close, screenshot. Results flag human checks/login/2FA/payment.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["status", "install", "pair", "tabs", "open", "navigate", "snapshot",
        "click", "type", "scroll", "back", "close", "screenshot"]},
        "url": {"type": "string"}, "ref": {"type": "string"}, "text": {"type": "string"}, "submit": {"type": "boolean"},
        "tab": {"type": "integer"}, "dy": {"type": "integer"}, "dir": {"type": "string"}, "rotate": {"type": "boolean"},
        "max_text": {"type": "integer"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
