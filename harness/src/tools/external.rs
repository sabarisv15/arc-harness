//! Tools that run a helper program outside the sandbox (port of harness/tools/browser.py, animation.py, picture.py
//! and transcribe.py). The helpers themselves stay Python and run in their own venvs, as in the Python harness:
//! page_probe.py / picture_probe.py (Playwright + Chromium, settings.browser.python) and manim_run.py / manim_guard.py
//! (Manim Community, settings.manim.python), from <harness>/harness/tools/.
//!
//! Change from Python (X1): a helper killed at its timeout (or by Stop) takes its whole process tree with it (Windows
//! Job Object, as for bash): Python killed only the helper's own process, so Chromium or manim's ffmpeg could stay
//! running, and the code says so itself ("a file a killed renderer (or its ffmpeg child) still holds").

use super::docs::{ask_vlm, attach_image, image_content_parts, page_rotation, pdf_page_count, prepare_image,
                  render_pdf_page_long_side, scan_record, MAX_IMAGE_PX};
use super::{arg_i64, arg_str, existing_path, Tool, ToolContext, ToolFuture};
use crate::pytext::py;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// <harness>/harness/tools/<name>: the Python helper scripts and the picture kit head.
pub fn helper(name: &str) -> PathBuf {
    crate::config::install_root().join("harness").join("tools").join(name)
}

fn last_json_line(out: &str) -> Option<Value> {
    out.trim().lines().last().and_then(|l| serde_json::from_str(l).ok())
}

fn tmpdir(prefix: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("{prefix}{}", uuid::Uuid::new_v4().simple()));
    let _ = std::fs::create_dir_all(&d);
    crate::sandbox::resolve(&d)
}

// ------------------------------------------------------------------ check_page

async fn served_root(ctx: &ToolContext, p: &Path) -> PathBuf {
    let sb = ctx.sandbox.read().await;
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(w) = sb.host_path("/work") {
        cands.push(w);
    }
    if let Some(s) = &sb.scratch {
        cands.push(s.clone());
    }
    cands.push(sb.skills_root());
    for c in cands {
        for r in [c.clone(), crate::sandbox::resolve(&c)] {
            if crate::sandbox::is_within(p, &r) {
                return r;
            }
        }
    }
    p.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// Python's str() of a value inside an f-string.
fn py_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "None".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => if *b { "True".into() } else { "False".into() },
        Some(v) => crate::llm::py_dumps(v),
    }
}

/// Python's repr() of a value (a label: str or None).
fn py_repr(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => crate::pystr::repr(s),
        other => py_str(other),
    }
}

async fn check(ctx: &ToolContext, root: &Path, p: &Path, path: &str, note: &str, question: &str, wait_ms: i64,
               actions: &[Value]) -> String {
    let cfg = ctx.settings.browser.clone();
    let td = tmpdir("arcnave_check_");
    let shot = td.join("page.png");
    let allowed = if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web == Some(false) { vec![] } else { cfg.allowed_domains.clone() };
    let rel: Vec<String> = p.components().skip(root.components().count()).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let args = json!({"root": root.to_string_lossy(), "rel": rel.join("/"), "allowed": allowed, "wait_ms": wait_ms,
                      "shot": shot.to_string_lossy(), "actions": actions, "shot_dir": td.to_string_lossy()});
    let argv = vec![cfg.python.clone(), helper("page_probe.py").to_string_lossy().into_owned(), args.to_string()];
    // each step may wait up to 20 s: the time limit grows with the waits asked for (Python: int() of a non-number
    // raised; such a wait counts as 0 here)
    let extra_ms: i64 = actions.iter().filter_map(|a| a.get("wait_ms"))
        .map(|w| w.as_i64().or_else(|| w.as_f64().map(|f| f as i64)).or_else(|| w.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0).min(20000))
        .sum();
    let limit = cfg.timeout_s.max(1) as f64 + extra_ms as f64 / 1000.0 + 5.0 * actions.len() as f64;
    let r = crate::sandbox::run_program(argv, None, Duration::from_secs_f64(limit)).await;
    let res = match r {
        Err(e) => { let _ = std::fs::remove_dir_all(&td); return format!("[error] browser unavailable: {e}"); }
        // Fix (CP1): Python named cfg.timeout_s here although the limit had grown with the actions' waits
        Ok(r) if r.timed_out => { let _ = std::fs::remove_dir_all(&td); return format!("[error] the browser did not finish within {}s", limit.round() as i64); }
        Ok(r) => r,
    };
    let Some(rj) = last_json_line(&res.stdout) else {
        let _ = std::fs::remove_dir_all(&td);
        let e: Vec<char> = res.stderr.chars().collect();
        return format!("[error] browser failed: {}", e[e.len().saturating_sub(800)..].iter().collect::<String>());
    };
    let look = match std::fs::read(&shot) {
        Ok(b) => ask_vlm(ctx, &[b], &format!("{}{question}", py("browser.LOOK")), "image/png", 4096).await,
        Err(_) => "(no screenshot)".into(),
    };
    let mut shot_tokens = 0;
    let attach = ctx.settings.ingest.scan_route == "image";
    if attach {
        if let Ok(b) = std::fs::read(&shot) {
            shot_tokens = attach_image(ctx, b, "image/png", &format!("Screenshot of {path} in headless Chromium, {wait_ms} ms after load"));
        }
    }
    // the later screenshots the actions asked for: (label, after, description, attached tokens)
    let mut later = vec![];
    for sh in rj.get("shots").and_then(Value::as_array).cloned().unwrap_or_default() {
        let f = PathBuf::from(sh.get("path").and_then(Value::as_str).unwrap_or(""));
        let Ok(b) = std::fs::read(&f) else { continue };
        let d = ask_vlm(ctx, &[b.clone()], &format!("{}{question}", py("browser.LOOK")), "image/png", 4096).await;
        let t = if attach {
            attach_image(ctx, b, "image/png", &format!("Screenshot of {path}: {} (after {})", py_str(sh.get("label")), py_str(sh.get("after"))))
        } else { 0 };
        later.push((py_repr(sh.get("label")), py_str(sh.get("after")), d, t));
    }
    let _ = std::fs::remove_dir_all(&td);
    let title = match rj.get("title") { Some(Value::String(s)) => crate::pystr::repr(s), Some(o) => o.to_string(), None => "''".into() };
    let mut lines = vec![format!("{note}[check_page] {path} in headless Chromium, {wait_ms} ms after load. Title: {title}")];
    for (key, label) in [("console", "Console errors and warnings"), ("page_errors", "Uncaught errors"), ("failed", "Failed requests"),
                         ("blocked", "Blocked requests (not on the allowlist)")] {
        let items: Vec<String> = rj.get(key).and_then(|v| v.as_array()).map(|a| a.iter().map(|x| match x { Value::String(s) => s.clone(), o => o.to_string() }).collect()).unwrap_or_default();
        lines.push(format!("{label} ({}):{}", items.len(), if items.is_empty() { " none".into() } else {
            items.iter().take(30).map(|x| format!("\n- {x}")).collect::<String>() }));
    }
    let strs = |k: &str| -> Vec<String> {
        rj.get(k).and_then(Value::as_array).map(|a| a.iter().map(|x| py_str(Some(x))).collect()).unwrap_or_default()
    };
    let controls = strs("controls");
    if !controls.is_empty() {
        lines.push(format!("Buttons and inputs on the page: {}", controls.iter().take(30).cloned().collect::<Vec<_>>().join("; ")));
    }
    if shot_tokens > 0 {
        lines.push(format!("The screenshot is attached after this result (~{shot_tokens} tokens): look at it yourself; the description \
                            below is a second model's."));
    }
    lines.push(format!("What the screen shows:\n{}", crate::pystr::strip(&look)));
    let steps = strs("steps");
    if !steps.is_empty() {
        lines.push(format!("Actions:{}", steps.iter().map(|x| format!("\n- {x}")).collect::<String>()));
    }
    for (i, (label, after, d, t)) in later.into_iter().enumerate() {
        let att = if t > 0 { format!(", attached (~{t} tokens)") } else { String::new() };
        lines.push(format!("Screenshot {}, {label} (after {after}){att}:\n{}", i + 2, crate::pystr::strip(&d)));
    }
    lines.join("\n")
}

