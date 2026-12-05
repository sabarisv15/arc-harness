//! The orchestration Extension: 9 deferred tools, HTTP routes `/v1/orch/*`, and the supervision loop.
//!
//! Tools: orch_spawn, orch_lint, orch_mail, orch_workers, orch_report, orch_ledger, orch_cap_set* (root),
//! orch_evidence, orch_holdout (root).   (* = needs the user's confirmation)
//!
//! Settings (`extensions.orch`): tick_s (5), max_misses (2), ping_grace_s (300), max_attempts (3), auto_rerun (true),
//! global_cap_usd (initial cap when none is stored), balance_cmd ([argv] printing the provider balance), drift_usd (0.01).

use super::db::Orch;
use super::ledger::{self, BalanceSource};
use super::mailbox::{self, NewMsg};
use super::spawn::{self, Isolation, Launch, Limits, Spec};
use super::supervise::{self, SupCfg};
use crate::arcmate::ext::{BoxFut, ExtCall, ExtRequest, ExtResponse, ExtTool, Extension};
use crate::arcmate::runtime::Runtime;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct OrchExt;

pub fn orch(r: &Runtime) -> Result<Arc<Orch>, String> {
    Orch::shared(&r.cfg.home())
}

pub fn cfg(r: &Runtime) -> SupCfg {
    let c = r.cfg.ext_config("orch");
    let d = SupCfg::default();
    SupCfg { max_misses: c["max_misses"].as_i64().unwrap_or(d.max_misses), ping_grace_s: c["ping_grace_s"].as_f64().unwrap_or(d.ping_grace_s),
             max_attempts: c["max_attempts"].as_i64().unwrap_or(d.max_attempts), auto_rerun: c["auto_rerun"].as_bool().unwrap_or(d.auto_rerun),
             lease_s: d.lease_s }
}

fn balance_source(r: &Runtime) -> Box<dyn BalanceSource + Send> {
    let c = r.cfg.ext_config("orch");
    match c["balance_cmd"].as_array() {
        Some(a) if !a.is_empty() => Box::new(ledger::CommandBalance(a.iter().filter_map(|x| x.as_str().map(String::from)).collect())),
        _ => Box::new(ledger::NoBalanceApi),
    }
}

fn a(c: &ExtCall) -> Value {
    Value::Object(c.args.clone())
}
fn st(v: &Value, k: &str) -> String {
    v[k].as_str().map(|s| s.trim().to_string()).unwrap_or_default()
}
fn strs(v: &Value, k: &str) -> Vec<String> {
    match &v[k] {
        Value::Array(x) => x.iter().filter_map(|y| y.as_str().map(String::from)).filter(|s| !s.is_empty()).collect(),
        Value::String(s) if !s.trim().is_empty() => s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    }
}
fn num(v: &Value, k: &str) -> Option<f64> {
    v[k].as_f64().or_else(|| v[k].as_str().and_then(|s| s.trim().trim_start_matches('$').parse().ok()))
}
fn out(v: Value) -> Result<String, String> {
    Ok(serde_json::to_string(&v).unwrap_or_default())
}
fn obj(props: Value, req: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": req})
}
fn s() -> Value {
    json!({"type": "string"})
}
fn arr() -> Value {
    json!({"type": "array", "items": {"type": "string"}})
}

/// Resolve a path argument against the caller's workdir.
fn path_in(workdir: &str, p: &str) -> PathBuf {
    if Path::new(p).is_absolute() { PathBuf::from(p) } else { Path::new(workdir).join(p) }
}

