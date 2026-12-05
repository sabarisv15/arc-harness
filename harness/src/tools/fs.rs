//! File tools (port of harness/tools/fs.py): read / write / edit / grep / glob, with Claude Code's Read / Write /
//! Edit / Grep / Glob rules as the Python harness implements them.
//!
//! Changes from Python (BUGS.md):
//!  - T2 a misspelled path that was opened under its one close name keeps the "[note] ... opened ..." line when that
//!    file is binary (Python dropped it, so the error named a file that does not exist).
//!  - T3 edit refuses a `new` text with U+FFFD, as write does (Python's edit saved the replacement character).
//!  - T4 grep runs on a linear-time regex engine (RE2 family), so a nested repeat such as (a+)+ cannot stall and is
//!    no longer refused; patterns that need backtracking (look-around, back-references) use fancy-regex with its
//!    backtrack limit.

use super::{arg_i64, arg_str, arg_true, existing_path, perm, spill_root, tool_path, Tool, ToolContext, ToolFuture};
use crate::gates::scan_injection;
use crate::llm::estimate_tokens;
use crate::pystr;
use crate::sandbox::{is_within, resolve};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const BINARY: [&str; 11] = [".pdf", ".png", ".jpg", ".jpeg", ".webp", ".gif", ".xlsx", ".xls", ".docx", ".pptx", ".zip"];
pub const MEDIA: [&str; 6] = [".pdf", ".png", ".jpg", ".jpeg", ".webp", ".gif"];
pub const WHOLE_FILE_MAX_BYTES: usize = 256 * 1024;
pub const READ_MAX_LINES: i64 = 2000;
pub const GREP_MAX: i64 = 100;
pub const GLOB_MAX: usize = 100;
pub const GREP_TIMEOUT_S: f64 = 20.0;
pub const GREP_LINE_MAX: usize = 10_000;
pub const GREP_PIECE_OVERLAP: usize = 200;
pub const MULTILINE_MAX_BYTES: u64 = 5_000_000;
const UTF8_BOM: &[u8] = b"\xef\xbb\xbf";
const UTF16_LE: &[u8] = b"\xff\xfe";
const UTF16_BE: &[u8] = b"\xfe\xff";

fn suffix(p: &Path) -> String {
    p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default()
}

fn key(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn sha1_hex(data: &[u8]) -> String {
    sha1_smol::Sha1::from(data).digest().to_string()
}

fn mtime_ns(p: &Path) -> Option<i128> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as i128)
}

/// (text, encoding name or ""): UTF-8 with BOM, UTF-16 LE/BE with BOM, else UTF-8 with bad bytes replaced.
pub fn decode(data: &[u8]) -> (String, &'static str) {
    if data.starts_with(UTF8_BOM) {
        return (String::from_utf8_lossy(&data[3..]).into_owned(), "UTF-8");
    }
    if data.starts_with(UTF16_LE) || data.starts_with(UTF16_BE) {
        let le = data.starts_with(UTF16_LE);
        let body = &data[2..];
        let units: Vec<u16> = body.chunks(2).filter(|c| c.len() == 2)
            .map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        let mut s: String = char::decode_utf16(units).map(|r| r.unwrap_or('\u{fffd}')).collect();
        if body.len() % 2 == 1 {
            s.push('\u{fffd}');
        }
        return (s, if le { "UTF-16 LE" } else { "UTF-16 BE" });
    }
    (String::from_utf8_lossy(data).into_owned(), "")
}

fn bom_of(p: &Path) -> &'static [u8] {
    let Ok(d) = std::fs::read(p) else { return b"" };
    for b in [UTF8_BOM, UTF16_LE, UTF16_BE] {
        if d.starts_with(b) {
            return b;
        }
    }
    b""
}

fn encode_like(text: &str, bom: &[u8]) -> (Vec<u8>, &'static str) {
    if bom.is_empty() {
        return (text.as_bytes().to_vec(), "");
    }
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    if bom == UTF8_BOM {
        let mut v = bom.to_vec();
        v.extend_from_slice(t.as_bytes());
        return (v, "UTF-8 with byte order mark");
    }
    let le = bom == UTF16_LE;
    let mut v = bom.to_vec();
    for u in t.encode_utf16() {
        v.extend_from_slice(&if le { u.to_le_bytes() } else { u.to_be_bytes() });
    }
    (v, if le { "UTF-16 LE" } else { "UTF-16 BE" })
}

fn numbered(lines: &[&str], start: usize) -> String {
    lines.iter().enumerate().map(|(i, l)| format!("{:6}| {l}", i + start)).collect::<Vec<_>>().join("\n")
}

fn fit(lines: &[&str], cap: i64) -> usize {
    let mut acc = 0;
    let mut n = 0;
    for l in lines {
        acc += estimate_tokens(l) + 2;
        if acc > cap {
            break;
        }
        n += 1;
    }
    n
}

/// "3", "1-5", "1,3,5-7", 4, [1, 3] -> sorted unique 1-based page numbers; None when not given.
pub fn parse_pages(pages: &Value) -> Result<Option<Vec<i64>>, String> {
    let items: Vec<String> = match pages {
        Value::Null => return Ok(None),
        Value::String(s) if s.is_empty() => return Ok(None),
        Value::Array(a) if a.is_empty() => return Ok(None),
        Value::Array(a) => a.iter().map(|v| match v { Value::String(s) => s.clone(), o => o.to_string() }).collect(),
        Value::String(s) => pystr::strip(s).trim_matches(['[', ']']).split(',').map(String::from).collect(),
        other => vec![other.to_string()],
    };
    let int = |s: &str| s.trim().parse::<i64>().map_err(|_| format!("invalid literal for int() with base 10: {}", pystr::repr(s.trim())));
    let mut out = vec![];
    for it in items {
        let s = pystr::strip(&it);
        if s.is_empty() {
            continue;
        }
        if let Some((a, b)) = s.split_once('-') {
            let (lo, hi) = (int(a)?, int(b)?);
            if lo > hi {
                return Err(format!("range {s} runs backwards"));
            }
            out.extend(lo..=hi);
        } else {
            out.push(int(s)?);
        }
    }
    if out.iter().any(|x| *x < 1) {
        return Err("page numbers start at 1".into());
    }
    out.sort();
    out.dedup();
    Ok(if out.is_empty() { None } else { Some(out) })
}

/// (file word, whole) when cmd only views one file the Claude Code way (cat / nl / bat FILE; head / tail FILE;
/// sed -n 'X,Yp' FILE; grep|egrep|fgrep|rg PATTERN FILE), else None.
pub fn bash_view_target(cmd: &str) -> Option<(String, bool)> {
    if cmd.is_empty() || cmd.chars().any(|c| "|<>;&`$\n".contains(c)) {
        return None;
    }
    let words = crate::shell::shlex_tokens(cmd).ok()?; // no operators left: plain shlex.split
    let (prog, rest) = words.split_first()?;
    if prog == "sed" {
        let re = regex::Regex::new(r"^\d+(,\d+)?p$").unwrap();
        if rest.len() == 3 && rest[0] == "-n" && re.is_match(&rest[1]) {
            return Some((rest[2].clone(), false));
        }
        return None;
    }
    let args: Vec<&String> = if prog == "head" || prog == "tail" {
        rest.iter().enumerate().filter(|(i, w)| !w.starts_with('-')
            && !(*i > 0 && (rest[i - 1] == "-n" || rest[i - 1] == "-c") && !w.is_empty() && w.chars().all(|c| c.is_ascii_digit())))
            .map(|(_, w)| w).collect()
    } else {
        rest.iter().filter(|w| !w.starts_with('-')).collect()
    };
    match prog.as_str() {
        "cat" | "nl" | "bat" | "batcat" => {
            let flags = rest.iter().any(|w| w.starts_with('-'));
            if args.len() == 1 { Some((args[0].clone(), !flags)) } else { None }
        }
        "head" | "tail" => if args.len() == 1 { Some((args[0].clone(), false)) } else { None },
        "grep" | "egrep" | "fgrep" | "rg" => if args.len() == 2 { Some((args[1].clone(), false)) } else { None },
        _ => None,
    }
}

/// Record a read and the file's mtime + hash at that moment.
fn mark_read(ctx: &ToolContext, p: &Path, data: Option<&[u8]>, whole: bool) {
    let k = key(p);
    let new = match data {
        Some(d) => mtime_ns(p).map(|m| (m, sha1_hex(d))),
        None => std::fs::read(p).ok().and_then(|d| mtime_ns(p).map(|m| (m, sha1_hex(&d)))),
    };
    let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if whole {
        st.files_ranged.remove(&k);
    } else if !st.files_read.contains(&k) || st.files_ranged.contains(&k) || st.read_stamps.get(&k) != new.as_ref() {
        st.files_ranged.insert(k.clone());
    }
    st.files_read.insert(k.clone());
    st.files_partial.remove(&k);
    if let Some(n) = new {
        st.read_stamps.insert(k, n);
    }
}

/// P1 2026-11-28 (CC1-01-29 "It adds a note when a file Claude read earlier changes on disk"; CC1-05-33: the old read
/// stays as it was and a reminder notes the change, so Claude re-reads if needed; SDK-19-66). Files read in this chat
/// whose content on disk differs from the read are returned once per new content (`noted` keeps what was reported);
/// the read stamps themselves are not touched, so edit's stale-read check still applies.
pub async fn changed_since_read(ctx: &ToolContext, noted: &mut BTreeMap<String, Option<String>>) -> Vec<String> {
    let stamps = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).read_stamps.clone();
    let workdir = PathBuf::from(&ctx.sandbox.read().await.workdir);
    let shown = |p: &Path| -> String {
        match p.strip_prefix(&workdir) {
            Ok(rel) => format!("/work/{}", rel.to_string_lossy().replace('\\', "/")),
            Err(_) => p.to_string_lossy().into_owned(),
        }
    };
    let mut out = vec![];
    for (k, (m, h)) in stamps {
        let p = Path::new(&k);
        let now = match mtime_ns(p) {
            None => None,
            Some(cm) if cm == m => continue,
            Some(_) => match std::fs::read(p) {
                Ok(d) => Some(sha1_hex(&d)),
                Err(_) => continue,
            },
        };
        if now.as_deref() == Some(h.as_str()) {
            noted.remove(&k);
            continue;
        }
        if noted.get(&k) == Some(&now) {
            continue;
        }
        out.push(format!("{}{}", shown(p), if now.is_none() { " (removed)" } else { "" }));
        noted.insert(k, now);
    }
    out
}

fn mark_partial(ctx: &ToolContext, p: &Path) {
    let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let k = key(p);
    if !st.files_read.contains(&k) {
        st.files_partial.insert(k);
    }
}

fn known(ctx: &ToolContext, p: &Path, whole: bool) -> bool {
    let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let k = key(p);
    st.files_read.contains(&k) && (!whole || !st.files_ranged.contains(&k))
}

/// A bash command that only showed one file counts as reading it (whole for cat / nl / bat, partial otherwise).
pub async fn mark_bash_view(ctx: &ToolContext, cmd: &str, truncated: bool, shown_chars: Option<usize>) {
    let Some((target, mut whole)) = bash_view_target(cmd) else { return };
    let Ok(p) = tool_path(ctx, &target).await else { return };
    if !p.is_file() || std::fs::metadata(&p).is_ok_and(|m| m.len() > 16 * 1024 * 1024) {
        return;
    }
    let Ok(data) = std::fs::read(&p) else { return };
    if whole {
        if let Some(n) = shown_chars {
            if n < pystr::rstrip(&decode(&data).0).chars().count() {
                whole = false;
            }
        }
    }
    mark_read(ctx, &p, Some(&data), whole && !truncated);
}

fn spill_read_only(ctx: &ToolContext, path: &str, p: &Path) -> Option<String> {
    is_within(p, &spill_root(&ctx.settings)).then(|| format!(
        "[error] {path} is under /spill, which holds saved tool outputs and is read-only: write and edit cannot change \
         it. Save your own files under /work."))
}

