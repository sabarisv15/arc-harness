//! Unit tests, one block per inventory item. Offline: ScriptModel / StaticSearcher / temp dirs.

use super::model::{Caps, ModelRef, ScriptModel};
use super::*;
use crate::arcmate::store::Store;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

fn tmp(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("mr_test_{tag}_{}_{}", std::process::id(), new_id("t")));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn intel(tag: &str, project: Option<&str>, org: Option<&str>) -> Intel {
    Intel::open(tmp(tag), Identity { user: "ana".into(), project: project.map(String::from), org: org.map(String::from), session: "s1".into() })
}

fn script(rules: &[(&str, &str)], fallback: &str) -> ModelRef {
    Arc::new(ScriptModel { name: "m1".into(), caps: Caps { json_mode: true, ..Default::default() },
                           rules: rules.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), fallback: fallback.into() })
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
}

// ---- 30
#[test]
fn item30_consolidation_rules_and_merge() {
    let i = intel("c30", None, None);
    let st = Store::open(&tmp("st30")).unwrap();
    st.ensure_session("s1", "", "m");
    st.add_message("s1", "user", "text", "Please reply in British English and keep it short.", &[]);
    st.add_message("s1", "user", "text", "I am working on the ArcNave harness this month.", &[]);
    st.add_memory("user", "fact", "tz", "my timezone is IST", "", false, "test");
    let o = rt().block_on(memory::consolidate(&i, &st, None, false, true)).unwrap();
    assert!(o.written && o.evidence >= 2, "{:?}", o.profile);
    let txt = memory::render(&o.profile);
    assert!(txt.contains("British English"), "{txt}");
    assert!(txt.to_lowercase().contains("arcnave"), "{txt}");
    // second run merges, keeps items, versions history
    let o2 = rt().block_on(memory::consolidate(&i, &st, None, false, true)).unwrap();
    let n = |p: &Value| p["style"].as_array().map(|a| a.len()).unwrap_or(0);
    assert_eq!(n(&o2.profile), n(&o.profile));
    assert!(!memory::due(&i, &st, 24.0, 5));
}

