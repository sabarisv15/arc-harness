//! Hygiene: no evaluation-suite name or task id may reach the shipped binary. Scans the embedded assets in full
//! and the non-test Rust sources outside comments (string literals: prompts, tool descriptions, notes). The release
//! binary itself is checked by scripts/check_binary_hygiene.sh.
use std::path::{Path, PathBuf};

const SUITES: &[&str] = &["webvoyager", "assistantbench", "spreadsheetbench", "omegause", "officeval",
                          "terminal-bench", "tbench", "tb2lite", "bench3"];

fn task_id(s: &str) -> bool {
    // "Site Name--12" (WebVoyager style) or a 64-hex id (AssistantBench style)
    let re = regex::Regex::new(r"[A-Za-z][A-Za-z ]{1,30}--[0-9]{1,3}\b|\b[0-9a-f]{64}\b").unwrap();
    re.is_match(s)
}

fn hits(text: &str) -> Vec<String> {
    let low = text.to_lowercase();
    let mut v: Vec<String> = SUITES.iter().filter(|t| low.contains(*t)).map(|t| t.to_string()).collect();
    if task_id(text) { v.push("task id".into()); }
    v
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() { rs_files(&p, out); } else if p.extension().is_some_and(|x| x == "rs") { out.push(p); }
    }
}

#[test]
fn embedded_assets_name_no_evaluation_suite_or_task() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for f in ["tools/browser_driver.js", "tools/page_probe.js", "src/py_prompts.json"] {
        let t = std::fs::read_to_string(root.join(f)).unwrap();
        for (i, l) in t.lines().enumerate() {
            assert!(hits(l).is_empty(), "{f}:{}: {:?} in {l}", i + 1, hits(l));
        }
    }
}

#[test]
fn shipped_rust_strings_name_no_evaluation_suite_or_task() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    rs_files(&root.join("src"), &mut files);
    for p in files {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if name.contains("test") { continue; }
        let t = std::fs::read_to_string(&p).unwrap();
        for (i, l) in t.lines().enumerate() {
            if l.contains("#[cfg(test)]") { break; }
            let s = l.trim_start();
            if s.starts_with("//") { continue; }
            // only the part of the line that can reach the binary: drop a trailing comment outside a string
            let code = match (l.find("//"), l.find('"')) { (Some(c), None) => &l[..c], (Some(c), Some(q)) if c < q => &l[..c], _ => l };
            assert!(hits(code).is_empty(), "{}:{}: {:?} in {s}", p.display(), i + 1, hits(code));
        }
    }
}

#[test]
fn the_check_finds_suite_names_and_task_ids() {
    assert!(!hits("a WebVoyager run").is_empty());
    assert!(!hits("ArXiv--25 on build 11").is_empty());
    assert!(!hits(&"ab12".repeat(16)).is_empty());
    assert!(hits("Tanglish la sollu, enna price? 4500, not $4,500").is_empty());
    assert!(hits("a--b and https://x.org/a--b").is_empty());
}
