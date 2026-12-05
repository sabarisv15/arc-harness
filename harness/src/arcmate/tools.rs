//! ArcMate's tools. A small core set is always in the model's tool list (channel, plan, team, memory, catalog, code
//! mode); everything else is a deferred tool: listed by `tool_catalog` (searchable) and called through `use_tool`,
//! so its schema costs tokens only when used. The harness's own tools (bash, files, web, browser, documents, skills,
//! confirmations) are reused unchanged.
//!
//! Harness tools are plain fn pointers, so each ArcMate tool finds its agent from `ctx.session_id` (the agent's
//! orchestrator session) through the process runtime.

use super::config::ArcMateConfig;
use super::runtime::{rt, Agent, Runtime, SpawnOpts};
use super::store::now;
use crate::tools::{Tool, ToolContext, ToolFuture};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub type Args = Map<String, Value>;

pub fn s<'a>(a: &'a Args, k: &str) -> &'a str {
    a.get(k).and_then(|v| v.as_str()).unwrap_or("")
}
fn b(a: &Args, k: &str) -> Option<bool> {
    a.get(k).and_then(|v| v.as_bool())
}
fn n(a: &Args, k: &str) -> Option<i64> {
    a.get(k).and_then(|v| v.as_i64().or_else(|| v.as_str().and_then(|x| x.parse().ok())))
}
fn list(a: &Args, k: &str) -> Vec<String> {
    match a.get(k) {
        Some(Value::Array(v)) => v.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        Some(Value::String(x)) if !x.is_empty() => vec![x.clone()],
        _ => vec![],
    }
}

/// The agent a tool call belongs to.
fn me(ctx: &ToolContext) -> Result<(Arc<Runtime>, Arc<Agent>), String> {
    let r = rt().ok_or("ArcMate runtime is not running")?.clone();
    let a = r.agent_by_sid(&ctx.session_id).ok_or("this tool works only inside an ArcMate agent")?;
    Ok((r, a))
}

/// A file path given by the model, inside `workdir` (relative) or absolute under the ArcMate home / workdir.
pub fn resolve_in(workdir: &str, p: &str) -> Option<PathBuf> {
    // `/work/...` is the workspace as the sandboxed shell sees it
    let p = match p.strip_prefix("/work/") {
        Some(rest) if !Path::new(p).exists() => rest,
        _ => p,
    };
    let pb = if Path::new(p).is_absolute() { PathBuf::from(p) } else { Path::new(workdir).join(p) };
    let pb = pb.canonicalize().ok()?;
    pb.is_file().then_some(pb)
}

