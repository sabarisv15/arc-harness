//! todo_write, ask_user, confirm_action and load_skill (port of harness/tools/todo.py, user.py and skill.py).

use super::{arg_str, arg_true, Tool, ToolContext, ToolFuture};
use crate::skills::{resource_list, SkillRegistry};
use serde_json::{json, Map, Value};

// ------------------------------------------------------------------ todo_write

const STATUSES: [&str; 3] = ["pending", "in_progress", "completed"];

fn mark(status: &str) -> &'static str {
    match status { "in_progress" => "[>]", "completed" => "[x]", _ => "[ ]" }
}

pub fn render(todos: &[Value]) -> String {
    todos.iter().map(|t| format!("{} {}", mark(t["status"].as_str().unwrap_or("")), t["content"].as_str().unwrap_or("")))
        .collect::<Vec<_>>().join("\n")
}

fn run_todo<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let mut clean = vec![];
        for t in a.get("todos").and_then(|t| t.as_array()).into_iter().flatten() {
            let Some(o) = t.as_object() else { continue };
            let content = match o.get("content") { Some(Value::String(s)) => s.clone(), Some(Value::Null) | None => String::new(),
                                                   Some(v) => crate::llm::py_dumps(v) };
            let content = crate::pystr::strip(&content).to_string();
            if content.is_empty() {
                continue;
            }
            let st = match o.get("status") { Some(Value::String(s)) => s.clone(), None => "pending".into(), Some(v) => crate::llm::py_dumps(v) };
            let st = if STATUSES.contains(&st.as_str()) { st } else { "pending".into() };
            clean.push(json!({"content": content.chars().take(200).collect::<String>(), "status": st}));
        }
        if clean.is_empty() {
            return Ok("[error] todos is empty; send the whole list, each item with content and status.".into());
        }
        let kept: Vec<Value> = clean.iter().take(30).cloned().collect();
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).todos = kept.clone();
        if let Some(b) = &ctx.events {
            b.emit(&ctx.session_id, "todo", crate::data!("todos" => kept.clone()));
        }
        let busy = clean.iter().filter(|t| t["status"] == "in_progress").count();
        let note = if busy <= 1 { String::new() } else { format!("\n[note] {busy} items are in_progress; keep one at a time.") };
        let done = clean.iter().filter(|t| t["status"] == "completed").count();
        Ok(format!("Task list saved ({done}/{} done):\n{}{note}", clean.len(), render(&kept)))
    })
}

const TODO_DESC: &str = "Write your task list for this chat: the whole list each time, which replaces the previous one. Use it for work with three or more steps, so you and the user can see what is done and what is left; skip it for a simple question, a greeting or plain conversation. Keep exactly one item in_progress while you work, mark an item completed as soon as it is done (not in a batch at the end), and add items you discover on the way. Items are short imperative phrases, e.g. 'Extract the table rows to rows.csv'.";

// ------------------------------------------------------------------ ask_user / confirm_action

const MAX_QUESTIONS: usize = 4;
const HEADER_MAX: usize = 12;
pub const NO_ANSWER: &str = "[user did not answer; proceed with the most reasonable assumption and say which one you took]";
const OTHER: [&str; 4] = ["other", "other (please specify)", "other (specify)", "something else"];

fn sval(v: Option<&Value>) -> String {
    match v { Some(Value::String(s)) => s.clone(), None | Some(Value::Null) => String::new(), Some(o) => crate::llm::py_dumps(o) }
}

/// (labels, descriptions, error); "Other" is implicit, so a model-written "Other" row is dropped.
fn options(raw: Option<&Value>) -> (Vec<String>, Vec<String>, String) {
    let (mut labels, mut descs) = (vec![], vec![]);
    for o in raw.and_then(|r| r.as_array()).into_iter().flatten() {
        let (lab, d) = match o {
            Value::Object(m) => {
                let l = { let a = sval(m.get("label")); if a.is_empty() { sval(m.get("value")) } else { a } };
                (crate::pystr::strip(&l).to_string(), crate::pystr::strip(&sval(m.get("description"))).to_string())
            }
            other => (crate::pystr::strip(&sval(Some(other))).to_string(), String::new()),
        };
        if lab.is_empty() || OTHER.contains(&lab.to_lowercase().as_str()) {
            continue;
        }
        labels.push(lab);
        descs.push(d);
    }
    if !labels.is_empty() && !(2..=4).contains(&labels.len()) {
        let n = labels.len();
        return (labels, descs, format!("give 2-4 options per question ({n} given); the user can always type their own answer, \
                                         so do not add an 'Other' option"));
    }
    (labels, descs, String::new())
}