fn run_check<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let path = arg_str(&a, "path").unwrap_or_default();
        let question = arg_str(&a, "question").unwrap_or_default();
        if regex::Regex::new(r"(?i)^\s*https?://").unwrap().is_match(&path) {
            return Ok("[error] check_page opens an .html file you made under /work, not a web address. To read a web page, use \
                       web_fetch with that URL.".into());
        }
        let (p, note) = existing_path(ctx, &path).await?;
        let Some(p) = p else { return Ok(note) };
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext != "html" && ext != "htm" {
            return Ok("[error] check_page opens .html files; use read or view_pages for other files".into());
        }
        let wait_ms = arg_i64(&a, "wait_ms").filter(|w| *w != 0).unwrap_or(4000).clamp(500, 20000);
        const BAD_ACTIONS: &str = "[error] actions must be a list of steps, e.g. [{\"click\": \"#play\"}, {\"wait_ms\": 3000}, {\"shot\": \"playing\"}]";
        let actions: Vec<Value> = match a.get("actions") {
            None | Some(Value::Null) => vec![],
            Some(Value::String(t)) => match serde_json::from_str::<Value>(t) {   // a model may send the list as JSON text
                Ok(Value::Array(v)) if v.iter().all(Value::is_object) => v,
                Ok(Value::Null) => vec![],
                _ => return Ok(BAD_ACTIONS.into()),
            },
            Some(Value::Array(v)) if v.iter().all(Value::is_object) => v.clone(),
            Some(_) => return Ok(BAD_ACTIONS.into()),
        };
        let kit = helper("widget_kit_head.html");
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !(name.to_lowercase().ends_with(".widget.html") && kit.exists()) {
            let root = served_root(ctx, &p).await;
            return Ok(check(ctx, &root, &p, &path, &note, &question, wait_ms, &actions).await);
        }
        // the wrapped picture goes to a temporary folder, never next to the user's file
        let td = tmpdir("arcnave_widget_");
        let wrapped = td.join(&name);
        let body = String::from_utf8_lossy(&std::fs::read(&p).unwrap_or_default()).into_owned();
        let head = std::fs::read_to_string(&kit).unwrap_or_default();
        std::fs::write(&wrapped, head + &body).map_err(|e| format!("OSError: {e}"))?;
        let out = check(ctx, &td, &wrapped, &path, &note, &format!("{}{question}", py("browser.PICTURE_LOOK")), wait_ms, &actions).await;
        let _ = std::fs::remove_dir_all(&td);
        Ok(out)
    })
}

// ------------------------------------------------------------------ render_animation

async fn guard(python: &str, code: &str, scene: &str) -> Result<Vec<String>, String> {
    let dir = helper("manim_guard.py").parent().unwrap().to_string_lossy().into_owned();
    let script = "import sys, json\nsys.path.insert(0, sys.argv[1])\nfrom manim_guard import check_scene\n\
                  a = json.loads(sys.argv[2])\nprint(json.dumps(check_scene(a['code'], a['scene'])))";
    let argv = vec![python.into(), "-I".into(), "-c".into(), script.into(), dir, json!({"code": code, "scene": scene}).to_string()];
    let r = crate::sandbox::run_program(argv, None, Duration::from_secs(60)).await?;
    let v = last_json_line(&r.stdout).ok_or_else(|| format!("the scene check failed: {}", r.stderr.trim()))?;
    Ok(v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default())
}

