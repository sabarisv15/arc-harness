//! `read` on Office files: a compact text view instead of "[error] binary file, use python".
//!
//! Bug from benchmark logs (efficiency audit, 2026-12-04): read refused .xlsx/.docx/.pptx, so every spreadsheet or
//! Word question started with a probe script in bash (open the file, print sheets/headers/paragraphs) before the real
//! work. Practice adapted: Microsoft MarkItDown (github.com/microsoft/markitdown), the standard tool for giving
//! Office files to an LLM, turns each sheet into a Markdown table and a .docx into Markdown. Here a sheet also keeps
//! its cell references (column letters and row numbers), formulas and dates, so the model can name cells and write
//! correct openpyxl/pandas code; a .docx/.pptx reuses the ingest extractors that uploads already go through.

use crate::zipxml::{parse_xml, Element, Zip};
use std::collections::BTreeMap;
use std::path::Path;

const SS: &str = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}";
const REL: &str = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}";
/// Rows shown per sheet when the call gives no limit.
pub const XLSX_DEFAULT_ROWS: usize = 200;
/// Characters of one cell shown in the grid.
const CELL_MAX_CHARS: usize = 120;

/// "A" -> 1, "AB" -> 28 (0 for no letters).
pub fn col_number(letters: &str) -> usize {
    letters.chars().take_while(|c| c.is_ascii_alphabetic()).take(3)
        .fold(0usize, |n, c| n * 26 + (c.to_ascii_uppercase() as usize - 64))
}

/// 1 -> "A", 28 -> "AB".
pub fn col_letters(mut n: usize) -> String {
    let mut out = vec![];
    while n > 0 {
        let r = (n - 1) % 26;
        out.push((b'A' + r as u8) as char);
        n = (n - 1) / 26;
    }
    out.iter().rev().collect()
}

/// Number formats that are dates/times: the built-in ids (ECMA-376 Part 1, 18.8.30) or a custom code with date or
/// time letters outside quotes, brackets and escapes.
fn is_date_format(id: u32, code: Option<&str>) -> bool {
    if matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58) {
        return true;
    }
    let Some(code) = code else { return false };
    let (mut quoted, mut bracket, mut esc) = (false, false, false);
    for c in code.chars() {
        if esc {
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '"' => quoted = !quoted,
            '[' if !quoted => bracket = true,
            ']' if !quoted => bracket = false,
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' if !quoted && !bracket => return true,
            _ => {}
        }
    }
    false
}

