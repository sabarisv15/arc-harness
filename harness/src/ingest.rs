//! Port of harness/ingest.py: parse an upload once, store its text keyed by content hash
//! (<uploads>/<hash>/manifest.json + pages/NNN.md + full.md), index it. Per PDF page: the text layer (pdftotext) when it
//! is long enough, else one page image per vision call (or, with scan_route "image", no transcription and a note).
//! Office files (docx / pptx / xlsx) are read from their XML, text files decoded, other binaries kept unparsed.

use crate::config::{IngestConfig, Settings};
use crate::events::bus;
use crate::index::Index;
use crate::llm::{LlmClient, RequestOpts};
use crate::parsers::{get_backend, PageParse};
use crate::pystr::{splitlines, strip};
use crate::pytext::py;
use crate::tools::docs::{self, IMAGE_EXTS, MAX_IMAGE_PX, SCAN_NOTE};
use crate::zipxml::{parse_xml, Element, Zip};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub const INGEST_VERSION: i64 = 3;
pub const ROTATE_METHOD: i64 = 2;
pub const ROTATE_LONG_SIDE: u32 = 768;
pub const XLSX_MAX_ROWS: usize = 2000;
// R9 2026-11-28: ODT, RTF, EPUB and HTML too (ha-8241126.txt:3-15; formats.rs)
pub const READABLE_EXTS: [&str; 14] = [".pdf", ".docx", ".pptx", ".xlsx", ".png", ".jpg", ".jpeg", ".webp", ".gif",
    ".odt", ".rtf", ".epub", ".html", ".htm"];
const W: &str = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}";
const SS: &str = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}";
const REL: &str = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}";
const OFFICE_HINT_KEYS: [&str; 12] = [".doc", ".xls", ".ppt", ".xlsm", ".xlsb", ".odt", ".ods", ".odp", ".rtf", ".pages", ".numbers", ".key"];

fn office_hint(ext: &str) -> Option<&'static str> {
    OFFICE_HINT_KEYS.contains(&ext).then(|| py(&format!("ingest._OFFICE_HINT[{ext}]")))
}

fn tamil_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new("[\u{0b80}-\u{0bff}]").unwrap())
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default()
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The upload is a file type ingest cannot read.
#[derive(Debug, Clone)]
pub struct UnsupportedFormat(pub String);

/// Decode a text upload: UTF-16 and UTF-8-BOM recognised by their BOM; NUL bytes or invalid text refused.
pub fn read_plain_text(path: &Path) -> Result<String, UnsupportedFormat> {
    let ext = ext_of(path);
    let raw = std::fs::read(path).map_err(|e| UnsupportedFormat(format!("OSError: {e}")))?;
    let hint = office_hint(&ext).map(|h| format!(" Save it as {h} (or PDF) and upload that.")).unwrap_or_default();
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        let le = raw[0] == 0xFF;
        let u: Vec<u16> = raw[2..].chunks(2).map(|c| if c.len() < 2 { 0xFFFF } else if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        if raw.len() % 2 == 0 {
            if let Ok(s) = String::from_utf16(&u) {
                return Ok(s);
            }
        }
    } else if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(&raw[3..]).into_owned());
    } else if raw.starts_with(b"PK\x03\x04") || raw.starts_with(b"%PDF-") || raw[..raw.len().min(8192)].contains(&0) {
    } else if let Ok(s) = String::from_utf8(raw.clone()) {
        return Ok(if ext == ".eml" { eml_text(&s) } else { s }); // GH2-08-11
    }
    let name = name_of(path);
    Err(UnsupportedFormat(format!("{name}: unsupported file type '{}'; ingest reads PDF, DOCX, PPTX, XLSX, PNG/JPG/GIF/WEBP images and plain \
                                   text files, not this binary format.{hint}", if ext.is_empty() { "none" } else { &ext })))
}

/// Why a PDF cannot be ingested at all, or None. The Claude API takes only standard PDFs, "no passwords/encryption"
/// (build-with-claude/pdf-support, "Check PDF requirements"; docs/reference/anthropic-raw/inv/raw/WEB-20261127/pages/
/// pf__build-with-claude__pdf-support.md:65), and turns the others away with an error. Here poppler opened a locked
/// bank statement as 0 pages, ingest said "done" with nothing in it, the chat dropped the attachment without a word
/// and the model told the user only one PDF was attached (chat t_ad2287d011, 2026-11-28).
pub fn pdf_open_error(pdf: &Path, display: &str) -> Option<String> {
    if docs::pdf_page_count(pdf) > 0 {
        return None;
    }
    Some(if docs::pdf_is_encrypted(pdf) {
        format!("{display} is password-protected, so it cannot be read. Upload a copy without the password (open it and save or \
                 print it again as a PDF).")
    } else {
        format!("{display} has no pages that can be opened; it may be damaged or not a real PDF.")
    })
}

/// The first 16 hex digits of the file's SHA-256.
pub fn file_hash(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| format!("OSError: {e}"))?;
    let mut h = crate::zipxml::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("OSError: {e}"))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.hex()[..16].to_string())
}

// ---------------------------------------------------------------- office formats

fn ws_squash(s: &str) -> String {
    crate::index::chunk_text(s, usize::MAX / 2, 0).into_iter().next().unwrap_or_default()
}

fn md_row(cells: &[String]) -> String {
    format!("| {} |", cells.iter().map(|c| c.replace('|', "\\|")).collect::<Vec<_>>().join(" | "))
}

/// Rows of cells -> a pipe table (first row is the header); short rows are padded.
pub fn md_table(rows: &[Vec<String>]) -> String {
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    if width == 0 {
        return String::new();
    }
    let rows: Vec<Vec<String>> = rows.iter().map(|r| { let mut r = r.clone(); r.resize(width, String::new()); r }).collect();
    let mut out = vec![md_row(&rows[0]), md_row(&vec!["---".to_string(); width])];
    out.extend(rows[1..].iter().map(|r| md_row(r)));
    out.join("\n")
}

fn docx_styles(z: &Zip) -> BTreeMap<String, String> {
    let Ok(root) = z.read("word/styles.xml").and_then(|b| parse_xml(&b)) else { return BTreeMap::new() };
    let mut out = BTreeMap::new();
    for st in root.iter_tag(&format!("{W}style")) {
        if let (Some(nm), Some(id)) = (st.find(&format!("{W}name")), st.get(&format!("{W}styleId")).filter(|s| !s.is_empty())) {
            out.insert(id.to_string(), nm.get(&format!("{W}val")).unwrap_or("").to_lowercase());
        }
    }
    out
}

fn docx_par_text(p: &Element) -> String {
    let mut parts = String::new();
    for el in p.iter() {
        if el.tag == format!("{W}t") {
            parts += el.text.as_deref().unwrap_or("");
        } else if [format!("{W}tab"), format!("{W}br"), format!("{W}cr")].contains(&el.tag) {
            parts.push(' ');
        }
    }
    ws_squash(&parts)
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_numeric())
}