fn run_animation<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let cfg = ctx.settings.manim.clone();
        let code = arg_str(&a, "code").unwrap_or_default();
        let scene = arg_str(&a, "scene").unwrap_or_default();
        let raw = arg_str(&a, "name").filter(|n| !n.is_empty()).unwrap_or_else(|| "animation".into()).to_lowercase();
        let mut name: String = regex::Regex::new(r"[^a-z0-9_-]+").unwrap().replace_all(&raw, "_").trim_matches('_').chars().take(40).collect();
        if name.is_empty() {
            name = "animation".into();
        }
        let problems = match guard(&cfg.python, &code, &scene).await { Ok(p) => p, Err(e) => return Ok(format!("[error] manim unavailable: {e}")) };
        if !problems.is_empty() {
            return Ok(format!("[error] scene not allowed, nothing rendered:\n- {}", problems.join("\n- ")));
        }
        let work = ctx.sandbox.read().await.host_path("/work").map_err(super::perm)?;
        let td = tmpdir("arcnave_manim_");
        let args = json!({"code": code, "scene": scene, "name": name, "out_dir": td.to_string_lossy(), "font": cfg.font, "quality": cfg.quality});
        let argv = vec![cfg.python.clone(), "-I".into(), helper("manim_run.py").to_string_lossy().into_owned(), args.to_string()];
        let res = crate::sandbox::run_program(argv, Some(td.to_string_lossy().into_owned()), Duration::from_secs(cfg.timeout_s.max(1) as u64)).await;
        let finish = |s: String| { let _ = std::fs::remove_dir_all(&td); Ok(s) };
        let res = match res {
            Err(e) => return finish(format!("[error] manim unavailable: {e}")),
            Ok(r) if r.timed_out => return finish(format!("[error] the render did not finish within {}s; make the scene shorter or simpler \
                                                          (fewer objects, about 10 s of animation)", cfg.timeout_s)),
            Ok(r) => r,
        };
        let Some(r) = last_json_line(&res.stdout) else {
            let e: Vec<char> = res.stderr.chars().collect();
            return finish(format!("[error] render failed: {}", e[e.len().saturating_sub(800)..].iter().collect::<String>()));
        };
        if r.get("ok").and_then(|v| v.as_bool()) != Some(true) {
            let e = match r.get("error") { Some(Value::String(s)) => s.clone(), Some(o) => o.to_string(), None => String::new() };
            return finish(format!("[error] render failed, nothing saved:\n{}", e.chars().take(1500).collect::<String>()));
        }
        let dest = work.join(format!("{name}.mp4"));
        if let Err(e) = std::fs::copy(r["mp4"].as_str().unwrap_or(""), &dest) {
            return finish(format!("[error] render failed: could not save the video: {e}"));
        }
        let size_kb = std::fs::metadata(&dest).map(|m| m.len() / 1024).unwrap_or(0);
        let (mut look, mut shot_tokens) = ("(no frames)".to_string(), 0);
        if let Some(fr) = r.get("frames").and_then(|f| f.as_str()).filter(|f| Path::new(f).exists()) {
            let data = std::fs::read(fr).unwrap_or_default();
            look = ask_vlm(ctx, &[data.clone()], py("animation.LOOK"), "image/png", 4096).await;
            if ctx.settings.ingest.scan_route == "image" {
                shot_tokens = attach_image(ctx, data, "image/png", &format!("Three frames of {name}.mp4 (15 %, 50 %, 85 %)"));
            }
        }
        let _ = std::fs::remove_dir_all(&td);
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.insert(format!("/work/{name}.mp4"));
        let dur = match r.get("duration") { Some(Value::Null) | None => "None".to_string(), Some(v) => crate::llm::py_dumps(v) };
        let mut lines = vec![format!("[render_animation] saved /work/{name}.mp4 ({dur} s, {size_kb} KB). The chat shows it under your answer \
                                      by itself; do not paste the code or a link in the answer.")];
        if shot_tokens > 0 {
            lines.push(format!("Three frames are attached after this result (~{shot_tokens} tokens): look at them yourself; the description \
                                below is a second model's."));
        }
        lines.push(format!("What the frames show:\n{}", crate::pystr::strip(&look)));
        Ok(lines.join("\n"))
    })
}

// ------------------------------------------------------------------ make_picture

pub const FIX_ROUNDS: usize = 2;
const PIC_MAX_TOKENS: i64 = 16000;
const PIC_THINKING: i64 = 3000;
const PIC_TIMEOUT_S: u64 = 300;
const PROBE_TIMEOUT_S: u64 = 60;
/// 2026-11-29 (owner's chat "Simple Chat Greeting": the picture "could not be drawn"; its trajectory: `"problems": ["not
/// finished within 300 s"], "rounds": []`, so the first draw call never came back, and the answer waited 290 s for it).
/// Past pictures took 20-35 s, with spikes of 170-265 s from the model service. The call was not streamed, so a stalled
/// request was waited out blind for the whole 300 s. Anthropic's Messages API guidance for long requests: stream them
/// ("we strongly recommend using streaming" for long-running requests, so the connection shows progress and an idle one
/// can be dropped). Now the draw call streams; if no token (thinking or text) arrives for PIC_STALL_S it is dropped and
/// sent once more while time is left; time to first token and stalls go into the trajectory's rounds.
const PIC_STALL_S: u64 = 60;

/// 2026-11-29 owner ("picture load aagrapa live widget varanum ethume kaatala loading creating mari"): the picture job
/// says what it is doing while it works, so the chat can show a live "creating" card under the answer instead of
/// nothing (Claude shows an artifact while it is being written; ChatGPT shows a "Creating image" placeholder that fills
/// in). Events `picture_progress` {phase: thinking | drawing | checking, round, tokens}, at most about one a second.
#[derive(Clone)]
struct PicProg {
    bus: std::sync::Arc<crate::events::EventBus>,
    session: String,
}
impl PicProg {
    fn emit(&self, phase: &str, round: usize, tokens: u64) {
        self.bus.emit(&self.session, "picture_progress", crate::data!("phase" => phase, "round" => round as i64, "tokens" => tokens as i64));
    }
}