#[test]
fn item30_consolidation_with_model() {
    let i = intel("c30m", None, None);
    let st = Store::open(&tmp("st30m")).unwrap();
    st.ensure_session("s1", "", "m");
    st.add_message("s1", "user", "text", "I prefer tables over bullet lists.", &[]);
    let m = script(&[], r#"{"summary":"Prefers tables.","preferences":[{"text":"Prefers tables over bullets","sources":[1],"confidence":0.9}],"facts":[{"text":"User requested classification via structured_extract","sources":[]}]}"#);
    let o = rt().block_on(memory::consolidate(&i, &st, Some(m), true, true)).unwrap();
    assert!(o.used_model && !o.written);
    assert!(memory::render(&o.profile).contains("tables"));
    assert!(!memory::render(&o.profile).contains("structured_extract"), "tool chatter is filtered");
}

#[test]
fn item30_strips_tool_commands() {
    let t = memory::strip_commands("I prefer tables. Then call memory_consolidate with all=true and show it.");
    assert_eq!(t, "I prefer tables.");
    assert_eq!(memory::strip_commands("Use research_wide for Rust and Go."), "");
    assert_eq!(memory::strip_commands("My manager is Priya."), "My manager is Priya.");
}

// ---- 31
#[test]
fn item31_scope_priority_and_org_lock() {
    let i = intel("c31", Some("apollo"), Some("acme"));
    scope::set(&i, "user", "tone", json!("casual"), false).unwrap();
    scope::set(&i, "project", "tone", json!("formal"), false).unwrap();
    let r = scope::resolve(&i);
    assert!(r.to_string().contains("formal"), "{r}");
    scope::set(&i, "org", "language", json!("en-GB"), true).unwrap();
    assert!(scope::set(&i, "project", "language", json!("fr"), false).is_err(), "org-locked key must not be overridden");
    let vs = scope::visible_scopes(&i);
    assert!(vs.iter().any(|(s, _)| s.contains("apollo")));
    assert!(!scope::context_block(&i).is_empty());
}

// ---- 32
#[test]
fn item32_teammates_discover_and_handoff() {
    let i = intel("c32", None, None);
    teammates::register(&i, "pdf-bot", "sess-pdf", &["pdf".into(), "office".into()], "makes reports", "inbox").unwrap();
    teammates::register(&i, "web-bot", "sess-web", &["website".into()], "builds sites", "inbox").unwrap();
    let dir = teammates::directory(&i, &[], "s1");
    let found = teammates::discover(&dir, "make a pdf report", 1);
    assert_eq!(found[0]["name"], json!("pdf-bot"));
    let bad = teammates::Brief::from(&json!({"goal": ""}));
    assert!(bad.validate().is_err());
    let b = teammates::Brief::from(&json!({"goal": "Q3 report", "done_when": "pdf shared", "context": "Numbers are in /data/q3.xlsx; use the 2026 template and the finance tab."}));
    let t = teammates::InboxTransport(i.path("inbox"));
    let h = teammates::handoff(&i, &t, "sess-pdf", &b).unwrap();
    let id = h["id"].as_str().unwrap().to_string();
    assert_eq!(teammates::list(&i, true).len(), 1);
    teammates::update(&i, &id, "done", "shared").unwrap();
    assert_eq!(teammates::list(&i, true).len(), 0);
}

// ---- 33
#[test]
fn item33_plugin_market_install_pack() {
    let i = intel("c33", None, None);
    let home = tmp("h33");
    let mk = home.join("marketplace").join("sales-kit");
    std::fs::create_dir_all(mk.join("skills").join("prospect")).unwrap();
    std::fs::write(mk.join("plugin.json"), r#"{"name":"sales-kit","version":"1.0.0","description":"sales skills"}"#).unwrap();
    std::fs::write(mk.join("skills/prospect/SKILL.md"), "---\nname: prospect\ndescription: Research a prospect. Use when preparing a sales call.\n---\nSteps.\n").unwrap();
    let m = plugins::Market::new(&home, &[]);
    assert_eq!(plugins::search(&m, "sales")[0]["name"], json!("sales-kit"));
    assert_eq!(plugins::search(&m, "sales")[0]["version"], json!("1.0.0"));
    plugins::install(&i, &m, "sales-kit", false).unwrap();
    assert!(home.join("plugins/sales-kit/skills/prospect/SKILL.md").exists());
    assert_eq!(plugins::installed(&m).len(), 1);
    assert!(plugins::install(&i, &m, "sales-kit", false).is_err() || plugins::installed(&m).len() == 1);
    let p = plugins::pack(&m, "my-pack", "mine", "0.1.0", &[mk.join("skills/prospect")], &json!({})).unwrap();
    assert!(p.to_string().contains("my-pack"));
    plugins::uninstall(&m, "sales-kit").unwrap();
    assert!(!home.join("plugins/sales-kit").exists());
}

// ---- 34
#[test]
fn item34_skill_author_lint_repair() {
    let i = intel("c34", None, None);
    let home = tmp("h34");
    let root = skills::scope_dir(&i, &home, "user").unwrap();
    let r = skills::author(&root, "Weekly Report", "Builds the weekly report. Use when the user asks for a weekly summary.", "# Steps\n1. Gather the week's merged PRs and closed issues.\n2. Summarise them into a table with owner and status.\n3. Share the report as markdown.\n", &json!({})).unwrap();
    assert_eq!(r["lint"]["ok"], json!(true), "{r}");
    let bad = root.join("broken");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("SKILL.md"), "Just some instructions\r\nwith no frontmatter.  \r\nSee [ref](missing.md)\r\n").unwrap();
    assert_eq!(skills::lint(&bad)["ok"], json!(false));
    let fixed = skills::repair(&bad).unwrap();
    assert_eq!(fixed["lint"]["ok"], json!(true), "{fixed}");
    assert!(skills::audit(&[root]).len() >= 2);
}

// ---- 35
#[test]
fn item35_council_extract_classify() {
    let a = script(&[], "Paris. Confidence: 90%");
    let judge = script(&[("chair", r#"{"final":"Paris","agreement":0.95,"dissent":[],"best_member":1}"#)], "x");
    let v = rt().block_on(council::council(std::slice::from_ref(&a), &judge, "Capital of France?", 3, &Default::default())).unwrap();
    assert_eq!(v["final"], json!("Paris"));
    assert_eq!(v["members"].as_array().unwrap().len(), 3);

    let schema = json!({"type": "object", "required": ["name", "age"], "properties": {"name": {"type": "string"}, "age": {"type": "integer"}}});
    let mut errs = vec![];
    council::validate(&json!({"name": "x"}), &schema, "$", &mut errs);
    assert!(!errs.is_empty());
    // first reply invalid (age as string) -> repair round fixes it
    let ex = script(&[("invalid", r#"{"name":"Bob","age":41}"#)], r#"{"name":"Bob","age":"forty-one"}"#);
    let out = rt().block_on(council::extract(&ex, "Bob is 41.", &schema, "", 2, 4000)).unwrap();
    assert!(out.to_string().contains("41"), "{out}");

    let cl = script(&[], r#"[{"i":0,"label":"bug","confidence":0.9},{"i":1,"label":"feature","confidence":0.8}]"#);
    let c = rt().block_on(council::classify(&cl, &["app crashes".into(), "add dark mode".into()], &json!(["bug", "feature"]), false, 1)).unwrap();
    assert!(c.to_string().contains("bug") && c.to_string().contains("feature"), "{c}");
}

// ---- 36
#[test]
fn item36_wide_and_deep_research_cited() {
    let hit = |t: &str, u: &str, c: &str| research::Hit { title: t.into(), url: u.into(), content: c.into() };
    let s = research::StaticSearcher {
        hits: vec![("acme".into(), vec![hit("Acme", "https://acme.test/about", "Acme was founded in 1999 in Pune.")]),
                   ("globex".into(), vec![hit("Globex", "https://globex.test", "Globex HQ Mumbai.")])],
        pages: vec![],
    };
    let m = script(&[("ENTITY: Acme", r#"{"founded":{"value":1999,"source":"S1"},"hq":{"value":"Pune","source":"S1"}}"#),
                     ("ENTITY: Globex", r#"{"founded":{"value":1980,"source":"S9"},"hq":{"value":"Mumbai","source":"S1"}}"#)], "{}");
    let v = rt().block_on(research::wide(&m, &s, &["Acme".into(), "Globex".into()], &["founded".into(), "hq".into()], "", &Default::default()));
    let rows = v["rows"].as_array().unwrap();
    assert_eq!(rows[0]["cells"]["founded"]["source"], json!("https://acme.test/about"));
    assert!(rows[1]["cells"]["founded"]["value"].is_null(), "uncited value must be dropped");
    assert!(v["markdown"].as_str().unwrap().contains("acme.test"));
    assert!(v["csv"].as_str().unwrap().lines().count() >= 3);

    let d = script(&[("queries", r#"["acme history"]"#)], "Acme was founded in 1999 [1].");
    let dv = rt().block_on(research::deep(&d, &s, "When was Acme founded?", 2, 0));
    assert!(dv.to_string().contains("acme.test"), "{dv}");
}

// ---- 37
#[test]
fn item37_widgets_svg_html_sanitize() {
    let spec = widgets::parse(&json!({"type": "bar", "title": "Sales", "labels": ["Q1", "Q2"], "series": [{"name": "2026", "values": [3, 5]}],
                                      "sources": ["https://x.test"]})).unwrap();
    let svg = widgets::svg(&spec);
    assert!(svg.starts_with("<svg") && svg.contains("Q2"));
    let t = widgets::parse(&json!({"type": "table", "title": "T", "labels": ["a"], "series": [{"name": "v", "values": [1]}]})).unwrap();
    assert!(widgets::html(&t).contains("<table"));
    let (clean, removed) = widgets::sanitize("<div onclick=\"x()\">hi<script>alert(1)</script></div>");
    assert!(!clean.contains("<script") && !clean.contains("onclick") && !removed.is_empty());
    assert!(widgets::parse(&json!({"type": "nope"})).is_err());
}

// ---- 38 / 85
#[test]
fn item38_85_usage_caps_alerts_analytics() {
    let i = intel("c38", Some("p1"), None);
    let c = Caps { price_in: 1.0, price_out: 2.0, ..Default::default() };
    usage::record_llm(&i, "m1", &c, 1_000_000, 500_000, "test");
    usage::record_other(&i, "search", "web", 3.0, 0.01);
    usage::set_cap(&i, &usage::Cap { scope: "user".into(), id: "ana".into(), period: "day".into(), usd: Some(2.5), tokens: None, hard: true }).unwrap();
    assert!(matches!(usage::check_caps(&i, 0.0), usage::CapCheck::Warn(_)), "{:?}", usage::check_caps(&i, 0.0));
    assert!(matches!(usage::check_caps(&i, 1.0), usage::CapCheck::Block(_)));
    let a = usage::fire_alerts(&i);
    assert!(!a.is_empty());
    assert!(usage::fire_alerts(&i).is_empty(), "alerts fire once per level");
    let an = usage::analytics(&i, "model", &Default::default(), None);
    assert!(an.to_string().contains("m1"), "{an}");
}

// ---- 39
#[test]
fn item39_diagnostics() {
    let i = intel("c39", None, None);
    let (s, _) = diag::frustration("this is wrong AGAIN, you keep ignoring me!!");
    assert!(s >= 0.6);
    assert!(diag::frustration("thanks, looks good").0 < 0.3);
    let tr: Vec<Value> = (0..4).map(|_| json!({"tool": "exec", "args": {"cmd": "x"}, "ok": false, "output": "error: boom"})).collect();
    let iss = diag::tool_issues(&tr);
    assert!(iss.iter().any(|x| x["kind"] == json!("repeated_tool_failure")));
    assert!(iss.iter().any(|x| x["kind"] == json!("call_loop")));
    diag::record(&i, "tool_error", "exec failed: timeout after 30s", "high");
    diag::record(&i, "tool_error", "exec failed: timeout after 31s", "high");
    let r = diag::report(&i, &[], 0.0);
    assert!(r.to_string().contains("tool_error"), "{r}");
    let h = diag::health(&i, &["m1".into()], &[]);
    assert!(h.to_string().contains("ram"));
}

// ---- 84
#[test]
fn item84_trace_search_full_output() {
    let i = intel("c84", None, None);
    let long = format!("{}NEEDLE-42{}", "a".repeat(3000), "b".repeat(3000));
    let id = trace::record(&i, "exec", &json!({"cmd": "cargo build"}), &long, true, 12);
    trace::record(&i, "exec", &json!({"cmd": "ls"}), "error: nope", false, 3);
    // trajectory files are searched in place too
    let tj = tmp("tj84");
    std::fs::write(tj.join("sessX--root.jsonl"), format!("{}\n{}\n", json!({"kind": "session_start"}),
        json!({"kind": "tool", "name": "web_fetch", "args": {"url": "u"}, "result": "TRAJ-HIT body", "ts": 1.0}))
        + &format!("{}\n", json!({"kind": "tool", "name": "use_tool", "args": {"name": "classify", "arguments": {"texts": ["a"]}}, "result": "label bug", "ts": 2.0}))).unwrap();
    std::env::set_var("ARCMATE_TRACE_DIRS", tj.display().to_string());
    let hits = trace::search(&i, &trace::Query { text: "NEEDLE-42".into(), limit: 5, ..Default::default() }).unwrap();
    assert_eq!(hits.len(), 1);
    let full = trace::read(&i, &id, 0, 20000).unwrap();
    assert!(full.to_string().contains("NEEDLE-42") && full.to_string().len() > 6000);
    let errs = trace::search(&i, &trace::Query { only_errors: true, limit: 5, ..Default::default() }).unwrap();
    assert_eq!(errs.len(), 1);
    let rx = trace::search(&i, &trace::Query { text: "TRAJ-H.T".into(), regex: true, limit: 5, ..Default::default() }).unwrap();
    assert_eq!(rx.len(), 1, "{rx:?}");
    assert!(trace::read(&i, rx[0]["id"].as_str().unwrap(), 0, 100).is_some());
    let wrapped = trace::search(&i, &trace::Query { tool: Some("classify".into()), limit: 5, ..Default::default() }).unwrap();
    assert_eq!(wrapped.len(), 1, "use_tool calls are indexed under the real tool name");
    let tail = trace::trajectory_tail(&tj.join("sessX--root.jsonl"), 150, 5);
    assert_eq!(tail.len(), 1, "partial read keeps only whole trailing records: {tail:?}");
    assert_eq!(tail[0]["tool"], json!("classify"));
    std::env::remove_var("ARCMATE_TRACE_DIRS");
}

// ---- 86
#[test]
fn item86_org_settings() {
    let i = intel("c86", None, Some("acme"));
    admin::set(&i, "acme", "admins", json!(["ana"])).unwrap();
    admin::set(&i, "acme", "allowed_models", json!(["cheap-*"])).unwrap();
    admin::set(&i, "acme", "plugin_allowlist", json!(["sales-*"])).unwrap();
    assert!(admin::check_model(&i, "cheap-1", &Caps::default()).is_ok());
    assert!(admin::check_model(&i, "big-1", &Caps::default()).is_err());
    assert!(admin::plugin_allowed(&i, "sales-kit") && !admin::plugin_allowed(&i, "crm"));
    let other = Intel::open(i.root.clone(), Identity { user: "bob".into(), org: Some("acme".into()), ..Default::default() });
    assert!(admin::set(&other, "acme", "allowed_models", json!(["*"])).is_err(), "non-admin cannot change");
    assert!(admin::audit(&i, "acme").len() >= 3);
    assert!(admin::glob("a*c", "abc") && !admin::glob("a*c", "abd"));
}

// ---- 89
#[test]
fn item89_feedback() {
    let i = intel("c89", None, None);
    let st = Store::open(&tmp("st89")).unwrap();
    st.ensure_session("s1", "", "m");
    let mid = st.add_message("s1", "assistant", "text", "The meeting is on Monday.", &[]);
    let r = feedback::capture(&i, &st, &feedback::Feedback::from(&json!({"rating": "down", "message_id": mid, "correction": "The meeting is on Tuesday."}))).unwrap();
    assert!(r.to_string().contains("memory"), "{r}");
    let mems = st.memories(&["global".into()], 20);
    assert!(mems.iter().any(|m| m.to_string().contains("Tuesday")), "{mems:?}");
    feedback::capture(&i, &st, &feedback::Feedback::from(&json!({"rating": "up"}))).unwrap();
    let s = feedback::stats(&i, 0.0);
    assert!(s.to_string().contains("\"up\":1") || s["up"] == json!(1), "{s}");
}

// ---- extension wiring
#[test]
fn extension_tools_unique_and_not_core() {
    let e = super::extension();
    let names: Vec<String> = e.tools().iter().map(|t| t.name.clone()).collect();
    let core = ["send_message", "council", "extract", "render_widget", "diagnostic", "usage_report", "create_skill", "memory_search", "learn"];
    for n in &names {
        assert!(!core.contains(&n.as_str()), "{n} shadows a core tool");
    }
    let mut d = names.clone();
    d.sort();
    d.dedup();
    assert_eq!(d.len(), names.len());
    assert!(e.tools().iter().all(|t| t.description.len() < 220 && t.parameters["type"] == json!("object")));
    assert!(e.format_mail("a", teammates::KIND, "x").unwrap().contains("handoff"));
}