fn docx_blocks(parent: &Element, styles: &BTreeMap<String, String>, out: &mut Vec<(&'static str, String)>) {
    static R: OnceLock<(Regex, Regex)> = OnceLock::new();
    let (head, list) = R.get_or_init(|| (Regex::new(r"^heading\s*(\d)").unwrap(), Regex::new(r"^list (?:bullet|number|continue)").unwrap()));
    for el in &parent.children {
        if el.tag == format!("{W}p") {
            let text = docx_par_text(el);
            if text.is_empty() {
                continue;
            }
            let ppr = el.find(&format!("{W}pPr"));
            let sid = ppr.and_then(|p| p.find(&format!("{W}pStyle"))).and_then(|s| s.get(&format!("{W}val"))).unwrap_or("").to_string();
            let name = styles.get(&sid).cloned().unwrap_or(sid).to_lowercase();
            let m = head.captures(&name);
            let num_pr = ppr.and_then(|p| p.find(&format!("{W}numPr")));
            if m.is_some() || name == "title" {
                let lvl: usize = m.map(|c| c[1].parse().unwrap_or(1)).unwrap_or(1);
                out.push(("block", format!("{} {text}", "#".repeat(lvl.min(6)))));
            } else if let Some(np) = num_pr {
                let v = np.find(&format!("{W}ilvl")).and_then(|l| l.get(&format!("{W}val"))).unwrap_or("");
                // RDT-09: cap list nesting depth to 16
                let depth = if is_digits(v) { v.parse::<usize>().unwrap_or(0).min(16) } else { 0 };
                out.push(("item", format!("{}- {text}", "  ".repeat(depth))));
            } else if list.is_match(&name) {
                let last = name.chars().last().unwrap_or(' ');
                let depth = last.to_digit(10).map(|d| (d as i64 - 1).clamp(0, 16) as usize).unwrap_or(0);
                out.push(("item", format!("{}- {text}", "  ".repeat(depth))));
            } else {
                out.push(("block", text));
            }
        } else if el.tag == format!("{W}tbl") {
            let mut rows = vec![];
            for tr in el.findall(&format!("{W}tr")) {
                let mut cells = vec![];
                for tc in tr.findall(&format!("{W}tc")) {
                    cells.push(tc.iter_tag(&format!("{W}p")).iter().map(|p| docx_par_text(p)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" "));
                    let span = tc.find(&format!("{W}tcPr/{W}gridSpan")).and_then(|s| s.get(&format!("{W}val")));
                    if let Some(s) = span.filter(|s| is_digits(s)) {
                        // RDT-09: cap gridSpan to 1000 to prevent OOM DoS on malicious DOCX
                        let n: usize = s.parse::<usize>().unwrap_or(1).min(1000);
                        cells.extend(std::iter::repeat_n(String::new(), n.saturating_sub(1)));
                    }
                }
                rows.push(cells);
            }
            let t = md_table(&rows);
            if !t.is_empty() {
                out.push(("block", t));
            }
        } else if el.tag == format!("{W}sdt") {
            if let Some(c) = el.find(&format!("{W}sdtContent")) {
                docx_blocks(c, styles, out);
            }
        }
    }
}

/// Paragraph breaks, headings ("#"), list items ("-") and tables (pipe tables) are kept.
pub fn extract_docx(path: &Path) -> Result<Vec<String>, String> {
    let z = Zip::open(path)?;
    let Ok(doc) = z.read("word/document.xml").and_then(|b| parse_xml(&b)) else { return Ok(vec![]) };
    let mut blocks = vec![];
    if let Some(body) = doc.find(&format!("{W}body")) {
        docx_blocks(body, &docx_styles(&z), &mut blocks);
    }
    let mut text = String::new();
    for (i, (kind, t)) in blocks.iter().enumerate() {
        if i > 0 {
            text += if *kind == "item" && blocks[i - 1].0 == "item" { "\n" } else { "\n\n" };
        }
        text += t;
    }
    Ok(if strip(&text).is_empty() { vec![] } else { vec![text] })
}

fn xml_text(z: &Zip, name: &str) -> String {
    let Ok(root) = z.read(name).and_then(|b| parse_xml(&b)) else { return String::new() };
    root.itertext().iter().map(|t| strip(t)).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}

pub fn extract_pptx(path: &Path) -> Result<Vec<String>, String> {
    let z = Zip::open(path)?;
    let rx = Regex::new(r"^ppt/slides/slide\d+\.xml").unwrap();
    let num = Regex::new(r"(\d+)").unwrap();
    let mut slides: Vec<String> = z.namelist().into_iter().filter(|n| rx.is_match(n)).collect();
    slides.sort_by_key(|n| num.captures(n).and_then(|c| c[1].parse::<u64>().ok()).unwrap_or(0));
    Ok(slides.iter().map(|s| xml_text(&z, s)).collect())
}

fn col_index(r: &str) -> i64 {
    // RDT-09: checked arithmetic + cap at Excel's max column index (16_384) to prevent overflow/OOM
    let mut n = 0i64;
    for ch in r.chars().take_while(|c| c.is_ascii_alphabetic()) {
        let Some(next) = n.checked_mul(26).and_then(|v| v.checked_add(ch.to_ascii_uppercase() as i64 - 64)) else {
            return 16_384;
        };
        n = next;
        if n > 16_384 {
            return 16_384;
        }
    }
    (n - 1).clamp(0, 16_384)
}

fn xlsx_sheets(z: &Zip) -> Vec<(String, String)> {
    let names = z.namelist();
    let mut out = vec![];
    if let (Ok(wb), Ok(rels)) = (z.read("xl/workbook.xml").and_then(|b| parse_xml(&b)), z.read("xl/_rels/workbook.xml.rels").and_then(|b| parse_xml(&b))) {
        let map: BTreeMap<String, String> = rels.children.iter().filter_map(|r| Some((r.get("Id")?.to_string(), r.get("Target")?.to_string()))).collect();
        for sh in wb.iter_tag(&format!("{SS}sheet")) {
            let target = sh.get(&format!("{REL}id")).and_then(|i| map.get(i)).cloned().unwrap_or_default();
            let part = match target.strip_prefix('/') { Some(t) => t.to_string(), None => format!("xl/{target}") };
            if names.contains(&part) {
                out.push((sh.get("name").filter(|n| !n.is_empty()).unwrap_or(&part).to_string(), part));
            }
        }
    }
    if out.is_empty() {
        let rx = Regex::new(r"^xl/worksheets/sheet\d+\.xml").unwrap();
        let mut parts: Vec<String> = names.into_iter().filter(|n| rx.is_match(n)).collect();
        parts.sort();
        out = parts.into_iter().map(|n| (n.trim_start_matches("xl/worksheets/").trim_end_matches(".xml").to_string(), n)).collect();
    }
    out
}

/// One page per sheet: "## Sheet: <name>", then every non-empty row with every cell (empty cells keep their column).
pub fn extract_xlsx(path: &Path) -> Result<Vec<String>, String> {
    let z = Zip::open(path)?;
    let mut shared = vec![];
    if z.namelist().iter().any(|n| n == "xl/sharedStrings.xml") {
        let root = parse_xml(&z.read("xl/sharedStrings.xml")?)?;
        for si in root.findall(&format!("{SS}si")) {
            shared.push(si.iter_tag(&format!("{SS}t")).iter().map(|t| t.text.clone().unwrap_or_default()).collect::<String>());
        }
    }
    let nl = Regex::new(r"\s*[\r\n]+\s*").unwrap();
    let mut pages = vec![];
    for (name, part) in xlsx_sheets(&z) {
        let root = parse_xml(&z.read(&part)?)?;
        let mut rows: Vec<Vec<String>> = vec![];
        for row in root.iter_tag(&format!("{SS}row")) {
            let mut cells: Vec<String> = vec![];
            for c in row.findall(&format!("{SS}c")) {
                let idx = c.get("r").filter(|r| !r.is_empty()).map(col_index).unwrap_or(cells.len() as i64);
                while (cells.len() as i64) < idx {
                    cells.push(String::new());
                }
                let t = c.get("t");
                let val = if t == Some("inlineStr") {
                    c.iter_tag(&format!("{SS}t")).iter().map(|x| x.text.clone().unwrap_or_default()).collect()
                } else {
                    let mut v = c.find(&format!("{SS}v")).and_then(|v| v.text.clone()).unwrap_or_default();
                    if t == Some("s") && is_digits(&v) && v.parse::<usize>().is_ok_and(|i| i < shared.len()) {
                        v = shared[v.parse::<usize>().unwrap()].clone();
                    } else if t == Some("b") {
                        v = if v == "1" { "TRUE".into() } else { "FALSE".into() };
                    }
                    v
                };
                cells.push(strip(&nl.replace_all(&val, " ").replace('|', "/")).to_string());
            }
            if cells.iter().any(|c| !c.is_empty()) {
                rows.push(cells);
            }
        }
        let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let mut text = format!("## Sheet: {name}\n");
        if rows.len() > XLSX_MAX_ROWS {
            text += &format!("[first {XLSX_MAX_ROWS} of {} rows shown; the other rows are not in this text]\n", rows.len());
        }
        text += &rows.iter().take(XLSX_MAX_ROWS).map(|r| { let mut r = r.clone(); r.resize(width, String::new()); r.join(" | ") }).collect::<Vec<_>>().join("\n");
        pages.push(text);
    }
    Ok(pages)
}

/// A .docx / .pptx with pictures gets a PDF copy (LibreOffice) next to its pages so view_pages can show them.
fn office_pdf_copy(settings: &Settings, src: &Path, out: &Path) -> Option<(String, i64)> {
    let z = Zip::open(src).ok()?;
    let rx = Regex::new(py("ingest._OFFICE_MEDIA.re")).ok()?;
    let n = z.namelist().iter().filter(|n| rx.is_match(n)).count() as i64;
    if n == 0 {
        return None;
    }
    let exe = match crate::sandbox::lo_program(settings) {
        Some(p) => p.join("soffice.exe"),
        None => crate::sandbox::which("soffice").or_else(|| crate::sandbox::which("libreoffice"))?,
    };
    let profile = std::env::temp_dir().join(format!("arc-lo-{}", uuid::Uuid::new_v4().simple()));
    let _ = std::fs::create_dir_all(&profile);
    let uri = format!("file:///{}", profile.display().to_string().replace('\\', "/").trim_start_matches('/'));
    let argv = vec![exe.display().to_string(), format!("-env:UserInstallation={uri}"), "--headless".into(), "--convert-to".into(), "pdf".into(),
                    "--outdir".into(), out.display().to_string(), src.display().to_string()];
    let _ = crate::sandbox::run_program_sync(argv, None, std::time::Duration::from_secs(180));
    let _ = std::fs::remove_dir_all(&profile);
    let pdf = out.join(format!("{}.pdf", src.file_stem()?.to_string_lossy()));
    (pdf.is_file() && pdf.metadata().ok()?.len() > 0).then(|| (name_of(&pdf), n))
}

// ---------------------------------------------------------------- pdf helpers

/// Share of 'broken' tokens (replacement chars, CJK / Arabic glyphs inside Tamil words).
pub fn page_defect_ratio(text: &str) -> f64 {
    let toks: Vec<&str> = text.split(crate::pystr::isspace).filter(|t| !t.is_empty()).collect();
    if toks.is_empty() {
        return 0.0;
    }
    let junk = Regex::new("[\u{4e00}-\u{9fff}\u{0600}-\u{06ff}]").unwrap();
    toks.iter().filter(|w| w.contains('\u{fffd}') || (tamil_re().is_match(w) && junk.is_match(w))).count() as f64 / toks.len() as f64
}

/// Try to read the printed page number (last / first short numeric lines); else the PDF page.
pub fn printed_page_label(page_text: &str, pdf_page: usize) -> String {
    static R: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (end, start, full) = R.get_or_init(|| (Regex::new(r"(?:^|\s)(\d{1,3})\s*$").unwrap(), Regex::new(r"^\s*(\d{1,3})(?:\s|$)").unwrap(),
                                               Regex::new(r"(?i)^(?:page\s*)?(\d{1,3})$").unwrap()));
    let lines: Vec<&str> = splitlines(page_text).into_iter().map(strip).filter(|l| !l.is_empty()).collect();
    let mut cands: Vec<&str> = lines[lines.len().saturating_sub(3)..].to_vec();
    cands.extend(lines.iter().take(3));
    for l in &cands {
        if let Some(m) = end.captures(l).or_else(|| start.captures(l)) {
            if l.chars().count() < 120 {
                return m[1].to_string();
            }
        }
    }
    for c in &cands {
        if let Some(m) = full.captures(c) {
            return m[1].to_string();
        }
    }
    pdf_page.to_string()
}

/// A cached ingest is reused unless a vision page failed, the routes asked for now differ, or it predates one-page calls.
pub fn cache_ok(m: &Value, cfg: &IngestConfig) -> bool {
    if m.get("warnings").and_then(Value::as_array).is_some_and(|w| w.iter().any(|w| w.get("issue").and_then(Value::as_str) != Some("empty"))) {
        return false;
    }
    let route: Vec<&str> = m.get("route").and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let scanned = route.iter().any(|r| *r == "vlm" || *r == "image");
    let want = if cfg.scan_route == "image" { "image" } else { "transcribe" };
    if scanned && m.get("scan_route").and_then(Value::as_str).unwrap_or("transcribe") != want {
        return false;
    }
    if scanned && cfg.auto_rotate && (crate::llm::is_falsy(m.get("auto_rotate")) || m.get("rotate_method").and_then(Value::as_i64).unwrap_or(1) < ROTATE_METHOD) {
        return false;
    }
    let srcname = [m.get("source"), m.get("file")].into_iter().flatten().find(|v| !crate::llm::is_falsy(Some(v)))
        .and_then(Value::as_str).unwrap_or("").to_lowercase();
    if cfg.layout_text && srcname.ends_with(".pdf") && crate::llm::is_falsy(m.get("layout_text")) {
        return false;
    }
    // a PDF that ingested as 0 pages before pdf_open_error is not a result: ingest it again so the upload gets the reason
    if srcname.ends_with(".pdf") && m.get("pages").and_then(Value::as_u64).unwrap_or(0) == 0 {
        return false;
    }
    !route.contains(&"vlm") || m.get("ingest_version").and_then(Value::as_i64).unwrap_or(1) >= INGEST_VERSION
}

/// json.dumps(v, ensure_ascii=False, indent=n), as Python writes manifests.
pub fn py_json_indent(v: &Value, n: usize) -> String {
    fn go(v: &Value, n: usize, lvl: usize, out: &mut String) {
        let pad = |l: usize| " ".repeat(n * l);
        match v {
            Value::Array(a) if !a.is_empty() => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    out.push_str(if i == 0 { "\n" } else { ",\n" });
                    out.push_str(&pad(lvl + 1));
                    go(x, n, lvl + 1, out);
                }
                out.push('\n');
                out.push_str(&pad(lvl));
                out.push(']');
            }
            Value::Object(o) if !o.is_empty() => {
                out.push('{');
                for (i, (k, x)) in o.iter().enumerate() {
                    out.push_str(if i == 0 { "\n" } else { ",\n" });
                    out.push_str(&pad(lvl + 1));
                    out.push_str(&Value::String(k.clone()).to_string());
                    out.push_str(": ");
                    go(x, n, lvl + 1, out);
                }
                out.push('\n');
                out.push_str(&pad(lvl));
                out.push('}');
            }
            other => out.push_str(&crate::llm::py_dumps(other)),
        }
    }
    let mut out = String::new();
    go(v, n, 0, &mut out);
    out
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

