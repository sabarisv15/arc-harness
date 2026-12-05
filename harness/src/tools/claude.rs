//! Claude Code's other built-in tools, offered with fixes.claude_tools_only (owner 2026-11-22: "puthu installations
//! thavira matha elathaum paniru claude mariye"). Claude Code is not open source: these are written from its public
//! docs (code.claude.com/docs/en/tools-reference and agent-sdk/todo-tracking, copies of 2026-11-22), in our words.
//!
//! - TaskCreate / TaskGet / TaskList / TaskUpdate: the task list ("Track todos": subject, activeForm, status
//!   pending | in_progress | completed, removed with status "deleted"; `id` / `task_id` are accepted for `taskId` and
//!   `active_form` for `activeForm`, as Claude Code repairs them). The list is mirrored into the chat's todos, so the
//!   app's Plan card, the reminders and the compaction note work as with todo_write.
//! - TaskStop: "Stops a running background task by ID" (a background bash job or a Monitor).
//! - Monitor: "Runs a command in the background and feeds each output line back to Claude"; every watch has a
//!   deadline, 5 minutes by default and at most 30. Here its new lines reach the model as a note between its steps
//!   (orchestrator), and it stops when the answer ends, like every background job.
//! - PowerShell: "Executes PowerShell commands natively". It runs outside the sandbox, so the application asks the
//!   user before every call (orchestrator, native approval).
//! - EnterPlanMode / ExitPlanMode: "Switches to plan mode to design an approach before coding" / "Presents a plan for
//!   approval and exits plan mode". In plan mode write, edit and NotebookEdit are refused.
//! - ReportFindings: "Reports code-review findings as a structured list, with a file, summary, and failure scenario
//!   per finding".
//!
//! NotebookEdit lives in fs.rs (it shares edit's checks); ListAgents and SendMessage in subagents.rs.

use super::{arg_i64, arg_str, Tool, ToolContext, ToolFuture};
use serde_json::{json, Map, Value};

/// What the chat is offered with fixes.claude_tools_only, in this order (todo_write gives way to the Task tools).
pub const CLAUDE_AGENT_TOOLS: [&str; 27] = ["tool_search", "bash", "read", "write", "edit", "grep", "glob", "load_skill",
    "TaskCreate", "TaskUpdate", "TaskList", "TaskGet", "ask_user", "run_subagent", "web_fetch", "web_search",
    "TaskStop", "Monitor", "NotebookEdit", "PowerShell", "EnterPlanMode", "ExitPlanMode", "ListAgents", "SendMessage",
    "ReportFindings", "EnterWorktree", "ExitWorktree"];

/// Left out of the first request until tool_search names them (Claude Code defers its rarely used built-in tools the
/// same way).
pub const CLAUDE_DEFERRED: [(&str, &str); 15] = [
    ("TaskCreate", "create a task item for multi-phase work (3+ distinct steps)"),
    ("TaskUpdate", "update a task item's status or details"),
    ("TaskList", "list every task of this chat with its status"),
    ("TaskGet", "show one task in full"),
    ("TaskStop", "stop a background job or a monitor by its id"),
    ("Monitor", "watch a command's output in the background: a log, a build, a server, a polling script"),
    ("NotebookEdit", "change, add or delete one cell of a Jupyter notebook (.ipynb)"),
    ("PowerShell", "run a Windows PowerShell command on the user's computer, outside the sandbox (asks the user)"),
    ("EnterPlanMode", "plan mode: explore and design the approach before changing any file"),
    ("ExitPlanMode", "show the plan to the user for approval and leave plan mode"),
    ("ListAgents", "list the subagents of this chat that can be continued"),
    ("SendMessage", "send a follow-up message to a subagent and get its answer"),
    ("ReportFindings", "report code-review findings as a structured list"),
    ("EnterWorktree", "work in an isolated git worktree of the folder, on its own branch"),
    ("ExitWorktree", "leave the worktree and return to the original folder"),
];

