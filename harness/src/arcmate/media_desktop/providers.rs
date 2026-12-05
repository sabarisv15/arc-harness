//! Item 22: pluggable image / TTS / STT / video providers. A provider is picked per kind from
//! `extensions.media_desktop.providers.<kind>` in arcmate.yaml:
//!   `{type: openai, base_url, model, api_key_env, voice}`  OpenAI-compatible HTTP (images/generations,
//!                                                          audio/speech, audio/transcriptions)
//!   `{type: command, cmd: "... {prompt} {out} {input}"}`   any CLI or script (an adapter for other platforms)
//!   `{type: local}` (default)                              local engines: ImageMagick card renderer (image),
//!                                                          espeak-ng (tts), faster-whisper / whisper CLI (stt),
//!                                                          ffmpeg (video from images + narration)
//! Arguments in command templates are shell-quoted. Keys are read from env vars named in config, never logged.

use super::{i, opt, out, s, which, Cx, Spec};
use super::super::ext::Args;
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const KINDS: &[&str] = &["image", "tts", "stt", "video"];

#[derive(Debug, Clone, PartialEq)]
pub enum Provider {
    OpenAi { base_url: String, model: String, key_env: String, voice: String },
    Cmd(String),
    Local,
}

impl Provider {
    pub fn label(&self) -> String {
        match self {
            Provider::OpenAi { model, .. } => format!("openai-compatible:{model}"),
            Provider::Cmd(_) => "command".into(),
            Provider::Local => "local".into(),
        }
    }
}

/// The configured provider of `kind`.
pub fn pick(cfg: &Value, kind: &str) -> Provider {
    let c = &cfg["providers"][kind];
    match c["type"].as_str().unwrap_or("local") {
        "openai" => Provider::OpenAi {
            base_url: c["base_url"].as_str().unwrap_or("").trim_end_matches('/').to_string(),
            model: c["model"].as_str().unwrap_or("").to_string(),
            key_env: c["api_key_env"].as_str().unwrap_or("").to_string(),
            voice: c["voice"].as_str().unwrap_or("alloy").to_string(),
        },
        "command" => Provider::Cmd(c["cmd"].as_str().unwrap_or("").to_string()),
        _ => Provider::Local,
    }
}

pub fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn fill(tpl: &str, vars: &[(&str, &str)]) -> String {
    let mut t = tpl.to_string();
    for (k, v) in vars {
        t = t.replace(&format!("{{{k}}}"), &shq(v));
    }
    t
}

