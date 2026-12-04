//! view_pages / read_media (port of harness/tools/docs.py): PDF pages rendered with poppler's pdftoppm and either
//! attached to the agent's own context with each page's text (ingest.scan_route "image", Claude's PDF design) or sent
//! one page per call to the vision model (the older route). Image work (rotate, crop, resize, re-encode) that Pillow
//! did in Python is done with the pure-Rust `image` crate.
//!
//! Change from Python (D1): poppler is also found in <repo>\tools\poppler\*\Library\bin when it is not on PATH (the
//! desktop app ships it there); Python found it only through PATH.

use super::{arg_str, existing_path, Tool, ToolContext, ToolFuture};
use crate::pystr;
use serde_json::{json, Map, Value};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const IMAGE_EXTS: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".gif"];
pub const WHOLE_PDF_MAX_PAGES: usize = 10;
pub const MAX_IMAGE_PX: u32 = 8000;
pub const MAX_ZOOM: f64 = 4.0;
pub const DEFAULT_QUESTION: &str = "Transcribe all substantive text in document order, no summary. Write every table as a pipe table (| a | b |), one row per line, every number exactly as printed. Describe each chart or figure and read off its values. List every data point or row you see before any conclusion.";
pub const SCAN_NOTE: &str = "[scan page:";
pub const ROTATE_PROMPT: &str = "Is the text on this image upright? Answer with one number only: 0 if it is upright, otherwise how many degrees the image must be turned clockwise to make the text upright: 90, 180 or 270.";
pub const ROTATE_LONG_SIDE: u32 = 768;
pub const ROTATE_MAX_ASKS: usize = 4;

#[derive(Debug, Clone)]
pub struct AttachedImage {
    pub mime: String,
    pub data: Vec<u8>,
    pub label: String,
    pub tokens: i64,
}

// ------------------------------------------------------------------ poppler

/// A poppler program: on PATH, else the copy the desktop app ships in <repo>\tools\poppler (D1).
pub fn poppler(name: &str) -> PathBuf {
    if let Some(p) = crate::sandbox::which(name) {
        return p;
    }
    if let Some(repo) = crate::config::install_root().parent() {
        if let Ok(rd) = std::fs::read_dir(repo.join("tools").join("poppler")) {
            for e in rd.flatten() {
                let exe = e.path().join("Library").join("bin").join(format!("{name}{}", if cfg!(windows) { ".exe" } else { "" }));
                if exe.is_file() {
                    return exe;
                }
            }
        }
    }
    PathBuf::from(name)
}

/// Run a program to its end (or kill it at the timeout); (stdout, stderr, ok).
fn run(prog: &Path, args: &[String], timeout: Duration) -> Result<(Vec<u8>, Vec<u8>, bool), String> {
    let mut c = Command::new(prog);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn().map_err(|e| format!("FileNotFoundError: {} ({e})", prog.display()))?;
    let mut out = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let to = std::thread::spawn(move || { let mut b = vec![]; let _ = std::io::Read::read_to_end(&mut out, &mut b); b });
    let te = std::thread::spawn(move || { let mut b = vec![]; let _ = std::io::Read::read_to_end(&mut err, &mut b); b });
    let t0 = Instant::now();
    let ok = loop {
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            break st.success();
        }
        if t0.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("TimeoutExpired: {} timed out after {} seconds", prog.display(), timeout.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    Ok((to.join().unwrap_or_default(), te.join().unwrap_or_default(), ok))
}

pub fn pdf_page_count(pdf: &Path) -> usize {
    let Ok((o, _, _)) = run(&poppler("pdfinfo"), &[pdf.to_string_lossy().into_owned()], Duration::from_secs(30)) else { return 0 };
    for line in String::from_utf8_lossy(&o).lines() {
        if line.to_lowercase().starts_with("pages:") {
            return line.split(':').nth(1).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        }
    }
    0
}

pub fn pdf_is_encrypted(pdf: &Path) -> bool {
    run(&poppler("pdfinfo"), &[pdf.to_string_lossy().into_owned()], Duration::from_secs(30))
        .map(|(o, e, _)| format!("{}{}", String::from_utf8_lossy(&o), String::from_utf8_lossy(&e)).to_lowercase().contains("incorrect password"))
        .unwrap_or(false)
}

/// One 1-based page as JPEG with its long side scaled to long_side_px.
pub fn render_pdf_page_long_side(pdf: &Path, page: usize, long_side_px: u32) -> Result<Vec<u8>, String> {
    let td = std::env::temp_dir().join(format!("arc-render-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&td).map_err(|e| e.to_string())?;
    let prefix = td.join("p");
    let args: Vec<String> = ["-scale-to", &long_side_px.to_string(), "-f", &page.to_string(), "-l", &page.to_string(),
        "-jpeg", "-jpegopt", "quality=90"].iter().map(|s| s.to_string())
        .chain([pdf.to_string_lossy().into_owned(), prefix.to_string_lossy().into_owned()]).collect();
    let r = run(&poppler("pdftoppm"), &args, Duration::from_secs(120));
    let mut files: Vec<PathBuf> = std::fs::read_dir(&td).map(|rd| rd.flatten().map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "jpg").unwrap_or(false)).collect()).unwrap_or_default();
    files.sort();
    let out = files.first().map(|f| std::fs::read(f).map_err(|e| e.to_string()));
    let _ = std::fs::remove_dir_all(&td);
    match (r, out) {
        (Ok((_, e, true)), Some(Ok(b))) => { let _ = e; Ok(b) }
        (Ok((_, e, _)), _) => Err(format!("CalledProcessError: pdftoppm failed: {}", String::from_utf8_lossy(&e).trim())),
        (Err(e), _) => Err(e),
    }
}

fn tamil_re() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new("[\u{0b80}-\u{0bff}]").unwrap())
}

