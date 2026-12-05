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
    {
        let (sec, k) = ("llm", "api_key");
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
    if cmd == "arcmate" {
        // ArcMate, the persistent coworker mode (src/arcmate/); its own flags and config
        std::process::exit(arc_harness::arcmate::cli::main(args[1..].to_vec()).await);
    }
    let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let cfg = args.get(1).filter(|_| split > 1).map(String::as_str);
    let text = args.get(split + 1..).map(|t| t.join(" ")).unwrap_or_default();
    let loaded = match cmd {
        "config" | "health" | "ask" | "sandbox" | "tool" | "run" | "tb" | "serve" | "adapter" | "bridge" => match load_settings(cfg) {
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
    // audit H1/H2 (2026-11-29): the harness's own debug log under the data folder (Claude Code's per-session debug log,
    // checkpointing.md:101 in docs/reference/anthropic-raw/inv/raw/CC-20261125) and a panic hook that writes to it
    // (Rust std::panic::set_hook)
    arc_harness::applog::init(&loaded.settings.paths.data_dir);
    arc_harness::applog::install_panic_hook();
    arc_harness::applog::info(&format!("start: arc-harness {} {cmd} (pid {}, config {}, model {}, port {})",
                                       env!("CARGO_PKG_VERSION"), std::process::id(), cfg.unwrap_or("<default>"),
                                       loaded.settings.llm.model, loaded.settings.port));
    for w in &loaded.warnings {
        eprintln!("warning: {w}");
        arc_harness::applog::warn(&format!("config: {w}"));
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
            ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web = Some(web);
            let reg = arc_harness::tools::default_registry();
            println!("{}", reg.call(&name, &ctx, args).await);
        }
        "run" => {
            use arc_harness::approvals::{ApprovalGate, Mode};
            use arc_harness::orchestrator::{OrchOpts, Orchestrator};
            let wd = std::path::Path::new(&s.paths.data_dir).join("_run_rs");
            let _ = std::fs::create_dir_all(&wd);
            let mut o = OrchOpts::new(s.clone(), &wd.to_string_lossy());
            o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::DenyAll), None, s.gates.clone(), arc_harness::events::bus().clone()).headless()));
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
        "tb" => {
            // arc-harness tb [config.yaml] -- <workdir> <instruction-file> <out.json> [deadline_s] [effort]
            // Port of bench/tb/tb_run.py (Python harness, removed 2026-11-22): one headless agent run INSIDE a
            // Terminal-Bench task container (the container is the isolation: sandbox backend "unsafe"). The result
            // JSON is written before the run starts and again at its end, so a run Harbor kills at the task timeout
            // still leaves a record (bench diagnosis B6: "no record saved" in 4 TB trials); the trajectory is written
            // as the run goes.
            use arc_harness::approvals::{ApprovalGate, Mode};
            use arc_harness::orchestrator::{OrchOpts, Orchestrator};
            let p: Vec<&str> = text.split_whitespace().collect();
            if p.len() < 3 {
                eprintln!("usage: arc-harness tb [config.yaml] -- <workdir> <instruction-file> <out.json> [deadline_s] [effort]");
                std::process::exit(2);
            }
            let (wd, ifile, out) = (p[0], p[1], p[2]);
            let deadline: f64 = p.get(3).and_then(|x| x.parse().ok()).unwrap_or(0.0);
            let effort = p.get(4).copied().unwrap_or("standard");
            let instruction = match std::fs::read_to_string(ifile) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("{ifile}: {e}");
                    std::process::exit(2)
                }
            };
            let t0 = std::time::Instant::now();
            let mut rec = json!({"llm_base_url": s.llm.base_url, "model": s.llm.model, "workdir": wd, "effort": effort,
                                 "deadline_s": deadline, "stopped_by": "killed_before_end"});
            let save = |rec: &serde_json::Value| {
                let _ = std::fs::write(out, serde_json::to_string_pretty(rec).unwrap_or_default());
            };
            save(&rec);
            let mut o = OrchOpts::new(s.clone(), wd);
            o.effort = effort.into();
            // headless: every approval is answered "allow" (ARCNAVE_AUTO_APPROVE), and ask_user is not offered: nobody
            // answers it (Claude Code -p offers AskUserQuestion only with a permission host, CC2-08-591; TB 2.1
            // configure-git-webserver asked, got no answer and configured an imagined server)
            o.approvals = Some(Arc::new(ApprovalGate::new(Some(Mode::AutoAllow), None, s.gates.clone(), arc_harness::events::bus().clone()).headless()));
            // P0-D (TB 4.0 medical-claims-processing): the task's MCP servers, written by the Harbor agent into the
            // user-scope file <data_dir>/mcp.json, are connected as a chat's are (api.rs chat_tools; mcp.md:847)
            let mc = arc_harness::mcp::connect_folder(&s, std::path::Path::new(wd)).await;
            for w in &mc.warnings {
                eprintln!("[arc-harness] mcp: {w}");
            }
            rec["mcp"] = json!(mc.rows);
            let mcp_names: Vec<String> = mc.tools.iter().map(|t| t.name.clone()).collect();
            o.tools = Some(Arc::new(arc_harness::subagents::registry_with_subagents().with_mcp(mc.tools)));
            // ARCNAVE_TB_DENY_TOOLS=a,b: tools a benchmark's rules switch off (Claude Code --disallowedTools: "removed
            // from the model's context and cannot be used"). Harness-Bench's controlled profile disables skills,
            // subagents and public web tools for every harness (its docker/README.md, "Harness OCI contract").
            let deny: Vec<String> = std::env::var("ARCNAVE_TB_DENY_TOOLS").unwrap_or_default()
                .split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
            o.tool_allowlist = Some(arc_harness::api::agent_tools(&s).into_iter().chain(mcp_names)
                .filter(|t| t != "ask_user" && !deny.contains(t)).collect());
            o.stream_content = false;
            o.deadline_s = (deadline > 0.0).then_some(deadline);
            match Orchestrator::new(o).await {
                Ok(mut orch) => {
                    // Web follows the container's network: a chat sets it per message, a headless run has no toggle,
                    // so web_fetch answered "Web is off" although the task has internet (TB 2.1 raman-fitting)
                    let net = orch.tctx.sandbox.read().await.network;
                    orch.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web = Some(net);
                    rec["trajectory"] = json!(orch.traj.path.display().to_string());
                    rec["session"] = json!(orch.session_id.clone());
                    save(&rec);
                    match orch.run(&instruction).await {
                        Ok(r) => {
                            let tail: String = { let c: Vec<char> = r.final_text.chars().collect(); c[c.len().saturating_sub(2000)..].iter().collect() };
                            for (k, v) in [("steps", json!(r.steps)), ("tool_calls", json!(r.tool_calls)), ("interventions", json!(r.interventions)),
                                           ("prompt_tokens", json!(r.prompt_tokens)), ("completion_tokens", json!(r.completion_tokens)),
                                           ("cached_tokens", json!(r.cached_tokens)), ("reasoning_tokens", json!(r.reasoning_tokens)),
                                           ("stopped_by", json!(r.stopped_by)), ("final", json!(tail))] {
                                rec[k] = v;
                            }
                        }
                        Err(e) => {
                            eprintln!("[arc-harness] run error: {e}");
                            rec["stopped_by"] = json!("error");
                            rec["error"] = json!(e.chars().take(2000).collect::<String>());
                        }
                    }
                    orch.close();
                }
                Err(e) => {
                    eprintln!("[arc-harness] sandbox error: {e}");
                    rec["stopped_by"] = json!("error");
                    rec["error"] = json!(format!("SandboxUnavailable: {e}"));
                }
            }
            rec["wall_s"] = json!((t0.elapsed().as_secs_f64() * 10.0).round() / 10.0);
            // context-overflow detection: the model server answers HTTP 400 when prompt + max_tokens > its window
            let mut blob = rec.to_string();
            if let Some(tp) = rec["trajectory"].as_str() {
                blob.push_str(&String::from_utf8_lossy(&std::fs::read(tp).unwrap_or_default()));
            }
            let h400 = blob.contains("HTTP 400");
            rec["http_400"] = json!(h400);
            rec["context_overflow"] = json!(h400 && ["maximum context length", "max_model_len", "context length", "too long"].iter().any(|k| blob.contains(k)));
            save(&rec);
            let mut short = serde_json::Map::new();
            for k in ["steps", "tool_calls", "prompt_tokens", "completion_tokens", "wall_s", "stopped_by", "error", "http_400", "context_overflow"] {
                short.insert(k.into(), rec[k].clone());
            }
            println!("{}", serde_json::Value::Object(short));
        }
        "serve" => {
            if let Err(e) = arc_harness::api::serve(s.clone()).await {
                eprintln!("{e}");
                arc_harness::applog::error(&format!("serve: {e}"));
                std::process::exit(1)
            }
        }
        "adapter" => {
            // arc-harness adapter [config.yaml]: the native Rust model adapter (replaces tools/model-adapter/adapter.py)
            let cfg = arc_harness::adapter::AdapterConfig::from_env(&s);
            println!("adapter listening on http://{}:{} -> {}", cfg.bind_host, cfg.port, cfg.upstream_base_url);
            if let Err(e) = arc_harness::adapter::serve(cfg).await {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        "bridge" => {
            // arc-harness bridge [config.yaml]: the native Rust web/session bridge (replaces bridge/harness_bridge.py)
            let cfg = arc_harness::bridge::BridgeConfig::from_env(&s);
            println!("bridge listening on http://{}:{} -> harness {}", cfg.bind_host, cfg.port, cfg.harness_url);
            if let Err(e) = arc_harness::bridge::serve(cfg).await {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        _ => unreachable!(),
    }
}