/// One streamed picture call with the stall rule above. Returns the reply and (first-token seconds, stalls seen).
async fn pic_call(llm: &crate::llm::LlmClient, msgs: &[Value], o: &crate::llm::RequestOpts, deadline: std::time::Instant,
                  prog: Option<(&PicProg, usize)>)
                  -> (Result<crate::llm::LlmResult, crate::llm::LlmError>, Option<f64>, usize) {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    let mut stalls = 0;
    let mut first: Option<f64> = None;
    loop {
        let t1 = std::time::Instant::now();
        let last = Arc::new(AtomicU64::new(0));            // ms after t1 of the latest token; 0 = none yet
        let fst = Arc::new(AtomicU64::new(0));             // ms after t1 of the first token
        let (seen, seen1) = (last.clone(), fst.clone());
        let pg = prog.map(|(p, n)| (p.clone(), n));
        let (mut chunks, mut sent_at, mut sent_phase) = (0u64, 0u64, "");
        let mut on = move |e: crate::llm::StreamEvent| {
            let now = (t1.elapsed().as_millis() as u64).max(1);
            let _ = seen1.compare_exchange(0, now, Ordering::Relaxed, Ordering::Relaxed);
            seen.store(now, Ordering::Relaxed);
            chunks += 1;
            if let Some((p, n)) = &pg {
                let phase = if matches!(e, crate::llm::StreamEvent::Reasoning(_)) { "thinking" } else { "drawing" };
                if phase != sent_phase || now.saturating_sub(sent_at) >= 800 {
                    p.emit(phase, *n, chunks);
                    sent_at = now;
                    sent_phase = phase;
                }
            }
        };
        let watch = {
            let last = last.clone();
            async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    let now = t1.elapsed().as_millis() as u64;
                    if now.saturating_sub(last.load(Ordering::Relaxed)) > PIC_STALL_S * 1000 { break; }
                }
            }
        };
        let r = tokio::select! {
            r = llm.stream(msgs, o, &|| false, &mut on) => Some(r),
            _ = watch => None,
        };
        let f = fst.load(Ordering::Relaxed);
        if first.is_none() && f > 0 {
            first = Some((f as f64 / 100.0).round() / 10.0);
        }
        match r {
            Some(res) => return (res, first, stalls),
            None => {
                stalls += 1;
                let left = deadline.saturating_duration_since(std::time::Instant::now()).as_secs();
                if stalls >= 2 || left < PIC_STALL_S {
                    return (Err(crate::llm::LlmError(format!("stalled: no tokens for {PIC_STALL_S} s ({stalls}x)"))), first, stalls);
                }
            }
        }
    }
}

/// (picture fragment, the try line after it).
pub fn extract(text: &str) -> (String, String) {
    let re = regex::Regex::new(r"(?s)```widget:html[ \t]*\r?\n(.*?)```").unwrap();
    if let Some(m) = re.captures(text) {
        let after = crate::pystr::strip(&text[m.get(0).unwrap().end()..]).to_string();
        let first = crate::pystr::splitlines(&after).first().map(|l| crate::pystr::strip(l).to_string()).unwrap_or_default();
        return (crate::pystr::strip(&m[1]).to_string(), first);
    }
    if let (Some(i), Some(j)) = (text.find("<svg"), text.rfind("</script>")) {
        if j > i {
            let end = j + "</script>".len();
            let rest = crate::pystr::strip(&text[end..]).to_string();
            let first = crate::pystr::splitlines(&rest).first().map(|l| crate::pystr::strip(l).to_string()).unwrap_or_default();
            return (crate::pystr::strip(&text[i..end]).to_string(), first);
        }
    }
    (String::new(), String::new())
}

/// A JSON list of {"old", "new"} edits applied in place; None when the reply is not such a list or an old text is not
/// found exactly once.
pub fn apply_edits(fragment: &str, reply: &str) -> Option<String> {
    let s = crate::pystr::strip(reply);
    let m = regex::Regex::new(r"(?s)\[\s*\{.*\}\s*\]").unwrap().find(s)?;
    let edits: Value = serde_json::from_str(m.as_str()).ok()?;
    let list = edits.as_array()?;
    if list.is_empty() {
        return None;
    }
    let mut out = fragment.to_string();
    for e in list {
        let (old, new) = (e.get("old")?.as_str()?, e.get("new")?.as_str()?);
        if old.is_empty() || out.matches(old).count() != 1 {
            return None;
        }
        out = out.replacen(old, new, 1);
    }
    Some(out)
}

async fn probe(python: &str, fragment: &str) -> Value {
    let td = tmpdir("arcnave_pic_");
    let body = td.join("picture.html");
    let _ = std::fs::write(&body, fragment);
    let args = json!({"head": helper("widget_kit_head.html").to_string_lossy(), "body": body.to_string_lossy()});
    let argv = vec![python.into(), helper("picture_probe.py").to_string_lossy().into_owned(), args.to_string()];
    let r = crate::sandbox::run_program(argv, None, Duration::from_secs(PROBE_TIMEOUT_S)).await;
    let _ = std::fs::remove_dir_all(&td);
    match r {
        Ok(r) if !r.timed_out => last_json_line(&r.stdout).unwrap_or_else(|| json!({"problems": [], "error": "JSONDecodeError: no result"})),
        Ok(_) => json!({"problems": [], "error": "TimeoutError: the picture check did not finish"}),
        Err(e) => json!({"problems": [], "error": e.chars().take(300).collect::<String>()}),
    }
}

struct PicJob {
    llm: crate::llm::LlmClient,
    python: String,
    question: String,
    topic: String,
    lang: String,
    plan: String,
}

