//! hooks.rs, repetition.rs and fixes.rs against tools/gen_fixtures_hooks.py.
use super::*;
use crate::fixes::{scan_check, CompletionGate, EpisodeLog, NoteArbiter};
use crate::tools::ScanRec;
use std::collections::{BTreeMap, BTreeSet};

fn golden() -> Value {
    serde_json::from_str(include_str!("../../tests/fixtures/python_golden_hooks.json")).unwrap()
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn iv_json(iv: Option<Intervention>, with_meta: bool) -> Value {
    match iv {
        None => Value::Null,
        Some(iv) if with_meta => json!([iv.name, iv.note, iv.control, Value::Object(iv.meta)]),
        Some(iv) => json!([iv.name, iv.effort_override]),
    }
}

fn settings() -> Settings {
    Settings::default()
}

#[test]
fn helpers_match_python() {
    let g = golden();
    for (c, want) in g["benign_exit1"].as_object().unwrap() {
        assert_eq!(json!(benign_exit1(c)), *want, "{c:?}");
    }
    let rk: Vec<String> = ["[exit 0 in 0.12s]\nok", "[exit 1 in 3s] no", "plain", "[exit 2 in 1.5s][exit 3 in 2.0s]"]
        .iter().map(|r| result_key(r)).collect();
    // Python stores SHA-256 hashes of these; the texts they hash are the timing-free results
    assert_eq!(rk, ["[exit 0]\nok", "[exit 1] no", "plain", "[exit 2][exit 3]"]);
    assert_eq!(g["result_key"].as_array().unwrap().len(), 4);
}

#[test]
fn budgets_match_python() {
    let g = golden();
    let mut s = settings();
    s.budget.max_wall_s = 0;
    s.budget.max_steps = 10;
    s.budget.max_total_tokens = 1000;
    let s = Arc::new(s);
    for soft in [false, true] {
        let mut st = HookState::new(&s, "standard", None);
        st.soft = soft;
        let mut h = Hooks::new(s.clone(), st);
        let mut rows = vec![];
        for i in 0..12 {
            h.add_tokens(if i % 2 == 1 { 30 } else { 70 });
            rows.push(match h.before_step() {
                None => Value::Null,
                Some(mut iv) => {
                    iv.meta.remove("wall");
                    json!([iv.name, iv.note, iv.control, Value::Object(iv.meta)])
                }
            });
        }
        assert_eq!(json!(rows), g["before_step"][if soft { "soft" } else { "hard" }], "soft={soft}");
    }
    let mut d = Settings::default();
    d.budget.max_steps = 0; // as the fixture script left it
    let st = HookState::new(&d, "standard", Some(1000.0));
    assert_eq!(json!([st.max_wall_s, st.deadline_s, st.max_steps]), g["deadline"]);
    assert_eq!(json!(HookState::new(&d, "deep", None).max_steps), g["effort_steps"]);
}

#[test]
fn pushback_caps_and_after_tool_match_python() {
    let g = golden();
    let mut sd = settings();
    sd.fixes.bash_benign_exit1 = true;
    let s = Arc::new(sd);
    let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", None));
    let msgs = ["are you sure?", "thappu da, answer is 5", "இது தவறு", "that's wrong, fix the function and run the tests",
                "vanilla ice cream", "the answer key says B", "answer is 42", "ok thanks"];
    let got: Vec<Value> = msgs.iter().map(|m| iv_json(h.on_user_message(m, true), false)).collect();
    assert_eq!(json!(got), g["pushback"]);
    assert_eq!(json!(h.on_user_message("are you sure?", false).is_none()), g["pushback_no_prior"]);
    h.on_user_message("are you sure?", true);
    let got: Vec<Value> = (0..5).map(|_| iv_json(h.before_tool("bash"), true)).collect();
    assert_eq!(json!(got), g["verify_caps"]);
    let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", None));
    h.on_user_message("solve q1", true);
    h.after_tool("load_skill", &obj(&json!({"name": " neet-solver "})), "skill text");
    let got: Vec<Value> = (0..5).map(|_| iv_json(h.before_tool("bash"), true)).collect();
    assert_eq!(json!(got), g["solve_caps"]);

    let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", None));
    let calls = g["after_tool"]["calls"].as_array().unwrap();
    let want = g["after_tool"]["out"].as_array().unwrap();
    for (i, (c, w)) in calls.iter().zip(want).enumerate() {
        let got = iv_json(h.after_tool(c[0].as_str().unwrap(), &obj(&c[1]), c[2].as_str().unwrap()), true);
        if i == 17 {
            // H2: the second identical timeout (30.0 s vs 31 s) now counts as the same error and gets the hint
            assert!(w.is_null());
            assert_eq!(got[0], "error_hint", "{got}");
            assert!(got[1].as_str().unwrap().contains("the command is too slow"), "{got}");
            continue;
        }
        assert_eq!(got, *w, "call {i}: {c}");
    }
}

#[test]
fn reasoning_and_repetition_match_python() {
    let g = golden();
    let s = Arc::new(settings());
    let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", None));
    let texts = g["reasoning_windows"]["texts"].as_array().unwrap();
    let want = g["reasoning_windows"]["out"].as_array().unwrap();
    for (i, (t, w)) in texts.iter().zip(want).enumerate() {
        let got = h.on_reasoning_chunk(t.as_str().unwrap());
        if i == 6 {
            // H1: a window of indented code is structured text, not a stalled thought (Python: true)
            assert_eq!(*w, json!(true));
            assert!(!got);
            continue;
        }
        assert_eq!(json!(got), *w, "window {i}");
    }
    for (k, v) in g["repetition"].as_object().unwrap() {
        let mut d = RepetitionDetector::new();
        let hits: Vec<bool> = v["chunks"].as_array().unwrap().iter().map(|c| d.feed(c.as_str().unwrap())).collect();
        let first = hits.iter().position(|x| *x).map(|i| i as i64).unwrap_or(-1);
        assert_eq!(json!(first), v["first_hit"], "{k}");
        assert_eq!(json!(d.hit), v["hit"], "{k}");
    }
}

#[test]
fn fixes_pieces_match_python() {
    let g = golden();
    let s = Arc::new(settings());
    let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", None));
    let u = [h.add_usage(1000, 200, 800), h.add_usage(500, 50, 0), h.add_usage(100, 10, 500), h.s.tokens];
    assert_eq!(json!(u), g["add_usage"]);
    let mut tn = TimeNotes::new();
    let got: Vec<Value> = [10.0, 55.0, 60.0, 80.0, 95.0, 99.0].iter().map(|w| json!(tn.due(*w, 100.0))).collect();
    assert_eq!(json!(got), g["time_notes"]);
    let mut tn = TimeNotes::new();
    let got: Vec<Value> = [190.0, 199.0].iter().map(|w| json!(tn.due(*w, 200.0))).collect();
    assert_eq!(json!(got), g["time_notes_jump"]);

    let mut a = NoteArbiter::new();
    a.offer("time_90", "T", false);
    a.offer("loop_warn", "L", false);
    a.offer("completion_gate", "G", false);
    a.offer("other", "O", true);
    let mut log = vec![];
    for _ in 0..4 {
        let (got, dfr) = a.take();
        let mut row: Vec<Value> = got.iter().map(|o| json!([o.name, o.note, o.prio, o.force, o.age, o.seq])).collect();
        row.push(json!(dfr));
        log.push(Value::Array(row));
    }
    assert_eq!(json!({"log": log, "dropped": a.dropped, "deferred": a.deferred}), g["arbiter"]);

    let dir = std::env::temp_dir().join(format!("arc-gate-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut el = EpisodeLog::new("s1", Some(&dir), "", true);
    let mut gate = CompletionGate::new();
    let mut fx = s.fixes.clone();
    fx.gate_max_rejections = 3;
    let mut res = vec![json!(gate.check(&el, &fx, "make a csv", false, false, 3))];
    el.add(1, "read", &obj(&json!({"path": "/work/in.txt"})), "line1\nline2   spaced");
    el.add(2, "write", &obj(&json!({"path": "/work/out.csv", "content": "a,b"})), "wrote 3 bytes");
    res.push(json!(gate.check(&el, &fx, "make a csv", false, false, 3)));
    el.add(3, "bash", &obj(&json!({"cmd": "python3 -c 'import csv'"})), "[exit 0 in 0.1s]\nok");
    res.push(json!(gate.check(&el, &fx, &"make a csv ".repeat(200), false, false, 3)));
    res.push(json!(gate.check(&el, &fx, "make a csv", false, false, 3)));
    res.push(json!(gate.check(&el, &fx, "make a csv", true, false, 3)));
    let want = &g["gate"];
    assert_eq!(json!(res), want["res"]);
    assert_eq!(json!(gate.rejections), want["rejections"]);
    assert_eq!(json!(gate.history), want["history"]);
    assert_eq!(json!(el.notes_tail(2)), want["notes_tail"]);
    assert_eq!(json!(el.evidence(2)), want["evidence"]);
    assert_eq!(json!(EpisodeLog::line(&el.events[0])), want["line"]);
    assert_eq!(json!(el.tool_calls()), want["tool_calls"]);

    let rec = |o: &[i64], u: &[i64], s: &[i64]| ScanRec { ocr: o.iter().copied().collect(), unclear: u.iter().copied().collect(),
                                                          seen: s.iter().copied().collect() };
    let scan = vec![("/work/a.pdf".to_string(), rec(&[1, 2, 3, 5], &[2, 5], &[2])), ("/work/b.pdf".to_string(), rec(&[1, 2], &[], &[]))];
    let run: BTreeSet<String> = ["/work/a.pdf".to_string()].into();
    let got = [scan_check(&scan, "done", &run), scan_check(&scan, "I verified every entry against the page images.", &BTreeSet::new()),
               scan_check(&scan, "done", &BTreeSet::new()),
               scan_check(&[("/work/b.pdf".to_string(), rec(&[1], &[], &[1]))], "checked the images", &BTreeSet::new())];
    assert_eq!(json!(got), g["scan_check"]);
    let _ = BTreeMap::<String, i64>::new();
}

#[tokio::test]
async fn command_hooks_match_python() {
    let g = golden();
    let cfg: BTreeMap<String, Vec<Value>> = serde_json::from_value(g["command_hooks"]["config"].clone()).unwrap();
    let tmp = std::env::temp_dir().join(format!("arc-hooks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let mut ch = CommandHooks::new(cfg, "s1", &tmp.display().to_string(), "t.jsonl", &tmp.join("data").display().to_string());
    for (key, want) in g["command_hooks"]["runs"].as_object().unwrap() {
        let (ev, tool) = key.split_once(':').unwrap();
        let tool = (tool != "None").then_some(tool);
        let r = ch.run(ev, tool, obj(&json!({"tool_input": {"x": 1}}))).await;
        assert_eq!(json!(r.blocked), want["blocked"], "{key}");
        assert_eq!(json!(r.reason), want["reason"], "{key}");
        assert_eq!(json!(r.context), want["context"], "{key}");
        assert_eq!(json!(r.ask), want["ask"], "{key}");
        assert_eq!(json!(r.ask_reason), want["ask_reason"], "{key}");
        assert_eq!(json!(r.runs), want["runs"], "{key}");
    }
    assert!(tmp.join("data").join("spill").join("s1").join("hook-001-PreToolUse.txt").exists());
    // a hook that outlives its timeout is killed with its children
    let t0 = Instant::now();
    let (code, _, err) = exec_hook("ping -n 30 127.0.0.1 >nul", "", Duration::from_secs(1));
    assert_eq!(code, -1);
    assert!(err.starts_with("hook timed out after 1s"), "{err}");
    assert!(t0.elapsed() < Duration::from_secs(8));
}
