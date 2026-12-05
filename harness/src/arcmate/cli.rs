//! `arc-harness arcmate <command>`:
//!
//!   serve                      the live service: HTTP API + scheduler daemon + resume of interrupted work
//!   repl [--session S]         chat in the terminal (confirmations and questions are asked inline)
//!   run [--session S] TEXT     one message, headless; waits until the session is quiet, prints replies + usage
//!   supervise [serve flags]   run serve under a watchdog (restart with backoff, heartbeat, health checks)
//!   parity [--only a,b] [--no-net] [--out f.json] [--min-pass N] | parity --compare A.json B.json  (platform tasks)
//!   scenarios [--only a,b]     the parity suite; writes <home>/scenarios/<model>-<time>.json and .md
//!   fire EVENT [PAYLOAD]       trigger event automations (as the webhook would)
//!   models | usage | sessions  quick views
//!   credential NAME            save a secret from stdin (never echoed)
//!
//! Global flags: --config PATH (default $ARCMATE_CONFIG or harness/arcmate/arcmate.yaml), --model ID,
//! --approve / --deny (headless confirmation answer).

use super::config::ArcMateConfig;
use super::runtime::Runtime;
use serde_json::json;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Flags {
    pub config: PathBuf,
    pub model: Option<String>,
    pub session: Option<String>,
    pub answer: Option<String>,
    pub only: Vec<String>,
    pub wait_s: f64,
    pub rest: Vec<String>,
}

pub fn parse(args: &[String]) -> Flags {
    let mut f = Flags { config: PathBuf::new(), model: None, session: None, answer: None, only: vec![], wait_s: 900.0, rest: vec![] };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let mut val = || {
            i += 1;
            args.get(i).cloned().unwrap_or_default()
        };
        match a {
            "--config" => f.config = PathBuf::from(val()),
            "--model" => f.model = Some(val()),
            "--session" => f.session = Some(val()),
            "--only" => f.only = val().split(',').map(String::from).collect(),
            "--wait" => f.wait_s = val().parse().unwrap_or(900.0),
            "--approve" => f.answer = Some("approve".into()),
            "--deny" => f.answer = Some("deny".into()),
            _ => f.rest.push(args[i].clone()),
        }
        i += 1;
    }
    if f.config.as_os_str().is_empty() {
        f.config = std::env::var("ARCMATE_CONFIG").map(PathBuf::from).unwrap_or_else(|_| {
            let here = PathBuf::from("arcmate/arcmate.yaml");
            if here.is_file() { here } else { PathBuf::from("harness/arcmate/arcmate.yaml") }
        });
    }
    f
}

pub async fn boot(f: &Flags, headless: bool) -> Result<Arc<Runtime>, String> {
    let mut cfg = ArcMateConfig::load(&f.config)?;
    if let Some(m) = &f.model {
        if !cfg.models.iter().any(|x| &x.id == m) {
            return Err(format!("unknown model {m}"));
        }
        cfg.default_model = m.clone();
    }
    if let Some(a) = &f.answer {
        cfg.safety.headless_answer = a.clone();
    }
    let hc = if cfg.harness_config.is_empty() { None } else { Some(cfg.harness_config.clone()) };
    let loaded = crate::config::load_settings(hc.as_deref()).map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(cfg.home());
    crate::applog::init(&cfg.home().join("harness").display().to_string());
    Runtime::start(cfg, loaded.settings, headless).await
}