/// Same as `CLAUDE_DEFERRED`, plus `make_picture` when `fixes.picture_job && fixes.prompt_visual_explain` is enabled.
pub const CLAUDE_DEFERRED_WITH_PICTURE: [(&str, &str); 16] = [
    ("TaskCreate", "create a task item for multi-phase work (3+ distinct steps)"),
    ("TaskUpdate", "update a task item's status or details"),
    ("TaskList", "list every task of this chat with its status"),
    ("TaskGet", "show one task in full"),
    ("TaskStop", "stop a background job or a monitor by its id"),
    ("Monitor", "watch a command's output in the background: a log, a build, a server, a polling script"),
    ("NotebookEdit", "change, add or delete one cell of a Jupyter notebook (.ipynb)"),
    ("PowerShell", "run a Windows PowerShell command on the user's computer, outside the sandbox (asks the user)"),
    ("EnterPlanMode", "plan mode: explore and design the approach before changing any file"),
    ("ExitPlanMode", "show the plan to the user for approval and leave plan mode"),
    ("ListAgents", "list the subagents of this chat that can be continued"),
    ("SendMessage", "send a follow-up message to a subagent and get its answer"),
    ("ReportFindings", "report code-review findings as a structured list"),
    ("EnterWorktree", "work in an isolated git worktree of the folder, on its own branch"),
    ("ExitWorktree", "leave the worktree and return to the original folder"),
    ("make_picture", "draw an interactive inline SVG/HTML explainer picture"),
];

pub const TASK_TOOLS: [&str; 4] = ["TaskCreate", "TaskUpdate", "TaskList", "TaskGet"];

fn text_arg(a: &Map<String, Value>, keys: &[&str]) -> String {
    for k in keys {
        match a.get(*k) {
            Some(Value::String(s)) => return crate::pystr::strip(s).to_string(),
            Some(Value::Number(n)) => return n.to_string(),
            _ => {}
        }
    }
    String::new()
}

fn task_id(a: &Map<String, Value>) -> String {
    text_arg(a, &["taskId", "id", "task_id"]).trim_start_matches('#').to_string()
}

fn mark(status: &str) -> &'static str {
    match status { "in_progress" => "[>]", "completed" => "[x]", _ => "[ ]" }
}

fn line(t: &Value) -> String {
    format!("#{} {} {}", t["id"].as_str().unwrap_or(""), mark(t["status"].as_str().unwrap_or("")), t["subject"].as_str().unwrap_or(""))
}

/// The tasks as the app's task list: a task in progress shows its activeForm when it has one (the docs' own
/// rendering), the others their subject.
fn sync(ctx: &ToolContext) -> (usize, usize) {
    let todos: Vec<Value> = {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let todos: Vec<Value> = st.tasks.iter().map(|t| {
            let status = t["status"].as_str().unwrap_or("pending");
            let active = t["activeForm"].as_str().unwrap_or("");
            let shown = if status == "in_progress" && !active.is_empty() { active } else { t["subject"].as_str().unwrap_or("") };
            json!({"content": shown, "status": status})
        }).collect();
        st.todos = todos.clone();
        todos
    };
    if let Some(b) = &ctx.events {
        b.emit(&ctx.session_id, "todo", crate::data!("todos" => todos.clone()));
    }
    (todos.iter().filter(|t| t["status"] == "completed").count(), todos.len())
}

const MAX_TASKS: usize = 30;

fn run_task_create<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let subject: String = text_arg(&a, &["subject", "content", "title"]).chars().take(200).collect();
        if subject.is_empty() {
            return Ok("[error] TaskCreate needs subject: a short imperative phrase, e.g. 'Extract the table rows to rows.csv'.".into());
        }
        let id = {
            let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if st.tasks.len() >= MAX_TASKS {
                return Ok(format!("[error] this chat already has {MAX_TASKS} tasks; delete finished ones with TaskUpdate(status='deleted') or reuse one."));
            }
            st.task_n += 1;
            let id = st.task_n.to_string();
            st.tasks.push(json!({"id": id, "subject": subject, "description": text_arg(&a, &["description"]),
                                 "activeForm": text_arg(&a, &["activeForm", "active_form"]), "status": "pending"}));
            id
        };
        let (done, n) = sync(ctx);
        Ok(format!("Task #{id} created: {subject} ({done}/{n} done). Set it in_progress with TaskUpdate(taskId='{id}', status='in_progress') when you start it."))
    })
}