pub fn plugins(home: &Path) -> Vec<crate::plugins::Plugin> {
    let dir = home.join("plugins");
    let data = home.join("plugin-data");
    std::fs::read_dir(&dir).map(|rd| rd.flatten().filter(|e| e.path().is_dir())
        .filter_map(|e| crate::plugins::load_dir(&e.path(), &data).ok()).collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ tool table

#[derive(Clone)]
pub struct Spec {
    pub name: &'static str,
    pub group: &'static str,
    pub desc: &'static str,
    pub params: Arc<dyn Fn() -> Value + Send + Sync>,
    /// in the model's tool list from the start (false = deferred: tool_catalog + use_tool)
    pub core: bool,
    pub root_only: bool,
    /// needs the user's confirmation before it acts
    pub consequential: bool,
}

fn obj(props: Value, req: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": req})
}
fn st(d: &str) -> Value {
    json!({"type": "string", "description": d})
}

macro_rules! spec {
    ($name:literal, $group:literal, $core:expr, $root:expr, $cons:expr, $desc:literal, $params:expr) => {
        Spec { name: $name, group: $group, desc: $desc, params: Arc::new(|| $params), core: $core, root_only: $root, consequential: $cons }
    };
}

/// Built-in tools an extension replaced (their handlers stay for compatibility but are no longer offered).
pub const SUPERSEDED: &[&str] = &["council", "extract", "diagnostic", "usage_report", "connectors", "notify", "deploy_website",
                                  "desktop", "device", "generate_media"];

/// Built-in tools plus every extension's tools (`ext.rs`; extension tools are always deferred).
pub fn specs() -> Vec<Spec> {
    static EXT: std::sync::OnceLock<Vec<Spec>> = std::sync::OnceLock::new();
    let ext = EXT.get_or_init(|| super::ext::tools().iter().map(|t| {
        let p = t.parameters.clone();
        Spec { name: Box::leak(t.name.clone().into_boxed_str()), group: Box::leak(t.group.clone().into_boxed_str()),
               desc: Box::leak(t.description.clone().into_boxed_str()), params: Arc::new(move || p.clone()), core: false,
               root_only: t.root_only, consequential: t.consequential }
    }).collect());
    let mut v: Vec<Spec> = builtin_specs().into_iter().filter(|x| !SUPERSEDED.contains(&x.name)).collect();
    v.extend(ext.iter().cloned());
    v
}

pub fn builtin_specs() -> Vec<Spec> {
    vec![
        // ---- channel and plan
        spec!("send_message", "channel", true, true, false,
              "Send the user a message now (checkpoint update or partial result) while you keep working. Your final \
               answer is sent automatically; do not repeat it here. Optional `files` are shared with it.",
              obj(json!({"text": st("the message"), "files": {"type": "array", "items": {"type": "string"}, "description": "file paths to share"}}), &["text"])),
        spec!("update_plan", "plan", true, false, false,
              "Set your step plan: a list of {step, status} with status pending, in_progress or completed (one in_progress).",
              obj(json!({"plan": {"type": "array", "items": {"type": "object", "properties": {"step": {"type": "string"},
                      "status": {"type": "string", "enum": ["pending", "in_progress", "completed"]}}, "required": ["step", "status"]}},
                      "explanation": st("why the plan changed (optional)")}), &["plan"])),
        spec!("share_file", "channel", true, true, false,
              "Deliver a file to the user (saved as a versioned artifact by name).",
              obj(json!({"path": st("file path"), "name": st("artifact name (default: file name)"), "message": st("short note")}), &["path"])),
        // ---- team
        spec!("spawn_agent", "team", true, false, false,
              "Start a helper agent on a self-contained task; returns at once, the helper reports back by mail. The brief \
               must hold Objective, Context, Deliverable, Boundaries, Done-when.",
              obj(json!({"name": st("short task name, e.g. research_a (becomes /root/research_a)"), "task": st("the full brief"),
                         "model": st("model id override (see list_models)"), "effort": st("reasoning effort override"),
                         "isolated": {"type": "boolean", "description": "own empty workspace (it cannot see your files; pass what it needs as attachments). Default: shares your workspace; use lease for shared files"},
                         "attachments": {"type": "array", "items": {"type": "string"}, "description": "files to hand over"}}), &["name", "task"])),
        spec!("message_agent", "team", true, false, false,
              "Send mail to another agent of this session (/root or /root/<name>). priority high wakes it or reaches it mid-turn; low waits for its next turn.",
              obj(json!({"target": st("agent path"), "message": st("text"), "priority": {"type": "string", "enum": ["high", "low"]},
                         "attachments": {"type": "array", "items": {"type": "string"}}, "name": st("new display name for the target")}), &["target", "message"])),
        spec!("list_agents", "team", true, false, false, "List this session's agents with status, model and usage.",
              obj(json!({"path_prefix": st("optional filter")}), &[])),
        spec!("interrupt_agent", "team", true, false, false, "Stop a helper's running turn; close=true also retires it.",
              obj(json!({"target": st("agent path"), "close": {"type": "boolean"}}), &["target"])),
        spec!("wait_agents", "team", true, false, false,
              "Block until the named helpers (all when empty) are idle or timeout_s passes, then return their latest reports. \
               Use only when you have nothing else to do.",
              obj(json!({"targets": {"type": "array", "items": {"type": "string"}}, "timeout_s": {"type": "integer"}}), &[])),
        // ---- memory
        spec!("memory_search", "memory", true, false, false,
              "Search long-term memory (records + wiki) and, with history=true, past sessions' messages.",
              obj(json!({"query": st("words to find"), "history": {"type": "boolean"}, "limit": {"type": "integer"}}), &["query"])),
        spec!("memory_save", "memory", true, false, false,
              "Save a durable fact, preference or lesson about the user or their work for future sessions.",
              obj(json!({"title": st("short title"), "body": st("the fact"), "kind": {"type": "string", "enum": ["preference", "fact", "project", "lesson", "contact"]},
                         "tags": st("comma separated"), "pinned": {"type": "boolean", "description": "always in context"},
                         "scope": st("global (default) or project:<name>")}), &["title", "body"])),
        // ---- catalog and code mode
        spec!("tool_catalog", "catalog", true, false, false,
              "Search the deferred tools (memory admin, wiki, history, automations, artifacts, credentials, connectors, websites, \
               media, models, sessions, desktop, device, git, diagnostics, usage...). Returns names, descriptions and argument schemas.",
              obj(json!({"query": st("what you need, e.g. 'schedule reminder'"), "limit": {"type": "integer"}}), &[])),
        spec!("use_tool", "catalog", true, false, false, "Call a deferred tool found with tool_catalog.",
              obj(json!({"name": st("tool name"), "arguments": {"type": "object"}}), &["name"])),
        spec!("exec", "code", true, false, false,
              "Run a JavaScript cell (top-level await) that calls tools as `await tools.<name>({...})` (each returns the tool's \
               text output; JSON outputs are parsed). Only text(value) output comes back; use it to loop over many calls \
               and return just what matters. Cells run up to timeout_s (default 120); a cell still running returns a cell_id for exec_wait.",
              obj(json!({"code": st("JavaScript source"), "timeout_s": {"type": "integer"}}), &["code"])),
        spec!("exec_wait", "code", true, false, false, "Wait for a running exec cell; terminate=true cancels it.",
              obj(json!({"cell_id": st("id from exec"), "terminate": {"type": "boolean"}, "timeout_s": {"type": "integer"}}), &["cell_id"])),
        // ---- deferred: memory and wiki
        spec!("memory_read", "memory", false, false, false, "Read memory records by id, or list (pinned first) when no id.",
              obj(json!({"id": {"type": "integer"}, "scope": st("filter")}), &[])),
        spec!("memory_update", "memory", false, false, false, "Change a memory record.",
              obj(json!({"id": {"type": "integer"}, "title": st(""), "body": st(""), "tags": st(""), "pinned": {"type": "boolean"}}), &["id"])),
        spec!("memory_forget", "memory", false, false, false, "Delete a memory record (or a wiki page with slug).",
              obj(json!({"id": {"type": "integer"}, "slug": st("wiki page")}), &[])),
        spec!("wiki_write", "memory", false, false, false, "Create or replace a wiki page (Markdown) in the user's long-term wiki.",
              obj(json!({"slug": st("page id, e.g. user-profile"), "title": st(""), "body": st("Markdown"), "scope": st("global or project:<name>")}), &["slug", "body"])),
        spec!("wiki_read", "memory", false, false, false, "Read a wiki page, or list pages when no slug.",
              obj(json!({"slug": st("")}), &[])),
        spec!("learn", "memory", false, false, false,
              "Record a learning about the user (consolidated into the wiki page user-profile and shown in future context).",
              obj(json!({"learning": st("one sentence")}), &["learning"])),
        // ---- automations
        spec!("schedule", "automations", false, false, false,
              "Create an automation that wakes you later and continues this conversation: kind once (at='YYYY-MM-DD HH:MM' local \
               or in_minutes), cron (cron='m h dom mon dow', local time), or event (event='webhook:<name>' / 'pr:<owner/repo#n>').",
              obj(json!({"kind": {"type": "string", "enum": ["once", "cron", "event"]}, "prompt": st("what to do when it fires"),
                         "at": st(""), "in_minutes": {"type": "number"}, "cron": st(""), "event": st(""), "name": st("label")}), &["kind", "prompt"])),
        spec!("lease", "team", false, false, false,
              "Lease a shared resource before using it so agents do not collide: action acquire | release | list; resource \
               like port:8080, file:report.md, build. Leases expire after ttl_s (default 1800).",
              obj(json!({"action": {"type": "string", "enum": ["acquire", "release", "list"]}, "resource": st(""),
                         "ttl_s": {"type": "number"}, "note": st("what it is for")}), &["action"])),
        spec!("list_automations", "automations", false, false, false, "List automations (this session; all=true for every session).",
              obj(json!({"all": {"type": "boolean"}}), &[])),
        spec!("update_automation", "automations", false, false, false, "Pause, resume or delete an automation.",
              obj(json!({"id": st(""), "action": {"type": "string", "enum": ["pause", "resume", "delete"]}}), &["id", "action"])),
        // ---- artifacts
        spec!("list_artifacts", "artifacts", false, false, false, "List this session's shared files; name= shows that file's version history.",
              obj(json!({"name": st("")}), &[])),
        // ---- credentials
        spec!("list_credentials", "credentials", false, false, false, "List saved credentials (names, env var, hosts; never values).", obj(json!({}), &[])),
        spec!("request_credential", "credentials", false, true, false,
              "Ask the user to enter a secret in a secure form (the value never enters this conversation). Returns its handle.",
              obj(json!({"name": st("handle name, e.g. github_token"), "description": st("what it is for"), "env": st("env var to inject"),
                         "hosts": st("hosts it is for")}), &["name", "description"])),
        spec!("run_with_credential", "credentials", false, false, false,
              "Run a shell command with a saved credential injected as an env var (value redacted from the output). Handles of \
               the form custom-cred:... run through the platform credential proxy.",
              obj(json!({"credential": st("handle name"), "command": st("bash command"), "timeout_s": {"type": "integer"}}), &["credential", "command"])),
        // ---- connectors and notifications
        spec!("connectors", "connectors", false, false, false,
              "List connectors (MCP servers in the ArcMate home, CLIs) with status; action=connect shows a connect card to the user.",
              obj(json!({"action": {"type": "string", "enum": ["list", "connect", "set_default"]}, "id": st("connector id"), "account": st("")}), &[])),
        spec!("notify", "connectors", false, false, true,
              "Send a notification or email through a connector (needs the user's confirmation). Without a connector it is \
               written to the outbox.",
              obj(json!({"channel": st("email, slack, push ..."), "to": st("recipient"), "subject": st(""), "body": st("")}), &["channel", "body"])),
        // ---- websites, widgets, media
        spec!("deploy_website", "web", false, false, true,
              "Publish a static site folder (needs confirmation) and get its URL.",
              obj(json!({"path": st("folder with index.html"), "name": st("site name")}), &["path", "name"])),
        spec!("render_widget", "web", false, false, false, "Save an inline HTML or SVG widget and share it with the user.",
              obj(json!({"html": st("HTML or SVG"), "title": st("")}), &["html"])),
        spec!("generate_media", "media", false, false, false,
              "Generate an image or speech through the configured media endpoint (off unless configured).",
              obj(json!({"kind": {"type": "string", "enum": ["image", "speech", "video"]}, "prompt": st(""), "path": st("output file")}), &["kind", "prompt"])),
        // ---- models and analysis
        spec!("list_models", "models", false, false, false, "List configured models with capability flags and prices.", obj(json!({}), &[])),
        spec!("council", "models", false, false, false,
              "Ask several models the same question and get their answers side by side (model council).",
              obj(json!({"question": st(""), "models": {"type": "array", "items": {"type": "string"}}}), &["question"])),
        spec!("extract", "models", false, false, false,
              "Structured extraction or classification: returns JSON matching `schema` (or one of `labels`) for `text`.",
              obj(json!({"text": st(""), "instruction": st(""), "schema": {"type": "object"}, "labels": {"type": "array", "items": {"type": "string"}}}), &["text"])),
        // ---- sessions (teammate discovery)
        spec!("list_sessions", "sessions", false, false, false, "List other ArcMate sessions (teammates) with title and status.",
              obj(json!({"limit": {"type": "integer"}}), &[])),
        spec!("message_session", "sessions", false, true, false,
              "Send mail to another session's /root (hand off work or ask a teammate).",
              obj(json!({"session": st("session id"), "message": st("")}), &["session", "message"])),
        spec!("transfer_file", "sessions", false, false, false,
              "Copy a file to another agent's workspace in this session (or another session's workspace).",
              obj(json!({"path": st(""), "to_agent": st("agent path"), "to_session": st("")}), &["path"])),
        // ---- skills
        spec!("create_skill", "skills", false, false, false,
              "Author a skill: writes <home>/skills/<name>/SKILL.md (user scope) so it is listed from the next turn.",
              obj(json!({"name": st("kebab-case"), "description": st("when to load it"), "body": st("Markdown instructions")}), &["name", "description", "body"])),
        // ---- git
        spec!("git_pr", "git", false, false, true,
              "Open a draft pull request with gh for the current branch (dry_run=true shows the command only).",
              obj(json!({"repo_dir": st(""), "title": st(""), "body": st(""), "base": st(""), "dry_run": {"type": "boolean"}}), &["repo_dir", "title"])),
        // ---- desktop and device (platform interfaces)
        spec!("desktop", "desktop", false, false, false,
              "Virtual desktop: action screenshot | click x y | type text | key name | handoff (ask the user to take over for login/2FA).",
              obj(json!({"action": st(""), "x": {"type": "integer"}, "y": {"type": "integer"}, "text": st("")}), &["action"])),
        spec!("device", "device", false, false, true,
              "Phone actions: alarm, reminder, calendar_event, call (interface; needs a paired device).",
              obj(json!({"action": st(""), "when": st(""), "title": st(""), "to": st("")}), &["action"])),
        // ---- self
        spec!("diagnostic", "self", false, false, false, "Record a self-diagnostic (broken tool, repeated failure, user frustration).",
              obj(json!({"kind": st(""), "detail": st("")}), &["kind", "detail"])),
        spec!("usage_report", "self", false, false, false, "Token and cost usage (this session, or all=true).", obj(json!({"all": {"type": "boolean"}}), &[])),
        spec!("set_profile", "self", false, true, false, "Update your persistent profile (user_name, style, instructions).",
              obj(json!({"field": {"type": "string", "enum": ["user_name", "style", "instructions"]}, "value": st("")}), &["field", "value"])),
    ]
}

pub fn spec(name: &str) -> Option<Spec> {
    specs().into_iter().find(|s| s.name == name)
}

// ------------------------------------------------------------------ registration

macro_rules! core_tools {
    ($($name:literal => $f:ident),* $(,)?) => {
        $(fn $f<'a>(ctx: &'a ToolContext, a: Args) -> ToolFuture<'a> { dispatch($name, ctx, a) })*
        const CORE_FNS: &[(&str, crate::tools::RunFn)] = &[$(($name, $f)),*];
    };
}

core_tools! {
    "send_message" => t_send_message, "update_plan" => t_update_plan, "share_file" => t_share_file,
    "spawn_agent" => t_spawn, "message_agent" => t_message_agent, "list_agents" => t_list_agents,
    "interrupt_agent" => t_interrupt, "wait_agents" => t_wait, "memory_search" => t_msearch, "memory_save" => t_msave,
    "tool_catalog" => t_catalog, "use_tool" => t_use, "exec" => t_exec, "exec_wait" => t_exec_wait,
}

/// The core tools as harness tools (deferred ones are reached only through use_tool / exec).
pub fn tools() -> Vec<Tool> {
    let all = specs();
    CORE_FNS.iter().filter_map(|(name, f)| {
        let sp = all.iter().find(|s| s.name == *name)?;
        Some(Tool { name: sp.name, description: sp.desc.split_whitespace().collect::<Vec<_>>().join(" "), parameters: (sp.params)(),
                    run: *f, read_only: matches!(sp.group, "memory") && sp.name == "memory_search", schema_fn: None, available: None })
    }).collect()
}

/// What an agent sees in its tool list.
pub fn allowlist(cfg: &ArcMateConfig, sub: bool, may_spawn: bool) -> Vec<String> {
    let mut v: Vec<String> = cfg.harness_tools.clone();
    if sub {
        v.retain(|t| t != "ask_user");
    }
    for sp in specs().iter().filter(|s| s.core) {
        if sub && sp.root_only {
            continue;
        }
        if !may_spawn && sp.name == "spawn_agent" {
            continue;
        }
        v.push(sp.name.to_string());
    }
    v
}

// ------------------------------------------------------------------ dispatch

/// Run an ArcMate tool by name (core or deferred). The harness tools go through `call_any`.
pub fn dispatch<'a>(name: &'a str, ctx: &'a ToolContext, a: Args) -> ToolFuture<'a> {
    Box::pin(dispatch_durable(name, ctx, a))
}

/// Effectful tools go through the outbox so a turn re-run after a crash never repeats them (S2).
async fn dispatch_durable(name: &str, ctx: &ToolContext, a: Args) -> Result<String, String> {
    let Ok((r, ag)) = me(ctx) else { return dispatch_inner(name, ctx, a).await };
    if !r.cfg.safety.idempotent_tools.iter().any(|t| t == name) {
        return dispatch_inner(name, ctx, a).await;
    }
    match super::durable::guard(&r.store, &ag.orch_sid, &ag.path, name, &super::durable::canon(&a)) {
        super::durable::Gate::Skip(msg) => Ok(msg),
        super::durable::Gate::Run(key) => {
            let res = dispatch_inner(name, ctx, a).await;
            super::durable::finish(&r.store, &key, &res);
            res
        }
    }
}

async fn dispatch_inner(name: &str, ctx: &ToolContext, a: Args) -> Result<String, String> {
    let (r, ag) = me(ctx)?;
    let sp = spec(name).ok_or(format!("unknown ArcMate tool {name}"))?;
    super::ext::allowed(&r, &ag.session, if name == "connectors" { "connector" } else { "tool" }, name)?;
    if sp.root_only && !ag.is_root() {
        return Err(format!("{name} is only for the session's main agent; report to your parent instead"));
    }
    if sp.consequential || r.cfg.safety.always_confirm.iter().any(|t| t == name) {
        let detail = serde_json::to_string(&a).unwrap_or_default();
        if !confirm(&r, ctx, &ag, name, &detail).await {
            return Ok(format!("[denied] the user did not approve {name}. Do not try it another way; tell the user what is ready instead."));
        }
    }
    let sess = ag.session.clone();
    let off = r.cfg.scheduler.utc_offset_min;
    match name {
        "send_message" => {
            let files = share_paths(&r, &ag, &list(&a, "files"))?;
            let id = r.post(&sess, "update", s(&a, "text"), &files);
            Ok(format!("sent (message {id})"))
        }
        "update_plan" => {
            let plan = a.get("plan").cloned().unwrap_or(json!([]));
            let arr = plan.as_array().cloned().unwrap_or_default();
            let ip = arr.iter().filter(|x| x["status"] == "in_progress").count();
            if ip > 1 {
                return Err("only one step may be in_progress".into());
            }
            r.store.set_plan(&sess, &ag.path, &plan, s(&a, "explanation"));
            crate::events::bus().emit(&sess, "arcmate_plan", crate::data!("agent" => ag.path.clone(), "plan" => plan.clone()));
            let done = arr.iter().filter(|x| x["status"] == "completed").count();
            Ok(format!("plan updated ({done}/{} done)", arr.len()))
        }
        "share_file" => {
            let mut f = share_paths(&r, &ag, &[s(&a, "path").to_string()])?;
            if !s(&a, "name").is_empty() {
                if let Some(o) = f[0].as_object_mut() {
                    o.insert("name".into(), json!(s(&a, "name")));
                }
            }
            let msg = if s(&a, "message").is_empty() { "File shared." } else { s(&a, "message") };
            r.post(&sess, "file", msg, &f);
            Ok(format!("shared {}", f[0]["name"].as_str().unwrap_or("")))
        }
        "spawn_agent" => {
            if super::guard::low_ram(&r) {
                return Ok(format!("[deferred] the machine is low on memory ({} MB free); no helper was started. Do the work \
                                   yourself or try again later.", super::guard::free_mb()));
            }
            let task = s(&a, "task");
            let miss = super::prompt::brief_missing(task);
            let o = SpawnOpts { model: a.get("model").and_then(|v| v.as_str()).filter(|x| !x.is_empty()).map(String::from)
                                    .or_else(|| super::ext::route_model(&r, task)),
                                effort: a.get("effort").and_then(|v| v.as_str()).filter(|x| !x.is_empty()).map(String::from),
                                isolated: b(&a, "isolated"), name: None, attachments: list(&a, "attachments") };
            let child = r.spawn(&sess, &ag.path, s(&a, "name"), task, o)?;
            let mut out = format!("started {} (model {}, effort {}). It reports back by mail; continue or end your turn.",
                                  child.path, child.model, child.effort);
            if !miss.is_empty() {
                out += &format!(" Note: the brief lacks {}; send it with message_agent if needed.", miss.join(", "));
            }
            Ok(out)
        }
        "message_agent" => {
            let target = norm_target(s(&a, "target"), &ag.path);
            let mut text = s(&a, "message").to_string();
            let att = list(&a, "attachments");
            if !att.is_empty() {
                let to = r.agent(&sess, &target).ok_or(format!("no agent {target}"))?;
                let moved = transfer(&ag.workdir, &to.workdir, &att)?;
                text += &format!("\n\nAttached files: {}", moved.join(", "));
            }
            if !s(&a, "name").is_empty() {
                if let Some(t) = r.agent(&sess, &target) {
                    *t.name.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = s(&a, "name").to_string();
                }
            }
            let pr = if s(&a, "priority") == "low" { "low" } else { "high" };
            if target == ag.parent {
                ag.mailed_parent.store(true, Ordering::SeqCst);
            }
            if target == ag.path {
                return Err("that is you".into());
            }
            r.deliver(&sess, &target, &ag.path, pr, "message", &text)?;
            Ok(format!("delivered to {target} ({pr})"))
        }
        "list_agents" => {
            let pre = s(&a, "path_prefix");
            let v: Vec<Value> = r.session_agents(&sess).iter().filter(|x| x.path.starts_with(pre)).map(|x| x.summary()).collect();
            Ok(serde_json::to_string(&v).unwrap_or_default())
        }
        "interrupt_agent" => {
            let target = norm_target(s(&a, "target"), &ag.path);
            if target == "/root" {
                return Err("the main agent cannot be interrupted from a tool".into());
            }
            r.interrupt(&sess, &target, b(&a, "close").unwrap_or(false))
        }
        "wait_agents" => {
            let targets: Vec<String> = list(&a, "targets").iter().map(|t| norm_target(t, &ag.path)).collect();
            let t = n(&a, "timeout_s").unwrap_or(300).clamp(5, 1800) as f64;
            let deadline = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline;
            let t = deadline.map(|d| (d - now() - 10.0).max(5.0).min(t)).unwrap_or(t);
            let done = r.wait_idle(&sess, &targets, t).await;
            // reports addressed to me are consumed here so they do not trigger another turn
            let mine = r.store.pending_mail(&sess, &ag.path);
            let ids: Vec<i64> = mine.iter().filter_map(|m| m["id"].as_i64()).collect();
            r.store.mark_delivered(&ids);
            let reports: Vec<String> = mine.iter().map(|m| super::runtime::format_mail(m["from"].as_str().unwrap_or(""),
                m["kind"].as_str().unwrap_or(""), m["text"].as_str().unwrap_or(""), m["ts"].as_f64().unwrap_or(now()), off)).collect();
            let st: Vec<String> = r.session_agents(&sess).iter().filter(|x| !x.is_root()).map(|x| format!("{} {}", x.path, x.status())).collect();
            Ok(format!("{}\nstatus: {}\n\n{}", if done { "all idle" } else { "timeout: some still running" }, st.join(", "),
                       if reports.is_empty() { "(no new mail)".into() } else { reports.join("\n\n") }))
        }
        "memory_search" => {
            let q = s(&a, "query");
            let lim = n(&a, "limit").unwrap_or(8).clamp(1, 30);
            let mut out = json!({"memories": r.store.search_memories(q, lim), "wiki": r.store.wiki_search(q, lim.min(5))});
            if b(&a, "history").unwrap_or(false) {
                out["history"] = json!(r.store.search_history(q, Some(&sess), lim));
            }
            Ok(out.to_string())
        }
        "memory_save" => {
            let scope = if s(&a, "scope").is_empty() { "global" } else { s(&a, "scope") };
            let kind = if s(&a, "kind").is_empty() { "fact" } else { s(&a, "kind") };
            let body = super::redact::redact(s(&a, "body"));
            let id = r.store.add_memory(scope, kind, s(&a, "title"), &body, s(&a, "tags"), b(&a, "pinned").unwrap_or(false), &sess);
            Ok(format!("saved memory {id}"))
        }
        "tool_catalog" => Ok(catalog(s(&a, "query"), n(&a, "limit").unwrap_or(8) as usize, ag.is_root())),
        "use_tool" => {
            let tn = s(&a, "name").to_string();
            let args = a.get("arguments").and_then(|v| v.as_object()).cloned().unwrap_or_default();
            match spec(&tn) {
                Some(sp) if !sp.core => dispatch(&tn, ctx, args).await,
                Some(_) => Err(format!("{tn} is already in your tool list; call it directly")),
                None => Err(format!("no deferred tool {tn}; search with tool_catalog")),
            }
        }
        "exec" => super::codemode::exec(ctx, s(&a, "code"), n(&a, "timeout_s").unwrap_or(120) as u64).await,
        "exec_wait" => super::codemode::wait(s(&a, "cell_id"), b(&a, "terminate").unwrap_or(false), n(&a, "timeout_s").unwrap_or(60) as u64).await,

        // ---------------- deferred
        "memory_read" => match n(&a, "id") {
            Some(id) => r.store.memory(id).map(|v| v.to_string()).ok_or("no such memory".into()),
            None => {
                let sc: Vec<String> = if s(&a, "scope").is_empty() { vec![] } else { vec![s(&a, "scope").into()] };
                Ok(json!(r.store.memories(&sc, 50)).to_string())
            }
        },
        "memory_update" => {
            let id = n(&a, "id").ok_or("id")?;
            let o = |k: &str| a.get(k).and_then(|v| v.as_str());
            let body = o("body").map(super::redact::redact);
            Ok(if r.store.update_memory(id, o("title"), body.as_deref(), o("tags"), b(&a, "pinned")) { "updated".into() } else { "no such memory".into() })
        }
        "memory_forget" => {
            if let Some(id) = n(&a, "id") {
                return Ok(if r.store.delete_memory(id) { format!("forgot memory {id}") } else { "no such memory".into() });
            }
            let slug = s(&a, "slug");
            Ok(if !slug.is_empty() && r.store.wiki_delete(slug) { format!("deleted wiki page {slug}") } else { "nothing to forget".into() })
        }
        "wiki_write" => {
            let slug = super::memory::slug(s(&a, "slug"));
            let title = if s(&a, "title").is_empty() { slug.clone() } else { s(&a, "title").to_string() };
            r.store.wiki_put(&slug, if s(&a, "scope").is_empty() { "global" } else { s(&a, "scope") }, &title, &super::redact::redact(s(&a, "body")))?;
            Ok(format!("wiki page {slug} saved"))
        }
        "wiki_read" => {
            let slug = s(&a, "slug");
            if slug.is_empty() {
                Ok(json!(r.store.wiki_index(100)).to_string())
            } else {
                r.store.wiki_get(slug).ok_or(format!("no wiki page {slug}"))
            }
        }
        "learn" => {
            super::memory::learn(&r.store, s(&a, "learning"), &sess);
            Ok("noted".into())
        }
        "schedule" => super::scheduler::create(&r, &sess, &ag.path, &a),
        "list_automations" => {
            let v = r.store.automations(if b(&a, "all").unwrap_or(false) { None } else { Some(&sess) });
            let v: Vec<Value> = v.into_iter().map(|mut x| {
                if let Some(t) = x["next_run"].as_f64() {
                    x["next_run_local"] = json!(super::cron::local_string(t, off));
                }
                x
            }).collect();
            Ok(json!(v).to_string())
        }
        "update_automation" => {
            let id = s(&a, "id");
            let ok = match s(&a, "action") {
                "pause" => r.store.set_automation_enabled(id, false),
                "resume" => r.store.set_automation_enabled(id, true),
                "delete" => r.store.delete_automation(id),
                x => return Err(format!("unknown action {x}")),
            };
            Ok(if ok { format!("{} {id}", s(&a, "action")) } else { format!("no automation {id}") })
        }
        "list_artifacts" => {
            let all = r.store.artifacts(&sess);
            let nm = s(&a, "name");
            Ok(json!(all.into_iter().filter(|x| nm.is_empty() || x["name"] == nm).collect::<Vec<_>>()).to_string())
        }
        "list_credentials" => Ok(json!(r.store.credentials()).to_string()),
        "request_credential" => super::creds::request(&r, ctx, &ag, &a).await,
        "run_with_credential" => super::creds::run(&r, &ag, s(&a, "credential"), s(&a, "command"), n(&a, "timeout_s").unwrap_or(120) as u64).await,
        "connectors" => super::extras::connectors(&r, &ag, &a),
        "notify" => super::extras::notify(&r, &ag, &a),
        "deploy_website" => super::extras::deploy(&r, &ag, &a),
        "render_widget" => super::extras::widget(&r, &ag, &a),
        "generate_media" => super::extras::media(&r, &ag, &a).await,
        "list_models" => Ok(json!(r.cfg.models.iter().map(|m| json!({"id": m.id, "protocol": m.protocol, "caps": m.caps,
            "prices_per_m": m.prices, "default": m.id == r.cfg.default_model || (r.cfg.default_model.is_empty() && m.id == r.cfg.models[0].id)})).collect::<Vec<_>>()).to_string()),
        "council" => super::extras::council(&r, &a).await,
        "extract" => super::extras::extract(&r, &ag, &a).await,
        "list_sessions" => Ok(json!(r.store.sessions(n(&a, "limit").unwrap_or(20))).to_string()),
        "message_session" => {
            let to = s(&a, "session");
            if !r.store.session_exists(to) {
                return Err(format!("no session {to}"));
            }
            r.open_session(to, None, "")?;
            r.deliver(to, "/root", &format!("session:{sess}"), "high", "handoff", s(&a, "message"))?;
            Ok(format!("delivered to session {to}"))
        }
        "transfer_file" => {
            let dst = if !s(&a, "to_session").is_empty() {
                r.session_workdir(s(&a, "to_session")).join("attachments").display().to_string()
            } else {
                let t = norm_target(s(&a, "to_agent"), &ag.path);
                r.agent(&sess, &t).ok_or(format!("no agent {t}"))?.workdir.clone()
            };
            let _ = std::fs::create_dir_all(&dst);
            Ok(format!("copied to {}", transfer(&ag.workdir, &dst, &[s(&a, "path").to_string()])?.join(", ")))
        }
        "create_skill" => super::extras::create_skill(&r, &a),
        "git_pr" => super::extras::git_pr(&a).await,
        "desktop" => super::extras::desktop(&r, &ag, &a).await,
        "device" => Ok("[stub] no device is paired with this ArcMate install. Device actions (alarm, reminder, calendar, call) \
                        need the companion app; tell the user, or offer a scheduled reminder (schedule) instead.".into()),
        "diagnostic" => {
            r.store.diag(&sess, s(&a, "kind"), s(&a, "detail"));
            Ok("recorded".into())
        }
        "usage_report" => Ok(r.store.usage_summary(if b(&a, "all").unwrap_or(false) { None } else { Some(&sess) }).to_string()),
        "lease" => super::guard::lease(&r, &sess, &ag.path, s(&a, "action"), s(&a, "resource"),
                                       a.get("ttl_s").and_then(|v| v.as_f64()).unwrap_or(1800.0), s(&a, "note")),
        "set_profile" => {
            r.store.kv_set(&format!("profile.{}", s(&a, "field")), s(&a, "value"));
            Ok(format!("profile {} saved (applies to new sessions)", s(&a, "field")))
        }
        _ => match super::ext::tool(name) {
            Some(t) => (t.handler)(super::ext::ExtCall { runtime: r.clone(), agent: ag.clone(), args: a, workdir: ctx.workdir.clone() })
                .await.map(|o| super::ext::take_images(ctx, o)),
            None => Err(format!("{name} has no handler")),
        },
    }
}

/// Call any tool (harness or ArcMate) from code mode. Harness tools that would need approval go through the gate first.
pub async fn call_any(ctx: &ToolContext, name: &str, args: Args) -> String {
    if spec(name).is_some() {
        return match dispatch(name, ctx, args).await {
            Ok(s) => s,
            Err(e) => format!("[error] {name}: {e}"),
        };
    }
    let Ok((r, ag)) = me(ctx) else { return "[error] no agent".into() };
    let kind = if name == "load_skill" { "skill" } else { "tool" };
    let what = if kind == "skill" { args.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string() } else { name.to_string() };
    if let Err(e) = super::ext::allowed(&r, &ag.session, kind, &what) {
        return format!("[denied] {e}");
    }
    let allowed = allowlist(&r.cfg, !ag.is_root(), true);
    if !allowed.iter().any(|t| t == name) {
        return format!("[error] {name} is not available in exec");
    }
    if let Some(why) = crate::approvals::needs_approval(name, &args, &r.base.gates) {
        if !confirm(&r, ctx, &ag, name, &why).await {
            return format!("[denied] {why}");
        }
    }
    r.registry.call(name, ctx, Value::Object(args)).await
}

async fn confirm(r: &Runtime, _ctx: &ToolContext, ag: &Agent, action: &str, details: &str) -> bool {
    r.gate.confirm(&ag.orch_sid, action, details, true, None).await
}

fn norm_target(t: &str, me: &str) -> String {
    let t = t.trim();
    if t.starts_with('/') {
        t.trim_end_matches('/').to_string()
    } else if t == "parent" || t == "root" {
        "/root".into()
    } else {
        {
        let _ = me;
        format!("/root/{t}")
    }
    }
}

fn transfer(from_wd: &str, to_wd: &str, files: &[String]) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for f in files {
        let p = resolve_in(from_wd, f).ok_or(format!("no file {f}"))?;
        let dst = Path::new(to_wd).join(p.file_name().unwrap_or_default());
        if p != dst {
            std::fs::copy(&p, &dst).map_err(|e| format!("{f}: {e}"))?;
        }
        out.push(dst.display().to_string());
    }
    Ok(out)
}

/// Files the user gets: copied to <home>/files/<session>/ and recorded as artifact versions.
fn share_paths(r: &Runtime, ag: &Agent, paths: &[String]) -> Result<Vec<Value>, String> {
    let mut out = vec![];
    for p in paths.iter().filter(|p| !p.is_empty()) {
        let src = resolve_in(&ag.workdir, p).ok_or(format!("no file {p} (paths are relative to {})", ag.workdir))?;
        let name = src.file_name().unwrap_or_default().to_string_lossy().to_string();
        let v = super::extras::validate_file(&src)?;
        let warn = super::ext::before_share(&src)?;
        let dir = r.cfg.home().join("files").join(&ag.session);
        let _ = std::fs::create_dir_all(&dir);
        let n = r.store.artifacts(&ag.session).iter().filter(|x| x["name"] == name.as_str()).count() + 1;
        let dst = dir.join(format!("v{n}_{name}"));
        std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
        let size = std::fs::metadata(&dst).map(|m| m.len() as i64).unwrap_or(0);
        let id = r.store.add_artifact(&ag.session, &name, &dst.display().to_string(), &v.0, size, &v.1);
        out.push(json!({"artifact_id": id, "name": name, "version": n, "mime": v.0, "size": size, "path": dst.display().to_string(),
                        "url": format!("/v1/files/{id}"), "warnings": warn}));
    }
    Ok(out)
}

/// The deferred-tool catalog: keyword search over names, groups and descriptions.
pub fn catalog(query: &str, limit: usize, root: bool) -> String {
    let words: Vec<String> = query.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(String::from).collect();
    let mut scored: Vec<(usize, Spec)> = specs().into_iter().filter(|s| !s.core && (root || !s.root_only)).map(|s| {
        let hay = format!("{} {} {}", s.name.replace('_', " "), s.group, s.desc).to_lowercase();
        let sc = words.iter().map(|w| if s.name.contains(w.as_str()) { 3 } else if hay.contains(w.as_str()) { 1 } else { 0 }).sum();
        (sc, s)
    }).collect();
    if !words.is_empty() {
        scored.retain(|(sc, _)| *sc > 0);
        scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    }
    if scored.is_empty() {
        let groups: std::collections::BTreeSet<&str> = specs().iter().filter(|s| !s.core).map(|s| s.group).collect();
        return format!("no match; groups: {}. Try one of those words.", groups.into_iter().collect::<Vec<_>>().join(", "));
    }
    let limit = if words.is_empty() { 100 } else { limit.clamp(1, 20) };
    let out: Vec<Value> = scored.into_iter().take(limit).map(|(_, s)| {
        let mut v = json!({"name": s.name, "group": s.group, "description": s.desc.split_whitespace().collect::<Vec<_>>().join(" ")});
        if !words.is_empty() {
            v["parameters"] = (s.params)();
        }
        if s.consequential {
            v["needs_confirmation"] = json!(true);
        }
        v
    }).collect();
    let mut s = serde_json::to_string(&out).unwrap_or_default();
    s += "\nCall with use_tool {\"name\": ..., \"arguments\": {...}}.";
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_are_consistent() {
        let all = specs();
        let mut names: Vec<&str> = all.iter().map(|s| s.name).collect();
        names.sort();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len(), "duplicate tool names");
        for s in &all {
            let p = (s.params)();
            assert_eq!(p["type"], "object", "{}", s.name);
        }
        // every core spec has a registered fn and nothing else is registered
        let core: Vec<&str> = all.iter().filter(|s| s.core).map(|s| s.name).collect();
        let reg: Vec<&str> = CORE_FNS.iter().map(|(n, _)| *n).collect();
        assert_eq!(core.len(), reg.len());
        for c in core {
            assert!(reg.contains(&c), "{c}");
        }
    }

    #[test]
    fn catalog_search() {
        let out = catalog("schedule reminder", 5, true);
        assert!(out.contains("\"schedule\""));
        assert!(out.contains("parameters"));
        let groups = catalog("zzzz", 5, true);
        assert!(groups.starts_with("no match"));
        assert!(!catalog("", 5, false).contains("request_credential"));
    }

    #[test]
    fn targets() {
        assert_eq!(norm_target("research_a", "/root"), "/root/research_a");
        assert_eq!(norm_target("/root/x/", "/root"), "/root/x");
        assert_eq!(norm_target("parent", "/root/a"), "/root");
    }
}
