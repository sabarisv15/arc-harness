//! Item 19: document rendering for vision. PDF pages and PPTX/DOCX/XLSX/ODP slides or pages become PNG images
//! (poppler `pdftoppm`; Office files go through headless LibreOffice to PDF first, as the harness already does in
//! soffice.rs). Whether images reach the model is decided by the endpoint's `caps.vision` flag only:
//!  - vision: the result carries `[[image:<path>]]` markers (core attaches them) plus each page's text excerpt
//!  - no vision (or mode=text): each page's text (`pdftotext -layout`) and the image paths, which can still be
//!    shared with the user or checked by a vision-capable sub-agent (deliverable QA)
//!
//! Renders are cached by (file, mtime, size, dpi) under `<workdir>/.renders/`.

use super::{i, img_marker, opt, out, s, Cx, Spec};
use super::super::ext::Args;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use super::providers::run_timeout;

pub const MAX_PAGES: usize = 10;
const OFFICE: &[&str] = &["pptx", "ppt", "docx", "doc", "xlsx", "xls", "odp", "odt", "ods", "rtf", "key"];
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];

pub fn ext_of(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

pub fn page_count(pdf: &Path) -> usize {
    let mut c = Command::new("pdfinfo");
    c.arg(pdf);
    let o = run_timeout(c, Duration::from_secs(30));
    o.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find(|l| l.starts_with("Pages:"))
        .and_then(|l| l[6..].trim().parse().ok())).unwrap_or(0)
}

/// "1-3,5" / "2" / [1,2] -> 1-based page list (clamped to `n`).
pub fn parse_pages(v: Option<&Value>, n: usize) -> Vec<usize> {
    let mut out = vec![];
    let spec = match v {
        None | Some(Value::Null) => "1-".to_string(),
        Some(Value::Array(a)) => a.iter().map(|x| x.to_string().trim_matches('"').to_string()).collect::<Vec<_>>().join(","),
        Some(Value::Number(x)) => x.to_string(),
        Some(Value::String(x)) => if x.trim().is_empty() { "1-".into() } else { x.clone() },
        Some(o) => o.to_string(),
    };
    for part in spec.split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-') {
            let a: usize = a.trim().parse().unwrap_or(1).max(1);
            let b: usize = if b.trim().is_empty() { n } else { b.trim().parse().unwrap_or(n) };
            for p in a..=b.min(n) {
                out.push(p);
            }
        } else if let Ok(p) = part.parse::<usize>() {
            if p >= 1 && p <= n {
                out.push(p);
            }
        }
    }
    out.dedup();
    out
}

fn cache_key(p: &Path, dpi: i64) -> String {
    let m = std::fs::metadata(p).ok();
    let mt = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let mut h = sha1_smol::Sha1::new();
    h.update(format!("{}|{mt}|{}|{dpi}", p.display(), m.map(|m| m.len()).unwrap_or(0)).as_bytes());
    h.digest().to_string()[..12].to_string()
}

/// Turn the input into a PDF (Office via LibreOffice). Returns the PDF path.
pub async fn to_pdf(src: &Path, work: &Path) -> Result<PathBuf, String> {
    let e = ext_of(src);
    if e == "pdf" {
        return Ok(src.to_path_buf());
    }
    if !OFFICE.contains(&e.as_str()) {
        return Err(format!("cannot render .{e} files (PDF, Office documents and images are supported)"));
    }
    let pdf = work.join("doc.pdf");
    if pdf.is_file() {
        return Ok(pdf);
    }
    let r = crate::soffice::convert(src, work, "pdf", 180).await?;
    if r.output_path != pdf {
        std::fs::rename(&r.output_path, &pdf).map_err(|e| e.to_string())?;
    }
    Ok(pdf)
}

