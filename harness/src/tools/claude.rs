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
//! - wrap_up: the turn-end "next step" box (Claude Code desktop next-step box, 2026-11-29 audit): called once at the
//!   end of a working turn, before the closing message; recap (2-3 sentences, ~300 characters), an optional ask (one
//!   question, 100 characters) and, only with it, 1-2 answer buttons (24 characters). Too long is shortened, never
//!   refused; the call also completes the task still in progress. The box reaches the app as the `next_step` event and
//!   as the last line of the result (`[next_step] {json}`), which the app reads from the finished step.
//! NotebookEdit lives in fs.rs (it shares edit's checks); ListAgents and SendMessage in subagents.rs.

use super::{arg_i64, arg_str, Tool, ToolContext, ToolFuture};
use serde_json::{json, Map, Value};

/// What the chat is offered with fixes.claude_tools_only, in this order (todo_write gives way to the Task tools).
pub const CLAUDE_AGENT_TOOLS: [&str; 28] = ["tool_search", "bash", "read", "write", "edit", "grep", "glob", "load_skill",
    "TaskCreate", "TaskUpdate", "TaskList", "TaskGet", "wrap_up", "ask_user", "run_subagent", "web_fetch", "web_search",
    "TaskStop", "Monitor", "NotebookEdit", "PowerShell", "EnterPlanMode", "ExitPlanMode", "ListAgents", "SendMessage",
    "ReportFindings", "EnterWorktree", "ExitWorktree"];

/// Left out of the first request until tool_search names them (Claude Code defers its rarely used built-in tools the
/// same way).
pub const CLAUDE_DEFERRED: [(&str, &str); 13] = [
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

// ------------------------------------------------------------------ wrap_up (Claude Code desktop next-step box, 2026-11-29 audit)
pub const WRAP_RECAP_MAX: usize = 300;
pub const WRAP_ASK_MAX: usize = 100;
pub const WRAP_LABEL_MAX: usize = 24;

/// One line of at most `max` characters: spaces collapsed; a longer text is cut at a word boundary when that keeps most
/// of it, with "…" when `ellipsis` (a button label gets none: a click sends it as the user's words). true = shortened.
fn clip(s: &str, max: usize, ellipsis: bool) -> (String, bool) {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return (s, false);
    }
    let room = if ellipsis { max.saturating_sub(1) } else { max };
    let head: String = s.chars().take(room).collect();
    let at_word_end = s.chars().nth(room).map_or(true, char::is_whitespace);
    let cut = match head.rfind(' ') {
        Some(i) if !at_word_end && head[..i].chars().count() * 10 >= room * 6 => head[..i].to_string(),
        _ => head,
    };
    let cut = cut.trim_end_matches(|c: char| c.is_whitespace() || ",;:-–—".contains(c)).to_string();
    (if ellipsis { format!("{cut}…") } else { cut }, true)
}

/// The button labels: strings or {label}, a JSON-encoded list too (models send both); empty and repeated ones dropped.
fn wrap_labels(v: Option<&Value>) -> (Vec<String>, usize, bool) {
    let parsed;
    let list = match v {
        Some(Value::Array(a)) => a.as_slice(),
        Some(Value::String(s)) if s.trim_start().starts_with('[') => {
            parsed = serde_json::from_str::<Vec<Value>>(s).unwrap_or_default();
            parsed.as_slice()
        }
        Some(Value::String(s)) if !s.trim().is_empty() => {
            parsed = vec![Value::String(s.clone())];
            parsed.as_slice()
        }
        _ => &[],
    };
    let (mut out, mut cut): (Vec<String>, bool) = (vec![], false);
    let mut given = 0;
    for x in list {
        let raw = match x {
            Value::String(s) => s.as_str(),
            Value::Object(o) => o.get("label").and_then(Value::as_str).unwrap_or(""),
            _ => "",
        };
        let (l, c) = clip(raw, WRAP_LABEL_MAX, false);
        if l.is_empty() {
            continue;
        }
        given += 1;
        if out.len() < 2 && !out.iter().any(|o: &String| o.to_lowercase() == l.to_lowercase()) {
            cut |= c;
            out.push(l);
        }
    }
    (out, given, cut)
}

