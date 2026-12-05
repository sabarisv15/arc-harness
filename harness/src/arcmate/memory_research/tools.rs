//! The area's Extension: tools, policies, mail kind, HTTP routes, background jobs and behaviour hooks.

use super::model::{self, Caps, ModelRef};
use super::{arg_opt, arg_str, clip, intel_for, now_s, ok_json, Intel};
use crate::arcmate::ext::{BoxFut, ExtCall, ExtRequest, ExtResponse, ExtTool, Extension};
use crate::arcmate::runtime::{Agent, Runtime};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Area;

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}

fn args(c: &ExtCall) -> Value {
    Value::Object(c.args.clone())
}

fn intel(c: &ExtCall) -> Intel {
    intel_for(&c.runtime, &c.agent.session)
}

fn strs(a: &Value, k: &str) -> Vec<String> {
    match &a[k] {
        Value::Array(v) => v.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect(),
        Value::String(s) => s.split([',', '\n']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
        _ => vec![],
    }
}

fn num(a: &Value, k: &str, d: f64) -> f64 {
    a[k].as_f64().or_else(|| a[k].as_str().and_then(|s| s.parse().ok())).unwrap_or(d)
}

fn need_caps(a: &Value) -> Caps {
    let n = strs(a, "need_caps");
    let h = |k: &str| n.iter().any(|x| x == k);
    Caps { json_mode: h("json"), tools: h("tools"), vision: h("vision"), reasoning: h("reasoning"), long_context: h("long_context"), ..Default::default() }
}

/// Best model for a helper job by capability flags (falls back to any allowed model).
fn pick(r: &Arc<Runtime>, i: &Intel, need: &Caps, n: usize) -> Result<Vec<ModelRef>, String> {
    let mut v = model::select(r, i, need, n);
    if v.is_empty() {
        v = model::select(r, i, &Caps::default(), n);
    }
    if v.is_empty() { Err("no configured model is allowed by org policy".into()) } else { Ok(v) }
}

fn obj(props: Value, req: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": req})
}

fn s() -> Value {
    json!({"type": "string"})
}

fn sd(d: &str) -> Value {
    json!({"type": "string", "description": d})
}

fn arr() -> Value {
    json!({"type": "array", "items": {"type": "string"}})
}

fn guard_budget(i: &Intel) -> Result<(), String> {
    match super::usage::check_caps(i, 0.0) {
        super::usage::CapCheck::Block(m) => Err(format!("[budget] {m}")),
        _ => Ok(()),
    }
}

fn market(r: &Runtime) -> super::plugins::Market {
    let extra: Vec<PathBuf> = r.cfg.ext_config("memory_research")["marketplaces"].as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(PathBuf::from)).collect()).unwrap_or_default();
    super::plugins::Market::new(&r.cfg.home(), &extra)
}

fn skill_roots(r: &Runtime, i: &Intel) -> Vec<PathBuf> {
    let h = r.cfg.home();
    let mut v = vec![h.join("skills"), h.join("org").join("skills")];
    if let Some(p) = &i.id.project {
        v.push(h.join("projects").join(super::safe(p)).join("skills"));
    }
    v
}

fn find_skill(r: &Runtime, i: &Intel, a: &Value) -> Result<PathBuf, String> {
    if let Some(p) = arg_opt(a, "path") {
        let p = PathBuf::from(p);
        return Ok(if p.ends_with("SKILL.md") { p.parent().map(Path::to_path_buf).unwrap_or(p) } else { p });
    }
    let name = arg_str(a, "name");
    for root in skill_roots(r, i).into_iter().rev() {
        let d = root.join(&name);
        if d.join("SKILL.md").exists() {
            return Ok(d);
        }
    }
    Err(format!("skill '{name}' not found in user/project/org skill folders (pass path)"))
}

fn post_widget(r: &Arc<Runtime>, ag: &Agent, title: &str, body: &str, ext: &str) -> Result<(String, i64), String> {
    let name = format!("chart_{}_{}.{ext}", super::skills::kebab(if title.is_empty() { "view" } else { title }), (now_s() * 1000.0) as u64 % 100000);
    let p = Path::new(&ag.workdir).join(&name);
    std::fs::create_dir_all(&ag.workdir).map_err(|e| e.to_string())?;
    std::fs::write(&p, body).map_err(|e| e.to_string())?;
    let mime = if ext == "svg" { "image/svg+xml" } else { "text/html" };
    let id = r.store.add_artifact(&ag.session, &name, &p.display().to_string(), mime, body.len() as i64, "");
    r.post(&ag.session, "widget", title, &[json!({"artifact_id": id, "name": name, "inline": true, "url": format!("/v1/files/{id}")})]);
    Ok((p.display().to_string(), id))
}