// 2026-11-29 owner (a "Mobile towers" picture: "illustration meaningless ah iruku, model think panratha harness generate
// pana mudiyalanu nenaikren"). The teacher's plan named phone, tower, base station, exchange and core network, but the
// picture had two labels in a side column joined by long dashed lines and no label on the phone, the building or the
// 2026-11-29: a Tanglish question was sent as lang "ta" ("ta for a Tamil or Tanglish question"), so captions came in
// Tamil script (reply-tests x01); owner rule: Tanglish gets Tanglish. lang "tanglish" added.
// box: prompts.PICTURE_SYSTEM itself said "at most 4" labels, "right-aligned in the label column" with "a thin dashed
// line". Rewritten from Anthropic's diagramming guidance (artifact-diagramming skill: "Depict the mechanism, not its
// name"; "put the meaning on the mark itself"; "Label the arrows"; "Match complexity to the stakes ... no forced
// minimalism"): every object the plan names is drawn and labelled on or beside itself, the moving thing is labelled
// with what it is, and the read-through checks the plan is covered.
/// 2026-11-29 (Rust-only wording; py_prompts.json keeps the Python text): the picture kit now scales a part about its
/// own centre (apps/web/js/widgetkit.js place(), CSS Transforms transform-box: fill-box; transform-origin: center), so
/// the prompt says so.
pub const PIC_SCALE_OLD: &str = "rotate about ox,oy, scale, opacity)";
pub const PIC_SCALE_NEW: &str = "rotate about ox,oy, scale about the part's own centre or about ox,oy, opacity)";
/// 2026-11-29 (owner: "illustration vera mari idea pani kamikanum think and decide"): the solar picture redrew the
/// answer's table on 8 orbit rings, and a system-prompt line alone was followed in 1 of 2 Qwen 3.8 Flash runs. The plan
/// field is read at the moment of the call (Anthropic tool use, "Provide extremely detailed descriptions ... by far the
/// most important factor in tool performance"); the rule is the artifact-diagramming guidance ("Depict the mechanism,
/// not its name", "If a sentence says it faster, write the sentence", "One figure, one claim"). Rust-only wording; the
/// Python-parity schema test maps it back with PIC_PLAN_DESC_OLD.
pub const PIC_PLAN_DESC_OLD: &str = "the parts to draw; 3 to 6 steps in order, each one stage with a short caption in the user's language; the numbers your answer uses; a slider only if a number changes the result";
pub const PIC_PLAN_DESC: &str = "start with \"Claim:\" and the one idea this picture makes visible that your words and any table cannot show well (how it works step by step, a cause and its effect, a change over time, a true scale, or two cases side by side); never just the topic's name drawn as a labelled diagram or your table redrawn. Then the parts to draw for that claim; 3 to 6 steps in order, each one stage with a short caption in the user's language; the numbers your answer uses; a slider only if a number changes the result";
fn picture_system() -> String { py("prompts.PICTURE_SYSTEM").replace(PIC_SCALE_OLD, PIC_SCALE_NEW) }

async fn draw(j: &PicJob, prog: Option<PicProg>) -> Value {
    let user = format!("Student's question: {}\nLanguage for captions, labels and the try line: {}\nTopic: {}\nThe teacher's plan: {}\n\n\
                        Write the ```widget:html block now, then the one try line.",
                       j.question.chars().take(1500).collect::<String>(), match j.lang.as_str() { "ta" => "Tamil (Tamil script)", "tanglish" => "Tanglish (Tamil words in English letters, as the student wrote)", _ => "English" }, j.topic, j.plan);
    let mut msgs = vec![json!({"role": "system", "content": picture_system()}), json!({"role": "user", "content": user})];
    let t0 = std::time::Instant::now();
    let (mut fragment, mut try_line, mut problems, mut rounds) = (String::new(), String::new(), Vec::<String>::new(), vec![]);
    for n in 0..=FIX_ROUNDS {
        let t1 = std::time::Instant::now();
        let o = crate::llm::RequestOpts { max_tokens: Some(PIC_MAX_TOKENS), thinking_budget: Some(PIC_THINKING), ..Default::default() };
        let deadline = t0 + Duration::from_secs(PIC_TIMEOUT_S);
        if let Some(p) = &prog { p.emit("thinking", n, 0); }
        let (res, ttft, stalls) = pic_call(&j.llm, &msgs, &o, deadline, prog.as_ref().map(|p| (p, n))).await;
        let res = match res { Ok(r) => r, Err(e) => {
            problems = vec![format!("LLMError: {e}").chars().take(300).collect()];
            rounds.push(json!({"round": n, "how": "failed", "first_token_s": ttft, "stalls": stalls, "llm_s": (t1.elapsed().as_secs_f64() * 10.0).round() / 10.0}));
            break;
        } };
        let mut how = "draw";
        if n > 0 && !fragment.is_empty() {
            if let Some(ed) = apply_edits(&fragment, &res.content) {
                fragment = ed;
                how = "edit";
            } else {
                let (new, nt) = extract(&res.content);
                if !new.is_empty() {
                    fragment = new;
                    if !nt.is_empty() {
                        try_line = nt;
                    }
                    how = "rewrite";
                }
            }
        } else {
            (fragment, try_line) = extract(&res.content);
        }
        let chk = if fragment.is_empty() { problems = vec!["no ```widget:html block in the reply".into()]; json!({}) } else {
            if let Some(p) = &prog { p.emit("checking", n, res.completion_tokens as i64 as u64); }
            let c = probe(&j.python, &fragment).await;
            problems = c.get("problems").and_then(|p| p.as_array()).map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
            c
        };
        let check_s = t1.elapsed().as_secs_f64() - res.latency_s;
        rounds.push(json!({"round": n, "how": how, "llm_s": (res.latency_s * 10.0).round() / 10.0, "out_tokens": res.completion_tokens, "first_token_s": ttft, "stalls": stalls,
                           "check_s": (check_s * 10.0).round() / 10.0, "problems": problems, "check_error": chk.get("error").cloned().unwrap_or(json!(""))}));
        if problems.is_empty() {
            break;
        }
        msgs.push(json!({"role": "assistant", "content": res.content}));
        if fragment.is_empty() {
            msgs.push(json!({"role": "user", "content": "There was no ```widget:html block. Send the whole block and the try line."}));
            continue;
        }
        // str.format: the template's {{ }} become braces first, then the two fields are filled
        let tmpl = py("picture.FIX_ASK").replace("{{", "{").replace("}}", "}");
        msgs.push(json!({"role": "user", "content": tmpl.replacen("{problems}", &problems.join("\n- "), 1).replacen("{block}", &fragment, 1)}));
    }
    json!({"fragment": fragment, "try": try_line, "problems": problems, "rounds": rounds, "s": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0})
}