pub struct Ingestor {
    pub llm: LlmClient,
    pub index: Arc<Index>,
    pub settings: Arc<Settings>,
    pub root: PathBuf,
}

impl Ingestor {
    pub fn new(settings: Arc<Settings>, llm: LlmClient, index: Arc<Index>) -> Self {
        let root = PathBuf::from(&settings.paths.uploads_dir);
        Self { llm, index, settings, root }
    }

    fn cfg(&self) -> &IngestConfig {
        &self.settings.ingest
    }

    fn emit(&self, sid: &str, d: Value) {
        if let Value::Object(m) = d {
            bus().emit(sid, "ingest_progress", m);
        }
    }

    pub async fn ingest(&self, src: &Path, scope: &str, session_id: &str, force_vlm: bool) -> Result<Value, String> {
        let display = Regex::new(r"^[0-9a-f]{6}_").unwrap().replace(&name_of(src), "").into_owned();
        let s2 = src.to_path_buf();
        let h = tokio::task::spawn_blocking(move || file_hash(&s2)).await.map_err(|e| e.to_string())??;
        let out = self.root.join(&h);
        let manifest = out.join("manifest.json");
        if !force_vlm {
            if let Some(m) = self.cached(&manifest, scope, &display, &h)? {
                self.emit(session_id, json!({"file": display, "status": "cached", "pages": m.get("pages")}));
                return Ok(m);
            }
        }
        let ext = ext_of(src);
        let mut plain = String::new();
        if !READABLE_EXTS.contains(&ext.as_str()) {
            match read_plain_text(src) {
                Ok(t) => plain = t,
                Err(e) if office_hint(&ext).is_some() => return Err(format!("UnsupportedFormat: {}", e.0)),
                Err(e) => return self.keep_binary(src, &out, &display, &h, &e.0),
            }
        }
        if ext == ".pdf" {
            let (s2, d2) = (src.to_path_buf(), display.clone());
            if let Some(e) = tokio::task::spawn_blocking(move || pdf_open_error(&s2, &d2)).await.map_err(|e| e.to_string())? {
                return Err(format!("UnsupportedFormat: {e}"));
            }
        }
        std::fs::create_dir_all(out.join("pages")).map_err(|e| format!("OSError: {e}"))?;
        for old in std::fs::read_dir(out.join("pages")).into_iter().flatten().flatten() {
            if name_of(&old.path()).ends_with(".layout.txt") {
                let _ = std::fs::remove_file(old.path());
            }
        }
        // The original is kept under its own name, not the incoming "<6 hex>_" one: the same picture uploaded again
        // while its first ingest was still running (or re-ingested later) got a second prefixed copy in this folder,
        // and every chat it was attached to saw two identical files (chat t_d14eb660ae, 2026-11-25: one upload, the
        // model said "both attachments are byte-identical duplicates").
        let stored = stored_name(src, &display);
        std::fs::copy(src, out.join(&stored)).map_err(|e| format!("OSError: {e}"))?;
        drop_stale_originals(&out, &display, &stored);
        let t0 = crate::trajectory::now_s();
        let cfg = self.cfg().clone();
        let image_route = cfg.scan_route == "image";
        let mut pages: Vec<String>;
        let mut route: Vec<String>;
        let mut layouts: BTreeMap<usize, Vec<Value>> = BTreeMap::new();
        let mut warnings: Vec<Value> = vec![];
        let mut scan_notes: BTreeMap<usize, String> = BTreeMap::new();
        let mut rotation: BTreeMap<usize, i64> = BTreeMap::new();
        let mut pdf_copy = None;
        let mut layout_pages: Vec<usize> = vec![];
        let orig = format!("/work/docs/{h}/{stored}");
        let srcname = stored.clone();
        if ext == ".pdf" {
            let s2 = src.to_path_buf();
            let text_pages: Vec<String> = tokio::task::spawn_blocking(move || {
                let n = docs::pdf_page_count(&s2);
                (1..=n).map(|i| docs::pdf_page_text(&s2, i, false)).collect()
            }).await.map_err(|e| e.to_string())?;
            let n = text_pages.len();
            self.emit(session_id, json!({"file": srcname, "status": "start", "pages": n}));
            let mut need_vlm: Vec<usize> = (1..=n).filter(|&i| {
                let t = &text_pages[i - 1];
                force_vlm || (strip(t).chars().count() as i64) < cfg.min_text_chars_for_text_route
                    || (cfg.tamil_vlm_on_defects && tamil_re().is_match(t) && page_defect_ratio(t) > cfg.tamil_defect_threshold)
            }).collect();
            pages = text_pages.clone();
            route = vec!["text".into(); n];
            if let Some(parser) = get_backend(&cfg, &self.llm)? {
                let parsed = self.parse_pages(&parser, src, n, session_id).await;
                for (pg, pp) in &parsed {
                    pages[pg - 1] = if tamil_re().is_match(&pp.markdown) { docs::repair_tamil(&pp.markdown) } else { pp.markdown.clone() };
                    route[pg - 1] = parser.name().into();
                    layouts.insert(*pg, pp.blocks.clone());
                }
                need_vlm.retain(|i| !parsed.contains_key(i));
            }
            for &i in &need_vlm {
                route[i - 1] = if image_route { "image".into() } else { "vlm".into() };
            }
            if cfg.layout_text {
                for (i, t) in text_pages.iter().enumerate() {
                    if strip(t).chars().count() as i64 >= cfg.min_text_chars_for_text_route {
                        let lt = docs::pdf_page_text(src, i + 1, true);
                        if !strip(&lt).is_empty() {
                            std::fs::write(out.join("pages").join(format!("{:03}.layout.txt", i + 1)), &lt).map_err(|e| format!("OSError: {e}"))?;
                            layout_pages.push(i + 1);
                        }
                    }
                }
            }
            // RDT-15: skip detect_rotations VLM calls when scan_route == "image"
            if cfg.auto_rotate && !image_route && !need_vlm.is_empty() {
                rotation = self.detect_rotations(src, &need_vlm, session_id).await;
            }
            if image_route {
                for &pg in &need_vlm {
                    scan_notes.insert(pg, format!("{SCAN_NOTE} page {pg} has no usable text layer (missing, too short or damaged) and was not \
                        transcribed; look at it as an image with view_pages(path='{orig}', pages=[{pg}]) or read(path='{orig}', pages=[{pg}])]"));
                }
                need_vlm.clear();
            }
            // vision pages in parallel, one page per call
            let sem = Arc::new(tokio::sync::Semaphore::new(cfg.vlm_parallel.max(1) as usize));
            let done = std::sync::atomic::AtomicUsize::new(0);
            let total = need_vlm.len();
            let jobs = need_vlm.iter().map(|&pg| {
                let (sem, rot) = (sem.clone(), rotation.get(&pg).copied().unwrap_or(0));
                let (srcname, done) = (srcname.clone(), &done);
                async move {
                    let _p = sem.acquire_owned().await;
                    let r = self.vlm_page(src, pg, rot).await;
                    let d = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    self.emit(session_id, json!({"file": srcname, "status": "vlm", "done": d, "total": total}));
                    (pg, r)
                }
            });
            for (pg, (txt, issue)) in futures_util::future::join_all(jobs).await {
                pages[pg - 1] = if tamil_re().is_match(&txt) { docs::repair_tamil(&txt) } else { txt };
                if !issue.is_empty() {
                    warnings.push(json!({"page": pg, "issue": issue}));
                }
            }
            warnings.sort_by_key(|w| w["page"].as_i64().unwrap_or(0));
        } else if IMAGE_EXTS.contains(&ext.as_str()) {
            let mut mime = match ext.as_str() { ".png" => "image/png", ".webp" => "image/webp", _ => "image/jpeg" }.to_string();
            let mut data = std::fs::read(src).map_err(|e| format!("OSError: {e}"))?;
            if ext == ".gif" && !(image_route && !cfg.auto_rotate) {
                match docs::prepare_image(&data, MAX_IMAGE_PX, 0, None, 1.0, 0) {
                    Ok((b, m, _)) => {
                        data = b;
                        mime = m;
                    }
                    Err(_) => return Err(format!("UnsupportedFormat: {srcname}: a GIF needs Pillow to be converted to PNG; convert it and upload the PNG")),
                }
            }
            if cfg.auto_rotate {
                if let Ok((small, smime, _)) = docs::prepare_image(&data, ROTATE_LONG_SIDE, 0, None, 1.0, 0) {
                    let deg = docs::upright_rotation(&self.llm, &small, &smime, cfg.vlm_temperatures.first().copied().unwrap_or(0.0)).await;
                    if deg != 0 {
                        rotation.insert(1, deg);
                        if let Ok((b, m, _)) = docs::prepare_image(&data, MAX_IMAGE_PX, deg, None, 1.0, 0) {
                            data = b;
                            mime = m;
                        }
                    }
                }
            }
            if image_route {
                pages = vec![String::new()];
                route = vec!["image".into()];
                scan_notes.insert(1, format!("{SCAN_NOTE} this upload is an image and was not transcribed; look at it with view_pages(path='{orig}') or read(path='{orig}')]"));
            } else {
                let (txt, issue) = self.vlm_transcribe(&data, &mime, &format!("This is the image {display}. ")).await;
                pages = vec![txt];
                route = vec!["vlm".into()];
                if !issue.is_empty() {
                    warnings.push(json!({"page": 1, "issue": issue}));
                }
            }
        } else if ext == ".docx" {
            pages = extract_docx(src)?;
            route = vec!["text".into()];
            pdf_copy = office_pdf_copy(&self.settings, src, &out);
        } else if ext == ".pptx" {
            pages = extract_pptx(src)?;
            route = vec!["text".into(); pages.len()];
            pdf_copy = office_pdf_copy(&self.settings, src, &out);
        } else if ext == ".xlsx" {
            pages = extract_xlsx(src)?;
            route = vec!["text".into(); pages.len()];
        } else if matches!(ext.as_str(), ".odt" | ".rtf" | ".epub" | ".html" | ".htm") {
            // R9 (formats.rs)
            pages = match ext.as_str() {
                ".odt" => formats::extract_odt(src)?,
                ".rtf" => formats::extract_rtf(src)?,
                ".epub" => formats::extract_epub(src)?,
                _ => formats::extract_html(src)?,
            };
            route = vec!["text".into(); pages.len()];
        } else {
            pages = vec![plain];
            route = vec!["text".into()];
        }
        let labels: Vec<String> = pages.iter().enumerate().map(|(i, p)| printed_page_label(p, i + 1)).collect();
        let chars: usize = pages.iter().map(|p| p.chars().count()).sum();
        if !scan_notes.is_empty() {
            pages = pages.iter().enumerate().map(|(i, p)| match scan_notes.get(&(i + 1)) {
                Some(n) => format!("{}{n}", if strip(p).is_empty() { String::new() } else { format!("{}\n", p.trim_end()) }),
                None => p.clone(),
            }).collect();
        }
        let mut m = Map::new();
        m.insert("file".into(), json!(display));
        m.insert("hash".into(), json!(h));
        m.insert("pages".into(), json!(pages.len()));
        m.insert("route".into(), json!(route));
        m.insert("chars".into(), json!(chars));
        m.insert("page_labels".into(), json!(labels));
        m.insert("seconds".into(), json!(round1(crate::trajectory::now_s() - t0)));
        m.insert("dir".into(), json!(out.display().to_string()));
        m.insert("figures".into(), json!(pages.iter().map(|p| p.matches("[Figure").count()).sum::<usize>()));
        m.insert("ingest_version".into(), json!(INGEST_VERSION));
        m.insert("source".into(), json!(srcname));
        m.insert("scan_route".into(), json!(if image_route { "image" } else { "transcribe" }));
        if let Some((name, n)) = pdf_copy {
            m.insert("pdf_copy".into(), json!(name));
            m.insert("pictures".into(), json!(n));
        }
        if !warnings.is_empty() {
            m.insert("warnings".into(), json!(warnings));
        }
        if !layouts.is_empty() {
            m.insert("parser".into(), json!({"backend": cfg.parser_backend, "pages": layouts.keys().collect::<Vec<_>>()}));
        }
        if cfg.layout_text && ext == ".pdf" {
            m.insert("layout_text".into(), json!(true));
            m.insert("layout_pages".into(), json!(layout_pages));
        }
        if cfg.auto_rotate {
            m.insert("auto_rotate".into(), json!(true));
            m.insert("rotation".into(), Value::Object(rotation.iter().map(|(k, v)| (k.to_string(), json!(v))).collect()));
            m.insert("rotate_method".into(), json!(ROTATE_METHOD));
        }
        let m = Value::Object(m);
        self.write_out(&out, &pages, &layouts, &m)?;
        self.index.add_document(scope, &display, &pages, true, Some(&labels), &h)?;
        self.index.embed_missing(scope, &display).await;
        let mut ev = m.as_object().unwrap().clone();
        ev.remove("route");
        ev.insert("status".into(), json!("done"));
        bus().emit(session_id, "ingest_progress", ev);
        Ok(m)
    }