fn run_task_update<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let id = task_id(&a);
        let status = text_arg(&a, &["status"]);
        if !status.is_empty() && !["pending", "in_progress", "completed", "deleted"].contains(&status.as_str()) {
            return Ok(format!("[error] status must be pending, in_progress, completed or deleted, not '{status}'."));
        }
        let msg = {
            let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(i) = st.tasks.iter().position(|t| t["id"].as_str() == Some(id.as_str())) else {
                let known: Vec<String> = st.tasks.iter().map(|t| format!("#{}", t["id"].as_str().unwrap_or(""))).collect();
                return Ok(format!("[error] no task with id '{id}'. Tasks: {}", if known.is_empty() { "none (create one with TaskCreate)".into() } else { known.join(", ") }));
            };
            if status == "deleted" {
                let t = st.tasks.remove(i);
                format!("Task #{id} deleted: {}", t["subject"].as_str().unwrap_or(""))
            } else {
                let t = &mut st.tasks[i];
                for (k, keys) in [("subject", &["subject"][..]), ("description", &["description"][..]), ("activeForm", &["activeForm", "active_form"][..])] {
                    let v = text_arg(&a, keys);
                    if !v.is_empty() {
                        t[k] = json!(v.chars().take(if k == "description" { 2000 } else { 200 }).collect::<String>());
                    }
                }
                if !status.is_empty() {
                    t["status"] = json!(status);
                }
                format!("Task updated: {}", line(t))
            }
        };
        let busy = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).tasks.iter().filter(|t| t["status"] == "in_progress").count();
        let (done, n) = sync(ctx);
        let note = if busy <= 1 { String::new() } else { format!(" [note] {busy} tasks are in_progress; keep one at a time.") };
        Ok(format!("{msg} ({done}/{n} done).{note}"))
    })
}

fn run_task_list<'a>(ctx: &'a ToolContext, _: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if st.tasks.is_empty() {
            return Ok("No tasks yet. Create one with TaskCreate(subject=...).".into());
        }
        Ok(st.tasks.iter().map(line).collect::<Vec<_>>().join("\n"))
    })
}

fn run_task_get<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let id = task_id(&a);
        let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(t) = st.tasks.iter().find(|t| t["id"].as_str() == Some(id.as_str())) else {
            return Ok(format!("[error] no task with id '{id}'. Use TaskList to see the ids."));
        };
        let g = |k: &str| t[k].as_str().unwrap_or("").to_string();
        let mut out = format!("Task #{}\nsubject: {}\nstatus: {}", g("id"), g("subject"), g("status"));
        if !g("activeForm").is_empty() {
            out += &format!("\nactiveForm: {}", g("activeForm"));
        }
        if !g("description").is_empty() {
            out += &format!("\ndescription: {}", g("description"));
        }
        Ok(out)
    })
}

fn run_task_stop<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let id = text_arg(&a, &["task_id", "taskId", "id", "shell_id"]);
        if id.is_empty() {
            return Ok("[error] TaskStop needs task_id: the id of a background job or monitor, e.g. 'job1'.".into());
        }
        let watched = {
            let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let w = st.monitors.iter().find(|m| m.0 == id).map(|m| m.1.clone());
            st.monitors.retain(|m| m.0 != id);
            w
        };
        let mut jobs = ctx.jobs.lock().await;
        let cmd = jobs.jobs.get(&id).map(|j| j.cmd.clone());
        let out = jobs.kill(&id);
        // LOG-01-D122: the result names the command (or monitor) it stopped
        let short = |t: &str| t.chars().take(200).collect::<String>();
        Ok(match (cmd, watched) {
            (Some(c), w) if !out.starts_with("[error]") => format!("{out} Stopped command: {}{}", short(&c),
                w.map(|w| format!(" (monitor: {})", short(&w))).unwrap_or_default()),
            _ => out,
        })
    })
}

pub const MONITOR_DEFAULT_S: f64 = 300.0;
pub const MONITOR_MAX_S: f64 = 1800.0;

fn run_monitor<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        // Fix SA-M1: the same function approval uses, so the checked command is the one that runs
        let cmd = match crate::approvals::monitor_command(&a) {
            Ok(c) => c,
            Err(e) => return Ok(e),
        };
        if cmd.is_empty() {
            return Ok("[error] Monitor needs command: the command whose output to watch, e.g. 'tail -f build.log'.".into());
        }
        let desc: String = text_arg(&a, &["description"]).chars().take(120).collect();
        let secs = arg_i64(&a, "timeout_ms").map(|ms| ms as f64 / 1000.0).unwrap_or(MONITOR_DEFAULT_S).clamp(5.0, MONITOR_MAX_S);
        let sb = ctx.sandbox.read().await;
        sb.ensure_network().await;
        let mut jobs = ctx.jobs.lock().await;
        let out = jobs.start(&sb, &cmd);
        if out.starts_with("[error]") {
            return Ok(out);
        }
        let jid = format!("job{}", jobs.n);
        let deadline = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) + secs;
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitors.push((jid.clone(), desc, deadline));
        Ok(format!("Monitor {jid} started. Its new output reaches you as a note between your steps, for up to {:.0} minutes; it also \
                    stops when your answer ends. Carry on with other work; stop it with TaskStop(task_id='{jid}').", (secs / 60.0).ceil()))
    })
}