fn link_refused(path: &str) -> String {
    format!("[error] {path} is a link (symlink or junction), and write/edit do not follow links: the file it points to may              be outside the chat's folder. Write to the real file's path instead, or remove the link first.")
}

fn has_windows_ads(p: &Path) -> bool {
    let s = p.to_string_lossy();
    // Allow a single drive-letter colon like `C:\...` or `C:/...`, reject any other `:` (NTFS Alternate Data Streams).
    let rest = if s.len() >= 2 && s.as_bytes()[0].is_ascii_alphabetic() && s.as_bytes()[1] == b':' {
        &s[2..]
    } else {
        &s
    };
    rest.contains(':')
}

fn git_protected(ctx: &ToolContext, p: &Path) -> Option<String> {
    if has_windows_ads(p) {
        return Some(format!("[error] {} contains a Windows Alternate Data Stream (:) which is not allowed.", p.display()));
    }
    let rp = resolve(p);
    let root = resolve(Path::new(&ctx.workdir));
    if !is_within(&rp, &root) {
        return None;
    }
    let rel: Vec<String> = rp.components().skip(root.components().count())
        .map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if rel.first().map(|f| f.trim_end_matches(['.', ' ']).eq_ignore_ascii_case(".git")).unwrap_or(false) {
        return Some(format!("[error] /work/{} is under /work/.git, a protected path: git hooks and config there would run \
                             outside the sandbox. write and edit cannot change it; leave the .git folder alone.", rel.join("/")));
    }
    None
}

pub fn notebook_text(text: &str) -> Option<String> {
    let v: Value = serde_json::from_str(text).ok()?;
    let cells = v.get("cells")?.as_array()?;
    let j = |v: Option<&Value>| -> String {
        match v {
            Some(Value::Array(a)) => a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect(),
            Some(Value::String(s)) => s.clone(),
            None | Some(Value::Null) => String::new(),
            Some(o) => crate::llm::py_dumps(o),
        }
    };
    let s = |v: Option<&Value>| -> String { match v { Some(Value::String(s)) => s.clone(), Some(o) => crate::llm::py_dumps(o), None => String::new() } };
    let mut out = vec![];
    for (i, c) in cells.iter().enumerate() {
        let i = i + 1;
        let Some(c) = c.as_object() else { continue };
        let kind = c.get("cell_type").map(|k| s(Some(k))).unwrap_or_else(|| "code".into());
        let id = c.get("id").filter(|v| !matches!(v, Value::Null) && v.as_str() != Some("")).map(|v| format!(" id={}", s(Some(v))))
            .unwrap_or_default();
        out.push(format!("<cell {i} type={kind}{id}>"));
        out.push(pystr::rstrip(&j(c.get("source"))).to_string());
        for o in c.get("outputs").and_then(|o| o.as_array()).into_iter().flatten() {
            let Some(o) = o.as_object() else { continue };
            match o.get("output_type").and_then(|t| t.as_str()) {
                Some("stream") => out.push(format!("[output {}]\n{}", o.get("name").map(|n| s(Some(n))).unwrap_or("stdout".into()),
                                                   pystr::rstrip(&j(o.get("text"))))),
                Some("error") => out.push(format!("[error output] {}: {}", o.get("ename").map(|n| s(Some(n))).unwrap_or_default(),
                                                  o.get("evalue").map(|n| s(Some(n))).unwrap_or_default())),
                _ => {
                    let d = o.get("data").and_then(|d| d.as_object()).cloned().unwrap_or_default();
                    if let Some(t) = d.get("text/plain") {
                        out.push(format!("[output]\n{}", pystr::rstrip(&j(Some(t)))));
                    }
                    if let Some(k) = d.keys().find(|k| k.starts_with("image/")) {
                        out.push(format!("[{k} output not shown; save it to a file with python and read that file]"));
                    }
                }
            }
        }
        out.push(format!("</cell {i}>"));
    }
    Some(if out.is_empty() { "(notebook with no cells)".into() } else { out.join("\n") })
}

fn image_route(ctx: &ToolContext) -> bool {
    ctx.settings.ingest.scan_route == "image"
}

fn sandbox_name(ctx: &ToolContext, p: &Path, path: &str) -> String {
    let root = resolve(Path::new(&ctx.workdir));
    let rp = resolve(p);
    if !is_within(&rp, &root) {
        return path.to_string();
    }
    let rel: Vec<String> = rp.components().skip(root.components().count()).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    format!("/work/{}", rel.join("/"))
}

/// read on a PDF / image with scan_route "image": page checks as Claude Read does, then docs::read_media.
async fn read_media_route(ctx: &ToolContext, p: &Path, path: &str, pages: &Value, region: &Value, zoom: &Value) -> Result<String, String> {
    let mx = if ctx.settings.ingest.agent_image_max_pages > 0 { ctx.settings.ingest.agent_image_max_pages } else { 20 } as usize;
    let mut pl: Option<Vec<i64>> = None;
    if suffix(p) == ".pdf" {
        pl = match parse_pages(pages) {
            Ok(v) => v,
            Err(e) => return Ok(format!("[error] bad pages {}: {e}. Use a range such as '1-5', or a list such as [1, 3].",
                                        match pages { Value::String(s) => pystr::repr(s), o => o.to_string() })),
        };
        let pp = p.to_path_buf();
        let n = tokio::task::spawn_blocking(move || super::docs::pdf_page_count(&pp)).await.unwrap_or(0) as i64;
        if pl.is_none() && n > 10 {
            return Ok(format!("[error] {path} has {n} pages. A PDF over 10 pages is read in ranges: pass pages, e.g. pages='1-5' \
                               (at most {mx} pages per call). Its page text, when ingested, is in /work/docs/<id>/pages/NNN.md \
                               (grep it to find the pages you need)."));
        }
        if let Some(l) = &pl {
            if n > 0 && *l.last().unwrap() > n {
                let missing: Vec<String> = l.iter().filter(|x| **x > n).map(|x| x.to_string()).collect();
                return Ok(format!("[error] {path} has {n} pages; pages {} do not exist.", missing.join(", ")));
            }
            if l.len() > mx {
                return Ok(format!("[error] {} pages asked; at most {mx} pages per call. Split the range into several reads.", l.len()));
            }
        }
    }
    let pages_v = pl.map(|l| json!(l)).unwrap_or(Value::Null);
    super::docs::read_media(ctx, &sandbox_name(ctx, p, path), &pages_v, region, zoom).await
}

// ------------------------------------------------------------------ read

const READ_DESC: &str = "Read a text file in the workspace (or list a folder) and get numbered lines like '    12| text'. Use it for code, notes, CSV/JSON and the page text of uploaded documents (/work/docs/<id>/pages/NNN.md). Without offset and limit it shows the whole file up to the read limit (about {cap} tokens); a longer file shows only its start with a PARTIAL view notice, and that view does not count as reading the file for edit or write. A whole file over 256 KB, or an offset/limit range over the read limit, is refused: read a smaller range or grep for the lines you need. A Jupyter notebook (.ipynb) is shown as its cells with their outputs. {media}If the name is slightly misspelled and exactly one close name exists, that file is opened with a note.";
const MEDIA_TEXT: &str = "It shows text only: for PDF or image pages use view_pages. An xlsx, docx or pptx file is shown as text (a spreadsheet as a grid with cell references, formulas and dates; offset and limit pick its rows); to change one use python in bash or the matching skill. ";
const MEDIA_IMAGE: &str = "A PDF or an image (png, jpg, gif, webp) is shown to you as page images: a PDF of up to 10 pages whole, a longer one only with pages (e.g. '1-5', at most {mx} pages per call). An xlsx, docx or pptx file is shown as text (a spreadsheet as a grid with cell references, formulas and dates; offset and limit pick its rows); to change one use python in bash or the matching skill. ";

fn read_params() -> Value {
    json!({"type": "object", "properties": {
        "path": {"type": "string", "description": "file or folder path, e.g. /work/report.md"},
        "offset": {"type": "integer", "description": "1-based first line to show (leave out to read the whole file)"},
        "limit": {"type": "integer", "description": "number of lines to show from offset (max 2000)"}},
        "required": ["path"]})
}

fn read_schema(s: &crate::config::Settings, r: Option<&crate::skills::SkillRegistry>) -> Option<(Option<String>, Option<Value>)> {
    let (d, p) = read_schema_base(s, r)?;
    if !s.fixes.budget_context_fixes {
        return Some((d, p));
    }
    let mut p = p.unwrap_or_else(read_params);
    p["properties"]["allow_large"] = json!({"type": "boolean", "description": "true: read the whole file, or a long line range, in one call past the usual limits, up to what still fits in your context. Only when you really need all of it or the user asked for the whole file; otherwise read a part with offset and limit, or grep"});
    Some((d, Some(p)))
}

fn read_schema_base(s: &crate::config::Settings, _: Option<&crate::skills::SkillRegistry>) -> Option<(Option<String>, Option<Value>)> {
    let cap = s.budget.read_tool_max_tokens;
    if s.ingest.scan_route != "image" {
        return Some((Some(READ_DESC.replace("{cap}", &cap.to_string()).replace("{media}", MEDIA_TEXT)), Some(read_params())));
    }
    let mx = if s.ingest.agent_image_max_pages > 0 { s.ingest.agent_image_max_pages } else { 20 };
    let mut p = read_params();
    p["properties"]["pages"] = json!({"type": "string", "description": format!("PDF only: pages to show, e.g. '3', '1-5' or '1,4,7' (at most {mx})")});
    p["properties"]["region"] = json!({"type": "array", "items": {"type": "number"}, "minItems": 4, "maxItems": 4, "description": "Image/PDF only: optional crop [x0, y0, x1, y1] as 0-1 fractions from top-left"});
    p["properties"]["zoom"] = json!({"type": "number", "description": "Image/PDF only: with region, enlarge crop 1-4x"});
    Some((Some(READ_DESC.replace("{cap}", &cap.to_string()).replace("{media}", &MEDIA_IMAGE.replace("{mx}", &mx.to_string()))), Some(p)))
}

fn run_read<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(read(ctx, a))
}