    fn cached(&self, manifest: &Path, scope: &str, display: &str, h: &str) -> Result<Option<Value>, String> {
        if !manifest.exists() {
            return Ok(None);
        }
        let m: Value = serde_json::from_str(&std::fs::read_to_string(manifest).map_err(|e| format!("OSError: {e}"))?)
            .map_err(|e| format!("JSONDecodeError: {e}"))?;
        if !cache_ok(&m, self.cfg()) {
            return Ok(None);
        }
        // a folder from before the fix above may still hold a second copy; keep only the one the manifest names
        if let (Some(file), Some(src)) = (m.get("file").and_then(Value::as_str), m.get("source").and_then(Value::as_str)) {
            drop_stale_originals(manifest.parent().unwrap(), file, src);
        }
        if crate::llm::is_falsy(m.get("binary")) && !self.index.has_document(scope, display, h) {
            let n = m.get("pages").and_then(Value::as_u64).unwrap_or(0) as usize;
            let dir = manifest.parent().unwrap().join("pages");
            let pages: Vec<String> = (1..=n).map(|i| std::fs::read_to_string(dir.join(format!("{i:03}.md")))).collect::<Result<_, _>>()
                .map_err(|e| format!("OSError: {e}"))?;
            let labels: Option<Vec<String>> = m.get("page_labels").and_then(Value::as_array)
                .map(|a| a.iter().map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect());
            self.index.add_document(scope, display, &pages, true, labels.as_deref(), h)?;
        }
        Ok(Some(m))
    }