fn answer_text(a: &Value) -> String {
    match a {
        Value::Array(x) => x.iter().map(|v| sval(Some(v))).collect::<Vec<_>>().join("; "),
        other => sval(Some(other)),
    }
}

fn own_words(a: &Value, labels: &[String]) -> bool {
    let picked: Vec<String> = match a { Value::Array(x) => x.iter().map(|v| sval(Some(v))).collect(), o => vec![sval(Some(o))] };
    !labels.is_empty() && picked.iter().any(|p| !labels.contains(&crate::pystr::strip(p).to_string()))
}

async fn ask_one(ctx: &ToolContext, q: &Map<String, Value>, labels: &[String], descs: &[String]) -> Option<Value> {
    let gate = ctx.approvals.as_ref()?;
    let header: String = crate::pystr::strip(&sval(q.get("header"))).chars().take(HEADER_MAX).collect();
    let details = labels.iter().zip(descs).filter(|(_, d)| !d.is_empty()).map(|(l, d)| format!("{l}: {d}"))
        .collect::<Vec<_>>().join("\n");
    let multi = q.get("multi_select").map(|v| super::arg_true(&Map::from_iter([("x".to_string(), v.clone())]), "x")).unwrap_or(false);
    gate.ask(&ctx.session_id, &sval(q.get("question")), labels, multi, &header, &details).await
}

fn run_ask<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        if ctx.approvals.is_none() {
            return Ok("[error] no user channel available; proceed with the most reasonable assumption and state it".into());
        }
        let mut qs: Vec<Map<String, Value>> = vec![];
        if arg_true(&a, "questions") {
            let Some(list) = a.get("questions").and_then(|q| q.as_array()) else {
                return Ok("[error] questions must be a list of {question, options, multi_select, header}".into());
            };
            for (i, q) in list.iter().enumerate() {
                let i = i + 1;
                let m = match q {
                    Value::String(s) => Map::from_iter([("question".to_string(), json!(s))]),
                    Value::Object(m) => m.clone(),
                    _ => return Ok(format!("[error] bad arguments for ask_user: item {i} of questions must be an object with a \
                                            'question' string (and optional 'options', a list of 2-4 strings), e.g. \
                                            {{\"question\": \"Which year?\", \"options\": [\"2024\", \"2025\"]}}")),
                };
                if !matches!(m.get("question"), None | Some(Value::Null) | Some(Value::String(_))) {
                    return Ok(format!("[error] bad arguments for ask_user: item {i} of questions must be an object with a \
                                       'question' string (and optional 'options', a list of 2-4 strings), e.g. \
                                       {{\"question\": \"Which year?\", \"options\": [\"2024\", \"2025\"]}}"));
                }
                if !matches!(m.get("options"), None | Some(Value::Null) | Some(Value::Array(_))) {
                    return Ok(format!("[error] bad arguments for ask_user: 'options' in item {i} of questions must be a list of 2-4 strings"));
                }
                qs.push(m);
            }
        } else if let Some(q) = arg_str(&a, "question").filter(|q| !q.is_empty()) {
            let mut m = Map::new();
            m.insert("question".into(), json!(q));
            m.insert("options".into(), a.get("options").cloned().unwrap_or(Value::Null));
            m.insert("multi_select".into(), json!(arg_true(&a, "multi_select")));
            m.insert("header".into(), json!(arg_str(&a, "header").unwrap_or_default()));
            qs.push(m);
        }
        qs.retain(|q| !crate::pystr::strip(&sval(q.get("question"))).is_empty());
        if qs.is_empty() {
            return Ok("[error] ask_user needs a question (or questions)".into());
        }
        if qs.len() > MAX_QUESTIONS {
            return Ok(format!("[error] at most {MAX_QUESTIONS} questions per call ({} given); ask the most important ones", qs.len()));
        }
        let mut parsed = vec![];
        for q in qs {
            let (labels, descs, err) = options(q.get("options"));
            if !err.is_empty() {
                let qt: String = sval(q.get("question")).chars().take(80).collect();
                return Ok(format!("[error] {err}: {qt}"));
            }
            parsed.push((q, labels, descs));
        }
        if parsed.len() == 1 {
            let (q, labels, descs) = &parsed[0];
            let Some(ans) = ask_one(ctx, q, labels, descs).await else { return Ok(NO_ANSWER.into()) };
            let text = answer_text(&ans);
            return Ok(if own_words(&ans, labels) { format!("[user answered in their own words] {text}") }
                      else { format!("[user answered] {text}") });
        }
        let (mut lines, mut missing) = (vec![], false);
        for (i, (q, labels, descs)) in parsed.iter().enumerate() {
            let i = i + 1;
            let ans = if missing { None } else { ask_one(ctx, q, labels, descs).await };
            let qt = sval(q.get("question"));
            match ans {
                None => {
                    missing = true; // the user is away: do not wait on the rest one by one
                    lines.push(format!("{i}. {qt} -> (no answer)"));
                }
                Some(a) => {
                    let own = if own_words(&a, labels) { " (in their own words)" } else { "" };
                    lines.push(format!("{i}. {qt} -> {}{own}", answer_text(&a)));
                }
            }
        }
        let mut out = format!("[user answered]\n{}", lines.join("\n"));
        if missing {
            out += &format!("\n{NO_ANSWER}");
        }
        Ok(out)
    })
}