async fn read(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let path = arg_str(&a, "path").unwrap_or_default();
    if let Some(e) = super::path_chars_refused(&path) {
        return Ok(e); // CC1-21-43 / LOG-01-215, W006-65 / CC1-21-39
    }
    if super::reserved_device_name(Path::new(&path)) {
        return Ok(super::not_regular_refused(Path::new(&path), &path).unwrap_or_default()); // LOG-01-D101
    }
    let (p, mut note) = existing_path(ctx, &path).await?;
    let Some(p) = p else { return Ok(note) };
    if let Some(e) = super::not_regular_refused(&p, &path) {
        return Ok(note + &e); // LOG-01-D101: a FIFO or device is refused before it is opened
    }
    if p.is_dir() {
        let mut items: Vec<String> = std::fs::read_dir(&p).map_err(|e| e.to_string())?.flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        items.sort();
        items.truncate(300);
        return Ok(note + &if items.is_empty() { "(empty dir)".into() } else { items.join("\n") });
    }
    let ext = suffix(&p);
    // bug from benchmark logs (efficiency audit): Office files were refused here, which cost a probe script per task
    if let Some(r) = super::office_read::read_office(&p, &sandbox_name(ctx, &p, &path), &ext, arg_i64(&a, "offset"), arg_i64(&a, "limit")) {
        return Ok(note + &match r {
            Ok(t) => t,
            Err(e) => format!("[error] {path} could not be read as {ext} ({e}). Use python in bash (openpyxl / python-docx / zipfile) or the matching skill."),
        });
    }
    if BINARY.contains(&ext.as_str()) {
        if MEDIA.contains(&ext.as_str()) && image_route(ctx) {
            return Ok(note + &read_media_route(
                ctx,
                &p,
                &path,
                a.get("pages").unwrap_or(&Value::Null),
                a.get("region").unwrap_or(&Value::Null),
                a.get("zoom").unwrap_or(&Value::Null),
            ).await?);
        }
        let how = if MEDIA.contains(&ext.as_str()) { "view_pages(path, pages=[...])" }
                  else { "python in bash (openpyxl / python-docx / zipfile) or the matching skill" };
        // T2: the note says which file was really opened
        return Ok(format!("{note}[error] {path} is a binary {ext} file and read shows text only. Use {how}."));
    }
    let offset = arg_i64(&a, "offset");
    let limit = arg_i64(&a, "limit");
    let off_v = offset.filter(|o| *o != 0).unwrap_or(1);
    let ranged = (offset.is_some() && off_v > 1) || (limit.is_some() && limit.unwrap_or(0) > 0);
    // Claude Code tools reference, "Read tool behavior > Large files" (v2.1.296): with allow_large the whole file, or a
    // long line range, comes in one call, "sized against the room left in the session's context window instead of the
    // default limits". Notebooks, images and PDFs keep their limits. Without a known window it changes nothing.
    let large_cap = if super::arg_true(&a, "allow_large") && ctx.settings.fixes.budget_context_fixes {
        let room = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).context_room;
        room.map(|r| r - 2 * ctx.settings.budget.context_margin_tokens).filter(|r| *r > ctx.settings.budget.read_tool_max_tokens)
    } else { None };
    // RS-17: check metadata().len() BEFORE std::fs::read(&p) so multi-GB files never OOM the harness
    const MAX_READ_FILE_BYTES: u64 = 32 * 1024 * 1024;
    if let Ok(meta) = std::fs::metadata(&p) {
        if meta.len() > MAX_READ_FILE_BYTES {
            return Ok(format!("{note}[error] {path} is {} MB, exceeding the 32 MB safety cap for read. Use grep or bash to inspect a slice.",
                              meta.len() / (1024 * 1024)));
        }
        if !ranged && large_cap.is_none() && meta.len() > WHOLE_FILE_MAX_BYTES as u64 {
            let nl = std::fs::File::open(&p).ok().map(|mut f| {
                use std::io::Read;
                let mut buf = [0u8; 65536];
                let mut count = 1usize;
                while let Ok(n) = f.read(&mut buf) {
                    if n == 0 { break; }
                    count += buf[..n].iter().filter(|b| **b == b'\n').count();
                }
                count
            });
            return Ok(match nl {
                Some(nl) => format!("{note}[error] {path} is {} KB ({nl} lines), over the 256 KB limit for reading a whole file. \
                                     Read a part with offset and limit (e.g. offset=1, limit=200), or grep for the lines you need.",
                                    meta.len() / 1024),
                None => format!("{note}[error] {path} is {} KB, over the 256 KB limit for reading a whole file. \
                                 Read a part with offset and limit (e.g. offset=1, limit=200), or grep for the lines you need.",
                                meta.len() / 1024),
            });
        }
    }
    let data = match std::fs::read(&p) {
        Ok(d) => d,
        Err(e) => return Ok(format!("[error] cannot read {path}: {e}")),
    };
    if !ranged && large_cap.is_none() && data.len() > WHOLE_FILE_MAX_BYTES {
        let nl = data.iter().filter(|b| **b == b'\n').count() + 1;
        return Ok(format!("{note}[error] {path} is {} KB ({nl} lines), over the 256 KB limit for reading a whole file. \
                           Read a part with offset and limit (e.g. offset=1, limit=200), or grep for the lines you need.",
                          data.len() / 1024));
    }
    let (text, enc) = decode(&data);
    if !enc.is_empty() {
        note += &format!("[note] {path} is {enc} text (byte order mark); shown decoded.\n");
    }
    if text.is_empty() {
        mark_read(ctx, &p, Some(&data), true);
        return Ok(format!("{note}[{path} exists but its contents are empty (0 lines)]"));
    }
    let base_cap = ctx.settings.budget.read_tool_max_tokens;
    let cap = base_cap;
    if ext == ".ipynb" && !ranged {
        if let Some(nb) = notebook_text(&text) {
            let tok = estimate_tokens(&nb);
            if tok > cap {
                return Ok(format!("{note}[error] the cells of {path} come to about {tok} tokens, over the read limit. Read \
                                   part of it with offset and limit (raw JSON), or print a slice of cells with python in bash."));
            }
            mark_read(ctx, &p, Some(&data), true);
            return Ok(note + &nb);
        }
    }
    let cap = large_cap.unwrap_or(base_cap);
    if large_cap.is_some() {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).read_large_tokens = cap;
    }
    let lines = pystr::splitlines(&text);
    let total = lines.len();
    let start = off_v.max(1) as usize;
    if start > total {
        return Ok(format!("{note}[offset {start} is past the end of {path}: the file has {total} lines]"));
    }
    let (body, footer);
    if ranged {
        let max_lines = if large_cap.is_some() { i64::MAX / 2 } else { READ_MAX_LINES };
        let n = limit.filter(|l| *l != 0).unwrap_or(max_lines).clamp(1, max_lines) as usize;
        let chunk = &lines[start - 1..(start - 1 + n).min(total)];
        let b = numbered(chunk, start);
        let tok = estimate_tokens(&b);
        if tok > cap {
            let f = fit(chunk, cap);
            let how = if f > 0 { format!("about {f} lines from offset={start} fit") }
                      else { format!("line {start} alone is over it; look at part of it with grep or python in bash") };
            return Ok(format!("{note}[error] lines {start}-{} of {path} come to about {tok} tokens, over the read limit of \
                               about {cap} tokens. Read a smaller range ({how}), or grep for the lines you need.",
                              start + chunk.len() - 1));
        }
        let last = start + chunk.len() - 1;
        mark_read(ctx, &p, Some(&data), start == 1 && last >= total);
        footer = if start == 1 && last >= total { format!("\n[lines 1-{total} of {total}]") } else {
            format!("\n[lines {start}-{last} of {total} - PARTIAL view{}", if last < total {
                format!("; continue with offset={}, limit={n}]", last + 1) } else { "]".into() })
        };
        body = b;
    } else {
        let b = numbered(&lines, 1);
        if estimate_tokens(&b) <= cap {
            mark_read(ctx, &p, Some(&data), true);
            footer = format!("\n[lines 1-{total} of {total}]");
            body = b;
        } else {
            let k = fit(&lines, cap);
            if k == 0 {
                return Ok(format!("{note}[error] line 1 of {path} alone is over the read limit of about {cap} tokens; look \
                                   at part of it with grep or python in bash."));
            }
            body = numbered(&lines[..k], 1);
            mark_partial(ctx, &p);
            footer = format!("\n[lines 1-{k} of {total} - PARTIAL view: the file is over the read limit of about {cap} \
                              tokens, so this is only its start and it does not count as reading the file for edit or \
                              write. Read on with offset={}, limit={k}, or grep for specific content]", k + 1);
        }
    }
    let r = scan_injection(&body, &path, ctx.settings.gates.injection_scan_enabled);
    let body = if r.blocked { r.redacted } else { body };
    Ok(note + &body + &footer)
}

// ------------------------------------------------------------------ write

/// LOG-01c-071 / LOG2E-W25-08: Write and Edit never leave a 0-byte or truncated file. The new bytes go to a sibling
/// temp file, are flushed to disk, then renamed over the target, so a write that fails part-way leaves the original
/// whole. The target's permissions are kept. A rename the system refuses (the file held open elsewhere) falls back to
/// writing the file in place, as before.
pub fn replace_file(p: &Path, data: &[u8]) -> std::io::Result<()> {
    replace_file_with(p, data, false)
}

/// `fail_mid`: tests only, the write stops after the temp file is written, as a failing disk would.
pub fn replace_file_with(p: &Path, data: &[u8], fail_mid: bool) -> std::io::Result<()> {
    use std::io::Write;
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = p.with_file_name(format!(".{name}.arc-tmp-{}-{nonce}", std::process::id()));
    let written = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        if fail_mid {
            return Err(std::io::Error::other("simulated failure before the rename"));
        }
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp); // the original is untouched
        return Err(e);
    }
    if let Ok(m) = std::fs::metadata(p) {
        let _ = std::fs::set_permissions(&tmp, m.permissions());
    }
    if std::fs::rename(&tmp, p).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return std::fs::write(p, data);
    }
    Ok(())
}

const WRITE_DESC: &str = "Create a new file, or replace a whole file, in the workspace with the given UTF-8 text. Use it for reports, scripts and data you generate. To change part of an existing file use edit, so the rest stays intact. Replacing an existing file is refused unless you have read the whole file (or written it) in this chat (showing all of it with cat in bash counts), so you do not overwrite work you have not seen. Text containing the replacement character U+FFFD is refused. Office files (docx, xlsx, pptx, pdf) are binary: write a script that builds them and run it with bash, as the matching skill (docx, xlsx, pptx, pdf) describes.";

fn run_write<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(write(ctx, a))
}

async fn write(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let path = arg_str(&a, "path").unwrap_or_default();
    if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode {
        return Ok(super::claude::PLAN_MODE_REFUSED.into());
    }
    if let Some(e) = super::path_chars_refused(&path) {
        return Ok(e); // CC1-21-43 / LOG-01-215, W006-65 / CC1-21-39
    }
    let content = arg_str(&a, "content").unwrap_or_default();
    if content.contains('\u{fffd}') {
        return Ok(format!("[error] the content for {path} contains U+FFFD, the replacement character read shows for bytes it \
                           could not decode, so writing it would save garbled text. Rebuild the text from its source instead \
                           (for example python in bash, opening the file with its real encoding), or remove those characters."));
    }
    let p = ctx.sandbox.read().await.host_path(&path).map_err(perm)?;
    if let Some(e) = spill_read_only(ctx, &path, &p).or_else(|| git_protected(ctx, &p)) {
        return Ok(e);
    }
    if ctx.sandbox.read().await.requested_is_link(&path) {
        return Ok(link_refused(&path)); // Fix SA-L1 (Sandbox::requested_is_link)
    }
    if p.is_dir() {
        // LOG-01-223: a write to an existing directory gets a clear error
        return Ok(format!("[error] {path} is a directory; give the path of a file inside it (for example {}/name.ext).",
                          path.trim_end_matches(['/', '\\'])));
    }
    if p.is_file() && !known(ctx, &p, true) {
        let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let k = key(&p);
        if st.files_read.contains(&k) || st.files_partial.contains(&k) {
            return Ok(format!("[error] you have read only part of {path} (PARTIAL view), and write replaces the whole file. \
                               Read the whole file first, or use edit to change the part you read."));
        }
        return Ok(format!("[error] {path} already exists and you have not read it in this chat. Read it first, then write \
                           the whole new content (or use edit for a partial change)."));
    }
    if ctx.settings.fixes.patch_in_place && p.is_file() && ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).written_this_run.contains(&key(&p)) {
        return Ok(format!("[error] {path} was already written in this task, so it is not written whole again. Test it first \
                           (check_page for a page, run it with bash for a script), then fix what fails with edit, one change \
                           at a time. A full rewrite happens only when the user asks for one in a new message."));
    }
    let existed = p.exists();
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("OSError: {e}"))?;
    }
    let (data, enc) = encode_like(&content, if existed { bom_of(&p) } else { b"" });
    ctx.checkpoint_before_write(&p);
    replace_file(&p, &data).map_err(|e| format!("OSError: {e}"))?; // LOG-01c-071 / LOG2E-W25-08
    let unrun_note = {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        st.files_touched.insert(path.clone());
        st.written_this_run.insert(key(&p));
        unrun_rewrite_note(&mut st, &key(&p), &p, &path, existed, content.chars().count())
    };
    mark_read(ctx, &p, Some(&data), true);
    let msg = format!("{} {path} ({} chars{})", if existed { "replaced" } else { "created" }, content.chars().count(),
                      if enc.is_empty() { String::new() } else { format!("; kept the file's {enc} encoding") });
    let syn = syntax_note(ctx, &p, &content).await;
    Ok(msg + &security_note(ctx, &path, &content) + &syn + &unrun_note)
}

const SCRIPT_EXTS: &[&str] = &["py", "sh", "bash", "js", "mjs", "cjs", "ts", "rb", "pl", "ps1", "r", "jl", "lua", "php"];
/// Below this a rewrite is cheap and the note would be noise.
const UNRUN_REWRITE_MIN_CHARS: usize = 1500;