    fn write_out(&self, out: &Path, pages: &[String], layouts: &BTreeMap<usize, Vec<Value>>, m: &Value) -> Result<(), String> {
        let e = |x: std::io::Error| format!("OSError: {x}");
        for (i, p) in pages.iter().enumerate() {
            std::fs::write(out.join("pages").join(format!("{:03}.md", i + 1)), p).map_err(e)?;
        }
        for (i, blocks) in layouts {
            std::fs::write(out.join("pages").join(format!("{i:03}.layout.json")), crate::llm::py_dumps(&json!(blocks))).map_err(e)?;
        }
        let full = pages.iter().enumerate().map(|(i, p)| format!("## Page {}\n{p}", i + 1)).collect::<Vec<_>>().join("\n\n");
        std::fs::write(out.join("full.md"), full).map_err(e)?;
        std::fs::write(out.join("manifest.json"), py_json_indent(m, 1)).map_err(e)?;
        Ok(())
    }

    async fn parse_pages(&self, parser: &crate::parsers::Backend, src: &Path, n: usize, sid: &str) -> BTreeMap<usize, PageParse> {
        let cfg = self.cfg();
        let sem = Arc::new(tokio::sync::Semaphore::new(cfg.parser_parallel.max(1) as usize));
        let parsed = std::sync::Mutex::new(BTreeMap::new());
        let srcname = name_of(src);
        let jobs = (1..=n).map(|pg| {
            let (sem, parsed, srcname) = (sem.clone(), &parsed, srcname.clone());
            async move {
                let _p = sem.acquire_owned().await;
                let r: Result<PageParse, String> = async {
                    let img = render_page_dpi(src, pg, cfg.parser_dpi)?;
                    tokio::time::timeout(std::time::Duration::from_secs(cfg.parser_timeout_s.max(1) as u64), parser.parse(&img, pg)).await
                        .map_err(|_| "TimeoutError: ".to_string())?
                }.await;
                match r {
                    Ok(pp) if !strip(&pp.markdown).is_empty() => {
                        parsed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(pg, pp);
                    }
                    Ok(_) => {}
                    Err(e) => self.emit(sid, json!({"file": srcname, "status": "parser_fallback", "page": pg, "error": e.chars().take(200).collect::<String>()})),
                }
                let d = parsed.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len();
                self.emit(sid, json!({"file": srcname, "status": parser.name(), "done": d, "total": n}));
            }
        });
        futures_util::future::join_all(jobs).await;
        parsed.into_inner().unwrap()
    }