const ASK_DESC: &str = "Ask the user up to 4 short questions and wait for the answers. Use it only when the choice changes the result and cannot be worked out from the message or the files (for example which of two accounts to use); for small details, pick the sensible default and say which one you chose. Give 2-4 options per question when there are a few clear choices (set multi_select=true when several can apply); the user can always type their own answer instead, so do not add an 'Other' option. For one question use question and options; for several related questions use questions. If the user does not answer, continue with the most reasonable assumption.";

fn run_confirm<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let Some(gate) = &ctx.approvals else { return Ok("[denied] no approval channel available".into()) };
        let action = arg_str(&a, "action").unwrap_or_default();
        let details = arg_str(&a, "details").unwrap_or_default();
        let ok = gate.confirm(&ctx.session_id, &action, &details, false, None).await;
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).approvals.push(json!({"action": action, "approved": ok}));
        Ok(if ok { "[approved] you may proceed with exactly this action".into() }
           else { "[denied] do not perform this action; choose an alternative or finish".into() })
    })
}

const CONFIRM_DESC: &str = "Ask the user to approve one action that cannot be undone or that reaches outside your workspace (deleting files, sending a message, publishing). Describe exactly what will happen and give the exact command or targets. Returns approved or denied; when denied, do not try another way to do the same thing. Reading files and running your own scripts do not need this tool; the application asks the user by itself where its settings require it.";

// ------------------------------------------------------------------ load_skill

const SKILL_DESC: &str = "Load the full instructions of one listed skill: its steps, gotchas and checks, plus its scripts copied to /work/.skills/<name>/. Call it once, as your first tool call, before you read the file or run code, when the task reads, analyses, creates or edits a kind of file a skill covers (for example the tables in a PDF, a spreadsheet's numbers, or a Word, PowerPoint or PDF file to make). Do not load a skill you do not need; each one adds to your context.";

fn skill_schema(_: &crate::config::Settings, r: Option<&SkillRegistry>) -> Option<(Option<String>, Option<Value>)> {
    let names = r.map(|r| r.names()).unwrap_or_default();
    if names.is_empty() {
        return None;
    }
    Some((Some(SKILL_DESC.into()), Some(json!({"type": "object", "properties": {"name": {"type": "string", "enum": names,
        "description": "skill name from the list"}}, "required": ["name"]}))))
}

/// Native backend: Git Bash has no /work; skill paths become the real copy folder, /work/<file> becomes <file>.
pub fn native_paths(sb: &crate::sandbox::Sandbox, text: &str) -> String {
    let sk = sb.bash_path(Some(&sb.skills_root().to_string_lossy())).trim_end_matches('/').to_string();
    let mut t = text.to_string();
    if let Some(sc) = &sb.scratch {
        t = t.replace("/work/rows", &format!("{}/rows", sb.bash_path(Some(&sc.to_string_lossy())).trim_end_matches('/')));
    }
    t.replace("/work/.skills/", &format!("{sk}/")).replace("/work/", "")
}

