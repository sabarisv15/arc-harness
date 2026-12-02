//! R9 (2026-11-28): the document types Claude reads that ingest refused: ODT, RTF, EPUB and HTML (Claude Help Center
//! "What kinds of documents can I upload", docs/reference/anthropic-raw/inv/raw/APP/ha-8241126.txt:3-15). Text only,
//! with headings, list items and tables kept as Markdown, like extract_docx. Built on the ZIP / XML reader in
//! zipxml.rs (its entry and total unpack caps apply); no new crate.
//!  - ODT: content.xml of the OpenDocument package (OASIS ODF 1.2 part 1: text:h, text:p, text:list, table:table,
//!    text:s / text:tab / text:line-break).
//!  - RTF: control words and destinations dropped, \par / \line as line breaks, \'hh in the document's ANSI code
//!    page (\ansicpgN, default 1252), \uN with its \ucN fallback skipped (RTF 1.9.1 specification).
//!  - EPUB: META-INF/container.xml -> the OPF package -> the spine's XHTML files in reading order (EPUB 3.3
//!    "Open Container Format" and "spine"); one page per spine item.
//!  - HTML / XHTML: script, style and head removed, block elements as line breaks, headings as "#", entities decoded.

use crate::zipxml::{parse_xml, Element, Zip};
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

const TEXT: &str = "{urn:oasis:names:tc:opendocument:xmlns:text:1.0}";
const TABLE: &str = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}";
const OFFICE: &str = "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}";
/// an EPUB with more reading-order files than this keeps the first ones
pub const EPUB_MAX_ITEMS: usize = 1000;

// ---------------------------------------------------------------- ODT

fn odt_inline(e: &Element, out: &mut String) {
    if let Some(t) = &e.text {
        out.push_str(t);
    }
    for c in &e.children {
        let local = c.tag.strip_prefix(TEXT).unwrap_or("");
        match local {
            "s" => {
                let n: usize = c.get(&format!("{TEXT}c")).and_then(|v| v.parse().ok()).unwrap_or(1);
                out.push_str(&" ".repeat(n.min(200)));
            }
            "tab" => out.push('\t'),
            "line-break" => out.push('\n'),
            "note" => {} // footnote bodies would break the sentence; they are left out
            _ => odt_inline(c, out),
        }
        if let Some(t) = &c.tail {
            out.push_str(t);
        }
    }
}

fn odt_blocks(e: &Element, depth: usize, out: &mut Vec<String>) {
    for c in &e.children {
        if let Some(local) = c.tag.strip_prefix(TEXT) {
            match local {
                "h" => {
                    let lvl: usize = c.get(&format!("{TEXT}outline-level")).and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, 6);
                    let mut s = String::new();
                    odt_inline(c, &mut s);
                    if !s.trim().is_empty() {
                        out.push(format!("{} {}", "#".repeat(lvl), s.trim()));
                    }
                }
                "p" => {
                    let mut s = String::new();
                    odt_inline(c, &mut s);
                    if !s.trim().is_empty() {
                        out.push(s.trim_end().to_string());
                    }
                }
                "list" => {
                    for item in c.children.iter().filter(|i| i.tag == format!("{TEXT}list-item")) {
                        let mut inner = vec![];
                        odt_blocks(item, depth + 1, &mut inner);
                        for (k, b) in inner.into_iter().enumerate() {
                            let ind = "  ".repeat(depth);
                            out.push(if k == 0 && !b.starts_with("  ") && !b.starts_with("- ") { format!("{ind}- {b}") } else { format!("{ind}{b}") });
                        }
                    }
                }
                "section" | "index-body" | "table-of-content" => odt_blocks(c, depth, out),
                _ => {}
            }
        } else if c.tag == format!("{TABLE}table") {
            let mut rows: Vec<Vec<String>> = vec![];
            for r in c.iter_tag(&format!("{TABLE}table-row")) {
                let mut cells = vec![];
                for cell in r.children.iter().filter(|x| x.tag == format!("{TABLE}table-cell")) {
                    let mut parts = vec![];
                    odt_blocks(cell, 0, &mut parts);
                    let rep: usize = cell.get(&format!("{TABLE}number-columns-repeated")).and_then(|v| v.parse().ok()).unwrap_or(1).min(50);
                    for _ in 0..rep {
                        cells.push(parts.join(" ").replace('\n', " "));
                    }
                }
                while cells.last().is_some_and(|x: &String| x.is_empty()) {
                    cells.pop();
                }
                if !cells.is_empty() {
                    rows.push(cells);
                }
            }
            if !rows.is_empty() {
                out.push(super::md_table(&rows));
            }
        } else {
            odt_blocks(c, depth, out);
        }
    }
}

