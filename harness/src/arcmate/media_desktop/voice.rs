//! Item 50: voice input and spoken replies for the mobile app (and any client). Uses the `stt` / `tts` providers
//! (providers.rs). HTTP on the area host (token = host token or the `phone` channel token):
//!  - `POST /voice/stt?t=..[&lang=ta]`        body = audio (wav/mp3/m4a/ogg/webm) -> {"text"}
//!  - `POST /voice/tts?t=..[&voice=..]`        body = {"text"} -> audio/wav
//!  - `POST /voice/turn?t=..&session=<id>`     body = audio: transcribed and posted as the user's message in that
//!                                              session (the reply is spoken back with /voice/tts on the reply text)
//! Tool `speech`: transcribe a file, speak text to a file, or `reply`: speak and post the audio to the user channel.

use super::host::{self, HostState};
use super::providers::{self, pick};
use super::{opt, out, s, Cx, Spec};
use super::super::ext::Args;
use hyper::body::Incoming;
use hyper::{Request, Response};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

fn cfg_of(root: &Path) -> Value {
    // the host has no runtime config; the area config is mirrored to <home>/providers.json by tool calls
    std::fs::read(root.join("providers.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

pub fn mirror_cfg(cx: &Cx) {
    if !cx.cfg.is_null() {
        let _ = std::fs::create_dir_all(&cx.home);
        let _ = std::fs::write(cx.home.join("providers.json"), cx.cfg.to_string());
    }
}

fn sniff_ext(b: &[u8]) -> &'static str {
    if b.starts_with(b"RIFF") { "wav" } else if b.starts_with(b"OggS") { "ogg" } else if b.starts_with(b"ID3") || b.starts_with(&[0xff, 0xfb]) { "mp3" }
    else if b.len() > 8 && &b[4..8] == b"ftyp" { "m4a" } else if b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) { "webm" } else { "bin" }
}

pub async fn transcribe_bytes(root: &Path, data: &[u8], lang: &str) -> Result<Value, String> {
    let dir = root.join("voice");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let f = dir.join(format!("in-{}.{}", super::rand_token(), sniff_ext(data)));
    std::fs::write(&f, data).map_err(|e| e.to_string())?;
    let cfg = cfg_of(root);
    let r = providers::stt(&pick(&cfg, "stt"), &f, lang, cfg["providers"]["stt"]["model"].as_str().unwrap_or("")).await;
    let _ = std::fs::remove_file(&f);
    r
}

pub async fn http(st: &HostState, req: Request<Incoming>, sub: &str, q: &HashMap<String, String>) -> Response<host::Body> {
    let lang = q.get("lang").cloned().unwrap_or_default();
    match sub {
        "stt" => {
            let b = host::body_bytes(req).await;
            match transcribe_bytes(&st.root, &b, &lang).await {
                Ok(v) => host::jresp(200, v),
                Err(e) => host::jresp(500, json!({"error": e})),
            }
        }
        "tts" => {
            let b = host::body_bytes(req).await;
            let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
            let text = v["text"].as_str().unwrap_or("").to_string();
            if text.is_empty() {
                return host::jresp(400, json!({"error": "text is required"}));
            }
            let f = st.root.join("voice").join(format!("out-{}.wav", super::rand_token()));
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            let voice = q.get("voice").cloned().unwrap_or_default();
            match providers::tts(&pick(&cfg_of(&st.root), "tts"), &text, &voice, &f).await {
                Ok(_) => {
                    let data = std::fs::read(&f).unwrap_or_default();
                    let _ = std::fs::remove_file(&f);
                    host::resp(200, "audio/wav", data)
                }
                Err(e) => host::jresp(500, json!({"error": e})),
            }
        }
        "turn" => {
            let session = q.get("session").cloned().unwrap_or_default();
            let b = host::body_bytes(req).await;
            let v = match transcribe_bytes(&st.root, &b, &lang).await {
                Ok(v) => v,
                Err(e) => return host::jresp(500, json!({"error": e})),
            };
            let text = v["text"].as_str().unwrap_or("").trim().to_string();
            if text.is_empty() {
                return host::jresp(200, json!({"text": "", "posted": false, "note": "no speech recognised"}));
            }
            let posted = match super::super::runtime::rt() {
                Some(r) if !session.is_empty() => r.user_message(&session, &format!("{text}\n[voice message]"), &[]).is_ok(),
                _ => false,
            };
            host::jresp(200, json!({"text": text, "posted": posted, "session": session}))
        }
        _ => host::resp(404, "text/plain", "not found"),
    }
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    mirror_cfg(&cx);
    let r = match s(&a, "action").as_str() {
        "transcribe" => {
            let f = cx.path(&s(&a, "input"));
            let mut v = providers::stt(&pick(&cx.cfg, "stt"), &f, &s(&a, "lang"), cx.cfg["providers"]["stt"]["model"].as_str().unwrap_or("")).await?;
            v["input"] = json!(f.display().to_string());
            v
        }
        "speak" | "reply" => {
            let text = s(&a, "text");
            if text.trim().is_empty() {
                return Err("text is required".into());
            }
            let outp = cx.path(&opt(&a, "out").unwrap_or_else(|| format!("media/reply-{}.mp3", super::now_s())));
            if let Some(d) = outp.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            let used = providers::tts(&pick(&cx.cfg, "tts"), &text, &s(&a, "voice"), &outp).await?;
            if s(&a, "action") == "reply" {
                if let Some(r) = &cx.runtime {
                    r.post(&cx.session, "voice", &text, &[json!({"path": outp.display().to_string(), "mime": "audio/mpeg"})]);
                }
            }
            json!({"ok": true, "path": outp.display().to_string(), "provider": used})
        }
        "endpoints" => {
            let st = host::for_cx(&cx).await?;
            json!({"stt": format!("{}/voice/stt", st.base()), "tts": format!("{}/voice/tts", st.base()), "turn": format!("{}/voice/turn?session=<id>", st.base()),
                   "auth": "?t=<phone channel token> (phone action=pair)"})
        }
        o => return Err(format!("unknown action {o}")),
    };
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("speech", "media", "Voice: transcribe input audio (speech-to-text), speak text to an audio file, reply = speak and send the audio to the user, endpoints = the mobile voice API.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["transcribe", "speak", "reply", "endpoints"]},
        "input": {"type": "string"}, "text": {"type": "string"}, "out": {"type": "string"}, "voice": {"type": "string"}, "lang": {"type": "string"}},
        "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
