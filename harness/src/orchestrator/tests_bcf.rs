//! The 2026-11-17 budget fixes with fixes.budget_context_fixes on, against a scripted model that also records each
//! request body: new-token counting (A2), the subagent headroom gate (A1), the forced final after the budget stop
//! (bug t_9a4bc496bd + A3), the incomplete notice (A4) and the stop reason given to the parent (A7).
use super::tests::sse_for;
use super::*;
use crate::approvals::Mode;
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

type Bodies = Arc<Mutex<Vec<String>>>;

async fn stub_rec(replies: Vec<Value>) -> (String, Bodies) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let bodies: Bodies = Arc::new(Mutex::new(vec![]));
    let b2 = bodies.clone();
    let replies = Arc::new(replies);
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let (bodies, replies) = (b2.clone(), replies.clone());
            tokio::spawn(async move {
                let (mut buf, mut tmp) = (vec![], [0u8; 65536]);
                let mut body_at = 0;
                loop {
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        body_at = i + 4;
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                }
                let t = String::from_utf8_lossy(&buf).into_owned();
                let resp = if t.lines().next().unwrap_or("").contains("/chat/completions") {
                    let k = {
                        let mut g = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        g.push(t[body_at.min(t.len())..].to_string());
                        g.len()
                    };
                    let r = replies.get(k - 1).cloned().unwrap_or_else(|| json!({"content": "(no more scripted replies)"}));
                    let body = sse_for(&r, k);
                    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
                } else {
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string()
                };
                let _ = s.write_all(resp.as_bytes()).await;
                let _ = s.shutdown().await;
            });
        }
    });
    (base, bodies)
}

fn settings(tag: &str, url: &str) -> (Settings, std::path::PathBuf) {
    std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
    let base = std::env::temp_dir().join(format!("arc-bcf-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let mut s = Settings::default();
    s.paths.data_dir = base.join("data").display().to_string();
    s.paths.trajectories_dir = base.join("data").join("trajectories").display().to_string();
    s.paths.workspaces_dir = base.join("data").join("workspaces").display().to_string();
    s.paths.memory_dir = base.join("data").join("memory").display().to_string();
    s.paths.skills_dir = base.join("noskills").display().to_string();
    s.sandbox.backend = "unsafe".into();
    s.llm.max_model_len = 128000;
    s.llm.max_retries = 0;
    s.llm.base_url = url.into();
    s.fixes.budget_context_fixes = true;
    s.workspace_files = false;
    std::fs::create_dir_all(base.join("work")).unwrap();
    (s, base)
}

/// Chat t_3a1359e77d (2026-11-17): in the WSL sandbox a script that opened the scratch folder by its Windows name
/// failed. With the fixes on and bash in WSL the environment names the bash path as the one to use; otherwise the
/// line is Python's, word for word.
#[test]
fn scratch_folder_is_named_by_its_bash_path_in_the_wsl_sandbox() {
    let (win, bash) = (r"D:\work\chat1", "/d/work/chat1");
    let (sc, sc_bash) = (r"C:\Users\u\AppData\Local\Temp\arcnave\t_1-g0\scratchpad", "/c/Users/u/AppData/Local/Temp/arcnave/t_1-g0/scratchpad");
    let wsl = native_env_line(true, win, bash, sc, sc_bash);
    assert!(wsl.contains(&format!("Your scratch folder for this chat: {sc_bash}\n")), "{wsl}");
    assert!(wsl.contains(&format!("Its Windows name ({sc}) does not open inside bash")), "{wsl}");
    assert!(wsl.contains(win) && wsl.contains(&format!("(in bash: {bash})")));
    assert!(!wsl.contains("Git Bash") && !wsl.contains("Windows Python") && !wsl.contains('{'), "{wsl}");
    let native = native_env_line(false, win, bash, sc, sc_bash);
    assert_eq!(native, pyfmt(py("prompts.NATIVE_WORKSPACE_LINE"), &[("win", win.into()), ("bash", bash.into()), ("scratch", sc.into()),
                                                                    ("scratch_bash", sc_bash.into())]));
    assert!(native.contains(&format!("Your scratch folder for this chat: {sc} (in Git Bash: {sc_bash})")));
}

#[test]
fn a2_budget_counts_only_new_tokens() {
    let mut s = Settings::default();
    s.fixes.budget_context_fixes = true;
    let s = Arc::new(s);
    let mut h = Hooks::new(s.clone(), HookState::new(&s, "standard", None));
    // first call of a message: what the server had not cached (here 1,000 of 9,000 new) + the output
    assert_eq!(h.add_usage(9_000, 200, 8_000), 1_200);
    // next call: history re-sent (9,200 seen) + a 300-token tool result + 50 output
    assert_eq!(h.add_usage(9_500, 50, 9_200), 350);
    // a cache miss does not charge the re-sent history again
    assert_eq!(h.add_usage(9_700, 50, 0), 200);
    // after a compaction the prompt shrinks: only the output counts
    assert_eq!(h.add_usage(3_000, 40, 0), 40);
    assert_eq!(h.s.tokens, 1_790);
    // the old weighting with the switch off
    let s0 = Arc::new(Settings::default());
    let mut h0 = Hooks::new(s0.clone(), HookState::new(&s0, "standard", None));
    assert_eq!(h0.add_usage(9_000, 200, 8_000), 200 + 1_000 + 800);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a1_subagent_refused_when_spend_plus_running_plus_expected_passes_the_cap() {
    let (url, bodies) = stub_rec(vec![]).await;
    let (mut s, base) = settings("a1", &url);
    s.budget.max_total_tokens = 300_000;
    s.budget.subagent_spend_estimate_tokens = 115_000;
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
    let orch = Orchestrator::new(o).await.unwrap();
    // 100K spent + 115K already set aside for a running subagent + 115K expected > 300K
    orch.spent.store(100_000, Ordering::SeqCst);
    orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).subagent_reserved = 115_000;
    let r = orch.tools.call("run_subagent", &orch.tctx, json!({"kind": "research", "task": "find x", "output_file": "/work/x.md"})).await;
    assert!(r.starts_with("[error] Not started: the budget has room for no more subagents"), "{r}");
    // the measured mean of finished subagents replaces the estimate: 2 x 20K -> 20K expected, fits
    {
        let mut st = orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        st.subagent_spends = vec![20_000, 20_000];
    }
    let r = orch.tools.call("run_subagent", &orch.tctx, json!({"kind": "research", "task": "find x", "output_file": "/work/x.md"})).await;
    assert!(!r.contains("Not started"), "{r}");
    assert_eq!(orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).subagent_reserved, 115_000, "its reservation was given back");
    assert!(!bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty(), "the subagent ran");
    let brief = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner)[0].clone();
    assert!(brief.contains("Effort budget: about 10-15 tool calls"), "A5 effort budget in the brief");
}