/// Bug from logs (office tasks, arc/qwen: 18 of 33 timed-out runs): a 10-22k-char build script written whole, then written
/// whole again two or three times before its first run (one run: four writes of build_pptx.py before running
/// it; another: four generator scripts) - each such write is ~2 minutes of generation. Claude Code's Write tool: "Prefer
/// the Edit tool for modifying existing files - it only sends the diff"; Codex: run the changed code to check it.
/// The write stands (its tokens are already spent); the result asks to run this version and patch with edit.
fn unrun_rewrite_note(st: &mut super::ToolState, k: &str, p: &Path, path: &str, existed: bool, chars: usize) -> String {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !SCRIPT_EXTS.contains(&ext.as_str()) {
        return String::new();
    }
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
    let rewrote_unrun = existed && st.unrun_scripts.contains_key(k) && chars >= UNRUN_REWRITE_MIN_CHARS;
    st.unrun_scripts.insert(k.to_string(), name);
    if !rewrote_unrun {
        return String::new();
    }
    format!("\n[note] This replaced {path}, which you had written in this task and not run since. Run this version now \
             with bash; if part of it fails, fix that part with edit. Writing the whole file again takes as long as \
             writing it the first time.")
}

// ------------------------------------------------------------------ security reminder (CC1-26-5, CC1-26-6)

/// CC1-26-5: code patterns that run code or commands from their input, or render raw HTML, and the CI workflow
/// folder; (label, test on one line).
fn risky_patterns() -> &'static Vec<(&'static str, regex::Regex)> {
    static R: std::sync::OnceLock<Vec<(&'static str, regex::Regex)>> = std::sync::OnceLock::new();
    R.get_or_init(|| [
        ("eval(", r"(?:^|[^A-Za-z0-9_.$])eval\s*\("),
        ("new Function(", r"\bnew\s+Function\s*\("),
        ("os.system(", r"\bos\.system\s*\("),
        ("child_process.exec", r#"\bchild_process\.exec|require\(\s*['"]child_process['"]\s*\)\.exec"#),
        ("pickle.load", r"\bpickle\.loads?\s*\("),
        ("yaml.load( without SafeLoader", r"\byaml\.load\s*\("),
        ("dangerouslySetInnerHTML", r"dangerouslySetInnerHTML"),
        (".innerHTML =", r"\.innerHTML\s*=(?:[^=]|$)"),
        ("document.write(", r"\bdocument\.write(?:ln)?\s*\("),
        ("shell=True", r"\bshell\s*=\s*True\b"),
    ].into_iter().map(|(l, p)| (l, regex::Regex::new(p).unwrap())).collect())
}

/// The patterns `text` uses (yaml.load counts only on a line without SafeLoader / safe_load); `.github/workflows/`
/// files count as one pattern of their own.
pub fn risky_hits(path: &str, text: &str) -> Vec<&'static str> {
    let mut hits = vec![];
    if path.replace('\\', "/").contains(".github/workflows/") {
        hits.push(".github/workflows/");
    }
    for (label, rx) in risky_patterns() {
        let found = text.lines().any(|l| rx.is_match(l) && !(label.starts_with("yaml.load") && (l.contains("SafeLoader") || l.contains("CSafeLoader"))));
        if found {
            hits.push(*label);
        }
    }
    hits
}

/// CC1-26-5 / CC1-26-6: one line after a write or edit that adds a risky pattern; each (pattern, file) warns once per
/// chat. Empty when nothing new.
fn security_note(ctx: &ToolContext, path: &str, added: &str) -> String {
    let hits = risky_hits(path, added);
    if hits.is_empty() {
        return String::new();
    }
    let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let new: Vec<&str> = hits.into_iter().filter(|h| st.security_warned.insert((h.to_string(), path.to_string()))).collect();
    if new.is_empty() {
        return String::new();
    }
    format!("\nSecurity reminder: {path} now uses {} - code like this can run commands or code taken from its input, or \
             change CI; check that no untrusted text can reach it (or use a safer form).", new.join(", "))
}

// ------------------------------------------------------------------ automatic post-write/edit syntax check

const SYNTAX_CHECK_MAX_BYTES: usize = 512 * 1024;
const SYNTAX_CHECK_TIMEOUT_MS: u64 = 2000;

/// Compact multiline compiler/parser stderr into a crisp single-paragraph diagnostic.
fn compact_syntax_err(stderr: &str) -> String {
    let kept: Vec<&str> = stderr
        .lines()
        .map(str::trim_end)
        .filter(|l| {
            let t = l.trim();
            !t.is_empty()
                && !t.starts_with("at ")
                && !t.starts_with("Node.js v")
                && !t.starts_with("(node:")
                && !t.starts_with("(Use `node --trace-warnings")
                && !t.starts_with("Traceback (most recent call last):")
        })
        .take(6)
        .collect();
    let joined = kept.join(" | ");
    if joined.chars().count() > 360 {
        format!("{}...", joined.chars().take(357).collect::<String>())
    } else {
        joined
    }
}

/// Run a fast bounded external syntax checker (`node --check` or `python3 ast.parse`) with stdin or file arg.
/// Returns `Ok(())` when valid or when the runtime binary is missing/timed out (never blocks writes).
async fn run_syntax_cmd(program: &str, args: &[&str], stdin_bytes: Option<&[u8]>) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    let prog = program.to_string();
    let owned_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let owned_stdin = stdin_bytes.map(|b| b.to_vec());

    let res = tokio::task::spawn_blocking(move || -> Result<(), String> {
        let mut cmd = Command::new(&prog);
        cmd.args(&owned_args)
            .stdin(if owned_stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let Ok(mut child) = cmd.spawn() else {
            return Ok(());
        };
        // Drain stderr on a tiny helper thread so writing stdin can never deadlock on a full pipe.
        let mut stderr_pipe = child.stderr.take();
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut p) = stderr_pipe {
                let _ = p.take(16 * 1024).read_to_end(&mut buf);
            }
            buf
        });
        if let Some(bytes) = owned_stdin {
            if let Some(mut sin) = child.stdin.take() {
                let _ = sin.write_all(&bytes);
            }
        }
        let deadline = Instant::now() + Duration::from_millis(SYNTAX_CHECK_TIMEOUT_MS);
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        let stderr_bytes = reader.join().unwrap_or_default();
        let Some(status) = status else {
            return Ok(());
        };
        if status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&stderr_bytes);
            let msg = compact_syntax_err(&stderr);
            if msg.is_empty() {
                Err(format!("{prog} syntax check failed"))
            } else {
                Err(msg)
            }
        }
    })
    .await;
    match res {
        Ok(inner) => inner,
        Err(_) => Ok(()),
    }
}

/// Extract inline `<script ...>...</script>` blocks from HTML with 1-based start line, tag attributes, and body.
fn extract_html_scripts(html: &str) -> Vec<(usize, String, String)> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"(?is)<script\b([^>]*)>(.*?)</script>").unwrap()
    });
    let mut out = Vec::new();
    for cap in re.captures_iter(html) {
        let full = cap.get(0).unwrap();
        let attrs = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        let body_m = cap.get(2).unwrap();
        let body = body_m.as_str();
        if body.trim().is_empty() {
            continue;
        }
        // Skip external scripts (`<script src="...">`).
        let attrs_lower = attrs.to_ascii_lowercase();
        if attrs_lower.contains("src=") || attrs_lower.contains("src =") {
            continue;
        }
        let start_line = html[..body_m.start()].bytes().filter(|&b| b == b'\n').count() + 1;
        let _ = full;
        out.push((start_line, attrs_lower, body.to_string()));
    }
    out
}

/// Fast universal syntax check for `.json`, `.js`/`.mjs`/`.cjs`, `.html`/`.htm`, and `.py`.
/// Returns `Some(diagnostic)` only when a real syntax error is found; `None` when valid or unsupported.
pub async fn check_file_syntax(path: &Path, text: &str) -> Option<String> {
    if text.len() > SYNTAX_CHECK_MAX_BYTES || text.trim().is_empty() {
        return None;
    }
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match ext.as_str() {
        "json" => serde_json::from_str::<Value>(text)
            .err()
            .map(|e| format!("JSON syntax error: {e}")),
        "mjs" => run_syntax_cmd("node", &["--input-type=module", "--check"], Some(text.as_bytes()))
            .await
            .err()
            .map(|e| format!("JS module syntax error: {e}")),
        "cjs" => run_syntax_cmd("node", &["--input-type=commonjs", "--check"], Some(text.as_bytes()))
            .await
            .err()
            .map(|e| format!("JS syntax error: {e}")),
        "js" => match run_syntax_cmd("node", &["--check"], Some(text.as_bytes())).await {
            Ok(()) => None,
            Err(e) => {
                // Retry as ES module when `.js` uses top-level `import`/`export` outside package `"type":"module"`.
                let el = e.to_ascii_lowercase();
                if el.contains("cannot use import statement")
                    || el.contains("unexpected token 'export'")
                    || el.contains("es module")
                {
                    run_syntax_cmd("node", &["--input-type=module", "--check"], Some(text.as_bytes()))
                        .await
                        .err()
                        .map(|e2| format!("JS module syntax error: {e2}"))
                } else {
                    Some(format!("JS syntax error: {e}"))
                }
            }
        },
        "html" | "htm" => {
            for (start_line, attrs, body) in extract_html_scripts(text) {
                let type_val = attrs
                    .split("type")
                    .nth(1)
                    .and_then(|rest| rest.trim_start().strip_prefix('='))
                    .map(|rest| {
                        let t = rest.trim_start();
                        if let Some(q) = t.strip_prefix('"') {
                            q.split('"').next().unwrap_or("")
                        } else if let Some(q) = t.strip_prefix('\'') {
                            q.split('\'').next().unwrap_or("")
                        } else {
                            t.split_whitespace().next().unwrap_or("")
                        }
                    })
                    .unwrap_or("")
                    .trim();
                match type_val {
                    "importmap" | "application/json" | "application/ld+json" => {
                        if let Err(e) = serde_json::from_str::<Value>(&body) {
                            return Some(format!("HTML <script type=\"{type_val}\"> JSON error near line {start_line}: {e}"));
                        }
                    }
                    "" | "text/javascript" | "application/javascript" | "module" => {
                        let args: &[&str] = if type_val == "module" {
                            &["--input-type=module", "--check"]
                        } else {
                            &["--check"]
                        };
                        if let Err(e) = run_syntax_cmd("node", args, Some(body.as_bytes())).await {
                            return Some(format!("HTML inline <script> JS syntax error (script starts at line {start_line}): {e}"));
                        }
                    }
                    // Skip non-JS script blocks (GLSL shaders like `x-shader/x-vertex`, templates, data blocks).
                    _ => {}
                }
            }
            None
        }
        "py" => {
            let p_str = path.to_string_lossy();
            run_syntax_cmd(
                "python3",
                &[
                    "-c",
                    "import ast,sys; ast.parse(open(sys.argv[1],'rb').read(), sys.argv[1])",
                    p_str.as_ref(),
                ],
                None,
            )
            .await
            .err()
            .map(|e| format!("Python syntax error: {e}"))
        }
        _ => None,
    }
}

/// Append a concise `[syntax check]` note after `write` / `edit` ONLY when a real syntax error is detected.
async fn syntax_note(ctx: &ToolContext, path: &Path, text: &str) -> String {
    if !(ctx.settings.fixes.claude_tools_only || ctx.settings.fixes.container_env_line) {
        return String::new();
    }
    match check_file_syntax(path, text).await {
        Some(err) => format!("\n[syntax check] {err} — fix this before running or finishing."),
        None => String::new(),
    }
}

// ------------------------------------------------------------------ edit

const EDIT_DESC: &str = "Replace an exact piece of text in an existing workspace file. `old` must match the file exactly (spaces, tabs and line breaks count) and must appear once; add a few surrounding lines to make it unique, or set replace_all=true to change every occurrence (for example a renamed variable). Read the file in this chat before editing it (a read cut short with a PARTIAL view notice does not count; reading the lines with offset and limit does, and so does showing it with cat, head, tail, sed -n or grep on that one file in bash, with no pipe), and copy `old` from that read without the line-number prefix. If the file changed since your read, the edit is made only when `old` matches exactly once. Use write instead to create a file or replace all of it.";

