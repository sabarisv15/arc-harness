//! The deferred tools that sit on platform services: connectors, notifications, website deploy, widgets, media,
//! model council / extraction, skill authoring, git PRs and the desktop. Where the platform piece is not present the
//! tool is an honest interface + stub: it says what is missing instead of pretending.

use super::runtime::{Agent, Runtime};
use super::store::now;
use super::tools::{s, Args};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

pub fn validate_file(p: &Path) -> Result<(String, String), String> {
    let md = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if md.len() > 200 * 1024 * 1024 {
        return Err("file is over 200 MB".into());
    }
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "md" => "text/markdown", "txt" | "log" => "text/plain", "csv" => "text/csv", "json" => "application/json",
        "html" | "htm" => "text/html", "svg" => "image/svg+xml", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif", "webp" => "image/webp", "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "mp3" => "audio/mpeg", "wav" => "audio/wav", "mp4" => "video/mp4", "zip" => "application/zip",
        "py" | "rs" | "js" | "ts" | "sh" | "yaml" | "yml" | "toml" => "text/plain",
        _ => "application/octet-stream",
    };
    let preview = if mime.starts_with("text/") || mime == "application/json" {
        let t = std::fs::read(p).map(|b| String::from_utf8_lossy(&b[..b.len().min(600)]).to_string()).unwrap_or_default();
        super::redact::redact(&t)
    } else {
        String::new()
    };
    // a file whose bytes contradict its extension is refused (attachment validation, item 79)
    let head = std::fs::read(p).map(|b| b[..b.len().min(8)].to_vec()).unwrap_or_default();
    let bad = (mime == "application/pdf" && !head.starts_with(b"%PDF")) || (mime == "image/png" && !head.starts_with(&[0x89, b'P']))
        || (mime.contains("openxmlformats") && !head.starts_with(b"PK"));
    if bad && md.len() > 0 {
        return Err(format!("{} does not look like a real .{ext} file", p.display()));
    }
    Ok((mime.to_string(), preview))
}

fn which(bin: &str) -> bool {
    std::env::var("PATH").unwrap_or_default().split(':').any(|d| Path::new(d).join(bin).is_file())
}

pub fn connectors(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let dir = r.cfg.home().join("connectors");
    let _ = std::fs::create_dir_all(&dir);
    let mut list: Vec<Value> = std::fs::read_dir(&dir).map(|rd| rd.flatten().filter_map(|e| {
        let p = e.path();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
        Some(json!({"id": p.file_stem()?.to_string_lossy(), "kind": v["kind"].as_str().unwrap_or("mcp"),
                    "status": v["status"].as_str().unwrap_or("configured"), "accounts": v["accounts"], "default_account": v["default_account"]}))
    }).collect()).unwrap_or_default();
    for (bin, id) in [("gh", "github (gh CLI)"), ("gws", "google workspace (gws CLI)"), ("pplx", "platform credentials (pplx)")] {
        if which(bin) {
            list.push(json!({"id": id, "kind": "cli", "status": "connected"}));
        }
    }
    match s(a, "action") {
        "" | "list" => Ok(json!({"connectors": list, "note": "MCP servers: put <id>.json ({kind:'mcp', command|url, ...}) in the ArcMate home's connectors folder"}).to_string()),
        "connect" => {
            let id = s(a, "id");
            crate::events::bus().emit(&ag.session, "arcmate_connect_card", crate::data!("connector_id" => id));
            r.post(&ag.session, "connect_card", &format!("Connect {id}: authorize it in the ArcMate app or with `arc-harness arcmate connect {id}`."), &[]);
            Ok(format!("a connect card for {id} was shown; you will get an [event] mail when it is connected. End your turn."))
        }
        "set_default" => {
            let p = dir.join(format!("{}.json", s(a, "id")));
            let mut v: Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or("no such connector")?;
            v["default_account"] = json!(s(a, "account"));
            std::fs::write(&p, v.to_string()).map_err(|e| e.to_string())?;
            Ok("default account set".into())
        }
        x => Err(format!("unknown action {x}")),
    }
}

