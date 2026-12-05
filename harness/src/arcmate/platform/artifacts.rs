//! Items 17, 78, 79: user-channel deliveries with attachments + final flag, an asset library (canonical URLs,
//! name-based versioning, preview text, media subtype, search) and attachment validation before sending.

use super::util;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const MAX_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Version {
    pub v: u32,
    pub file: String,
    pub sha1: String,
    pub bytes: u64,
    pub created: i64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Asset {
    pub slug: String,
    pub name: String,
    pub media: String,
    pub subtype: String,
    pub preview: String,
    pub session: String,
    pub versions: Vec<Version>,
}

impl Asset {
    pub fn url(&self, v: Option<u32>) -> String {
        match v {
            Some(v) => format!("arcmate://assets/{}/v{v}", self.slug),
            None => format!("arcmate://assets/{}", self.slug),
        }
    }
    pub fn latest(&self) -> &Version {
        self.versions.last().expect("asset has a version")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Validated {
    pub media: String,
    pub subtype: String,
    pub preview: String,
    pub warnings: Vec<String>,
}

/// Media type and subtype from the extension (validation then checks the bytes agree).
pub fn classify(name: &str) -> (&'static str, &'static str) {
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => ("image", "png"),
        "jpg" | "jpeg" => ("image", "jpeg"),
        "gif" => ("image", "gif"),
        "webp" => ("image", "webp"),
        "svg" => ("image", "svg"),
        "pdf" => ("document", "pdf"),
        "docx" => ("document", "docx"),
        "xlsx" => ("spreadsheet", "xlsx"),
        "pptx" => ("presentation", "pptx"),
        "md" | "markdown" => ("text", "markdown"),
        "txt" => ("text", "plain"),
        "csv" => ("spreadsheet", "csv"),
        "json" => ("data", "json"),
        "html" | "htm" => ("web", "html"),
        "mp3" => ("audio", "mpeg"),
        "wav" => ("audio", "wav"),
        "mp4" => ("video", "mp4"),
        "zip" => ("archive", "zip"),
        _ => ("file", "binary"),
    }
}

fn zip_has(b: &[u8], needle: &str) -> bool {
    b.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn text_preview(b: &[u8]) -> String {
    util::preview(&String::from_utf8_lossy(&b[..b.len().min(4000)]), 160)
}

/// Item 79: check a file before it is sent: exists, non-empty, under the size cap, bytes match the claimed type,
/// images decode, PDFs have pages, Office files have their main part, text is UTF-8, JSON parses.
pub fn validate(p: &Path) -> Result<Validated, Vec<String>> {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let meta = std::fs::metadata(p).map_err(|e| vec![format!("{name}: cannot open ({e})")])?;
    if !meta.is_file() {
        return Err(vec![format!("{name}: not a regular file")]);
    }
    if meta.len() == 0 {
        return Err(vec![format!("{name}: empty file")]);
    }
    if meta.len() > MAX_BYTES {
        return Err(vec![format!("{name}: {} bytes is over the {MAX_BYTES}-byte attachment cap", meta.len())]);
    }
    let b = std::fs::read(p).map_err(|e| vec![format!("{name}: read failed ({e})")])?;
    let (media, sub) = classify(&name);
    let mut errs = vec![];
    let mut warnings = vec![];
    let mut preview = String::new();
    match sub {
        "png" | "jpeg" | "gif" | "webp" => match image::load_from_memory(&b) {
            Ok(img) => {
                let fmt = image::guess_format(&b).map(|f| format!("{f:?}").to_lowercase()).unwrap_or_default();
                if !fmt.contains(sub) {
                    errs.push(format!("{name}: extension says {sub} but the bytes are {fmt}"));
                }
                if img.width() < 2 || img.height() < 2 {
                    warnings.push(format!("{name}: tiny image {}x{}", img.width(), img.height()));
                }
                preview = format!("{}x{} {sub} image", img.width(), img.height());
            }
            Err(e) => errs.push(format!("{name}: image does not decode ({e})")),
        },
        "svg" => {
            let t = String::from_utf8_lossy(&b);
            if !t.contains("<svg") {
                errs.push(format!("{name}: no <svg> element"));
            }
            preview = "SVG image".into();
        }
        "pdf" => {
            if !b.starts_with(b"%PDF-") {
                errs.push(format!("{name}: missing %PDF header"));
            }
            let tail = &b[b.len().saturating_sub(2048)..];
            if !zip_has(tail, "%%EOF") {
                errs.push(format!("{name}: truncated PDF (no %%EOF)"));
            }
            let pages = String::from_utf8_lossy(&b).matches("/Type /Page").count()
                + String::from_utf8_lossy(&b).matches("/Type/Page").count();
            let pages = pages.saturating_sub(String::from_utf8_lossy(&b).matches("/Type /Pages").count()
                + String::from_utf8_lossy(&b).matches("/Type/Pages").count());
            if pages == 0 && !zip_has(&b, "/ObjStm") {
                errs.push(format!("{name}: PDF has no pages"));
            }
            preview = format!("PDF, {} page(s)", pages.max(1));
        }
        "docx" | "xlsx" | "pptx" => {
            let part = match sub { "docx" => "word/document.xml", "xlsx" => "xl/workbook.xml", _ => "ppt/presentation.xml" };
            if !b.starts_with(b"PK\x03\x04") {
                errs.push(format!("{name}: not a ZIP container, so not a real {sub}"));
            } else if !zip_has(&b, part) {
                errs.push(format!("{name}: missing {part}; the file will not open as {sub}"));
            } else if !zip_has(&b, "[Content_Types].xml") {
                errs.push(format!("{name}: missing [Content_Types].xml"));
            }
            if sub == "pptx" {
                let slides = (1..500).take_while(|i| zip_has(&b, &format!("ppt/slides/slide{i}.xml"))).count();
                if slides == 0 && errs.is_empty() {
                    errs.push(format!("{name}: presentation has no slides"));
                }
                preview = format!("PowerPoint, {slides} slide(s)");
            } else {
                preview = format!("{sub} document");
            }
        }
        "markdown" | "plain" | "csv" | "json" | "html" => match std::str::from_utf8(&b) {
            Err(_) => errs.push(format!("{name}: not valid UTF-8 text")),
            Ok(t) => {
                if t.trim().is_empty() {
                    errs.push(format!("{name}: only whitespace"));
                }
                if sub == "json" {
                    if let Err(e) = serde_json::from_str::<Value>(t) {
                        errs.push(format!("{name}: invalid JSON ({e})"));
                    }
                }
                if sub == "html" && !t.to_lowercase().contains("<html") && !t.contains("<body") && !t.contains("<div") {
                    warnings.push(format!("{name}: no <html>/<body> markup"));
                }
                if sub == "csv" {
                    let cols: Vec<usize> = t.lines().filter(|l| !l.is_empty()).take(200).map(|l| l.split(',').count()).collect();
                    if cols.windows(2).any(|w| w[0] != w[1]) {
                        warnings.push(format!("{name}: rows have different column counts"));
                    }
                }
                if t.contains("TODO") || t.contains("lorem ipsum") || t.contains("Lorem ipsum") {
                    warnings.push(format!("{name}: contains placeholder text"));
                }
                preview = text_preview(&b);
            }
        },
        "zip" => {
            if !b.starts_with(b"PK") {
                errs.push(format!("{name}: not a ZIP file"));
            }
        }
        _ => {}
    }
    if errs.is_empty() {
        Ok(Validated { media: media.into(), subtype: sub.into(), preview, warnings })
    } else {
        Err(errs)
    }
}

pub fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let s = s.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "asset".into() } else { s.chars().take(80).collect() }
}

/// The asset library: `<root>/assets/index.json` plus `<slug>/v<N>.<ext>` files.
pub struct Library {
    pub dir: PathBuf,
}

impl Library {
    pub fn open(home: &Path) -> Self {
        Self { dir: util::area(home).join("assets") }
    }
    fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }
    pub fn all(&self) -> Vec<Asset> {
        util::load_json(&self.index_path())
    }

    /// Save `src` as a version of the asset `name` (the file name when empty). Re-saving identical bytes returns
    /// the existing version instead of a duplicate. Validation failures refuse the save.
    pub fn save(&self, src: &Path, name: &str, note: &str, session: &str) -> Result<(Asset, u32, Vec<String>), Vec<String>> {
        let val = validate(src)?;
        let fname = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = if name.trim().is_empty() { fname.clone() } else { name.trim().to_string() };
        let b = std::fs::read(src).map_err(|e| vec![e.to_string()])?;
        let sha = util::sha1_hex(&b);
        let mut all = self.all();
        let sl = slug(&name);
        let i = match all.iter().position(|a| a.slug == sl) {
            Some(i) => i,
            None => {
                all.push(Asset { slug: sl.clone(), name: name.clone(), ..Default::default() });
                all.len() - 1
            }
        };
        let a = &mut all[i];
        if let Some(last) = a.versions.last() {
            if last.sha1 == sha {
                let v = last.v;
                return Ok((a.clone(), v, val.warnings));
            }
        }
        let v = a.versions.last().map(|x| x.v + 1).unwrap_or(1);
        let ext = Path::new(&fname).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let rel = format!("{sl}/v{v}{ext}");
        let dst = self.dir.join(&rel);
        std::fs::create_dir_all(dst.parent().unwrap()).map_err(|e| vec![e.to_string()])?;
        std::fs::write(&dst, &b).map_err(|e| vec![e.to_string()])?;
        a.media = val.media.clone();
        a.subtype = val.subtype.clone();
        a.preview = val.preview.clone();
        a.session = session.to_string();
        a.versions.push(Version { v, file: rel, sha1: sha, bytes: b.len() as u64, created: util::now_s(), note: note.into() });
        let out = a.clone();
        util::save_json(&self.index_path(), &all).map_err(|e| vec![e.to_string()])?;
        Ok((out, v, val.warnings))
    }

    /// Resolve `arcmate://assets/<slug>[/v<N>]` (or a bare name) to the stored file.
    pub fn resolve(&self, url_or_name: &str) -> Option<(Asset, PathBuf)> {
        let rest = url_or_name.strip_prefix("arcmate://assets/").unwrap_or(url_or_name);
        let (sl, v) = match rest.rsplit_once("/v") {
            Some((a, b)) if b.parse::<u32>().is_ok() => (a.to_string(), b.parse::<u32>().ok()),
            _ => (slug(rest), None),
        };
        let a = self.all().into_iter().find(|a| a.slug == sl)?;
        let ver = match v {
            Some(v) => a.versions.iter().find(|x| x.v == v)?.clone(),
            None => a.latest().clone(),
        };
        let p = self.dir.join(&ver.file);
        Some((a, p))
    }

    /// Token search over name, preview, subtype and notes; newest first on ties.
    pub fn search(&self, query: &str, media: &str, limit: usize) -> Vec<Asset> {
        let terms: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
        let mut scored: Vec<(usize, i64, Asset)> = self.all().into_iter()
            .filter(|a| media.is_empty() || a.media == media || a.subtype == media)
            .filter_map(|a| {
                let hay = format!("{} {} {} {} {}", a.name, a.slug, a.preview, a.subtype,
                                  a.versions.iter().map(|v| v.note.as_str()).collect::<Vec<_>>().join(" ")).to_lowercase();
                let score = terms.iter().filter(|t| hay.contains(t.as_str())).count();
                (terms.is_empty() || score > 0).then(|| (score, a.latest().created, a))
            }).collect();
        scored.sort_by(|x, y| y.0.cmp(&x.0).then(y.1.cmp(&x.1)));
        scored.into_iter().take(limit).map(|x| x.2).collect()
    }
}