/// P3: the effort level name a skill sees in ${CLAUDE_EFFORT} (skills.md:509).
fn effort_level(name: &str) -> &'static str {
    match name {
        "light" => "low",
        "high" => "high",
        "xhigh" => "xhigh", // R1 (ha-8664678.txt:19)
        "ultra" => "max",
        _ => "medium",
    }
}

/// P3: may an injected skill command run? Source: skills.md:814-824 - checked against the permission rules with no
/// prompt: a deny or ask rule aborts, an allow rule (configured, this chat's "always" answers, or the skill's own
/// `allowed-tools`) runs it; anything else aborts unless it is a read-only command (which needs no rule,
/// permissions.md:240).
fn inject_permitted(ctx: &ToolContext, sb: &crate::sandbox::Sandbox, cmd: &str, extra_allow: &[String]) -> Result<(), String> {
    use crate::permrules::{check, Kind, PathCtx, Rules};
    let p = &ctx.settings.permissions;
    let base = if p.config_dir.is_empty() { String::new() } else { crate::sandbox::to_bash(&p.config_dir) };
    let mut rules = Rules::from_lists(&p.allow, &p.ask, &p.deny, &base);
    if let Some(a) = &ctx.approvals {
        for raw in a.session_rules(&ctx.session_id) {
            rules.add(Kind::Allow, &raw, "");
        }
    }
    for raw in extra_allow {
        rules.add(Kind::Allow, raw, "");
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    let active_wd = if sb.workdir.is_empty() { ctx.workdir.as_str() } else { sb.workdir.as_str() };
    let pctx = PathCtx { cwd: crate::sandbox::to_bash(active_wd), home: crate::sandbox::to_bash(&home), ci: cfg!(windows) };
    let roots = vec![sb.bash_path(None)];
    let ro = |c: &str| crate::readonly::read_only_command(c, &roots);
    let mut args = Map::new();
    args.insert("cmd".into(), json!(cmd));
    match check(&rules, "bash", &args, &pctx, &ro) {
        Some(h) if h.kind == Kind::Allow => Ok(()),
        Some(h) => Err(format!("the {} rule {} matches it", if h.kind == Kind::Deny { "deny" } else { "ask" }, h.rule)),
        None if ro(cmd) => Ok(()),
        None => Err("no allow rule covers it (add it to the skill's allowed-tools or to permissions.allow)".into()),
    }
}

/// P3: a skill's text as the model gets it (skills.md:503-536, 734-824): `!`cmd`` / ```! blocks run first through the
/// chat's sandboxed bash (120 s, the Bash tool's default; their output replaces them and is not scanned again), then the
/// argument placeholders and ${CLAUDE_*} variables. A failed or refused command aborts the whole invocation.
/// `skill_shell_execution`: bundled-only (folder skills get "[shell command execution disabled by policy]", the
/// placeholder of skills.md:770), all, or none.
/// Cap inline skill `` !`cmd` `` stdout to prevent context/token bombs (RDT-18).
const MAX_SKILL_SHELL_OUT_CHARS: usize = 16_384;

async fn render_body(
    ctx: &ToolContext,
    sk: &crate::skills::Skill,
    args: Option<&str>,
    sb: &crate::sandbox::Sandbox,
    mutate_parent_rules: bool,
) -> Result<String, String> {
    use crate::skills::{exit1_ok, shell_pieces, substitute_args, substitute_vars, Piece, SkillSource};
    let native = sb.backend == "native";
    let skill_dir = match (sk.source, ctx.skills.as_ref().and_then(|r| r.folder.clone())) {
        (SkillSource::Command, Some(f)) => format!("/work/{}", crate::skills::rel_posix(&sk.path, &f)).trim_end_matches('/').to_string(),
        _ => format!("/work/.skills/{}", sk.dir_name()),
    };
    let project_dir = if native { sb.bash_path(None) } else { "/work".to_string() };
    let effort = effort_level(&ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).effort_name.clone()).to_string();
    // P5 plugins-reference.md:567: a plugin skill's text also gets ${CLAUDE_PLUGIN_ROOT} (the Git Bash form on the
    // native backend; the host path elsewhere)
    let plugin_root = sk.plugin_root.as_ref().map(|r| if native { sb.bash_path(Some(&r.display().to_string())) } else { r.display().to_string() })
        .unwrap_or_default();
    let mut vars = vec![("CLAUDE_SKILL_DIR", skill_dir.as_str()), ("CLAUDE_PROJECT_DIR", project_dir.as_str()),
                        ("CLAUDE_SESSION_ID", ctx.session_id.as_str()), ("CLAUDE_EFFORT", effort.as_str())];
    if sk.plugin_root.is_some() {
        vars.push(("CLAUDE_PLUGIN_ROOT", plugin_root.as_str()));
    }
    let allow: Vec<String> = sk.allowed_tools.iter().map(|r| substitute_vars(r, &vars)).collect();
    let policy = ctx.settings.skill_shell_execution.trim();
    let may_run = match policy { "all" => true, "none" => false, _ => !sk.from_folder() };
    let pieces = shell_pieces(&sk.body());
    // the text pieces joined with a NUL where each command goes: arguments are substituted in the text only, so a value
    // can never become a command (skills.md:532), and "no placeholder took them" is judged on the whole text
    let mut texts = String::new();
    for p in &pieces {
        match p {
            Piece::Text(t) => texts.push_str(&t.replace('\u{0}', "")),
            Piece::Shell(..) => texts.push('\u{0}'),
        }
    }
    let text_done = substitute_vars(&substitute_args(&texts, args.unwrap_or(""), &sk.arguments), &vars);
    let mut text_parts = text_done.split('\u{0}');
    let mut out = String::new();
    for p in &pieces {
        let Piece::Shell(pat, cmd) = p else { continue };
        out.push_str(text_parts.next().unwrap_or(""));
        if !may_run {
            out.push_str("[shell command execution disabled by policy]");
            continue;
        }
        let mut c = substitute_vars(cmd, &vars);
        if native {
            c = native_paths(sb, &c);
        }
        inject_permitted(ctx, sb, &c, &allow).map_err(|why| format!("Shell command permission check failed for pattern \"{pat}\": {why}"))?;
        let r = sb.run(&c, Some(120), &[]).await.map_err(|e| format!("Shell command failed for pattern \"{pat}\": {}", e.0))?;
        let mut text = r.stdout.clone();
        if !r.stderr.trim().is_empty() {
            text = format!("{}\n{}", text.trim_end(), r.stderr.trim_end());
        }
        if r.timed_out || (r.exit_code != 0 && !(r.exit_code == 1 && exit1_ok(&c))) {
            return Err(format!("Shell command failed for pattern \"{pat}\" (exit {}): {}", r.exit_code, crate::pystr::strip(&text)));
        }
        let trimmed = text.trim_end();
        if trimmed.chars().count() > MAX_SKILL_SHELL_OUT_CHARS {
            let cut: String = trimmed.chars().take(MAX_SKILL_SHELL_OUT_CHARS).collect();
            out.push_str(&cut);
            out.push_str("\n...[output truncated]");
        } else {
            out.push_str(trimmed);
        }
    }
    for rest in text_parts {
        out.push_str(rest);
    }
    // RDT-06: never leak forked skill tool lists into the parent session's skill_allow/skill_deny;
    // SEC-1: never apply allowed-tools from untrusted folder skills.
    if mutate_parent_rules {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !sk.from_folder() {
            st.skill_allow.extend(allow);
        }
        st.skill_deny.extend(sk.disallowed_tools.iter().map(|r| substitute_vars(r, &vars)));
    }
    Ok(out)
}