fn run_edit<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(edit(ctx, a))
}

fn crlf_new(new: &str) -> String {
    // re.sub(r"(?<!\r)\n", "\r\n", new)
    let mut out = String::new();
    let mut prev = '\0';
    for c in new.chars() {
        if c == '\n' && prev != '\r' {
            out.push('\r');
        }
        out.push(c);
        prev = c;
    }
    out
}

/// Strip `read`'s `    12| ` line-number prefix from every line if all non-empty lines carry it.
fn strip_read_prefixes(s: &str) -> Option<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"^[ \t]*\d+\|( |$)").unwrap());
    let lines: Vec<&str> = s.split('\n').collect();
    let mut saw_nonempty = false;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let stripped_cr = line.strip_suffix('\r').unwrap_or(line);
        if stripped_cr.trim().is_empty() {
            out.push(line);
            continue;
        }
        saw_nonempty = true;
        let m = re.find(stripped_cr)?;
        out.push(&line[m.end()..]);
    }
    saw_nonempty.then(|| out.join("\n"))
}

/// Find a unique contiguous line span in `text` whose lines match `old` after trimming trailing horizontal spaces/tabs.
/// Returns the exact `(byte_start, byte_end)` slice in `text` only when there is strictly 1 match.
fn unique_rtrim_span(text: &str, old: &str) -> Option<(usize, usize)> {
    let old_lines: Vec<&str> = old.split('\n').map(|l| l.trim_end_matches([' ', '\t', '\r'])).collect();
    if old_lines.is_empty() || old_lines.iter().all(|l| l.is_empty()) {
        return None;
    }
    let mut spans: Vec<(usize, usize, &str)> = vec![];
    let mut off = 0usize;
    for chunk in text.split_inclusive('\n') {
        let end = off + chunk.len();
        let clean = chunk.trim_end_matches(['\n', '\r', ' ', '\t']);
        spans.push((off, end, clean));
        off = end;
    }
    if off < text.len() {
        let rem = &text[off..];
        spans.push((off, text.len(), rem.trim_end_matches(['\r', ' ', '\t'])));
    }
    let k = old_lines.len();
    if spans.len() < k {
        return None;
    }
    let old_has_trailing_nl = old.ends_with('\n');
    let mut found: Option<(usize, usize)> = None;
    for i in 0..=spans.len() - k {
        if (0..k).all(|j| spans[i + j].2 == old_lines[j]) {
            let start = spans[i].0;
            let mut end = spans[i + k - 1].1;
            if !old_has_trailing_nl && text[..end].ends_with('\n') {
                end -= 1;
                if end > start && text[..end].ends_with('\r') {
                    end -= 1;
                }
            }
            if found.is_some() {
                return None; // ambiguous: never guess when more than one span matches
            }
            found = Some((start, end));
        }
    }
    found
}

/// Locate the closest matching region in `text` for a failed `old` snippet so the model can correct `old`
/// on the next turn without burning an extra `read` call.
fn closest_match_hint(text: &str, old: &str) -> Option<String> {
    let anchors: Vec<&str> = old.lines().map(str::trim).filter(|l| l.len() >= 4).collect();
    if anchors.is_empty() {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let win = old.lines().count().clamp(1, 20);
    let mut best_score = 0usize;
    let mut best_idx = 0usize;
    for i in 0..lines.len() {
        let end = (i + win).min(lines.len());
        let mut score = 0usize;
        for a in &anchors {
            if lines[i..end].iter().any(|l| l.trim() == *a || l.contains(*a)) {
                score += 1;
            }
        }
        if score > best_score {
            best_score = score;
            best_idx = i;
        }
    }
    if best_score == 0 {
        return None;
    }
    let lo = best_idx.saturating_sub(1);
    let hi = (best_idx + win.min(6) + 1).min(lines.len());
    let snip: String = (lo..hi)
        .map(|idx| format!("{:6}| {}", idx + 1, lines[idx]))
        .collect::<Vec<_>>()
        .join("\n");
    Some(format!("\nClosest region (lines {}-{}):\n{snip}", lo + 1, hi))
}

async fn edit(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let path = arg_str(&a, "path").unwrap_or_default();
    if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode {
        return Ok(super::claude::PLAN_MODE_REFUSED.into());
    }
    if let Some(e) = super::path_chars_refused(&path) {
        return Ok(e); // CC1-21-43 / LOG-01-215, W006-65 / CC1-21-39
    }
    let mut old = arg_str(&a, "old").unwrap_or_default();
    let mut new = arg_str(&a, "new").unwrap_or_default();
    let replace_all = arg_true(&a, "replace_all");
    let p = ctx.sandbox.read().await.host_path(&path).map_err(perm)?;
    if let Some(e) = spill_read_only(ctx, &path, &p).or_else(|| git_protected(ctx, &p)) {
        return Ok(e);
    }
    if ctx.sandbox.read().await.requested_is_link(&path) {
        return Ok(link_refused(&path)); // Fix SA-L1 (Sandbox::requested_is_link)
    }
    if !p.is_file() {
        return Ok(format!("[error] not found: {path}. Use write to create a new file."));
    }
    if old.is_empty() {
        return Ok("[error] old is empty, so there is no text to find. Give the exact text to replace (copy it from a read \
                   of the file); to replace the whole file use write.".into());
    }
    if !known(ctx, &p, false) {
        if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_partial.contains(&key(&p)) {
            return Ok(format!("[error] your read of {path} was cut short at the read limit (PARTIAL view), so it does not \
                               count as reading it. Read the lines you will change with offset and limit, then edit."));
        }
        return Ok(format!("[error] read {path} before editing it, so `old` matches the current text exactly."));
    }
    let raw = std::fs::read(&p).map_err(|e| format!("OSError: {e}"))?;
    let Ok(text) = String::from_utf8(raw.clone()) else {
        return Ok(format!("[error] {path} is not UTF-8 text; edit works on text files only (use python in bash for this file)."));
    };
    if old == new {
        return Ok("[error] old and new are the same; nothing to change.".into());
    }
    if new.contains('\u{fffd}') {
        // T3: as write refuses it
        return Ok(format!("[error] the new text for {path} contains U+FFFD, the replacement character read shows for bytes \
                           it could not decode, so the edit would save garbled text. Copy the text from its source instead, \
                           or remove those characters."));
    }
    let stamp = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).read_stamps.get(&key(&p)).cloned();
    let changed = stamp.as_ref().map(|s| s.1 != sha1_hex(&raw)).unwrap_or(false);
    let crlf = text.contains("\r\n");
    let old_crlf = crlf && old.contains('\n') && !old.contains('\r') && !text.contains(&old);
    if old_crlf {
        old = old.replace('\n', "\r\n");
    }
    if old_crlf || (crlf && text.matches('\n').count() == text.matches("\r\n").count()) {
        new = crlf_new(&new);
        if old == new {
            return Ok("[error] old and new are the same; nothing to change.".into());
        }
    }
    let mut n = text.matches(old.as_str()).count();
    let mut rtrim_span: Option<(usize, usize)> = None;
    if n == 0 && !replace_all {
        if let Some(stripped_old) = strip_read_prefixes(&old) {
            let candidate = if old_crlf { stripped_old.replace('\n', "\r\n") } else { stripped_old };
            if text.matches(candidate.as_str()).count() == 1 {
                old = candidate;
                if let Some(stripped_new) = strip_read_prefixes(&new) {
                    new = if old_crlf { crlf_new(&stripped_new) } else { stripped_new };
                }
                n = 1;
            }
        }
        if n == 0 {
            if let Some(span) = unique_rtrim_span(&text, &old) {
                rtrim_span = Some(span);
                n = 1;
            }
        }
    }
    if n == 0 {
        let hint = closest_match_hint(&text, &old).unwrap_or_default();
        return Ok(format!("[error] old text not found in {path}. {}{hint}", if changed {
            "The file has changed since you read it: read it again, then copy `old` from that read."
        } else {
            "Read the lines again and copy them exactly (spaces, tabs and line breaks count; leave out the '    12| ' \
             line-number prefix)."
        }));
    }
    if n > 1 && (changed || !replace_all) {
        let mut at = vec![];
        let mut i = text.find(old.as_str());
        while let Some(pos) = i {
            if at.len() >= 10 {
                break;
            }
            at.push(text[..pos].matches('\n').count() + 1);
            let next = pos + text[pos..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            i = text[next..].find(old.as_str()).map(|x| x + next);
        }
        let at = at.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ");
        if changed {
            return Ok(format!("[error] {path} has changed since you read it and old text matches {n} places (lines {at}). \
                               Read it again before editing."));
        }
        return Ok(format!("[error] old text matches {n} places in {path} (lines {at}). Add surrounding lines to make it \
                           unique, or set replace_all=true to change every one."));
    }
    let out = if let Some((s, e)) = rtrim_span {
        format!("{}{}{}", &text[..s], new, &text[e..])
    } else if replace_all {
        text.replace(old.as_str(), &new)
    } else {
        text.replacen(old.as_str(), &new, 1)
    };
    ctx.checkpoint_before_write(&p);
    replace_file(&p, out.as_bytes()).map_err(|e| format!("OSError: {e}"))?; // LOG-01c-071 / LOG2E-W25-08
    {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        st.files_touched.insert(path.clone());
        if stamp.is_some() {
            if let Some(m) = mtime_ns(&p) {
                st.read_stamps.insert(key(&p), (m, sha1_hex(out.as_bytes())));
            }
        }
    }
    let count = if replace_all { n } else { 1 };
    let mut msg = format!("edited {path} ({count} replacement{})", if replace_all && n > 1 { "s" } else { "" });
    if changed {
        msg += ". Note: the file has other changes since your last read (made outside this edit); re-read it before edits \
                that depend on the surrounding content.";
    }
    msg += &security_note(ctx, &path, &new);
    msg += &syntax_note(ctx, &p, &out).await;
    Ok(msg)
}

// ------------------------------------------------------------------ grep

pub const GREP_TYPES: [(&str, &[&str]); 24] = [
    ("c", &[".c", ".h"]), ("cpp", &[".cpp", ".cc", ".cxx", ".hpp", ".hh", ".h"]), ("css", &[".css", ".scss"]),
    ("csv", &[".csv", ".tsv"]), ("dart", &[".dart"]), ("go", &[".go"]), ("html", &[".html", ".htm"]), ("java", &[".java"]),
    ("js", &[".js", ".mjs", ".cjs", ".jsx"]), ("json", &[".json", ".jsonl"]), ("kotlin", &[".kt", ".kts"]),
    ("markdown", &[".md", ".markdown"]), ("md", &[".md", ".markdown"]), ("ps", &[".ps1", ".psm1"]), ("py", &[".py", ".pyi"]),
    ("rust", &[".rs"]), ("sh", &[".sh", ".bash"]), ("sql", &[".sql"]), ("tex", &[".tex"]), ("toml", &[".toml"]),
    ("ts", &[".ts", ".tsx", ".mts", ".cts"]), ("txt", &[".txt"]), ("xml", &[".xml"]), ("yaml", &[".yaml", ".yml"]),
];

fn grep_types() -> Vec<(&'static str, &'static [&'static str])> {
    GREP_TYPES.to_vec()
}

/// `*.{json,yaml}` -> ['*.json', '*.yaml'].
pub fn brace_expand(pattern: &str) -> Vec<String> {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"\{([^{}]*)\}").unwrap());
    let Some(m) = r.captures(pattern) else { return vec![pattern.to_string()] };
    let whole = m.get(0).unwrap();
    m[1].split(',').flat_map(|part| brace_expand(&format!("{}{part}{}", &pattern[..whole.start()], &pattern[whole.end()..])))
        .collect()
}