/// ingest.repair_tamil: U+FFFD inside Tamil two-part vowel signs, split vowel signs, stray zero-width characters.
pub fn repair_tamil(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut t = text.replace("\u{0bc6}\u{0bbe}", "\u{0bca}").replace("\u{0bc7}\u{0bbe}", "\u{0bcb}").replace("\u{0bc6}\u{0bd7}", "\u{0bcc}");
    for (a, b) in [("\u{fffd}\u{0bbe}", "\u{0bca}"), ("\u{0bca}\u{fffd}", "\u{0bca}"), ("\u{fffd}\u{0bc7}", "\u{0bcb}"),
                   ("\u{fffd}\u{0bc6}", "\u{0bca}"), ("\u{fffd}\u{0bb3}", "\u{0bcc}"), ("\u{fffd}", "")] {
        t = t.replace(a, b);
    }
    t.replace(['\u{200c}', '\u{200b}'], "")
}

/// Text layer of one 1-based page (pdftotext, reading order; layout keeps table columns), Tamil repaired.
pub fn pdf_page_text(pdf: &Path, page: usize, layout: bool) -> String {
    let mut args: Vec<String> = vec!["-f".into(), page.to_string(), "-l".into(), page.to_string(), "-enc".into(), "UTF-8".into()];
    if layout {
        args.push("-layout".into());
    }
    args.push(pdf.to_string_lossy().into_owned());
    args.push("-".into());
    let Ok((o, _, _)) = run(&poppler("pdftotext"), &args, Duration::from_secs(60)) else { return String::new() };
    // Python text mode: universal newlines
    let txt = String::from_utf8_lossy(&o).replace("\r\n", "\n").replace('\r', "\n");
    if tamil_re().is_match(&txt) { repair_tamil(&txt) } else { txt }
}

// ------------------------------------------------------------------ images

pub fn image_mime(d: &[u8]) -> &'static str {
    if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if d.starts_with(b"\xff\xd8") {
        "image/jpeg"
    } else if d.len() >= 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

/// (width, height) from the PNG / JPEG header; other formats through the decoder; (0, 0) if unknown.
pub fn image_size(d: &[u8]) -> (u32, u32) {
    if d.starts_with(b"\x89PNG\r\n\x1a\n") && d.len() >= 24 {
        return (u32::from_be_bytes([d[16], d[17], d[18], d[19]]), u32::from_be_bytes([d[20], d[21], d[22], d[23]]));
    }
    if d.starts_with(b"\xff\xd8") {
        let mut i = 2;
        while i + 9 <= d.len() {
            if d[i] != 0xff {
                i += 1;
                continue;
            }
            let mk = d[i + 1];
            if mk == 0xff {
                i += 1;
            } else if mk == 0xd8 || mk == 0x01 || (0xd0..=0xd7).contains(&mk) {
                i += 2;
            } else if (0xc0..=0xcf).contains(&mk) && ![0xc4, 0xc8, 0xcc].contains(&mk) {
                let h = u16::from_be_bytes([d[i + 5], d[i + 6]]) as u32;
                let w = u16::from_be_bytes([d[i + 7], d[i + 8]]) as u32;
                return (w, h);
            } else {
                i += 2 + u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
            }
        }
    }
    image::ImageReader::new(Cursor::new(d)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()).unwrap_or((0, 0))
}

/// w*h/1024 (Qwen3.8 on vLLM), capped at llm.image_max_tokens when set.
pub fn image_tokens(w: u32, h: u32, cap: i64) -> i64 {
    let t = ((w as i64 * h as i64) + 1023).div_euclid(1024).max(1);
    if cap > 0 { t.min(cap) } else { t }
}

pub fn attach_image(ctx: &ToolContext, data: Vec<u8>, mime: &str, label: &str) -> i64 {
    // every tool image (read, view_pages image route, screenshots, video frames) passes here: keep the request body small
    let (data, mime) = compact_image(data, mime, ctx.settings.ingest.agent_image_compact_bytes);
    let mime = mime.as_str();
    let (w, h) = image_size(&data);
    let t = image_tokens(w, h, ctx.settings.llm.image_max_tokens);
    let im = AttachedImage { mime: mime.into(), data, label: label.into(), tokens: t };
    // inside an orchestrator call the images belong to that call; elsewhere (tests, the CLI) to the shared state
    let mut im = Some(im);
    if super::CALL_SCOPE.try_with(|s| s.borrow_mut().images.push(im.take().unwrap())).is_err() {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach_images.push(im.take().unwrap());
    }
    t
}

/// Python round(): half to even.
fn py_round(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 && (r as i64) % 2 != 0 { (r - x.signum()) as i64 } else { r as i64 }
}

/// Turn upright (rotate = degrees clockwise), crop region (fractions of the upright image) and fit the long side; a
/// crop may be enlarged by upscale, never past long_side. An image that needs no change keeps its bytes. PNG stays
/// PNG (unless over max_bytes), other formats become JPEG (transparent areas white).
pub fn prepare_image(data: &[u8], long_side: u32, rotate: i64, region: Option<&[f64; 4]>, upscale: f64, max_bytes: i64)
                     -> Result<(Vec<u8>, String, String), String> {
    let mime = image_mime(data);
    let (w, h) = image_size(data);
    let rotate = rotate.rem_euclid(360);
    let heavy = max_bytes > 0 && data.len() as i64 > max_bytes;
    let change = rotate != 0 || region.is_some() || w.max(h) > long_side || heavy || !(mime == "image/png" || mime == "image/jpeg");
    if !change {
        return Ok((data.to_vec(), mime.into(), String::new()));
    }
    let mut im = image::load_from_memory(data).map_err(|e| format!("UnidentifiedImageError: {e}"))?;
    im = match rotate { 90 => im.rotate90(), 180 => im.rotate180(), 270 => im.rotate270(), _ => im };
    if let Some(r) = region {
        let (ww, hh) = (im.width() as f64, im.height() as f64);
        let x0 = (r[0] * ww) as i64;
        let y0 = (r[1] * hh) as i64;
        let x1 = (x0 + 1).max(py_round(r[2] * ww));
        let y1 = (y0 + 1).max(py_round(r[3] * hh));
        im = im.crop_imm(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32);
    }
    let lw = im.width().max(im.height()) as f64;
    let target = (long_side as f64).min(lw * if region.is_some() { upscale.max(1.0) } else { 1.0 });
    if (target - lw).abs() >= 1.0 {
        let k = target / lw;
        let nw = py_round(im.width() as f64 * k).max(1) as u32;
        let nh = py_round(im.height() as f64 * k).max(1) as u32;
        im = im.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3);
    }
    if mime == "image/png" && !heavy {
        let mut buf = Cursor::new(vec![]);
        im.write_to(&mut buf, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        let b = buf.into_inner();
        if !(max_bytes > 0 && b.len() as i64 > max_bytes) {
            return Ok((b, "image/png".into(), String::new()));
        }
    }
    Ok((encode_jpeg(&im, 90)?, "image/jpeg".into(), String::new()))
}