/// Notifications and email: confirmed by the dispatcher before this runs. Without a mail connector the message is
/// written to the outbox (delivery is a platform piece).
pub fn notify(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let dir = r.cfg.home().join("outbox");
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join(format!("{}_{}.json", now() as i64, s(a, "channel")));
    let rec = json!({"session": ag.session, "agent": ag.path, "channel": s(a, "channel"), "to": s(a, "to"), "subject": s(a, "subject"),
                     "body": s(a, "body"), "ts": now()});
    std::fs::write(&f, serde_json::to_string_pretty(&rec).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(format!("approved and queued in the outbox ({}); no {} connector is configured to deliver it yet", f.display(), s(a, "channel")))
}

pub fn deploy(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let src = Path::new(&ag.workdir).join(s(a, "path"));
    let src = if Path::new(s(a, "path")).is_absolute() { Path::new(s(a, "path")).to_path_buf() } else { src };
    if !src.join("index.html").is_file() {
        return Err(format!("{} has no index.html", src.display()));
    }
    let name = super::memory::slug(s(a, "name"));
    let dst = r.cfg.home().join("sites").join(&name);
    let _ = std::fs::remove_dir_all(&dst);
    copy_dir(&src, &dst).map_err(|e| e.to_string())?;
    let base = if r.cfg.server.public_url.is_empty() { format!("http://{}:{}", r.cfg.server.host, r.cfg.server.port) } else { r.cfg.server.public_url.clone() };
    let url = format!("{}/sites/{name}/", base.trim_end_matches('/'));
    r.store.kv_set(&format!("site.{name}"), &url);
    Ok(format!("published {name} at {url}"))
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let p = e.path();
        let t = dst.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

pub fn widget(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let html = s(a, "html");
    let ext = if html.trim_start().starts_with("<svg") { "svg" } else { "html" };
    let name = format!("widget_{}.{ext}", super::memory::slug(if s(a, "title").is_empty() { "view" } else { s(a, "title") }));
    let p = Path::new(&ag.workdir).join(&name);
    std::fs::write(&p, html).map_err(|e| e.to_string())?;
    let id = r.store.add_artifact(&ag.session, &name, &p.display().to_string(), if ext == "svg" { "image/svg+xml" } else { "text/html" },
                                  html.len() as i64, "");
    r.post(&ag.session, "widget", s(a, "title"), &[json!({"artifact_id": id, "name": name, "inline": true, "url": format!("/v1/files/{id}")})]);
    Ok(format!("widget {name} shown inline"))
}

pub async fn media(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let m = &r.cfg.media;
    let kind = s(a, "kind");
    let (base, model, route) = match kind {
        "image" => (&m.image_base_url, &m.image_model, "images/generations"),
        "speech" => (&m.tts_base_url, &m.tts_model, "audio/speech"),
        _ => return Ok("[stub] video generation has no configured provider".into()),
    };
    if base.is_empty() {
        return Ok(format!("[off] {kind} generation is not configured (media.{}_base_url in arcmate.yaml)", if kind == "image" { "image" } else { "tts" }));
    }
    let key = std::env::var(&m.api_key_env).unwrap_or_default();
    let body = if kind == "image" { json!({"model": model, "prompt": s(a, "prompt"), "response_format": "b64_json"}) }
               else { json!({"model": model, "input": s(a, "prompt"), "voice": "alloy"}) };
    let resp = reqwest::Client::builder().timeout(std::time::Duration::from_secs(300)).build().unwrap_or_default().post(format!("{}/{route}", base.trim_end_matches('/'))).bearer_auth(key).json(&body)
        .send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("media endpoint: HTTP {}", resp.status()));
    }
    let out = if s(a, "path").is_empty() { if kind == "image" { "image.png" } else { "speech.mp3" } } else { s(a, "path") };
    let p = Path::new(&ag.workdir).join(out);
    if kind == "image" {
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(v["data"][0]["b64_json"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
        std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
    } else {
        std::fs::write(&p, resp.bytes().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    }
    Ok(format!("saved {}", p.display()))
}

/// One plain chat call to a configured model (council, extract). Goes through the same endpoint settings as agents.
pub async fn chat(r: &Arc<Runtime>, model: Option<&str>, system: &str, user: &str, max_tokens: i64) -> Result<String, String> {
    let st = r.settings_for(model);
    let mut body = json!({"model": st.llm.model, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
                          "max_tokens": max_tokens});
    // Sampling temperature only when the endpoint config sets one (some endpoints reject the field).
    if let Some(t) = r.endpoint(model).and_then(|e| e.temperature) {
        body["temperature"] = json!(t);
    }
    if st.llm.template == "dashscope" || st.llm.template == "qwen" {
        body["enable_thinking"] = json!(false);
    }
    let resp = super::gateway::post_json(&format!("{}/chat/completions", st.llm.base_url.trim_end_matches('/')), &st.llm.api_key, &body, 120).await?;
    Ok(resp["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string())
}

pub async fn council(r: &Arc<Runtime>, a: &Args) -> Result<String, String> {
    let mut models: Vec<String> = a.get("models").and_then(|v| v.as_array()).map(|x| x.iter().filter_map(|m| m.as_str().map(String::from)).collect()).unwrap_or_default();
    if models.is_empty() {
        models = r.cfg.models.iter().map(|m| m.id.clone()).collect();
    }
    let q = s(a, "question").to_string();
    let futs = models.iter().map(|m| {
        let q = q.clone();
        async move { (m.clone(), chat(r, Some(m), "Answer concisely and state your confidence.", &q, 800).await) }
    });
    let res = futures_util::future::join_all(futs).await;
    Ok(json!(res.into_iter().map(|(m, x)| json!({"model": m, "answer": x.unwrap_or_else(|e| format!("[error] {e}"))})).collect::<Vec<_>>()).to_string())
}

pub async fn extract(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let labels: Vec<String> = a.get("labels").and_then(|v| v.as_array()).map(|x| x.iter().filter_map(|m| m.as_str().map(String::from)).collect()).unwrap_or_default();
    let sys = if !labels.is_empty() {
        format!("Classify the text. Reply with JSON {{\"label\": one of {labels:?}, \"reason\": short}} and nothing else.")
    } else {
        format!("Extract data from the text. Reply with one JSON value matching this JSON schema and nothing else: {}",
                a.get("schema").cloned().unwrap_or(json!({"type": "object"})))
    };
    let user = format!("{}\n\nTEXT:\n{}", s(a, "instruction"), s(a, "text"));
    let out = chat(r, Some(&ag.model), &sys, &user, 1500).await?;
    let t = out.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    match serde_json::from_str::<Value>(t) {
        Ok(v) => Ok(v.to_string()),
        Err(_) => Ok(json!({"raw": out, "warning": "the model did not return valid JSON"}).to_string()),
    }
}

pub fn create_skill(r: &Arc<Runtime>, a: &Args) -> Result<String, String> {
    let name = super::memory::slug(s(a, "name"));
    let d = r.cfg.home().join("skills").join(&name);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let desc = s(a, "description").replace('\n', " ");
    let body = format!("---\nname: {name}\ndescription: {desc}\n---\n\n{}\n", s(a, "body").trim());
    std::fs::write(d.join("SKILL.md"), body).map_err(|e| e.to_string())?;
    Ok(format!("skill {name} written to {} (user scope; listed from your next turn, load it with load_skill)", d.display()))
}

pub async fn git_pr(a: &Args) -> Result<String, String> {
    let dir = s(a, "repo_dir");
    let mut args = vec!["pr".to_string(), "create".into(), "--draft".into(), "--title".into(), s(a, "title").into(),
                        "--body".into(), s(a, "body").into()];
    if !s(a, "base").is_empty() {
        args.extend(["--base".to_string(), s(a, "base").to_string()]);
    }
    let branch = super::guard::output_timeout(tokio::process::Command::new("git").args(["-C", dir, "rev-parse", "--abbrev-ref", "HEAD"]), 30).await
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if ["main", "master"].contains(&branch.as_str()) {
        return Err(format!("refusing: {dir} is on {branch}; PRs come from a feature branch"));
    }
    let shown = format!("gh {}", args.iter().map(|x| if x.contains(' ') { format!("{x:?}") } else { x.clone() }).collect::<Vec<_>>().join(" "));
    if a.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(true) {
        let log = super::guard::output_timeout(tokio::process::Command::new("git").args(["-C", dir, "log", "--oneline", "-5"]), 30).await
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        return Ok(format!("[dry-run] branch {branch}; would run in {dir}:\n{shown}\nrecent commits:\n{log}"));
    }
    let o = super::guard::output_timeout(tokio::process::Command::new("gh").args(&args).current_dir(dir), 120).await.map_err(|e| e.to_string())?;
    Ok(format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

pub async fn desktop(r: &Arc<Runtime>, ag: &Agent, a: &Args) -> Result<String, String> {
    let action = s(a, "action");
    if action == "handoff" {
        r.post(&ag.session, "handoff", &format!("Please take over the desktop: {}", s(a, "text")), &[]);
        return Ok("the user was asked to take over (login / 2FA). End your turn; you get an [event] mail when they hand back.".into());
    }
    let display = std::env::var("DISPLAY").unwrap_or_default();
    if display.is_empty() || !which("xdotool") {
        return Ok(format!("[stub] no virtual desktop here (DISPLAY={display:?}, xdotool {}). Use web_browser for web pages; \
                           desktop control needs Xvfb + xdotool.", if which("xdotool") { "present" } else { "missing" }));
    }
    let cmd = match action {
        "screenshot" => {
            let p = Path::new(&ag.workdir).join(format!("screen_{}.png", now() as i64));
            let st = super::guard::output_timeout(tokio::process::Command::new("import").args(["-window", "root", &p.display().to_string()]), 30).await.map_err(|e| e.to_string())?;
            return Ok(if st.status.success() { format!("saved {} (view it with view_pages)", p.display()) } else { "screenshot failed".into() });
        }
        "click" => vec!["mousemove".to_string(), a.get("x").map(|v| v.to_string()).unwrap_or_default(),
                        a.get("y").map(|v| v.to_string()).unwrap_or_default(), "click".into(), "1".into()],
        "type" => vec!["type".into(), "--".into(), s(a, "text").into()],
        "key" => vec!["key".into(), s(a, "text").into()],
        x => return Err(format!("unknown action {x}")),
    };
    let o = super::guard::output_timeout(tokio::process::Command::new("xdotool").args(&cmd), 30).await.map_err(|e| e.to_string())?;
    Ok(if o.status.success() { "done".into() } else { String::from_utf8_lossy(&o.stderr).to_string() })
}
