//! arc-harness CLI (phase 1): check the configuration and the model connection.
//!
//!   arc-harness config [config.yaml]        print the loaded settings (api_key and api_token hidden)
//!   arc-harness health [config.yaml]        GET /models on the configured model server, and the context window
//!   arc-harness ask [config.yaml] -- text   one streamed reply, no tools (shows the model path works end to end)
//!   arc-harness run [config.yaml] -- task   one full agent run (orchestrator, tools) in <data_dir>/_run_rs; anything
//!                                          that needs the user's approval is denied
//!   arc-harness serve [config.yaml]         the HTTP API (same routes as harness/api.py) on settings.host:port

use arc_harness::config::{load_settings, Settings};
use arc_harness::llm::{LlmClient, RequestOpts, StreamEvent};
use serde_json::json;
use std::io::Write;
use std::sync::Arc;

fn redacted(s: &Settings) -> serde_json::Value {
    let mut v = serde_json::to_value(s).unwrap_or_default();
    for (sec, k) in [("llm", "api_key")] {
        if v[sec][k].as_str().map(|x| !x.is_empty() && x != "EMPTY").unwrap_or(false) {
            v[sec][k] = json!("<set>");
        }
    }
    if v["api_token"].as_str().map(|x| !x.is_empty()).unwrap_or(false) {
        v["api_token"] = json!("<set>");
    }
    v
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let cfg = args.get(1).filter(|_| split > 1).map(String::as_str);
    let text = args.get(split + 1..).map(|t| t.join(" ")).unwrap_or_default();
    let loaded = match cmd {
        "config" | "health" | "ask" | "sandbox" | "tool" | "run" | "serve" => match load_settings(cfg) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("usage: arc-harness config|health [config.yaml]  |  arc-harness ask [config.yaml] -- <text>");
            std::process::exit(2);
        }
    };
    for w in &loaded.warnings {
        eprintln!("warning: {w}");
    }
    let s = Arc::new(loaded.settings);
    match cmd {
        "config" => println!("{}", serde_json::to_string_pretty(&redacted(&s)).unwrap_or_default()),
        "health" => {
            let c = LlmClient::new(s.clone());
            match c.models().await {
                Ok(m) => {
                    println!("ok: {} -> models {:?}", s.llm.base_url, m);
                    println!("context window for {}: {}", s.llm.model, c.context_window().await);
                }
                Err(e) => {
                    println!("model server not healthy: {e}");
                    std::process::exit(1);
                }
            }
        }
        "ask" => {
            if text.trim().is_empty() {
                eprintln!("nothing to ask: arc-harness ask [config.yaml] -- <text>");
                std::process::exit(2);
            }
            let c = LlmClient::new(s.clone());
            let effort = s.effort("light").cloned();
            let o = RequestOpts { effort, max_tokens: Some(512), ..Default::default() };
            let msgs = vec![json!({"role": "user", "content": text})];
            let mut thinking = false;
            let r = c.stream(&msgs, &o, &|| false, &mut |e| {
                match e {
                    StreamEvent::Reasoning(t) => {
                        if !thinking {
                            eprint!("[thinking] ");
                            thinking = true;
                        }
                        eprint!("{t}");
                    }
                    StreamEvent::Content(t) => {
                        if thinking {
                            eprintln!();
                            thinking = false;
                        }
                        print!("{t}");
                    }
                    StreamEvent::ToolCall { name, .. } => println!("\n[tool call {name}]"),
                }
                let _ = std::io::stdout().flush();
            }).await;
            match r {
                Ok(r) => println!("\n\n[{} prompt + {} completion tokens, cached {:?}, first token {:.2} s, total {:.2} s, finish {}]",
                                  r.prompt_tokens, r.completion_tokens, r.cached_tokens, r.ttft_s, r.latency_s,
                                  r.finish_reason),
                Err(e) => {
                    eprintln!("\nerror: {e}");
                    std::process::exit(1);
                }
            }
        }
        "sandbox" => {
            // self-test the configured backend in a folder of the data dir, then run one command (in WSL when isolated)
            let wd = std::path::Path::new(&s.paths.data_dir).join("_probe_rs");
            let mut sb = arc_harness::sandbox::Sandbox::new(s.clone(), &wd.to_string_lossy(), None, Some(false));
            let ok = sb.self_test().await;
            println!("backend {}: ok={ok} reason={:?}", sb.backend, sb.reason);
            if !sb.isolation.is_empty() {
                println!("isolation {}: isolated={} reason={:?}", sb.isolation, sb.isolated, sb.isolation_reason);
            }
            if ok {
                let cmd = if text.trim().is_empty() { "echo hello from $(uname -s 2>/dev/null || echo bash); pwd" } else { text.as_str() };
                println!("runs isolated: {}", sb.runs_isolated(cmd));
                match sb.run(cmd, Some(60), &[]).await {
                    Ok(r) => println!("exit {} in {:.2}s\n--- stdout\n{}--- stderr\n{}", r.exit_code, r.duration_s, r.stdout, r.stderr),
                    Err(e) => println!("refused: {e}"),
                }
            }
        }
        "tool" => {
            // arc-harness tool [config.yaml] -- <name> <json args> [web]: one tool call in <data_dir>/_tool_rs, no model
            let mut it = text.splitn(2, ' ');
            let name = it.next().unwrap_or("").to_string();
            let rest = it.next().unwrap_or("{}").trim().to_string();
            let (json_part, web) = match rest.strip_suffix(" web") { Some(j) => (j.to_string(), true), None => (rest, false) };
            let args: serde_json::Value = serde_json::from_str(&json_part).unwrap_or_else(|e| {
                eprintln!("bad JSON arguments: {e}");
                std::process::exit(2)
            });
            let wd = std::path::Path::new(&s.paths.data_dir).join("_tool_rs");
            let mut sb = arc_harness::sandbox::Sandbox::new(s.clone(), &wd.to_string_lossy(), None, Some(web));
            sb.self_test().await;
            let ctx = arc_harness::tools::ToolContext::new(s.clone(), sb, "cli");
            ctx.state.lock().unwrap().web = Some(web);
            let reg = arc_harness::tools::default_registry();
            println!("{}", reg.call(&name, &ctx, args).await);
        }
        "run" => {
            use arc_harness::approvals::{ApprovalGate, Mode};
            use arc_harness::orchestrator::{OrchOpts, Orchestrator};
            let wd = std::path::Path::new(&s.paths.data_dir).join("_run_rs");
            let _ = std::fs::create_dir_all(&wd);
            let mut o = OrchOpts::new(s.clone(), &wd.to_string_lossy());
            o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DenyAll), None, s.gates.clone(), arc_harness::events::bus().clone())));
            o.tools = Some(Arc::new(arc_harness::subagents::registry_with_subagents()));
            let mut orch = match Orchestrator::new(o).await {
                Ok(x) => x,
                Err(e) => {
                    eprintln!("sandbox unavailable: {e}");
                    std::process::exit(1)
                }
            };
            eprintln!("session {} in {} (sandbox {})", orch.session_id, wd.display(), orch.tctx.sandbox.read().await.backend);
            match orch.run_session(&text).await {
                Ok(r) => {
                    println!("{}", r.final_text);
                    eprintln!("\n[stopped_by {} | steps {} | tool calls {} | tokens in {} out {} | {:.1}s | interventions {:?}]",
                              r.stopped_by, r.steps, r.tool_calls, r.prompt_tokens, r.completion_tokens, r.wall_s, r.interventions);
                    eprintln!("trajectory: {}", orch.traj.path.display());
                }
                Err(e) => {
                    eprintln!("run failed: {e}");
                    std::process::exit(1)
                }
            }
        }
        "serve" => {
            if let Err(e) = arc_harness::api::serve(s.clone()).await {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        _ => unreachable!(),
    }
}