pub fn asset_line(a: &Asset, v: u32) -> String {
    format!("{} v{v} [{}/{}] {} — {}", a.name, a.media, a.subtype, a.url(Some(v)), a.preview)
}

/// Item 17: a delivery to the user's channel (message + attachments + final flag). Every attachment is validated
/// first; a bad one blocks the delivery with reasons. Valid ones are versioned into the library and the manifest is
/// logged; the caller posts it to the channel.
pub fn deliver(home: &Path, session: &str, message: &str, files: &[(String, PathBuf)], final_: bool) -> Result<Value, String> {
    if message.trim().is_empty() && files.is_empty() {
        return Err("[error] nothing to send: give a message or attachments".into());
    }
    let bad: Vec<String> = files.iter().filter_map(|(shown, hp)| validate(hp).err().map(|e| format!("{shown}: {}", e.join("; ")))).collect();
    if !bad.is_empty() {
        return Err(format!("[error] not sent; fix these attachments first:\n{}", bad.join("\n")));
    }
    let lib = Library::open(home);
    let mut atts = vec![];
    for (shown, hp) in files {
        let (asset, v, w) = lib.save(hp, "", "delivered", session).map_err(|e| e.join("; "))?;
        atts.push(json!({"path": shown, "host_path": lib.dir.join(&asset.latest().file).display().to_string(), "url": asset.url(Some(v)),
                         "media": asset.media, "subtype": asset.subtype, "preview": asset.preview, "warnings": w}));
    }
    let m = json!({"type": "arcmate_delivery", "session": session, "markdown": message, "final": final_,
                   "attachments": atts, "ts": util::now_s()});
    let log = util::area(home).join("deliveries").join(format!("{session}.jsonl"));
    let _ = std::fs::create_dir_all(log.parent().unwrap());
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = writeln!(f, "{m}");
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(p: &Path) {
        let img = image::RgbImage::from_pixel(8, 6, image::Rgb([200, 10, 10]));
        img.save(p).unwrap();
    }

    #[test]
    fn validation_catches_bad_files() {
        let d = util::test_home("val");
        let ok = d.join("a.png");
        png(&ok);
        let v = validate(&ok).unwrap();
        assert_eq!((v.media.as_str(), v.subtype.as_str()), ("image", "png"));
        assert!(v.preview.contains("8x6"));
        std::fs::write(d.join("empty.md"), "").unwrap();
        assert!(validate(&d.join("empty.md")).unwrap_err()[0].contains("empty"));
        std::fs::write(d.join("fake.png"), b"not a png").unwrap();
        assert!(validate(&d.join("fake.png")).is_err());
        std::fs::copy(&ok, d.join("wrong.jpg")).unwrap();
        assert!(validate(&d.join("wrong.jpg")).unwrap_err()[0].contains("bytes are png"));
        std::fs::write(d.join("x.docx"), b"PK\x03\x04garbage").unwrap();
        assert!(validate(&d.join("x.docx")).unwrap_err()[0].contains("word/document.xml"));
        std::fs::write(d.join("x.pdf"), b"%PDF-1.4\n1 0 obj<</Type /Catalog>>").unwrap();
        assert!(validate(&d.join("x.pdf")).unwrap_err().iter().any(|e| e.contains("%%EOF")));
        std::fs::write(d.join("good.pdf"), b"%PDF-1.4\n1 0 obj<</Type /Pages>>\n2 0 obj<</Type /Page>>\n%%EOF").unwrap();
        assert!(validate(&d.join("good.pdf")).is_ok());
        std::fs::write(d.join("x.json"), b"{bad").unwrap();
        assert!(validate(&d.join("x.json")).is_err());
        std::fs::write(d.join("r.md"), "# Report\nLorem ipsum").unwrap();
        assert!(!validate(&d.join("r.md")).unwrap().warnings.is_empty());
        assert!(validate(&d.join("missing.md")).is_err());
    }

    #[test]
    fn library_versions_search_resolve() {
        let d = util::test_home("lib");
        let lib = Library::open(&d);
        let f = d.join("report.md");
        std::fs::write(&f, "# Q3 revenue report\nnumbers").unwrap();
        let (a, v, _) = lib.save(&f, "Q3 Report", "first", "s1").unwrap();
        assert_eq!((v, a.slug.as_str()), (1, "q3-report"));
        let (_, v2, _) = lib.save(&f, "Q3 Report", "", "s1").unwrap();
        assert_eq!(v2, 1, "identical bytes are not a new version");
        std::fs::write(&f, "# Q3 revenue report\nnumbers v2").unwrap();
        let (a3, v3, _) = lib.save(&f, "Q3 Report", "fix", "s1").unwrap();
        assert_eq!(v3, 2);
        assert_eq!(a3.url(Some(2)), "arcmate://assets/q3-report/v2");
        let (_, p1) = lib.resolve("arcmate://assets/q3-report/v1").unwrap();
        assert!(std::fs::read_to_string(p1).unwrap().ends_with("numbers"));
        let (_, pl) = lib.resolve("Q3 Report").unwrap();
        assert!(std::fs::read_to_string(pl).unwrap().ends_with("v2"));
        let img = d.join("logo.png");
        png(&img);
        lib.save(&img, "", "", "s1").unwrap();
        assert_eq!(lib.search("revenue", "", 5)[0].slug, "q3-report");
        assert_eq!(lib.search("", "image", 5)[0].slug, "logo.png");
        assert!(lib.search("nothing-here", "", 5).is_empty());
    }

    #[test]
    fn deliver_blocks_invalid_and_records() {
        let d = util::test_home("dlv");
        let s = d.clone();
        std::fs::write(d.join("bad.pdf"), b"hello").unwrap();
        let e = deliver(&s, "s1", "here", &[("bad.pdf".into(), d.join("bad.pdf"))], true).unwrap_err();
        assert!(e.contains("not sent"));
        std::fs::write(d.join("ok.md"), "# done").unwrap();
        let m = deliver(&s, "s1", "here", &[("ok.md".into(), d.join("ok.md"))], false).unwrap();
        assert_eq!(m["final"], json!(false));
        assert!(m["attachments"][0]["url"].as_str().unwrap().starts_with("arcmate://assets/ok.md/v1"));
        assert!(util::area(&s).join("deliveries/s1.jsonl").exists());
    }
}