/// A spawn spec from tool / HTTP arguments.
pub fn spec_from(v: &Value, launch: Launch, workdir: &str, off: i64) -> Result<Spec, String> {
    let cps = match &v["checkpoints"] {
        Value::Array(x) => x.iter().filter_map(|c| match c {
            Value::Object(_) => Some((st(c, "label"), st(c, "at"))),
            Value::String(t) => t.split_once('@').map(|(l, at)| (l.trim().to_string(), at.trim().to_string())),
            _ => None,
        }).filter(|(l, at)| !l.is_empty() && !at.is_empty()).collect(),
        _ => vec![],
    };
    let launch = match strs(v, "command") {
        c if !c.is_empty() => Launch::Process { cmd: c },
        _ => launch,
    };
    Ok(Spec { name: st(v, "name"), display: st(v, "display"), brief: st(v, "brief"), isolation: Isolation::parse(&st(v, "isolation"))?,
              model: st(v, "model"), effort: st(v, "effort"), deadline: st(v, "deadline"), budget_usd: num(v, "budget_usd"),
              checkpoints: cps, creds: strs(v, "creds"), limits: Limits::from_json(&v["limits"]),
              repo: { let r = st(v, "repo"); if r.is_empty() { r } else { path_in(workdir, &r).display().to_string() } },
              launch, stall_s: num(v, "stall_s").unwrap_or(0.0),
              attachments: strs(v, "attachments").iter().map(|p| path_in(workdir, p).display().to_string()).collect(), utc_offset_min: off })
}

fn evidence_check(o: &Orch, v: &Value, workdir: &str) -> Result<Value, String> {
    match st(v, "action").as_str() {
        "" | "check" => {
            let names = strs(v, "worker");
            let ws: Vec<_> = if names.is_empty() { o.workers() } else { names.iter().filter_map(|n| o.worker(n)).collect() };
            if ws.is_empty() {
                return Err("no such worker(s)".into());
            }
            let claim = v["claim"].as_i64();
            let arts = strs(v, "artifacts");
            let rows: Vec<Value> = ws.iter().map(|w| super::evidence::check_worker(o, w, if ws.len() == 1 { claim } else { None }, &arts)).collect();
            let bad: Vec<&str> = rows.iter().filter(|r| r["match"] == false).filter_map(|r| r["worker"].as_str()).collect();
            Ok(json!({"results": rows, "mismatches": bad}))
        }
        "aggregate" => {
            let b: Vec<(String, PathBuf, Option<i64>)> = v["bundles"].as_array().ok_or("bundles: [{worker, path, claim}] required")?.iter()
                .map(|x| (st(x, "worker"), path_in(workdir, &st(x, "path")), x["claim"].as_i64())).filter(|(w, _, _)| super::valid_name(w)).collect();
            if b.is_empty() {
                return Err("bundles: [{worker, path, claim}] required (worker names: letters, digits, - _)".into());
            }
            Ok(super::evidence::aggregate(o, &b))
        }
        "contamination" => {
            let names = strs(v, "worker");
            let ws: Vec<_> = if names.is_empty() { o.workers() } else { names.iter().filter_map(|n| o.worker(n)).collect() };
            Ok(super::evidence::contamination(o, &ws))
        }
        "read" => super::evidence::guarded_read(o, &path_in(workdir, &st(v, "path")), 6000).map(|t| json!({"text": t})),
        x => Err(format!("action {x:?}: check, aggregate, contamination or read")),
    }
}