/// fnmatch.fnmatch (case-insensitive on Windows, where fnmatch normcases both sides).
pub fn fnmatch(name: &str, pat: &str) -> bool {
    let (name, pat) = if cfg!(windows) { (name.to_lowercase().replace('/', "\\"), pat.to_lowercase().replace('/', "\\")) }
                      else { (name.to_string(), pat.to_string()) };
    let c: Vec<char> = pat.chars().collect();
    let mut re = String::from("(?s)^");
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            '[' => {
                let mut j = i + 1;
                if j < c.len() && c[j] == '!' {
                    j += 1;
                }
                if j < c.len() && c[j] == ']' {
                    j += 1;
                }
                while j < c.len() && c[j] != ']' {
                    j += 1;
                }
                if j >= c.len() {
                    re.push_str("\\[");
                } else {
                    let mut stuff: String = c[i + 1..j].iter().collect();
                    if let Some(rest) = stuff.strip_prefix('!') {
                        stuff = format!("^{rest}");
                    }
                    let stuff = stuff.replace('\\', "\\\\");
                    re.push('[');
                    re.push_str(&stuff);
                    re.push(']');
                    i = j;
                }
            }
            ch => re.push_str(&regex::escape(&ch.to_string())),
        }
        i += 1;
    }
    re.push_str("\\z");
    regex::Regex::new(&re).map(|r| r.is_match(&name)).unwrap_or(false)
}

struct GlobMatcher {
    names: Vec<String>,
    rxs: Vec<regex::Regex>,
}

impl GlobMatcher {
    fn new(glob: &str) -> Self {
        let pats = brace_expand(if glob.is_empty() { "*" } else { glob });
        Self { rxs: pats.iter().filter(|p| p.contains('/')).map(|p| crate::skills::glob_re(p)).collect(),
               names: pats.into_iter().filter(|p| !p.contains('/')).collect() }
    }
    fn matches(&self, rel: &str, name: &str) -> bool {
        self.names.iter().any(|p| fnmatch(name, p)) || self.rxs.iter().any(|r| r.is_match(rel))
    }
}

enum Rx {
    Fast(regex::Regex),
    Back(fancy_regex::Regex),
}

impl Rx {
    fn find_at(&self, hay: &str, start: usize) -> Option<(usize, usize)> {
        match self {
            Rx::Fast(r) => r.find_at(hay, start).map(|m| (m.start(), m.end())),
            Rx::Back(r) => r.find_from_pos(hay, start).ok().flatten().map(|m| (m.start(), m.end())),
        }
    }
    fn is_match(&self, hay: &str) -> bool {
        self.find_at(hay, 0).is_some()
    }
}

fn compile(pattern: &str, ci: bool, multiline: bool) -> Result<Rx, String> {
    let flags = format!("{}{}", if ci { "i" } else { "" }, if multiline { "ms" } else { "" });
    let full = if flags.is_empty() { pattern.to_string() } else { format!("(?{flags}){pattern}") };
    match regex::Regex::new(&full) {
        Ok(r) => Ok(Rx::Fast(r)),
        Err(e1) => match fancy_regex::RegexBuilder::new(&full).backtrack_limit(1_000_000).build() {
            Ok(r) => Ok(Rx::Back(r)),
            Err(_) => Err(e1.to_string().lines().last().unwrap_or("invalid pattern").trim().to_string()),
        },
    }
}

/// rx.search on one line; a line over GREP_LINE_MAX characters is searched in overlapping pieces.
fn line_hit(rx: &Rx, line: &str) -> bool {
    let n = line.chars().count();
    if n <= GREP_LINE_MAX {
        return rx.is_match(line);
    }
    let idx: Vec<usize> = line.char_indices().map(|(i, _)| i).chain(std::iter::once(line.len())).collect();
    let mut a = 0;
    while a < n {
        let end = (a + GREP_LINE_MAX).min(n);
        if rx.find_at(&line[..idx[end]], idx[a]).is_some() {
            return true;
        }
        a += GREP_LINE_MAX - GREP_PIECE_OVERLAP;
    }
    false
}

fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// os.walk order: a folder's files (sorted), then each sub-folder (sorted, hidden ones skipped), depth first.
fn walk(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut files = vec![];
    let mut dirs = vec![];
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() {
            if !hidden(&n) {
                dirs.push((n, p));
            }
        } else if t.is_symlink() {
            if p.is_dir() {
                // os.walk lists it but does not descend into it (followlinks=False)
            } else {
                files.push((n, p));
            }
        } else {
            files.push((n, p));
        }
    }
    files.sort();
    dirs.sort();
    out.extend(files.into_iter().map(|(_, p)| p));
    for (_, d) in dirs {
        walk(&d, out);
    }
}

fn rel_posix(p: &Path, root: &Path) -> String {
    p.components().skip(root.components().count()).map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>().join("/")
}

#[derive(Default)]
struct ScanRes {
    entries: Vec<String>,
    total: usize,
    nfiles: usize,
    searched: usize,
    long_lines: usize,
    timed_out: bool,
    too_big: usize,
}

struct ScanArgs {
    root: PathBuf,
    glob: String,
    single: bool,
    base: String,
    contain: PathBuf,
    rx: Rx,
    mode: String,
    before: usize,
    after: usize,
    need: Option<usize>,
    deadline: Instant,
    exts: Option<Vec<String>>,
    multiline: bool,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

fn grep_scan(a: &ScanArgs, skipped: &mut Vec<String>) -> ScanRes {
    let mut res = ScanRes::default();
    let over = |res: &mut ScanRes| {
        if a.stop.load(std::sync::atomic::Ordering::Relaxed) || Instant::now() > a.deadline {
            res.timed_out = true;
        }
        res.timed_out
    };
    let mut files: Vec<(PathBuf, String)> = vec![];
    if a.single {
        if !is_within(&resolve(&a.root), &a.contain) {
            skipped.push(a.base.clone());
        } else {
            files.push((a.root.clone(), a.base.clone()));
        }
    } else {
        let m = GlobMatcher::new(&a.glob);
        let mut all = vec![];
        walk(&a.root, &mut all);
        for fp in all {
            let fname = fp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(exts) = &a.exts {
                if !exts.iter().any(|e| fname.to_lowercase().ends_with(e.as_str())) {
                    continue;
                }
            }
            let rel = rel_posix(&fp, &a.root);
            if m.matches(&rel, &fname) {
                if !is_within(&resolve(&fp), &a.contain) {
                    skipped.push(format!("{}/{rel}", a.base));
                    continue;
                }
                files.push((fp, format!("{}/{rel}", a.base)));
            }
        }
    }
    for (fp, shown) in files {
        if over(&mut res) {
            break;
        }
        let Ok(md) = std::fs::metadata(&fp) else { continue };
        if md.len() > 20_000_000 {
            continue;
        }
        if a.multiline && md.len() > MULTILINE_MAX_BYTES {
            res.too_big += 1;
            continue;
        }
        let Ok(data) = std::fs::read(&fp) else { continue };
        let text = decode(&data).0;
        let lines = pystr::splitlines(&text);
        let mut hits: Vec<usize> = vec![];
        if a.multiline {
            let joined = lines.join("\n");
            let mut starts = vec![0usize];
            for l in &lines[..lines.len().saturating_sub(1)] {
                starts.push(starts.last().unwrap() + l.len() + 1);
            }
            let mut seen = std::collections::BTreeSet::new();
            let mut pos = 0;
            while pos <= joined.len() {
                let Some((s, e)) = a.rx.find_at(&joined, pos) else { break };
                seen.insert(starts.partition_point(|x| *x <= s) - 1);
                if over(&mut res) {
                    break;
                }
                pos = if e > s { e } else { s + joined[s..].chars().next().map(|c| c.len_utf8()).unwrap_or(1) };
            }
            hits = seen.into_iter().collect();
        } else {
            for (i, line) in lines.iter().enumerate() {
                if i % 200 == 199 && over(&mut res) {
                    break;
                }
                if line.chars().count() > GREP_LINE_MAX {
                    res.long_lines += 1;
                    if over(&mut res) {
                        break;
                    }
                }
                if line_hit(&a.rx, line) {
                    hits.push(i);
                }
            }
        }
        if !res.timed_out {
            res.searched += 1;
        }
        if !hits.is_empty() {
            res.nfiles += 1;
            res.total += hits.len();
            let cut = |l: &str| -> String { pystr::rstrip(l).chars().take(300).collect() };
            match a.mode.as_str() {
                "files_with_matches" => res.entries.push(shown.clone()),
                "count" => res.entries.push(format!("{shown}:{}", hits.len())),
                _ if a.before == 0 && a.after == 0 => {
                    for i in &hits {
                        res.entries.push(format!("{shown}:{}:{}", i + 1, cut(lines[*i])));
                    }
                }
                _ => {
                    let hit: std::collections::BTreeSet<usize> = hits.iter().copied().collect();
                    let mut last: i64 = -2;
                    for &i in &hits {
                        let lo = i.saturating_sub(a.before);
                        let hi = (i + a.after).min(lines.len() - 1);
                        if !res.entries.is_empty() && lo as i64 > last + 1 {
                            res.entries.push("--".into());
                        }
                        let start = (lo as i64).max(last + 1) as usize;
                        for (j, line) in lines.iter().enumerate().take(hi + 1).skip(start) {
                            let sep = if hit.contains(&j) { ":" } else { "-" };
                            res.entries.push(format!("{shown}{sep}{}{sep}{}", j + 1, cut(line)));
                        }
                        last = last.max(hi as i64);
                    }
                }
            }
        }
        if res.timed_out || a.need.map(|n| res.entries.len() >= n).unwrap_or(false) {
            break;
        }
    }
    res
}

fn skip_note(skipped: &[String], what: &str) -> String {
    if skipped.is_empty() {
        return String::new();
    }
    format!("\n[skipped {} {what}{}: outside the folders a search may read (the workspace, /spill and the skill files)]",
            skipped.len(), if skipped.len() != 1 { "s" } else { "" })
}

async fn contain_root(ctx: &ToolContext, root: &Path) -> PathBuf {
    let sp = spill_root(&ctx.settings);
    let r = resolve(root);
    if is_within(&r, &sp) {
        if let Some(first) = r.components().nth(sp.components().count()) {
            return sp.join(first.as_os_str());
        }
    }
    let skills = resolve(&ctx.sandbox.read().await.skills_root());
    if is_within(&r, &skills) {
        return skills;
    }
    resolve(Path::new(&ctx.workdir))
}

const GREP_DESC: &str = "Search file contents with a regular expression (Python syntax, close to ripgrep's: escape special characters, e.g. interface\\{\\} to find interface{}) under a folder or in one file. output_mode: 'files_with_matches' (the default) lists the files that match; 'content' gives path:line:text for each matching line (-A / -B / -C add lines of context after / before / around); 'count' gives the matches per file and a total. Case-sensitive unless -i is true. A pattern matches within one line unless multiline is true, which lets it span lines (. then matches newlines too). At most head_limit entries (default 100) starting at offset (default 0); the result says when more exist and the offset to continue. Use it to find where a term, number or name appears before reading, for example in /work/docs/<id>/pages to find the page that holds a table. Narrow the search with glob (e.g. '*.md', '**/*.{csv,json}', 'docs/*/pages/*.md'), type (e.g. 'py', 'md', 'csv') or a sub-folder. Hidden folders are skipped; to search a file in one, pass its path. To find files by name use glob instead.";

fn grep_params() -> Value {
    let types: Vec<&str> = grep_types().iter().map(|(n, _)| *n).collect();
    json!({"type": "object", "properties": {
        "pattern": {"type": "string", "description": "Python regular expression"},
        "path": {"type": "string", "description": "folder (or file) to search", "default": "/work"},
        "glob": {"type": "string", "description": "file filter: a name pattern (*.md) or, with a '/', a path pattern relative to path (src/**/*.py); braces {a,b} work", "default": "*"},
        "type": {"type": "string", "description": "file type to search, e.g. py, js, ts, md, csv, json, html, txt", "enum": types},
        "multiline": {"type": "boolean", "description": "let the pattern match across lines", "default": false},
        "output_mode": {"type": "string", "enum": ["files_with_matches", "content", "count"], "default": "files_with_matches"},
        "-i": {"type": "boolean", "description": "case-insensitive search", "default": false},
        "-A": {"type": "integer", "description": "content mode: lines to show after each match"},
        "-B": {"type": "integer", "description": "content mode: lines to show before each match"},
        "-C": {"type": "integer", "description": "content mode: lines to show before and after each match"},
        "head_limit": {"type": "integer", "description": "entries to return (default 100; 0 = all)"},
        "offset": {"type": "integer", "description": "entries to skip first (default 0)"}},
        "required": ["pattern"]})
}

fn run_grep<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(grep(ctx, a))
}