/// JPEG bytes of an image: transparent areas composited onto white (JPEG has no alpha), greyscale kept greyscale.
fn encode_jpeg(im: &image::DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let rgb: image::DynamicImage = if im.color().has_alpha() {
        let rgba = im.to_rgba8();
        let mut bg = image::RgbImage::from_pixel(rgba.width(), rgba.height(), image::Rgb([255, 255, 255]));
        for (x, y, p) in rgba.enumerate_pixels() {
            let a = p[3] as u32;
            let mix = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
            bg.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
        }
        image::DynamicImage::ImageRgb8(bg)
    } else if matches!(im.color(), image::ColorType::L8) {
        im.clone()
    } else {
        image::DynamicImage::ImageRgb8(im.to_rgb8())
    };
    let mut buf = Cursor::new(vec![]);
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, quality);
    rgb.write_with_encoder(enc).map_err(|e| e.to_string())?;
    Ok(buf.into_inner())
}

/// JPEG quality for images re-encoded to keep a model request small (Pillow's guidance: 85-90 keeps text legible).
pub const COMPACT_JPEG_QUALITY: u8 = 86;

/// Bug from benchmark logs (MMMU on DashScope, 2026-12): an image under the long-side limit was sent as its original
/// PNG (a 1212x720 RGBA screenshot = 1.4 MB, ~1.9 MB of base64) and the provider hung past its 240 s timeout; the same
/// image as RGB JPEG q88 was ~160 KB and answered in 21-30 s. Claude vision docs: send images at the size the model
/// uses, and keep request bodies small. So an image above `threshold` bytes is encoded again as JPEG (alpha onto
/// white) and the smaller of the two encodings is kept: line art and flat screenshots that PNG stores well stay PNG.
/// The pixel size never changes, so the token estimate (w*h) stays exact. `threshold` <= 0 = off; bytes that do not
/// decode are kept as they are.
pub fn compact_image(data: Vec<u8>, mime: &str, threshold: i64) -> (Vec<u8>, String) {
    if threshold <= 0 || (data.len() as i64) <= threshold {
        return (data, mime.to_string());
    }
    let Ok(im) = image::load_from_memory(&data) else { return (data, mime.to_string()) };
    match encode_jpeg(&im, COMPACT_JPEG_QUALITY) {
        Ok(j) if j.len() < data.len() => (j, "image/jpeg".into()),
        _ => (data, mime.to_string()),
    }
}