fn run_powershell<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if !cfg!(windows) {
            return Ok("[error] PowerShell is available only on Windows; use bash.".into());
        }
        let cmd = arg_str(&a, "command").unwrap_or_default();
        if crate::pystr::strip(&cmd).is_empty() {
            return Ok("[error] PowerShell needs command.".into());
        }
        let secs = arg_i64(&a, "timeout").map(|ms| ms as f64 / 1000.0).unwrap_or(120.0).clamp(1.0, 600.0);
        let argv: Vec<String> = ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command"].iter().map(|s| s.to_string())
            .chain([cmd]).collect();
        let active_wd = {
            let wd = ctx.sandbox.read().await.workdir.clone();
            if wd.is_empty() { ctx.workdir.clone() } else { wd }
        };
        let r = crate::sandbox::run_program(argv, Some(active_wd), std::time::Duration::from_secs_f64(secs)).await
            .map_err(|e| format!("could not start PowerShell: {e}"))?;
        let mut parts = vec![];
        if !crate::pystr::strip(&r.stdout).is_empty() {
            parts.push(crate::pystr::rstrip(&r.stdout).to_string());
        }
        if !crate::pystr::strip(&r.stderr).is_empty() {
            parts.push(format!("[stderr]\n{}", crate::pystr::rstrip(&r.stderr)));
        }
        parts.push(format!("[exit {}{} in {:.1}s]", r.exit_code, if r.timed_out { " TIMEOUT" } else { "" }, r.duration_s));
        let text = parts.join("\n");
        Ok(if r.exit_code != 0 { super::shell::failure_excerpt(&text) } else { text })
    })
}

pub const PLAN_MODE_REFUSED: &str = "[plan mode] No file is changed in plan mode. Finish the plan and show it with \
    ExitPlanMode(plan=...); once the user approves it you can make this change.";

fn run_enter_plan<'a>(ctx: &'a ToolContext, _: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode = true;
        Ok("Plan mode is on. Explore with read, grep, glob and read-only commands and design the approach; change no file. \
            When the plan is ready, call ExitPlanMode(plan=...) with the steps you will take; the user approves it before you start.".into())
    })
}

fn run_exit_plan<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let plan = arg_str(&a, "plan").unwrap_or_default();
        if crate::pystr::strip(&plan).is_empty() {
            return Ok("[error] ExitPlanMode needs plan: the steps you will take, as short Markdown.".into());
        }
        let Some(gate) = &ctx.approvals else { return Ok("[denied] no approval channel available; stay in plan mode and give the plan in your answer".into()) };
        let ok = gate.confirm(&ctx.session_id, "Approve this plan", &plan, false, None).await;
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).approvals.push(json!({"action": "plan", "approved": ok}));
        if ok {
            ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode = false;
            // R3: a chat put in plan mode by the picker leaves it on approval (permission-modes.md:317: approving a plan
            // exits plan mode and switches the session's permission mode); the client is told so its picker follows
            if gate.session_mode(&ctx.session_id) == Some(crate::approvals::Mode::Plan) {
                gate.set_session_mode(&ctx.session_id, Some(crate::approvals::Mode::Default));
                if let Some(ev) = &ctx.events {
                    ev.emit(&ctx.session_id, "permission_mode", crate::data!("mode" => "ask", "by" => "plan_approved"));
                }
            }
            Ok("[approved] The user approved the plan. Plan mode is off: carry it out now.".into())
        } else {
            Ok("[denied] The user did not approve the plan. You are still in plan mode: ask what to change, or revise the plan and show it again.".into())
        }
    })
}