pub async fn main(args: Vec<String>) -> i32 {
    let cmd = args.first().cloned().unwrap_or_else(|| "help".into());
    let f = parse(&args[1.min(args.len())..]);
    let res = match cmd.as_str() {
        "serve" => serve(&f).await,
        "repl" => repl(&f).await,
        "run" => run(&f).await,
        "supervise" => {
            let cfg = match ArcMateConfig::load(&f.config) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("arcmate: {e}");
                    return 1;
                }
            };
            let serve_args: Vec<String> = args[1.min(args.len())..].to_vec();
            return tokio::task::spawn_blocking(move || super::supervise::main(&serve_args, &cfg.home(), cfg.server.port))
                .await.unwrap_or(1);
        }
        "send-gate" => return super::runtime::send_gate_main(f.rest.first().map(String::as_str).unwrap_or("")),
        "parity" => {
            let mut pa = f.rest.clone();
            if !f.only.is_empty() {
                pa.extend(["--only".to_string(), f.only.join(",")]);
            }
            if pa.iter().any(|a| a == "--compare") {
                return super::platform::parity::cli_main(None, &pa).await;
            }
            return match boot(&f, true).await {
                Ok(r) => {
                    super::scheduler::spawn_loop(r.clone());
                    super::platform::parity::cli_main(Some(r), &pa).await
                }
                Err(e) => {
                    eprintln!("arcmate: {e}");
                    1
                }
            };
        }
        "scenarios" => match boot(&f, true).await {
            Ok(r) => super::scenarios::run_suite(r, &f).await,
            Err(e) => Err(e),
        },
        "fire" => match boot(&f, true).await {
            Ok(r) => {
                super::scheduler::spawn_loop(r.clone());
                let n = super::scheduler::fire_event(&r, f.rest.first().map(String::as_str).unwrap_or(""), &f.rest.get(1).cloned().unwrap_or_default());
                println!("fired {n} automation(s)");
                for s in r.live_sessions() {
                    wait_quiet(&r, &s, f.wait_s).await;
                    print_new(&r, &s, 0);
                }
                Ok(())
            }
            Err(e) => Err(e),
        },
        "models" | "usage" | "sessions" | "credential" => match boot(&f, true).await {
            Ok(r) => {
                match cmd.as_str() {
                    "models" => println!("{}", serde_json::to_string_pretty(&r.cfg.models.iter().map(|m| json!({"id": m.id, "protocol": m.protocol, "caps": m.caps})).collect::<Vec<_>>()).unwrap()),
                    "usage" => println!("{}", serde_json::to_string_pretty(&json!({"by_model": r.store.usage_summary(None), "totals": r.store.usage_totals("", 0.0)})).unwrap()),
                    "sessions" => println!("{}", serde_json::to_string_pretty(&r.store.sessions(50)).unwrap()),
                    _ => {
                        let name = f.rest.first().cloned().unwrap_or_default();
                        eprint!("value for {name} (input hidden by your terminal if piped): ");
                        let mut v = String::new();
                        let _ = std::io::stdin().read_line(&mut v);
                        match super::creds::save(&r, &name, v.trim(), f.rest.get(1).map(String::as_str).unwrap_or(""), "", "") {
                            Ok(()) => println!("saved {name}"),
                            Err(e) => eprintln!("{e}"),
                        }
                    }
                }
                Ok(())
            }
            Err(e) => Err(e),
        },
        _ => {
            eprintln!("usage: arc-harness arcmate serve|repl|run|scenarios|fire|models|usage|sessions|credential [--config arcmate.yaml] [--model ID]");
            return 2;
        }
    };
    match res {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("arcmate: {e}");
            1
        }
    }
}

async fn serve(f: &Flags) -> Result<(), String> {
    let r = boot(f, false).await?;
    super::scheduler::spawn_loop(r.clone());
    let resumed = r.resume_all();
    let addr = super::server::serve(r.clone()).await?;
    super::supervise::spawn_heartbeat(r.cfg.home(), r.cfg.server.port);
    println!("ArcMate serving on http://{addr} (models: {}; home {}; resumed {} session(s))",
             r.cfg.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", "), r.cfg.home().display(), resumed.len());
    crate::applog::info(&format!("arcmate serve on {addr}"));
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
    }
}