/// B2 (chat t_ebaf9f5602, 2026-11-22): one NEET subagent ran 116 steps and spent ~294K of the shared 600K, so the last
/// part never started. Claude Code subagent `maxTurns`: "Maximum number of agentic turns before the subagent stops. When
/// the subagent reaches the limit, Claude Code returns its output marked as partial" and Claude "can resume it". No
/// extra turn is given (Agent SDK agent loop: without the final text turn the run ends "with no final response").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2_subagent_stops_at_its_turn_cap_and_returns_partial_with_resume() {
    let replies = vec![
        json!({"tool_calls": [["c1", "write", {"path": "/work/a.txt", "content": "one"}]], "prompt_tokens": 1000, "completion_tokens": 50}),
        json!({"content": "Wrote a.txt; now b.txt.", "tool_calls": [["c2", "write", {"path": "/work/b.txt", "content": "two"}]],
               "prompt_tokens": 1100, "completion_tokens": 50}),
        json!({"content": "should never be asked for", "prompt_tokens": 1200, "completion_tokens": 20}),
    ];
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings("b2", &url);
    s.budget.max_steps = 0; // the main chat stays uncapped
    s.budget.max_wall_s = 0;
    s.budget.subagent_max_steps = 2;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
        e.max_steps = 0;
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    o.tools = Some(Arc::new(crate::subagents::registry_with_subagents()));
    let orch = Orchestrator::new(o).await.unwrap();
    assert_eq!(orch.max_turns, 0, "the parent has no turn cap");
    let r = orch.tools.call("run_subagent", &orch.tctx,
                            json!({"kind": "general", "task": "write a.txt, b.txt and c.txt", "output_file": "/work/out.md"})).await;
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(b.len(), 2, "exactly 2 turns, no extra final turn: {r}");
    assert!(!b.iter().any(|x| x.contains("Only write and edit remain")), "no budget stop note");
    assert!(std::fs::read_to_string(base.join("work").join("b.txt")).is_ok(), "the second turn's tool call ran");
    assert!(r.contains("stopped by its turn limit") && r.contains("after 2 steps"), "{r}");
    assert!(r.contains("PARTIAL result, the task is not finished") && r.contains("resume='"), "{r}");
    assert!(r.contains("Wrote a.txt; now b.txt."), "its output so far is returned: {r}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn budget_stop_final_note_then_tools_dropped_after_an_empty_forced_final() {
    // t_9a4bc496bd: budget passed -> one write step -> forced final; the VM returned "\n\n" under tool_choice none
    let replies = vec![
        json!({"tool_calls": [["c1", "write", {"path": "/work/a.txt", "content": "one"}]], "prompt_tokens": 1000, "completion_tokens": 50}),
        json!({"tool_calls": [["c2", "write", {"path": "/work/b.txt", "content": "two"}]], "prompt_tokens": 1100, "completion_tokens": 50}),
        json!({"content": "\n\n", "prompt_tokens": 1200, "completion_tokens": 2}),
        json!({"content": "Here is what I found: a.txt and b.txt are written.", "prompt_tokens": 1300, "completion_tokens": 20}),
    ];
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings("final", &url);
    s.budget.max_total_tokens = 1_000; // the first call (1,000 new + 50 out) passes it
    s.budget.max_steps = 0;
    s.budget.max_wall_s = 0;
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run("write a.txt and b.txt").await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(b.len(), 4, "write, write-only step, empty forced final, retry");
    assert!(b[1].contains("Only write and edit remain"), "write-only step gets the stop note");
    assert!(b[2].contains("no tools remain") && !b[2].contains("Only write and edit remain"), "forced final gets the final note");
    assert!(b[2].contains("\"tool_choice\":\"none\""), "first forced final keeps tools (cache) with tool_choice none");
    assert!(!b[3].contains("\"tools\"") && !b[3].contains("tool_choice"), "after the empty reply the tools are removed");
    assert!(r.final_text.starts_with("Here is what I found"), "{}", r.final_text);
    assert!(r.final_text.contains("[Incomplete: the work stopped before it was finished (the token budget for this message ran out)"),
            "A4 notice: {}", r.final_text);
    assert_eq!(r.stopped_by, "budget_stop");
    assert!(std::fs::read_to_string(base.join("work").join("b.txt")).is_ok(), "the write-only step ran");
}