fn run_report_findings<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let mut kept = vec![];
        for f in a.get("findings").and_then(Value::as_array).into_iter().flatten() {
            let Some(o) = f.as_object() else { continue };
            let g = |k: &str| o.get(k).and_then(Value::as_str).map(|s| crate::pystr::strip(s).to_string()).unwrap_or_default();
            if g("file").is_empty() || g("summary").is_empty() {
                continue;
            }
            let mut x = json!({"file": g("file"), "summary": g("summary"), "failure_scenario": g("failure_scenario")});
            if let Some(n) = o.get("line").and_then(Value::as_i64) {
                x["line"] = json!(n);
            }
            if !g("severity").is_empty() {
                x["severity"] = json!(g("severity"));
            }
            kept.push(x);
        }
        if let Some(b) = &ctx.events {
            b.emit(&ctx.session_id, "findings", crate::data!("findings" => kept.clone()));
        }
        Ok(if kept.is_empty() { "Reported: no findings.".to_string() }
           else { format!("Reported {} finding{}. Do not repeat them as text in your answer.", kept.len(), if kept.len() == 1 { "" } else { "s" }) })
    })
}

// ------------------------------------------------------------------ EnterWorktree, ExitWorktree

/// Claude Code tools reference, "EnterWorktree tool behavior": "creates an isolated git worktree and switches into
/// it. Given a path, it switches into an existing worktree"; worktrees live under `.claude/worktrees/` of the
/// repository, and a path outside it needs the user's approval (here: refused). ExitWorktree "exits a worktree session
/// and returns to the original directory". The switch replaces the chat's sandbox with one whose folder is the
/// worktree, so /work, read, write, edit and bash all point there until ExitWorktree (or until the chat is reopened).
/// git runs where the chat's commands run (the sandbox), in the chat's current folder: a worktree made by the
/// Windows git records Windows paths that the sandbox's Linux git cannot follow ("not a git repository", 2026-11-22
/// test), so the worktree is made and removed by the same git that later works in it.
async fn git(ctx: &ToolContext, args: &str) -> Result<String, String> {
    let r = {
        let sb = ctx.sandbox.read().await;
        sb.run(&format!("git {args}"), Some(60), &[]).await.map_err(|e| e.0)?
    };
    if r.exit_code != 0 {
        return Err(crate::pystr::strip(&format!("{}{}", r.stderr, r.stdout)).chars().take(400).collect());
    }
    Ok(crate::pystr::strip(&r.stdout).to_string())
}

async fn switch_folder(ctx: &ToolContext, folder: &str) -> Result<(), String> {
    let mut nsb = crate::sandbox::make_sandbox(ctx.settings.clone(), folder).await.map_err(|e| e.0)?;
    let mut cur = ctx.sandbox.write().await;
    nsb.scratch = cur.scratch.clone();
    nsb.share_tmp_from(&cur);
    nsb.network = cur.network;
    nsb.web_hosts = cur.web_hosts.clone();
    *cur = nsb;
    Ok(())
}

/// The chat's command hooks, for the worktree events (configured hooks only; hooks.md:3347-3483).
fn worktree_hooks(ctx: &ToolContext, root: &str) -> crate::hooks::CommandHooks {
    let h = crate::hooks::CommandHooks::new(if ctx.settings.disable_all_hooks { Default::default() } else { ctx.settings.hooks.clone() }, &ctx.session_id, root, "", &ctx.settings.paths.data_dir);
    if let Some(a) = &ctx.approvals {
        let plan = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode;
        h.set_mode(crate::orchestrator::mode_name(a.mode, plan));
    }
    h
}