async fn grep(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let pattern = arg_str(&a, "pattern").unwrap_or_default();
    let path = arg_str(&a, "path").unwrap_or_else(|| "/work".into());
    let glob = arg_str(&a, "glob").unwrap_or_else(|| "*".into());
    if let Some(e) = super::path_chars_refused(&path) {
        return Ok(e); // CC1-21-43 / LOG-01-215, W006-65 / CC1-21-39
    }
    let mut root = tool_path(ctx, &path).await.map_err(perm)?;
    if !root.exists() {
        let (found, note) = existing_path(ctx, &path).await?;
        match found {
            Some(f) => root = f,
            None => return Ok(note),
        }
    }
    let om = arg_str(&a, "output_mode").filter(|s| !s.is_empty()).unwrap_or_else(|| "files_with_matches".into());
    let m0 = pystr::strip(&om).to_lowercase();
    let mode = match m0.as_str() { "files" | "file" => "files_with_matches".to_string(), "lines" => "content".into(), o => o.to_string() };
    if !["files_with_matches", "content", "count"].contains(&mode.as_str()) {
        return Ok(format!("[error] output_mode must be one of files_with_matches, content, count, not {}.", pystr::repr(&om)));
    }
    let ci = ["-i", "i", "ignore_case", "case_insensitive"].iter().any(|k| arg_true(&a, k));
    let multiline = arg_true(&a, "multiline");
    let ftype = pystr::strip(&arg_str(&a, "type").unwrap_or_default()).to_lowercase();
    let types = grep_types();
    if !ftype.is_empty() && !types.iter().any(|(n, _)| *n == ftype) {
        let mut names: Vec<&str> = types.iter().map(|(n, _)| *n).collect();
        names.sort();
        return Ok(format!("[error] unknown type {}; use one of {}, or a glob such as '*.ext'.", pystr::repr(&ftype), names.join(", ")));
    }
    let exts = types.iter().find(|(n, _)| *n == ftype).map(|(_, e)| e.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    let rx = match compile(&pattern, ci, multiline) {
        Ok(r) => r,
        Err(e) => return Ok(format!("[error] bad regex {}: {e}. Escape special characters such as ( ) [ ] . + with a backslash.",
                                    pystr::repr(&pattern))),
    };
    let c = arg_i64(&a, "-C").or_else(|| arg_i64(&a, "context")).unwrap_or(0);
    let after = arg_i64(&a, "-A").filter(|x| *x != 0).unwrap_or(c).max(0) as usize;
    let before = arg_i64(&a, "-B").filter(|x| *x != 0).unwrap_or(c).max(0) as usize;
    let lim = arg_i64(&a, "head_limit").unwrap_or(GREP_MAX);
    let off = arg_i64(&a, "offset").unwrap_or(0).max(0) as usize;
    // SDK-32-197 (fixes.grep_totals): the whole search runs so the note can give the total before head_limit / offset
    let need = if mode == "count" || lim <= 0 || ctx.settings.fixes.grep_totals { None } else { Some(off + lim as usize + 1) };
    let single = root.is_file();
    let base = if path.starts_with('/') { path.clone() } else { format!("/work/{path}") }.trim_end_matches('/').to_string();
    let contain = contain_root(ctx, &root).await;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let args = ScanArgs { root, glob, single, base, contain, rx, mode: mode.clone(), before, after, need,
                          deadline: Instant::now() + Duration::from_secs_f64(GREP_TIMEOUT_S), exts, multiline, stop: stop.clone() };
    struct StopOnDrop(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Drop for StopOnDrop {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::Relaxed); // a cancelled call ends its scan at the next check
        }
    }
    let _guard = StopOnDrop(stop);
    let (res, skipped) = tokio::task::spawn_blocking(move || {
        let mut skipped = vec![];
        let r = grep_scan(&args, &mut skipped);
        (r, skipped)
    }).await.map_err(|e| e.to_string())?;
    let mut notes = String::new();
    if res.too_big > 0 {
        let k = res.too_big;
        notes += &format!("\n[{k} file{} over {} MB {} not searched: multiline reads a whole file at once. Search {} without multiline]",
                          if k != 1 { "s" } else { "" }, MULTILINE_MAX_BYTES / 1_000_000, if k != 1 { "were" } else { "was" },
                          if k != 1 { "them" } else { "it" });
    }
    if res.long_lines > 0 {
        let k = res.long_lines;
        notes += &format!("\n[{k} line{} over {GREP_LINE_MAX} characters {} searched in pieces of {GREP_LINE_MAX} characters, \
                           so a match that runs across two pieces can be missed there]",
                          if k != 1 { "s" } else { "" }, if k != 1 { "were" } else { "was" });
    }
    if res.timed_out {
        notes += &format!("\n[search stopped at its {} s time limit after {} file{}, so this result is PARTIAL: the rest was \
                           not searched. Narrow the path or glob, or use a simpler pattern]",
                          GREP_TIMEOUT_S, res.searched, if res.searched != 1 { "s" } else { "" });
    }
    if res.total == 0 {
        return Ok(format!("(no matches for {} in {path})", pystr::repr(&pattern)) + &skip_note(&skipped, "file") + &notes);
    }
    let entries = &res.entries;
    let page: Vec<String> = if lim > 0 { entries.iter().skip(off).take(lim as usize).cloned().collect() }
                            else { entries.iter().skip(off).cloned().collect() };
    if page.is_empty() {
        return Ok(format!("No entries at this offset (offset={off}; there are {} entries). Use a smaller offset.", entries.len()));
    }
    let mut out = page.join("\n") + &skip_note(&skipped, "file") + &notes;
    if entries.len() > off + page.len() {
        if ctx.settings.fixes.grep_totals {
            // SDK-32-197: the total before head_limit / offset and the limit and offset applied
            out += &format!("\n[entries {}-{} of {} shown (head_limit={lim}, offset={off}); more exist: continue with \
                             offset={}, or narrow the pattern, path or glob]", off + 1, off + page.len(), entries.len(),
                            off + page.len());
        } else {
            out += &format!("\n[entries {}-{} shown; more exist: continue with offset={}, or narrow the pattern, path or glob]",
                            off + 1, off + page.len(), off + page.len());
        }
    }
    if mode == "count" {
        out += &format!("\n[total: {} match{} in {} file{}]", res.total, if res.total != 1 { "es" } else { "" }, res.nfiles,
                        if res.nfiles != 1 { "s" } else { "" });
    }
    if mode == "content" && page.iter().any(|h| ["/docs/", "/downloads/", "/uploads/"].iter().any(|s| h.contains(s))) {
        let r = scan_injection(&out, &path, ctx.settings.gates.injection_scan_enabled);
        if r.blocked {
            out = r.redacted;
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ glob

const GLOB_DESC: &str = "List workspace files whose path matches a glob pattern, newest first, at most 100, with their sizes. Use it to find exact file names before you read them, e.g. '**/*.pdf' or 'docs/*/pages/00*.md'. Paths are relative to /work; braces match alternatives ('**/*.{csv,xlsx}'); hidden folders are skipped. To search inside files use grep.";

fn run_glob<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(glob_tool(ctx, a))
}

/// pathlib.Path.glob for one relative pattern: `**` = this folder and every folder below (folders only as the last
/// part), other parts matched with fnmatch per name (case-insensitive on Windows, as pathlib there).
/// CC2-24-108 (`CLAUDE_CODE_GLOB_TIMEOUT_SECONDS`, default 20 s): glob discovery stops at this deadline with a note.
pub const GLOB_TIMEOUT_S: f64 = 20.0;

/// path_glob until `deadline`; the bool is true when the walk stopped there (a PARTIAL list).
pub fn path_glob(root: &Path, pattern: &str, deadline: Instant) -> (Vec<PathBuf>, bool) {
    let parts: Vec<&str> = pattern.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    let mut out = vec![];
    let mut late = false;
    fn rec(dir: &Path, parts: &[&str], out: &mut Vec<PathBuf>, dl: Instant, late: &mut bool) {
        if *late || Instant::now() >= dl {
            *late = true;
            return;
        }
        let Some((first, rest)) = parts.split_first() else {
            out.push(dir.to_path_buf());
            return;
        };
        if *first == "**" {
            // zero folders, then each sub-folder recursively
            let mut dirs = vec![dir.to_path_buf()];
            let mut i = 0;
            while i < dirs.len() {
                if Instant::now() >= dl {
                    *late = true;
                    return;
                }
                let d = dirs[i].clone();
                if let Ok(rd) = std::fs::read_dir(&d) {
                    let mut subs: Vec<PathBuf> = rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                        .map(|e| e.path()).collect();
                    subs.sort();
                    dirs.extend(subs);
                }
                i += 1;
            }
            for d in dirs {
                if rest.is_empty() {
                    out.push(d);
                } else {
                    rec(&d, rest, out, dl, late);
                }
            }
            return;
        }
        if *first == ".." {
            return; // a parent part leaves the workspace: nothing (Python's matches were dropped as hidden)
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut ents: Vec<(String, PathBuf, bool)> = rd.flatten().map(|e| {
            let isdir = e.path().is_dir();
            (e.file_name().to_string_lossy().into_owned(), e.path(), isdir)
        }).collect();
        ents.sort();
        for (name, p, isdir) in ents {
            if fnmatch(&name, first) {
                if rest.is_empty() {
                    out.push(p);
                } else if isdir {
                    rec(&p, rest, out, dl, late);
                }
            }
        }
    }
    rec(root, &parts, &mut out, deadline, &mut late);
    (out, late)
}

async fn glob_tool(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let mut pattern = arg_str(&a, "pattern").unwrap_or_default();
    let root = PathBuf::from(&ctx.workdir);
    if pattern.contains('\0') {
        return Ok("[error] the pattern contains a null byte; remove it and try again.".into());
    }
    if let Some(r) = pattern.strip_prefix("/work/") {
        pattern = r.to_string();
    }
    let contain = resolve(&root);
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = vec![];
    let mut skipped: Vec<String> = vec![];
    let mut seen = std::collections::HashSet::new();
    let deadline = Instant::now() + Duration::from_secs_f64(GLOB_TIMEOUT_S); // CC2-24-108
    let mut timed_out = false;
    for pat in brace_expand(&pattern) {
        if pat.starts_with('/') || pat.starts_with('\\') || (pat.len() > 1 && pat.as_bytes()[1] == b':') {
            return Err("NotImplementedError: Non-relative patterns are unsupported".into());
        }
        let (hits, late) = path_glob(&root, &pat, deadline);
        timed_out |= late;
        for p in hits {
            if !seen.insert(p.clone()) {
                continue;
            }
            let rel = rel_posix(&p, &root);
            if rel.is_empty() || rel.split('/').any(hidden) {
                continue;
            }
            if !is_within(&resolve(&p), &contain) {
                skipped.push(rel);
                continue;
            }
            if let Ok(m) = std::fs::metadata(&p).and_then(|m| m.modified()) {
                found.push((m, p));
            }
        }
    }
    // CC2-24-108: like grep's time limit note
    let late_note = if timed_out {
        format!("\n[glob stopped at its {GLOB_TIMEOUT_S} s time limit, so this list is PARTIAL: the rest of the folders were \
                 not searched. Narrow the pattern (a folder instead of **)]")
    } else { String::new() };
    if found.is_empty() {
        return Ok(format!("(no files match {} under /work)", pystr::repr(&pattern)) + &skip_note(&skipped, "path") + &late_note);
    }
    found.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut out: Vec<String> = found.iter().take(GLOB_MAX).map(|(_, p)| {
        let rel = rel_posix(p, &root);
        if p.is_dir() { format!("/work/{rel}/") } else {
            format!("/work/{rel}  ({} B)", std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        }
    }).collect();
    if found.len() > GLOB_MAX {
        out.push(format!("[{GLOB_MAX} of {} shown; narrow the pattern]", found.len()));
    }
    Ok(out.join("\n") + &skip_note(&skipped, "path") + &late_note)
}

// ------------------------------------------------------------------ NotebookEdit

/// Claude Code tools reference, "NotebookEdit tool behavior": one cell at a time, by cell_id; edit_mode replace (the
/// default), insert (a new cell after the target, at the start with no cell_id; needs cell_type) or delete; a notebook
/// that is not UTF-8 is refused and nothing is written; replacing a code cell clears its execution count and outputs.
fn run_notebook_edit<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(notebook_edit(ctx, a))
}

fn nb_source(text: &str) -> Value {
    let mut lines: Vec<String> = vec![];
    let mut cur = String::new();
    for ch in text.chars() {
        cur.push(ch);
        if ch == '\n' {
            lines.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    json!(lines)
}

async fn notebook_edit(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let path = arg_str(&a, "notebook_path").or_else(|| arg_str(&a, "path")).unwrap_or_default();
    if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode {
        return Ok(super::claude::PLAN_MODE_REFUSED.into());
    }
    let p = ctx.sandbox.read().await.host_path(&path).map_err(perm)?;
    if let Some(e) = spill_read_only(ctx, &path, &p).or_else(|| git_protected(ctx, &p)) {
        return Ok(e);
    }
    if ctx.sandbox.read().await.requested_is_link(&path) {
        return Ok(link_refused(&path)); // Fix SA-L1 (Sandbox::requested_is_link)
    }
    if !p.is_file() {
        return Ok(format!("[error] not found: {path}. NotebookEdit changes an existing .ipynb file; create one with write."));
    }
    if suffix(&p) != ".ipynb" {
        return Ok(format!("[error] {path} is not a Jupyter notebook (.ipynb); use edit for other files."));
    }
    if !known(ctx, &p, false) {
        return Ok(format!("[error] read {path} before changing it, so you have its cells and their ids."));
    }
    let raw = std::fs::read(&p).map_err(|e| format!("OSError: {e}"))?;
    let Ok(text) = String::from_utf8(raw) else {
        return Ok(format!("[error] {path} is not UTF-8 text; NotebookEdit wrote nothing."));
    };
    let Ok(mut nb) = serde_json::from_str::<Value>(&text) else {
        return Ok(format!("[error] {path} is not valid notebook JSON; NotebookEdit wrote nothing."));
    };
    let mode = arg_str(&a, "edit_mode").filter(|m| !m.is_empty()).unwrap_or_else(|| "replace".into());
    if !["replace", "insert", "delete"].contains(&mode.as_str()) {
        return Ok(format!("[error] edit_mode must be replace, insert or delete, not '{mode}'."));
    }
    let cell_id = arg_str(&a, "cell_id").unwrap_or_default();
    let cell_type = arg_str(&a, "cell_type").unwrap_or_default();
    let source = arg_str(&a, "new_source").unwrap_or_default();
    let minor = nb.get("nbformat_minor").and_then(Value::as_i64).unwrap_or(0);
    let Some(cells) = nb.get_mut("cells").and_then(Value::as_array_mut) else {
        return Ok(format!("[error] {path} has no cells list; NotebookEdit wrote nothing."));
    };
    // by the cell's id; a notebook written before ids existed (nbformat < 4.5) is addressed by 0-based cell number
    let idx = if cell_id.is_empty() { None } else {
        cells.iter().position(|c| c.get("id").and_then(Value::as_str) == Some(cell_id.as_str()))
            .or_else(|| cell_id.trim_start_matches("cell-").parse::<usize>().ok().filter(|i| *i < cells.len()))
    };
    if !cell_id.is_empty() && idx.is_none() {
        let ids: Vec<String> = cells.iter().enumerate().take(40)
            .map(|(i, c)| c.get("id").and_then(Value::as_str).map(String::from).unwrap_or_else(|| i.to_string())).collect();
        return Ok(format!("[error] no cell '{cell_id}' in {path}. Cells: {}", ids.join(", ")));
    }
    let has_ids = minor >= 5 || cells.iter().any(|c| c.get("id").is_some());
    let done = match mode.as_str() {
        "delete" => {
            let Some(i) = idx else { return Ok("[error] delete needs cell_id.".into()) };
            cells.remove(i);
            format!("Deleted cell {i} of {path} ({} cells left).", cells.len())
        }
        "insert" => {
            if !["code", "markdown"].contains(&cell_type.as_str()) {
                return Ok("[error] insert needs cell_type: code or markdown.".into());
            }
            let at = idx.map(|i| i + 1).unwrap_or(0);
            let mut cell = json!({"cell_type": cell_type, "metadata": {}, "source": nb_source(&source)});
            if cell_type == "code" {
                cell["execution_count"] = Value::Null;
                cell["outputs"] = json!([]);
            }
            let new_id = sha1_hex(format!("{path}{at}{source}{}", cells.len()).as_bytes())[..8].to_string();
            if has_ids {
                cell["id"] = json!(new_id);
            }
            cells.insert(at, cell);
            format!("Inserted a {cell_type} cell at position {at} of {path}{} ({} cells).", if has_ids { format!(" (id {new_id})") } else { String::new() }, cells.len())
        }
        _ => {
            let Some(i) = idx else { return Ok("[error] replace needs cell_id (insert adds a new cell).".into()) };
            let cell = &mut cells[i];
            if !cell_type.is_empty() && ["code", "markdown"].contains(&cell_type.as_str()) {
                cell["cell_type"] = json!(cell_type);
            }
            cell["source"] = nb_source(&source);
            let mut note = String::new();
            if cell.get("cell_type").and_then(Value::as_str) == Some("code") {
                cell["execution_count"] = Value::Null;
                cell["outputs"] = json!([]);
                note = " Its saved outputs were cleared; run the cell again to get them back.".into();
            } else if let Some(o) = cell.as_object_mut() {
                o.remove("execution_count");
                o.remove("outputs");
            }
            format!("Replaced cell {i} of {path}.{note}")
        }
    };
    let mut buf = vec![];
    {
        use serde::Serialize;
        let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
        nb.serialize(&mut ser).map_err(|e| format!("ValueError: {e}"))?;
    }
    buf.push(b'\n');
    ctx.checkpoint_before_write(&p);
    std::fs::write(&p, &buf).map_err(|e| format!("OSError: {e}"))?;
    mark_read(ctx, &p, Some(&buf), true);
    ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.insert(path.clone());
    Ok(done)
}

fn claude_tools_on(s: &crate::config::Settings) -> bool { s.fixes.claude_tools_only }

pub fn notebook_tool() -> Tool {
    Tool { name: "NotebookEdit", description: "Change a Jupyter notebook (.ipynb) one cell at a time; read the notebook first to get its cells and their ids. edit_mode 'replace' (the default) overwrites the cell's source, 'insert' adds a new cell after the cell named by cell_id (at the start of the notebook when cell_id is left out) and needs cell_type, 'delete' removes the cell. Replacing a code cell clears its saved outputs. For other files use edit.".into(),
           parameters: json!({"type": "object", "properties": {
               "notebook_path": {"type": "string", "description": "path of the .ipynb file"},
               "cell_id": {"type": "string", "description": "id of the target cell (for a notebook whose cells have no ids, its 0-based number)"},
               "new_source": {"type": "string", "description": "the cell's new source text"},
               "cell_type": {"type": "string", "enum": ["code", "markdown"], "description": "needed for insert; for replace it changes the cell's type"},
               "edit_mode": {"type": "string", "enum": ["replace", "insert", "delete"], "default": "replace"}},
               "required": ["notebook_path"]}),
           run: run_notebook_edit, read_only: false, schema_fn: None, available: Some(claude_tools_on) }
}

pub fn tools() -> Vec<Tool> {
    vec![
        Tool { name: "read", description: READ_DESC.replace("{cap}", "8000").replace("{media}", MEDIA_TEXT), parameters: read_params(),
               run: run_read, read_only: true, schema_fn: Some(read_schema), available: None },
        Tool { name: "write", description: WRITE_DESC.into(), parameters: json!({"type": "object", "properties": {
                   "path": {"type": "string", "description": "file path under /work"},
                   "content": {"type": "string", "description": "the complete new file text"}}, "required": ["path", "content"]}),
               run: run_write, read_only: false, schema_fn: None, available: None },
        Tool { name: "edit", description: EDIT_DESC.into(), parameters: json!({"type": "object", "properties": {
                   "path": {"type": "string", "description": "file path under /work"},
                   "old": {"type": "string", "description": "exact current text to replace"},
                   "new": {"type": "string", "description": "replacement text"},
                   "replace_all": {"type": "boolean", "description": "replace every occurrence", "default": false}},
                   "required": ["path", "old", "new"]}),
               run: run_edit, read_only: false, schema_fn: None, available: None },
        Tool { name: "grep", description: GREP_DESC.into(), parameters: grep_params(), run: run_grep, read_only: true,
               schema_fn: None, available: None },
        Tool { name: "glob", description: GLOB_DESC.into(), parameters: json!({"type": "object", "properties": {
                   "pattern": {"type": "string", "description": "e.g. **/*.pdf"}}, "required": ["pattern"]}),
               run: run_glob, read_only: true, schema_fn: None, available: None },
    ]
}

#[cfg(test)]
mod tests_syntax_check {
    use super::*;

    #[tokio::test]
    async fn syntax_check_catches_invalid_json_js_html_and_ignores_valid_or_shaders() {
        // JSON
        assert!(check_file_syntax(Path::new("cfg.json"), r#"{"a": 1}"#).await.is_none());
        let j_err = check_file_syntax(Path::new("cfg.json"), r#"{"a": }"#).await;
        assert!(j_err.as_deref().unwrap_or("").contains("JSON syntax error"), "{j_err:?}");

        // HTML with valid module script, valid importmap, and GLSL shader script (must NOT false-positive)
        let good_html = r#"<!doctype html>
<html><body>
<script type="importmap">{"imports":{"three":"./three.js"}}</script>
<script type="x-shader/x-vertex">void main() { gl_Position = vec4(0.0); }</script>
<script type="module">import * as T from 'three'; const x = 1 + 2; console.log(T, x);</script>
</body></html>"#;
        assert!(check_file_syntax(Path::new("scene.html"), good_html).await.is_none());

        // HTML with broken importmap JSON
        let bad_map = r#"<script type="importmap">{"imports": {bad}}</script>"#;
        let map_err = check_file_syntax(Path::new("scene.html"), bad_map).await;
        assert!(map_err.as_deref().unwrap_or("").contains("JSON error"), "{map_err:?}");

        // HTML with broken inline module JS
        let bad_js = "<html>\n<script type=\"module\">\nconst a = ;\n</script></html>";
        let js_err = check_file_syntax(Path::new("scene.html"), bad_js).await;
        assert!(js_err.as_deref().unwrap_or("").contains("JS syntax error"), "{js_err:?}");

        // Plain JS (including ES module syntax in .js)
        assert!(check_file_syntax(Path::new("app.js"), "import { a } from './b.js'; export const c = a + 1;\n").await.is_none());
        let plain_err = check_file_syntax(Path::new("app.js"), "function broken( { return 1; }\n").await;
        assert!(plain_err.as_deref().unwrap_or("").contains("JS syntax error"), "{plain_err:?}");

        // Python
        let td = std::env::temp_dir().join(format!("arcnave_syn_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&td);
        let py_good = td.join("ok.py");
        std::fs::write(&py_good, "def f(x):\n    return x + 1\n").unwrap();
        assert!(check_file_syntax(&py_good, "def f(x):\n    return x + 1\n").await.is_none());
        let py_bad = td.join("bad.py");
        std::fs::write(&py_bad, "def f(:\n    pass\n").unwrap();
        let py_err = check_file_syntax(&py_bad, "def f(:\n    pass\n").await;
        assert!(py_err.as_deref().unwrap_or("").contains("Python syntax error"), "{py_err:?}");
        let _ = std::fs::remove_dir_all(&td);
    }
}