pub fn render_page(pdf: &Path, page: usize, dpi: i64, dst: &Path) -> Result<PathBuf, String> {
    let png = dst.join(format!("page-{page}.png"));
    if png.is_file() {
        return Ok(png);
    }
    let prefix = dst.join(format!("tmp-{page}"));
    let mut c = Command::new("pdftoppm");
    c.args(["-png", "-singlefile", "-r", &dpi.to_string(), "-f", &page.to_string(), "-l", &page.to_string()])
        .arg(pdf).arg(&prefix);
    let o = run_timeout(c, Duration::from_secs(300)).map_err(|e| format!("pdftoppm (poppler-utils) is needed: {e}"))?;
    if !o.status.success() {
        return Err(format!("pdftoppm failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    std::fs::rename(prefix.with_extension("png"), &png).map_err(|e| e.to_string())?;
    Ok(png)
}

pub fn page_text(pdf: &Path, page: usize) -> String {
    let mut c = Command::new("pdftotext");
    c.args(["-layout", "-f", &page.to_string(), "-l", &page.to_string()]).arg(pdf).arg("-");
    let o = run_timeout(c, Duration::from_secs(60));
    o.map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()).unwrap_or_default()
}

pub struct Rendered {
    pub pages: Vec<(usize, PathBuf, String)>,
    pub total: usize,
}

pub async fn render(src: &Path, work_root: &Path, pages: Option<&Value>, dpi: i64) -> Result<Rendered, String> {
    if !src.is_file() {
        return Err(format!("{} does not exist", src.display()));
    }
    if IMAGES.contains(&ext_of(src).as_str()) {
        return Ok(Rendered { pages: vec![(1, src.to_path_buf(), String::new())], total: 1 });
    }
    let work = work_root.join(format!("{}-{}", src.file_stem().and_then(|s| s.to_str()).unwrap_or("doc"), cache_key(src, dpi)));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let pdf = to_pdf(src, &work).await?;
    let n = page_count(&pdf);
    if n == 0 {
        return Err("could not read the page count (damaged or encrypted PDF?)".into());
    }
    let list: Vec<usize> = parse_pages(pages, n).into_iter().take(MAX_PAGES).collect();
    let mut outp = vec![];
    for p in list {
        let png = render_page(&pdf, p, dpi, &work)?;
        outp.push((p, png, page_text(&pdf, p)));
    }
    Ok(Rendered { pages: outp, total: n })
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let src = cx.path(&s(&a, "path"));
    let dpi = i(&a, "dpi").unwrap_or(110).clamp(40, 300);
    let mode = opt(&a, "mode").unwrap_or_else(|| "auto".into());
    let r = render(&src, &cx.workdir.join(".renders"), a.get("pages"), dpi).await?;
    let images = cx.vision && mode != "text";
    let label = if matches!(ext_of(&src).as_str(), "pptx" | "ppt" | "odp" | "key") { "slide" } else { "page" };
    let mut txt = format!("{} {}s total; showing {}{}\n", r.total, label, r.pages.iter().map(|p| p.0.to_string()).collect::<Vec<_>>().join(","),
                          if images { " as images" } else { " as text (model has no vision; images saved for sharing/QA)" });
    for (p, png, t) in &r.pages {
        txt += &format!("--- {label} {p}: {}\n", png.display());
        if images {
            txt += &img_marker(png);
            txt.push('\n');
            let ex: String = t.chars().take(600).collect();
            if !ex.trim().is_empty() {
                txt += &format!("text: {ex}\n");
            }
        } else {
            let ex: String = t.chars().take(4000).collect();
            txt += if ex.trim().is_empty() { "(no text layer on this page)\n" } else { "" };
            txt += &ex;
            txt.push('\n');
        }
    }
    let _ = out(json!({}));
    Ok(txt)
}

pub fn spec() -> Spec {
    ("doc_render", "documents", "Render PDF pages / PPTX slides / Office pages to PNG for visual checks; vision models get the images, others the page text. pages: \"1-3,5\" (max 10).",
     json!({"type": "object", "properties": {"path": {"type": "string"}, "pages": {"type": "string"}, "dpi": {"type": "integer"},
        "mode": {"type": "string", "enum": ["auto", "text"]}}, "required": ["path"]}),
     |c, a| Box::pin(run(c, a)), false)
}