fn run_enter_worktree<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).worktree.is_some() {
            return Ok("[error] this chat is already in a worktree; call ExitWorktree first.".into());
        }
        let root = ctx.sandbox.read().await.workdir.clone();
        let hooks = worktree_hooks(ctx, &root);
        if arg_str(&a, "path").unwrap_or_default().is_empty() && hooks.active("WorktreeCreate") {
            // Source: hooks.md:3366-3410 - a WorktreeCreate hook replaces git: it gets `name`, and returns the path (a
            // command hook's last non-empty stdout line; an HTTP hook's hookSpecificOutput.worktreePath). A failure or
            // no path fails the creation.
            let raw = text_arg(&a, &["name"]);
            let mut name: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).take(40).collect();
            if name.is_empty() {
                name = format!("wt-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            }
            let mut f = Map::new();
            f.insert("name".into(), json!(name));
            let r = hooks.run("WorktreeCreate", None, f).await;
            if r.failed || r.blocked {
                let why = r.runs.iter().filter_map(|x| x.get("failed").and_then(Value::as_str)).next().unwrap_or("the hook failed").to_string();
                return Ok(format!("[error] the WorktreeCreate hook failed ({why}); no worktree was made."));
            }
            let path = r.worktree_path.clone().or_else(|| r.stdout.iter().rev().find_map(|o| crate::hooks::worktree_path_of(o, &root)));
            let Some(wt_s) = path.filter(|p| std::path::Path::new(p).is_dir()) else {
                return Ok("[error] the WorktreeCreate hook returned no directory path; no worktree was made.".into());
            };
            if let Err(e) = switch_folder(ctx, &wt_s).await {
                return Ok(format!("[error] could not switch into the worktree: {e}"));
            }
            ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).worktree = Some((root, wt_s.clone()));
            return Ok(format!("Now working in the worktree {wt_s} (made by the WorktreeCreate hook): /work, your file tools and bash point there, \
                               and the original folder is untouched. ExitWorktree returns to the original folder."));
        }
        if let Err(e) = git(ctx, "rev-parse --git-dir").await {
            return Ok(format!("[error] the folder is not a git repository, so it has no worktrees ({e})."));
        }
        let base = std::path::Path::new(&root).join(".claude").join("worktrees");
        let given = arg_str(&a, "path").unwrap_or_default();
        // CC2-07-53: refused when .claude, .claude/worktrees or the worktree folder is a symlink (it could make files
        // outside the repository)
        {
            let gn = given.replace('\\', "/");
            let given_name = gn.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
            let mut check = vec![std::path::Path::new(&root).join(".claude"), base.clone()];
            if !given_name.is_empty() {
                check.push(base.join(&given_name));
            }
            if let Some(l) = check.iter().find(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())) {
                return Ok(format!("[error] {} is a symbolic link, so no worktree is made there. Remove the link first.", l.display()));
            }
        }
        let valid_wt_name = |n: &str| {
            !n.is_empty()
                && n != "."
                && n != ".."
                && !n.starts_with('-')
                && !n.starts_with('.')
                && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        let (wt, made) = if !given.is_empty() {
            let name = given.replace('\\', "/");
            let name = name.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
            let p = base.join(&name);
            let under_base = std::fs::canonicalize(&base)
                .ok()
                .zip(std::fs::canonicalize(&p).ok())
                .is_some_and(|(bc, pc)| pc.starts_with(&bc) && pc != bc);
            if !valid_wt_name(&name) || !p.is_dir() || !under_base {
                return Ok(format!("[error] {given} is not an existing worktree under .claude/worktrees/ of this folder. Leave path out to create a new one."));
            }
            (p, String::new())
        } else {
            let raw = text_arg(&a, &["name"]);
            let mut name: String = raw
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c))
                .skip_while(|c| *c == '-' || *c == '.')
                .take(40)
                .collect();
            if !valid_wt_name(&name) {
                name = format!("wt-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            }
            let p = base.join(&name);
            if p.exists() {
                return Ok(format!("[error] a worktree named {name} already exists; pass path='.claude/worktrees/{name}' to switch into it, or choose another name."));
            }
            let _ = std::fs::create_dir_all(&base);
            let branch = format!("worktree-{name}");
            if let Err(e) = git(ctx, &format!("worktree add -b {branch} -- .claude/worktrees/{name}")).await {
                return Ok(format!("[error] git worktree add failed: {e}"));
            }
            (p, format!(" on the new branch {branch}"))
        };
        let wt_s = wt.to_string_lossy().into_owned();
        if let Err(e) = switch_folder(ctx, &wt_s).await {
            return Ok(format!("[error] could not switch into the worktree: {e}"));
        }
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).worktree = Some((root, wt_s.clone()));
        Ok(format!("Now working in the worktree {wt_s}{made}: /work, your file tools and bash point there, and the original folder is untouched. \
                    Commit your work there; ExitWorktree returns to the original folder."))
    })
}