async fn one(ctx: &ToolContext, name: &str, needed_by: &str, args: Option<&str>) -> Result<String, String> {
    use crate::skills::SkillSource;
    let reg = ctx.skills.as_ref().unwrap();
    let sk = reg.get(name).unwrap();
    let sb = ctx.sandbox.read().await;
    let native = sb.backend == "native";
    let root = if native { Some(sb.skills_root()) } else { None };
    let command = sk.source == SkillSource::Command;
    if !command {
        let _ = reg.materialize(name, &sb.workdir, root.as_deref());
    }
    let res = if command { vec![] } else { resource_list(&sk.path, 40) };
    let mut attrs = format!(" name=\"{name}\"{}", if needed_by.is_empty() { String::new() } else { format!(" needed_by=\"{needed_by}\"") });
    let skill_dir = sk.dir_name();
    let mut tail = if command { String::new() } else {
        format!("\nSkill folder: /work/.skills/{skill_dir}/ (relative paths in these instructions, such as scripts/..., are inside it){}",
                if res.is_empty() { String::new() } else {
                    format!("\nResources (run scripts with bash; read the other files when needed): {}", res.join(", ")) })
    };
    if sk.path.join("LICENSE.txt").exists() && !command {
        tail += "\nTool names in this skill are Claude's; here use: the view tool or Read tool -> read (images and PDF pages too) \
                 or view_pages; Bash -> bash; subagents -> run_subagent; present_files -> name the deliverables in the final \
                 answer's \"Files:\" line.";
    }
    let mut body = render_body(ctx, sk, args, &sb, true).await?;
    if sk.from_folder() {
        // P3: a skill from the chosen folder is project content: cleaned like the folder's other files
        attrs += " source=\"folder\"";
        body = crate::gates::clean_untrusted(&body, &format!("project skill {name}"), ctx.settings.gates.injection_scan_enabled);
    }
    let text = format!("<skill_content{attrs}>\n{}\n{tail}\n</skill_content>", crate::pystr::strip(&body));
    Ok(if native { native_paths(&sb, &text) } else { text })
}