fn tools() -> Vec<ExtTool> {
    vec![
        ExtTool::new("orch_spawn", "orchestration", "Spawn a worker: own dir <home>/workers/<name>, own port, limits, creds by handle. \
            The brief must state Deadline, Budget and Deliverable (rejected otherwise). No `command` = an ArcMate helper agent.",
            obj(json!({"name": s(), "brief": s(), "isolation": {"type": "string", "enum": ["local", "worktree", "container-stub"]},
                       "model": {"type": "string", "description": "model endpoint id from config"}, "effort": s(),
                       "deadline": {"type": "string", "description": "HH:MM, +90m or YYYY-MM-DDTHH:MM"}, "budget_usd": {"type": "number"},
                       "checkpoints": {"type": "array", "items": {"type": "object", "properties": {"label": s(), "at": s()}}},
                       "creds": {"type": "array", "items": {"type": "string"}, "description": "credential handles only"},
                       "limits": {"type": "object", "properties": {"mem_mb": {"type": "integer"}, "cpu_s": {"type": "integer"}, "nofile": {"type": "integer"}, "pids": {"type": "integer"}}},
                       "repo": {"type": "string", "description": "git checkout (worktree isolation)"}, "command": arr(), "attachments": arr(),
                       "stall_s": {"type": "number"}, "display": s()}), &["name", "brief"]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let v = a(&c);
                let spec = spec_from(&v, Launch::Runtime { session: c.agent.session.clone(), parent: c.agent.path.clone() }, &c.workdir,
                                     c.runtime.cfg.scheduler.utc_offset_min)?;
                ledger::admit(&o, "", 0.0)?;
                let r = c.runtime.clone();
                let w = tokio::task::spawn_blocking(move || spawn::spawn(&o, Some(&r), &spec)).await.map_err(|e| e.to_string())??;
                out(json!({"spawned": w.summary(), "warnings": w.meta["warnings"]}))
            }),
        ExtTool::new("orch_lint", "orchestration", "Check a worker brief before spawning (needs Deadline, Budget, Deliverable).",
            obj(json!({"brief": s(), "deadline": s(), "budget_usd": {"type": "number"}}), &["brief"]),
            |c| async move {
                let v = a(&c);
                match super::brief::lint(&st(&v, "brief"), &st(&v, "deadline"), num(&v, "budget_usd"), super::now(), c.runtime.cfg.scheduler.utc_offset_min) {
                    Ok(l) => out(json!({"ok": true, "deadline": l.deadline.map(|t| super::fmt_time(t, c.runtime.cfg.scheduler.utc_offset_min)),
                                        "budget_usd": l.budget_usd, "budget_tokens": l.budget_tokens, "warnings": l.warnings})),
                    Err(e) => Err(e),
                }
            }),
        ExtTool::new("orch_mail", "orchestration", "Durable worker mailbox: list | send | follow_up | interrupt | rename | read.",
            obj(json!({"action": {"type": "string", "enum": ["list", "send", "follow_up", "interrupt", "rename", "read"]}, "worker": s(), "to": s(),
                       "text": s(), "priority": {"type": "string", "enum": ["high", "normal", "low"]}, "msg_id": s(), "attachments": arr(),
                       "display": s(), "state": s()}), &["action"]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let v = a(&c);
                let r = c.runtime.clone();
                let w = st(&v, "worker");
                let atts: Vec<String> = strs(&v, "attachments").iter().map(|p| path_in(&c.workdir, p).display().to_string()).collect();
                let mid = Some(st(&v, "msg_id")).filter(|x| !x.is_empty());
                match st(&v, "action").as_str() {
                    "list" => out(json!(mailbox::list(&o, &w, &st(&v, "state"), 30).iter().map(|m| m.json()).collect::<Vec<_>>())),
                    "read" => mailbox::get(&o, &st(&v, "msg_id")).map(|m| m.json()).ok_or("no such message".into()).and_then(out),
                    "send" => {
                        let to = if st(&v, "to").is_empty() { w.clone() } else { st(&v, "to") };
                        let (id, dup) = mailbox::send(&o, NewMsg { msg_id: mid, from: c.agent.path.clone(), to, priority: st(&v, "priority"),
                                                                    kind: "message".into(), text: st(&v, "text"), attachments: atts })?;
                        supervise::pump(&o, Some(&r), 60.0);
                        out(json!({"msg_id": id, "duplicate": dup}))
                    }
                    "follow_up" => supervise::follow_up(&o, Some(&r), &w, &st(&v, "text"), &st(&v, "priority"), mid, atts)
                        .and_then(|(id, dup)| out(json!({"msg_id": id, "duplicate": dup}))),
                    "interrupt" => supervise::interrupt(&o, Some(&r), &w, &st(&v, "text")),
                    "rename" => supervise::rename(&o, Some(&r), &w, &st(&v, "display")),
                    x => Err(format!("action {x:?}: list, send, follow_up, interrupt, rename or read")),
                }
            }),
        ExtTool::new("orch_workers", "orchestration", "Workers: status | tick (run supervision now) | rerun (skip-done) | reassign (to) | stop | events.",
            obj(json!({"action": {"type": "string", "enum": ["status", "tick", "rerun", "reassign", "stop", "events"]}, "worker": s(), "to": s()}), &[]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let v = a(&c);
                let r = c.runtime.clone();
                let sc = cfg(&r);
                let w = st(&v, "worker");
                let act = st(&v, "action");
                tokio::task::spawn_blocking(move || match act.as_str() {
                    "" | "status" => out(supervise::status(&o)),
                    "tick" => out(json!({"actions": supervise::tick(&o, Some(&r), &sc)})),
                    "rerun" => spawn::rerun(&o, Some(&r), &w, None).and_then(|x| out(x.summary())),
                    "reassign" => {
                        let to = st(&v, "to");
                        if !super::valid_name(&to) {
                            return Err("reassign needs `to` (the new worker's name)".into());
                        }
                        spawn::rerun(&o, Some(&r), &w, Some(&to)).and_then(|x| out(x.summary()))
                    }
                    "stop" => {
                        let wk = o.worker(&w).ok_or(format!("no worker {w}"))?;
                        spawn::stop(&o, Some(&r), &wk, false);
                        o.set_status(&w, "stopped");
                        let _ = super::ports::Ports::new(&o.dir).release(&w);
                        Ok(format!("stopped {w}"))
                    }
                    "events" => out(json!(o.events(if w.is_empty() { None } else { Some(w.as_str()) }, 30))),
                    x => Err(format!("action {x:?}: status, tick, rerun, reassign, stop or events")),
                }).await.map_err(|e| e.to_string())?
            }),
        ExtTool::new("orch_report", "orchestration", "For workers: report to the orchestrator. kind=checkpoint (label), done (items), final (text with the \
            result count), usage (request_id, cost), message (to, text).",
            obj(json!({"kind": {"type": "string", "enum": ["checkpoint", "done", "final", "usage", "message"]}, "label": s(), "items": arr(), "text": s(),
                       "to": s(), "request_id": s(), "cost": {"type": "number"}, "prompt": {"type": "integer"}, "completion": {"type": "integer"},
                       "msg_id": s()}), &["kind"]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let w = o.worker_for_agent(&c.agent.session, &c.agent.path).ok_or("you are not an orchestrated worker (spawned by orch_spawn)")?;
                let v = a(&c);
                let kind = st(&v, "kind");
                let to = if kind == "message" && !st(&v, "to").is_empty() { st(&v, "to") } else { "orch".into() };
                let text = match kind.as_str() {
                    "checkpoint" => st(&v, "label"),
                    "done" => strs(&v, "items").join("\n"),
                    _ => st(&v, "text"),
                };
                let (id, dup) = mailbox::send(&o, NewMsg { msg_id: Some(st(&v, "msg_id")).filter(|x| !x.is_empty()), from: w.name.clone(), to,
                                                            priority: "normal".into(), kind: kind.clone(), text, attachments: vec![] })?;
                o.touch(&w.name);
                if !dup {
                    if let Some(m) = mailbox::get(&o, &id) {
                        supervise::on_message(&o, &w, &m, &v);
                    }
                }
                supervise::pump(&o, Some(&c.runtime), 60.0);
                Ok(format!("reported {kind} (msg {id}{})", if dup { ", duplicate ignored" } else { "" }))
            }),
        ExtTool::new("orch_ledger", "orchestration", "Per-worker cost ledger + global cap: show | reconcile (vs the provider balance) | admit (est_usd).",
            obj(json!({"action": {"type": "string", "enum": ["show", "reconcile", "admit"]}, "worker": s(), "est_usd": {"type": "number"}}), &[]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let v = a(&c);
                match st(&v, "action").as_str() {
                    "" | "show" => out(ledger::summary(&o)),
                    "reconcile" => {
                        let src = balance_source(&c.runtime);
                        let tol = c.runtime.cfg.ext_config("orch")["drift_usd"].as_f64().unwrap_or(0.01);
                        let o2 = o.clone();
                        out(tokio::task::spawn_blocking(move || ledger::reconcile(&o2, src.as_ref(), tol)).await.map_err(|e| e.to_string())?)
                    }
                    "admit" => ledger::admit(&o, &st(&v, "worker"), num(&v, "est_usd").unwrap_or(0.0)).map(|_| "ok: within caps".to_string()),
                    x => Err(format!("action {x:?}: show, reconcile or admit")),
                }
            }),
        ExtTool::new("orch_cap_set", "orchestration", "Set the global orchestration spend cap in USD (0 = none); takes effect immediately.",
            obj(json!({"usd": {"type": "number"}}), &["usd"]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let usd = num(&a(&c), "usd").ok_or("usd is required")?;
                let prev = ledger::set_cap(&o, usd)?;
                Ok(format!("global cap ${prev} -> ${usd}"))
            }).consequential().root_only(),
        ExtTool::new("orch_evidence", "orchestration", "Re-check worker claims: check (recount artifacts vs claim) | aggregate (bundles .tgz per worker) | \
            contamination (grep outputs for holdout ids) | read (holdout-guarded file read).",
            obj(json!({"action": {"type": "string", "enum": ["check", "aggregate", "contamination", "read"]}, "worker": arr(), "claim": {"type": "integer"},
                       "artifacts": arr(), "bundles": {"type": "array", "items": {"type": "object", "properties": {"worker": s(), "path": s(), "claim": {"type": "integer"}}}},
                       "path": s()}), &[]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let v = a(&c);
                let wd = c.workdir.clone();
                tokio::task::spawn_blocking(move || evidence_check(&o, &v, &wd).and_then(out)).await.map_err(|e| e.to_string())?
            }),
        ExtTool::new("orch_holdout", "orchestration", "Register holdout data workers must not see: add (id, path?) | list.",
            obj(json!({"action": {"type": "string", "enum": ["add", "list"]}, "id": s(), "path": s(), "note": s()}), &[]),
            |c| async move {
                let o = orch(&c.runtime)?;
                let v = a(&c);
                match st(&v, "action").as_str() {
                    "add" => {
                        let p = st(&v, "path");
                        let p = if p.is_empty() { p } else { path_in(&c.workdir, &p).display().to_string() };
                        super::evidence::add_holdout(&o, &st(&v, "id"), &p, &st(&v, "note"))?;
                        Ok(format!("holdout {} registered", st(&v, "id")))
                    }
                    _ => out(json!(super::evidence::holdouts(&o).into_iter().map(|(i, p)| json!({"id": i, "path": p})).collect::<Vec<_>>())),
                }
            }).root_only(),
    ]
}