fn run_exit_worktree<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let Some((root, wt)) = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).worktree.clone() else {
            return Ok("[error] this chat is not in a worktree.".into());
        };
        let action = text_arg(&a, &["action"]);
        if !["keep", "remove"].contains(&action.as_str()) {
            return Ok("[error] ExitWorktree needs action: 'keep' (leave the worktree and its branch on disk) or 'remove'.".into());
        }
        if let Err(e) = switch_folder(ctx, &root).await {
            return Ok(format!("[error] could not return to the original folder: {e}"));
        }
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).worktree = None;
        if action == "keep" {
            return Ok(format!("Back in the original folder. The worktree is kept at {wt}."));
        }
        let hooks = worktree_hooks(ctx, &root);
        if hooks.active("WorktreeRemove") {
            // Source: hooks.md:3440-3445, 3466-3483 - a WorktreeRemove hook gets worktree_path and replaces git; a
            // non-zero exit fails the removal only if the directory is still there afterwards
            let mut f = Map::new();
            f.insert("worktree_path".into(), json!(wt));
            let r = hooks.run("WorktreeRemove", None, f).await;
            let still = std::path::Path::new(&wt).exists();
            return Ok(if (r.failed || r.blocked) && still {
                let why = r.runs.iter().filter_map(|x| x.get("failed").and_then(Value::as_str)).next().unwrap_or("the hook failed").to_string();
                format!("Back in the original folder, but the WorktreeRemove hook failed ({why}) and the worktree is still at {wt}.")
            } else if still {
                format!("Back in the original folder. The WorktreeRemove hook ran; the folder {wt} is still on disk (the hook did not delete it).")
            } else {
                "Back in the original folder. The worktree was removed by the WorktreeRemove hook.".into()
            });
        }
        let name: String = wt.replace('\\', "/").trim_end_matches('/').rsplit('/').next().unwrap_or("").chars()
            .filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).collect();
        let force = if a.get("discard_changes").and_then(Value::as_bool) == Some(true) { "--force " } else { "" };
        match git(ctx, &format!("worktree remove {force}.claude/worktrees/{name}")).await {
            Ok(_) => Ok("Back in the original folder. The worktree was removed (its branch is kept).".into()),
            Err(e) => Ok(format!("Back in the original folder, but the worktree was NOT removed ({e}). It has changes that are not committed: \
                                  ask the user whether to commit or discard them, then EnterWorktree(path=...) and ExitWorktree again.")),
        }
    })
}

fn on(s: &crate::config::Settings) -> bool { s.fixes.claude_tools_only }