/// Mark the skill (and its dependencies) loaded, copy its files and return the text; "" when unknown or loaded.
pub async fn load_into(ctx: &ToolContext, name: &str) -> String {
    load_into_args(ctx, name, None).await
}

/// load_into for a skill the user ran with `/name args` (`args` = the text after the name, skills.md:503-536).
pub async fn load_into_args(ctx: &ToolContext, name: &str, args: Option<&str>) -> String {
    let Some(reg) = ctx.skills.clone() else { return String::new() };
    let Some(sk) = reg.get(name) else { return String::new() };
    if sk.context == "fork" {
        return run_forked(ctx, sk, args).await;
    }
    {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !st.skills_loaded.insert(name.to_string()) {
            return String::new();
        }
    }
    let first = match one(ctx, name, "", args).await {
        Ok(t) => t,
        Err(e) => {
            // skills.md:797: the whole invocation is aborted; nothing of the skill reaches the model
            ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skills_loaded.remove(name);
            return format!("[error] skill {name} was not loaded: {e}");
        }
    };
    let mut parts = vec![first];
    let mut todo: Vec<String> = sk.depends.clone();
    while !todo.is_empty() {
        let dn = todo.remove(0);
        let Some(dep) = reg.get(&dn) else { continue };
        if !ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skills_loaded.insert(dn.clone()) {
            continue;
        }
        match one(ctx, &dn, name, None).await {
            Ok(t) => parts.push(t),
            Err(e) => parts.push(format!("[error] skill {dn} (needed by {name}) was not loaded: {e}")),
        }
        todo.extend(dep.depends.clone());
    }
    parts.join("\n\n")
}

/// P3 `context: fork` (skills.md:828-890): the rendered skill body is the task of a new subagent of the `agent` type
/// (default general); it does not see the conversation; its result comes back here.
async fn run_forked(ctx: &ToolContext, sk: &crate::skills::Skill, args: Option<&str>) -> String {
    let body = {
        let sb = ctx.sandbox.read().await;
        match render_body(ctx, sk, args, &sb, false).await {
            Ok(b) => b,
            Err(e) => return format!("[error] skill {} was not run: {e}", sk.name),
        }
    };
    let body = if sk.from_folder() {
        crate::gates::clean_untrusted(&body, &format!("project skill {}", sk.name), ctx.settings.gates.injection_scan_enabled)
    } else {
        body
    };
    let agent = if sk.agent.trim().is_empty() { "general" } else { sk.agent.trim() };
    let r = Box::pin(crate::subagents::run_fork(ctx, agent, crate::pystr::strip(&body), &sk.model, &sk.effort, &sk.name)).await;
    format!("<skill_result name=\"{}\" context=\"fork\" agent=\"{agent}\">\n{r}\n</skill_result>", sk.name)
}

/// The user's message names `/name` as a separate word (skills.md:602, 615-620): permission for the model to run a
/// `disable-model-invocation` skill in this turn.
pub fn user_named(text: &str, name: &str) -> bool {
    text.split_whitespace().any(|w| w == format!("/{name}"))
}