pub fn image_content_parts(images: &[Vec<u8>], mime: &str) -> Vec<Value> {
    use base64::Engine;
    images.iter().map(|b| json!({"type": "image_url", "image_url": {"url": format!("data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(b))}})).collect()
}

// ------------------------------------------------------------------ arguments

/// [3, 5], 3, "3-5", "1-3, 8" -> unique page numbers in the order given.
pub fn parse_pages(pages: &Value) -> Result<Vec<i64>, String> {
    let items: Vec<Value> = match pages {
        Value::Null => return Ok(vec![]),
        Value::String(s) if s.is_empty() => return Ok(vec![]),
        Value::Array(a) if a.is_empty() => return Ok(vec![]),
        Value::Number(n) => return Ok(vec![n.as_f64().unwrap_or(0.0) as i64]),
        Value::String(s) => vec![json!(pystr::strip(s).trim_matches(['[', ']']))],
        Value::Array(a) => a.clone(),
        other => vec![other.clone()],
    };
    let tok = regex::Regex::new(r"\d+\s*-\s*\d+|\d+").unwrap();
    let junk = regex::Regex::new(r"\d+\s*-\s*\d+|\d+|[,;\s]").unwrap();
    let mut out: Vec<i64> = vec![];
    for it in items {
        if let Value::Number(n) = &it {
            out.push(n.as_f64().unwrap_or(0.0) as i64);
            continue;
        }
        let s = match &it { Value::String(s) => s.clone(), Value::Bool(b) => if *b { "True".into() } else { "False".into() }, o => o.to_string() };
        if !junk.replace_all(&s, "").is_empty() {
            let shown = match &it { Value::String(s) => pystr::repr(s), _ => s.clone() };
            return Err(format!("pages must be page numbers or ranges like '3-5', got {shown}"));
        }
        for t in tok.find_iter(&s) {
            let t = t.as_str();
            if let Some((a, b)) = t.split_once('-') {
                let (a, b): (i64, i64) = (a.trim().parse().unwrap_or(0), b.trim().parse().unwrap_or(0));
                if b < a || b - a > 10000 {
                    return Err(format!("bad page range {}", pystr::repr(t)));
                }
                out.extend(a..=b);
            } else {
                out.push(t.parse().unwrap_or(0));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    Ok(out.into_iter().filter(|x| seen.insert(*x)).collect())
}

const REGION_ERR: &str = "region must be [x0, y0, x1, y1] as fractions of the page from the top left, with 0 <= x0 < x1 <= 1 and 0 <= y0 < y1 <= 1 (e.g. [0, 0.5, 1, 1] is the bottom half)";

pub fn parse_region(region: &Value) -> Result<Option<[f64; 4]>, String> {
    let vals: Vec<Option<f64>> = match region {
        Value::Null => return Ok(None),
        Value::String(s) if s.is_empty() => return Ok(None),
        Value::Array(a) if a.is_empty() => return Ok(None),
        Value::String(s) => regex::Regex::new(r"[,\s]+").unwrap().split(s.trim_matches(['[', ']', '(', ')', ' ']))
            .filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect(),
        Value::Array(a) => a.iter().map(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))).collect(),
        _ => vec![],
    };
    let v: Vec<f64> = if vals.iter().all(|x| x.is_some()) { vals.into_iter().flatten().collect() } else { vec![] };
    if v.len() != 4 || !(0.0 <= v[0] && v[0] < v[2] && v[2] <= 1.0 && 0.0 <= v[1] && v[1] < v[3] && v[3] <= 1.0) {
        return Err(REGION_ERR.into());
    }
    Ok(if v == [0.0, 0.0, 1.0, 1.0] { None } else { Some([v[0], v[1], v[2], v[3]]) })
}

fn g(x: f64) -> String {
    // Python format(x, 'g') for the short fractions used here
    if x == x.trunc() && x.abs() < 1e15 { format!("{}", x as i64) } else {
        let s = format!("{:.6}", x);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub fn view_label(base: &str, region: Option<&[f64; 4]>, zoom: f64, rotate: i64) -> String {
    let mut s = base.to_string();
    if let Some(r) = region {
        s += &format!(", region x {}-{}, y {}-{} (fractions of the page from the top left), zoom {}", g(r[0]), g(r[2]), g(r[1]), g(r[3]), g(zoom));
    }
    if rotate != 0 {
        s += &format!(", turned upright (rotated {rotate} degrees clockwise)");
    }
    s
}

/// [1, 2, 3, 5] -> "1-3, 5"
pub fn ranges(pages: &[i64]) -> String {
    let mut out = vec![];
    let mut start = pages[0];
    for (i, a) in pages.iter().enumerate() {
        let b = pages.get(i + 1);
        if b != Some(&(a + 1)) {
            out.push(if *a > start { format!("{start}-{a}") } else { a.to_string() });
            if let Some(b) = b {
                start = *b;
            }
        }
    }
    out.join(", ")
}

/// An uploaded document's folder (/work/docs/<hash>/ with manifest.json and pages/) and its manifest.
fn doc_of(p: &Path) -> (Option<PathBuf>, Value) {
    let Some(d) = p.parent() else { return (None, json!({})) };
    let mf = d.join("manifest.json");
    if !(mf.is_file() && d.join("pages").is_dir()) {
        return (None, json!({}));
    }
    let man = std::fs::read_to_string(&mf).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
    (Some(d.to_path_buf()), if man.is_object() { man } else { json!({}) })
}

fn rotation(man: &Value, page: usize) -> i64 {
    man.get("rotation").and_then(|r| r.get(page.to_string())).and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
        .unwrap_or(0).rem_euclid(360)
}

fn page_text_block(ctx: &ToolContext, p: &Path, pg: usize, docdir: Option<&Path>, man: &Value) -> String {
    let cfg = &ctx.settings.ingest;
    let (mut route, mut lay, mut src) = ("text".to_string(), None, String::new());
    let md = docdir.map(|d| d.join("pages").join(format!("{pg:03}.md")));
    let body = match &md {
        Some(m) if m.is_file() => {
            let raw = String::from_utf8_lossy(&std::fs::read(m).unwrap_or_default()).replace("\r\n", "\n");
            if let Some(r) = man.get("route").and_then(|r| r.as_array()).and_then(|r| r.get(pg - 1)).and_then(|v| v.as_str()) {
                route = r.to_string();
            }
            let d = docdir.unwrap();
            src = format!("/work/docs/{}/pages/{pg:03}", d.file_name().unwrap().to_string_lossy());
            lay = Some(d.join("pages").join(format!("{pg:03}.layout.txt")));
            pystr::strip(&pystr::splitlines(&raw).into_iter().filter(|l| !l.starts_with(SCAN_NOTE)).collect::<Vec<_>>().join("\n")).to_string()
        }
        _ => pystr::strip(&pdf_page_text(p, pg, false)).to_string(),
    };
    if body.is_empty() {
        return "(no text layer: this page is a scan; read the image)".into();
    }
    let wh = if src.is_empty() { String::new() } else { format!(", {src}.md") };
    let n = body.chars().count();
    let label = if route == "vlm" {
        format!("Text transcribed from this page's image at upload (can contain misread digits; check them against the image{wh})")
    } else if (route == "text" || route == "image") && (n as i64) < cfg.min_text_chars_for_text_route {
        format!("Text layer: only {n} characters, probably a scan; read the image (the text below is partial{wh})")
    } else if route == "text" || route == "image" {
        format!("Text layer (pdftotext, reading order{wh})")
    } else {
        format!("Page text ({route} parser{wh})")
    };
    let mut out = format!("{label}:\n{body}");
    if let Some(l) = lay.filter(|l| l.is_file()) {
        let lt = pystr::rstrip(&String::from_utf8_lossy(&std::fs::read(&l).unwrap_or_default())).to_string();
        if !pystr::strip(&lt).is_empty() {
            out += &format!("\n\nSame page with table columns kept (pdftotext -layout, {src}.layout.txt):\n{lt}");
        }
    }
    out
}

/// Degrees clockwise that turn the image upright: olmOCR's cumulative loop over ROTATE_PROMPT.
pub async fn upright_rotation(llm: &crate::llm::LlmClient, img: &[u8], mime: &str, temperature: f64) -> i64 {
    let mut cum = 0i64;
    static ROT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let rot_re = ROT_RE.get_or_init(|| regex::Regex::new(r"\b(0|90|180|270)\b").unwrap());
    for _ in 0..ROTATE_MAX_ASKS {
        let (view, vmime) = if cum != 0 {
            match prepare_image(img, ROTATE_LONG_SIDE, cum, None, 1.0, 0) { Ok((b, m, _)) => (b, m), Err(_) => return cum }
        } else { (img.to_vec(), mime.to_string()) };
        let mut content = image_content_parts(&[view], &vmime);
        content.push(json!({"type": "text", "text": ROTATE_PROMPT}));
        let o = crate::llm::RequestOpts { enable_thinking: Some(false), max_tokens: Some(16), reasoning_effort: Some("low".into()),
                                         temperature: Some(temperature), ..Default::default() };
        let Ok(r) = llm.chat(&[json!({"role": "user", "content": content})], &o).await else { return cum };
        let step = rot_re.captures(&r.content).map(|c| c[1].parse().unwrap_or(0)).unwrap_or(0);
        if step == 0 {
            return cum;
        }
        cum = (cum + step) % 360;
    }
    cum
}

pub async fn page_rotation(ctx: &ToolContext, pdf: &Path, man: &Value, page: usize) -> i64 {
    if man.get("auto_rotate").map(|v| v.as_bool().unwrap_or(false)).unwrap_or(false) || man.get("rotation").map(|v| !v.is_null()).unwrap_or(false) {
        return rotation(man, page);
    }
    let cfg = &ctx.settings.ingest;
    let Some(llm) = ctx.llm.as_ref().filter(|_| cfg.auto_rotate) else { return 0 };
    // Digital PDF pages with a readable text layer are already upright; skip per-page VLM rotation checks
    // and reserve upright_rotation for scanned/image-only pages.
    if man.get("route").and_then(Value::as_array).and_then(|r| r.get(page.saturating_sub(1))).and_then(Value::as_str) == Some("text") {
        return 0;
    }
    let key = (crate::sandbox::resolve(pdf).to_string_lossy().into_owned(),
               std::fs::metadata(pdf).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as i128).unwrap_or(0),
               page);
    if let Some(d) = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).page_rotation.get(&key) {
        return *d;
    }
    let p_txt = pdf.to_path_buf();
    let min_chars = cfg.min_text_chars_for_text_route.max(1) as usize;
    let has_text_layer = tokio::task::spawn_blocking(move || {
        pystr::strip(&pdf_page_text(&p_txt, page, false)).chars().count() >= min_chars
    }).await.unwrap_or(false);
    if has_text_layer {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).page_rotation.insert(key, 0);
        return 0;
    }
    let p = pdf.to_path_buf();
    let img = tokio::task::spawn_blocking(move || render_pdf_page_long_side(&p, page, ROTATE_LONG_SIDE)).await.ok().and_then(|r| r.ok());
    let deg = match img { Some(i) => upright_rotation(llm, &i, "image/jpeg", cfg.vlm_temperatures.first().copied().unwrap_or(0.1)).await, None => 0 };
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).page_rotation.insert(key, deg);
    deg
}

/// fixes.scan_record: pages of a file seen / OCRed / unclear in this run (the Z check reads it).
pub fn scan_record(ctx: &ToolContext, path: &str, key: &str, pages: &[i64]) {
    let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let rec = st.scan_pages.entry(path.into()).or_default();
    let set = match key { "ocr" => &mut rec.ocr, "unclear" => &mut rec.unclear, _ => &mut rec.seen };
    set.extend(pages.iter().copied());
    if key == "ocr" {
        st.scan_run.insert(path.into());
    }
}

// ------------------------------------------------------------------ read_media

/// CC1-15-86 / CC1-21-44: an image over 128 MB is refused with advice to resize, before it is read.
pub const IMAGE_MAX_BYTES: u64 = 128 * 1024 * 1024;

fn image_too_big(p: &Path, name: &str) -> Option<String> {
    let n = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    (n > IMAGE_MAX_BYTES).then(|| format!("[error] {name} is {} MB, over the {} MB limit for an image. Resize it first (for \
                                           example with python in bash) and open the smaller copy.",
                                          n / (1024 * 1024), IMAGE_MAX_BYTES / (1024 * 1024)))
}

/// Claude-Read-style view of a PDF or an image: page images attached to the agent's context, the text per page.
pub async fn read_media(ctx: &ToolContext, path: &str, pages: &Value, region: &Value, zoom: &Value) -> Result<String, String> {
    let (p, mut note) = existing_path(ctx, path).await?;
    let Some(p) = p else { return Ok(note) };
    let cfg = ctx.settings.ingest.clone();
    let l = ctx.settings.agent_image_side();
    let cap = cfg.agent_image_max_pages.max(1) as usize;
    let max_bytes = cfg.agent_image_max_bytes;
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    if !IMAGE_EXTS.contains(&ext.as_str()) && ext != ".pdf" {
        return Ok("[error] read_media shows PDF and PNG/JPG/GIF/WEBP files only; read text files with read".into());
    }
    let reg = match parse_region(region) { Ok(r) => r, Err(e) => return Ok(format!("[error] {e}")) };
    let mut z = match zoom { Value::Null => 1.0, Value::String(s) if s.is_empty() => 1.0, Value::Number(n) => n.as_f64().unwrap_or(1.0),
                             Value::String(s) => s.trim().parse().unwrap_or(1.0), _ => 1.0 }.clamp(1.0, MAX_ZOOM);
    if reg.is_none() && z != 1.0 {
        note += "[note] zoom applies only together with region; showing the whole page\n";
        z = 1.0;
    }
    if reg.is_some() && z > 1.0 {
        note += &format!("[note] each image is at most {l} px on its long side, so zoom gains most on a small region\n");
    }
    let (docdir, man) = doc_of(&p);
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if IMAGE_EXTS.contains(&ext.as_str()) {
        let rot = rotation(&man, 1);
        if let Some(e) = image_too_big(&p, &name) {
            return Ok(note + &e); // CC1-15-86 / CC1-21-44
        }
        let data = std::fs::read(&p).map_err(|e| format!("OSError: {e}"))?;
        let (raw_w, raw_h) = image_size(&data);
        let (orig_w, orig_h) = if rot.rem_euclid(360) == 90 || rot.rem_euclid(360) == 270 {
            (raw_h, raw_w)
        } else {
            (raw_w, raw_h)
        };
        let (data, mime, n2) = prepare_image(&data, l, rot, reg.as_ref(), z, max_bytes)?;
        if mime != "image/png" && mime != "image/jpeg" {
            return Ok(format!("[error] {name}: {mime} images need Pillow to be converted; convert it to PNG with python in bash"));
        }
        let label = view_label(&format!("Image {name}"), reg.as_ref(), z, rot);
        let (w, h) = image_size(&data);
        let t = attach_image(ctx, data, &mime, &label);
        let (dims, zoom_hint) = if let (Some(r), true) = (reg, orig_w > 0 && orig_h > 0) {
            let (ww, hh) = (orig_w as f64, orig_h as f64);
            let cx0 = (r[0] * ww) as i64;
            let cy0 = (r[1] * hh) as i64;
            let cx1 = (cx0 + 1).max(py_round(r[2] * ww)).min(orig_w as i64);
            let cy1 = (cy0 + 1).max(py_round(r[3] * hh)).min(orig_h as i64);
            (format!("{w}x{h} px (crop x={cx0}..{cx1}, y={cy0}..{cy1} of original {orig_w}x{orig_h} px)"), "")
        } else if orig_w > 0 && orig_h > 0 && (orig_w != w || orig_h != h) {
            (format!("{w}x{h} px (downscaled from original {orig_w}x{orig_h} px)"),
             "; for fine detail or small targets, call read or view_pages with region=[x0, y0, x1, y1] (0-1 fractions) and zoom=2..4")
        } else {
            (format!("{w}x{h} px"), "")
        };
        let mut out = format!("{note}{n2}[{label}: attached after this result, {dims}, ~{t} tokens{zoom_hint}]");
        if let Some(d) = &docdir {
            if d.join("pages").join("001.md").is_file() {
                out += &format!("\n{}", page_text_block(ctx, &p, 1, Some(d), &man));
            }
        }
        return Ok(out);
    }
    let pp = p.clone();
    let n = tokio::task::spawn_blocking(move || pdf_page_count(&pp)).await.unwrap_or(0);
    if n == 0 {
        let pp = p.clone();
        if tokio::task::spawn_blocking(move || pdf_is_encrypted(&pp)).await.unwrap_or(false) {
            return Ok(format!("[error] {name} is password-protected, so its pages cannot be opened. Ask the user for an \
                               unprotected copy (for example printed again to PDF without a password)."));
        }
        return Ok(format!("[error] could not read the page count of {name} (pdfinfo and pdftoppm from poppler-utils are needed, or the PDF is damaged)"));
    }
    let mut want = match parse_pages(pages) { Ok(w) => w, Err(e) => return Ok(format!("[error] {e}")) };
    if want.is_empty() {
        if n > WHOLE_PDF_MAX_PAGES {
            return Ok(format!("[error] {name} has {n} pages; a PDF over {WHOLE_PDF_MAX_PAGES} pages must be read with pages=[...], \
                               at most {cap} pages per call (e.g. pages=[1, 2, 3])"));
        }
        want = (1..=n as i64).collect();
    }
    let bad: Vec<i64> = want.iter().copied().filter(|x| !(1..=n as i64).contains(x)).collect();
    if !bad.is_empty() {
        return Ok(format!("[error] page(s) [{}] do not exist: {name} has {n} pages (1-{n})", bad.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(", ")));
    }
    if want.len() > cap {
        return Ok(format!("[error] {} pages asked for; at most {cap} pages per call. Read pages {}-{} first, then the rest",
                          want.len(), want[0], want[cap - 1]));
    }
    let render_long = if reg.is_some() { MAX_IMAGE_PX.min((l as f64 * z) as u32) } else { l };
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(cfg.vlm_parallel.max(1) as usize));
    let mut futs = vec![];
    for &pg in &want {
        let sem = sem.clone();
        let (p, man, reg, docdir) = (p.clone(), man.clone(), reg, docdir.clone());
        futs.push(async move {
            let _permit = sem.acquire().await;
            let rot = page_rotation(ctx, &p, &man, pg as usize).await;
            let pp = p.clone();
            let raw = tokio::task::spawn_blocking(move || render_pdf_page_long_side(&pp, pg as usize, render_long)).await
                .map_err(|e| e.to_string()).and_then(|r| r);
            let (img, mime, n3) = match raw.and_then(|r| prepare_image(&r, l, rot, reg.as_ref(), 1.0, max_bytes)) {
                Ok((b, m, n)) => (Some(b), m, n),
                Err(e) => (None, String::new(), format!("{}\n", format!("[error] render failed: {e}").chars().take(300).collect::<String>())),
            };
            let txt = page_text_block(ctx, &p, pg as usize, docdir.as_deref(), &man);
            (pg, img, mime, n3, txt, rot)
        });
    }
    let results = futures_util::future::join_all(futs).await;
    let labels = man.get("page_labels").and_then(|l| l.as_array()).cloned().unwrap_or_default();
    let (mut blocks, mut total, mut shown) = (vec![], 0i64, 0);
    for (pg, img, mime, n3, txt, rot) in results {
        let mut head = format!("## Page {pg}");
        if let Some(lab) = labels.get(pg as usize - 1) {
            let s = match lab { Value::String(s) => s.clone(), o => o.to_string() };
            if s != pg.to_string() {
                head += &format!(" (printed page {s})");
            }
        }
        let mut line = n3;
        if let Some(img) = img {
            let label = view_label(&format!("Page {pg} of {name}"), reg.as_ref(), z, rot);
            let (w, h) = image_size(&img);
            let t = attach_image(ctx, img, &mime, &label);
            total += t;
            shown += 1;
            line += &format!("[image: {label}, {w}x{h} px, ~{t} tokens]");
            scan_record(ctx, &p.to_string_lossy(), "seen", &[pg]);
        }
        blocks.push(format!("{head}\n{}\n{txt}", pystr::rstrip(&line)));
    }
    let mut sorted = want.clone();
    sorted.sort();
    Ok(format!("{note}[{name}: pages {} of {n}. {shown} page image(s) attached after this result (~{total} tokens); each page's \
                text is under its heading]\n\n{}", ranges(&sorted), blocks.join("\n\n")))
}

/// Every page of an attached PDF of at most max_pages pages, each as an image with its text ([] when longer,
/// unreadable, or a page fails to render).
pub async fn pdf_pages_for_message(ctx: &ToolContext, p: &Path, max_pages: usize) -> Vec<(usize, String, String, Vec<u8>, i64, String)> {
    let pp = p.to_path_buf();
    let n = tokio::task::spawn_blocking(move || pdf_page_count(&pp)).await.unwrap_or(0);
    if n == 0 || n > max_pages {
        return vec![];
    }
    let cfg = &ctx.settings.ingest;
    let l = ctx.settings.agent_image_side();
    let (docdir, man) = doc_of(p);
    let labels = man.get("page_labels").and_then(|l| l.as_array()).cloned().unwrap_or_default();
    let mut out = vec![];
    for pg in 1..=n {
        let rot = rotation(&man, pg);
        let pp = p.to_path_buf();
        let Ok(Ok(raw)) = tokio::task::spawn_blocking(move || render_pdf_page_long_side(&pp, pg, l)).await else { return vec![] };
        let Ok((img, mime, _)) = prepare_image(&raw, l, rot, None, 1.0, cfg.agent_image_max_bytes) else { return vec![] };
        let (img, mime) = compact_image(img, &mime, cfg.agent_image_compact_bytes);
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut label = view_label(&format!("Page {pg} of {name}"), None, 1.0, rot);
        if let Some(lab) = labels.get(pg - 1) {
            let s = match lab { Value::String(s) => s.clone(), o => o.to_string() };
            if s != pg.to_string() {
                label += &format!(" (printed page {s})");
            }
        }
        let (w, h) = image_size(&img);
        let text = page_text_block(ctx, p, pg, docdir.as_deref(), &man);
        out.push((pg, label, mime, img, image_tokens(w, h, ctx.settings.llm.image_max_tokens), text));
    }
    out
}

// ------------------------------------------------------------------ view_pages (vision-model route)

pub async fn ask_vlm(ctx: &ToolContext, images: &[Vec<u8>], question: &str, mime: &str, max_tokens: i64) -> String {
    let Some(llm) = &ctx.llm else { return "[error] no LLM client available for vision".into() };
    let thr = ctx.settings.ingest.agent_image_compact_bytes;
    let mut content: Vec<Value> = images.iter().flat_map(|b| {
        let given = if image_mime(b) == "application/octet-stream" { mime.to_string() } else { image_mime(b).to_string() };
        let (b, m) = compact_image(b.clone(), &given, thr);
        image_content_parts(&[b], &m)
    }).collect();
    content.push(json!({"type": "text", "text": question}));
    let msgs = vec![json!({"role": "user", "content": content})];
    let (mut text, mut finish) = (String::new(), String::new());
    for t in &ctx.settings.ingest.vlm_temperatures {
        let o = crate::llm::RequestOpts { enable_thinking: Some(false), max_tokens: Some(max_tokens), reasoning_effort: Some("low".into()),
                                         temperature: Some(*t), ..Default::default() };
        match llm.chat(&msgs, &o).await {
            Ok(r) => {
                text = r.content;
                finish = r.finish_reason;
                if (finish == "stop" || finish.is_empty()) && !pystr::strip(&text).is_empty() {
                    break;
                }
            }
            Err(e) => return format!("[error] vision call failed: {e}"),
        }
    }
    if !(finish == "stop" || finish.is_empty()) {
        text += &format!("\n[this reply was cut off at {max_tokens} tokens: ask about fewer rows]");
    }
    text
}

fn save_views(ctx: &ToolContext, p: &Path, answers: &[(i64, String)], question: &str) -> String {
    let root = crate::sandbox::resolve(Path::new(&ctx.workdir));
    let (docdir, _) = doc_of(p);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let d = docdir.map(|d| d.join("views")).unwrap_or_else(|| p.parent().unwrap_or(Path::new(".")).join(format!("{stem}_views")));
    let rd = crate::sandbox::resolve(&d);
    if !crate::sandbox::is_within(&rd, &root) {
        return String::new();
    }
    let rel: Vec<String> = rd.components().skip(root.components().count()).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let qh = &sha1_smol::Sha1::from(question.as_bytes()).digest().to_string()[..8];
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut saved = vec![];
    for (pg, a) in answers {
        if pystr::strip(a).is_empty() || a.trim_start().starts_with("[error]") {
            continue;
        }
        let f = d.join(format!("{pg:03}-{qh}.md"));
        if std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&f, format!("# Page {pg} of {name}\nQuestion: {question}\n\n{}\n", pystr::strip(a)))).is_ok() {
            saved.push(format!("/work/{}/{}", rel.join("/"), f.file_name().unwrap().to_string_lossy()));
        }
    }
    if saved.is_empty() { String::new() } else {
        format!("\n[saved: {}; read these files to see the answers again instead of asking again]", saved.join(", "))
    }
}

fn run_view<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(view_pages(ctx, a))
}