fn run_wrap_up<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let (recap, recap_cut) = clip(&text_arg(&a, &["recap", "summary"]), WRAP_RECAP_MAX, true);
        if recap.is_empty() {
            // never fails the turn: the model can call again or just write its closing message
            return Ok("Nothing was shown: recap is empty. Call wrap_up again with a recap of two or three short sentences, \
                       or go on with your closing message.".into());
        }
        let (ask, ask_cut) = clip(&text_arg(&a, &["ask", "question"]), WRAP_ASK_MAX, true);
        let (mut labels, given, label_cut) = wrap_labels(a.get("actions").or_else(|| a.get("buttons")));
        let mut notes: Vec<String> = vec![];
        if recap_cut {
            notes.push(format!("the recap was shortened to {WRAP_RECAP_MAX} characters"));
        }
        if ask_cut {
            notes.push(format!("the question was shortened to {WRAP_ASK_MAX} characters"));
        }
        if ask.is_empty() && !labels.is_empty() {
            labels.clear();
            notes.push("buttons answer a question, so with no ask they were left out".into());
        } else {
            if given > labels.len() {
                notes.push("only the first two different buttons were kept".into());
            }
            if label_cut {
                notes.push(format!("a button label was shortened to {WRAP_LABEL_MAX} characters"));
            }
        }
        // the task still in progress is done now (the turn's work is over)
        let closed = {
            let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut n = 0;
            for t in st.tasks.iter_mut().filter(|t| t["status"] == "in_progress") {
                t["status"] = json!("completed");
                n += 1;
            }
            n
        };
        if closed > 0 {
            sync(ctx);
        }
        if let Some(b) = &ctx.events {
            b.emit(&ctx.session_id, "next_step", crate::data!("recap" => recap.clone(), "ask" => ask.clone(), "actions" => labels.clone()));
        }
        let shown = json!({"recap": &recap, "ask": &ask, "actions": &labels});
        let mut out = if ask.is_empty() {
            "The recap is kept as this turn's status; with no question, no box is drawn.".to_string()
        } else {
            let n = labels.len();
            format!("The next-step box is shown under your answer: the recap and the question{}.",
                    if n == 0 { String::new() } else { format!(", with {n} button{}", if n == 1 { "" } else { "s" }) })
        };
        if closed > 0 {
            out += &format!(" The task in progress was marked completed{}.", if closed > 1 { format!(" ({closed} tasks)") } else { String::new() });
        }
        if !notes.is_empty() {
            out += &format!(" Note: {}.", notes.join("; "));
        }
        out += if ask.is_empty() { " Now write your closing message: your full answer to the user." }
               else { " Now write your closing message: your full answer to the user (the box does not replace it), without repeating the box's question." };
        out += &format!("\n[next_step] {}", serde_json::to_string(&shown).unwrap_or_default());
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
        let r = crate::sandbox::run_program(argv, Some(ctx.workdir.clone()), std::time::Duration::from_secs_f64(secs)).await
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
        let (wt, made) = if !given.is_empty() {
            let name = given.replace('\\', "/");
            let name = name.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
            let p = base.join(&name);
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) || !p.is_dir() {
                return Ok(format!("[error] {given} is not an existing worktree under .claude/worktrees/ of this folder. Leave path out to create a new one."));
            }
            (p, String::new())
        } else {
            let raw = text_arg(&a, &["name"]);
            let mut name: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).take(40).collect();
            if name.is_empty() {
                name = format!("wt-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            }
            let p = base.join(&name);
            if p.exists() {
                return Ok(format!("[error] a worktree named {name} already exists; pass path='.claude/worktrees/{name}' to switch into it, or choose another name."));
            }
            let _ = std::fs::create_dir_all(&base);
            let branch = format!("worktree-{name}");
            if let Err(e) = git(ctx, &format!("worktree add .claude/worktrees/{name} -b {branch}")).await {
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
        t("TaskCreate", "Add one task to this chat's task list, which the user follows in the app. Use it for work with three or more steps: create one task per step before you start, then keep the list current with TaskUpdate. Skip it for a simple question, a greeting or plain conversation. The result gives the task's id. Create the tasks together with the first tool call of the work, and do not repeat the list as text in your answer: the user already sees it.",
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
        t("wrap_up", "Show the user a small next-step box at the end of a working turn. Call it once, when the work is done and right before your closing message, in a turn where you kept a task list, changed files, ran commands or did several steps. Do not call it for a short answer, a greeting or plain conversation. recap: two or three short sentences on what is now true or changed, then what is not done or not checked yet. ask, only when the next move is the user's decision (a choice of approach, a go-ahead, an approval): that one decision as a single short question, with no reasons and without listing the options. actions, only with ask: one or two buttons that answer it, your recommendation first; a click sends the button's label as the user's next message, so write the label as the user's own short reply. Without ask the box shows nothing and the recap is kept as the turn's status. Write the box in the language of your reply. Your closing message still follows this call and is your full answer: the box never replaces it, and the message does not repeat the box's question. Calling it also marks the task in progress completed.",
          json!({"type": "object", "properties": {
              "recap": {"type": "string", "description": "two or three short sentences, at most 300 characters: what is now true or changed, then what is not done or not verified"},
              "ask": {"type": "string", "description": "optional: the one decision the user must make next, as one question of at most 100 characters, with no reasons and no list of options"},
              "actions": {"type": "array", "maxItems": 2, "description": "optional, only with ask: 1-2 buttons that answer the question, the recommended one first",
                          "items": {"type": "object", "properties": {"label": {"type": "string", "description": "1-3 words, at most 24 characters, e.g. 'Yes, go ahead'"}}, "required": ["label"]}}},
              "required": ["recap"]}), run_wrap_up, true),
        t("TaskStop", "Stop a running background job or monitor by its id (the id bash or Monitor gave when it started, e.g. 'job1').",
          json!({"type": "object", "properties": {"task_id": {"type": "string", "description": "the job id, e.g. 'job1'"}}, "required": ["task_id"]}), run_task_stop, false),
        t("Monitor", "Watch something in the background and react when it changes, without stopping your other work: tail a log and act on errors, poll a build or a job until its status changes, watch a folder, follow the output of a long script. You give a command; it runs in the sandbox like a bash command, and each new part of its output reaches you as a note between your steps. Every watch has a time limit (5 minutes by default, at most 30) and also stops when your answer ends; start it again if you still need it. For a command you only need the final result of, use bash. Pick by how many notes you need: for one (a build finishing, a server ready) use bash with run_in_background and a command that exits when the condition is true, not an endless tail. Make every pipe stage flush each line (grep --line-buffered, awk with fflush()), or matches wait unseen in a buffer. Match failure lines too (Error, Traceback, FAILED, Killed), not only success: a watch that looks only for success stays silent through a crash. Filter to the lines you would act on; a watch that floods notes is stopped.",
          json!({"type": "object", "properties": {
              "command": {"type": "string", "description": "the command whose output to watch, e.g. 'tail -f build.log' or a small polling loop"},
              "description": {"type": "string", "description": "what you are watching for, in a few words"},
              "timeout_ms": {"type": "integer", "description": "how long to watch, in milliseconds (default 300000, max 1800000)"}},
              "required": ["command"]}), run_monitor, false),
        t("PowerShell", "Run a Windows PowerShell command on the user's computer and get stdout, stderr and the exit code. It runs outside the sandbox with the user's own rights, so the application asks the user before every call: use it only for something bash cannot do (a Windows setting, a Windows-only program) and say in your note why. Each call is a new PowerShell process in the user's folder. PowerShell 5.1 syntax: no && or || (use ';' and if ($?) { ... }), and no ternary, ?? or ?. operators (use if/else). Do not redirect a native program's stderr with 2>&1: 5.1 turns each line into an error and reports failure. Set-Content and Add-Content write the ANSI code page: pass -Encoding utf8 for files other tools read. ConvertFrom-Json returns objects, not hashtables. Unix commands do not exist here: head/tail -> Select-Object -First/-Last or Get-Content -TotalCount/-Tail, which -> Get-Command, wc -l -> Measure-Object -Line, mkdir -p -> New-Item -ItemType Directory -Force, rm -rf -> Remove-Item -Recurse -Force, 2>/dev/null -> 2>$null, VAR=x cmd -> $env:VAR='x'; cmd, and bash if/for are parse errors. Never use interactive cmdlets (Read-Host, Get-Credential, pause); add -Confirm:$false to a destructive cmdlet you mean to run. -ErrorAction SilentlyContinue still fails the call: to ignore a failure use try { ... -ErrorAction Stop } catch {}. Pass multi-line text in a single-quoted here-string whose closing '@ starts at column 0. Name helper functions Verb-Noun: a built-in alias (rm, del, sc, rd) runs instead of a function with the same name.",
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;
    use std::sync::Arc;

    fn env(tag: &str, cto: bool) -> ToolContext {
        let wd = std::env::temp_dir().join(format!("arc-wrapup-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wd);
        std::fs::create_dir_all(&wd).unwrap();
        let mut s = Settings::default();
        s.paths.data_dir = wd.join("data").to_string_lossy().into_owned();
        s.fixes.claude_tools_only = cto;
        let s = Arc::new(s);
        std::env::set_var("ARCNAVE_ALLOW_UNSAFE_SANDBOX", "1");
        let mut sb = crate::sandbox::Sandbox::new(s.clone(), &wd.to_string_lossy(), Some("unsafe"), None);
        sb.ok = true;
        sb.tested = true;
        let mut ctx = ToolContext::new(s, sb, "wrap1");
        ctx.events = Some(crate::events::EventBus::new(100));
        ctx
    }

    fn events(ctx: &ToolContext, kind: &str) -> Vec<Value> {
        ctx.events.as_ref().unwrap().history(&ctx.session_id).into_iter().filter(|e| e["type"] == kind).collect()
    }

    /// The box line at the end of the result, which the app reads from the finished step.
    fn box_of(r: &str) -> Value {
        serde_json::from_str(r.rsplit_once("\n[next_step] ").expect(r).1).unwrap()
    }

    #[tokio::test]
    async fn wrap_up_shortens_politely_and_emits_the_box() {
        let ctx = env("len", true);
        let reg = crate::tools::default_registry();
        let recap = "Pudhu chart file ready aagiduchu, data ellam check pannitten. ".repeat(8);
        let ask = format!("Should I {} send it?", "really ".repeat(30));
        let r = reg.call("wrap_up", &ctx, json!({"recap": recap, "ask": ask,
            "actions": [{"label": "Yes, send it now please right away"}, "Not now", "yes, SEND IT NOW please right away", "Later"]})).await;
        assert!(!r.starts_with("[error]"), "{r}");
        assert!(r.contains("shortened to 300 characters") && r.contains("shortened to 100 characters") && r.contains("first two different buttons"), "{r}");
        assert!(r.contains("without repeating the box's question"), "{r}");
        let b = box_of(&r);
        let rc = b["recap"].as_str().unwrap();
        assert!(rc.chars().count() <= WRAP_RECAP_MAX && rc.ends_with('…') && !rc.contains("  "), "{rc}");
        assert!(b["ask"].as_str().unwrap().chars().count() <= WRAP_ASK_MAX && b["ask"].as_str().unwrap().ends_with('…'));
        assert_eq!(b["actions"], json!(["Yes, send it now please", "Not now"]));
        let ev = events(&ctx, "next_step");
        assert_eq!(ev.len(), 1);
        assert_eq!((&ev[0]["recap"], &ev[0]["ask"], &ev[0]["actions"]), (&b["recap"], &b["ask"], &b["actions"]));
        // within the limits nothing changes and no note is added
        let r = reg.call("wrap_up", &ctx, json!({"recap": "Chart ready. Not sent yet.", "ask": "Send it to the class group?", "actions": [{"label": "Send it"}]})).await;
        assert!(!r.contains("Note:") && r.contains("with 1 button."), "{r}");
        assert_eq!(box_of(&r), json!({"recap": "Chart ready. Not sent yet.", "ask": "Send it to the class group?", "actions": ["Send it"]}));
    }

    #[tokio::test]
    async fn wrap_up_without_ask_drops_buttons_and_an_empty_recap_shows_nothing() {
        let ctx = env("noask", true);
        let reg = crate::tools::default_registry();
        let r = reg.call("wrap_up", &ctx, json!({"recap": "Files renamed. Nothing else changed.", "actions": ["OK"]})).await;
        assert!(r.contains("no box is drawn") && r.contains("with no ask they were left out") && !r.contains("repeating"), "{r}");
        assert_eq!(box_of(&r), json!({"recap": "Files renamed. Nothing else changed.", "ask": "", "actions": []}));
        // an empty recap does not fail the turn and draws nothing
        let r = reg.call("wrap_up", &ctx, json!({"recap": "  ", "ask": "Go on?"})).await;
        assert!(r.starts_with("Nothing was shown: recap is empty.") && !r.contains("[next_step]"), "{r}");
        assert_eq!(events(&ctx, "next_step").len(), 1);
        // a JSON-encoded list of labels, as some models send it
        let r = reg.call("wrap_up", &ctx, json!({"recap": "Done.", "ask": "Commit it?", "actions": "[\"Commit\", \"Not yet\"]"})).await;
        assert_eq!(box_of(&r)["actions"], json!(["Commit", "Not yet"]));
    }

    #[tokio::test]
    async fn wrap_up_completes_the_task_in_progress() {
        let ctx = env("tasks", true);
        let reg = crate::tools::default_registry();
        reg.call("TaskCreate", &ctx, json!({"subject": "Read the notes"})).await;
        reg.call("TaskCreate", &ctx, json!({"subject": "Draw the chart"})).await;
        reg.call("TaskUpdate", &ctx, json!({"taskId": "1", "status": "completed"})).await;
        reg.call("TaskUpdate", &ctx, json!({"taskId": "2", "status": "in_progress"})).await;
        let before = events(&ctx, "todo").len();
        let r = reg.call("wrap_up", &ctx, json!({"recap": "Chart drawn from the notes."})).await;
        assert!(r.contains("The task in progress was marked completed."), "{r}");
        let st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).tasks.clone();
        assert!(st.iter().all(|t| t["status"] == "completed"), "{st:?}");
        let todo = events(&ctx, "todo");
        assert_eq!(todo.len(), before + 1);
        assert_eq!(todo.last().unwrap()["todos"], json!([{"content": "Read the notes", "status": "completed"}, {"content": "Draw the chart", "status": "completed"}]));
        // nothing in progress: no task changes and no new todo event
        let r = reg.call("wrap_up", &ctx, json!({"recap": "Still done."})).await;
        assert!(!r.contains("marked completed") && events(&ctx, "todo").len() == before + 1, "{r}");
    }

    #[tokio::test]
    async fn wrap_up_is_offered_only_with_the_flag_and_never_deferred() {
        assert!(CLAUDE_AGENT_TOOLS.contains(&"wrap_up") && !CLAUDE_DEFERRED.iter().any(|(n, _)| *n == "wrap_up"));
        let reg = crate::tools::default_registry();
        let off = env("off", false);
        assert!(reg.call("wrap_up", &off, json!({"recap": "x"})).await.starts_with("[error]"));
        assert!(events(&off, "next_step").is_empty());
        let on = env("on", true);
        let has = |c: &ToolContext| reg.schemas(&c.settings, None, None).iter().any(|t| t["function"]["name"] == "wrap_up");
        assert!(has(&on) && !has(&off));
        // the description names no vendor
        let d = reg.schemas(&on.settings, None, None).into_iter().find(|t| t["function"]["name"] == "wrap_up").unwrap();
        let d = d["function"]["description"].as_str().unwrap().to_lowercase();
        assert!(!d.contains("claude") && !d.contains("anthropic"), "{d}");
    }

    #[test]
    fn clip_cuts_at_a_word_and_keeps_short_text() {
        assert_eq!(clip("  Yes,   go ahead ", 24, false), ("Yes, go ahead".to_string(), false));
        assert_eq!(clip("Run the full test suite again", 24, false), ("Run the full test suite".to_string(), true));
        assert_eq!(clip("abcdefghijklmnopqrstuvwxyz0123", 24, false).0.chars().count(), 24);
        let (t, cut) = clip("இது ஒரு நீண்ட தமிழ் வாக்கியம் இங்கே உள்ளது", 20, true);
        assert!(cut && t.chars().count() <= 20 && t.ends_with('…'), "{t}");
    }
}