fn sh(cmd: &str, timeout: Duration) -> Result<String, String> {
    let mut c = Command::new("sh");
    c.arg("-c").arg(cmd).stdin(std::process::Stdio::null());
    let o = run_timeout(c, timeout)?;
    if !o.status.success() {
        return Err(format!("command failed: {}", String::from_utf8_lossy(&o.stderr).chars().rev().take(400).collect::<String>().chars().rev().collect::<String>()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

/// Runs `c` to completion with a hard deadline; on timeout the whole process group is killed.
pub(crate) fn run_timeout(mut c: Command, timeout: Duration) -> Result<std::process::Output, String> {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let child = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    match rx.recv_timeout(timeout) {
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(_) => {
            let _ = Command::new("kill").arg("-9").arg(format!("-{pid}")).stdin(std::process::Stdio::null()).status();
            let _ = Command::new("kill").arg("-9").arg(pid.to_string()).stdin(std::process::Stdio::null()).status();
            Err(format!("{} timed out after {}s", c.get_program().to_string_lossy(), timeout.as_secs()))
        }
    }
}

fn key(env: &str) -> String {
    if env.is_empty() { String::new() } else { std::env::var(env).unwrap_or_default() }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(Duration::from_secs(300)).build().map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ image

fn hue_colors(prompt: &str) -> (String, String) {
    let mut h = sha1_smol::Sha1::new();
    h.update(prompt.as_bytes());
    let d = h.digest().bytes();
    (format!("#{:02x}{:02x}{:02x}", d[0] / 2, d[1] / 2, d[2] / 2 + 60), format!("#{:02x}{:02x}{:02x}", d[3] / 2 + 100, d[4] / 3 + 60, d[5] / 2))
}

/// Local image engine: a gradient card with the prompt as caption (a placeholder renderer, labelled as such).
pub fn local_image(prompt: &str, w: u32, h: u32, outp: &Path) -> Result<(), String> {
    if !which("convert") {
        return Err("ImageMagick is needed for the local image engine".into());
    }
    let (a, b) = hue_colors(prompt);
    let mut c = Command::new("convert");
    c.args(["-size", &format!("{w}x{h}"), &format!("gradient:{a}-{b}"), "(", "-size", &format!("{}x{}", w * 8 / 10, h * 6 / 10),
            "-background", "none", "-fill", "white", "-gravity", "center", &format!("caption:{}", prompt.chars().take(300).collect::<String>()),
            ")", "-gravity", "center", "-composite"]).arg(outp);
    let o = run_timeout(c, Duration::from_secs(60))?;
    if !o.status.success() || !outp.is_file() {
        return Err(format!("convert failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(())
}

pub async fn image(p: &Provider, prompt: &str, size: (u32, u32), outp: &Path) -> Result<String, String> {
    match p {
        Provider::OpenAi { base_url, model, key_env, .. } => {
            let body = json!({"model": model, "prompt": prompt, "size": format!("{}x{}", size.0, size.1), "response_format": "b64_json", "n": 1});
            let r = client()?.post(format!("{base_url}/images/generations")).bearer_auth(key(key_env)).json(&body).send().await.map_err(|e| e.to_string())?;
            let st = r.status();
            let v: Value = r.json().await.map_err(|e| e.to_string())?;
            if !st.is_success() {
                return Err(format!("image provider HTTP {st}: {}", v["error"]["message"].as_str().unwrap_or("")));
            }
            let bytes = if let Some(b) = v["data"][0]["b64_json"].as_str() {
                base64::engine::general_purpose::STANDARD.decode(b).map_err(|e| e.to_string())?
            } else if let Some(u) = v["data"][0]["url"].as_str() {
                client()?.get(u).send().await.map_err(|e| e.to_string())?.bytes().await.map_err(|e| e.to_string())?.to_vec()
            } else {
                return Err("image provider returned no image".into());
            };
            std::fs::write(outp, bytes).map_err(|e| e.to_string())?;
        }
        Provider::Cmd(t) => {
            sh(&fill(t, &[("prompt", prompt), ("out", &outp.display().to_string()), ("size", &format!("{}x{}", size.0, size.1))]), Duration::from_secs(600))?;
        }
        Provider::Local => {
            let (pr, o) = (prompt.to_string(), outp.to_path_buf());
            tokio::task::spawn_blocking(move || local_image(&pr, size.0, size.1, &o)).await.map_err(|e| e.to_string())??;
        }
    }
    if !outp.is_file() {
        return Err("provider produced no file".into());
    }
    Ok(p.label())
}

// ------------------------------------------------------------------ speech

pub fn local_tts(text: &str, voice: &str, outp: &Path) -> Result<(), String> {
    let bin = if which("espeak-ng") { "espeak-ng" } else if which("espeak") { "espeak" } else { return Err("espeak-ng is needed for local TTS".into()) };
    let wav = outp.with_extension("wav");
    let mut c = Command::new(bin);
    c.args(["-v", if voice.is_empty() { "en-us" } else { voice }, "-s", "165", "-w"]).arg(&wav).arg(text);
    let o = run_timeout(c, Duration::from_secs(120))?;
    if !o.status.success() {
        return Err(format!("{bin} failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    if wav != outp {
        transcode(&wav, outp)?;
        let _ = std::fs::remove_file(&wav);
    }
    Ok(())
}

pub fn transcode(src: &Path, dst: &Path) -> Result<(), String> {
    let mut c = Command::new("ffmpeg");
    c.args(["-y", "-loglevel", "error", "-i"]).arg(src).arg(dst);
    let o = run_timeout(c, Duration::from_secs(120))?;
    if !o.status.success() {
        return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(())
}

pub async fn tts(p: &Provider, text: &str, voice: &str, outp: &Path) -> Result<String, String> {
    match p {
        Provider::OpenAi { base_url, model, key_env, voice: v0 } => {
            let fmt = outp.extension().and_then(|e| e.to_str()).unwrap_or("mp3");
            let body = json!({"model": model, "input": text, "voice": if voice.is_empty() { v0.as_str() } else { voice }, "response_format": fmt});
            let r = client()?.post(format!("{base_url}/audio/speech")).bearer_auth(key(key_env)).json(&body).send().await.map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("tts provider HTTP {}", r.status()));
            }
            std::fs::write(outp, r.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        Provider::Cmd(t) => {
            sh(&fill(t, &[("text", text), ("prompt", text), ("voice", voice), ("out", &outp.display().to_string())]), Duration::from_secs(300))?;
        }
        Provider::Local => {
            let (t, v, o) = (text.to_string(), voice.to_string(), outp.to_path_buf());
            tokio::task::spawn_blocking(move || local_tts(&t, &v, &o)).await.map_err(|e| e.to_string())??;
        }
    }
    Ok(p.label())
}

const WHISPER_PY: &str = r#"
import sys, json
from faster_whisper import WhisperModel
m = WhisperModel(sys.argv[2], device="cpu", compute_type="int8")
audio = sys.argv[1]
try:
    import numpy as np, subprocess
    raw = subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-i", sys.argv[1], "-f", "s16le", "-ac", "1", "-ar", "16000", "-"], capture_output=True, check=True).stdout
    audio = np.frombuffer(raw, np.int16).astype(np.float32) / 32768.0
except Exception:
    pass
segs, info = m.transcribe(audio, language=(sys.argv[3] or None), vad_filter=True)
print(json.dumps({"text": " ".join(s.text.strip() for s in segs), "language": info.language}))
"#;

pub fn local_stt_available() -> bool {
    which("whisper") || run_timeout({ let mut c = Command::new("python3"); c.args(["-c", "import faster_whisper"]); c }, Duration::from_secs(30)).map(|o| o.status.success()).unwrap_or(false)
}

pub fn local_stt(input: &Path, lang: &str, model: &str) -> Result<Value, String> {
    let model = if model.is_empty() { "tiny" } else { model };
    if run_timeout({ let mut c = Command::new("python3"); c.args(["-c", "import faster_whisper"]); c }, Duration::from_secs(30)).map(|o| o.status.success()).unwrap_or(false) {
        let mut c = Command::new("python3");
        c.args(["-c", WHISPER_PY]).arg(input).arg(model).arg(lang);
        let o = run_timeout(c, Duration::from_secs(600))?;
        if !o.status.success() {
            return Err(format!("faster-whisper failed: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("")));
        }
        return serde_json::from_slice(&o.stdout).map_err(|e| e.to_string());
    }
    if which("whisper") {
        let dir = std::env::temp_dir().join(format!("arcmate-stt-{}", super::rand_token()));
        let mut c = Command::new("whisper");
        c.arg(input).args(["--model", model, "--output_format", "txt", "--output_dir"]).arg(&dir);
        if !lang.is_empty() {
            c.args(["--language", lang]);
        }
        let o = run_timeout(c, Duration::from_secs(900))?;
        if !o.status.success() {
            return Err("whisper failed".into());
        }
        let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
        let t = std::fs::read_to_string(dir.join(format!("{stem}.txt"))).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        return Ok(json!({"text": t.trim()}));
    }
    Err("no local speech-to-text engine (pip install faster-whisper, or configure providers.stt)".into())
}

/// multipart/form-data body by hand (reqwest's multipart feature is not in the build).
pub fn multipart(fields: &[(&str, &str)], file_field: &str, file_name: &str, data: &[u8]) -> (String, Vec<u8>) {
    let bnd = format!("arcmate{}", super::rand_token());
    let mut b = vec![];
    for (k, v) in fields {
        b.extend(format!("--{bnd}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    }
    b.extend(format!("--{bnd}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    b.extend(data);
    b.extend(format!("\r\n--{bnd}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={bnd}"), b)
}

pub async fn stt(p: &Provider, input: &Path, lang: &str, cfg_model: &str) -> Result<Value, String> {
    match p {
        Provider::OpenAi { base_url, model, key_env, .. } => {
            let data = std::fs::read(input).map_err(|e| e.to_string())?;
            let mut fields = vec![("model", model.as_str())];
            if !lang.is_empty() {
                fields.push(("language", lang));
            }
            let name = input.file_name().and_then(|n| n.to_str()).unwrap_or("audio.wav");
            let (ct, body) = multipart(&fields, "file", name, &data);
            let r = client()?.post(format!("{base_url}/audio/transcriptions")).bearer_auth(key(key_env)).header("content-type", ct).body(body)
                .send().await.map_err(|e| e.to_string())?;
            let st = r.status();
            let v: Value = r.json().await.map_err(|e| e.to_string())?;
            if !st.is_success() {
                return Err(format!("stt provider HTTP {st}"));
            }
            Ok(json!({"text": v["text"]}))
        }
        Provider::Cmd(t) => {
            let o = sh(&fill(t, &[("input", &input.display().to_string()), ("lang", lang)]), Duration::from_secs(900))?;
            Ok(json!({"text": o.trim()}))
        }
        Provider::Local => {
            let (i, l, m) = (input.to_path_buf(), lang.to_string(), cfg_model.to_string());
            tokio::task::spawn_blocking(move || local_stt(&i, &l, &m)).await.map_err(|e| e.to_string())?
        }
    }
}

// ------------------------------------------------------------------ video

/// Local video: a slideshow of `images` (gentle zoom), each `secs` long, with an optional narration track.
pub fn local_video(images: &[PathBuf], secs: f64, audio: Option<&Path>, outp: &Path) -> Result<(), String> {
    if images.is_empty() {
        return Err("no images for the video".into());
    }
    let mut c = Command::new("ffmpeg");
    c.args(["-y", "-loglevel", "error"]);
    for im in images {
        c.args(["-loop", "1", "-t", &format!("{secs}"), "-i"]).arg(im);
    }
    if let Some(a) = audio {
        c.arg("-i").arg(a);
    }
    let frames = (secs * 25.0) as i64;
    let mut filt = String::new();
    for (k, _) in images.iter().enumerate() {
        filt += &format!("[{k}:v]scale=1280:720:force_original_aspect_ratio=increase,crop=1280:720,zoompan=z='min(zoom+0.0008,1.08)':d={frames}:s=1280x720:fps=25,setsar=1[v{k}];");
    }
    for k in 0..images.len() {
        filt += &format!("[v{k}]");
    }
    filt += &format!("concat=n={}:v=1:a=0,format=yuv420p[v]", images.len());
    c.args(["-filter_complex", &filt, "-map", "[v]"]);
    if audio.is_some() {
        c.args(["-map", &format!("{}:a", images.len()), "-c:a", "aac", "-shortest"]);
    }
    c.args(["-c:v", "libx264", "-preset", "veryfast", "-r", "25"]).arg(outp);
    let o = run_timeout(c, Duration::from_secs(600))?;
    if !o.status.success() {
        return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&o.stderr).trim().chars().take(400).collect::<String>()));
    }
    Ok(())
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let kind = s(&a, "kind");
    let prompt = s(&a, "prompt");
    let dflt = match kind.as_str() { "image" => "image.png", "tts" => "speech.mp3", "video" => "video.mp4", _ => "out.txt" };
    let outp = cx.path(&opt(&a, "out").unwrap_or_else(|| format!("media/{}-{dflt}", super::now_s())));
    if let Some(d) = outp.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let size = (i(&a, "width").unwrap_or(1024).clamp(64, 4096) as u32, i(&a, "height").unwrap_or(1024).clamp(64, 4096) as u32);
    let p = pick(&cx.cfg, &kind);
    let r = match kind.as_str() {
        "image" => {
            let used = image(&p, &prompt, size, &outp).await?;
            let mut r = json!({"ok": true, "path": outp.display().to_string(), "provider": used});
            if p == Provider::Local {
                r["note"] = json!("local renderer: a titled card, not a generative image. Configure providers.image for real generation.");
            }
            r
        }
        "tts" => json!({"ok": true, "path": outp.display().to_string(), "provider": tts(&p, &prompt, &s(&a, "voice"), &outp).await?}),
        "stt" => {
            let inp = cx.path(&s(&a, "input"));
            let mut v = stt(&p, &inp, &s(&a, "lang"), cx.cfg["providers"]["stt"]["model"].as_str().unwrap_or("")).await?;
            v["provider"] = json!(p.label());
            v
        }
        "video" => {
            match &p {
                Provider::Cmd(t) => {
                    sh(&fill(t, &[("prompt", &prompt), ("out", &outp.display().to_string())]), Duration::from_secs(1800))?;
                }
                _ => {
                    let mut imgs: Vec<PathBuf> = a.get("images").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str()).map(|x| cx.path(x)).collect()).unwrap_or_default();
                    let work = outp.with_extension("parts");
                    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
                    if imgs.is_empty() {
                        // scenes: the prompt split on '|' or sentences, one image each from the image provider
                        let scenes: Vec<String> = prompt.split('|').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).take(8).collect();
                        let ip = pick(&cx.cfg, "image");
                        for (k, sc) in scenes.iter().enumerate() {
                            let f = work.join(format!("scene-{k}.png"));
                            image(&ip, sc, (1280, 720), &f).await?;
                            imgs.push(f);
                        }
                    }
                    let narration = opt(&a, "narration");
                    let audio = match narration {
                        Some(t) => {
                            let f = work.join("narration.wav");
                            tts(&pick(&cx.cfg, "tts"), &t, &s(&a, "voice"), &f).await?;
                            Some(f)
                        }
                        None => None,
                    };
                    let secs = a.get("seconds_per_image").and_then(Value::as_f64).unwrap_or(3.0).clamp(0.5, 30.0);
                    let o = outp.clone();
                    tokio::task::spawn_blocking(move || local_video(&imgs, secs, audio.as_deref(), &o)).await.map_err(|e| e.to_string())??;
                }
            }
            json!({"ok": true, "path": outp.display().to_string(), "provider": p.label()})
        }
        o => return Err(format!("unknown kind {o} (image, tts, stt, video)")),
    };
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("media_generate", "media", "Generate media with the configured provider (local engines by default): kind=image prompt; tts prompt=text [voice]; \
      stt input=audio file; video prompt='scene 1 | scene 2' or images[] [narration]. Saves to out.",
     json!({"type": "object", "properties": {"kind": {"type": "string", "enum": KINDS}, "prompt": {"type": "string"}, "out": {"type": "string"},
        "input": {"type": "string"}, "voice": {"type": "string"}, "lang": {"type": "string"}, "width": {"type": "integer"}, "height": {"type": "integer"},
        "images": {"type": "array", "items": {"type": "string"}}, "narration": {"type": "string"}, "seconds_per_image": {"type": "number"}},
        "required": ["kind"]}),
     |c, a| Box::pin(run(c, a)), false)
}
