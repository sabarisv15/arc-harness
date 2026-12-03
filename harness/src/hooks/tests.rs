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
    let mut cfg: BTreeMap<String, Vec<Value>> = serde_json::from_value(g["command_hooks"]["config"].clone()).unwrap();
    // The golden fixture was recorded on one Windows workstation (cmd.exe unquoted JSON, `&`, D:/arcnave/.venv python).
    // Translate commands to portable equivalents where needed so every assertion exercises the full hook engine on any OS/CI.
    let mut cmd_map: Vec<(String, String)> = vec![];
    for entries in cfg.values_mut() {
        for entry in entries.iter_mut() {
            if let Some(hooks) = entry.get_mut("hooks").and_then(Value::as_array_mut) {
                for h in hooks.iter_mut() {
                    if let Some(orig) = h.get("command").and_then(Value::as_str).map(String::from) {
                        let mapped = if !cfg!(windows) && orig.starts_with("echo {") {
                            format!("echo '{}'", &orig[5..])
                        } else if !cfg!(windows) && orig.contains("1>&2 & exit") {
                            orig.replace("1>&2 & exit", "1>&2; exit")
                        } else if orig.contains("D:/arcnave/.venv/Scripts/python.exe")
                            && (!cfg!(windows) || !std::path::Path::new("D:/arcnave/.venv/Scripts/python.exe").is_file())
                        {
                            let py = if cfg!(windows) { "python" } else { "python3" };
                            orig.replace("\"D:/arcnave/.venv/Scripts/python.exe\"", py)
                        } else {
                            orig.clone()
                        };
                        if mapped != orig {
                            cmd_map.push((mapped.clone(), orig));
                            h["command"] = json!(mapped);
                        }
                    }
                }
            }
        }
    }
    let tmp = std::env::temp_dir().join(format!("arc-hooks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let ch = CommandHooks::new(cfg, "s1", &tmp.display().to_string(), "t.jsonl", &tmp.join("data").display().to_string());
    for (key, want) in g["command_hooks"]["runs"].as_object().unwrap() {
        let (ev, tool) = key.split_once(':').unwrap();
        let tool = (tool != "None").then_some(tool);
        let r = ch.run(ev, tool, obj(&json!({"tool_input": {"x": 1}}))).await;
        assert_eq!(json!(r.blocked), want["blocked"], "{key}");
        assert_eq!(json!(r.reason), want["reason"], "{key}");
        assert_eq!(json!(r.context), want["context"], "{key}");
        assert_eq!(json!(r.ask), want["ask"], "{key}");
        assert_eq!(json!(r.ask_reason), want["ask_reason"], "{key}");
        let mut runs = json!(r.runs);
        if !cmd_map.is_empty() {
            if let Some(arr) = runs.as_array_mut() {
                for rec in arr.iter_mut() {
                    if let Some(c) = rec.get("command").and_then(Value::as_str).map(String::from) {
                        if let Some((_, orig)) = cmd_map.iter().find(|(p, _)| *p == c) {
                            rec["command"] = json!(orig);
                        }
                    }
                }
            }
        }
        assert_eq!(runs, want["runs"], "{key}");
    }
    assert!(tmp.join("data").join("spill").join("s1").join("hook-001-PreToolUse.txt").exists());
    // a hook that outlives its timeout is killed with its children
    let t0 = Instant::now();
    let slow_cmd = if cfg!(windows) { "ping -n 30 127.0.0.1 >nul" } else { "sleep 30" };
    let (code, _, err) = exec_hook(slow_cmd, "", Duration::from_secs(1));
    assert_eq!(code, -1);
    assert!(err.starts_with("hook timed out after 1s"), "{err}");
    assert!(t0.elapsed() < Duration::from_secs(8));
}

#[test]
fn token_countdown_is_opt_in() {
    // P0-A W050-5 / GH1-20-77: no countdown note unless budget.token_countdown is on
    let mut s = settings();
    s.budget.max_wall_s = 0;
    s.budget.max_steps = 0;
    s.budget.max_total_tokens = 1000;
    s.budget.budget_reminder_interval = 0.0;
    let s0 = Arc::new(s.clone());
    let mut h = Hooks::new(s0.clone(), HookState::new(&s0, "standard", None));
    h.add_tokens(100);
    assert!(h.before_step().is_none());
    h.add_tokens(100);
    assert!(h.before_step().is_none());
    s.budget.token_countdown = true;
    let s1 = Arc::new(s);
    let mut h = Hooks::new(s1.clone(), HookState::new(&s1, "standard", None));
    h.add_tokens(100);
    assert!(h.before_step().is_none(), "no countdown before the first step's spend is known");
    h.add_tokens(200);
    let iv = h.before_step().expect("countdown");
    assert_eq!(iv.name, "budget_countdown");
    assert!(iv.note.contains("about 700 of 1000"), "{}", iv.note);
}

/// W005-35, CC2-24-208: a command hook does not see the harness's ARCNAVE_* / BRIDGE_* variables or the credentials
/// deny variables; the safety screen (exec_hook) keeps its ARCNAVE_SAFETY_* settings.
#[test]
fn command_hook_env_is_scrubbed() {
    std::env::set_var("ARCNAVE_HOOK_SCRUB_T", "secret-a");
    std::env::set_var("BRIDGE_HOOK_SCRUB_T", "secret-b");
    std::env::set_var("ARC_HOOK_DENY_T", "secret-c");
    std::env::set_var("ARC_HOOK_KEEP_T", "kept");
    let cmd = if cfg!(windows) {
        "echo %ARCNAVE_HOOK_SCRUB_T% %BRIDGE_HOOK_SCRUB_T% %ARC_HOOK_DENY_T% %ARC_HOOK_KEEP_T%"
    } else {
        "echo $ARCNAVE_HOOK_SCRUB_T $BRIDGE_HOOK_SCRUB_T $ARC_HOOK_DENY_T $ARC_HOOK_KEEP_T"
    };
    let (code, out, _) = exec_hook_in(cmd, "", Duration::from_secs(10), None, &["ARC_HOOK_DENY_T".to_string()]);
    assert_eq!(code, 0);
    assert!(!out.contains("secret") && out.contains("kept"), "{out}");
    let (_, out, _) = exec_hook(cmd, "", Duration::from_secs(10));
    assert!(out.contains("secret-a"), "the safety screen keeps the full environment: {out}");
}

// ---------------------------------------------------------------- 2026-11-28 hook behaviours (rule ids per test)
fn hk_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("arc-hk-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn hk_of(dir: &std::path::Path, entries: &[(&str, Option<&str>, Vec<Value>)]) -> CommandHooks {
    let mut cfg: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (ev, m, hs) in entries {
        let mut e = json!({"hooks": hs});
        if let Some(m) = m {
            e["matcher"] = json!(m);
        }
        cfg.entry(ev.to_string()).or_default().push(e);
    }
    let sid = format!("hk-{}", dir.file_name().unwrap().to_string_lossy());
    CommandHooks::new(cfg, &sid, &dir.display().to_string(), "t.jsonl", &dir.join("data").display().to_string())
}

fn hc(c: &str) -> Value {
    json!({"type": "command", "command": c})
}

fn tool_in() -> Map<String, Value> {
    obj(&json!({"tool_input": {"cmd": "ls"}, "tool_use_id": "c1"}))
}

/// CC2-08-111, CC2-09-26, CC2-08-115, CC2-08-532, W004-35, W005-4, W033-21, W005-3, CC2-08-113
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hook_failures_give_user_notices() {
    let d = hk_dir("notice");
    let sep = if cfg!(windows) { "&" } else { ";" };
    // other exit code, plain stdout: "Failed with non-blocking status code: <first stderr line>"
    let h = hk_of(&d, &[("PreToolUse", None, vec![hc(&format!("echo something broke 1>&2 {sep} exit 1"))])]);
    let r = h.run("PreToolUse", Some("bash"), tool_in()).await;
    assert!(!r.blocked && r.failed, "{r:?}");
    assert_eq!(r.notices, vec!["PreToolUse:bash hook error: Failed with non-blocking status code: something broke".to_string()]);
    assert!(crate::events::bus().history(&h.session_id).iter().any(|e| e["type"] == "hook_message" && e["kind"] == "error"));
    // exit 0 with unparsable JSON: the notice carries the parse message
    let h = hk_of(&d, &[("PostToolUse", None, vec![hc("echo {bad}")])]);
    let r = h.run("PostToolUse", Some("bash"), tool_in()).await;
    assert!(r.failed && r.notices.len() == 1 && r.notices[0].starts_with("PostToolUse:bash hook error: Hook output is not valid JSON: "), "{r:?}");
    // UserPromptSubmit timeout: cancelled, output discarded, the prompt goes on; the notice names hook and timeout
    let (slow, slow_prefix) = if cfg!(windows) {
        ("ping -n 5 127.0.0.1 >nul & echo late", "UserPromptSubmit hook error: Hook \"ping")
    } else {
        ("sleep 5; echo late", "UserPromptSubmit hook error: Hook \"sleep")
    };
    let mut t = hc(slow);
    t["timeout"] = json!(1);
    let h = hk_of(&d, &[("UserPromptSubmit", None, vec![t])]);
    let r = h.run("UserPromptSubmit", None, obj(&json!({"prompt": "hi"}))).await;
    assert!(!r.blocked && r.context.is_empty() && r.timed_out, "{r:?}");
    assert!(r.notices[0].starts_with(slow_prefix) && r.notices[0].contains("did not respond before its timeout (1s)"), "{r:?}");
    // W005-3: PreToolUse exit 127 - the check may not have run
    let h = hk_of(&d, &[("PreToolUse", None, vec![hc(&format!("echo not found 1>&2 {sep} exit 127"))])]);
    let r = h.run("PreToolUse", Some("bash"), tool_in()).await;
    assert!(!r.blocked && r.runs[0]["failed"].as_str().unwrap().contains("may not have run"), "{r:?}");
    assert!(r.notices[0].contains("not found") && r.notices[0].contains("may not have run"), "{r:?}");
    // CC2-08-113: Stop exit 2, empty stdout, missing-file stderr: non-blocking
    let h = hk_of(&d, &[("Stop", None, vec![hc(&format!("echo /bin/sh: x.sh: No such file or directory 1>&2 {sep} exit 2"))])]);
    let r = h.run("Stop", None, Map::new()).await;
    assert!(!r.blocked && r.failed, "{r:?}");
    assert_eq!(r.notices, vec!["Stop hook error: Failed with non-blocking status code: /bin/sh: x.sh: No such file or directory".to_string()]);
    // ... but another Stop exit 2 still blocks
    let h = hk_of(&d, &[("Stop", None, vec![hc(&format!("echo keep going 1>&2 {sep} exit 2"))])]);
    assert!(h.run("Stop", None, Map::new()).await.blocked);
}

/// SDK-23-57: a PreToolUse timeout blocks the call unless another hook denied
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pretooluse_timeout_blocks_the_call() {
    let d = hk_dir("pto");
    let mut slow = hc(if cfg!(windows) { "ping -n 5 127.0.0.1 >nul" } else { "sleep 5" });
    slow["timeout"] = json!(1);
    let allow = hc(if cfg!(windows) {
        "echo {\"hookSpecificOutput\": {\"permissionDecision\": \"allow\"}}"
    } else {
        "echo '{\"hookSpecificOutput\": {\"permissionDecision\": \"allow\"}}'"
    });
    let h = hk_of(&d, &[("PreToolUse", None, vec![slow.clone(), allow])]);
    let r = h.run("PreToolUse", Some("bash"), tool_in()).await;
    assert!(r.blocked && !r.allow && r.reason.contains("did not respond before its timeout (1s)"), "{r:?}");
    let deny = hc(if cfg!(windows) {
        "echo {\"hookSpecificOutput\": {\"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"no\"}}"
    } else {
        "echo '{\"hookSpecificOutput\": {\"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"no\"}}'"
    });
    let h = hk_of(&d, &[("PreToolUse", None, vec![slow, deny])]);
    let r = h.run("PreToolUse", Some("bash"), tool_in()).await;
    assert!(r.blocked && r.reason == "no", "{r:?}");
}

/// CC2-09-18 dedupe, LOG-01-062 prompt timeout floor, LOG-01-311 once, SDK-30-186 effort
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dedupe_once_effort_and_prompt_floor() {
    let d = hk_dir("dedupe");
    let h = hk_of(&d, &[("PreToolUse", Some("bash"), vec![hc("exit 0")]), ("PreToolUse", None, vec![hc("exit 0"), hc("exit 0 ")])]);
    assert_eq!(h.commands("PreToolUse", Some("bash")).len(), 2, "identical handlers run once");
    let mut a1 = hc("cmd");
    a1["args"] = json!(["/C", "exit", "0"]);
    let mut a2 = hc("cmd");
    a2["args"] = json!(["/C", "exit", "1"]);
    let h = hk_of(&d, &[("PreToolUse", None, vec![a1.clone(), a1, a2])]);
    assert_eq!(h.commands("PreToolUse", Some("bash")).len(), 2);
    let ho = |v: Value| v.as_object().cloned().unwrap();
    assert_eq!(handler_timeout("PreToolUse", &ho(json!({"type": "prompt", "prompt": "x", "timeout": 0.2}))), 1.0);
    assert_eq!(handler_timeout("PreToolUse", &ho(json!({"type": "command", "command": "x", "timeout": 0.2}))), 0.2);
    // once: removed after a success; a failing once handler stays
    let mut ok = hc("echo ran");
    ok["once"] = json!(true);
    let mut bad = hc("exit 1");
    bad["once"] = json!(true);
    let h = hk_of(&d, &[("UserPromptSubmit", None, vec![ok, bad])]);
    let p = || obj(&json!({"prompt": "hi"}));
    assert_eq!(h.run("UserPromptSubmit", None, p()).await.runs.len(), 2);
    let r = h.run("UserPromptSubmit", None, p()).await;
    assert!(r.runs.len() == 1 && r.runs[0]["command"] == "exit 1", "{r:?}");
    // effort {level}
    assert!(h.payload("PreToolUse", Some("bash"), Map::new()).get("effort").is_none());
    h.set_effort("high");
    assert_eq!(h.payload("PreToolUse", Some("bash"), Map::new())["effort"], json!({"level": "high"}));
}

/// CC2-08-63, CC2-08-67, LOG2E-W20-04: exec form spawns `command` with `args`, no shell
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn exec_form_hooks() {
    let d = hk_dir("exec");
    let mut e = hc(if cfg!(windows) { "cmd" } else { "/bin/sh" });
    e["args"] = if cfg!(windows) { json!(["/C", "exit", "3"]) } else { json!(["-c", "exit 3"]) };
    let h = hk_of(&d, &[("PreToolUse", None, vec![e])]);
    let r = h.run("PreToolUse", Some("bash"), tool_in()).await;
    assert_eq!(r.runs[0]["exit"], 3, "{r:?}");
    // placeholders are substituted into each argument as a plain string
    let mut e = hc(if cfg!(windows) { "cmd" } else { "echo" });
    e["args"] = if cfg!(windows) { json!(["/C", "echo", "${CLAUDE_PROJECT_DIR}"]) } else { json!(["${CLAUDE_PROJECT_DIR}"]) };
    let h = hk_of(&d, &[("UserPromptSubmit", None, vec![e])]);
    let r = h.run("UserPromptSubmit", None, obj(&json!({"prompt": "hi"}))).await;
    assert_eq!(r.context, vec![d.display().to_string()], "{r:?}");
    // an executable that is not on PATH: exit 127, the check may not have run (W005-3)
    let mut e = hc("arc-no-such-exe-xyz");
    e["args"] = json!([]);
    let h = hk_of(&d, &[("PreToolUse", None, vec![e])]);
    let r = h.run("PreToolUse", Some("bash"), tool_in()).await;
    assert!(r.runs[0]["exit"] == 127 && !r.blocked && r.notices[0].contains("may not have run"), "{r:?}");
}

/// CC2-08-64, GH2-22-20 asyncRewake; LOG-01-D028 close kills pending async hooks
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn async_rewake_and_close() {
    let d = hk_dir("rewake");
    let mut a = hc(if cfg!(windows) { "echo rewake finding 1>&2 & exit 2" } else { "echo rewake finding 1>&2; exit 2" });
    a["asyncRewake"] = json!(true);
    let h = hk_of(&d, &[("PostToolUse", None, vec![a])]);
    let r = h.run("PostToolUse", Some("bash"), tool_in()).await;
    assert!(!r.blocked && r.runs[0]["async"] == true);
    let mut got = vec![];
    for _ in 0..100 {
        got.extend(h.take_async());
        if !got.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(got, vec![("PostToolUse".to_string(), "rewake finding".to_string())]);
    let mut a = hc(if cfg!(windows) { "ping -n 3 127.0.0.1 >nul & echo late 1>&2 & exit 2" } else { "sleep 2; echo late 1>&2; exit 2" });
    a["asyncRewake"] = json!(true);
    let h = hk_of(&d, &[("PostToolUse", None, vec![a])]);
    let _ = h.run("PostToolUse", Some("bash"), tool_in()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    h.close();
    tokio::time::sleep(Duration::from_millis(3000)).await;
    assert!(h.take_async().is_empty(), "a closed session's async hook was killed before it reported");
}

/// W023-25: the user's stop kills a running hook's process tree
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn interrupt_kills_running_hooks() {
    let d = hk_dir("intr");
    let h = Arc::new(hk_of(&d, &[("PreToolUse", None, vec![hc(if cfg!(windows) { "ping -n 30 127.0.0.1 >nul" } else { "sleep 30" })])]));
    let h2 = h.clone();
    let t0 = Instant::now();
    let j = tokio::spawn(async move { h2.run("PreToolUse", Some("bash"), tool_in()).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    h.interrupt();
    let r = j.await.unwrap();
    assert!(t0.elapsed() < Duration::from_secs(10), "killed, not waited for");
    assert!(!r.blocked && !r.failed && r.runs[0]["cancelled"] == true && r.notices.is_empty(), "{r:?}");
    // a hook started after the stop runs normally
    let h = hk_of(&d, &[("PreToolUse", None, vec![hc("exit 0")])]);
    h.interrupt();
    assert_eq!(h.run("PreToolUse", Some("bash"), tool_in()).await.runs[0]["exit"], 0);
}