async fn view_pages(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let cfg = ctx.settings.ingest.clone();
    let path = arg_str(&a, "path").unwrap_or_default();
    let question = arg_str(&a, "question").unwrap_or_else(|| DEFAULT_QUESTION.into());
    let none = Value::Null;
    if cfg.scan_route == "image" {
        let mut out = read_media(ctx, &path, a.get("pages").unwrap_or(&none), a.get("region").unwrap_or(&none),
                                 a.get("zoom").unwrap_or(&none)).await?;
        let q = pystr::strip(&question);
        if !q.is_empty() && q != DEFAULT_QUESTION && !out.starts_with("[error]") {
            out = format!("[view_pages] Look at the attached page images (and the text below) for: {q}\n{out}");
        }
        return Ok(out);
    }
    let (p, note) = existing_path(ctx, &path).await?;
    let Some(p) = p else { return Ok(note) };
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    let (_, man) = doc_of(&p);
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if IMAGE_EXTS.contains(&ext.as_str()) {
        let mut mime = match ext.as_str() { ".png" => "image/png", ".webp" => "image/webp", _ => "image/jpeg" }.to_string();
        if let Some(e) = image_too_big(&p, &name) {
            return Ok(note + &e); // CC1-15-86 / CC1-21-44
        }
        let mut data = std::fs::read(&p).map_err(|e| format!("OSError: {e}"))?;
        if ext == ".gif" {
            match prepare_image(&data, MAX_IMAGE_PX, 0, None, 1.0, 0) {
                Ok((b, m, _)) => { data = b; mime = m; }
                Err(_) => return Ok(format!("[error] {name}: a GIF needs Pillow to be converted; convert it to PNG with python in bash")),
            }
        }
        if rotation(&man, 1) != 0 {
            if let Ok((b, m, _)) = prepare_image(&data, MAX_IMAGE_PX, rotation(&man, 1), None, 1.0, 0) {
                data = b;
                mime = m;
            }
        }
        let answer = ask_vlm(ctx, &[data], &question, &mime, 4096).await;
        let saved = save_views(ctx, &p, &[(1, answer.clone())], &question);
        return Ok(format!("{note}{answer}{saved}"));
    }
    if ext != ".pdf" {
        return Ok("[error] view_pages supports PDF and PNG/JPG/GIF/WEBP only; use read for text files".into());
    }
    let pp = p.clone();
    let n = tokio::task::spawn_blocking(move || pdf_page_count(&pp)).await.unwrap_or(0) as i64;
    let maxv = cfg.max_pages_per_view.max(0) as usize;
    let mut pages: Vec<i64> = a.get("pages").and_then(|v| v.as_array()).map(|x| x.iter().filter_map(|v| v.as_i64()).collect()).unwrap_or_default();
    if pages.is_empty() {
        pages = (1..=n.min(maxv as i64)).collect();
    }
    let pages: Vec<i64> = pages.into_iter().filter(|x| (1..=n.max(1)).contains(x)).take(maxv).collect();
    if pages.is_empty() {
        return Ok(format!("[error] no valid pages (document has {n} pages)"));
    }
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(cfg.vlm_parallel.max(1) as usize));
    let futs = pages.iter().map(|&pg| {
        let (sem, p, man, name, question) = (sem.clone(), p.clone(), man.clone(), name.clone(), question.clone());
        let long = cfg.vlm_long_side_px.max(1) as u32;
        async move {
            let _permit = sem.acquire().await;
            let pp = p.clone();
            let img = match tokio::task::spawn_blocking(move || render_pdf_page_long_side(&pp, pg as usize, long)).await.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(i) => i,
                Err(e) => return format!("[error] render failed: {e}"),
            };
            let rot = page_rotation(ctx, &p, &man, pg as usize).await;
            let img = if rot != 0 { prepare_image(&img, MAX_IMAGE_PX, rot, None, 1.0, 0).map(|r| r.0).unwrap_or(img) } else { img };
            ask_vlm(ctx, &[img], &format!("Page {pg} of {name}. {question}"), "image/jpeg", ctx.settings.ingest.vlm_page_max_tokens).await
        }
    });
    let answers = futures_util::future::join_all(futs).await;
    let seen: Vec<i64> = pages.iter().zip(&answers).filter(|(_, a)| !a.trim_start().starts_with("[error]")).map(|(p, _)| *p).collect();
    scan_record(ctx, &p.to_string_lossy(), "seen", &seen);
    let body = pages.iter().zip(&answers).map(|(pg, a)| format!("## Page {pg}\n{}", pystr::strip(a))).collect::<Vec<_>>().join("\n\n");
    let pairs: Vec<(i64, String)> = pages.iter().copied().zip(answers.iter().cloned()).collect();
    let pl = pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
    Ok(format!("{note}[pages [{pl}] of {n}, one vision call per page]\n{body}{}", save_views(ctx, &p, &pairs, &question)))
}