async fn picture_job(j: PicJob, session: String, bus: std::sync::Arc<crate::events::EventBus>) -> Value {
    bus.emit(&session, "picture_start", crate::data!("topic" => j.topic.clone()));
    let prog = PicProg { bus: bus.clone(), session: session.clone() };
    let mut r = match tokio::time::timeout(Duration::from_secs(PIC_TIMEOUT_S), draw(&j, Some(prog))).await {
        Ok(v) => v,
        Err(_) => json!({"fragment": "", "try": "", "problems": [format!("not finished within {PIC_TIMEOUT_S} s")], "rounds": [], "s": PIC_TIMEOUT_S}),
    };
    let fragment = r["fragment"].as_str().unwrap_or("").to_string();
    let problems: Vec<String> = r["problems"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
    let fatal = fragment.is_empty() || problems.iter().any(|p| ["script error", "the script uses", "no step player", "no <svg"].iter().any(|s| p.starts_with(s)));
    r["shown"] = json!(!fatal);
    r["text"] = json!(if fatal {
        if j.lang != "ta" { "\n\n_(The picture could not be drawn this time. Ask again for a picture if you want one.)_".to_string() }
        else { "\n\n_(இந்த முறை படத்தை வரைய முடியவில்லை. படம் வேண்டுமெனில் மீண்டும் கேளுங்கள்.)_".to_string() }
    } else {
        let t = r["try"].as_str().unwrap_or("");
        format!("\n\n```widget:html\n{fragment}\n```\n{}", if t.is_empty() { String::new() } else { format!("\n{t}") })
    });
    bus.emit(&session, "picture_done", crate::data!("shown" => !fatal, "problems" => problems, "seconds" => r["s"].clone()));
    r
}

fn run_picture<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if !ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).picture_tasks.is_empty() {
            return Ok("[error] one picture per answer: it is already being drawn. Write the answer now.".into());
        }
        let Some(llm) = ctx.llm.clone() else { return Ok("[error] no model available to draw the picture".into()) };
        let job = PicJob { llm, python: ctx.settings.browser.python.clone(), question: ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).user_task.clone(),
                           topic: arg_str(&a, "topic").unwrap_or_default().chars().take(200).collect(),
                           lang: match arg_str(&a, "lang").as_deref() { Some("ta") => "ta".into(), Some("tanglish") => "tanglish".into(), _ => "en".into() },
                           plan: arg_str(&a, "plan").unwrap_or_default().chars().take(3000).collect() };
        let bus = ctx.events.clone().unwrap_or_else(|| crate::events::bus().clone());
        let h = tokio::spawn(picture_job(job, ctx.session_id.clone(), bus));
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).picture_tasks.push(h);
        Ok("[started] The picture is being drawn and checked in the background; the app adds it under your answer with its own line \
            on what to try. Now write the answer: the explanation and the real-life example. Do not write picture code, describe its \
            steps, or say it is missing.".into())
    })
}

// ------------------------------------------------------------------ transcribe_pages

pub const MAX_PAGES_PER_CALL: usize = 60;

/// /work/rows/<pdf name>: one folder per document (+ 6 characters of an upload's hash).
/// TR2: letters, digits and combining marks are kept (Python's isalnum() drops Tamil vowel signs, so தமிழ்.pdf became
/// /work/rows/தம_ழ and names that differ only in vowel signs could share a folder).
pub fn rows_dir(pdf: &Path, man: &Value) -> String {
    use unicode_general_category::{get_general_category as gc, GeneralCategory as G};
    let keep = |c: char| c.is_alphanumeric() || matches!(gc(c), G::NonspacingMark | G::SpacingMark | G::EnclosingMark) || "-_.".contains(c);
    let stem: String = pdf.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default().chars()
        .map(|c| if keep(c) { c } else { '_' }).collect();
    let mut stem: String = stem.trim_matches(['.', '_']).chars().take(60).collect();
    if stem.is_empty() {
        stem = "document".into();
    }
    let h = man.get("hash").and_then(|h| h.as_str()).unwrap_or("");
    let suffix = if regex::Regex::new(r"^[0-9a-f]{16}$").unwrap().is_match(h) { format!("_{}", &h[..6]) } else { String::new() };
    format!("{}/{stem}{suffix}", py("transcribe.OUT_DIR"))
}

fn table_lines(text: &str) -> Vec<String> {
    let sep = regex::Regex::new(r"^\s*\|[\s:\-|]+\|\s*$").unwrap();
    crate::pystr::splitlines(text).into_iter().filter(|l| crate::pystr::strip(l).starts_with('|') && !sep.is_match(l)).map(String::from).collect()
}