// ------------------------------------------------------------------------------------------------ /goal
// Claude Code "Keep Claude working toward a goal": opt-in; a separate model call after each turn judges the
// condition against the conversation; not yet met -> its reason is the next instruction; met / impossible -> cleared.

async fn goal_orch(tag: &str, replies: Vec<Value>, session: Option<&str>) -> (Orchestrator, Bodies, std::path::PathBuf) {
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings(tag, &url);
    s.budget.max_steps = 0;
    s.budget.max_wall_s = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false; // as in the desktop app: no plan call before the first step
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    o.session_id = session.map(String::from);
    (Orchestrator::new(o).await.unwrap(), bodies, base)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_goal_means_no_check_and_no_extra_model_call() {
    let (mut orch, bodies, _) = goal_orch("goal0", vec![json!({"content": "Hello!", "prompt_tokens": 100, "completion_tokens": 5})], None).await;
    let r = orch.run("hi").await.unwrap();
    assert_eq!(bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), 1, "a chat without /goal is one model call for a greeting");
    assert_eq!(r.final_text, "Hello!");
    assert!(orch.goal.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn goal_not_met_continues_with_the_reason_and_met_clears_it() {
    let replies = vec![
        json!({"content": "It is done.", "prompt_tokens": 1000, "completion_tokens": 10}),
        json!({"content": "{\"ok\": false, \"reason\": \"no tool result shows a.txt was written\"}", "prompt_tokens": 1100, "completion_tokens": 20}),
        json!({"tool_calls": [["c1", "write", {"path": "/work/a.txt", "content": "one"}]], "prompt_tokens": 1200, "completion_tokens": 30}),
        json!({"content": "Wrote a.txt with the text one.", "prompt_tokens": 1300, "completion_tokens": 10}),
        json!({"content": "```json\n{\"ok\": true, \"reason\": \"the write result shows a.txt\"}\n```", "prompt_tokens": 1400, "completion_tokens": 20}),
    ];
    let (mut orch, bodies, base) = goal_orch("goal1", replies, None).await;
    let cond = "a.txt exists and holds the text one";
    assert_eq!(orch.goal_command(&crate::goal::GoalCmd::Set(cond.into())), None, "setting a goal has no fixed reply: the turn starts");
    assert!(orch.goal_command(&crate::goal::GoalCmd::Status).unwrap().starts_with(&format!("Goal active: {cond}")));
    let r = orch.run(&crate::goal::directive(cond)).await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(b.len(), 5, "answer, check, tool step, answer, check");
    // the check: the conversation so far + the question, tools refused, nothing of it kept in the chat
    assert!(b[1].contains("[Goal check.") && b[1].contains("<goal>\\na.txt exists and holds the text one\\n</goal>"), "{}", &b[1][b[1].len().saturating_sub(900)..]);
    assert!(b[1].contains("It is done.") && b[1].contains("\"tool_choice\":\"none\""));
    assert!(!b[2].contains("[Goal check."), "the check question is not stored in the conversation");
    // not yet met: the reason is the next instruction
    assert!(b[2].contains("[Goal not met yet] no tool result shows a.txt was written"), "{}", &b[2][b[2].len().saturating_sub(700)..]);
    assert!(b[2].contains("\"tool_choice\":\"auto\""), "the continued turn is an ordinary step");
    assert!(std::fs::read_to_string(base.join("work").join("a.txt")).is_ok());
    // met: cleared, and the verdict is a line after the answer; the evaluator's JSON is not part of the answer
    assert_eq!(r.final_text, "Wrote a.txt with the text one.\n\n[Goal met: the write result shows a.txt]");
    assert_eq!(r.stopped_by, "final");
    assert!(orch.goal.is_none());
    let (how, g) = orch.goal_last.clone().unwrap();
    assert_eq!((how.as_str(), g.turns, g.condition.as_str()), ("met", 2, cond));
    assert!(orch.goal_command(&crate::goal::GoalCmd::Status).unwrap().contains("The last goal was met after 2 turn(s)"));
    assert_eq!(orch.goal_command(&crate::goal::GoalCmd::Clear).unwrap(), "No goal set");
    // the next message of the chat is not checked any more
    let n = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len();
    let _ = orch.follow_up("thanks").await.unwrap();
    assert_eq!(bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), n + 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn goal_check_retries_without_tools_after_an_empty_verdict_and_impossible_clears() {
    let replies = vec![
        json!({"content": "The file is gone, I cannot do this.", "prompt_tokens": 1000, "completion_tokens": 10}),
        json!({"content": "\n\n", "prompt_tokens": 1100, "completion_tokens": 2}),
        json!({"content": "{\"ok\": false, \"impossible\": true, \"reason\": \"the source file was deleted\"}", "prompt_tokens": 1100, "completion_tokens": 20}),
    ];
    let (mut orch, bodies, _) = goal_orch("goal2", replies, None).await;
    orch.goal_command(&crate::goal::GoalCmd::Set("the report is rebuilt from source.csv".into()));
    let r = orch.run("rebuild the report").await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(b.len(), 3);
    assert!(b[1].contains("\"tools\"") && b[1].contains("\"tool_choice\":\"none\""));
    assert!(!b[2].contains("\"tools\"") && !b[2].contains("tool_choice") && b[2].contains("[Goal check."), "second try sends no tools");
    assert!(r.final_text.ends_with("[Goal cleared: the check judged it impossible: the source file was deleted. Set it again with /goal <condition> if that is wrong.]"), "{}", r.final_text);
    assert!(orch.goal.is_none());
    assert_eq!(orch.goal_last.as_ref().unwrap().0, "impossible");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn goal_stops_after_eight_checks_with_no_tool_use_and_stays_set() {
    let mut replies = vec![];
    for i in 0..9 {
        replies.push(json!({"content": format!("Still done, try {i}."), "prompt_tokens": 1000 + i, "completion_tokens": 5}));
        replies.push(json!({"content": "{\"ok\": false, \"reason\": \"nothing was run\"}", "prompt_tokens": 1000 + i, "completion_tokens": 5}));
    }
    let (mut orch, bodies, _) = goal_orch("goal3", replies, None).await;
    orch.goal_command(&crate::goal::GoalCmd::Set("the tests pass".into()));
    let r = orch.run("make the tests pass").await.unwrap();
    assert_eq!(bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len(), 18, "8 continuations, then the ninth 'not yet' ends the turn");
    assert!(r.final_text.ends_with("[Goal still set: stopped after 8 checks in a row with no tool use. Latest check: nothing was run Send a message to continue, or /goal clear.]"), "{}", r.final_text);
    let g = orch.goal.clone().unwrap();
    assert_eq!((g.turns, g.last_reason.as_str()), (9, "nothing was run"));
    assert_eq!(orch.goal_command(&crate::goal::GoalCmd::Clear).unwrap(), "Goal cleared: the tests pass");
    assert_eq!(orch.goal_last.as_ref().unwrap().0, "cleared");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn goal_is_restored_with_the_chat_and_a_long_condition_is_refused() {
    let (mut orch, _, _) = goal_orch("goal4", vec![json!({"content": "ok"})], Some("t_goalkeep")).await;
    let long = "x".repeat(crate::goal::GOAL_MAX_CHARS + 1);
    let reply = orch.goal_command(&crate::goal::GoalCmd::Set(long)).unwrap();
    assert!(reply.starts_with("The goal was not set: a condition can be up to 4000 characters, this one has 4001."), "{reply}");
    assert!(orch.goal.is_none());
    orch.goal_command(&crate::goal::GoalCmd::Set("sums match the printed totals".into()));
    orch.goal.as_mut().unwrap().turns = 3;
    orch.save_state();
    let s = orch.settings.clone();
    let wd = orch.workdir.clone();
    drop(orch);
    let mut o = OrchOpts::new(s.clone(), &wd);
    o.session_id = Some("t_goalkeep".into());
    let mut again = Orchestrator::new(o).await.unwrap();
    assert!(again.load_state().unwrap());
    let g = again.goal.clone().unwrap();
    assert_eq!((g.condition.as_str(), g.turns), ("sums match the printed totals", 0), "the condition carries over, the count starts again");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn length_cut_under_time_cap_boosts_max_tokens_without_compaction_thrash() {
    // Reproduces the exact bug where time_capped_calls lowered max_tokens below effort.max_tokens
    // on a thinking model, finish_reason="length" arrived with empty content, and length_recovery
    // falsely triggered force_compact 3x until RunErr::Thrash aborted with stopped_by="context_full".
    let replies = vec![
        json!({"reasoning": "thinking deeply...", "content": "", "finish": "length", "prompt_tokens": 8000, "completion_tokens": 2400}),
        json!({"content": "Solved cleanly after boosted retry.", "finish": "stop", "prompt_tokens": 8100, "completion_tokens": 25}),
    ];
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings("lencap", &url);
    s.fixes.time_capped_calls = true;
    s.fixes.truncation_guard = true;
    s.budget.max_wall_s = 120;
    s.budget.max_steps = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run("solve hard problem").await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(r.stopped_by, "final", "must finish cleanly instead of aborting with context_full");
    assert_eq!(r.final_text, "Solved cleanly after boosted retry.");
    assert_eq!(b.len(), 2, "exactly 2 step calls (no compaction summarization calls)");
    let req0: Value = serde_json::from_str(&b[0]).unwrap();
    let req1: Value = serde_json::from_str(&b[1]).unwrap();
    let mt0 = req0["max_tokens"].as_i64().unwrap();
    let mt1 = req1["max_tokens"].as_i64().unwrap();
    assert!(mt0 >= 8048, "time_cap floor must leave room above thinking_budget (got {mt0})");
    assert!(mt1 > mt0, "retry after length truncation with empty content must boost max_tokens and bypass time_cap ({mt0} -> {mt1})");
}

#[test]
fn deadline_margin_scales_proportionally_for_short_deadlines() {
    let d = Settings::default();
    let short = crate::hooks::HookState::new(&d, "standard", Some(120.0));
    assert_eq!(short.max_wall_s, 108.0, "120s deadline keeps 90% (108s) with 12s wrap-up margin");
    let long = crate::hooks::HookState::new(&d, "standard", Some(1000.0));
    assert_eq!(long.max_wall_s, 900.0, "1000s deadline preserves 10% fraction margin");
}

#[test]
fn negative_sampling_omits_temperature_and_top_p_for_provider_defaults() {
    let mut s = Settings::default();
    s.llm.template = "dashscope".into();
    s.llm.model = "deepseek-v4.1-flash-1017".into();
    s.llm.temperature = -1.0;
    s.llm.top_p = -1.0;
    let body = crate::llm::build_request(
        &s,
        "deepseek-v4.1-flash-1017",
        &[json!({"role": "user", "content": "hi"})],
        &crate::llm::RequestOpts::default(),
    );
    assert!(body.get("temperature").is_none(), "negative temperature sentinel must omit temperature: {body}");
    assert!(body.get("top_p").is_none(), "negative top_p sentinel must omit top_p: {body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn soft_budget_stop_allows_bash_verification_on_wrapup_step() {
    let replies = vec![
        json!({"tool_calls": [["c1", "write", {"path": "/work/a.py", "content": "print(42)\n"}]], "prompt_tokens": 1000, "completion_tokens": 50}),
        json!({"tool_calls": [["c2", "bash", {"cmd": "python3 a.py"}]], "prompt_tokens": 1100, "completion_tokens": 30}),
        json!({"content": "Verified output 42.", "prompt_tokens": 1200, "completion_tokens": 20}),
    ];
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings("softbash", &url);
    s.fixes.soft_budget = true;
    s.budget.budget_notes = false;
    s.budget.max_total_tokens = 1_000;
    s.budget.max_steps = 0;
    s.budget.max_wall_s = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run("write and test a.py").await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(b.len(), 3, "write, soft wrap-up bash check, final answer");
    assert!(b[1].contains("quick bash check"), "soft wrap-up note must tell model bash check is allowed");
    assert!(b[2].contains("42"), "bash check must actually execute on soft wrap-up instead of being refused: {}", b[2]);
    assert_eq!(r.stopped_by, "budget_stop");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unsafe_backend_without_work_mount_guards_work_paths_in_bash() {
    if std::path::Path::new("/work").exists() {
        return;
    }
    let replies = vec![
        json!({"tool_calls": [["c1", "bash", {"cmd": "cat /work/a.txt"}]], "prompt_tokens": 500, "completion_tokens": 20}),
        json!({"content": "Switched to relative path.", "prompt_tokens": 600, "completion_tokens": 20}),
    ];
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings("unsafework", &url);
    s.budget.max_steps = 0;
    s.budget.max_wall_s = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run("read a.txt").await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert!(b[1].contains("has no /work mount"), "must return clear /work guard error on unsafe host: {}", b[1]);
    assert_eq!(r.stopped_by, "final");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn proactive_reasoning_cap_recovers_with_partial_reasoning_and_steps_down() {
    // >24,000 chars of non-repeating reasoning (> standard thinking_budget 4000 * 6) with no content or tool calls.
    // The streaming guard must cut proactively, preserve the tail in <partial_reasoning>, step down to low effort,
    // and let the retry emit the final answer cleanly.
    let long_thought: String = (0..1200)
        .map(|i| format!("Step {i} checks prime residue {} with witness {}. ", (i * 37 + 11) % 997, (i * 53 + 7) % 883))
        .collect();
    assert!(long_thought.chars().count() > 25_000);
    let replies = vec![
        json!({"reasoning": long_thought, "content": "", "finish": "stop", "prompt_tokens": 500, "completion_tokens": 7000}),
        json!({"content": "Done concisely after reasoning cap.", "finish": "stop", "prompt_tokens": 900, "completion_tokens": 20}),
    ];
    let (url, bodies) = stub_rec(replies).await;
    let (mut s, base) = settings("rcap", &url);
    s.llm.template = "dashscope".into();
    s.llm.model = "deepseek-v4.1-flash-1017".into();
    s.fixes.medium_effort = false;
    s.budget.max_steps = 0;
    s.budget.max_wall_s = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let r = orch.run("solve hard math").await.unwrap();
    let b = bodies.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    assert_eq!(r.stopped_by, "final");
    assert_eq!(r.final_text, "Done concisely after reasoning cap.");
    assert_eq!(b.len(), 2, "must trigger proactive reasoning cap retry once: len={}", b.len());
    let req1: Value = serde_json::from_str(&b[1]).unwrap();
    assert!(b[1].contains("<partial_reasoning>"), "retry must preserve reasoning tail: {}", b[1]);
    assert_eq!(req1["reasoning_effort"], "low", "retry after reasoning cap should step down effort to low: {req1}");
}



// ------------------------------------------------------------------------------------------------ wall budget
// Bug from benchmark logs (3,318 runs): with budget.max_wall_s=360 runs took 480-650 s, the in-flight call plus
// the budget_stop wrap-up call ran unbounded. Now the in-flight call ends at max_wall_s and wrap-up calls get at
// most budget.wrapup_timeout_s, never past the hard end.

#[test]
fn llm_call_end_follows_wall_budget() {
    // no wall budget or enforcement off
    assert_eq!(llm_call_end_s(10.0, 0.0, 0.0, 30.0), None);
    assert_eq!(llm_call_end_s(10.0, 360.0, 0.0, 0.0), None);
    // in-flight step: ends at max_wall_s
    assert_eq!(llm_call_end_s(100.0, 360.0, 0.0, 30.0), Some(360.0));
    assert_eq!(llm_call_end_s(359.0, 360.0, 0.0, 30.0), Some(360.0));
    // wrap-up after max_wall_s: at most wrapup_s, never past max_wall_s + wrapup_s
    assert_eq!(llm_call_end_s(361.0, 360.0, 0.0, 30.0), Some(390.0));
    assert_eq!(llm_call_end_s(380.0, 360.0, 0.0, 30.0), Some(390.0));
    // a hard request deadline above max_wall_s bounds wrap-up at deadline_s - 3
    assert_eq!(wall_hard_end(324.0, 360.0, 30.0), Some(357.0));
    assert_eq!(llm_call_end_s(325.0, 324.0, 360.0, 30.0), Some(355.0));
    assert_eq!(llm_call_end_s(340.0, 324.0, 360.0, 30.0), Some(357.0));
    assert_eq!(crate::config::BudgetConfig::default().wrapup_timeout_s, 30);
}

/// A model that starts every reply and then never finishes it.
async fn stub_hang() -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            tokio::spawn(async move {
                let (mut buf, mut tmp) = (vec![], [0u8; 65536]);
                loop {
                    let n = s.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    let t = String::from_utf8_lossy(&buf);
                    if let Some(i) = t.find("\r\n\r\n") {
                        let len: usize = t[..i].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap_or(0))).unwrap_or(0);
                        if buf.len() >= i + 4 + len {
                            break;
                        }
                    }
                }
                let t = String::from_utf8_lossy(&buf).into_owned();
                if !t.lines().next().unwrap_or("").contains("/chat/completions") {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                    return;
                }
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").await;
                let _ = s.write_all(b"data: {\"choices\":[{\"delta\":{\"content\":\"Working on it\"}}]}\n\n").await;
                let _ = s.flush().await;
                tokio::time::sleep(std::time::Duration::from_secs(120)).await;
            });
        }
    });
    base
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wall_budget_is_honoured_when_the_model_never_finishes() {
    let url = stub_hang().await;
    let (mut s, base) = settings("wall", &url);
    s.budget.max_steps = 0;
    s.budget.max_wall_s = 2;
    s.budget.wrapup_timeout_s = 2;
    s.llm.stream_idle_s = 0;
    s.llm.first_byte_timeout_s = 0;
    for e in s.efforts.values_mut() {
        e.plan_preview = false;
    }
    let s = Arc::new(s);
    let mut o = OrchOpts::new(s.clone(), &base.join("work").display().to_string());
    o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), bus().clone())));
    let mut orch = Orchestrator::new(o).await.unwrap();
    let t = std::time::Instant::now();
    let r = tokio::time::timeout(std::time::Duration::from_secs(30), orch.run("explain photosynthesis")).await
        .expect("run must end near max_wall_s + wrapup_timeout_s, not hang").unwrap();
    let took = t.elapsed().as_secs_f64();
    assert!(took < 8.0, "wall budget 2 s + 2 s wrap-up overshot: {took:.1} s");
    assert!(took >= 1.5, "the in-flight call ran until max_wall_s: {took:.1} s");
    assert!(r.final_text.contains("Working on it"), "the streamed text is kept: {}", r.final_text);
}