fn run_skill<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let name = arg_str(&a, "name").unwrap_or_default();
        let Some(reg) = &ctx.skills else { return Ok("[error] no skills registry".into()) };
        let Some(sk) = reg.get(&name) else {
            return Ok(format!("[error] unknown skill '{name}'. Available: {}", reg.names().join(", ")));
        };
        // skills.md:602: Claude cannot run a disable-model-invocation skill unless this message has /name
        let task = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).user_task.clone();
        if sk.disable_model_invocation && !user_named(&task, &name) {
            return Ok(format!("[error] skill '{name}' runs only when the user asks for it, so it was not loaded. If the user \
                               wants it, tell them to type /{name}."));
        }
        if sk.context != "fork" && ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skills_loaded.contains(&name) {
            return Ok(format!("[skill {name} is already loaded in this chat; its instructions are above and its scripts are in \
                               /work/.skills/{name}/]"));
        }
        Ok(load_into(ctx, &name).await)
    })
}


// ------------------------------------------------------------------ tool_search (deferred tools)
// 2026-11-18 owner ("claude mari defer pannu"): Claude Code's tool search (`defer_loading`, ToolSearch): tools that
// most chats never use are left out of the first request; their names and one line each are listed here, and the
// model loads the ones it needs. Measured on qwen4-max-preview: first-token time grows with the prompt (4K: ~3 s,
// 17K: 6-10 s); these definitions are ~2.2K tokens of every call.
// 2026-11-20 (chat t_af8b2fe2e4, "JEE advanced p1 and p2 answers": two independent papers, 20 min, no subagent and no
// tool_search call; the one-liner "research, a long check" never matched): run_subagent stays loaded. Anthropic tool
// search doc, "Keep your 3-5 most frequently used tools non-deferred"; Claude Code keeps its Agent tool loaded.
pub const DEFERRED: [(&str, &str); 6] = [
    ("check_page", "open an HTML page you made in a real browser: console errors, failed requests, screenshots, clicks"),
    ("wide_research", "research many items in parallel with helper agents, one result row each"),
    ("transcribe_pages", "transcribe scanned PDF pages (tables, statements) page by page with the vision model"),
    ("make_picture", "draw an interactive step-by-step picture, only when the user asks for a picture or says the explanation was not clear"),
    ("render_animation", "render a short Manim explainer video"),
    ("confirm_action", "ask the user to approve one risky action before you take it"),
];

/// The deferred tools of this configuration: Claude Code's rarely used built-in tools with fixes.claude_tools_only
/// (the Arcnave-only ones are not offered at all then), DEFERRED otherwise.
pub fn deferred_for(s: &crate::config::Settings) -> &'static [(&'static str, &'static str)] {
    if s.fixes.claude_tools_only {
        if s.fixes.picture_job && s.fixes.prompt_visual_explain {
            &super::claude::CLAUDE_DEFERRED_WITH_PICTURE
        } else {
            &super::claude::CLAUDE_DEFERRED
        }
    } else {
        &DEFERRED
    }
}

/// The deferred tools a query names: "select:a,b" picks by name; other words match names and descriptions.
pub fn match_deferred(query: &str) -> Vec<&'static str> {
    match_deferred_in(&DEFERRED, query)
}

pub fn match_deferred_in(list: &'static [(&'static str, &'static str)], query: &str) -> Vec<&'static str> {
    let q = query.trim().to_lowercase();
    if let Some(sel) = q.strip_prefix("select:") {
        let want: Vec<&str> = sel.split(',').map(|x| x.trim()).collect();
        return list.iter().filter(|(n, _)| want.contains(&n.to_lowercase().as_str())).map(|(n, _)| *n).collect();
    }
    let words: Vec<&str> = q.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.len() > 2).collect();
    list.iter().filter(|(n, d)| words.iter().any(|w| n.to_lowercase().contains(w) || d.contains(w))).map(|(n, _)| *n).collect()
}

fn tool_search_schema(s: &crate::config::Settings, _: Option<&SkillRegistry>) -> Option<(Option<String>, Option<Value>)> {
    if !s.fixes.claude_tools_only {
        return None;
    }
    Some((Some(tool_search_desc_of(deferred_for(s))), None))
}

fn tool_search_desc() -> String {
    tool_search_desc_of(&DEFERRED)
}

fn tool_search_desc_of(deferred: &[(&str, &str)]) -> String {
    let list: Vec<String> = deferred.iter().map(|(n, d)| format!("- {n}: {d}")).collect();
    format!("Load tools that are not in your tool list yet. These tools exist, but their full definitions are left out \
             until you need one:\n{}\nCall this with query \"select:name1,name2\" (or a few words saying what you need) \
             before you use one of them; from your next step it is in your tool list.", list.join("\n"))
}