    async fn vlm_page(&self, src: &Path, pg: usize, rotate: i64) -> (String, String) {
        let s2 = src.to_path_buf();
        let long = self.cfg().vlm_long_side_px.max(1) as u32;
        let img = match tokio::task::spawn_blocking(move || docs::render_pdf_page_long_side(&s2, pg, long)).await {
            Ok(Ok(b)) => b,
            Ok(Err(e)) => return (String::new(), format!("render failed: {e}").chars().take(200).collect()),
            Err(e) => return (String::new(), format!("render failed: {e}").chars().take(200).collect()),
        };
        let img = if rotate != 0 { docs::prepare_image(&img, MAX_IMAGE_PX, rotate, None, 1.0, 0).map(|r| r.0).unwrap_or(img) } else { img };
        self.vlm_transcribe(&img, "image/jpeg", &format!("This is page {pg} of {}. ", name_of(src))).await
    }

    async fn detect_rotations(&self, src: &Path, pages: &[usize], sid: &str) -> BTreeMap<usize, i64> {
        let sem = Arc::new(tokio::sync::Semaphore::new(self.cfg().vlm_parallel.max(1) as usize));
        let temp = self.cfg().vlm_temperatures.first().copied().unwrap_or(0.0);
        let jobs = pages.iter().map(|&pg| {
            let sem = sem.clone();
            async move {
                let _p = sem.acquire_owned().await;
                let s2 = src.to_path_buf();
                let img = tokio::task::spawn_blocking(move || docs::render_pdf_page_long_side(&s2, pg, ROTATE_LONG_SIDE)).await.ok()?.ok()?;
                let deg = docs::upright_rotation(&self.llm, &img, "image/jpeg", temp).await;
                (deg != 0).then_some((pg, deg))
            }
        });
        let rot: BTreeMap<usize, i64> = futures_util::future::join_all(jobs).await.into_iter().flatten().collect();
        self.emit(sid, json!({"file": name_of(src), "status": "rotate", "checked": pages.len(), "turned": rot.keys().collect::<Vec<_>>()}));
        rot
    }