fn q(qs: &str, k: &str) -> String {
    qs.split('&').find_map(|kv| kv.split_once('=').filter(|(a, _)| *a == k).map(|(_, v)| v.replace('+', " "))).unwrap_or_default()
}

impl Extension for OrchExt {
    fn name(&self) -> &'static str {
        "orch"
    }
    fn tools(&self) -> Vec<ExtTool> {
        tools()
    }
    fn policies(&self) -> Vec<String> {
        vec!["For multi-worker jobs use orch_spawn (own dir, port, budget, checkpoints) and verify claimed results with orch_evidence before \
              reporting them.".into()]
    }
    fn mail_kinds(&self) -> Vec<&'static str> {
        vec!["checkpoint_missed", "stall", "lock_reclaimed", "follow_up", "interrupt", "escalation"]
    }
    fn start(&self, r: Arc<Runtime>) {
        let Ok(o) = orch(&r) else { return };
        let n = mailbox::recover(&o);
        if n > 0 {
            o.event("", "mail_recovered", &format!("{n} in-flight message(s) requeued after restart"));
        }
        let c = r.cfg.ext_config("orch");
        if let Some(cap) = c["global_cap_usd"].as_f64() {
            if o.kv("global_cap_usd").is_empty() {
                let _ = ledger::set_cap(&o, cap);
            }
        }
        let tick_s = c["tick_s"].as_f64().unwrap_or(5.0).max(1.0);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs_f64(tick_s)).await;
                if o.workers().is_empty() {
                    continue;
                }
                let (o2, r2, sc) = (o.clone(), r.clone(), cfg(&r));
                let _ = tokio::task::spawn_blocking(move || supervise::tick(&o2, Some(&r2), &sc)).await;
            }
        });
    }
    fn route(&self, r: Arc<Runtime>, req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
        let seg: Vec<String> = req.segments.clone();
        if seg.len() < 3 || seg[0] != "v1" || seg[1] != "orch" {
            return None;
        }
        let (method, body, qs) = (req.method.clone(), req.json(), req.query.clone());
        Some(Box::pin(async move {
            let o = match orch(&r) {
                Ok(o) => o,
                Err(e) => return ExtResponse::Json(500, json!({"error": e})),
            };
            let off = r.cfg.scheduler.utc_offset_min;
            let res: Result<Value, String> = tokio::task::spawn_blocking(move || match (method.as_str(), seg[2].as_str()) {
                ("GET", "workers") => Ok(supervise::status(&o)),
                ("GET", "events") => Ok(json!(o.events(Some(q(&qs, "worker")).filter(|x| !x.is_empty()).as_deref(), 100))),
                ("GET", "mail") => Ok(json!(mailbox::list(&o, &q(&qs, "worker"), &q(&qs, "state"), 100).iter().map(|m| m.json()).collect::<Vec<_>>())),
                ("POST", "mail") => mailbox::send(&o, NewMsg { msg_id: Some(st(&body, "msg_id")).filter(|x| !x.is_empty()), from: "api".into(),
                    to: st(&body, "to"), priority: st(&body, "priority"), kind: st(&body, "kind"), text: st(&body, "text"), attachments: strs(&body, "attachments") })
                    .map(|(id, dup)| { supervise::pump(&o, Some(&r), 60.0); json!({"msg_id": id, "duplicate": dup}) }),
                ("POST", "lint") => super::brief::lint(&st(&body, "brief"), &st(&body, "deadline"), num(&body, "budget_usd"), super::now(), off)
                    .map(|l| json!({"ok": true, "deadline": l.deadline, "budget_usd": l.budget_usd, "budget_tokens": l.budget_tokens, "warnings": l.warnings})),
                ("POST", "spawn") => {
                    let launch = if st(&body, "session").is_empty() { Launch::Prepare }
                                 else { Launch::Runtime { session: st(&body, "session"), parent: if st(&body, "parent").is_empty() { "/root".into() } else { st(&body, "parent") } } };
                    let home = o.home.display().to_string();
                    spec_from(&body, launch, &home, off).and_then(|sp| spawn::spawn(&o, Some(&r), &sp)).map(|w| w.summary())
                }
                ("POST", "tick") => Ok(json!({"actions": supervise::tick(&o, Some(&r), &cfg(&r))})),
                ("GET", "ledger") => Ok(ledger::summary(&o)),
                ("POST", "ledger") => ledger::record_json(&o, &st(&body, "worker"), &body).map(|new| json!({"recorded": new})),
                ("POST", "cap") => num(&body, "usd").ok_or("usd is required".to_string()).and_then(|u| ledger::set_cap(&o, u)).map(|p| json!({"previous": p})),
                ("POST", "evidence") => {
                    let home = o.home.display().to_string();
                    evidence_check(&o, &body, &home)
                }
                _ => Err("unknown orch route: GET workers|events|mail|ledger, POST mail|lint|spawn|tick|ledger|cap|evidence".into()),
            }).await.unwrap_or_else(|e| Err(e.to_string()));
            match res {
                Ok(v) => ExtResponse::Json(200, v),
                Err(e) => ExtResponse::Json(400, json!({"error": e})),
            }
        }))
    }
}