/// The text of an .odt as one page (OpenDocument has no stored page breaks to split on).
pub fn extract_odt(path: &Path) -> Result<Vec<String>, String> {
    let z = Zip::open(path)?;
    let root = parse_xml(&z.read("content.xml")?)?;
    let mut blocks = vec![];
    let body = root.find(&format!("{OFFICE}body")).and_then(|b| b.find(&format!("{OFFICE}text")));
    if let Some(b) = body {
        odt_blocks(b, 0, &mut blocks);
    }
    Ok(vec![blocks.join("\n\n")])
}

// ---------------------------------------------------------------- RTF

/// Destinations whose text is not document text (fonts, colours, styles, metadata, pictures, objects).
const RTF_SKIP: [&str; 18] = ["fonttbl", "colortbl", "stylesheet", "info", "pict", "object", "header", "footer", "headerl",
    "headerr", "footerl", "footerr", "listtable", "listoverridetable", "rsidtbl", "xmlnstbl", "themedata", "datastore"];

pub fn rtf_to_text(raw: &[u8]) -> String {
    let mut out: Vec<u8> = vec![];
    let mut text = String::new();
    let mut cp = 1252u16;
    // per group: (skip this group's text, \uc fallback count)
    let mut stack: Vec<(bool, usize)> = vec![(false, 1)];
    let mut skip_chars = 0usize; // fallback characters still to drop after a \u
    let flush = |out: &mut Vec<u8>, text: &mut String, cp: u16| {
        if !out.is_empty() {
            let enc = encoding_rs::Encoding::for_label(format!("windows-{cp}").as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252);
            text.push_str(&enc.decode_without_bom_handling(out).0);
            out.clear();
        }
    };
    let mut i = 0;
    let n = raw.len();
    while i < n {
        let c = raw[i];
        let skipping = stack.last().map(|s| s.0).unwrap_or(false);
        match c {
            b'{' => {
                let (s, uc) = *stack.last().unwrap_or(&(false, 1));
                stack.push((s, uc));
                i += 1;
                // {\* ...} = an ignorable destination
                if raw.get(i..i + 2) == Some(b"\\*") {
                    if let Some(l) = stack.last_mut() {
                        l.0 = true;
                    }
                }
            }
            b'}' => {
                if stack.len() > 1 {
                    stack.pop();
                }
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&d) = raw.get(i) else { break };
                if d.is_ascii_alphabetic() {
                    let s = i;
                    while i < n && raw[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let word = String::from_utf8_lossy(&raw[s..i]).into_owned();
                    let ns = i;
                    if i < n && (raw[i] == b'-' || raw[i].is_ascii_digit()) {
                        i += 1;
                        while i < n && raw[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let num: Option<i64> = std::str::from_utf8(&raw[ns..i]).ok().and_then(|x| x.parse().ok());
                    if i < n && raw[i] == b' ' {
                        i += 1; // the delimiter space belongs to the control word
                    }
                    if RTF_SKIP.contains(&word.as_str()) {
                        if let Some(l) = stack.last_mut() {
                            l.0 = true;
                        }
                        continue;
                    }
                    match word.as_str() {
                        "ansicpg" => cp = num.unwrap_or(1252).clamp(0, 65535) as u16,
                        "uc" => {
                            if let Some(l) = stack.last_mut() {
                                l.1 = num.unwrap_or(1).clamp(0, 10) as usize;
                            }
                        }
                        "u" if !skipping => {
                            flush(&mut out, &mut text, cp);
                            let v = num.unwrap_or(0);
                            let v = if v < 0 { v + 65536 } else { v } as u32;
                            if let Some(ch) = char::from_u32(v) {
                                text.push(ch);
                            }
                            skip_chars = stack.last().map(|s| s.1).unwrap_or(1);
                        }
                        "par" | "line" | "sect" | "page" if !skipping => {
                            flush(&mut out, &mut text, cp);
                            text.push('\n');
                        }
                        "row" if !skipping => {
                            flush(&mut out, &mut text, cp);
                            text.push('\n');
                        }
                        "tab" | "cell" if !skipping => {
                            flush(&mut out, &mut text, cp);
                            text.push('\t');
                        }
                        "emdash" if !skipping => { flush(&mut out, &mut text, cp); text.push('—'); }
                        "endash" if !skipping => { flush(&mut out, &mut text, cp); text.push('–'); }
                        "bullet" if !skipping => { flush(&mut out, &mut text, cp); text.push('•'); }
                        _ => {}
                    }
                } else if d == b'\'' {
                    let h = std::str::from_utf8(raw.get(i + 1..i + 3).unwrap_or(b"")).ok().and_then(|x| u8::from_str_radix(x, 16).ok());
                    i += 3;
                    if skip_chars > 0 {
                        skip_chars -= 1;
                    } else if let (Some(b), false) = (h, skipping) {
                        out.push(b);
                    }
                } else {
                    // \\ \{ \} are the characters; \~ a no-break space; \- \_ optional / no-break hyphens
                    i += 1;
                    if !skipping {
                        match d {
                            b'\\' | b'{' | b'}' => out.push(d),
                            b'~' => out.push(b' '),
                            b'_' => out.push(b'-'),
                            b'\n' | b'\r' => { flush(&mut out, &mut text, cp); text.push('\n'); }
                            _ => {}
                        }
                    }
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                if skip_chars > 0 {
                    skip_chars -= 1;
                } else if !skipping {
                    out.push(c);
                }
                i += 1;
            }
        }
    }
    flush(&mut out, &mut text, cp);
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut s = lines.join("\n");
    while s.contains("\n\n\n") {
        s = s.replace("\n\n\n", "\n\n");
    }
    s.trim().to_string()
}

const MAX_FORMAT_READ_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EPUB_OUTPUT_BYTES: usize = 32 * 1024 * 1024;

pub fn extract_rtf(path: &Path) -> Result<Vec<String>, String> {
    if let Ok(m) = std::fs::metadata(path) {
        if m.len() > MAX_FORMAT_READ_BYTES {
            return Err(format!("UnsupportedFormat: RTF file exceeds {} MB limit", MAX_FORMAT_READ_BYTES >> 20));
        }
    }
    let raw = std::fs::read(path).map_err(|e| format!("OSError: {e}"))?;
    if !raw.starts_with(b"{\\rtf") {
        return Err("UnsupportedFormat: not an RTF file (it does not start with {\\rtf)".into());
    }
    Ok(vec![rtf_to_text(&raw)])
}

// ---------------------------------------------------------------- HTML

fn rx(p: &'static str) -> Regex {
    Regex::new(p).unwrap()
}

/// HTML or XHTML to plain text with Markdown headings and list items.
pub fn html_to_text(html: &str) -> String {
    static R: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let rules = R.get_or_init(|| vec![
        (rx(r"(?is)<!--.*?-->"), ""),
        (rx(r"(?is)<(script|style|head|noscript|template|svg)\b[^>]*>.*?</(script|style|head|noscript|template|svg)\s*>"), ""),
        (rx(r"(?i)<h1\b[^>]*>"), "\n\n# "), (rx(r"(?i)<h2\b[^>]*>"), "\n\n## "), (rx(r"(?i)<h3\b[^>]*>"), "\n\n### "),
        (rx(r"(?i)<h[4-6]\b[^>]*>"), "\n\n#### "),
        (rx(r"(?i)<li\b[^>]*>"), "\n- "),
        (rx(r"(?i)<br\s*/?>"), "\n"),
        (rx(r"(?i)</?(p|div|section|article|header|footer|main|aside|nav|blockquote|pre|table|ul|ol|dl|dt|dd|figure|figcaption|h[1-6]|hr)\b[^>]*>"), "\n\n"),
        (rx(r"(?i)</tr\s*>"), "\n"),
        (rx(r"(?i)</t[dh]\s*>"), " | "),
        (rx(r"(?s)<[^>]*>"), ""),
    ]);
    let mut s = html.to_string();
    for (re, to) in rules {
        s = re.replace_all(&s, *to).into_owned();
    }
    let s = html_escape::decode_html_entities(&s).into_owned();
    let mut out: Vec<String> = vec![];
    for l in s.lines() {
        let t = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() {
            if out.last().is_some_and(|x| !x.is_empty()) {
                out.push(String::new());
            }
        } else {
            out.push(t);
        }
    }
    out.join("\n").trim().to_string()
}

pub fn extract_html(path: &Path) -> Result<Vec<String>, String> {
    if let Ok(m) = std::fs::metadata(path) {
        if m.len() > MAX_FORMAT_READ_BYTES {
            return Err(format!("UnsupportedFormat: HTML file exceeds {} MB limit", MAX_FORMAT_READ_BYTES >> 20));
        }
    }
    let raw = std::fs::read(path).map_err(|e| format!("OSError: {e}"))?;
    let (text, _, _) = encoding_rs::UTF_8.decode(&raw);
    Ok(vec![html_to_text(&text)])
}

// ---------------------------------------------------------------- EPUB

fn join_href(base: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or("");
    let href = percent_decode(href);
    let mut parts: Vec<&str> = base.rsplit_once('/').map(|(d, _)| d.split('/').collect()).unwrap_or_default();
    for seg in href.split('/') {
        match seg {
            "" | "." => {}
            ".." => { parts.pop(); }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn local(tag: &str) -> &str {
    tag.rsplit_once('}').map(|(_, l)| l).unwrap_or(tag)
}

/// The text of each spine item of an .epub, in reading order (empty items left out).
pub fn extract_epub(path: &Path) -> Result<Vec<String>, String> {
    let z = Zip::open(path)?;
    let container = parse_xml(&z.read("META-INF/container.xml").map_err(|_| "UnsupportedFormat: not an EPUB (META-INF/container.xml is missing)".to_string())?)?;
    let opf_path = container.iter().into_iter().find(|e| local(&e.tag) == "rootfile")
        .and_then(|e| e.get("full-path")).map(String::from).ok_or("UnsupportedFormat: the EPUB names no package file")?;
    let opf = parse_xml(&z.read(&opf_path)?)?;
    let mut items: Vec<(String, String, String)> = vec![]; // id, href, media-type
    for e in opf.iter() {
        if local(&e.tag) == "item" {
            items.push((e.get("id").unwrap_or("").into(), e.get("href").unwrap_or("").into(), e.get("media-type").unwrap_or("").into()));
        }
    }
    let mut pages = vec![];
    let mut seen_hrefs = std::collections::HashSet::new();
    let mut total_bytes: usize = 0;
    for r in opf.iter().into_iter().filter(|e| local(&e.tag) == "itemref").take(EPUB_MAX_ITEMS) {
        let Some(id) = r.get("idref") else { continue };
        let Some((_, href, mt)) = items.iter().find(|(i, _, _)| i == id) else { continue };
        if !(mt.contains("html") || href.ends_with(".xhtml") || href.ends_with(".html") || href.ends_with(".htm")) {
            continue;
        }
        let name = join_href(&opf_path, href);
        // RDT-09: deduplicate EPUB spine hrefs and cap total extracted output bytes
        if !seen_hrefs.insert(name.clone()) {
            continue;
        }
        let Ok(b) = z.read(&name) else { continue };
        let t = html_to_text(&String::from_utf8_lossy(&b));
        if !t.trim().is_empty() {
            total_bytes = total_bytes.saturating_add(t.len());
            if total_bytes > MAX_EPUB_OUTPUT_BYTES {
                break;
            }
            pages.push(t);
        }
    }
    if pages.is_empty() {
        return Err("UnsupportedFormat: the EPUB has no readable text in its reading order".into());
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skillmgr::tests::zip_of;

    fn tmp(name: &str, data: &[u8]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("arc-fmt-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join(name);
        std::fs::write(&p, data).unwrap();
        p
    }

    #[test]
    fn odt_headings_lists_tables_and_spaces() {
        let content = br#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0">
<office:body><office:text>
<text:h text:outline-level="2">Photosynthesis</text:h>
<text:p>Plants make<text:s text:c="2"/>food.<text:tab/>Light</text:p>
<text:list><text:list-item><text:p>water</text:p></text:list-item><text:list-item><text:p>CO2</text:p></text:list-item></text:list>
<table:table><table:table-row><table:table-cell><text:p>A</text:p></table:table-cell><table:table-cell><text:p>B</text:p></table:table-cell></table:table-row>
<table:table-row><table:table-cell><text:p>1</text:p></table:table-cell><table:table-cell><text:p>2</text:p></table:table-cell></table:table-row></table:table>
</office:text></office:body></office:document-content>"#;
        let p = tmp("a.odt", &zip_of(&[("mimetype", b"application/vnd.oasis.opendocument.text", 0o100644), ("content.xml", content, 0o100644)]));
        let t = extract_odt(&p).unwrap().join("");
        assert!(t.contains("## Photosynthesis"), "{t}");
        assert!(t.contains("Plants make  food.\tLight"), "{t}");
        assert!(t.contains("- water\n\n- CO2") || t.contains("- water"), "{t}");
        assert!(t.contains("| A | B |") && t.contains("| 1 | 2 |"), "{t}");
    }

    #[test]
    fn rtf_strips_control_words_and_decodes() {
        let rtf = br"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Arial;}}{\colortbl;\red0\green0\blue0;}{\*\generator x;}\f0\fs24 Hello \b world\b0 !\par caf\'e9 \u8212? and \{braces\}\par{\info{\title secret}}End}";
        let t = rtf_to_text(rtf);
        assert_eq!(t, "Hello world!\ncafé — and {braces}\nEnd", "{t:?}");
        assert!(extract_rtf(&tmp("b.rtf", rtf)).unwrap()[0].contains("café"));
        assert!(extract_rtf(&tmp("c.rtf", b"plain")).is_err());
    }

    #[test]
    fn html_and_epub_in_reading_order() {
        let t = html_to_text("<html><head><title>x</title><style>p{}</style></head><body><h1>Title</h1><p>One &amp; two</p>\
                              <ul><li>a</li><li>b</li></ul><script>alert(1)</script></body></html>");
        assert_eq!(t, "# Title\n\nOne & two\n\n- a\n- b", "{t:?}");
        let container = br#"<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#;
        let opf = br#"<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf"><manifest><item id="c2" href="text/ch2.xhtml" media-type="application/xhtml+xml"/><item id="c1" href="text/ch1.xhtml" media-type="application/xhtml+xml"/><item id="css" href="s.css" media-type="text/css"/></manifest><spine><itemref idref="c1"/><itemref idref="c2"/></spine></package>"#;
        let z = zip_of(&[("mimetype", b"application/epub+zip", 0o100644), ("META-INF/container.xml", container, 0o100644),
                         ("OEBPS/content.opf", opf, 0o100644), ("OEBPS/text/ch1.xhtml", b"<html><body><h1>One</h1><p>first</p></body></html>", 0o100644),
                         ("OEBPS/text/ch2.xhtml", b"<html><body><h1>Two</h1></body></html>", 0o100644)]);
        let pages = extract_epub(&tmp("d.epub", &z)).unwrap();
        assert_eq!(pages, vec!["# One\n\nfirst".to_string(), "# Two".to_string()]);
    }
}