pub fn tools() -> Vec<Tool> {
    let t = |name: &'static str, description: &str, parameters: Value, run: super::RunFn, read_only: bool| Tool {
        name, description: description.into(), parameters, run, read_only, schema_fn: None, available: Some(on) };
    vec![
        t("TaskCreate", "Add one task to this chat's task list, which the user follows in the app. Use it for work with three or more steps: create one task per step before you start, then keep the list current with TaskUpdate. Skip it for a simple question, a greeting or plain conversation. The result gives the task's id.",
          json!({"type": "object", "properties": {
              "subject": {"type": "string", "description": "short imperative phrase, e.g. 'Extract the table rows to rows.csv'"},
              "description": {"type": "string", "description": "optional detail: what done looks like"},
              "activeForm": {"type": "string", "description": "optional present-tense form shown while it is in progress, e.g. 'Extracting the table rows'"}},
              "required": ["subject"]}), run_task_create, true),
        t("TaskUpdate", "Change one task: set its status to in_progress when you start it and to completed as soon as it is done (not in a batch at the end); status 'deleted' removes a task that is no longer needed. Keep exactly one task in_progress while you work. You can also change its subject, description or activeForm.",
          json!({"type": "object", "properties": {
              "taskId": {"type": "string", "description": "the task's id from TaskCreate or TaskList (required)"},
              "status": {"type": "string", "enum": ["pending", "in_progress", "completed", "deleted"]},
              "subject": {"type": "string"}, "description": {"type": "string"}, "activeForm": {"type": "string"}}}), run_task_update, true),
        t("TaskList", "List every task of this chat with its id and status.", json!({"type": "object", "properties": {}}), run_task_list, true),
        t("TaskGet", "Show one task in full: subject, status, activeForm and description.",
          json!({"type": "object", "properties": {"taskId": {"type": "string", "description": "the task's id"}}}), run_task_get, true),
        t("TaskStop", "Stop a running background job or monitor by its id (the id bash or Monitor gave when it started, e.g. 'job1').",
          json!({"type": "object", "properties": {"task_id": {"type": "string", "description": "the job id, e.g. 'job1'"}}, "required": ["task_id"]}), run_task_stop, false),
        t("Monitor", "Watch something in the background and react when it changes, without stopping your other work: tail a log and act on errors, poll a build or a job until its status changes, watch a folder, follow the output of a long script. You give a command; it runs in the sandbox like a bash command, and each new part of its output reaches you as a note between your steps. Every watch has a time limit (5 minutes by default, at most 30) and also stops when your answer ends; start it again if you still need it. For a command you only need the final result of, use bash.",
          json!({"type": "object", "properties": {
              "command": {"type": "string", "description": "the command whose output to watch, e.g. 'tail -f build.log' or a small polling loop"},
              "description": {"type": "string", "description": "what you are watching for, in a few words"},
              "timeout_ms": {"type": "integer", "description": "how long to watch, in milliseconds (default 300000, max 1800000)"}},
              "required": ["command"]}), run_monitor, false),
        t("PowerShell", "Run a Windows PowerShell command on the user's computer and get stdout, stderr and the exit code. It runs outside the sandbox with the user's own rights, so the application asks the user before every call: use it only for something bash cannot do (a Windows setting, a Windows-only program) and say in your note why. Each call is a new PowerShell process in the user's folder. PowerShell 5.1 syntax: no && or ||, use ';' and if ($?) { ... }.",
          json!({"type": "object", "properties": {
              "command": {"type": "string", "description": "the PowerShell command"},
              "timeout": {"type": "integer", "description": "milliseconds to wait (default 120000, max 600000)"}},
              "required": ["command"]}), run_powershell, false),
        t("EnterPlanMode", "Switch to plan mode before a change that is large, risky or can be done in several ways: you explore with read, grep, glob and read-only commands and design the approach, and no file is changed. Leave it with ExitPlanMode, which shows your plan to the user for approval. Do not use it for a small or obvious change.",
          json!({"type": "object", "properties": {}}), run_enter_plan, true),
        t("ExitPlanMode", "Show your finished plan to the user for approval and leave plan mode. Approved: plan mode is off and you carry the plan out. Not approved: you stay in plan mode and revise it. Use it only for a plan to change files, not to ask a question (ask_user does that).",
          json!({"type": "object", "properties": {"plan": {"type": "string", "description": "the plan as short Markdown: the steps you will take and the files they touch"}},
                 "required": ["plan"]}), run_exit_plan, false),
        t("ReportFindings", "Report the findings of a code review as a structured list so the application can show them, instead of writing them as text. Call it once with every finding you verified, the most serious first; an empty list means the review found nothing.",
          json!({"type": "object", "properties": {"findings": {"type": "array", "items": {"type": "object", "properties": {
              "file": {"type": "string", "description": "path of the file the finding is in"},
              "line": {"type": "integer", "description": "1-based line the finding points at"},
              "summary": {"type": "string", "description": "what is wrong"},
              "failure_scenario": {"type": "string", "description": "concrete input or state that leads to the wrong result or crash"},
              "severity": {"type": "string", "description": "optional: how serious it is"}},
              "required": ["file", "summary", "failure_scenario"]}}}, "required": ["findings"]}), run_report_findings, true),
        t("EnterWorktree", "Create an isolated git worktree of the user's folder under .claude/worktrees/, on its own new branch, and switch into it: your file tools and bash then work there and the original folder stays untouched. Use it when the user asks for a worktree, or to try a larger change without touching their checkout. Needs a git repository. With path it switches into an existing worktree under .claude/worktrees/ instead. Leave with ExitWorktree.",
          json!({"type": "object", "properties": {
              "name": {"type": "string", "description": "optional name for the new worktree (letters, digits, - _ .)"},
              "path": {"type": "string", "description": "optional: an existing worktree under .claude/worktrees/ to switch into"}}}), run_enter_worktree, false),
        t("ExitWorktree", "Leave the worktree and return to the original folder. action 'keep' leaves the worktree and its branch on disk; 'remove' deletes the worktree folder (git refuses when it has uncommitted changes unless discard_changes is true: ask the user before discarding).",
          json!({"type": "object", "properties": {
              "action": {"type": "string", "enum": ["keep", "remove"]},
              "discard_changes": {"type": "boolean", "description": "with remove: also throw away uncommitted changes", "default": false}},
              "required": ["action"]}), run_exit_worktree, false),
    ]
}