pub async fn wait_quiet(r: &Arc<Runtime>, session: &str, timeout_s: f64) -> bool {
    let end = super::store::now() + timeout_s;
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    let mut quiet_since: Option<f64> = None;
    while super::store::now() < end {
        if r.session_quiet(session) {
            let t = *quiet_since.get_or_insert(super::store::now());
            if super::store::now() - t > 1.5 {
                return true;
            }
        } else {
            quiet_since = None;
        }
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
    false
}

fn print_new(r: &Runtime, session: &str, after: i64) -> i64 {
    let mut last = after;
    for m in r.store.messages(session, after) {
        last = m["id"].as_i64().unwrap_or(last);
        if m["role"] == "user" {
            continue;
        }
        let kind = m["kind"].as_str().unwrap_or("");
        let tag = if kind == "final" { String::new() } else { format!("[{kind}] ") };
        println!("\nArcMate: {tag}{}", m["text"].as_str().unwrap_or(""));
        for file in m["files"].as_array().cloned().unwrap_or_default() {
            println!("  file: {} -> {}", file["name"].as_str().unwrap_or(""), file["path"].as_str().unwrap_or(""));
        }
    }
    last
}

async fn run(f: &Flags) -> Result<(), String> {
    let r = boot(f, true).await?;
    super::scheduler::spawn_loop(r.clone());
    let sid = f.session.clone().unwrap_or_else(|| "cli".into());
    let text = f.rest.join(" ");
    r.open_session(&sid, f.model.as_deref(), "")?;
    let before = r.store.messages(&sid, 0).last().and_then(|m| m["id"].as_i64()).unwrap_or(0);
    let t0 = super::store::now();
    if !text.trim().is_empty() {
        r.user_message(&sid, &text, &[])?;
    } else {
        let resumed = r.resume_all();
        eprintln!("resuming {} session(s)", resumed.len());
    }
    let quiet = wait_quiet(&r, &sid, f.wait_s).await;
    print_new(&r, &sid, before);
    let u = r.store.usage_totals(&sid, t0);
    eprintln!("\n[{}] {}", if quiet { "done" } else { "timeout" }, u);
    Ok(())
}

async fn repl(f: &Flags) -> Result<(), String> {
    let r = boot(f, false).await?;
    super::scheduler::spawn_loop(r.clone());
    let sid = f.session.clone().unwrap_or_else(|| "repl".into());
    r.open_session(&sid, f.model.as_deref(), "")?;
    r.resume_all();
    println!("ArcMate ({}) session {sid}. /quit to leave, /agents, /usage, /interrupt PATH.", r.endpoint(f.model.as_deref()).map(|e| e.id).unwrap_or_default());
    // printer + inline approvals
    let rr = r.clone();
    let s2 = sid.clone();
    let mut sub = crate::events::bus().subscribe(&sid, false, 0, None);
    let (qtx, mut qrx) = tokio::sync::mpsc::unbounded_channel::<serde_json::Value>();
    tokio::spawn(async move {
        let mut seen = std::collections::HashSet::new();
        while let Some(ev) = sub.next().await {
            match ev["type"].as_str().unwrap_or("") {
                "arcmate_message" => {
                    let kind = ev["kind"].as_str().unwrap_or("");
                    let tag = if kind == "final" { String::new() } else { format!("[{kind}] ") };
                    println!("\nArcMate: {tag}{}\n", ev["text"].as_str().unwrap_or(""));
                }
                "arcmate_plan" => {
                    let steps: Vec<String> = ev["plan"].as_array().cloned().unwrap_or_default().iter()
                        .map(|p| format!("  [{}] {}", match p["status"].as_str() { Some("completed") => "x", Some("in_progress") => ">", _ => " " },
                                         p["step"].as_str().unwrap_or(""))).collect();
                    println!("plan ({}):\n{}", ev["agent"].as_str().unwrap_or(""), steps.join("\n"));
                }
                "approval_request" if seen.insert(ev["request_id"].as_str().unwrap_or("").to_string()) => {
                    let _ = qtx.send(ev.clone());
                }
                _ => {}
            }
        }
        let _ = (rr, s2);
    });
    let (ltx, mut lrx) = tokio::sync::mpsc::unbounded_channel::<String>();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for l in stdin.lock().lines() {
            let Ok(l) = l else { break };
            if ltx.send(l).is_err() {
                break;
            }
        }
    });
    let mut pending: Option<serde_json::Value> = None;
    loop {
        print!("> ");
        let _ = std::io::stdout().flush();
        tokio::select! {
            Some(ev) = qrx.recv() => {
                let kind = ev["kind"].as_str().unwrap_or("");
                println!("\n[{}] {}\n{}\n{}", if kind == "confirm" { "approve?" } else { "question" }, ev["action"].as_str().unwrap_or(""),
                         ev["details"].as_str().unwrap_or(""), if kind == "confirm" { "answer y / n" } else { "type your answer" });
                pending = Some(ev);
            }
            line = lrx.recv() => {
                let Some(line) = line else { break };
                let line = line.trim().to_string();
                if let Some(ev) = pending.take() {
                    let rid = ev["request_id"].as_str().unwrap_or("");
                    let v = if ev["kind"] == "confirm" { json!(matches!(line.to_lowercase().as_str(), "y" | "yes" | "ok")) } else { json!({"answers": [line]}) };
                    r.gate.resolve(rid, v, None);
                    continue;
                }
                match line.as_str() {
                    "" => continue,
                    "/quit" | "/exit" => break,
                    "/agents" => { for a in r.session_agents(&sid) { println!("{}", a.summary()); } }
                    "/usage" => println!("{}", r.store.usage_totals(&sid, 0.0)),
                    l if l.starts_with("/interrupt") => println!("{:?}", r.interrupt(&sid, l.trim_start_matches("/interrupt").trim(), false)),
                    l => { r.user_message(&sid, l, &[])?; }
                }
            }
        }
    }
    Ok(())
}