    /// One image -> text with the temperature ladder; what is still wrong after the last try comes back as an issue.
    pub async fn vlm_transcribe(&self, img: &[u8], mime: &str, lead: &str) -> (String, String) {
        let mut content = docs::image_content_parts(&[img.to_vec()], mime);
        content.push(json!({"type": "text", "text": format!("{lead}{}", py("ingest.VLM_PROMPT"))}));
        let msgs = vec![json!({"role": "user", "content": content})];
        let cfg = self.cfg();
        let head = Regex::new(r"^\s*##\s*Page\s*\d+\s*\n").unwrap();
        let (mut txt, mut issue) = (String::new(), String::new());
        for &temp in &cfg.vlm_temperatures {
            let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(cfg.vlm_page_max_tokens), reasoning_effort: Some("low".into()),
                                  temperature: Some(temp), ..Default::default() };
            let r = match self.llm.chat(&msgs, &o).await {
                Ok(r) => r,
                Err(e) => {
                    issue = format!("vision call failed: LLMError: {}", e.0).chars().take(200).collect();
                    continue;
                }
            };
            txt = head.replace(&r.content, "").into_owned();
            if r.finish_reason != "stop" && !r.finish_reason.is_empty() {
                issue = format!("cut off ({}) at {} tokens", r.finish_reason, cfg.vlm_page_max_tokens);
            } else if (strip(&txt).chars().count() as i64) < cfg.vlm_min_chars {
                issue = "empty".into();
            } else {
                return (txt, String::new());
            }
        }
        (txt, issue)
    }

    /// A type ingest cannot read is kept as the original file, unparsed, for the agent's tools; nothing is indexed.
    fn keep_binary(&self, src: &Path, out: &Path, display: &str, h: &str, reason: &str) -> Result<Value, String> {
        std::fs::create_dir_all(out).map_err(|e| format!("OSError: {e}"))?;
        let name = stored_name(src, display);
        std::fs::copy(src, out.join(&name)).map_err(|e| format!("OSError: {e}"))?;
        drop_stale_originals(out, display, &name);
        let size = src.metadata().map(|m| m.len()).unwrap_or(0);
        let m = json!({"file": display, "hash": h, "pages": 0, "route": [], "chars": 0, "page_labels": [], "seconds": 0.0,
                       "dir": out.display().to_string(), "figures": 0, "ingest_version": INGEST_VERSION, "source": name, "binary": true,
                       "size": size, "reason": reason});
        std::fs::write(out.join("manifest.json"), py_json_indent(&m, 1)).map_err(|e| format!("OSError: {e}"))?;
        Ok(m)
    }

    pub fn link_into_workspace(&self, m: &Value, workdir: &Path) -> Result<(), String> {
        let h = m["hash"].as_str().unwrap_or("");
        // the upload's folder now, not the absolute path stored at ingest (stale after the data folder moved)
        let here = self.root.join(h);
        let dir = if !h.is_empty() && here.join("manifest.json").is_file() { here } else { PathBuf::from(m["dir"].as_str().unwrap_or("")) };
        // Fix SA-I2 (security audit 2026-11-25): /work/docs itself could be a link the model planted, and copy_tree (or
        // remove_dir_all of an old copy) then worked wherever it pointed. Claude Code refuses a path "that passes
        // through a symlink below the repository root" (hooks, WorktreeCreate) for the same reason.
        if std::fs::symlink_metadata(workdir.join("docs")).is_ok_and(|md| md.file_type().is_symlink()) {
            return Err("OSError: /work/docs is a link; remove it so the attached files can be copied there".into());
        }
        let dst = workdir.join("docs").join(h);
        if std::fs::symlink_metadata(&dst).is_ok() {
            let old = dst.join("manifest.json");
            if old.exists() && std::fs::read(&old).ok() == std::fs::read(dir.join("manifest.json")).ok() {
                return Ok(());
            }
            // a link planted in /work is removed, never followed (Python's rmtree refused it and the chat failed)
            match std::fs::symlink_metadata(&dst) {
                Ok(md) if md.file_type().is_symlink() || md.is_file() => std::fs::remove_file(&dst).or_else(|_| std::fs::remove_dir(&dst)),
                _ => std::fs::remove_dir_all(&dst),
            }.map_err(|e| format!("OSError: {e}"))?;
        }
        copy_tree(&dir, &dst)
    }
}

/// The name an upload's original is kept under in its folder: the user's own file name (the incoming "<6 hex>_" prefix
/// dropped), unless that name is one the folder already uses for itself.
fn stored_name(src: &Path, display: &str) -> String {
    if display.is_empty() || ["manifest.json", "full.md", "pages"].contains(&display) { name_of(src) } else { display.to_string() }
}

/// Removes earlier copies of this same upload ("<6 hex>_<display>") from its folder, keeping `keep`. The folder is named
/// by the content hash, so every such copy holds the same bytes; leaving them made one attachment look like several.
fn drop_stale_originals(dir: &Path, display: &str, keep: &str) {
    if display.is_empty() || keep.is_empty() || !dir.join(keep).is_file() {
        return;
    }
    let rx = Regex::new(r"^[0-9a-f]{6}_").unwrap();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name != keep && rx.is_match(&name) && rx.replace(&name, "") == display && e.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub fn manifest_summary(m: &Value) -> String {
    let g = |k: &str| m.get(k).cloned().unwrap_or(Value::Null);
    let s_of = |v: &Value| match v { Value::String(s) => s.clone(), Value::Null => "None".into(), o => crate::llm::py_dumps(o) };
    let hash = s_of(&g("hash"));
    if !crate::llm::is_falsy(m.get("binary")) {
        return format!("File {} ({} bytes) is a binary file that was not parsed into text. The original is at /work/docs/{hash}/{}; open it with \
                        the bash tool (for example file, 7z, unzip, tar or python), installing a tool if needed and the internet is on.",
                       s_of(&g("file")), m.get("size").and_then(Value::as_i64).unwrap_or(0), s_of(&g("source")));
    }
    let route: Vec<String> = m.get("route").and_then(Value::as_array).map(|r| r.iter().map(s_of).collect()).unwrap_or_default();
    let looked = route.iter().filter(|r| *r == "vlm").count();
    let figs = m.get("figures").and_then(Value::as_i64).unwrap_or(0);
    let fig = if looked > 0 && looked == route.len() { format!("{figs} figures") } else if looked > 0 {
        format!("{figs} figures on the {looked} image-transcribed pages; figures on the other pages not checked")
    } else { "figures not checked".into() };
    let mut s = format!("Document {}: {} pages, {} chars, {fig}. Parsed text at /work/docs/{hash}/pages/NNN.md (one file per PDF page; grep it; \
                         view_pages for figures).", s_of(&g("file")), s_of(&g("pages")), s_of(&g("chars")));
    if !(looked > 0 && looked == route.len()) {
        s += " The text layer has no pictures: diagrams, circuits, graphs and seating figures are missing from NNN.md, and labels drawn inside a \
              figure come out in reading order, not in their drawn positions. When a question refers to a figure or diagram, look at its page \
              with view_pages before solving.";
    }
    let src = match m.get("source").filter(|v| !crate::llm::is_falsy(Some(v))) {
        Some(v) => s_of(v),
        None => {
            let mut fs: Vec<String> = std::fs::read_dir(m.get("dir").and_then(Value::as_str).unwrap_or("")).into_iter().flatten().flatten()
                .filter(|e| e.path().is_file()).map(|e| name_of(&e.path())).filter(|n| n != "manifest.json" && n != "full.md").collect();
            fs.sort();
            fs.into_iter().next().unwrap_or_default()
        }
    };
    if !src.is_empty() {
        s += &format!(" Original file (for view_pages): /work/docs/{hash}/{src}");
    }
    let idx = |want: &str| -> Vec<i64> { route.iter().enumerate().filter(|(_, r)| *r == want).map(|(i, _)| i as i64 + 1).collect() };
    let vlm = idx("vlm");
    if !vlm.is_empty() {
        s += &format!(" Pages {} were transcribed from images and can contain misread digits: when numbers disagree (a total or running balance \
                       does not add up), look at that page with view_pages before calling it an error in the document.", docs::ranges(&vlm));
    }
    let orig = if src.is_empty() { "<original file>".to_string() } else { format!("'/work/docs/{hash}/{src}'") };
    let img = idx("image");
    if !img.is_empty() {
        s += &format!(" Pages {} are scans with no usable text layer and were NOT transcribed: their pages/NNN.md holds only the text layer, if \
                       any. Look at them as images with view_pages(path={orig}, pages=[N]) or read(path={orig}, pages=[N]); you see each page image \
                       with its text.", docs::ranges(&img));
    } else if m.get("scan_route").and_then(Value::as_str) == Some("image") && src.to_lowercase().ends_with(".pdf") {
        s += &format!(" view_pages or read(path={orig}, pages=[N]) shows any page as an image with its text.");
    }
    if let Some(lp) = m.get("layout_pages").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        let lp: Vec<i64> = lp.iter().filter_map(Value::as_i64).collect();
        s += &format!(" Pages {} also have pages/NNN.layout.txt (pdftotext -layout: table columns stay lined up; use it for tables, bank \
                       statements and forms). NNN.md keeps reading order, which is right for two-column text.", docs::ranges(&lp));
    }
    if let Some(r) = m.get("rotation").and_then(Value::as_object).filter(|o| !o.is_empty()) {
        let mut ks: Vec<i64> = r.keys().filter_map(|k| k.parse().ok()).collect();
        ks.sort();
        s += &format!(" Pages {} were scanned sideways or upside down; they are turned upright before you see them or they are transcribed.", docs::ranges(&ks));
    }
    if let Some(w) = m.get("warnings").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        s += &format!(" Pages NOT read cleanly: {}. Look at those pages with view_pages before using or reporting anything from them.",
                      w.iter().map(|w| format!("{} ({})", s_of(&w["page"]), s_of(&w["issue"]))).collect::<Vec<_>>().join(", "));
    }
    if let Some(pc) = m.get("pdf_copy").filter(|v| !crate::llm::is_falsy(Some(v))) {
        s += &format!(" It contains {} picture(s) that the parsed text does not show: a PDF copy with them is at /work/docs/{hash}/{}; look at its \
                       pages with view_pages when the pictures, charts or diagrams matter.", m.get("pictures").and_then(Value::as_i64).unwrap_or(0), s_of(pc));
    }
    s
}