/// Excel serial (1900 date system) -> "YYYY-MM-DD" or "YYYY-MM-DD HH:MM[:SS]".
pub fn excel_serial_to_iso(serial: f64) -> Option<String> {
    if !serial.is_finite() || !(0.0..3_000_000.0).contains(&serial) {
        return None;
    }
    let days = serial.floor() as i64;
    let secs = ((serial - serial.floor()) * 86_400.0).round() as i64;
    let (days, secs) = if secs >= 86_400 { (days + 1, 0) } else { (days, secs) };
    // day 0 of the 1900 system, counting Excel's phantom 1900-02-29, is 1899-12-30 for every serial after 60
    let z = days - 25_569 + 719_468; // days since 1970-01-01, shifted to 0000-03-01 (H. Hinnant, civil_from_days)
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    let date = format!("{y:04}-{m:02}-{d:02}");
    Some(if secs == 0 {
        date
    } else if secs % 60 == 0 {
        format!("{date} {:02}:{:02}", secs / 3600, secs / 60 % 60)
    } else {
        format!("{date} {:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    })
}

fn sheets(z: &Zip) -> Vec<(String, String)> {
    let names = z.namelist();
    let mut out = vec![];
    if let (Ok(wb), Ok(rels)) = (z.read("xl/workbook.xml").and_then(|b| parse_xml(&b)),
                                 z.read("xl/_rels/workbook.xml.rels").and_then(|b| parse_xml(&b))) {
        let map: BTreeMap<String, String> = rels.children.iter()
            .filter_map(|r| Some((r.get("Id")?.to_string(), r.get("Target")?.to_string()))).collect();
        for sh in wb.iter_tag(&format!("{SS}sheet")) {
            let target = sh.get(&format!("{REL}id")).and_then(|i| map.get(i)).cloned().unwrap_or_default();
            let part = match target.strip_prefix('/') { Some(t) => t.to_string(), None => format!("xl/{target}") };
            if names.contains(&part) {
                out.push((sh.get("name").filter(|n| !n.is_empty()).unwrap_or(&part).to_string(), part));
            }
        }
    }
    if out.is_empty() {
        let mut parts: Vec<String> = names.into_iter()
            .filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml")).collect();
        parts.sort();
        out = parts.into_iter().map(|n| (n.trim_start_matches("xl/worksheets/").trim_end_matches(".xml").to_string(), n)).collect();
    }
    out
}

/// Cell style index -> is a date format.
fn date_styles(z: &Zip) -> Vec<bool> {
    let Ok(root) = z.read("xl/styles.xml").and_then(|b| parse_xml(&b)) else { return vec![] };
    let mut custom: BTreeMap<u32, String> = BTreeMap::new();
    if let Some(nf) = root.find(&format!("{SS}numFmts")) {
        for f in nf.findall(&format!("{SS}numFmt")) {
            if let (Some(id), Some(code)) = (f.get("numFmtId").and_then(|i| i.parse().ok()), f.get("formatCode")) {
                custom.insert(id, code.to_string());
            }
        }
    }
    root.find(&format!("{SS}cellXfs")).map(|x| x.findall(&format!("{SS}xf")).iter().map(|xf| {
        let id: u32 = xf.get("numFmtId").and_then(|i| i.parse().ok()).unwrap_or(0);
        is_date_format(id, custom.get(&id).map(String::as_str))
    }).collect()).unwrap_or_default()
}

fn shared_strings(z: &Zip) -> Vec<String> {
    let Ok(root) = z.read("xl/sharedStrings.xml").and_then(|b| parse_xml(&b)) else { return vec![] };
    root.findall(&format!("{SS}si")).iter().map(|si| {
        // a run's text (r/t) or the plain t; phonetic hints (rPh) are not part of the value
        let mut s = String::new();
        for c in &si.children {
            if c.tag == format!("{SS}t") {
                s += c.text.as_deref().unwrap_or("");
            } else if c.tag == format!("{SS}r") {
                for t in c.findall(&format!("{SS}t")) {
                    s += t.text.as_deref().unwrap_or("");
                }
            }
        }
        s
    }).collect()
}

fn clean(v: &str) -> String {
    let one_line: String = v.split(['\r', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let t = one_line.replace('|', "\\|");
    if t.chars().count() > CELL_MAX_CHARS {
        t.chars().take(CELL_MAX_CHARS).collect::<String>() + "…"
    } else {
        t
    }
}

fn cell_value(c: &Element, shared: &[String], dates: &[bool]) -> String {
    let t = c.get("t").unwrap_or("n");
    let v = c.find(&format!("{SS}v")).and_then(|v| v.text.clone());
    let value = match (t, v) {
        ("inlineStr", _) => c.iter_tag(&format!("{SS}t")).iter().map(|x| x.text.clone().unwrap_or_default()).collect(),
        ("s", Some(v)) => v.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or(v),
        ("b", Some(v)) => if v.trim() == "1" { "TRUE".into() } else { "FALSE".into() },
        ("n", Some(v)) => {
            let style = c.get("s").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            match (dates.get(style).copied().unwrap_or(false), v.trim().parse::<f64>()) {
                (true, Ok(x)) => excel_serial_to_iso(x).unwrap_or(v),
                _ => v,
            }
        }
        (_, Some(v)) => v, // str (formula text result), e (error such as #DIV/0!), d (ISO date)
        (_, None) => String::new(),
    };
    match c.find(&format!("{SS}f")).and_then(|f| f.text.clone()).filter(|f| !f.trim().is_empty()) {
        Some(f) if value.is_empty() => format!("={}", f.trim()),
        Some(f) => format!("={} → {value}", f.trim()),
        None => value,
    }
}

/// The workbook as one grid per sheet: a "row | A | B ..." header of column letters, then each non-empty row with its
/// row number. Rows `first_row ..` (1-based sheet rows), at most `max_rows` per sheet; row 1 is repeated as a header
/// when the window starts below it.
pub fn xlsx_grid(path: &Path, label: &str, first_row: usize, max_rows: usize) -> Result<String, String> {
    let z = Zip::open(path)?;
    let shared = shared_strings(&z);
    let dates = date_styles(&z);
    let list = sheets(&z);
    let mut out = vec![format!("[{label}: Excel workbook, {} sheet{}. Cells are shown as text with their column letters and \
                                row numbers; a formula shows as =FORMULA → cached value (just =FORMULA when the file holds no \
                                computed value); dates as YYYY-MM-DD. For sums, filters or charts over many rows use python \
                                (openpyxl/pandas) in bash.]",
                               list.len(), if list.len() == 1 { "" } else { "s" })];
    for (name, part) in list {
        let root = parse_xml(&z.read(&part)?)?;
        let mut rows: Vec<(usize, BTreeMap<usize, String>)> = vec![];
        let mut max_col = 0usize;
        for (i, row) in root.iter_tag(&format!("{SS}row")).into_iter().enumerate() {
            let rn = row.get("r").and_then(|r| r.parse::<usize>().ok()).unwrap_or(i + 1);
            let mut cells = BTreeMap::new();
            for (j, c) in row.findall(&format!("{SS}c")).into_iter().enumerate() {
                let col = c.get("r").map(col_number).filter(|n| *n > 0).unwrap_or(j + 1).min(16_384);
                let v = clean(&cell_value(c, &shared, &dates));
                if !v.is_empty() {
                    max_col = max_col.max(col);
                    cells.insert(col, v);
                }
            }
            if !cells.is_empty() {
                rows.push((rn, cells));
            }
        }
        let last_row = rows.last().map(|r| r.0).unwrap_or(0);
        let dims = if rows.is_empty() { "empty".to_string() } else {
            format!("A1:{}{last_row}, {} non-empty rows", col_letters(max_col), rows.len())
        };
        out.push(format!("\n## Sheet \"{name}\" ({dims})"));
        if rows.is_empty() {
            continue;
        }
        let max_col = max_col.min(200);
        let line = |rn: usize, cells: &BTreeMap<usize, String>| -> String {
            let mut parts = vec![rn.to_string()];
            parts.extend((1..=max_col).map(|c| cells.get(&c).cloned().unwrap_or_default()));
            parts.join(" | ")
        };
        let mut grid = vec![format!("row | {}", (1..=max_col).map(col_letters).collect::<Vec<_>>().join(" | "))];
        let window: Vec<&(usize, BTreeMap<usize, String>)> = rows.iter().filter(|r| r.0 >= first_row).take(max_rows).collect();
        if first_row > 1 {
            if let Some(h) = rows.first().filter(|h| h.0 < first_row) {
                grid.push(line(h.0, &h.1));
            }
        }
        grid.extend(window.iter().map(|r| line(r.0, &r.1)));
        out.push(grid.join("\n"));
        let shown_last = window.last().map(|r| r.0).unwrap_or(0);
        let after = rows.iter().filter(|r| r.0 > shown_last).count();
        if window.is_empty() {
            out.push(format!("[no non-empty rows from row {first_row}; the sheet ends at row {last_row}]"));
        } else if after > 0 {
            out.push(format!("[rows {}-{shown_last} shown; {after} more non-empty rows up to row {last_row}: \
                              read(path, offset={}, limit={max_rows}) shows the next rows, or use python for the whole sheet]",
                             window[0].0, shown_last + 1));
        }
    }
    Ok(out.join("\n"))
}

/// The read tool's text for a .xlsx/.xlsm, .docx or .pptx; None for other extensions.
pub fn read_office(path: &Path, label: &str, ext: &str, offset: Option<i64>, limit: Option<i64>) -> Option<Result<String, String>> {
    match ext {
        ".xlsx" | ".xlsm" => {
            let first = offset.filter(|o| *o > 1).unwrap_or(1) as usize;
            let max = limit.filter(|l| *l > 0).map(|l| l.min(2000) as usize).unwrap_or(XLSX_DEFAULT_ROWS);
            Some(xlsx_grid(path, label, first, max))
        }
        ".docx" => Some(crate::ingest::extract_docx(path).map(|p| {
            let body = p.join("\n\n");
            if body.trim().is_empty() {
                format!("[{label}: Word document with no text (it may hold only pictures; convert it to PDF and view the pages)]")
            } else {
                format!("[{label}: Word document as Markdown text (headings #, lists -, tables as pipe tables). Edit it \
                         with python-docx in bash or the docx skill.]\n\n{body}")
            }
        })),
        ".pptx" => Some(crate::ingest::extract_pptx(path).map(|slides| {
            let mut out = vec![format!("[{label}: PowerPoint deck, {} slide{}, text of each slide]", slides.len(),
                                       if slides.len() == 1 { "" } else { "s" })];
            for (i, s) in slides.iter().enumerate() {
                out.push(format!("\n## Slide {}\n{}", i + 1, if s.trim().is_empty() { "(no text)" } else { s }));
            }
            out.join("\n")
        })),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    #[test]
    fn column_letters_round_trip_and_serial_dates() {
        for (n, l) in [(1, "A"), (26, "Z"), (27, "AA"), (28, "AB"), (702, "ZZ"), (703, "AAA"), (16_384, "XFD")] {
            assert_eq!(col_letters(n), l);
            assert_eq!(col_number(l), n);
        }
        assert_eq!(col_number("C12"), 3);
        assert_eq!(excel_serial_to_iso(45_748.0).as_deref(), Some("2025-04-01"));
        assert_eq!(excel_serial_to_iso(61.0).as_deref(), Some("1900-03-01"));
        assert_eq!(excel_serial_to_iso(45_838.604_166_666_7).as_deref(), Some("2025-06-30 14:30"));
        assert_eq!(excel_serial_to_iso(f64::NAN), None);
        assert!(is_date_format(14, None) && is_date_format(164, Some("yyyy-mm-dd h:mm:ss")));
        assert!(!is_date_format(164, Some("0.00")) && !is_date_format(165, Some("[Red]#,##0;\"due\"")));
    }

    // bug from benchmark logs (efficiency audit): read refused xlsx, so the model spent a probe script on the layout
    #[test]
    fn xlsx_grid_keeps_refs_formulas_and_dates() {
        let t = xlsx_grid(&fx("office/grid.xlsx"), "/work/grid.xlsx", 1, 200).unwrap();
        assert!(t.contains("2 sheets"), "{t}");
        assert!(t.contains("## Sheet \"Orders\" (A1:G8, 7 non-empty rows)"), "{t}");
        assert!(t.contains("row | A | B | C | D | E | F | G"), "{t}");
        assert!(t.contains("1 | Order | Date | Units | Price | Revenue |  | "), "{t}");
        // a cached value is shown after the formula; without one the formula alone
        assert!(t.contains("2 | O-1 | 2025-04-01 | 1 | 2.5 | =C2*D2 → 2.5 |  | note \\| with pipe and newline"), "{t}");
        assert!(t.contains("3 | O-2 | 2025-04-02 | 2 | 2.5 | =C3*D3 |  | "), "{t}");
        assert!(t.contains("8 |  | 2025-06-30 14:30"), "{t}");
        assert!(t.contains("## Sheet \"Empty\" (empty)"), "{t}");
        assert!(!t.contains("more non-empty rows"), "{t}");
    }

    #[test]
    fn xlsx_grid_pages_rows_and_repeats_the_header() {
        let t = xlsx_grid(&fx("office/grid.xlsx"), "/work/grid.xlsx", 1, 2).unwrap();
        assert!(t.contains("[rows 1-2 shown; 5 more non-empty rows up to row 8: read(path, offset=3, limit=2)"), "{t}");
        assert!(!t.contains("\n3 | O-2"), "{t}");
        let p = xlsx_grid(&fx("office/grid.xlsx"), "/work/grid.xlsx", 4, 2).unwrap();
        assert!(p.contains("\n1 | Order | Date"), "header row is repeated: {p}");
        assert!(p.contains("\n4 | O-3") && p.contains("\n5 | O-4") && !p.contains("\n6 | O-5"), "{p}");
        let none = xlsx_grid(&fx("office/grid.xlsx"), "/work/grid.xlsx", 50, 10).unwrap();
        assert!(none.contains("[no non-empty rows from row 50; the sheet ends at row 8]"), "{none}");
    }

    #[test]
    fn read_office_handles_docx_pptx_and_excel_made_files() {
        let d = read_office(&fx("office/notes.docx"), "/work/notes.docx", ".docx", None, None).unwrap().unwrap();
        assert!(d.contains("# Handbook") && d.contains("Notice period is 45 days.") && d.contains("| G1 | $900 |"), "{d}");
        // an Excel-made workbook with shared strings
        let m = read_office(&fx("ingest/marks.xlsx"), "/work/marks.xlsx", ".xlsx", None, None).unwrap().unwrap();
        assert!(m.contains("## Sheet") && m.contains("row | A"), "{m}");
        let s = read_office(&fx("ingest/slides.pptx"), "/work/slides.pptx", ".pptx", None, None).unwrap().unwrap();
        assert!(s.contains("## Slide 1"), "{s}");
        assert!(read_office(&fx("ingest/bad.docx"), "/work/bad.docx", ".docx", None, None).unwrap().is_err());
        assert!(read_office(&fx("ingest/plain.txt"), "/work/plain.txt", ".txt", None, None).is_none());
    }
}