async fn one_page(ctx: &ToolContext, pdf: &Path, pg: usize, rot: i64, focus: &str) -> (String, String) {
    let cfg = ctx.settings.ingest.clone();
    let pp = pdf.to_path_buf();
    let long = cfg.vlm_long_side_px.max(1) as u32;
    let img = match tokio::task::spawn_blocking(move || render_pdf_page_long_side(&pp, pg, long)).await.map_err(|e| e.to_string()).and_then(|r| r) {
        Ok(i) => if rot != 0 { prepare_image(&i, MAX_IMAGE_PX, rot, None, 1.0, 0).map(|r| r.0).unwrap_or(i) } else { i },
        Err(e) => return (String::new(), format!("render failed: {e}").chars().take(200).collect()),
    };
    let name = pdf.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tail = if crate::pystr::strip(focus).is_empty() { String::new() } else { format!("\nWhat matters on this page: {}", crate::pystr::strip(focus)) };
    let mut content = image_content_parts(&[img], "image/jpeg");
    content.push(json!({"type": "text", "text": format!("This is page {pg} of {name}. {}{tail}", py("ingest.VLM_PROMPT"))}));
    let msgs = vec![json!({"role": "user", "content": content})];
    let Some(llm) = &ctx.llm else { return (String::new(), "no vision model".into()) };
    let (mut txt, mut issue) = (String::new(), String::new());
    for t in &cfg.vlm_temperatures {
        let o = crate::llm::RequestOpts { enable_thinking: Some(false), max_tokens: Some(cfg.vlm_page_max_tokens), reasoning_effort: Some("low".into()),
                                         temperature: Some(*t), ..Default::default() };
        match llm.chat(&msgs, &o).await {
            Err(e) => { issue = format!("vision call failed: LLMError: {e}").chars().take(200).collect(); continue; }
            Ok(r) => {
                txt = r.content;
                if !(r.finish_reason == "stop" || r.finish_reason.is_empty()) {
                    issue = format!("cut off ({}) at {} tokens", r.finish_reason, cfg.vlm_page_max_tokens);
                } else if (crate::pystr::strip(&txt).chars().count() as i64) < cfg.vlm_min_chars {
                    issue = "empty".into();
                } else {
                    return (txt, String::new());
                }
            }
        }
    }
    (txt, issue)
}

fn run_transcribe<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if ctx.llm.is_none() {
            return Ok("[error] no vision model available".into());
        }
        let path = arg_str(&a, "path").unwrap_or_default();
        let focus = arg_str(&a, "focus").unwrap_or_default();
        let (p, note) = existing_path(ctx, &path).await?;
        let Some(p) = p else { return Ok(note) };
        if p.extension().map(|e| e.to_string_lossy().to_lowercase()) != Some("pdf".into()) {
            return Ok("[error] transcribe_pages reads PDF files; look at an image file with view_pages".into());
        }
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let pp = p.clone();
        let n = tokio::task::spawn_blocking(move || pdf_page_count(&pp)).await.unwrap_or(0) as i64;
        if n <= 0 {
            return Ok(format!("[error] could not read the page count of {name}"));
        }
        let mut want: Vec<i64> = a.get("pages").and_then(|v| v.as_array()).filter(|x| !x.is_empty())
            .map(|x| x.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_else(|| (1..=n).collect());
        let mut seen = std::collections::HashSet::new();
        want.retain(|x| seen.insert(*x)); // TR1: a page asked twice is transcribed once
        let bad: Vec<String> = want.iter().filter(|x| !(1..=n).contains(*x)).map(|x| x.to_string()).collect();
        if !bad.is_empty() {
            return Ok(format!("[error] page(s) [{}] do not exist: {name} has {n} pages (1-{n})", bad.join(", ")));
        }
        if want.len() > MAX_PAGES_PER_CALL {
            return Ok(format!("[error] {} pages asked for; at most {MAX_PAGES_PER_CALL} per call. Transcribe pages {}-{} first, then the rest",
                              want.len(), want[0], want[MAX_PAGES_PER_CALL - 1]));
        }
        let man = {
            let mf = p.parent().map(|d| d.join("manifest.json")).filter(|m| m.is_file());
            mf.and_then(|m| std::fs::read_to_string(m).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(json!({}))
        };
        let out_name = rows_dir(&p, &man);
        let out_dir = ctx.sandbox.read().await.host_path(&out_name).map_err(super::perm)?;
        std::fs::create_dir_all(&out_dir).map_err(|e| format!("OSError: {e}"))?;
        let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(ctx.settings.ingest.vlm_parallel.max(1) as usize));
        let futs = want.iter().map(|&pg| {
            let (sem, p, man, out_dir, out_name, focus, name) = (sem.clone(), p.clone(), man.clone(), out_dir.clone(), out_name.clone(), focus.clone(), name.clone());
            async move {
                let (txt, issue) = {
                    let _permit = sem.acquire().await;
                    let rot = page_rotation(ctx, &p, &man, pg as usize).await;
                    one_page(ctx, &p, pg as usize, rot, &focus).await
                };
                let fname = format!("page_{pg:03}.md");
                let _ = std::fs::write(out_dir.join(&fname), &txt);
                if let Some(b) = &ctx.events {
                    b.emit(&ctx.session_id, "transcribe_progress", crate::data!("file" => name, "page" => pg, "issue" => issue.clone()));
                }
                let rows = table_lines(&txt);
                let first = if rows.len() > 1 { rows[1].clone() } else { rows.first().cloned().unwrap_or_default() };
                (pg, format!("{out_name}/{fname}"), rows.len(), txt.chars().count(), issue, first, rows.last().cloned().unwrap_or_default())
            }
        });
        let mut res = futures_util::future::join_all(futs).await;
        res.sort_by_key(|r| r.0);
        let mut lines = vec![format!("[transcribe_pages] {} page(s) of {name}, one page per vision call (thinking off), written to \
                                      {out_name}/page_NNN.md (this folder holds only {name}):", res.len())];
        for (pg, file, nrows, chars, issue, first, last) in &res {
            let mut s = format!("- {file}: {nrows} table lines, {chars} chars");
            if !issue.is_empty() {
                s += &format!("  [NOT read cleanly: {issue}; look at page {pg} with view_pages]");
            }
            lines.push(s);
            if !first.is_empty() {
                lines.push(format!("    first row: {}", first.chars().take(200).collect::<String>()));
            }
            if !last.is_empty() && last != first {
                lines.push(format!("    last row:  {}", last.chars().take(200).collect::<String>()));
            }
        }
        let failed: Vec<i64> = res.iter().filter(|r| !r.4.is_empty()).map(|r| r.0).collect();
        scan_record(ctx, &p.to_string_lossy(), "ocr", &want);
        scan_record(ctx, &p.to_string_lossy(), "unclear", &failed);
        if !failed.is_empty() {
            let warn = format!("WARNING: {} of {} pages were NOT read cleanly (pages {}); their rows are incomplete. Look at each of them \
                                with view_pages before you answer, or name them in your answer as pages you could not read. Do not say \
                                every page was read.", failed.len(), res.len(), failed.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
            lines.insert(1, warn.clone());
            lines.push(warn);
        }
        lines.push("Each page was read on its own and can contain misread digits. Parse the pipe tables of these files with one Python \
                    script (load the files; never paste rows into the script), and check that each page's first balance or serial number \
                    follows the previous page's last one before you report totals.".into());
        Ok(lines.join("\n"))
    })
}