fn run_tool_search<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let q = a.get("query").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let list = deferred_for(&ctx.settings);
        let found = match_deferred_in(list, &q);
        // W005-29: a tool asked for by name that is already in the tool list (an MCP tool: every one loads upfront)
        // is said to be there instead of "no match"
        let asked: Vec<String> = match q.trim().strip_prefix("select:") {
            Some(sel) => sel.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            None if !q.trim().is_empty() && !q.trim().contains(char::is_whitespace) => vec![q.trim().to_string()],
            None => vec![],
        };
        // M3: an app-only MCP tool is not in the model's list
        let mcp_names: Vec<String> = ctx.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().filter(|t| t.model_visible()).map(|t| t.name.clone()).collect();
        let new = found;
        let mut already: Vec<String> = vec![];
        for a in &asked {
            let short = format!("__{}", a.to_lowercase());
            if let Some(m) = mcp_names.iter().find(|m| m.eq_ignore_ascii_case(a) || m.to_lowercase().ends_with(&short)) {
                if !already.contains(m) {
                    already.push(m.clone());
                }
            }
        }
        let have = if already.is_empty() { String::new() } else {
            format!("{} {} already in your tool list; call {} directly.", already.join(", "),
                    if already.len() == 1 { "is" } else { "are" }, if already.len() == 1 { "it" } else { "them" })
        };
        if new.is_empty() {
            if !have.is_empty() {
                return Ok(format!("[{have}]"));
            }
            let names: Vec<&str> = list.iter().map(|(n, _)| *n).collect();
            return Ok(format!("[no deferred tool matches \"{q}\". Deferred tools: {}]", names.join(", ")));
        }
        let msg = format!("Loaded: {}. They are in your tool list from your next step; call them directly.", new.join(", "));
        Ok(if have.is_empty() { msg } else { format!("{msg} {have}") })
    })
}

fn defer_on(s: &crate::config::Settings) -> bool { s.fixes.defer_tools }

pub fn tools() -> Vec<Tool> {
    vec![
        Tool { name: "tool_search", description: tool_search_desc(), parameters: json!({"type": "object", "properties": {
                   "query": {"type": "string", "description": "\"select:name1,name2\" or a few words"}}, "required": ["query"]}),
               run: run_tool_search, read_only: true, schema_fn: Some(tool_search_schema), available: Some(defer_on) },
        Tool { name: "load_skill", description: SKILL_DESC.into(), parameters: json!({"type": "object", "properties": {
                   "name": {"type": "string", "description": "skill name from the list"}}, "required": ["name"]}),
               run: run_skill, read_only: false, schema_fn: Some(skill_schema), available: None },
        Tool { name: "ask_user", description: ASK_DESC.into(), parameters: json!({"type": "object", "properties": {
                   "question": {"type": "string", "description": "one question"},
                   "options": {"type": "array", "items": {"type": "string"}, "description": "optional choices (2-4)"},
                   "multi_select": {"type": "boolean", "description": "the user may pick several options", "default": false},
                   "header": {"type": "string", "description": "very short label for the question (max 12 characters)"},
                   "questions": {"type": "array", "maxItems": MAX_QUESTIONS, "description": "1-4 related questions, asked one after another",
                                 "items": {"type": "object", "properties": {"question": {"type": "string"}, "header": {"type": "string"},
                                           "options": {"type": "array", "items": {"type": "string"}}, "multi_select": {"type": "boolean"}},
                                           "required": ["question"]}}},
                   "required": []}),
               run: run_ask, read_only: false, schema_fn: None, available: None },
        Tool { name: "confirm_action", description: CONFIRM_DESC.into(), parameters: json!({"type": "object", "properties": {
                   "action": {"type": "string", "description": "one-line description of what will happen"},
                   "details": {"type": "string", "description": "exact command/targets", "default": ""}}, "required": ["action"]}),
               run: run_confirm, read_only: false, schema_fn: None, available: None },
        Tool { name: "todo_write", description: TODO_DESC.into(), parameters: json!({"type": "object", "properties": {"todos": {
                   "type": "array", "description": "the complete task list", "items": {"type": "object", "properties": {
                       "content": {"type": "string", "description": "the task, a short phrase"},
                       "status": {"type": "string", "enum": STATUSES}}, "required": ["content", "status"]}}}, "required": ["todos"]}),
               run: run_todo, read_only: true, schema_fn: None, available: None },
    ]
}