/// Render one page to PNG at a resolution (Python render_pdf_pages).
pub fn render_page_dpi(pdf: &Path, page: usize, dpi: i64) -> Result<Vec<u8>, String> {
    let td = std::env::temp_dir().join(format!("arc-dpi-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&td).map_err(|e| e.to_string())?;
    let prefix = td.join(format!("p{page}"));
    let argv = vec![docs::poppler("pdftoppm").display().to_string(), "-r".into(), dpi.to_string(), "-f".into(), page.to_string(), "-l".into(),
                    page.to_string(), "-png".into(), pdf.display().to_string(), prefix.display().to_string()];
    let r = crate::sandbox::run_program_sync(argv, None, std::time::Duration::from_secs(120));
    let mut files: Vec<PathBuf> = std::fs::read_dir(&td).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png")).collect();
    files.sort();
    let out = files.first().and_then(|f| std::fs::read(f).ok());
    let _ = std::fs::remove_dir_all(&td);
    match (r, out) {
        (Ok(x), Some(b)) if x.exit_code == 0 => Ok(b),
        (Ok(x), _) => Err(format!("CalledProcessError: pdftoppm failed: {}", strip(&x.stderr))),
        (Err(e), _) => Err(e),
    }
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("OSError: {e}"))?;
    for e in std::fs::read_dir(src).map_err(|e| format!("OSError: {e}"))?.flatten() {
        let (p, t) = (e.path(), dst.join(e.file_name()));
        if e.file_type().map(|f| f.is_dir()).unwrap_or(false) {
            copy_tree(&p, &t)?;
        } else {
            std::fs::copy(&p, &t).map_err(|x| format!("OSError: {x}"))?;
        }
    }
    Ok(())
}

pub mod formats;

#[cfg(test)]
mod tests;

/// GH2-08-11: an email (.eml) as text: the From / To / Date / Subject header, then the text/plain body (else the
/// text/html body with tags removed). base64 and quoted-printable parts are decoded; multipart is walked.
pub fn eml_text(raw: &str) -> String {
    let raw = raw.replace("\r\n", "\n");
    let (head, body) = raw.split_once("\n\n").unwrap_or((raw.as_str(), ""));
    let headers = parse_headers(head);
    let get = |k: &str| headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default();
    let mut out = String::new();
    for k in ["From", "To", "Date", "Subject"] {
        let v = get(k);
        if !v.is_empty() {
            out += &format!("{k}: {v}\n");
        }
    }
    let (plain, html) = eml_bodies(&headers, body, 0);
    let text = if !plain.trim().is_empty() { plain } else { strip_tags(&html) };
    format!("{out}\n{}", text.trim())
}

fn parse_headers(head: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for line in head.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.1 = format!("{} {}", last.1, line.trim());
            }
        } else if let Some((n, v)) = line.split_once(':') {
            out.push((n.trim().to_string(), v.trim().to_string()));
        }
    }
    out
}

fn eml_bodies(headers: &[(String, String)], body: &str, depth: u32) -> (String, String) {
    let get = |k: &str| headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default();
    let ctype = get("Content-Type").to_lowercase();
    if ctype.starts_with("multipart/") && depth < 5 {
        let full = get("Content-Type");
        let b = full.split(';').filter_map(|p| p.trim().strip_prefix("boundary=").or_else(|| p.trim().strip_prefix("BOUNDARY=")))
            .next().unwrap_or("").trim_matches('"').to_string();
        if !b.is_empty() {
            let (mut plain, mut html) = (String::new(), String::new());
            for part in body.split(&format!("--{b}")).skip(1) {
                if part.starts_with("--") {
                    break;
                }
                let part = part.trim_start_matches('\n');
                let (ph, pb) = part.split_once("\n\n").unwrap_or((part, ""));
                let (p, h) = eml_bodies(&parse_headers(ph), pb, depth + 1);
                if plain.is_empty() { plain = p; }
                if html.is_empty() { html = h; }
            }
            return (plain, html);
        }
    }
    let enc = get("Content-Transfer-Encoding").to_lowercase();
    let text = if enc.contains("base64") {
        use base64::Engine;
        let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        base64::engine::general_purpose::STANDARD.decode(compact).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    } else if enc.contains("quoted-printable") {
        decode_qp(body)
    } else {
        body.to_string()
    };
    if ctype.contains("text/html") { (String::new(), text) } else if ctype.is_empty() || ctype.contains("text/plain") { (text, String::new()) } else { (String::new(), String::new()) }
}

fn decode_qp(s: &str) -> String {
    let mut out: Vec<u8> = vec![];
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'=' {
            if i + 1 < b.len() && b[i + 1] == b'\n' {
                i += 2; // soft line break
                continue;
            }
            if i + 2 < b.len() {
                // RDT-08: parse hex pair from bytes instead of slicing &s[i+1..i+3] (avoids UTF-8 char-boundary panic)
                if let Ok(hex) = std::str::from_utf8(&b[i + 1..i + 3]) {
                    if let Ok(v) = u8::from_str_radix(hex, 16) {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn strip_tags(html: &str) -> String {
    let re = regex::Regex::new(r"(?is)<(script|style)[^>]*>.*?</(script|style)>|<[^>]+>").unwrap();
    html_escape::decode_html_entities(&re.replace_all(html, " ")).split_whitespace().collect::<Vec<_>>().join(" ")
}