const DESC: &str = "Look at pages of a PDF (or an image file) with a vision model and answer a question about them. Use it when the page text (/work/docs/<id>/pages/NNN.md) is missing, garbled or a scan, and for tables, charts, diagrams, handwriting and Tamil pages; read the page text first when it looks clean, because that is faster. At most 8 pages per call; each page is read on its own and answered under its own '## Page N' heading. Ask a specific question rather than 'describe the page': the question you need answered (e.g. 'which entries have a 2015 date of receipt?'), or, only when every row must become data, 'list every row of the transactions table: date, debit, credit, balance'. If a reply says it was cut off, ask again about fewer rows.";

fn schema(s: &crate::config::Settings, _: Option<&crate::skills::SkillRegistry>) -> Option<(Option<String>, Option<Value>)> {
    let c = &s.ingest;
    if c.scan_route != "image" {
        return None;
    }
    Some((Some(format!("Look at pages of a PDF (or an image file) yourself: each page is rendered as an image ({} px on its long side, about 2,700 tokens a page) and attached to your context right after this result, and the result gives each page's text under its '## Page N' heading (the text layer, or the transcript made at upload, labelled; a scan with no text layer says so). Use it for scans, tables, statements, charts, handwriting, stamps and Tamil pages, and to check digits in the text against the page. A PDF of more than {} pages needs explicit pages, at most {} per call. For fine detail (small digits, one table cell, a faint stamp) look again with region=[x0, y0, x1, y1] as fractions of the page from the top left (e.g. [0, 0.5, 1, 1] is the bottom half) and zoom 2-4; keep the row and column headers inside the region so you can tell where you are.",
        s.agent_image_side(), WHOLE_PDF_MAX_PAGES, c.agent_image_max_pages)),
          Some(json!({"type": "object", "properties": {
              "path": {"type": "string", "description": "PDF or image path under /work"},
              "pages": {"type": "array", "items": {"type": "integer"}, "description": format!("1-based page numbers (PDF only; needed over {WHOLE_PDF_MAX_PAGES} pages)")},
              "question": {"type": "string", "description": "optional: what you are looking for (kept with the result)"},
              "region": {"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4, "description": "optional crop [x0, y0, x1, y1], fractions of the page from the top left"},
              "zoom": {"type": "number", "description": "with region: enlarge the crop 1-4 times", "default": 1}},
              "required": ["path"]}))))
}

pub fn tools() -> Vec<Tool> {
    vec![Tool { name: "view_pages", description: DESC.into(), parameters: json!({"type": "object", "properties": {
        "path": {"type": "string", "description": "PDF or image path under /work"},
        "pages": {"type": "array", "items": {"type": "integer"}, "description": "1-based page numbers (PDF only)"},
        "question": {"type": "string", "description": "what to extract or answer", "default": DEFAULT_QUESTION}},
        "required": ["path"]}), run: run_view, read_only: true, schema_fn: Some(schema), available: None }]
}
