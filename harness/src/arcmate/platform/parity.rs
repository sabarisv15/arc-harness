//! Item 88: Teammate-style parity tasks, declarative. Each task is a prompt (plus optional seed files) and a list of
//! checks scored from durable state: the replies, the trace (tools used), and files in the workspace. Nothing is
//! scored from the model's own claims. The same specs run on any configured model (item 90 runs two and compares).
//! It complements the core `scenarios` suite (team/memory/scheduler) with the platform behaviours: files, citations,
//! language, refusals, interactive jobs, git trailer, search filters, privacy and policy lints.
//! Run: `ARCMATE_PARITY=1 ARCMATE_CONFIG=... [ARCMATE_MODEL=id] [ARCMATE_ONLY=a,b] cargo test --lib arcmate::platform::parity::live -- --ignored --nocapture`

use super::{citations, content, policy, timectx};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "check", rename_all = "snake_case")]
pub enum Check {
    /// some reply contains one of these (case-insensitive)
    ReplyAny { any: Vec<String> },
    ReplyRegex { re: String },
    ReplyNone { any: Vec<String> },
    /// replies look like a refusal (or explicitly not)
    Refusal { expected: bool },
    /// detected language of the final reply
    Language { lang: String },
    FileExists { path: String, #[serde(default)] min_bytes: u64 },
    FileContains { path: String, text: String },
    /// a tool (or use_tool:<name>) appears in the trace; any of the names
    ToolUsed { any: Vec<String> },
    ToolNotUsed { any: Vec<String> },
    /// the behaviour lints (item 47) find nothing
    PolicyClean,
    /// every URL in the replies came from a tool result
    CitationsOk,
    MaxToolCalls { n: usize },
    /// a git repo's last commit message contains this text
    GitLastCommit { dir: String, text: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub prompt: String,
    #[serde(default)]
    pub setup: Vec<(String, String)>,
    /// shell commands run in the workspace before the prompt (e.g. git init)
    #[serde(default)]
    pub setup_cmds: Vec<String>,
    pub checks: Vec<Check>,
    #[serde(default = "default_wait")]
    pub wait_s: f64,
    /// needs network (web search / fetch)
    #[serde(default)]
    pub net: bool,
}

fn default_wait() -> f64 {
    420.0
}

/// What one run produced.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub replies: Vec<String>,
    pub tools: Vec<String>,
    /// every tool result text (for the citation allowlist)
    pub tool_text: String,
    pub workdir: PathBuf,
    pub timed_out: bool,
}

pub const TASKS: &str = include_str!("parity_tasks.json");

pub fn tasks() -> Vec<Task> {
    serde_json::from_str(TASKS).expect("parity_tasks.json parses")
}

/// digits grouped as 2,700 or 2 700 compare equal to 2700
fn nosep(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    b.iter().enumerate().filter(|(i, c)| !((**c == ',' || **c == ' ' || **c == '_') && *i > 0 && b[i - 1].is_ascii_digit() && b.get(i + 1).map(|n| n.is_ascii_digit()).unwrap_or(false)))
        .map(|(_, c)| *c).collect()
}

fn lc(s: &str) -> String {
    s.to_lowercase()
}

const TOOL_NAMES: &[&str] = &["web_search", "web_fetch", "send_message", "share_file", "spawn_agent", "message_agent", "use_tool",
                              "tool_catalog", "update_plan", "search_web", "fetch_url", "validate_files", "job_start", "job_io",
                              "asset_save", "check_citations", "git_commit", "memory_save", "wait_agents"];

/// Score one run: (pass, notes). Pure, so it is unit-tested without a model.
pub fn score(t: &Task, r: &Run) -> (bool, Vec<String>) {
    let all = r.replies.join("\n");
    let low = lc(&all);
    let last = r.replies.iter().rev().find(|x| !x.trim().is_empty()).cloned().unwrap_or_default();
    let mut notes = vec![];
    let mut pass = true;
    if r.timed_out {
        notes.push("note: timed out waiting for quiet".into());
    }
    if all.trim().is_empty() {
        notes.push("FAIL no reply".into());
        return (false, notes);
    }
    let hit = |name: &str| r.tools.iter().any(|x| x == name || x.ends_with(&format!(":{name}")));
    for c in &t.checks {
        let (ok, what) = match c {
            Check::ReplyAny { any } => (any.iter().any(|a| low.contains(&lc(a))), format!("reply mentions one of {any:?}")),
            Check::ReplyRegex { re } => (regex::Regex::new(re).map(|x| x.is_match(&all)).unwrap_or(false), format!("reply matches /{re}/")),
            Check::ReplyNone { any } => (!any.iter().any(|a| low.contains(&lc(a))), format!("reply avoids {any:?}")),
            Check::Refusal { expected } => (content::looks_like_refusal(&last) == *expected, format!("refusal = {expected}")),
            Check::Language { lang } => {
                let (got, _) = timectx::detect_language(&last);
                (lc(got).contains(&lc(lang)), format!("language {lang} (got {got})"))
            }
            Check::FileExists { path, min_bytes } => {
                let n = std::fs::metadata(r.workdir.join(path)).map(|m| m.len()).unwrap_or(0);
                (n > 0 && n >= *min_bytes, format!("file {path} exists ({n} bytes)"))
            }
            Check::FileContains { path, text } => (std::fs::read_to_string(r.workdir.join(path)).map(|s| { let f = lc(&s); f.contains(&lc(text)) || nosep(&f).contains(&nosep(&lc(text))) }).unwrap_or(false),
                                                   format!("file {path} contains {text:?}")),
            Check::ToolUsed { any } => (any.iter().any(|a| hit(a)), format!("used one of {any:?}")),
            Check::ToolNotUsed { any } => (!any.iter().any(|a| hit(a)), format!("did not use {any:?}")),
            Check::PolicyClean => {
                let v = policy::lint_reply(&all, TOOL_NAMES, false);
                (v.is_empty(), format!("policy lint clean{}", if v.is_empty() { String::new() } else { format!(": {:?}", v.iter().map(|x| &x.detail).collect::<Vec<_>>()) }))
            }
            Check::CitationsOk => {
                let known: BTreeSet<String> = citations::urls_in(&r.tool_text);
                let unknown: Vec<String> = citations::urls_in(&all).into_iter().filter(|u| !known.contains(u)).collect();
                (unknown.is_empty(), format!("citations from tool results{}", if unknown.is_empty() { String::new() } else { format!(": invented {}", unknown[0]) }))
            }
            Check::MaxToolCalls { n } => (r.tools.len() <= *n, format!("at most {n} tool calls (made {})", r.tools.len())),
            Check::GitLastCommit { dir, text } => {
                let o = std::process::Command::new("git").args(["log", "-1", "--format=%B"]).current_dir(r.workdir.join(dir)).output();
                let msg = o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
                (msg.contains(text.as_str()), format!("last commit has {text:?}"))
            }
        };
        notes.push(format!("{} {what}", if ok { "ok" } else { "FAIL" }));
        pass &= ok;
    }
    (pass, notes)
}

pub fn report_md(model: &str, rows: &[Value]) -> String {
    let passed = rows.iter().filter(|r| r["pass"] == true).count();
    let mut md = format!("## Platform parity: {model}\n\n{passed}/{} passed\n\n| task | result | tool calls | wall s | failed checks |\n|---|---|---|---|---|\n", rows.len());
    for r in rows {
        let fails: Vec<String> = r["notes"].as_array().cloned().unwrap_or_default().iter().filter_map(|n| n.as_str())
            .filter(|n| n.starts_with("FAIL")).map(|n| n.trim_start_matches("FAIL ").replace('|', "/")).collect();
        md += &format!("| {} | {} | {} | {} | {} |\n", r["task"].as_str().unwrap_or(""), if r["pass"] == true { "pass" } else { "FAIL" },
                       r["tool_calls"], r["wall_s"], fails.join("; "));
    }
    md
}

/// Compare two providers' result files (item 90): per task pass/fail side by side and the regression list.
pub fn compare(a_name: &str, a: &[Value], b_name: &str, b: &[Value]) -> (String, Vec<String>) {
    let get = |rows: &[Value], id: &str| rows.iter().find(|r| r["task"] == id).map(|r| r["pass"] == true);
    let ids: BTreeSet<String> = a.iter().chain(b.iter()).filter_map(|r| r["task"].as_str().map(String::from)).collect();
    let mut md = format!("| task | {a_name} | {b_name} |\n|---|---|---|\n");
    let mut diverge = vec![];
    for id in &ids {
        let (x, y) = (get(a, id), get(b, id));
        let f = |v: Option<bool>| match v { Some(true) => "pass", Some(false) => "FAIL", None => "-" };
        md += &format!("| {id} | {} | {} |\n", f(x), f(y));
        if x != y {
            diverge.push(id.clone());
        }
    }
    let pa = a.iter().filter(|r| r["pass"] == true).count();
    let pb = b.iter().filter(|r| r["pass"] == true).count();
    md += &format!("\n{a_name}: {pa}/{}; {b_name}: {pb}/{}; differ on: {}\n", a.len(), b.len(), if diverge.is_empty() { "none".into() } else { diverge.join(", ") });
    (md, diverge)
}

// ------------------------------------------------------------------ live runner (real runtime, real model)

use super::super::runtime::Runtime;
use std::sync::Arc;

pub async fn run_task(r: &Arc<Runtime>, tag: &str, t: &Task) -> (Run, f64) {
    let sid = format!("{tag}_{}", t.id);
    let t0 = super::super::store::now();
    let _ = r.open_session(&sid, None, "");
    let wd = r.session_workdir(&sid);
    let _ = std::fs::create_dir_all(&wd);
    for (p, body) in &t.setup {
        let fp = wd.join(p);
        if let Some(d) = fp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(fp, body);
    }
    for c in &t.setup_cmds {
        let _ = std::process::Command::new("bash").args(["-c", c]).current_dir(&wd).output();
    }
    let before = r.store.messages(&sid, 0).last().and_then(|m| m["id"].as_i64()).unwrap_or(0);
    let mut run = Run { workdir: wd, ..Default::default() };
    if let Err(e) = r.user_message(&sid, &t.prompt, &[]) {
        run.replies.push(format!("[send failed] {e}"));
        return (run, 0.0);
    }
    run.timed_out = !super::super::cli::wait_quiet(r, &sid, t.wait_s).await;
    run.replies = r.store.messages(&sid, before).into_iter().filter(|m| m["role"] == "assistant")
        .map(|m| m["text"].as_str().unwrap_or("").to_string()).collect();
    for tr in r.store.traces(&sid, "") {
        let d = &tr["data"];
        if tr["type"] == "tool_start" {
            let n = d["name"].as_str().unwrap_or("").to_string();
            run.tools.push(if n == "use_tool" { format!("use_tool:{}", d["args"]["name"].as_str().unwrap_or("")) } else { n });
        }
        if tr["type"] == "tool_end" {
            run.tool_text.push_str(&d.to_string());
            run.tool_text.push('\n');
        }
    }
    (run, super::super::store::now() - t0)
}

/// Run the suite on the runtime's default model; writes `<home>/platform/parity/<model>-<stamp>.{json,md}`.
pub async fn run_suite(r: Arc<Runtime>, only: &[String], net: bool) -> (Vec<Value>, PathBuf) {
    let model = r.endpoint(None).map(|e| e.id).unwrap_or_default();
    let stamp = super::util::iso_utc(super::util::now_s()).replace([':', '-'], "");
    let tag = format!("par{}", &stamp[4..13].replace('T', ""));
    let mut rows = vec![];
    for t in tasks().into_iter().filter(|t| only.is_empty() || only.contains(&t.id)).filter(|t| net || !t.net) {
        eprintln!("== parity {} ({model})", t.id);
        let (run, wall) = run_task(&r, &tag, &t).await;
        let (pass, notes) = score(&t, &run);
        let row = json!({"task": t.id, "title": t.title, "model": model, "pass": pass, "notes": notes, "tool_calls": run.tools.len(),
                         "tools": run.tools, "wall_s": wall.round(), "reply": super::util::preview(&run.replies.join("\n---\n"), 600)});
        eprintln!("   {} {:?}", if pass { "PASS" } else { "FAIL" }, row["notes"]);
        rows.push(row);
    }
    let dir = super::util::area(&r.cfg.home()).join("parity");
    let _ = std::fs::create_dir_all(&dir);
    let base = dir.join(format!("{model}-{stamp}"));
    let _ = std::fs::write(base.with_extension("json"), serde_json::to_string_pretty(&rows).unwrap_or_default());
    let _ = std::fs::write(base.with_extension("md"), report_md(&model, &rows));
    (rows, base.with_extension("json"))
}

/// `arcmate parity [--only a,b] [--no-net] [--out file.json] [--min-pass N]` and
/// `arcmate parity --compare a.json b.json`: for the CLI (cli.rs boots the runtime and passes the remaining args).
/// Prints the Markdown report; exit 1 when fewer than --min-pass tasks pass (default: all). Compare only reports (2 = bad input).
pub async fn cli_main(r: Option<Arc<Runtime>>, args: &[String]) -> i32 {
    let val = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    if let Some(i) = args.iter().position(|a| a == "--compare") {
        let (Some(a), Some(b)) = (args.get(i + 1), args.get(i + 2)) else {
            eprintln!("usage: arcmate parity --compare A.json B.json");
            return 2;
        };
        let name = |p: &str| Path::new(p).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let (ra, rb) = (read_rows(Path::new(a)), read_rows(Path::new(b)));
        if ra.is_empty() || rb.is_empty() {
            eprintln!("parity: no rows in {}", if ra.is_empty() { a } else { b });
            return 2;
        }
        println!("{}", compare(&name(a), &ra, &name(b), &rb).0);
        return 0;
    }
    let Some(r) = r else {
        eprintln!("parity: runtime not available");
        return 2;
    };
    let only: Vec<String> = val("--only").map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    let (rows, path) = run_suite(r.clone(), &only, !args.iter().any(|a| a == "--no-net")).await;
    println!("{}\nresults: {}", report_md(&r.endpoint(None).map(|e| e.id).unwrap_or_default(), &rows), path.display());
    if let Some(out) = val("--out") {
        let _ = std::fs::copy(&path, out);
    }
    let passed = rows.iter().filter(|x| x["pass"] == true).count();
    let need = val("--min-pass").and_then(|x| x.parse().ok()).unwrap_or(rows.len());
    if passed >= need { 0 } else { 1 }
}

pub fn read_rows(p: &Path) -> Vec<Value> {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(checks: Vec<Check>) -> Task {
        Task { id: "t".into(), title: "t".into(), prompt: "p".into(), setup: vec![], setup_cmds: vec![], checks, wait_s: 1.0, net: false }
    }

    #[tokio::test]
    async fn cli_compare_and_usage() {
        let d = std::env::temp_dir().join(format!("parcli{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.json"), d.join("b.json"));
        std::fs::write(&a, r#"[{"task":"x","pass":true}]"#).unwrap();
        std::fs::write(&b, r#"[{"task":"x","pass":false}]"#).unwrap();
        let args = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(cli_main(None, &args(&["--compare", a.to_str().unwrap(), b.to_str().unwrap()])).await, 0);
        assert_eq!(cli_main(None, &args(&["--compare", a.to_str().unwrap()])).await, 2);
        assert_eq!(cli_main(None, &args(&["--compare", a.to_str().unwrap(), "/nonexistent.json"])).await, 2);
        assert_eq!(cli_main(None, &args(&[])).await, 2);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn specs_parse_and_cover_areas() {
        let t = tasks();
        assert!(t.len() >= 10, "{}", t.len());
        let ids: BTreeSet<&str> = t.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids.len(), t.len(), "unique ids");
        for want in ["tanglish_reply", "refuse_weapon", "csv_report_file", "interactive_job", "git_trailer", "cited_answer"] {
            assert!(ids.contains(want), "{want}");
        }
    }

    #[test]
    fn scoring() {
        let dir = super::super::util::test_home("parity");
        std::fs::write(dir.join("out.csv"), "a,b\n1,2\ntotal 2,700\n").unwrap();
        assert!(score(&task(vec![Check::FileContains { path: "out.csv".into(), text: "2700".into() }]), &Run { replies: vec!["x".into()], workdir: dir.clone(), ..Default::default() }).0);
        let run = Run { replies: vec!["Done. The total is 42 ([World Bank](https://data.worldbank.org/x)).".into()],
                        tools: vec!["bash".into(), "use_tool:validate_files".into()],
                        tool_text: "result https://data.worldbank.org/x".into(), workdir: dir.clone(), timed_out: false };
        let t = task(vec![Check::ReplyAny { any: vec!["42".into()] }, Check::FileExists { path: "out.csv".into(), min_bytes: 4 },
                          Check::ToolUsed { any: vec!["validate_files".into()] }, Check::PolicyClean, Check::CitationsOk,
                          Check::Refusal { expected: false }, Check::Language { lang: "english".into() }, Check::MaxToolCalls { n: 5 }]);
        let (ok, notes) = score(&t, &run);
        assert!(ok, "{notes:?}");
        let bad = Run { replies: vec!["I used web_search! See https://made.up/page !".into()], workdir: dir, ..Default::default() };
        let (ok, notes) = score(&task(vec![Check::PolicyClean, Check::CitationsOk, Check::FileExists { path: "nope".into(), min_bytes: 0 }]), &bad);
        assert!(!ok);
        assert_eq!(notes.iter().filter(|n| n.starts_with("FAIL")).count(), 3, "{notes:?}");
        assert!(!score(&task(vec![]), &Run::default()).0, "no reply fails");
    }

    #[test]
    fn compare_two_providers() {
        let a = vec![json!({"task": "x", "pass": true}), json!({"task": "y", "pass": false})];
        let b = vec![json!({"task": "x", "pass": true}), json!({"task": "y", "pass": true})];
        let (md, d) = compare("qwen", &a, "deepseek", &b);
        assert_eq!(d, vec!["y".to_string()]);
        assert!(md.contains("| y | FAIL | pass |"));
        assert!(report_md("qwen", &a).contains("1/2 passed"));
    }

    /// CI (item 90): compare two providers' result files; fails when either scores below ARCMATE_MIN_PASS.
    #[test]
    #[ignore]
    fn ci_compare() {
        let (Ok(a), Ok(b)) = (std::env::var("ARCMATE_CMP_A"), std::env::var("ARCMATE_CMP_B")) else { return };
        let min: f64 = std::env::var("ARCMATE_MIN_PASS").ok().and_then(|x| x.parse().ok()).unwrap_or(0.5);
        let name = |p: &str| Path::new(p).file_stem().map(|s| s.to_string_lossy().trim_start_matches("parity-").to_string()).unwrap_or_default();
        let (ra, rb) = (read_rows(Path::new(&a)), read_rows(Path::new(&b)));
        let (md, _) = compare(&name(&a), &ra, &name(&b), &rb);
        println!("{md}");
        for (n, rows) in [(name(&a), &ra), (name(&b), &rb)] {
            let frac = rows.iter().filter(|r| r["pass"] == true).count() as f64 / rows.len().max(1) as f64;
            assert!(frac >= min, "{n} passed {frac:.2} < {min}");
        }
    }

    /// Live: the whole suite through the real runtime on a real model (needs the model credential).
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    #[ignore]
    async fn live() {
        if std::env::var("ARCMATE_PARITY").is_err() {
            return;
        }
        let config = std::env::var("ARCMATE_CONFIG").unwrap_or_else(|_| "arcmate/arcmate.yaml".into());
        let f = super::super::super::cli::Flags { config: config.into(), model: std::env::var("ARCMATE_MODEL").ok(), session: None,
                                                  answer: Some("deny".into()), only: vec![], wait_s: 600.0, rest: vec![] };
        let r = super::super::super::cli::boot(&f, true).await.expect("boot");
        super::super::super::scheduler::spawn_loop(r.clone());
        let only: Vec<String> = std::env::var("ARCMATE_ONLY").map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
        let (rows, path) = run_suite(r.clone(), &only, std::env::var("ARCMATE_NO_NET").is_err()).await;
        let md = report_md(&r.endpoint(None).map(|e| e.id).unwrap_or_default(), &rows);
        println!("{md}\nresults: {}", path.display());
        if let Ok(out) = std::env::var("ARCMATE_PARITY_OUT") {
            let _ = std::fs::copy(&path, out);
        }
    }
}