fn browser_on(s: &crate::config::Settings) -> bool {
    !s.browser.python.is_empty()
}
fn manim_on(s: &crate::config::Settings) -> bool {
    !s.manim.python.is_empty()
}
fn picture_on(s: &crate::config::Settings) -> bool {
    s.fixes.picture_job && !s.browser.python.is_empty()
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool { name: "check_page", description: "Open an HTML page from /work in a real headless browser (Chromium, WebGL works) and report the console errors and warnings, uncaught errors, failed or blocked requests, and what the screen shows. Use it after you write or change a web page, and before you say the page works; a page that throws an error often shows only a blank or black screen. External scripts and fonts load only when Web is on. It does not read PDFs or images; use view_pages for those. A file named *.widget.html is opened as a ```widget:html picture, inside the app's picture kit (window.Arcnave, styled controls), and also checked for misplaced labels. The first screenshot is the page just after load. For a page that changes when used (a Play button, a slider, steps, a game), add actions so you also look at the states the user will see, above all the main moment (for example: click Play and wait, or move the slider to the middle, then a shot); the result lists the page's buttons and inputs to name in actions.".into(),
               parameters: json!({"type": "object", "properties": {
                   "path": {"type": "string", "description": "the .html file under /work"},
                   "question": {"type": "string", "description": "optional: what to look for on the screenshots", "default": ""},
                   "wait_ms": {"type": "integer", "description": "time to let scripts run after load (ms)", "default": 4000},
                   // 2026-11-15: Anthropic webapp-testing skill (interact with elements, screenshot before and after)
                   "actions": {"type": "array", "description": "optional steps run in order after the first screenshot, each an object with one key: {\"click\": selector}, {\"fill\": selector, \"value\": text} (also sets a range slider), {\"press\": key}, {\"wait_ms\": n}, {\"shot\": label} = take a screenshot now. Selectors are Playwright selectors: #id, CSS, text=Play. At most 12 steps and 4 shots.",
                               "items": {"type": "object"}, "default": []}}, "required": ["path"]}),
               run: run_check, read_only: true, schema_fn: None, available: Some(browser_on) },
        Tool { name: "transcribe_pages", description: format!("Transcribe pages of a scanned PDF one page per call: each page is read on its own by the vision model (thinking off) and written to /work/rows/<pdf name>/page_NNN.md (one folder per PDF; the result names the exact folder), tables as pipe tables with every row. Use it for a table or statement that runs over several scanned pages (bank statements, mark lists, registers) instead of reading the rows into your own reply or thinking. Then parse that folder's page_*.md files with one Python script, and check each page's first balance or serial number against the previous page's last one. It does not answer questions; for a question about a page, look at the page itself."),
               parameters: json!({"type": "object", "properties": {
                   "path": {"type": "string", "description": "PDF path under /work"},
                   "pages": {"type": "array", "items": {"type": "integer"}, "description": format!("1-based page numbers, at most {MAX_PAGES_PER_CALL} per call (default: every page)")},
                   "focus": {"type": "string", "description": "optional: what matters on these pages, e.g. the table's columns"}}, "required": ["path"]}),
               run: run_transcribe, read_only: false, schema_fn: None, available: None },
        Tool { name: "render_animation", description: "Render one short Manim animation (Manim Community, `from manim import *`) to an mp4 video that the chat shows under your answer. Write one Scene subclass with construct(self); use Text for all words and formulas (LaTeX, Tex and MathTex are not installed; Tamil text works). Only manim, math, random and numpy may be imported; no files, no network. The background is dark (#14191f) and Text is light by default; use bright colours (BLUE, YELLOW, GREEN, RED, ORANGE, TEAL). Returns the video length and three frames to check; fix and render again if something is wrong.".into(),
               parameters: json!({"type": "object", "properties": {
                   "code": {"type": "string", "description": "the complete Python source of the scene"},
                   "scene": {"type": "string", "description": "the Scene class name to render"},
                   "name": {"type": "string", "description": "file name for the video, a few words in snake_case, e.g. bus_brake_inertia"}},
                   "required": ["code", "scene", "name"]}),
               run: run_animation, read_only: false, schema_fn: None, available: Some(manim_on) },
        Tool { name: "make_picture", description: "Draw the interactive picture for a concept doubt in the background, only when the user asks for a picture or says the explanation was not clear (a concept doubt or a real-life example alone is no reason): a second model draws a step player from your plan and checks it in a real browser, and the app shows it under your answer when it is ready. Call it first, before you write the answer, at most once per answer; then write the explanation and the real-life example. Do not write picture code yourself. Not for a Lab simulation (write the widget:lab block).".into(),
               parameters: json!({"type": "object", "properties": {
                   "topic": {"type": "string", "description": "the concept, in a few words"},
                   "lang": {"type": "string", "enum": ["ta", "tanglish", "en"], "description": "ta for a question in Tamil script, tanglish for Tamil typed in English letters, else en"},
                   "plan": {"type": "string", "description": PIC_PLAN_DESC}},
                   "required": ["topic", "lang", "plan"]}),
               run: run_picture, read_only: true, schema_fn: None, available: Some(picture_on) },
    ]
}