fn tools() -> Vec<ExtTool> {
    let g = "memory_research";
    vec![
        // ---- 30 learned user context
        ExtTool::new("memory_consolidate", "memory", "Rebuild the learned user profile (preferences, facts, projects, people, style) from recent chats and memories; cited and versioned. dry_run previews.",
            obj(json!({"dry_run": {"type": "boolean"}, "all": {"type": "boolean", "description": "re-read all history"}, "show": {"type": "boolean", "description": "just show current profile"}}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                if a["show"] == json!(true) {
                    return Ok(super::memory::render(&super::memory::current(&i)));
                }
                let m = pick(&c.runtime, &i, &Caps::default(), 1).ok().and_then(|v| v.into_iter().next());
                let o = super::memory::consolidate(&i, &c.runtime.store, m, a["dry_run"] == json!(true), a["all"] == json!(true)).await?;
                Ok(format!("evidence={} model={} written={}\n{}", o.evidence, o.used_model, o.written, clip(&super::memory::render(&o.profile), 3000)))
            }),
        // ---- 31 scoping
        ExtTool::new("scope_settings", "memory", "Layered instructions/settings (builtin<org<user<project; org may lock keys). action: show|set|projects|recall (scoped memory search).",
            obj(json!({"action": sd("show|set|projects|recall"), "layer": sd("org|user|project"), "key": s(), "value": {}, "locked": {"type": "boolean"}, "query": s()}), &["action"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                match arg_str(&a, "action").as_str() {
                    "set" => ok_json(super::scope::set(&i, &arg_str(&a, "layer"), &arg_str(&a, "key"), a["value"].clone(), a["locked"] == json!(true))?),
                    "projects" => ok_json(json!(super::scope::projects(&i, &c.runtime.store))),
                    "recall" => ok_json(json!(super::scope::search_memories(&i, &c.runtime.store, &arg_str(&a, "query"), num(&a, "limit", 8.0) as usize))),
                    _ => ok_json(super::scope::resolve(&i)),
                }
            }),
        // ---- 32 teammates
        ExtTool::new("teammates", "agents", "Teammate directory (other sessions/agents). action: find (by need) | register (name, capabilities, description) | handoffs | update (id, status, note).",
            obj(json!({"action": sd("find|register|handoffs|update"), "need": s(), "name": s(), "capabilities": arr(), "description": s(), "id": s(), "status": sd("accepted|done|declined"), "note": s()}), &["action"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                match arg_str(&a, "action").as_str() {
                    "register" => ok_json(super::teammates::register(&i, &arg_str(&a, "name"), &c.agent.session, &strs(&a, "capabilities"), &arg_str(&a, "description"), "runtime")?),
                    "handoffs" => ok_json(json!(super::teammates::list(&i, a["open_only"] != json!(false)))),
                    "update" => ok_json(super::teammates::update(&i, &arg_str(&a, "id"), &arg_str(&a, "status"), &arg_str(&a, "note"))?),
                    _ => {
                        let dir = super::teammates::directory(&i, &c.runtime.store.sessions(50), &c.agent.session);
                        ok_json(json!(super::teammates::discover(&dir, &arg_str(&a, "need"), num(&a, "limit", 5.0) as usize)))
                    }
                }
            }),
        ExtTool::new("teammate_handoff", "agents", "Hand a task to another session with a structured brief; tracked until the teammate marks it done.",
            obj(json!({"to_session": s(), "goal": s(), "context": s(), "done_when": s(), "constraints": arr(), "artifacts": arr()}), &["to_session", "goal", "done_when"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let b = super::teammates::Brief::from(&a);
                let t = super::teammates::RuntimeTransport(c.runtime.clone());
                ok_json(super::teammates::handoff(&i, &t, &arg_str(&a, "to_session"), &b)?)
            }),
        // ---- 33 plugins
        ExtTool::new("plugin_market", "plugins", "Plugin marketplace (skills+connectors bundles). action: search (query) | installed.",
            obj(json!({"action": sd("search|installed"), "query": s()}), &[]),
            |c| async move {
                let a = args(&c);
                let m = market(&c.runtime);
                let i = intel(&c);
                let v = if arg_str(&a, "action") == "installed" { super::plugins::installed(&m) } else { super::plugins::search(&m, &arg_str(&a, "query")) };
                let v: Vec<Value> = v.into_iter().map(|mut p| {
                    let n = p["name"].as_str().unwrap_or("").to_string();
                    p["allowed"] = json!(super::admin::plugin_allowed(&i, &n));
                    p
                }).collect();
                ok_json(json!(v))
            }),
        ExtTool::new("plugin_manage", "plugins", "Install/update/uninstall a marketplace plugin, or pack local skills (+connectors) into a new plugin.",
            obj(json!({"action": sd("install|update|uninstall|pack"), "name": s(), "description": s(), "version": s(), "skills": json!({"type": "array", "items": {"type": "string"}, "description": "skill folder paths (pack)"}), "connectors": {"type": "object"}}), &["action", "name"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let m = market(&c.runtime);
                let name = arg_str(&a, "name");
                match arg_str(&a, "action").as_str() {
                    "install" | "update" => {
                        if !super::admin::plugin_allowed(&i, &name) {
                            return Err(format!("plugin '{name}' is not on the org allowlist"));
                        }
                        ok_json(super::plugins::install(&i, &m, &name, arg_str(&a, "action") == "update")?)
                    }
                    "uninstall" => ok_json(super::plugins::uninstall(&m, &name)?),
                    "pack" => {
                        let dirs: Vec<PathBuf> = strs(&a, "skills").into_iter().map(PathBuf::from).collect();
                        ok_json(super::plugins::pack(&m, &name, &arg_str(&a, "description"), arg_opt(&a, "version").as_deref().unwrap_or("0.1.0"), &dirs, &a["connectors"])?)
                    }
                    o => Err(format!("unknown action {o}")),
                }
            }).consequential(),
        // ---- 34 skills
        ExtTool::new("skill_author", "skills", "Write or update a skill (SKILL.md with validated frontmatter; old version kept). scope: user|project|org.",
            obj(json!({"name": s(), "description": sd("what it does + when to use it"), "body": sd("markdown instructions"), "scope": s(), "files": {"type": "object", "description": "{relative path: text}"}}), &["name", "description", "body"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let root = super::skills::scope_dir(&i, &c.runtime.cfg.home(), &arg_str(&a, "scope"))?;
                ok_json(super::skills::author(&root, &arg_str(&a, "name"), &arg_str(&a, "description"), &arg_str(&a, "body"), &a["files"])?)
            }),
        ExtTool::new("skill_check", "skills", "Lint a skill (name or path), repair it (repair:true), or audit all user/project/org skills (no name).",
            obj(json!({"name": s(), "path": s(), "repair": {"type": "boolean"}}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                if arg_opt(&a, "name").is_none() && arg_opt(&a, "path").is_none() {
                    return ok_json(json!(super::skills::audit(&skill_roots(&c.runtime, &i))));
                }
                let d = find_skill(&c.runtime, &i, &a)?;
                if a["repair"] == json!(true) { ok_json(super::skills::repair(&d)?) } else { ok_json(super::skills::lint(&d)) }
            }),
        // ---- 35 council / extraction / classification
        ExtTool::new("model_council", "models", "Ask several models (or perspectives) the same question, critique, and judge a final answer with agreement score.",
            obj(json!({"question": s(), "seats": {"type": "integer"}, "rounds": {"type": "integer"}, "need_caps": arr()}), &["question"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                guard_budget(&i)?;
                let seats = (num(&a, "seats", 3.0) as usize).clamp(1, 5);
                let ms = pick(&c.runtime, &i, &need_caps(&a), seats)?;
                let judge = pick(&c.runtime, &i, &Caps { reasoning: true, ..Default::default() }, 1)?.remove(0);
                let o = super::council::CouncilOpts { rounds: (num(&a, "rounds", 1.0) as usize).min(2), ..Default::default() };
                let v = super::council::council(&ms, &judge, &arg_str(&a, "question"), seats, &o).await?;
                Ok(clip(&serde_json::to_string(&v).unwrap_or_default(), 6000))
            }),
        ExtTool::new("structured_extract", "models", "Extract JSON matching a JSON schema from text or a file (chunked, validated, auto-repaired).",
            obj(json!({"schema": {"type": "object"}, "text": s(), "path": s(), "instruction": s()}), &["schema"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                guard_budget(&i)?;
                let text = match arg_opt(&a, "path") {
                    Some(p) => {
                        let p = if Path::new(&p).is_absolute() { PathBuf::from(p) } else { Path::new(&c.workdir).join(p) };
                        std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?
                    }
                    None => arg_str(&a, "text"),
                };
                let m = pick(&c.runtime, &i, &Caps { json_mode: true, ..Default::default() }, 1)?.remove(0);
                ok_json(super::council::extract(&m, &text, &a["schema"], &arg_str(&a, "instruction"), 2, 12000).await?)
            }),
        ExtTool::new("classify", "models", "Label texts with one (or several, multi:true) of the given labels; returns label + confidence per text.",
            obj(json!({"texts": arr(), "labels": {"description": "list of labels or {label: description}"}, "multi": {"type": "boolean"}}), &["texts", "labels"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                guard_budget(&i)?;
                let m = pick(&c.runtime, &i, &Caps { json_mode: true, ..Default::default() }, 1)?.remove(0);
                ok_json(super::council::classify(&m, &strs(&a, "texts"), &a["labels"], a["multi"] == json!(true), 2).await?)
            }),
        // ---- 36 research
        ExtTool::new("research_wide", "research", "Wide research: one row per entity x fields, every cell cited with a URL; saves .md and .csv to the workdir.",
            obj(json!({"entities": arr(), "fields": arr(), "hint": sd("what the table is for"), "fetch_pages": {"type": "integer"}, "name": sd("file stem")}), &["entities", "fields"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                guard_budget(&i)?;
                let (ents, fields) = (strs(&a, "entities"), strs(&a, "fields"));
                if ents.is_empty() || fields.is_empty() || ents.len() > 60 {
                    return Err("give 1..60 entities and at least one field".into());
                }
                let m = pick(&c.runtime, &i, &Caps { json_mode: true, ..Default::default() }, 1)?.remove(0);
                let o = super::research::WideOpts { fetch_pages: (num(&a, "fetch_pages", 2.0) as usize).min(4), ..Default::default() };
                let v = super::research::wide(&m, &super::research::WebSearcher, &ents, &fields, &arg_str(&a, "hint"), &o).await;
                let stem = super::skills::kebab(arg_opt(&a, "name").as_deref().unwrap_or("wide-research"));
                let dir = Path::new(&c.workdir);
                let _ = std::fs::create_dir_all(dir);
                let md = dir.join(format!("{stem}.md"));
                let csv = dir.join(format!("{stem}.csv"));
                std::fs::write(&md, v["markdown"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
                std::fs::write(&csv, v["csv"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
                Ok(format!("coverage {} | saved {} and {}\n{}", v["coverage"], md.display(), csv.display(), clip(v["markdown"].as_str().unwrap_or(""), 5000)))
            }),
        ExtTool::new("research_deep", "research", "Deep research on one question: plans queries, reads sources, writes a cited answer ([n] -> URL list).",
            obj(json!({"question": s(), "max_queries": {"type": "integer"}, "fetch_pages": {"type": "integer"}}), &["question"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                guard_budget(&i)?;
                let m = pick(&c.runtime, &i, &Caps { reasoning: true, ..Default::default() }, 1)?.remove(0);
                let v = super::research::deep(&m, &super::research::WebSearcher, &arg_str(&a, "question"), (num(&a, "max_queries", 4.0) as usize).clamp(1, 8), (num(&a, "fetch_pages", 3.0) as usize).min(6)).await;
                let mut out = v["report"].as_str().or(v["error"].as_str()).unwrap_or("").to_string();
                if let Some(src) = v["sources"].as_array() {
                    out += "\n\nSources:\n";
                    for (k, s) in src.iter().enumerate() {
                        out += &format!("[{}] {} {}\n", s["n"].as_u64().unwrap_or(k as u64 + 1), s["title"].as_str().unwrap_or(""), s["url"].as_str().unwrap_or(""));
                    }
                }
                Ok(clip(&out, 8000))
            }),
        // ---- 37 widgets
        ExtTool::new("chart_widget", "visualize", "Show an inline chart/table from data. type: bar|line|pie|kpi|table. series: [{name, values:[..]}]; rows for table.",
            obj(json!({"type": s(), "title": s(), "labels": arr(), "series": {"type": "array"}, "rows": {"type": "array"}, "unit": s(), "sources": arr()}), &["type"]),
            |c| async move {
                let a = args(&c);
                let spec = super::widgets::parse(&a)?;
                let (body, ext) = if matches!(spec.kind.as_str(), "bar" | "line" | "pie") { (super::widgets::svg(&spec), "svg") } else { (super::widgets::html(&spec), "html") };
                let (path, id) = post_widget(&c.runtime, &c.agent, &arg_str(&a, "title"), &body, ext)?;
                Ok(format!("widget shown inline (artifact {id}, {path}); {}", super::widgets::summary(&spec)))
            }),
        // ---- 38/85 usage
        ExtTool::new("budget", "usage", "Spend and token usage. action: status (caps + spend) | analytics (by model|day|session|project|kind) | alerts.",
            obj(json!({"action": sd("status|analytics|alerts"), "by": s(), "since_day": sd("YYYY-MM-DD"), "model": s(), "project": s()}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                match arg_str(&a, "action").as_str() {
                    "analytics" => {
                        let mut f = BTreeMap::new();
                        for k in ["model", "project", "session", "kind"] {
                            if let Some(v) = arg_opt(&a, k) {
                                f.insert(k.to_string(), v);
                            }
                        }
                        ok_json(super::usage::analytics(&i, arg_opt(&a, "by").as_deref().unwrap_or("model"), &f, arg_opt(&a, "since_day").as_deref()))
                    }
                    "alerts" => ok_json(json!(super::usage::alerts(&i, now_s() - 30.0 * 86400.0))),
                    _ => ok_json(status(&i)),
                }
            }),
        ExtTool::new("budget_set_cap", "usage", "Set a spend/token cap. scope user|project|org, period day|month, hard blocks model-heavy tools when reached.",
            obj(json!({"scope": s(), "id": s(), "period": s(), "usd": {"type": "number"}, "tokens": {"type": "integer"}, "hard": {"type": "boolean"}}), &["scope"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let scope = arg_str(&a, "scope");
                let id = arg_opt(&a, "id").or_else(|| match scope.as_str() {
                    "user" => Some(i.id.user.clone()),
                    "project" => i.id.project.clone(),
                    "org" => i.id.org.clone(),
                    _ => None,
                }).ok_or("id required for this scope")?;
                if scope == "org" {
                    let o = super::admin::load(&i, &id);
                    if !o.admins.is_empty() && !o.admins.contains(&i.id.user) {
                        return Err("only org admins can set org caps".into());
                    }
                }
                let cap = super::usage::Cap { scope, id, period: arg_opt(&a, "period").unwrap_or_else(|| "month".into()), usd: a["usd"].as_f64(),
                                              tokens: a["tokens"].as_i64(), hard: a["hard"] != json!(false) };
                super::usage::set_cap(&i, &cap)?;
                ok_json(status(&i))
            }).consequential().root_only(),
        // ---- 39 diagnostics
        ExtTool::new("self_check", "diagnostics", "Self-diagnostics: health checks (RAM, disk, models, stores), recent tool-failure patterns, clustered issue report.",
            obj(json!({"since_h": {"type": "number"}}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let since = now_s() - num(&a, "since_h", 24.0) * 3600.0;
                let models: Vec<String> = c.runtime.cfg.models.iter().map(|m| m.id.clone()).collect();
                let recent = recent_trace(&i, &c.agent.orch_sid, 40);
                let h = super::diag::health(&i, &models, &recent);
                let rep = super::diag::report(&i, &c.runtime.store.diagnostics(300), since);
                ok_json(json!({"health": h, "tool_issues": super::diag::tool_issues(&recent), "report": rep}))
            }),
        ExtTool::new("report_issue", "diagnostics", "Record a self-diagnosed problem (bug, wrong output, missing capability) so it is clustered and reviewed.",
            obj(json!({"kind": s(), "detail": s(), "severity": sd("low|medium|high")}), &["kind", "detail"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                ok_json(super::diag::record(&i, &arg_str(&a, "kind"), &arg_str(&a, "detail"), arg_opt(&a, "severity").as_deref().unwrap_or("medium")))
            }),
        // ---- 84 trace
        ExtTool::new("trace_search", "diagnostics", "Search full tool-call inputs/outputs of past runs (text or regex; filter by tool, session, errors). Then trace_read an id.",
            obj(json!({"query": s(), "regex": {"type": "boolean"}, "tool": s(), "session": s(), "errors_only": {"type": "boolean"}, "since_h": {"type": "number"}, "limit": {"type": "integer"}}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let q = super::trace::Query { text: arg_str(&a, "query"), regex: a["regex"] == json!(true), tool: arg_opt(&a, "tool"), session: arg_opt(&a, "session"),
                                              only_errors: a["errors_only"] == json!(true), since: a["since_h"].as_f64().map(|h| now_s() - h * 3600.0),
                                              limit: (num(&a, "limit", 10.0) as usize).clamp(1, 50) };
                ok_json(json!(super::trace::search(&i, &q)?))
            }),
        ExtTool::new("trace_read", "diagnostics", "Read one traced tool call in full (paged by offset/limit chars).",
            obj(json!({"id": s(), "offset": {"type": "integer"}, "limit": {"type": "integer"}}), &["id"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                super::trace::read(&i, &arg_str(&a, "id"), num(&a, "offset", 0.0) as usize, (num(&a, "limit", 4000.0) as usize).clamp(200, 20000))
                    .map(|v| serde_json::to_string(&v).unwrap_or_default()).ok_or_else(|| "no such trace id".into())
            }),
        // ---- 86 admin
        ExtTool::new("org_settings", "admin", "Org admin settings: show | audit | set key (admins, allowed_models, required_caps, default_skills, plugin_allowlist, monthly_usd_cap).",
            obj(json!({"action": sd("show|audit|set"), "org": s(), "key": s(), "value": {}}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let org = arg_opt(&a, "org").or_else(|| i.id.org.clone()).unwrap_or_else(|| "default".into());
                match arg_str(&a, "action").as_str() {
                    "set" => Err("use org_settings_set".into()),
                    "audit" => ok_json(json!(super::admin::audit(&i, &org))),
                    _ => ok_json(super::admin::to_json(&super::admin::load(&i, &org))),
                }
            }),
        ExtTool::new("org_settings_set", "admin", "Change one org setting (admins only; the first admin bootstraps). Audited.",
            obj(json!({"org": s(), "key": s(), "value": {}}), &["key", "value"]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                let org = arg_opt(&a, "org").or_else(|| i.id.org.clone()).unwrap_or_else(|| "default".into());
                ok_json(super::admin::to_json(&super::admin::set(&i, &org, &arg_str(&a, "key"), a["value"].clone())?))
            }).consequential().root_only(),
        // ---- 89 feedback
        ExtTool::new("feedback", "memory", "Record the user's feedback: rating up|down, optional correction (saved as a pinned memory), comment, tags. action stats shows totals.",
            obj(json!({"rating": s(), "message_id": {"type": "integer"}, "correction": s(), "comment": s(), "tags": arr(), "action": sd("record|stats")}), &[]),
            |c| async move {
                let (a, i) = (args(&c), intel(&c));
                if arg_str(&a, "action") == "stats" {
                    return ok_json(super::feedback::stats(&i, now_s() - 30.0 * 86400.0));
                }
                ok_json(super::feedback::capture(&i, &c.runtime.store, &super::feedback::Feedback::from(&a))?)
            }),
    ]
    .into_iter()
    .map(|mut t| {
        if t.group.is_empty() {
            t.group = g.into();
        }
        t
    })
    .collect()
}

pub fn status(i: &Intel) -> Value {
    let rows = super::usage::all_rows(i);
    let now = now_s();
    let caps: Vec<Value> = super::usage::caps(i).iter().map(|c| {
        let (usd, tok) = super::usage::spent(&rows, c, now);
        json!({"scope": c.scope, "id": c.id, "period": c.period, "cap_usd": c.usd, "cap_tokens": c.tokens, "hard": c.hard,
               "spent_usd": (usd * 10000.0).round() / 10000.0, "spent_tokens": tok})
    }).collect();
    let chk = match super::usage::check_caps(i, 0.0) {
        super::usage::CapCheck::Ok => json!("ok"),
        super::usage::CapCheck::Warn(w) => json!({"warn": w}),
        super::usage::CapCheck::Block(b) => json!({"blocked": b}),
    };
    json!({"caps": caps, "state": chk, "today": super::usage::analytics(i, "model", &BTreeMap::new(), Some(&super::ymd(now)))["total"]})
}

/// Last `n` traced tool calls of an orchestrator session (from the harness trajectory).
fn recent_trace(i: &Intel, orch_sid: &str, n: usize) -> Vec<Value> {
    let mut v = vec![];
    for d in super::trace::traj_dirs() {
        let p = d.join(format!("{orch_sid}.jsonl"));
        if p.exists() {
            v = super::trace::trajectory_tail(&p, 1024 * 1024, n);
            break;
        }
    }
    if v.is_empty() {
        v = super::read_jsonl(&super::trace::dir(i).join(format!("{}.jsonl", super::safe(orch_sid))));
    }
    let k = v.len().saturating_sub(n);
    v.split_off(k)
}

static NUDGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static FLAGGED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn once(set: &Mutex<Option<HashSet<String>>>, key: String) -> bool {
    let mut g = set.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let s = g.get_or_insert_with(HashSet::new);
    if s.len() > 5000 {
        s.clear();
    }
    s.insert(key)
}

/// Tools that spend model tokens; a hard budget cap blocks them.
const HEAVY: [&str; 7] = ["spawn_agent", "model_council", "structured_extract", "classify", "research_wide", "research_deep", "council"];

fn plugin_of(name: &str) -> Option<&str> {
    // plugin skills are "<plugin>:<skill>", plugin connectors "plugin:<plugin>:<server>" or "<plugin>__<tool>"
    let n = name.strip_prefix("plugin:").unwrap_or(name);
    n.split_once(':').map(|(p, _)| p)
}

fn http_query(q: &str, k: &str) -> Option<String> {
    q.split('&').find_map(|kv| kv.split_once('=').filter(|(a, _)| *a == k).map(|(_, v)| v.replace('+', " ")))
}

impl Extension for Area {
    fn name(&self) -> &'static str {
        "memory_research"
    }
    fn tools(&self) -> Vec<ExtTool> {
        tools()
    }
    fn policies(&self) -> Vec<String> {
        vec![
            "For tables over many entities use research_wide (cited cells); for one hard question use research_deep; cite URLs, never invent them.".into(),
            "When the user corrects or rates you, call feedback (corrections become pinned memories). Use model_council only for high-stakes or contested answers.".into(),
            "To delegate to another session use teammates find then teammate_handoff with a clear done_when; mark received handoffs done via teammates update.".into(),
        ]
    }
    fn mail_kinds(&self) -> Vec<&'static str> {
        vec![super::teammates::KIND]
    }
    fn format_mail(&self, from: &str, kind: &str, text: &str) -> Option<String> {
        (kind == super::teammates::KIND).then(|| format!("[handoff from {from}]\n{text}\nWhen finished: teammates action=update status=done with a short note."))
    }
    fn route(&self, r: Arc<Runtime>, req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
        let seg: Vec<&str> = req.segments.iter().map(String::as_str).collect();
        if seg.len() < 3 || seg[0] != "v1" || seg[1] != "memory_research" {
            return None;
        }
        let what = seg[2].to_string();
        let method = req.method.clone();
        let body = req.json();
        let query = req.query.clone();
        let session = http_query(&query, "session").unwrap_or_else(|| "api".into());
        Some(Box::pin(async move {
            let i = intel_for(&r, &session);
            let since = now_s() - 30.0 * 86400.0;
            match (method.as_str(), what.as_str()) {
                ("POST", "feedback") => match super::feedback::capture(&i, &r.store, &super::feedback::Feedback::from(&body)) {
                    Ok(v) => ExtResponse::Json(200, v),
                    Err(e) => ExtResponse::Json(400, json!({"error": e})),
                },
                ("GET", "feedback") => ExtResponse::Json(200, super::feedback::stats(&i, since)),
                ("GET", "usage") => {
                    let by = http_query(&query, "by").unwrap_or_else(|| "day".into());
                    ExtResponse::Json(200, json!({"status": status(&i), "analytics": super::usage::analytics(&i, &by, &BTreeMap::new(), http_query(&query, "since").as_deref())}))
                }
                ("GET", "diagnostics") => ExtResponse::Json(200, super::diag::report(&i, &r.store.diagnostics(300), since)),
                ("GET", "health") => {
                    let models: Vec<String> = r.cfg.models.iter().map(|m| m.id.clone()).collect();
                    ExtResponse::Json(200, super::diag::health(&i, &models, &[]))
                }
                ("GET", "trace") => {
                    let q = super::trace::Query { text: http_query(&query, "q").unwrap_or_default(), tool: http_query(&query, "tool"),
                                                  session: http_query(&query, "in"), only_errors: http_query(&query, "errors").is_some(), limit: 20, ..Default::default() };
                    match super::trace::search(&i, &q) {
                        Ok(v) => ExtResponse::Json(200, json!(v)),
                        Err(e) => ExtResponse::Json(400, json!({"error": e})),
                    }
                }
                ("GET", "profile") => ExtResponse::Json(200, super::memory::current(&i)),
                ("GET", "org") => ExtResponse::Json(200, super::admin::to_json(&super::admin::load(&i, i.id.org.as_deref().unwrap_or("default")))),
                _ => ExtResponse::Json(404, json!({"error": "unknown memory_research route", "routes": ["POST feedback", "GET feedback|usage|diagnostics|health|trace?q=|profile|org"]})),
            }
        }))
    }
    fn start(&self, r: Arc<Runtime>) {
        tokio::spawn(async move { background(r).await });
    }
    fn turn_context(&self, r: &Runtime, session: &str, user_text: &str) -> Option<String> {
        let i = intel_for(r, session);
        let mut out = vec![];
        let (score, hits) = super::diag::frustration(user_text);
        if score >= 0.6 {
            let _ = super::diag::record(&i, "user_frustration", &format!("{} | {}", hits.join(","), clip(user_text, 200)), "medium");
            out.push("The user sounds frustrated: acknowledge briefly, then fix the issue directly.".to_string());
        }
        // the scoped context block once per session (it is stable), not on every message
        if once(&FLAGGED, format!("ctx:{session}")) {
            let b = super::scope::context_block(&i);
            if !b.trim().is_empty() {
                out.push(clip(&b, 1500));
            }
        }
        if let super::usage::CapCheck::Warn(w) = super::usage::check_caps(&i, 0.0) {
            if let Some(w0) = w.first() {
                if once(&FLAGGED, format!("warn:{session}:{w0}")) {
                    out.push(format!("Budget: {}", w.join("; ")));
                }
            }
        }
        (!out.is_empty()).then(|| out.join("\n"))
    }
    fn nudges(&self, _r: &Runtime, agent: &Agent) -> Vec<String> {
        let mut v = vec![];
        for d in super::trace::traj_dirs() {
            let p = d.join(format!("{}.jsonl", agent.orch_sid));
            if !p.exists() {
                continue;
            }
            // only the tail matters: read the last 256 KB
            let tail = super::trace::trajectory_tail(&p, 256 * 1024, 12);
            let calls = agent.tool_calls.load(std::sync::atomic::Ordering::Relaxed);
            for iss in super::diag::tool_issues(&tail) {
                let key = format!("{}:{}:{}:{}", agent.orch_sid, iss["kind"], iss["tool"], calls / 12);
                if once(&NUDGED, key) {
                    if let Some(n) = iss["nudge"].as_str() {
                        v.push(n.to_string());
                    }
                }
            }
            break;
        }
        v
    }
    fn route_model(&self, r: &Runtime, _task: &str) -> Option<String> {
        let c = r.cfg.ext_config("memory_research");
        let org = c["org"].as_str()?;
        let i = Intel::open(r.cfg.home().join("memory_research"), super::Identity { user: "owner".into(), org: Some(org.into()), ..Default::default() });
        let ok = |ep: &crate::arcmate::config::ModelEndpoint| super::admin::check_model(&i, &ep.id, &model::caps_of(ep)).is_ok();
        let def = r.cfg.models.iter().find(|m| m.id == r.cfg.default_model);
        if def.map(ok).unwrap_or(false) {
            return None;
        }
        r.cfg.models.iter().find(|m| ok(m)).map(|m| m.id.clone())
    }
    fn allowed(&self, r: &Runtime, session: &str, kind: &str, name: &str) -> Result<(), String> {
        let i = intel_for(r, session);
        if kind == "skill" || kind == "connector" {
            if let Some(p) = plugin_of(name) {
                if !super::admin::plugin_allowed(&i, p) {
                    return Err(format!("plugin '{p}' is not allowed by the org admin"));
                }
            }
        }
        if kind == "tool" && HEAVY.contains(&name) {
            guard_budget(&i)?;
        }
        Ok(())
    }
}

async fn background(r: Arc<Runtime>) {
    let c = r.cfg.ext_config("memory_research");
    let every_h = c["consolidate_every_h"].as_f64().unwrap_or(24.0);
    let min_new = c["consolidate_min_new"].as_u64().unwrap_or(20) as usize;
    let mut tick: u64 = 0;
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(if tick == 0 { 20 } else { 60 })).await;
        tick += 1;
        let i = intel_for(&r, "background");
        super::feedback::ingest_core(&i, &r.store);
        for a in super::usage::fire_alerts(&i) {
            let text = a["text"].as_str().map(String::from).unwrap_or_else(|| a.to_string());
            if let Some(s) = r.live_sessions().first() {
                r.post(s, "notice", &text, &[]);
            }
        }
        if every_h > 0.0 && tick % 10 == 1 && super::memory::due(&i, &r.store, every_h, min_new) {
            let m = pick(&r, &i, &Caps::default(), 1).ok().and_then(|v| v.into_iter().next());
            match super::memory::consolidate(&i, &r.store, m, false, false).await {
                Ok(o) => r.store.diag("background", "memory_consolidated", &format!("evidence={} model={}", o.evidence, o.used_model)),
                Err(e) => r.store.diag("background", "memory_consolidate_failed", &clip(&e, 300)),
            }
        }
    }
}
