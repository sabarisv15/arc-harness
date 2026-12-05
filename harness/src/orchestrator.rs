//! Port of harness/orchestrator.py: the deterministic loop. Per step: hooks.before_step -> build messages -> model
//! (streamed) -> parse action -> policy (approval gate, hooks.before_tool) -> tool -> hooks.after_tool ->
//! context.enforce -> repeat, until a final answer, finalize or stop.
//!
//! Differences from Python by design: messages queued during a run live in a shared [`RunControl`] (the API holds it
//! while a run holds the orchestrator); a chat and its subagents share one atomic token counter; a stopped run is a
//! dropped future, after which the caller calls [`Orchestrator::on_cancelled`].

pub mod text;
mod compact;

use crate::approvals::{ApprovalGate, Mode};
use crate::permrules::{self, Hit, Kind, PathCtx};
use crate::config::{EffortProfile, Settings};
use crate::context::{msg_tokens, repair_open_tool_calls, stub_images, CompactionThrashing, Context, Image, PageImage};
use crate::data;
use crate::events::bus;
use crate::fixes::{scan_check, CompletionGate, EpisodeLog, NoteArbiter};
use crate::hooks::{stop_block_cap, CommandHooks, HookState, Hooks, Intervention};
use crate::llm::{estimate_tokens, py_dumps, LlmClient, LlmResult, RequestOpts, StreamEvent, ToolCall, STREAM_CUT};
use crate::pystr::strip;
use crate::pytext::{py, pyfmt};
use crate::readonly::{command_keys, names_work, net_command, read_only_command};
use crate::sandbox::{make_sandbox, Sandbox, SandboxUnavailable};
use crate::skills::SkillRegistry;
use crate::tools::{default_registry, docs, existing_path, in_call_scope_for, invalid_json_args, invalid_json_result, misc,
                   BudgetShare, ToolContext, ToolRegistry};
use crate::trajectory::{now_s, Trajectory};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use text::*;

pub const DENIALS_ROW: i64 = 3;
pub const DENIALS_TOTAL: i64 = 20;
pub const SKILL_REINJECT_CHARS: usize = 20_000;
pub const SKILL_REINJECT_TOTAL: usize = 100_000;
pub const STOP_HOOK_MAX_BLOCKS: i64 = 8;
pub const FILE_TOOLS: [&str; 3] = ["read", "write", "edit"];
pub const EMPTY_NUDGE_MAX: i64 = 3;
pub const ANNOUNCE_RETRY_MAX: i64 = 2;
pub const TOOL_LEAK_RETRY_MAX: i64 = 2;
pub const OPEN_TODO_MAX: i64 = 2;

/// Universal adaptive-effort classifier: returns `true` when the next reasoning step follows a
/// mutating/execution/verification tool or any tool error/failure (so code edits, debugging, and
/// contract checks keep full configured thinking budget), and `false` after clean read-only exploration.
pub fn step_needs_full_effort(tool_name: &str, obs: &str) -> bool {
    if matches!(
        tool_name,
        "write" | "edit" | "bash" | "check_page" | "apply_patch" | "notebook_edit" | "subagent" | "Agent"
    ) {
        return true;
    }
    let lower = obs.to_ascii_lowercase();
    obs.contains("[exit ")
        || obs.contains("[syntax check")
        || obs.contains("[tool error")
        || obs.contains("[denied")
        || obs.contains("[harness]")
        || lower.contains("traceback (most recent call last)")
        || lower.contains("error:")
}
pub const DEFAULT_DECODE_TOK_S: f64 = 40.0;
/// notes sent with one request only (they restate counters that reset each message, or end the run)
pub const TRANSIENT_NOTES: [&str; 7] = ["budget_note", "budget_warn", "budget_stop", "time_note", "time_90", "verify_cap", "loop_stop"];
const SKIP_DIRS: [&str; 9] = ["node_modules", "__pycache__", ".git", ".venv", "venv", ".cache", "site-packages", "dist", "build"];

/// A harness note for the next request: stored in the history, or sent with that request only (transient).
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub text: String,
    pub transient: bool,
}

fn note(name: &str, text: &str) -> Note {
    Note { text: text.into(), transient: TRANSIENT_NOTES.contains(&name) }
}

const TODO_STALE_CALLS: i64 = 6;
const TODO_REMINDER: &str = "[Harness note] Your task list has not been updated for several steps and still shows open items. \
If an item is done or the work has moved on, update the list with todo_write now (the user follows it); if it is still \
accurate, carry on. Do not mention this note to the user.";

/// 2026-11-18 owner ("to do task en load aagala"): DeepSeek V4.1 Flash ran 33 tools on a multi-step PDF task without
/// ever calling todo_write. Wait until a task has actually grown into genuine multi-step work before nudging, and skip
/// the nudge when task-list tools are still deferred so we never trigger a mid-task `tool_search` KV-cache bust.
const TODO_EMPTY_CALLS: i64 = 8;
const TODO_EMPTY: &str = "[Harness note] Your task list is empty. If this work has several steps, create the list with todo_write now and keep it updated as you go (the user follows it in the app); for a short task, carry on. Do not mention this note to the user.";
const TODO_EMPTY_TASKS: &str = "[Harness note] Your task list is empty. If this work has several steps, create the list with TaskCreate now and keep it updated with TaskUpdate (the user follows it in the app); for a short task, carry on. Do not mention this note to the user.";

/// P1 system-reminders (W045-13 "After several consecutive tool steps with nothing readable for the user, inject a
/// turn-scoped reminder to write a progress update"; BUILD-36-32 "after about five silent tool steps ask for a short
/// progress line"). Kept in the history where it is sent (GH1-20-364).
const SILENT_STEPS: i64 = 5;
const PROGRESS_NOTE: &str = "[Harness note] Several tool steps have passed with nothing written to the user. In your next reply, before the tool call, write one or two sentences on what you have found or done so far. Do not mention this note to the user.";

const STOPPED_TURN: &str = "[stopped before completing]";
const CRITICAL_RM_HINT: &str = " This was a removal of a critical path. If a variable names the folder, guard it as \"${DIR:?}\"/* or write the literal path; if the path came from a command such as $(pwd), run that command first and remove the literal paths it printed.";
const FILE_CHANGED_NOTE: &str = "[Harness note] These files you read earlier in this chat have changed on disk since that read (by a command, another program or the user); what you read before is out of date. Read them again before you rely on or edit them. Do not mention this note to the user. Files: ";

fn stored(text: impl Into<String>) -> Note {
    Note { text: text.into(), transient: false }
}

/// What the PreToolUse hooks decided for one call.
#[derive(Debug, Default)]
struct PreHook {
    /// the tool result when a hook blocked the call
    blocked: Option<String>,
    /// permissionDecision "allow" (hooks.md:2091): the call skips the approval prompt (deny / ask rules still apply)
    allow: bool,
    /// updatedInput (hooks.md:2093)
    input: Option<Map<String, Value>>,
    /// W007-28: who refused the call when `blocked` ("hook", "user" or "mode")
    by: &'static str,
    /// CC2-19-5: the user's note on a Yes to a hook's "ask"
    note: Option<String>,
}

/// The answer to an approval prompt (or a PermissionRequest hook's decision instead of it).
struct Asked {
    ok: bool,
    /// a PermissionRequest hook's updatedInput
    input: Option<Map<String, Value>>,
    /// a PermissionRequest hook's deny message (hooks.md:2290)
    message: Option<String>,
    /// CC2-19-5, SDK-12-19: the user's note on Yes or No
    comment: Option<String>,
    /// a person answered the prompt (W010-9); false for hooks, dontAsk and the timeout
    by_user: bool,
    /// auto mode's review blocked the call: its reason (permission-modes.md:598)
    auto_block: Option<String>,
}

impl Asked {
    fn hook(ok: bool, input: Option<Map<String, Value>>, message: Option<String>) -> Self {
        Asked { ok, input, message, comment: None, by_user: false, auto_block: None }
    }
    /// W007-28: who refused the call
    fn by(&self) -> &'static str {
        if self.auto_block.is_some() { "auto" } else if self.message.is_some() { "hook" } else if self.by_user { "user" } else { "mode" }
    }
}

/// Source: hooks.md:2246, 2650 - the permission_prompt notification fires when the prompt has waited about six seconds
const NOTIFY_AFTER_S: u64 = 6;

fn denied_text(hook_message: Option<&str>, comment: Option<&str>) -> String {
    match (hook_message, comment) {
        (Some(m), _) => format!("[denied by a PermissionRequest hook] {m}. Do not try another way to do it; choose an alternative or finish."),
        // CC2-19-5, SDK-12-19: on No the user's note is the denial reason; Claude reads it and may adjust its approach
        (None, Some(c)) => format!("[denied by user] reason: {c}"),
        (None, None) => "[denied by user] do not perform this action; choose an alternative or finish".into(),
    }
}

/// W010-9, CC2-19-5: what the user sees when a bare No in the main chat ends the turn.
const BARE_NO_STOP: &str = "You declined that action, so I stopped here. Tell me how you want to go on.";

/// Claude Code's name of a permission mode for hook input (hooks.md:163).
pub fn mode_name(mode: Mode, plan: bool) -> &'static str {
    if plan {
        return "plan";
    }
    match mode {
        Mode::Default => "default",
        Mode::AcceptEdits => "acceptEdits",
        Mode::Plan => "plan",
        Mode::DontAsk => "dontAsk",
        Mode::BypassPermissions => "bypassPermissions",
        Mode::Auto => "auto",
    }
}

/// What the /goal check at the end of a turn decided: go on with this note, or end the turn (with a line to add
/// to the answer, possibly empty).
enum GoalStep {
    Continue(String),
    End(String),
}

#[derive(Debug, Clone, Default)]
pub struct RunResult {
    pub session_id: String,
    pub final_text: String,
    pub steps: i64,
    pub tool_calls: i64,
    pub receipt: String,
    pub stopped_by: String,
    pub files: Vec<String>,
    pub interventions: Vec<String>,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub reasoning_tokens: i64,
    pub wall_s: f64,
    pub cached_tokens: i64,
}

/// The saved chat of a session cannot be read: the session is not run and the file is left as it is (CC1-21-38).
#[derive(Debug, Clone)]
pub struct SessionStateError(pub String);

/// What the API can do to a running chat: queue a message (the loop takes it at the next step boundary) or ask for
/// the queued messages now ("Send now": the model call in progress is cut and called again with them).
#[derive(Default)]
pub struct RunControl {
    inbox: Mutex<Vec<String>>,
    send_now: AtomicBool,
    traj: Mutex<Option<Trajectory>>,
    session_id: String,
}

impl RunControl {
    /// Returns how many messages are waiting.
    pub fn queue_message(&self, text: &str) -> usize {
        let n = {
            let mut q = self.inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            q.push(text.into());
            q.len()
        };
        if let Some(t) = self.traj.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
            t.record("queued_message", json!({"text": head(text, 2000), "waiting": n}));
        }
        bus().emit(&self.session_id, "message_queued", data!("text" => head(text, 500), "waiting" => n));
        n
    }
    pub fn has_queued(&self) -> bool {
        !self.inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_empty()
    }
    pub fn pop_queued(&self) -> Option<String> {
        let mut q = self.inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (!q.is_empty()).then(|| q.remove(0))
    }
    pub fn send_now(&self) -> bool {
        let n = self.inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner).len();
        if n == 0 {
            return false;
        }
        self.send_now.store(true, Ordering::SeqCst);
        if let Some(t) = self.traj.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
            t.record("send_now_requested", json!({"waiting": n}));
        }
        true
    }
    fn wants_now(&self) -> bool {
        self.send_now.load(Ordering::SeqCst) && self.has_queued()
    }
    fn take_all(&self) -> Vec<String> {
        std::mem::take(&mut *self.inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }
}

fn head(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn s_arg(a: &Map<String, Value>, k: &str) -> String {
    match a.get(k) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) if crate::llm::is_falsy(Some(v)) => String::new(),
        Some(v) => py_dumps(v),
    }
}

/// Fix SA-R1 (security audit 2026-11-25): read_only_command checks the words as written, so `cat l/key` with `l` a
/// link (made in the WSL sandbox) to a folder outside ran on the host with no card. Claude Code permissions, symlinks:
/// "the permission check covers two paths: the one Claude requested and the file it resolves to". Every argument
/// that names an existing file must also resolve inside the chat's folder, its scratch folder or the skills copy.
fn ro_paths_resolve_inside(sb: &crate::sandbox::Sandbox, cmd: &str) -> bool {
    use crate::sandbox::{from_bash, is_within, resolve};
    let mut roots = vec![resolve(Path::new(&sb.workdir)), resolve(&sb.skills_root())];
    if let Some(sc) = &sb.scratch {
        roots.push(resolve(sc));
    }
    for words in crate::shell::segments(cmd).unwrap_or_default() {
        for w in words.iter().skip(1).filter(|w| !w.starts_with('-') && !w.is_empty()) {
            let h = PathBuf::from(from_bash(w));
            let cand = if h.is_absolute() { h } else { Path::new(&sb.workdir).join(w) };
            if std::fs::symlink_metadata(&cand).is_ok() && !roots.iter().any(|r| is_within(&resolve(&cand), r)) {
                return false;
            }
        }
    }
    true
}

fn cmd_of(a: &Map<String, Value>) -> String {
    let c = s_arg(a, "cmd");
    if c.is_empty() { s_arg(a, "command") } else { c }
}

/// Everything Python's Orchestrator(...) took as keywords.
pub struct OrchOpts {
    pub settings: Arc<Settings>,
    pub workdir: String,
    pub effort: String,
    pub llm: Option<LlmClient>,
    pub tools: Option<Arc<ToolRegistry>>,
    pub tool_allowlist: Option<Vec<String>>,
    pub skills: Option<Arc<SkillRegistry>>,
    pub system_prompt: Option<String>,
    pub memory_text: String,
    pub instructions_text: String,
    pub session_id: Option<String>,
    pub user: String,
    pub approvals: Option<Arc<ApprovalGate>>,
    /// only a subagent gets its parent's sandbox
    pub sandbox: Option<Arc<tokio::sync::RwLock<Sandbox>>>,
    pub stream_content: bool,
    pub deadline_s: Option<f64>,
    /// a subagent's parent budget (shared token counter)
    pub budget: Option<BudgetShare>,
    /// B2: the subagent's turn cap, 0 = none (Claude Code subagent `maxTurns`)
    pub max_turns: i64,
    /// R12: a sandbox that fails its self-test does not stop the chat; it starts without code tools (sandbox_down)
    pub sandbox_down_ok: bool,
}

impl OrchOpts {
    pub fn new(settings: Arc<Settings>, workdir: &str) -> Self {
        Self { settings, workdir: workdir.into(), effort: "standard".into(), llm: None, tools: None, tool_allowlist: None,
               skills: None, system_prompt: None, memory_text: String::new(), instructions_text: String::new(),
               session_id: None, user: "local".into(), approvals: None, sandbox: None, stream_content: true,
               deadline_s: None, budget: None, max_turns: 0, sandbox_down_ok: false }
    }
}

/// Per-message switches the client sends with each message (api.rs chat_completions), applied to the next run.
/// Absent body fields leave everything as before (all false / empty).
#[derive(Debug, Clone, Default)]
pub struct ChatSwitches {
    /// R1 body `thinking: false`: no extended thinking for this message (ha-8664678.txt:23-34)
    pub thinking_off: bool,
    /// tools not offered for this message (R2 past_chats/incognito, R5 file_tools, R12 sandbox down, R13/R14)
    pub hidden: BTreeSet<String>,
    /// R7 body `mcp_off`: MCP servers whose tools are hidden in this chat (ha-11176164.txt:64-68)
    pub mcp_off: BTreeSet<String>,
    /// R7 per-tool MCP choices as permission rules: ("allow" | "ask", tool name); "never" is in `hidden`
    /// (ha-11176164.txt:56-60 "Always allow / Needs approval / Never")
    pub tool_rules: Vec<(String, String)>,
}

impl ChatSwitches {
    /// A tool these switches take out of the model's list (and so out of offered_names, which gates execution).
    /// R5 (Claude "Create and edit files" off, ha-12111783.txt:21) and R12 (sandbox down): the tools that write files or
    /// run code. With `keep_files` (R12) the harness's own path-checked file tools stay: only code runs in the sandbox.
    pub fn code_tools(keep_files: bool) -> Vec<&'static str> {
        let mut v = vec!["bash", "PowerShell", "Monitor", "TaskStop", "EnterWorktree", "ExitWorktree", "render_animation",
                         "check_page", "make_picture"];
        if !keep_files {
            v.extend(["write", "edit", "NotebookEdit"]);
        }
        v
    }

    pub fn hides(&self, name: &str) -> bool {
        if self.hidden.contains(name) {
            return true;
        }
        // MCP tools are named mcp__<server>__<tool> (mcp.md:825-831)
        name.strip_prefix("mcp__").and_then(|r| r.split_once("__")).is_some_and(|(srv, _)| self.mcp_off.contains(srv))
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Usage {
    prompt: i64,
    completion: i64,
    reasoning: i64,
    cached: i64,
}

enum RunErr {
    Thrash(CompactionThrashing),
    Other(String),
}

pub struct Orchestrator {
    pub settings: Arc<Settings>,
    pub session_id: String,
    pub effort_name: String,
    pub effort: EffortProfile,
    pub llm: LlmClient,
    pub workdir: String,
    pub tools: Arc<ToolRegistry>,
    pub tool_allow: Option<Vec<String>>,
    /// the todo_write call a stale-list reminder was last sent for (fixes.todo_reminder), so it is sent once
    todo_reminded_at: i64,
    /// consecutive tool steps whose reply had no text for the user (W045-13)
    silent_steps: i64,
    /// files already reported as changed since their read, with the content hash reported (None = removed)
    changed_noted: BTreeMap<String, Option<String>>,
    /// progress reminders sent for this message (BUILD-36-32: at most 3)
    progress_reminded: u32,
    /// jobs whose end was already reported (job_end_notice / Monitor), and Monitor watches that printed something
    jobs_noted: BTreeSet<String>,
    monitor_output: BTreeSet<String>,
    /// P1 model fallback chain: the row in use instead of the primary (row id, client, kept for the session)
    fallback: Option<(String, LlmClient, bool)>,
    /// fallback rows already tried for this message
    fallback_tried: BTreeSet<String>,
    pub skills: Arc<SkillRegistry>,
    pub approvals: Arc<ApprovalGate>,
    pub stream_content: bool,
    pub ctx: Context,
    pub traj: Trajectory,
    pub hooks: Hooks,
    pub tctx: Arc<ToolContext>,
    pub control: Arc<RunControl>,
    pub had_answer: bool,
    pub invoked_skills: Vec<String>,
    /// weighted tokens of this message, shared with the subagents it starts (and with the parent, in a subagent)
    pub spent: BudgetShare,
    is_sub: bool,
    /// B2: see OrchOpts::max_turns
    max_turns: i64,
    denials_row: i64,
    denials_total: i64,
    /// auto mode (automode.rs): blocks by the review in a row and in this session, and whether auto mode is paused
    /// after BLOCKS_ROW / BLOCKS_TOTAL so the user is asked again (permission-modes.md:562, 568)
    auto_row: i64,
    auto_total: i64,
    auto_paused: bool,
    denied_what: Vec<String>,
    pub log: EpisodeLog,
    gate: Option<CompletionGate>,
    arb: NoteArbiter,
    /// Claude Code hooks (hooks.rs CommandHooks), shared with the API (UserPromptSubmit, model switch, SessionEnd)
    pub cmd_hooks: Arc<CommandHooks>,
    /// a hook returned `continue: false` (hooks.md:1129): the run ends with this stopReason
    hook_stop: Option<String>,
    /// hook context for the next run's first request (SessionStart, SubagentStart, PostModelSwitch: hooks.md:1158-1164)
    pub hook_carry: Vec<String>,
    stop_blocks: i64,
    tool_calls_n: i64,
    state_failed: bool,
    recent_files: Vec<String>,
    probed: bool,
    len_rounds: i64,
    guard_fired: bool,
    /// A1: budget tokens this orchestrator's own model calls added (a subagent's spend, for the parent's estimate)
    pub own_spent: i64,
    /// A10: the next step may use up to twice the effort's max_tokens (a length cut dropped a tool call or output)
    len_boost: bool,
    /// True once a step hits a server stream cut or proactive reasoning cap, keeping follow-up turns on low effort.
    stream_cut_downgrade: bool,
    /// fixes.office_proportion_note was given in this chat
    office_note_given: bool,
    /// Adaptive effort signal: true on step 1 or after any mutating/execution/verification/error step so complex
    /// coding, debugging, and verification turns retain full configured effort while routine read-only turns stay fast.
    last_step_needs_full_effort: bool,
    reasoning_cap_hits: u32,
    runaway_thinking_latched: bool,
    /// True if the active provider rejected multimodal `role: "tool"` messages with HTTP 400, falling back to `role: "user"`.
    tool_images_fallback_user: bool,
    /// max_tokens of the last step call
    last_max_tokens: i64,
    /// A11: true only when the context window (output_budget) clamped max_tokens below the requested cap,
    /// separating true context-window pressure from caller/time max_tokens caps (Claude Stop Reasons & Compaction docs)
    window_clamped: bool,
    task_text: String,
    pending_task: Option<String>,
    scan_checked: bool,
    usage: Usage,
    usage0: Usage,
    decode: (i64, f64),
    run_t0: f64,
    changed_cache: Option<(f64, BTreeSet<String>)>,
    /// /goal: the chat's active completion condition (Claude Code's session-scoped prompt-based Stop hook); None = no
    /// check at the end of a turn
    pub goal: Option<crate::goal::Goal>,
    /// how the chat's previous goal ended ("met", "impossible", "cleared")
    pub goal_last: Option<(String, crate::goal::Goal)>,
    /// P3: a subagent definition's permissionMode, narrower than the shared gate's mode (subagents::narrowed_mode)
    pub mode_cap: Option<Mode>,
    /// P3: the chosen folder's CLAUDE.md / AGENTS.md / rules (project_memory.rs); None with `project_memory: false`
    pub project_mem: Option<crate::project_memory::ProjectMemory>,
    /// the client's per-message switches (thinking off, hidden tools, MCP servers off)
    pub switches: ChatSwitches,
    /// R12: why the sandbox failed its self-test (the chat then runs without code tools); None = it works
    pub sandbox_down: Option<String>,
    /// STAB-10: deferred tools loaded via `tool_search` or direct call, persisted across auto-compaction and restarts.
    loaded_deferred_cache: BTreeSet<String>,
    /// STAB-13: effort profile name to restore after an `ultrathink` turn finishes, cancels, or crashes.
    ultra_from: Option<String>,
    /// Bounded snapshot of workspace paths at session start for zero-cost pre-final hygiene detection.
    initial_workspace_files: BTreeSet<String>,
}

impl Orchestrator {
    pub async fn new(o: OrchOpts) -> Result<Self, SandboxUnavailable> {
        let s = o.settings.clone();
        let session_id = o.session_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()[..12].to_string());
        let effort_name = if s.efforts.contains_key(&o.effort) { o.effort.clone() } else { "standard".into() };
        let effort = s.efforts.get(&effort_name).cloned().unwrap_or_else(|| s.efforts.values().next().cloned().unwrap());
        let llm = o.llm.clone().unwrap_or_else(|| LlmClient::new(s.clone()));
        let workdir = crate::sandbox::resolve(Path::new(&o.workdir)).display().to_string();
        let shared_sandbox = o.sandbox.is_some();
        let mut sandbox_down = None;
        let sandbox = match o.sandbox.clone() {
            Some(sb) => sb,
            None if o.sandbox_down_ok && s.sandbox.fail_closed => {
                let (sb, why) = crate::sandbox::make_sandbox_or_down(s.clone(), &workdir).await;
                sandbox_down = why;
                Arc::new(tokio::sync::RwLock::new(sb))
            }
            None => Arc::new(tokio::sync::RwLock::new(make_sandbox(s.clone(), &workdir).await?)),
        };
        let tools = o.tools.clone().unwrap_or_else(|| Arc::new(default_registry()));
        let skills = o.skills.clone().unwrap_or_else(|| Arc::new(SkillRegistry::new(Path::new(&s.paths.skills_dir))));
        // P3 skills.md:160-176: the chosen folder's .claude/skills and .claude/commands join the registry (once per chat;
        // a subagent gets its parent's merged registry)
        let skills = if skills.folder.as_deref() == Some(Path::new(&workdir)) { skills } else { Arc::new(skills.with_folder(Path::new(&workdir))) };
        let approvals = o.approvals.clone()
            .unwrap_or_else(|| Arc::new(ApprovalGate::new(crate::approvals::configured_mode(&s), None, s.gates.clone(), bus().clone())));
        let offered = |name: &str| tools.get(name).is_some_and(|t| t.is_available(&s))
            && o.tool_allowlist.as_ref().is_none_or(|a| a.iter().any(|x| x == name));

        // P3 skills.md:608: a disable-model-invocation skill is left out of the model's listing
        // CC2-01-176, CC2-24-204: the skills listing gets about 1% of the context window.
        // Only include the catalog when `load_skill` is actually offered in this session, and omit
        // tool-gated skills (`browser-use`, `computer-use`) when their backing tool is not offered.
        let skills_index = if offered("load_skill") {
            let budget = crate::prompts::skills_listing_budget(s.llm.max_model_len);
            let visible: Vec<&crate::skills::Skill> = skills.model_visible().into_iter().filter(|sk| match sk.name.as_str() {
                "browser-use" => offered("browser"),
                "computer-use" => offered("computer"),
                _ => true,
            }).collect();
            if s.fixes.system_rewrite {
                crate::prompts::skills_index_block_compact(&visible, budget)
            } else {
                crate::prompts::skills_index_block_within(&visible, budget)
            }
        } else {
            String::new()
        };
        // 2026-11-28 fixes.system_rewrite: the main chat's prompt rewritten in the GPT-6.2 Astra layout (prompts_rw.rs)
        let rewritten = o.system_prompt.is_none() && s.fixes.system_rewrite;
        let mut system = o.system_prompt.clone().unwrap_or_else(|| if rewritten { crate::prompts_rw::SYSTEM.to_string() }
            else { crate::pytext::py_fx("prompts.SYSTEM", s.fixes.budget_context_fixes).to_string() });
        if rewritten {
            system = crate::prompts_rw::with_model_line(system, &s);
        }
        // CC1-16-27, SDK-19-26, CC1-02-29: the output style's text goes with every main-chat request, not to subagents
        if o.budget.is_none() {
            if let Some(t) = output_style_text(&s) {
                system = format!("{system}\n\n# Output style\n{t}");
            }
        }
        let b = &s.budget;
        if b.max_tool_calls_per_step > 1 {
            let rule = if rewritten {
                if b.parallel_read_only {
                    "Each turn is either tool calls or the final answer. Batch independent calls (`read`, `grep`, `glob`, read-only `bash`, independent `edit` calls) in one turn — read-only tools execute in parallel; put dependent calls in later turns."
                } else {
                    "Each turn is either tool calls or the final answer. Batch independent calls in one turn; put dependent calls in later turns."
                }
            } else if b.parallel_read_only {
                py("prompts.PARALLEL_TOOLS_RULE")
            } else {
                py("prompts.MANY_TOOLS_RULE")
            };
            system = system.replace(py("prompts.ONE_TOOL_RULE"), rule);
        } else if rewritten {
            system = system.replace(py("prompts.ONE_TOOL_RULE"), "Each turn is either one tool call or the final answer.");
        }
        if offered("web_search") {
            system = system.replace(py("prompts.WEB_LINE"), py("prompts.WEB_SEARCH_LINE"));
        } else if offered("web_fetch") {
            system = system.replace(py("prompts.WEB_LINE"), py("prompts.WEB_TOOLS_LINE"));
        }
        {
            let mut sb = sandbox.write().await;
            // the bwrap backend's /tmp is this chat's folder, so it lasts across messages too (sandbox.rs private_tmp)
            if !shared_sandbox && sb.backend == "bwrap" && !session_id.is_empty() && session_id.len() <= 80
                && session_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                sb.private_tmp = scratch_home(&session_id).join("tmp");
                sb.spill_session = Some(session_id.clone()); // bash reads its saved outputs (sandbox.rs spill_session)
            }
            // ENG2-12-15, CC2-20-114: bypassPermissions needs an isolated shell; a warning once per chat otherwise
            if let Some(w) = approvals.note_isolation(&session_id, crate::approvals::bypass_safe(&sb.backend, sb.isolated, &sb.isolation)) {
                bus().emit(&session_id, "notice", data!("text" => w));
            }
            if s.fixes.container_env_line && sb.backend == "unsafe" {
                let real = std::fs::canonicalize(&workdir).map(|p| p.display().to_string()).unwrap_or(workdir.clone());
                let line = if std::path::Path::new("/work").exists() {
                    let r = if real != "/work" { format!("(its real path is {real})") } else { String::new() };
                    pyfmt(py("prompts.CONTAINER_WORKSPACE_LINE"), &[("real", r.into())])
                } else {
                    format!(
                        "- Your workspace directory is {real}. Every bash command starts in this directory — use relative paths (or {real}/...) in bash; /work does not exist in bash on this host. File tools accept relative paths, {real}/..., or /work/...."
                    )
                };
                system = system.replacen(py("prompts.WORKSPACE_LINE"), &line, 1);
                let net = if sb.network { py("prompts.CONTAINER_NET_LINE") } else { py("prompts.CONTAINER_NONET_LINE") };
                system = system.replacen(py("prompts.WEB_SEARCH_LINE"), net, 1).replacen(py("prompts.WEB_TOOLS_LINE"), net, 1)
                    .replacen(py("prompts.WEB_LINE"), net, 1);
            }
            if sb.backend == "native" {
                // Claude Code's scratchpad: a session folder in the system temp folder; a subagent uses its parent's
                let scratch = match (&sb.scratch, shared_sandbox) {
                    (Some(sc), true) => sc.clone(),
                    _ => {
                        let sc = scratch_home(&session_id).join("scratchpad");
                        let _ = std::fs::create_dir_all(&sc);
                        sb.scratch = Some(sc.clone());
                        sc
                    }
                };
                let env = native_env_line(s.fixes.budget_context_fixes && sb.isolated, &workdir, &sb.bash_path(None),
                    &scratch.display().to_string(), &sb.bash_path(Some(&scratch.display().to_string())));
                if system.contains(py("prompts.WORKSPACE_LINE")) {
                    system = system.replacen(py("prompts.WORKSPACE_LINE"), &env, 1);
                } else {
                    system += &format!("\n\n<environment>\n{env}\n</environment>");
                }
                system = system.replacen(py("prompts.SAFETY_WORK_LINE"), py("prompts.NATIVE_SAFETY_WORK_LINE"), 1);
                system = system.replacen(py("prompts.IDENTITY_LINUX"), py("prompts.IDENTITY_NATIVE"), 1);
                let pl = if sb.isolated { py("prompts.PYTHON_LINE_WSL") } else { py("prompts.PYTHON_LINE_NATIVE") };
                system = system.replacen(py("prompts.PYTHON_LINE"), pl, 1);
            }
        }
        if s.ingest.scan_route == "image" {
            let bl = py("prompts.BRACKETS_LINE");
            system = system.replacen(bl, &format!("{}\n{bl}", py("prompts.IMAGES_LINE")), 1);
        }
        let mut round_fixes = s.fixes.clone();
        if round_fixes.prompt_visual_explain && !offered("make_picture") {
            round_fixes.prompt_visual_explain = false;
        }
        system = crate::prompts::with_round_lines(&system, &round_fixes, effort.max_tokens);
        if !rewritten {
            system = crate::prompts_p0b::apply(&system); // 2026-11-27 P0-B wording (prompts_p0b.rs); in prompts_rw already
        }
        let mut env_tail = String::new();
        // Move the per-session <environment> block out of the static system prompt into env_tail for ALL sandbox
        // backends (native, container, unsafe) so the system prompt + tool schema prefix stays byte-identical across
        // sessions and workdirs for maximum KV-cache reuse.
        if let Some(a) = system.find("<environment>") {
            if let Some(bb) = system[a..].find("</environment>").map(|x| x + a + "</environment>".len()) {
                env_tail = system[a..bb].to_string();
                system = strip(&format!("{}\n\n{}", system[..a].trim_end(), system[bb..].trim_start())).to_string();
            }
        }
        // Inject pre-installed headless browser / Playwright runtime capabilities into per-session
        // env_tail (never the static system prompt) when check_page is not offered, so the model
        // uses the exact pre-installed runtime instead of running `pip install playwright` or
        // hanging on background `http.server`.
        if !offered("check_page") && (s.fixes.claude_tools_only || s.fixes.container_env_line) {
            if let Some(cap) = crate::sandbox::host_runtime_capabilities() {
                if let Some(pos) = env_tail.rfind("</environment>") {
                    env_tail.insert_str(pos, &format!("{cap}\n"));
                } else if !env_tail.is_empty() {
                    env_tail.push('\n');
                    env_tail.push_str(&cap);
                }
            }
        }
        if (s.offline_mode || !s.sandbox.network) && (s.fixes.claude_tools_only || s.fixes.container_env_line) {
            let offline_line = "- Network is disabled for this session: keep generated HTML/CSS/JS or app deliverables completely self-contained using local assets only (no remote https:// CDN URLs, external fonts/scripts, or external fetch/XHR calls).";
            if let Some(pos) = env_tail.rfind("</environment>") {
                env_tail.insert_str(pos, &format!("{offline_line}\n"));
            } else if !env_tail.is_empty() {
                env_tail.push('\n');
                env_tail.push_str(offline_line);
            }
        }
        let ctx = Context::new(s.clone(), &system, &skills_index, &o.memory_text, &env_tail, &o.instructions_text);
        let traj = Trajectory::new(&session_id, &o.user, None, &s).map_err(|e| SandboxUnavailable(format!("trajectory: {e}")))?;
        let mut hstate = HookState::new(&s, &effort_name, o.deadline_s);
        hstate.soft = s.fixes.soft_budget;
        let hooks = Hooks::new(s.clone(), hstate);
        let mut tc = ToolContext::with_sandbox(s.clone(), sandbox.clone(), &session_id);
        tc.workdir = workdir.clone();
        tc.skills = Some(skills.clone());
        tc.events = Some(bus().clone());
        tc.approvals = Some(approvals.clone());
        tc.llm = Some(llm.clone());
        // P5: the chat's MCP tools, for the subagents it starts (subagents::mcp_for_def)
        *tc.mcp_tools.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = tools.mcp_tools().to_vec();
        let spent = o.budget.clone().unwrap_or_else(|| Arc::new(AtomicI64::new(0)));
        {
            let mut st = tc.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.effort_name = effort_name.clone();
            st.budget = Some(spent.clone());
            // P1: permissions.default_mode "plan" starts the chat in plan mode (the EnterPlanMode / ExitPlanMode state;
            // permission-modes.md "Analyze before you edit with plan mode"); a subagent keeps its own tools' state
            if approvals.mode == Mode::Plan && o.budget.is_none() {
                st.plan_mode = true;
            }
        }
        let tctx = Arc::new(tc);
        let control = Arc::new(RunControl { session_id: session_id.clone(), traj: Mutex::new(Some(traj.clone())), ..Default::default() });
        let log = EpisodeLog::new(&session_id, None, &s.paths.data_dir, s.fixes.progress_draft);
        // CC2-08-91, W030-5: disable_all_hooks turns every hook off without removing it
        let hook_cfg = if s.disable_all_hooks { BTreeMap::new() } else { s.hooks.clone() };
        let cmd_hooks = CommandHooks::new(hook_cfg, &session_id, &workdir, &traj.path.display().to_string(), &s.paths.data_dir);
        *cmd_hooks.llm.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(llm.clone());
        // W005-35, CC2-24-208: command hooks do not get the sandbox.credentials deny variables
        *cmd_hooks.deny_env.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = crate::sandbox::credential_deny_env(&s);
        cmd_hooks.set_mode(mode_name(approvals.mode, approvals.mode == Mode::Plan));
        cmd_hooks.set_effort(&effort.reasoning_effort); // SDK-30-186: hook input carries the effort level
        let cmd_hooks = Arc::new(cmd_hooks);
        let mut ctx = ctx;
        ctx.cmd_hooks = Some(cmd_hooks.clone());
        if o.budget.is_none() {
            ctx.events_session = Some(session_id.clone());
        }
        // P3 memory.md:57-64: the folder's instruction files, as a system block after the user's instructions
        let mut project_mem = s.project_memory.then(|| crate::project_memory::ProjectMemory::new(Path::new(&workdir), &s.instruction_files,
                                                                                           s.gates.injection_scan_enabled));
        if let Some(pm) = project_mem.as_mut() {
            ctx.project = pm.startup_text();
        }
        let backend = sandbox.read().await.backend.clone();
        let me = Self {
            settings: s.clone(), session_id: session_id.clone(), effort_name: effort_name.clone(), effort, llm, workdir: workdir.clone(),
            todo_reminded_at: -1, silent_steps: 0, changed_noted: BTreeMap::new(), fallback: None, fallback_tried: BTreeSet::new(), jobs_noted: BTreeSet::new(), progress_reminded: 0, monitor_output: BTreeSet::new(), tools, tool_allow: o.tool_allowlist.clone(), skills, approvals, stream_content: o.stream_content, ctx, traj, hooks, tctx,
            control, had_answer: false, invoked_skills: vec![], spent, is_sub: o.budget.is_some(), max_turns: o.max_turns, denials_row: 0, denials_total: 0, auto_row: 0, auto_total: 0, auto_paused: false,
            denied_what: vec![], log, gate: None, arb: NoteArbiter::new(), cmd_hooks, hook_stop: None, hook_carry: vec![], stop_blocks: 0, tool_calls_n: 0,
            state_failed: false, recent_files: vec![], probed: false, len_rounds: 0, guard_fired: false, own_spent: 0, len_boost: false, stream_cut_downgrade: false, office_note_given: false, last_step_needs_full_effort: true, reasoning_cap_hits: 0, runaway_thinking_latched: false, tool_images_fallback_user: false, last_max_tokens: 0, window_clamped: false, task_text: String::new(),
            pending_task: None, scan_checked: false, usage: Usage::default(), usage0: Usage::default(), decode: (0, 0.0),
            run_t0: now_s(), changed_cache: None, goal: None, goal_last: None, mode_cap: None, project_mem,
            switches: ChatSwitches::default(), sandbox_down,
            loaded_deferred_cache: BTreeSet::new(), ultra_from: None,
            initial_workspace_files: if o.budget.is_none() { snapshot_workspace_files(Path::new(&workdir)) } else { BTreeSet::new() },
        };
        me.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline = me.wall_deadline();
        bus().emit(&session_id, "session_start", data!("effort" => effort_name, "workdir" => workdir, "sandbox" => backend));
        Ok(me)
    }

    fn allow_refs(&self) -> Option<Vec<&str>> {
        self.tool_allow.as_ref().map(|a| a.iter().map(String::as_str).collect())
    }

    /// Every tool this agent is offered, deferred ones included (a deferred tool is a known name the model may load).
    fn offered_names(&self) -> std::collections::HashSet<String> {
        self.base_schemas().iter().filter_map(|s| s["function"]["name"].as_str().map(String::from)).collect()
    }

    /// The registry's schemas for this agent's allowlist, minus what the per-message switches hide.
    fn base_schemas(&self) -> Vec<Value> {
        let allow = self.allow_refs();
        let mut all = self.tools.schemas(&self.settings, Some(&self.skills), allow.as_deref());
        all.retain(|s| !self.switches.hides(s["function"]["name"].as_str().unwrap_or("")));
        all
    }

    fn schemas(&self) -> Vec<Value> {
        let mut all = self.base_schemas();
        let offered_set: std::collections::HashSet<String> = all.iter()
            .filter_map(|s| s["function"]["name"].as_str().map(String::from))
            .collect();
        if self.settings.fixes.system_rewrite {
            for sc in &mut all {
                crate::tools::compact_schema(sc, &self.settings, &offered_set);
            }
        }
        if self.settings.fixes.claude_tools_only {
            // descriptions that name a removed tool (read: "use view_pages") are reworded like every other harness text
            fn walk(v: &mut Value) {
                match v {
                    Value::Object(m) => {
                        for (k, x) in m.iter_mut() {
                            match x {
                                Value::String(t) if k == "description" => *t = crate::pytext::cto_text(t),
                                _ => walk(x),
                            }
                        }
                    }
                    Value::Array(a) => a.iter_mut().for_each(walk),
                    _ => {}
                }
            }
            all.iter_mut().for_each(walk);
        }
        // lazy web_browser schema (Claude Code's deferred MCP tools: a short entry until the tool is used, the full
        // schema after): the full one was ~460 tokens on every turn of every chat; the stub is ~90, and the full
        // action list replaces it once the model has called web_browser in this chat (read from the chat)
        if let Some(i) = all.iter().position(|s| s["function"]["name"].as_str() == Some("web_browser")) {
            let used = self.ctx.messages.iter().any(|m| m.get("tool_calls").and_then(|v| v.as_array()).into_iter().flatten()
                .any(|tc| tc["function"]["name"].as_str() == Some("web_browser")));
            if !used {
                all[i] = crate::tools::browser::stub_schema();
            }
        }
        // deferred tools (Claude Code's tool search): only where tool_search is offered; a deferred tool joins the list
        // once tool_search named it or the model called it (read from the chat, so it holds after a restart)
        let offered = all.iter().any(|s| s["function"]["name"].as_str() == Some("tool_search"));
        if !self.settings.fixes.defer_tools || !offered {
            return all;
        }
        let loaded = self.loaded_deferred();
        all.into_iter().filter(|s| {
            let n = s["function"]["name"].as_str().unwrap_or("");
            !crate::tools::misc::deferred_for(&self.settings).iter().any(|(d, _)| *d == n) || loaded.contains(n)
        }).collect()
    }

    fn loaded_deferred(&self) -> std::collections::HashSet<String> {
        let mut out: std::collections::HashSet<String> = self.loaded_deferred_cache.iter().cloned().collect();
        for m in &self.ctx.messages {
            for tc in m.get("tool_calls").and_then(|v| v.as_array()).into_iter().flatten() {
                let f = &tc["function"];
                let n = f["name"].as_str().unwrap_or("");
                if n == "tool_search" {
                    let args: Value = match &f["arguments"] {
                        Value::String(t) => serde_json::from_str(t).unwrap_or(Value::Null),
                        v => v.clone(),
                    };
                    for x in crate::tools::misc::match_deferred_in(crate::tools::misc::deferred_for(&self.settings), args["query"].as_str().unwrap_or("")) {
                        out.insert(x.to_string());
                    }
                } else if crate::tools::misc::deferred_for(&self.settings).iter().any(|(d, _)| *d == n) {
                    out.insert(n.to_string());
                }
            }
        }
        out
    }

    /// STAB-10: Snapshot any newly loaded deferred tools from `ctx.messages` into `loaded_deferred_cache`
    /// so auto-compaction can never wipe them.
    fn sync_loaded_deferred(&mut self) {
        let now = self.loaded_deferred();
        self.loaded_deferred_cache.extend(now);
    }

    fn emit(&self, kind: &str, d: Map<String, Value>) {
        bus().emit(&self.session_id, kind, d);
    }

    fn depth(&self) -> i64 {
        self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).depth
    }

    // ------------------------------------------------------------------ persistence
    pub fn state_path(&self) -> PathBuf {
        Path::new(&self.settings.paths.trajectories_dir).join(format!("{}.state.json", self.session_id))
    }

    /// Write the chat state next to the trajectory (temp file, then rename). A failed write is recorded and sent as
    /// state_save_failed; the next good write sends state_saved.
    pub fn save_state(&mut self) {
        self.sync_loaded_deferred();
        let mut data = {
            let st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let scan: Map<String, Value> = st.scan_pages.iter().map(|(f, r)| (f.clone(), json!({
                "ocr": r.ocr.iter().collect::<Vec<_>>(), "unclear": r.unclear.iter().collect::<Vec<_>>(),
                "seen": r.seen.iter().collect::<Vec<_>>()}))).collect();
            let stamps: Map<String, Value> = st.read_stamps.iter().map(|(k, (m, h))| (k.clone(), json!([*m as f64 / 1e9, h]))).collect();
            let texts = st.user_texts.clone().unwrap_or_default();
            json!({"messages": stub_images(&self.ctx.messages), "had_answer": self.had_answer, "effort": self.effort_name,
                   "skills_loaded": st.skills_loaded, "files_touched": st.files_touched, "files_read": st.files_read,
                   "files_ranged": st.files_ranged, "files_partial": st.files_partial, "read_stamps": stamps, "todos": st.todos,
                   "tasks": st.tasks, "task_n": st.task_n, "plan_mode": st.plan_mode,
                   "scan_pages": scan, "subagent_handles": st.subagent_handles, "subagent_n": st.subagent_n,
                   "loaded_deferred": self.loaded_deferred_cache,
                   "user_texts": texts[texts.len().saturating_sub(200)..], "recent_files": self.recent_files[self.recent_files.len().saturating_sub(50)..]})
        };
        if self.goal.is_some() || self.goal_last.is_some() {
            // only a chat that used /goal carries these keys (Python's state file has none)
            data["goal"] = serde_json::to_value(&self.goal).unwrap_or(Value::Null);
            data["goal_last"] = self.goal_last.as_ref().map(|(h, g)| json!({"how": h, "goal": g})).unwrap_or(Value::Null);
        }
        let p = self.state_path();
        let tmp = p.with_file_name(format!("{}.tmp", p.file_name().unwrap().to_string_lossy()));
        // audit H8 (2026-11-29): the temp file is flushed to disk (File::sync_all) before the rename, so a power cut
        // right after the rename cannot leave an empty or partial chat file. Rust std docs, std::fs::File::sync_all:
        // "attempts to sync all OS-internal file content and metadata to disk ... to ensure that all in-memory data
        // reaches the filesystem before returning".
        let r = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(py_dumps(&data).as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&tmp, &p)
        })();
        match r {
            Ok(_) => {
                if self.state_failed {
                    self.state_failed = false;
                    self.emit("state_saved", Map::new());
                }
            }
            Err(e) => {
                self.state_failed = true;
                // CC1-21-48, W016-21: a full disk is named plainly
                let err = if e.kind() == std::io::ErrorKind::StorageFull || e.kind() == std::io::ErrorKind::QuotaExceeded {
                    format!("Disk full on the drive of {}: free some space; the chat state was not saved.", p.display())
                } else { head(&format!("OSError: {e}"), 300) };
                self.traj.record("state_save_error", json!({"error": err}));
                self.emit("state_save_failed", data!("error" => err));
            }
        }
    }

    /// True when a saved chat was loaded, false when there is none; an unreadable file is an error and nothing loads.
    pub fn load_state(&mut self) -> Result<bool, SessionStateError> {
        let p = self.state_path();
        if !p.exists() {
            return Ok(false);
        }
        let parsed = std::fs::read_to_string(&p).map_err(|e| format!("OSError: {e}")).and_then(|t| {
            let d: Value = serde_json::from_str(&t).map_err(|e| format!("JSONDecodeError: {e}"))?;
            let ok = d.is_object() && d.get("messages").is_none_or(|m| m.as_array().is_some_and(|a| a.iter().all(Value::is_object)));
            if !ok {
                return Err("ValueError: not a saved chat (expected an object with a list of messages)".into());
            }
            Ok(d)
        });
        let d = match parsed {
            Ok(d) => d,
            Err(err) => {
                let err = head(&err, 300);
                self.traj.record("state_load_error", json!({"error": err, "file": p.display().to_string()}));
                self.emit("state_load_error", data!("error" => err.clone()));
                return Err(SessionStateError(format!("The saved chat of session {} could not be read ({err}). The session was not run \
                    and the file {} was left as it is. Fix or remove that file, or use another session id.", self.session_id, p.display())));
            }
        };
        let strs = |k: &str| -> BTreeSet<String> {
            d.get(k).and_then(Value::as_array).map(|a| a.iter().map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect()).unwrap_or_default()
        };
        let mut msgs: Vec<Value> = d.get("messages").and_then(Value::as_array).cloned().unwrap_or_default();
        {
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.skills_loaded = strs("skills_loaded");
            st.files_touched = strs("files_touched");
            st.files_read = strs("files_read");
            st.files_ranged = strs("files_ranged");
            st.files_partial = strs("files_partial");
            st.read_stamps = d.get("read_stamps").and_then(Value::as_object).map(|m| m.iter().filter_map(|(k, v)| {
                let a = v.as_array()?;
                Some((k.clone(), ((a.first()?.as_f64()? * 1e9) as i128, a.get(1)?.as_str()?.to_string())))
            }).collect()).unwrap_or_default();
            st.todos = d.get("todos").and_then(Value::as_array).cloned().unwrap_or_default();
            st.tasks = d.get("tasks").and_then(Value::as_array).cloned().unwrap_or_default();
            st.task_n = d.get("task_n").and_then(Value::as_u64).unwrap_or(0);
            st.plan_mode = d.get("plan_mode").and_then(Value::as_bool).unwrap_or(false);
            st.subagent_handles = d.get("subagent_handles").and_then(Value::as_object).map(|m| m.clone().into_iter().collect()).unwrap_or_default();
            st.subagent_n = d.get("subagent_n").and_then(Value::as_i64).unwrap_or(0);
            self.loaded_deferred_cache = strs("loaded_deferred");
            st.user_texts = Some(d.get("user_texts").and_then(Value::as_array).map(|a| a.iter()
                .map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect()).unwrap_or_default());
            st.scan_pages = d.get("scan_pages").and_then(Value::as_object).map(|m| m.iter().filter_map(|(f, r)| {
                let r = r.as_object()?;
                let set = |k: &str| r.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
                Some((f.clone(), crate::tools::ScanRec { ocr: set("ocr"), unclear: set("unclear"), seen: set("seen") }))
            }).collect()).unwrap_or_default();
        }
        self.recent_files = strs("recent_files").into_iter().collect();
        if let Some(a) = d.get("recent_files").and_then(Value::as_array) {
            self.recent_files = a.iter().map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).collect();
        }
        let fixed = repair_open_tool_calls(&mut msgs, None);
        if fixed > 0 {
            self.traj.record("interrupted_calls", json!({"count": fixed, "why": "load_state"}));
        }
        self.ctx.set_messages(msgs);
        self.had_answer = !crate::llm::is_falsy(d.get("had_answer"));
        // /goal: a goal still active is restored with its count and timer reset; a met or cleared one is not
        self.goal = d.get("goal").and_then(|g| serde_json::from_value::<crate::goal::Goal>(g.clone()).ok())
            .filter(|g| !g.condition.is_empty()).map(|g| crate::goal::Goal { set_at: now_s(), turns: 0, ..g });
        self.goal_last = d.get("goal_last").and_then(|v| {
            Some((v.get("how")?.as_str()?.to_string(), serde_json::from_value::<crate::goal::Goal>(v.get("goal")?.clone()).ok()?))
        });
        Ok(true)
    }

    /// Cut the conversation to just before user message number `user_turn` (0-based; negative from the end) and save.
    pub fn rewind(&mut self, user_turn: i64) -> Result<Value, String> {
        if self.ctx.messages.is_empty() {
            self.load_state().map_err(|e| e.0)?;
        }
        let idx: Vec<usize> = self.ctx.messages.iter().enumerate()
            .filter(|(_, m)| m.get("role").and_then(Value::as_str) == Some("user") && m.get("content").is_some_and(Value::is_string))
            .map(|(i, _)| i).collect();
        if idx.is_empty() {
            return Err("IndexError: no user message to rewind to".into());
        }
        let n = idx.len() as i64;
        if !(-n <= user_turn && user_turn < n) {
            return Err(format!("IndexError: user_turn {user_turn} out of range: this chat has {n} user messages"));
        }
        let mut cut = idx[user_turn.rem_euclid(n) as usize];
        while cut > 0 && self.ctx.messages[cut - 1].get("role").and_then(Value::as_str) == Some("user")
            && self.ctx.messages[cut - 1].get("content").is_some_and(Value::is_array) {
            cut -= 1;
        }
        let removed = stub_images(&self.ctx.messages[cut..]);
        // LOG-01-207 / LOG-01-B146: the files read (or written) in the rewound turns are no longer "read", so edit and
        // write do not act on content the model no longer has
        let rewound: Vec<String> = self.ctx.messages[cut..].iter()
            .filter_map(|m| m.get("tool_calls").and_then(Value::as_array)).flatten()
            .filter(|tc| matches!(tc["function"]["name"].as_str(), Some("read" | "write" | "edit" | "NotebookEdit")))
            .filter_map(|tc| serde_json::from_str::<Value>(tc["function"]["arguments"].as_str().unwrap_or("{}")).ok())
            .filter_map(|a| a.get("path").or_else(|| a.get("notebook_path")).and_then(Value::as_str).map(String::from))
            .collect();
        let kept: Vec<Value> = self.ctx.messages[..cut].to_vec();
        self.ctx.set_messages(kept);
        if !rewound.is_empty() {
            let keys: Vec<String> = match self.tctx.sandbox.try_read() {
                Ok(sb) => rewound.iter().filter_map(|p| sb.host_path(p).ok()).map(|p| p.to_string_lossy().into_owned()).collect(),
                Err(_) => vec![],
            };
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            for k in &keys {
                st.files_read.remove(k);
                st.files_ranged.remove(k);
                st.files_partial.remove(k);
                st.read_stamps.remove(k);
                self.changed_noted.remove(k);
            }
        }
        self.had_answer =self.ctx.messages.iter().any(|m| m.get("role").and_then(Value::as_str) == Some("assistant")
            && crate::llm::is_falsy(m.get("tool_calls")));
        self.traj.record("rewind", json!({"user_turn": user_turn, "removed": removed.len(), "kept": self.ctx.messages.len()}));
        self.emit("rewind", data!("user_turn" => user_turn, "removed" => removed.len()));
        self.save_state();
        let typed = removed.iter().find_map(|m| m.get("content").and_then(Value::as_str)).unwrap_or("").to_string();
        Ok(json!({"ok": true, "user_turn": user_turn, "message": typed, "removed_count": removed.len(),
                  "kept_count": self.ctx.messages.len(), "removed": removed}))
    }

    // ------------------------------------------------------------------ queued messages, effort
    fn take_steering(&mut self) -> usize {
        let msgs = self.control.take_all();
        for text in &msgs {
            self.ctx.add_user(text);
            self.task_text += &format!("\n{text}");
            self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).user_texts.get_or_insert_with(Vec::new).push(text.clone());
            self.traj.record("steer", json!({"text": head(text, 2000)}));
            self.emit("steer", data!("text" => head(text, 500)));
        }
        self.control.send_now.store(false, Ordering::SeqCst);
        msgs.len()
    }

    /// Switch effort from the next model call on; the step cap follows the new effort.
    pub fn set_effort(&mut self, name: Option<&str>) -> bool {
        let Some(name) = name.filter(|n| !n.is_empty() && *n != self.effort_name && self.settings.efforts.contains_key(*n)) else {
            return false;
        };
        let old = std::mem::replace(&mut self.effort_name, name.to_string());
        self.effort = self.settings.efforts[name].clone();
        self.cmd_hooks.set_effort(&self.effort.reasoning_effort);
        self.hooks.s.effort_name = name.into();
        self.hooks.s.max_steps = [self.settings.budget.max_steps, self.effort.max_steps].into_iter().filter(|c| *c > 0).min().unwrap_or(0);
        self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).effort_name = name.into();
        self.traj.record("effort_changed", json!({"old": old, "new": name}));
        self.emit("effort_changed", data!("old" => old, "new" => name));
        true
    }

    // ------------------------------------------------------------------ public
    pub async fn run(&mut self, task: &str) -> Result<RunResult, String> {
        // P0-B untrusted-input-isolation (CC1-13-27, W017-23): invisible Unicode is removed from the user's message
        // before it is sent, and the user is told
        let (clean, removed) = crate::gates::strip_invisible(task);
        let task = clean.as_str();
        if removed > 0 {
            self.emit("notice", data!("text" => format!("Removed {removed} invisible character(s) (zero-width, bidirectional or tag characters) from your message before sending it.")));
        }
        self.run_t0 = now_s();
        self.stream_cut_downgrade = false;
        self.reasoning_cap_hits = 0;
        self.runaway_thinking_latched = false;
        self.approvals.new_user_message(&self.session_id);
        self.hooks.s.early_deliverable_pacing_issued = false;
        self.hooks.s.deadline_pacing_issued = false;
        self.traj.record("task", json!({"text": task}));
        self.emit("task", data!("text" => task));
        let iv = self.hooks.on_user_message(task, self.had_answer);
        let fx = self.settings.fixes.clone();
        self.task_text = task.into();
        if !self.is_sub {
            self.initial_workspace_files = snapshot_workspace_files(Path::new(&self.workdir));
        }
        {
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.user_task = task.into();
            // MA-23-35, W049-1: a subagent's task is the parent model's text, not the user's, so its hosts are not
            // "named by the user"; the child gets the parent's user_texts instead (subagents.rs)
            if st.depth == 0 {
                st.user_texts.get_or_insert_with(Vec::new).push(task.into());
            }
            // P3 skills.md:639: a skill's allowed-tools grant clears when the next message is sent
            st.skill_allow.clear();
            st.skill_deny.clear();
            for h in st.picture_tasks.drain(..) {
                h.abort();
            }
            st.written_this_run.clear();
            st.unrun_scripts.clear();
            st.scan_run.clear();
        }
        self.stop_blocks = 0;
        self.denials_row = 0;
        self.hook_stop = None;
        self.sync_hook_mode();
        self.scan_checked = false;
        self.log.begin_episode();
        self.log.write_notes = fx.progress_draft;
        self.gate = fx.completion_gate.then(CompletionGate::new);
        self.tool_calls_n = 0;
        self.last_step_needs_full_effort = true;
        self.arb = NoteArbiter::new();
        self.usage0 = self.usage;
        // P0-A thinking-config (CC1-17-26, CC2-01-129): "ultrathink" anywhere in the message asks for deeper reasoning
        // on that turn only; the word stays in the message (Claude Code's in-context instruction) and the turn runs at
        // the effort profile whose reasoning effort is xhigh ("can raise it to xhigh"), put back after the turn. With no
        // xhigh profile, or one at xhigh or above already, nothing changes.
        let xhigh = self.settings.efforts.iter().find(|(_, e)| e.reasoning_effort == "xhigh").map(|(n, _)| n.clone());
        // STAB-13: store on self so on_cancelled() / on_crashed() also restore the original effort level.
        self.ultra_from = match xhigh {
            Some(x) if has_ultrathink(task) && self.effort_name != x
                && !matches!(self.effort.reasoning_effort.as_str(), "xhigh" | "max") => {
                let old = self.effort_name.clone();
                self.set_effort(Some(&x)).then_some(old)
            }
            _ => None,
        };
        let r = self.run_inner(task, iv).await;
        if let Some(old) = self.ultra_from.take() {
            self.set_effort(Some(&old));
        }
        self.kill_jobs().await;
        for h in self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).picture_tasks.drain(..) {
            h.abort();
        }
        match r {
            Ok(res) => {
                self.had_answer = true;
                self.save_state();
                Ok(res)
            }
            Err(RunErr::Thrash(e)) => {
                let msg = "This chat has grown too large to continue: the context could not be compacted enough. Start a new chat, or \
                           split the request into smaller parts. Files made so far are kept.";
                self.end_interrupted("context_full", msg, &head(&e.0, 300));
                self.had_answer = true;
                self.save_state();
                let u = self.run_usage();
                Ok(RunResult { session_id: self.session_id.clone(), final_text: msg.into(), steps: self.hooks.s.steps,
                    tool_calls: self.tool_calls_n, receipt: self.receipt(self.tool_calls_n), stopped_by: "context_full".into(),
                    files: self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.iter().cloned().collect(),
                    interventions: self.hooks.s.interventions.iter().map(|i| i.name.clone()).collect(), prompt_tokens: u.prompt,
                    completion_tokens: u.completion, reasoning_tokens: u.reasoning, wall_s: now_s() - self.run_t0, cached_tokens: u.cached })
            }
            Err(RunErr::Other(e)) => {
                let err = head(&e, 500);
                self.end_interrupted("error", &format!("Run stopped by an error: {err}"), &err);
                self.stop_failure_hook(&err);
                Err(err)
            }
        }
    }

    /// The caller dropped a running run() (the user's Stop): close it as Python's CancelledError path did.
    pub async fn on_cancelled(&mut self) {
        self.cmd_hooks.interrupt(); // W023-25: a running hook's process tree goes with the stop
        if let Some(old) = self.ultra_from.take() {
            self.set_effort(Some(&old));
        }
        if let Some(t) = self.pending_task.take() {
            self.ctx.add_user(&t);
        }
        self.end_interrupted("cancelled", "Run stopped by the user before it finished.", "");
        self.kill_jobs().await;
        for h in self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).picture_tasks.drain(..) {
            h.abort();
        }
    }

    /// Audit H2: the run task panicked. Closed as an errored run, not as the user's Stop (Claude Agent SDK result
    /// subtype `error_during_execution`, SDK agent-loop.txt:322, 329): the same receipt and final event as
    /// RunErr::Other in run(), plus on_cancelled's cleanup of hooks, jobs and picture tasks.
    pub async fn on_crashed(&mut self, err: &str) {
        self.cmd_hooks.interrupt();
        if let Some(old) = self.ultra_from.take() {
            self.set_effort(Some(&old));
        }
        if let Some(t) = self.pending_task.take() {
            self.ctx.add_user(&t);
        }
        let err = head(err, 500);
        self.end_interrupted("error", &format!("Run stopped by an error: {err}"), &err);
        self.kill_jobs().await;
        for h in self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).picture_tasks.drain(..) {
            h.abort();
        }
        self.stop_failure_hook(&err);
    }

    async fn run_inner(&mut self, task: &str, iv: Option<Intervention>) -> Result<RunResult, RunErr> {
        let fx = self.settings.fixes.clone();
        let mut files = if self.settings.workspace_files {
            crate::workspace::files_note_excluding(Path::new(&self.workdir), Some(Path::new(&self.settings.paths.data_dir)))
        } else {
            String::new()
        };
        let (backend, scratch_set) = {
            let sb = self.tctx.sandbox.read().await;
            (sb.backend.clone(), sb.scratch.is_some())
        };
        let _ = scratch_set;
        if !files.is_empty() && backend == "native" {
            let sb = self.tctx.sandbox.read().await;
            files = misc::native_paths(&sb, &files.replace("Files in /work,", "Files in the folder,"));
        }
        let suffix = format!("{}{}", if fx.progress_draft && !self.had_answer { format!("\n\n{}", py("fixes.DRAFT_NOTE")) } else { String::new() },
                             if files.is_empty() { String::new() } else { format!("\n\n{files}") });
        self.pending_task = Some(format!("{task}{suffix}"));
        let attached = self.attach_pdf_pages(task).await;
        self.pending_task = None;
        let task = if attached.is_empty() { task.to_string() } else { attached_task_text(task, &attached) };
        self.ctx.add_user(&format!("{task}{suffix}"));
        let mut notes: Vec<Note> = vec![];
        if let Some(iv) = iv {
            notes.push(stored(iv.note.clone()));
            self.log_hook(&iv);
        }
        // SessionStart / SubagentStart / PostModelSwitch context waits for this request (hooks.md:1158-1164)
        notes.extend(std::mem::take(&mut self.hook_carry).into_iter().map(stored));
        if let Some(n) = self.invoked_skill_note().await {
            notes.push(stored(n));
        }
        if let Some(n) = self.attached_skill_note(&task).await {
            notes.push(stored(n));
        }
        if fx.env_probe && !self.probed && !self.had_answer && self.tool_allow.as_ref().is_none_or(|a| a.iter().any(|x| x == "bash")) {
            self.probe().await;
        }
        if self.effort.plan_preview && !self.had_answer && self.tool_allow.as_ref().is_none_or(|a| !a.is_empty()) {
            self.plan_preview().await.map_err(RunErr::Other)?;
        }
        self.run_loop(notes).await
    }

    pub async fn follow_up(&mut self, text: &str) -> Result<RunResult, String> {
        self.new_message_budget();
        self.run(text).await
    }

    /// The task, then every message queued after the loop took its last step, one after another.
    pub async fn run_session(&mut self, task: &str) -> Result<RunResult, String> {
        let s = &self.hooks.s;
        let mut r = if self.had_answer || s.steps != 0 || s.tokens != 0 { self.follow_up(task).await? } else { self.run(task).await? };
        while let Some(text) = self.control.pop_queued() {
            self.traj.record("steer", json!({"text": head(&text, 2000), "how": "next_run"}));
            self.emit("steer", data!("text" => head(&text, 500)));
            r = self.follow_up(&text).await?;
        }
        Ok(r)
    }

    /// ARCNAVE-UI: each user message gets its own steps / time / token budget; the session keeps its context.
    fn new_message_budget(&mut self) {
        self.progress_reminded = 0;
        // CC2-17-13, SDK-05-09: the next message tries the primary first again; LOG-01c-170, LOG2E-W22-08: after a
        // "model not found" the fallback stays for the rest of the session
        if !self.fallback.as_ref().is_some_and(|f| f.2) {
            self.fallback = None;
            self.fallback_tried.clear();
        }
        let interval = self.settings.budget.budget_reminder_interval;
        let h = &mut self.hooks.s;
        h.steps = 0;
        h.tokens = 0;
        h.t0 = std::time::Instant::now();
        h.budget_warned = false;
        h.next_reminder = interval;
        h.time = crate::fixes::TimeNotes::new();
        h.calls.clear();
        h.stuck_count = 0;
        h.verifications = 0;
        h.same_error = 0;
        h.solve_runs = 0;
        h.solve_active = false;
        h.last_error = None;
        h.interventions.clear();
        h.seen_tokens = 0;
        if !self.is_sub {
            self.spent.store(0, Ordering::SeqCst);
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            st.subagent_spends.clear();
            st.subagent_reserved = 0;
        }
        let wd = self.wall_deadline();
        self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline = wd;
    }

    /// Seconds after t0 past which no model call may run (None = no wall budget or budget.wrapup_timeout_s = 0).
    fn wall_hard_end_s(&self) -> Option<f64> {
        let h = &self.hooks.s;
        wall_hard_end(h.max_wall_s, h.deadline_s, self.settings.budget.wrapup_timeout_s as f64)
    }

    /// Deadline for the next model call, derived from the wall time left (see `llm_call_end_s`).
    fn llm_call_deadline(&self) -> Option<std::time::Instant> {
        let h = &self.hooks.s;
        let elapsed = h.t0.elapsed().as_secs_f64();
        let end = llm_call_end_s(elapsed, h.max_wall_s, h.deadline_s, self.settings.budget.wrapup_timeout_s as f64)?;
        Some(h.t0 + std::time::Duration::from_secs_f64(end.max(0.0)))
    }

    fn wall_deadline(&self) -> Option<f64> {
        let h = &self.hooks.s;
        if h.max_wall_s == 0.0 {
            return None;
        }
        // When a hard deadline exceeds the soft max_wall_s (margin window for wrap-up verification),
        // let shell commands use up to (deadline_s - 3s) instead of clamping immediately to 1s.
        let hard = if h.deadline_s > h.max_wall_s {
            (h.deadline_s - 3.0).max(h.max_wall_s)
        } else {
            h.max_wall_s
        };
        Some(now_s() - h.t0.elapsed().as_secs_f64() + hard)
    }

    /// Bug from logs (OmegaUse officeval_009 arc/qwen dev, walls 854 s and 862 s): after budget_stop at the wall the
    /// wrap-up note offers "up to two final tool steps to build, save, or run a quick bash check", but the tools'
    /// deadline was still max_wall_s, so both save-and-check commands got "[timeout after 1s]". Once the wall has
    /// passed, commands may run until the run's hard end (max_wall_s + wrapup_timeout_s, or deadline_s - 3), the same
    /// bound the wrap-up model calls already have.
    fn extend_tool_deadline_for_wrapup(&mut self) {
        let h = &self.hooks.s;
        let elapsed = h.t0.elapsed().as_secs_f64();
        if let Some(end) = wrapup_tool_end_s(elapsed, h.max_wall_s, self.wall_hard_end_s()) {
            let dl = now_s() - elapsed + end;
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if st.wall_deadline.is_some_and(|d| d < dl) {
                st.wall_deadline = Some(dl);
            }
        }
    }

    fn end_interrupted(&mut self, stopped_by: &str, header: &str, error: &str) {
        let n = repair_open_tool_calls(&mut self.ctx.messages, None);
        if n > 0 {
            self.traj.record("interrupted_calls", json!({"count": n, "why": stopped_by}));
        }
        self.take_steering();
        // GH2-04-41, W006-75: history that ends on a user or tool turn gets a short assistant turn, so the next message
        // is not joined to the interrupted one
        if self.ctx.messages.last().and_then(|m| m["role"].as_str()).is_some_and(|r| r == "user" || r == "tool") {
            self.ctx.add_assistant(STOPPED_TURN, None, "");
        }
        let receipt = format!("{header}\n{}", self.receipt(self.tool_calls_n));
        let mut rec = json!({"text": "", "stopped_by": stopped_by, "receipt": receipt});
        if !error.is_empty() {
            rec["error"] = json!(error);
        }
        self.traj.record("final", rec);
        let mut fin = data!("text" => "", "stopped_by" => stopped_by);
        if stopped_by == "context_full" {
            // R15 (ha-11647753.txt:15-21, 33): machine-readable, so the client can offer "New chat"
            fin.insert("reason".into(), json!("context_full"));
            fin.insert("action".into(), json!("new_chat"));
            self.emit("context_full", data!("text" => header, "action" => "new_chat"));
        }
        self.emit("final", fin);
        self.emit("receipt", data!("text" => receipt));
        self.save_state();
    }

    // ------------------------------------------------------------------ native / host backend checks
    async fn native_no_work(&self, tc: &ToolCall) -> Option<String> {
        let sb = self.tctx.sandbox.read().await;
        if tc.name != "bash" || !names_work(&cmd_of(&tc.arguments)) {
            return None;
        }
        let no_work_mount = sb.backend == "native"
            || (sb.backend == "unsafe" && !std::path::Path::new("/work").exists());
        if !no_work_mount {
            return None;
        }
        let cwd = if sb.backend == "native" { sb.bash_path(None) } else { sb.workdir.clone() };
        Some(format!("[error] not run: bash on this host has no /work mount. Every command starts in your workspace folder ({cwd}), so use \
                      relative paths (for example solution.py instead of /work/solution.py) or {cwd}/..."))
    }

    async fn native_no_web(&self, tc: &ToolCall) -> Option<String> {
        let sb = self.tctx.sandbox.read().await;
        if sb.backend != "native" || tc.name != "bash" || sb.network {
            return None;
        }
        let m = net_command(&cmd_of(&tc.arguments))?;
        Some(format!("[error] not run: Web is off for this message, so commands that use the internet ({}) are refused. Do not try \
                      another way to reach the internet; use what is installed and the files here, or tell the user that this needs Web on.",
                     strip(&m)))
    }

    /// Native backend: no sandbox, so ask first (read-only commands and new files the agent makes run without asking).
    async fn native_approval(&self, tc: &ToolCall) -> (Option<String>, Option<Vec<String>>) {
        let sb = self.tctx.sandbox.read().await;
        if tc.name == "PowerShell" {
            // outside the sandbox with the user's own rights: asked every time, with no "always allow"
            return (Some(format!("Run a PowerShell command on your computer, outside the sandbox: {}", head(strip(&s_arg(&tc.arguments, "command")), 200))), None);
        }
        if tc.name == "bash" || tc.name == "Monitor" {
            // Fix SA-M1: judge exactly the string Monitor runs (approvals::monitor_command); a call with two different
            // commands gets "" here and is refused by the tool itself.
            let cmd = if tc.name == "Monitor" { crate::approvals::monitor_command(&tc.arguments).unwrap_or_default() } else { cmd_of(&tc.arguments) };
            if strip(&cmd).is_empty() || sb.runs_isolated(&cmd) {
                return (None, None);
            }
            let roots = self.work_roots(&sb);
            if read_only_command(&cmd, &roots) && ro_paths_resolve_inside(&sb, &cmd) {
                return (None, None);
            }
            let keys = command_keys(&cmd);
            if !keys.is_empty() && keys.iter().all(|k| self.approvals.always_allowed(&self.session_id, k)) {
                return (None, None);
            }
            return (Some(format!("Run a command on your computer: {}", head(strip(&cmd), 200))), (!keys.is_empty()).then_some(keys));
        }
        if tc.name == "write" || tc.name == "edit" || tc.name == "NotebookEdit" {
            let arg = if tc.name == "NotebookEdit" && tc.arguments.contains_key("notebook_path") { "notebook_path" } else { "path" };
            let Ok(hp) = sb.host_path(&s_arg(&tc.arguments, arg)) else { return (None, None) };
            let key = hp.display().to_string();
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if !hp.exists() {
                st.native_made.insert(key);
                return (None, None);
            }
            if st.native_made.contains(&key) || self.approvals.always_allowed(&self.session_id, "edit") {
                return (None, None);
            }
            let name = hp.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            return (Some(format!("Change your file {name}")), Some(vec!["edit".into()]));
        }
        (None, None)
    }

    fn read_only(&self, name: &str) -> bool {
        self.tools.is_read_only(name)
    }

    fn parallel_read_only_call(&self, tc: &ToolCall, roots: &[String]) -> bool {
        if self.read_only(&tc.name) {
            return true;
        }
        if tc.name == "bash" {
            let is_bg_or_ctl = !crate::llm::is_falsy(tc.arguments.get("run_in_background"))
                || !crate::llm::is_falsy(tc.arguments.get("poll"))
                || !crate::llm::is_falsy(tc.arguments.get("kill"));
            if !is_bg_or_ctl {
                if let Some(cmd) = tc.arguments.get("cmd").and_then(Value::as_str) {
                    return crate::readonly::parallel_safe_bash(cmd, roots);
                }
            }
        }
        false
    }

    // ------------------------------------------------------------------ permission rules (P1, permrules.rs)
    /// The working directories in Git Bash form: the folder, the chat's scratchpad, the skills copy and
    /// permissions.additional_directories (permissions.md:691-699).
    fn work_roots(&self, sb: &Sandbox) -> Vec<String> {
        let mut roots = vec![sb.bash_path(None)];
        if let Some(sc) = &sb.scratch {
            roots.push(sb.bash_path(Some(&sc.display().to_string())));
        }
        roots.push(sb.bash_path(Some(&sb.skills_root().display().to_string())));
        for d in &self.settings.permissions.additional_directories {
            let d = crate::sandbox::to_bash(d.trim());
            if !d.is_empty() && !roots.contains(&d) {
                roots.push(d);
            }
        }
        roots
    }

    fn perm_ctx(&self) -> PathCtx {
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
        PathCtx { cwd: crate::sandbox::to_bash(&self.workdir), home: crate::sandbox::to_bash(&home), ci: cfg!(windows) }
    }

    /// The configured rules plus this chat's "always allow" answers (session rules anchor at the working directory,
    /// permissions.md:412).
    fn perm_rules(&self) -> permrules::Rules {
        let p = &self.settings.permissions;
        let base = if p.config_dir.is_empty() { String::new() } else { crate::sandbox::to_bash(&p.config_dir) };
        let mut r = permrules::Rules::from_lists(&p.allow, &p.ask, &p.deny, &base);
        for raw in self.approvals.session_rules(&self.session_id) {
            r.add(Kind::Allow, &raw, "");
        }
        // P3 skills.md:426-427, 639: an invoked skill's allowed-tools / disallowed-tools, for this turn only
        let (allow, deny) = {
            let st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (st.skill_allow.clone(), st.skill_deny.clone())
        };
        for raw in allow {
            r.add(Kind::Allow, &raw, "");
        }
        for raw in deny {
            r.add(Kind::Deny, &raw, "");
        }
        // R7: the app's per-tool MCP choices (Always allow / Needs approval)
        for (k, tool) in &self.switches.tool_rules {
            r.add(if k == "ask" { Kind::Ask } else { Kind::Allow }, tool, "");
        }
        r
    }

    /// The permission rule that decides this call, if any (deny, then ask, then allow; permissions.md:56-58).
    async fn perm_hit(&self, tc: &ToolCall) -> Option<Hit> {
        let rules = self.perm_rules();
        if rules.is_empty() {
            return None;
        }
        let ctx = self.perm_ctx();
        let sb = self.tctx.sandbox.read().await;
        let roots = self.work_roots(&sb);
        let ro = |c: &str| read_only_command(c, &roots);
        let mut hit = permrules::check(&rules, &tc.name, &tc.arguments, &ctx, &ro);
        // sandboxing.md:196: a bare `Bash` ask rule is skipped for a command that runs sandboxed, except in plan mode
        if hit.as_ref().is_some_and(|h| h.kind == Kind::Ask && h.bare) && tc.name == "bash" && sb.runs_isolated(&cmd_of(&tc.arguments))
            && !self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode {
            hit = None;
        }
        hit
    }

    /// acceptEdits (permission-modes.md:269-281): an edit inside the working directories, or a shell command made only
    /// of read-only and filesystem commands on paths inside them.
    async fn accept_edits_ok(&self, tc: &ToolCall) -> bool {
        let ctx = self.perm_ctx();
        let sb = self.tctx.sandbox.read().await;
        let bash_roots = self.work_roots(&sb);
        let roots: Vec<String> = bash_roots.iter().map(|r| permrules::norm_path(r, &ctx)).collect();
        match tc.name.as_str() {
            "write" | "edit" | "NotebookEdit" => {
                let arg = if tc.name == "NotebookEdit" && tc.arguments.contains_key("notebook_path") { "notebook_path" } else { "path" };
                let raw = s_arg(&tc.arguments, arg);
                if raw.is_empty() {
                    return false;
                }
                let p = permrules::norm_path(&raw, &ctx);
                roots.iter().any(|r| permrules::inside(&p, r, ctx.ci)) && !permrules::protected(&p)
            }
            "bash" => {
                let ro = |c: &str| read_only_command(c, &bash_roots);
                permrules::accept_edits_bash(&cmd_of(&tc.arguments), &roots, &ctx, &ro)
            }
            _ => false,
        }
    }

    /// The first critical-path `rm` / `rmdir` target of a bash call (permrules::critical_rm_target), if any.
    async fn critical_rm(&self, tc: &ToolCall) -> Option<String> {
        let ctx = self.perm_ctx();
        let sb = self.tctx.sandbox.read().await;
        let roots: Vec<String> = self.work_roots(&sb).iter().map(|r| permrules::norm_path(r, &ctx)).collect();
        permrules::critical_rm_target(&cmd_of(&tc.arguments), &roots, &ctx)
    }

    /// The next model of `llm.fallback_models` not tried for this message (CC1-17-13: at most 3; SDK-05-10: never the
    /// primary; W045-34: each distinct; W017-41: never one with a smaller context window), with a notice
    /// (CC2-17-13) and a trajectory record. `why` "not_found" keeps it for the rest of the session (LOG-01c-170).
    fn next_fallback(&mut self, why: &str, error: &str) -> Option<LlmClient> {
        let primary = self.settings.llm.model.clone();
        let from = self.fallback.as_ref().map(|f| f.0.clone()).unwrap_or_else(|| primary.clone());
        let window = self.settings.llm.max_model_len;
        for id in self.settings.llm.fallback_models.clone().into_iter().take(3) {
            if self.fallback_tried.contains(&id) {
                continue;
            }
            self.fallback_tried.insert(id.clone());
            let Ok(fs) = self.settings.for_model(&id) else {
                self.traj.record("model_fallback_skipped", json!({"model": id, "reason": "not a models: row"}));
                continue;
            };
            if fs.llm.model == primary || (window > 0 && fs.llm.max_model_len > 0 && fs.llm.max_model_len < window) {
                self.traj.record("model_fallback_skipped", json!({"model": id, "reason": "same as the primary or a smaller context window"}));
                continue;
            }
            let client = LlmClient::new(Arc::new(fs));
            self.traj.record("model_fallback", json!({"from": from, "to": id, "why": why, "error": head(error, 300)}));
            self.emit("model_fallback", data!("from" => from.clone(), "to" => id.clone(), "why" => why));
            self.fallback = Some((id, client.clone(), why == "not_found"));
            return Some(client);
        }
        None
    }

    /// A protected path this call writes (permission-modes.md:756-812), if any.
    fn protected_target(&self, tc: &ToolCall) -> Option<String> {
        let ctx = self.perm_ctx();
        let raws: Vec<String> = match tc.name.as_str() {
            "write" | "edit" => vec![s_arg(&tc.arguments, "path")],
            "NotebookEdit" => vec![s_arg(&tc.arguments, "notebook_path"), s_arg(&tc.arguments, "path")],
            "bash" => permrules::write_targets(&cmd_of(&tc.arguments)),
            _ => vec![],
        };
        raws.into_iter().filter(|r| !r.trim().is_empty()).map(|r| permrules::norm_path(&r, &ctx)).find(|p| permrules::protected(p))
    }

    // ------------------------------------------------------------------ tools and hooks
    async fn exec_tool(&self, tc: &ToolCall) -> (String, f64, Vec<docs::AttachedImage>) {
        // TOOLS-16-20: every call is recorded before it runs, so a hang still leaves a record
        self.traj.record("tool_start", json!({"id": tc.id, "name": tc.name, "args": tc.arguments}));
        self.emit("tool_start", data!("id" => tc.id.clone(), "name" => tc.name.clone(), "args" => Value::Object(tc.arguments.clone()), "step" => self.hooks.s.steps));
        let t1 = now_s();
        let (mut obs, scope) = in_call_scope_for(&tc.id, self.tools.call(&tc.name, &self.tctx, Value::Object(tc.arguments.clone()))).await;
        {
            let sb = self.tctx.sandbox.read().await;
            if sb.backend == "native" && tc.name != "read" {
                obs = misc::native_paths(&sb, &obs);
            }
        }
        if let Some(tb) = scope.traceback {
            let t: Vec<char> = tb.chars().collect();
            self.traj.record("tool_error", json!({"name": tc.name, "args": tc.arguments,
                                                  "traceback": t[t.len().saturating_sub(8000)..].iter().collect::<String>()}));
        }
        (obs, now_s() - t1, scope.images.into_iter().filter(|i| !i.data.is_empty()).collect())
    }

    /// A tool call's `if` filter for hooks (hooks.md:419): the permission rule in `if` must match the call.
    async fn if_checker(&self, name: &str, args: &Map<String, Value>) -> impl Fn(&str) -> bool + Send + Sync {
        let ctx = self.perm_ctx();
        let roots = {
            let sb = self.tctx.sandbox.read().await;
            self.work_roots(&sb)
        };
        let (name, args) = (name.to_string(), args.clone());
        move |rule: &str| {
            let r = permrules::Rules::from_lists(&[rule.to_string()], &[], &[], "");
            let ro = |c: &str| read_only_command(c, &roots);
            permrules::check(&r, &name, &args, &ctx, &ro).is_some_and(|h| h.kind == Kind::Allow)
        }
    }

    /// The hooks' `permission_mode` follows the gate's mode and plan mode (hooks.md:163).
    fn sync_hook_mode(&self) {
        let plan = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).plan_mode;
        self.cmd_hooks.set_mode(mode_name(self.gate_mode(), plan));
    }

    /// The approval mode this orchestrator runs in: the gate's, or a subagent definition's narrower permissionMode (P3).
    fn gate_mode(&self) -> Mode {
        // ENG2-12-15: mode_for falls back from bypassPermissions when the shell is not isolated
        self.mode_cap.unwrap_or(self.approvals.mode_for(&self.session_id))
    }

    /// `continue: false` from a hook (hooks.md:1129-1130): the run ends after the current call with stopReason.
    fn request_hook_stop(&mut self, event: &str, reason: &str) {
        if self.hook_stop.is_none() {
            self.traj.record("hook_continue_false", json!({"event": event, "reason": head(reason, 500)}));
            self.hook_stop = Some(reason.to_string());
        }
    }

    /// The run ends because a hook said so: the reason is shown to the user and stays in the conversation
    /// (hooks.md:1130, 2585).
    fn end_by_hook(&mut self, why: &str) -> String {
        let text = if strip(why).is_empty() { "Stopped by a hook.".to_string() } else { why.to_string() };
        self.ctx.add_assistant(&text, None, "");
        if self.stream_content {
            self.emit("content", data!("text" => text.clone()));
        }
        self.emit("hook_stop", data!("text" => text.clone()));
        self.traj.record("hook_stop", json!({"reason": text}));
        text
    }

    /// CC2-08-559: for read, write and edit the hook input also carries `file_path`, the absolute path with `/`
    /// separators, so a path rule in a hook cannot be passed with `~`, a relative path or backslashes.
    async fn hook_tool_input(&self, tc: &ToolCall) -> Map<String, Value> {
        let mut a = tc.arguments.clone();
        if matches!(tc.name.as_str(), "read" | "write" | "edit" | "NotebookEdit") {
            let raw = s_arg(&a, if a.contains_key("notebook_path") { "notebook_path" } else { "path" });
            if !raw.is_empty() {
                if let Ok(p) = self.tctx.sandbox.read().await.host_path(&raw) {
                    a.insert("file_path".into(), json!(p.to_string_lossy().replace('\\', "/")));
                }
            }
        }
        a
    }

    async fn pre_tool_hook(&mut self, tc: &ToolCall, pending: &mut Vec<Note>) -> PreHook {
        self.stop_blocks = 0;
        let mut out = PreHook::default();
        if !self.cmd_hooks.active("PreToolUse") {
            return out;
        }
        self.sync_hook_mode();
        let mut f = Map::new();
        f.insert("tool_input".into(), Value::Object(self.hook_tool_input(tc).await));
        // Source: hooks.md:198-202 - tool_use_id
        f.insert("tool_use_id".into(), json!(tc.id));
        let iff = self.if_checker(&tc.name, &tc.arguments).await;
        let hooks = self.cmd_hooks.clone();
        let r = hooks.run_if("PreToolUse", Some(&tc.name), f, Some(&iff)).await;
        self.record_hook_runs(&r.runs);
        for c in &r.context {
            pending.push(stored(pyfmt(py("prompts.HOOK_NOTE"), &[("event", "PreToolUse".into()), ("text", c.clone().into())])));
        }
        if let Some(why) = &r.stop {
            // Source: hooks.md:1129 - continue: false does not block the call by itself; the run stops after it
            self.request_hook_stop("PreToolUse", why);
        }
        if r.blocked {
            let mut iv = Intervention::new("hook_pre_tool", &head(&r.reason, 300), "continue");
            iv.meta.insert("tool".into(), json!(tc.name));
            self.push_iv(iv);
            out.blocked = Some(pyfmt(py("prompts.HOOK_BLOCKED_TOOL"), &[("reason", r.reason.clone().into())]));
            out.by = "hook";
            return out;
        }
        // Source: hooks.md:2093 - updatedInput replaces the whole input before the call is checked and run
        let args = r.updated_input.clone().unwrap_or_else(|| tc.arguments.clone());
        if r.updated_input.is_some() {
            self.traj.record("hook_updated_input", json!({"tool": tc.name, "args": args}));
        }
        if r.ask {
            let why = head(&format!("hook asks before {}: {}", tc.name,
                                    if r.ask_reason.is_empty() { "a PreToolUse hook wants your confirmation" } else { &r.ask_reason }), 300);
            self.traj.record("approval", json!({"why": why, "hook": true}));
            let a = self.ask_user(tc, &args, &why, true, None).await;
            if let Some(n) = self.count_denial(!a.ok, &why) {
                pending.push(stored(n));
            }
            if !a.ok {
                let mut iv = Intervention::new("hook_pre_tool", &format!("the user did not approve: {}", head(&why, 260)), "continue");
                iv.meta.insert("tool".into(), json!(tc.name));
                iv.meta.insert("ask".into(), json!(true));
                self.push_iv(iv);
                out.blocked = Some(denied_text(a.message.as_deref(), a.comment.as_deref()));
                out.by = a.by();
                return out;
            }
            // the user answered this prompt: the call does not ask again (deny and ask rules still apply)
            out.allow = true;
            out.note = a.comment;
            out.input = a.input.or(r.updated_input);
            return out;
        }
        out.allow = r.allow;
        out.input = r.updated_input;
        out
    }

    /// The approval prompt. A PermissionRequest hook answers first when it can (hooks.md:2238-2310); a
    /// permission_prompt Notification fires when the prompt has waited about six seconds (hooks.md:2246, 2650).
    async fn ask_user(&mut self, tc: &ToolCall, args: &Map<String, Value>, why: &str, force: bool, akey: Option<Vec<String>>) -> Asked {
        let mode = self.gate_mode();
        let always_ask = crate::approvals::is_always_ask(why, &self.settings.gates);
        // auto mode: the review answers in place of the user (permission-modes.md:327, 586-597). Forced prompts (ask
        // rules, critical-path removals, must-ask tools, a hook's ask) and gates.always_ask still go to the user, and
        // so does everything while auto mode is paused after repeated blocks (:562).
        if mode == Mode::Auto && !force && !always_ask && !self.auto_paused {
            return self.auto_review(tc, args, why).await;
        }
        // bypassPermissions answers without anyone (Approvals::confirm): no prompt, so no PermissionRequest
        let would_prompt = !(mode == Mode::BypassPermissions && !force && !always_ask);
        if would_prompt && self.cmd_hooks.active("PermissionRequest") {
            self.sync_hook_mode();
            let mut f = Map::new();
            f.insert("tool_input".into(), Value::Object(args.clone()));
            f.insert("permission_suggestions".into(), json!([]));
            let iff = self.if_checker(&tc.name, args).await;
            let hooks = self.cmd_hooks.clone();
            let r = hooks.run_if("PermissionRequest", Some(&tc.name), f, Some(&iff)).await;
            self.record_hook_runs(&r.runs);
            if let Some(why) = &r.stop {
                self.request_hook_stop("PermissionRequest", why);
            }
            if let Some(p) = r.permission {
                self.traj.record("permission_hook", json!({"tool": tc.name, "behavior": p.behavior, "message": head(&p.message, 300)}));
                if p.behavior == "deny" {
                    // Source: hooks.md:2290-2291 - message tells Claude why; interrupt stops Claude
                    if p.interrupt {
                        let m = if p.message.is_empty() { "A PermissionRequest hook denied a tool call and stopped the run.".to_string() } else { p.message.clone() };
                        self.request_hook_stop("PermissionRequest", &m);
                    }
                    let m = if p.message.is_empty() { "a PermissionRequest hook denied this call".to_string() } else { p.message };
                    return Asked::hook(false, None, Some(m));
                }
                match p.updated_input {
                    None => return Asked::hook(true, None, None),
                    Some(u) => {
                        // Source: hooks.md:2289 - the modified input is re-evaluated against deny and ask rules
                        let probe = ToolCall { arguments: u.clone(), ..tc.clone() };
                        match self.perm_hit(&probe).await {
                            Some(h) if h.kind == Kind::Deny => {
                                return Asked::hook(false, None, Some(format!("the changed call is blocked by permission rule {}", h.rule)));
                            }
                            Some(h) if h.kind == Kind::Ask => {} // an ask rule still asks the user
                            _ => return Asked::hook(true, Some(u), None),
                        }
                    }
                }
            }
        }
        let answered = Arc::new(AtomicBool::new(false));
        if would_prompt && mode != Mode::DontAsk && self.cmd_hooks.active("Notification") {
            let (h, a) = (self.cmd_hooks.clone(), answered.clone());
            let msg = format!("Arc needs your permission to use {}", tc.name);
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_secs(NOTIFY_AFTER_S)).await;
                if !a.load(Ordering::SeqCst) {
                    let mut f = Map::new();
                    f.insert("message".into(), json!(msg));
                    f.insert("notification_type".into(), json!("permission_prompt"));
                    h.fire_and_forget("Notification", Some("permission_prompt"), f);
                }
            });
        }
        let a = self.approvals.confirm_noted(&self.session_id, why, &approval_details(&tc.name, args), force, akey).await;
        answered.store(true, Ordering::SeqCst);
        if a.ok && self.auto_paused && a.by_user {
            // permission-modes.md:562 - approving the prompted action resumes auto mode
            self.auto_paused = false;
            self.auto_row = 0;
            self.traj.record("auto_mode", json!({"resumed": true}));
            self.emit("notice", data!("kind" => "auto_resumed", "text" => "Auto mode is back on."));
        }
        // W010-9, CC2-19-5: a bare No (no note) from the user in the main chat ends the turn; No with a note refuses
        // only this call and the run goes on with the note as the reason. Not for subagents.
        if !a.ok && a.by_user && a.comment.is_none() && !self.is_sub {
            self.request_hook_stop("user_denied", BARE_NO_STOP);
        }
        Asked { ok: a.ok, input: None, message: None, comment: a.comment, by_user: a.by_user, auto_block: None }
    }

    /// Auto mode's review of one call (automode.rs). Allow runs it; a block tells the model why and counts toward the
    /// pause (3 in a row or 20 in this session, permission-modes.md:562, 568); no verdict blocks without counting (:563).
    async fn auto_review(&mut self, tc: &ToolCall, args: &Map<String, Value>, why: &str) -> Asked {
        let details = approval_details(&tc.name, args);
        let project = self.ctx.project.clone();
        let llm = self.llm.clone();
        let t0 = std::time::Instant::now();
        let (v, p, c) = crate::automode::review(&llm, &self.ctx.messages, &project, &tc.name, why, &details).await;
        self.ctx.aux_usage.0 += p;
        self.ctx.aux_usage.1 += c;
        self.take_aux_usage();
        let ms = t0.elapsed().as_millis() as i64;
        let blocked = |reason: String| Asked { ok: false, input: None, message: None, comment: None, by_user: false, auto_block: Some(reason) };
        match v {
            crate::automode::Verdict::Allow(r) => {
                self.auto_row = 0;
                self.traj.record("auto_mode", json!({"tool": tc.name, "why": why, "decision": "allow", "reason": r, "ms": ms}));
                self.bus_auto(why, &details, true, &r);
                Asked { ok: true, input: None, message: None, comment: None, by_user: false, auto_block: None }
            }
            crate::automode::Verdict::Block(r) => {
                self.auto_row += 1;
                self.auto_total += 1;
                self.traj.record("auto_mode", json!({"tool": tc.name, "why": why, "decision": "block", "reason": r, "ms": ms,
                                                     "row": self.auto_row, "total": self.auto_total}));
                self.bus_auto(why, &details, false, &r);
                if self.auto_row >= crate::automode::BLOCKS_ROW || self.auto_total >= crate::automode::BLOCKS_TOTAL {
                    // permission-modes.md:568 - the total resets only when its own limit triggers the pause
                    if self.auto_total >= crate::automode::BLOCKS_TOTAL {
                        self.auto_total = 0;
                    }
                    self.auto_paused = true;
                    self.traj.record("auto_mode", json!({"paused": true}));
                    self.emit("notice", data!("kind" => "auto_paused", "text" =>
                        "Auto mode blocked several actions, so it is paused: Arcnave asks you before each risky action now. Approving one turns auto mode back on."));
                }
                blocked(r)
            }
            crate::automode::Verdict::NoVerdict(e) => {
                self.traj.record("auto_mode", json!({"tool": tc.name, "why": why, "decision": "none", "error": e, "ms": ms}));
                self.bus_auto(why, &details, false, &e);
                blocked(format!("auto mode could not check this action ({e})"))
            }
        }
    }

    /// The UI's line for an auto-mode decision (the event a bypassPermissions answer sends, plus who decided).
    fn bus_auto(&self, action: &str, details: &str, approved: bool, reason: &str) {
        self.emit("approval_auto", data!("action" => action, "details" => details, "approved" => approved,
                                          "by" => "auto_mode", "reason" => reason));
    }

    /// PostToolUse, or PostToolUseFailure when the tool failed (hooks.md:2350-2529). Returns the text Claude sees
    /// (PostToolUse updatedToolOutput replaces it).
    async fn post_tool_hook(&mut self, tc: &ToolCall, obs: &str, dt: f64, pending: &mut Vec<Note>) -> String {
        // Source: hooks.md:2471 - a tool that started and failed (here: its result is an "[error] ..." line)
        let failed = obs.trim_start().starts_with("[error]");
        let event = if failed { "PostToolUseFailure" } else { "PostToolUse" };
        if !self.cmd_hooks.active(event) {
            return obs.to_string();
        }
        self.sync_hook_mode();
        let mut f = Map::new();
        f.insert("tool_input".into(), Value::Object(self.hook_tool_input(tc).await));
        if failed {
            // Source: hooks.md:2504-2508 - error, is_interrupt, duration_ms
            f.insert("tool_use_id".into(), json!(tc.id));
            f.insert("error".into(), json!(obs));
            f.insert("is_interrupt".into(), json!(false));
        } else {
            f.insert("tool_response".into(), json!(obs));
            f.insert("tool_use_id".into(), json!(tc.id));
        }
        // Source: hooks.md:2400 - duration_ms excludes prompts and PreToolUse hooks
        f.insert("duration_ms".into(), json!((dt * 1000.0).round() as i64));
        let iff = self.if_checker(&tc.name, &tc.arguments).await;
        let hooks = self.cmd_hooks.clone();
        let r = hooks.run_if(event, Some(&tc.name), f, Some(&iff)).await;
        self.record_hook_runs(&r.runs);
        if r.blocked {
            let mut iv = Intervention::new("hook_post_tool", &head(&r.reason, 300), "continue");
            iv.meta.insert("tool".into(), json!(tc.name));
            self.push_iv(iv);
            // W023-45, LOG-02a-101: the hook refused after the tool had run; say so, and that nothing was undone
            let text = format!("{} (The {} call already ran; its effects were not undone.)", r.reason, tc.name);
            pending.push(stored(pyfmt(py("prompts.HOOK_NOTE"), &[("event", event.into()), ("text", text.into())])));
        }
        for c in &r.context {
            pending.push(stored(pyfmt(py("prompts.HOOK_NOTE"), &[("event", event.into()), ("text", c.clone().into())])));
        }
        if let Some(why) = &r.stop {
            self.request_hook_stop(event, why);
        }
        // Source: hooks.md:2411 - updatedToolOutput must match the tool's output shape; this harness's tools return
        // text, so a string replaces the result and any other value is ignored
        if !failed {
            if let Some(Value::String(u)) = &r.updated_output {
                self.traj.record("hook_updated_output", json!({"tool": tc.name, "chars": u.chars().count()}));
                return u.clone();
            }
        }
        obs.to_string()
    }

    /// PostToolBatch (hooks.md:2531-2586): once after every call of a step resolved, before the next model call.
    /// additionalContext goes to the next request; decision block or continue: false ends the loop.
    async fn post_batch_hook(&mut self, calls: &[ToolCall], pending: &mut Vec<Note>) {
        if calls.is_empty() || !self.cmd_hooks.active("PostToolBatch") {
            return;
        }
        self.sync_hook_mode();
        let list: Vec<Value> = calls.iter().map(|c| {
            let resp = self.ctx.messages.iter().rev().find(|m| m.get("role").and_then(Value::as_str) == Some("tool")
                && m.get("tool_call_id").and_then(Value::as_str) == Some(c.id.as_str())).and_then(|m| m.get("content").cloned()).unwrap_or(Value::Null);
            json!({"tool_name": c.name, "tool_input": c.arguments, "tool_use_id": c.id, "tool_response": resp})
        }).collect();
        let mut f = Map::new();
        f.insert("tool_calls".into(), Value::Array(list));
        let hooks = self.cmd_hooks.clone();
        let r = hooks.run("PostToolBatch", None, f).await;
        self.record_hook_runs(&r.runs);
        for c in &r.context {
            pending.push(stored(pyfmt(py("prompts.HOOK_NOTE"), &[("event", "PostToolBatch".into()), ("text", c.clone().into())])));
        }
        if r.blocked || r.stop.is_some() {
            let why = r.stop.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| r.reason.clone());
            self.request_hook_stop("PostToolBatch", &why);
        }
    }

    /// Stop / SubagentStop hooks: a block or feedback keeps the agent working, at most the block cap in a row.
    async fn stop_hook(&mut self, final_text: &str) -> Option<String> {
        let event = if self.depth() > 0 { "SubagentStop" } else { "Stop" };
        if !self.cmd_hooks.active(event) {
            return None;
        }
        self.sync_hook_mode();
        let pending_pic = !self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).picture_tasks.is_empty();
        let mut f = Map::new();
        f.insert("last_assistant_message".into(), json!(final_text));
        f.insert("stop_hook_active".into(), json!(self.stop_blocks > 0));
        f.insert("picture_pending".into(), json!(pending_pic));
        // LOG-01c-113, SDK-30-194, LOG-01-515: the Stop input lists the background tasks (and the session's crons,
        // which Arcnave does not have)
        let tasks: Vec<Value> = {
            let mut jobs = self.tctx.jobs.lock().await;
            let ended: BTreeMap<String, i32> = jobs.ended().into_iter().map(|(id, _, rc, _)| (id, rc)).collect();
            jobs.jobs.values().map(|j| json!({"id": j.id, "type": "bash", "command": head(&j.cmd, 500),
                "status": match ended.get(&j.id) { Some(rc) => format!("exited {rc}"), None => "running".to_string() }})).collect()
        };
        f.insert("background_tasks".into(), json!(tasks));
        f.insert("session_crons".into(), json!([]));
        // Source: hooks.md:2787 - SubagentStop adds agent_id, agent_type (payload) and agent_transcript_path; its
        // matcher filters the agent type
        let agent = self.cmd_hooks.agent.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if event == "SubagentStop" {
            f.insert("agent_transcript_path".into(), json!(self.traj.path.display().to_string()));
        }
        let key = agent.map(|a| a.1);
        let hooks = self.cmd_hooks.clone();
        let r = hooks.run(event, key.as_deref(), f).await;
        self.record_hook_runs(&r.runs);
        // Source: hooks.md:855 - continue: false takes precedence over a block: the turn ends; hooks.md:4174 - a prompt
        // hook's `impossible` lets the turn end
        if r.stop.is_some() || r.impossible {
            self.traj.record("hook_stop_allowed", json!({"event": event, "continue_false": r.stop.is_some(), "impossible": r.impossible}));
            return None;
        }
        if !(r.blocked || !r.context.is_empty()) {
            return None;
        }
        let cap = stop_block_cap(STOP_HOOK_MAX_BLOCKS);
        if self.stop_blocks >= cap {
            let mut iv = Intervention::new("hook_stop_cap", &format!("{event} hook overridden after {cap} blocks in a row with no tool call between them"), "continue");
            iv.meta.insert("blocks".into(), json!(self.stop_blocks));
            iv.meta.insert("event".into(), json!(event));
            self.push_iv(iv);
            return None;
        }
        self.stop_blocks += 1;
        let text = if r.reason.is_empty() { r.context.join("; ") } else { r.reason.clone() };
        let mut iv = Intervention::new("hook_stop", &head(&text, 300), "continue");
        iv.meta.insert("blocks".into(), json!(self.stop_blocks));
        iv.meta.insert("event".into(), json!(event));
        self.push_iv(iv);
        let mut notes = vec![];
        if r.blocked {
            notes.push(pyfmt(py("prompts.HOOK_NOTE"), &[("event", event.into()), ("text", r.reason.clone().into())]));
        }
        notes.extend(r.context.iter().map(|c| format!("[Harness note] {event} hook feedback: {c}")));
        Some(notes.join("\n"))
    }

    /// SessionStart (hooks.md:1287-1376): source startup / resume / compact; additionalContext and plain stdout go to
    /// the next request. It cannot block.
    pub async fn session_start_hook(&mut self, source: &str, model: &str) -> Vec<String> {
        if !self.cmd_hooks.active("SessionStart") {
            return vec![];
        }
        self.sync_hook_mode();
        let mut f = Map::new();
        f.insert("source".into(), json!(source));
        if !model.is_empty() {
            f.insert("model".into(), json!(model));
        }
        let hooks = self.cmd_hooks.clone();
        let r = hooks.run("SessionStart", Some(source), f).await;
        self.record_hook_runs(&r.runs);
        let notes: Vec<String> = r.context.iter()
            .map(|c| pyfmt(py("prompts.HOOK_NOTE"), &[("event", "SessionStart".into()), ("text", c.clone().into())])).collect();
        if source != "compact" {
            self.hook_carry.extend(notes.iter().cloned());
        }
        notes
    }

    /// SubagentStart (hooks.md:2737-2777), fired in the child before it runs: agent_id and agent_type; its
    /// additionalContext goes into the child's first request. It cannot block.
    pub async fn subagent_start_hook(&mut self, agent_id: &str, agent_type: &str) {
        *self.cmd_hooks.agent.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((agent_id.to_string(), agent_type.to_string()));
        if !self.cmd_hooks.active("SubagentStart") {
            return;
        }
        self.sync_hook_mode();
        let hooks = self.cmd_hooks.clone();
        let r = hooks.run("SubagentStart", Some(agent_type), Map::new()).await;
        self.record_hook_runs(&r.runs);
        self.hook_carry.extend(r.context.iter()
            .map(|c| pyfmt(py("prompts.HOOK_NOTE"), &[("event", "SubagentStart".into()), ("text", c.clone().into())])));
    }

    /// PostCompact then SessionStart(compact) after a summary replaced the history (hooks.md:3521-3547, 1300).
    async fn after_compaction(&mut self, pending: &mut Vec<Note>) {
        self.after_compaction_as(pending, "auto").await
    }

    /// Source: hooks.md:3525-3530 - PostCompact's trigger is "manual" after /compact, "auto" after auto-compact.
    async fn after_compaction_as(&mut self, pending: &mut Vec<Note>, trigger: &str) {
        if self.cmd_hooks.active("PostCompact") {
            let mut f = Map::new();
            f.insert("trigger".into(), json!(trigger));
            f.insert("compact_summary".into(), json!(self.ctx.last_summary));
            let hooks = self.cmd_hooks.clone();
            let r = hooks.run("PostCompact", Some(trigger), f).await;
            self.record_hook_runs(&r.runs);
        }
        let model = self.settings.llm.model.clone();
        for n in self.session_start_hook("compact", &model).await {
            pending.push(stored(n));
        }
    }

    /// StopFailure (hooks.md:3035-3061): the turn ended on an error; output and exit code are ignored.
    fn stop_failure_hook(&self, err: &str) {
        if !self.cmd_hooks.active("StopFailure") {
            return;
        }
        let ty = crate::hooks::stop_failure_type(err);
        let mut f = Map::new();
        f.insert("error".into(), json!(ty));
        f.insert("error_details".into(), json!(err));
        f.insert("last_assistant_message".into(), json!(format!("API Error: {}", head(err, 300))));
        self.cmd_hooks.fire_and_forget("StopFailure", Some(ty), f);
    }

    /// `/goal` without a model call: show the goal or clear it (Some(reply)), or set it (None: the condition then
    /// starts a turn as the directive). A new goal replaces the active one.
    pub fn goal_command(&mut self, cmd: &crate::goal::GoalCmd) -> Option<String> {
        use crate::goal::{status_text, Goal, GoalCmd, GOAL_MAX_CHARS};
        let reply = match cmd {
            GoalCmd::Status => Some(status_text(self.goal.as_ref(), self.goal_last.as_ref(), now_s())),
            GoalCmd::Clear => Some(match self.goal.take() {
                Some(g) => {
                    let line = format!("Goal cleared: {}", g.condition);
                    self.goal_last = Some(("cleared".into(), g));
                    line
                }
                None => "No goal set".to_string(),
            }),
            GoalCmd::Set(c) if c.chars().count() > GOAL_MAX_CHARS => {
                Some(format!("The goal was not set: a condition can be up to {GOAL_MAX_CHARS} characters, this one has {}.", c.chars().count()))
            }
            GoalCmd::Set(c) => {
                self.goal = Some(Goal { condition: c.clone(), set_at: now_s(), turns: 0, last_reason: String::new() });
                None
            }
        };
        self.traj.record("goal", json!({"command": format!("{cmd:?}").chars().take(300).collect::<String>(), "active": self.goal.is_some()}));
        self.emit("goal", data!("status" => if self.goal.is_some() { "active" } else { "none" }));
        self.save_state();
        reply
    }

    /// The end of a turn with a goal set: a separate model call judges the condition against the conversation
    /// (Claude Code /goal, "How evaluation works"). Not yet met -> the reason is the next instruction; met or
    /// impossible -> the goal is cleared; background work still running -> no evaluation this turn. The loop
    /// protection is the Stop hook's: after STOP_HOOK_MAX_BLOCKS continuations in a row with no tool call the turn
    /// ends with the goal still set.
    async fn goal_check(&mut self) -> Result<GoalStep, String> {
        use crate::goal::Verdict;
        let Some(mut g) = self.goal.clone() else { return Ok(GoalStep::End(String::new())) };
        if self.is_sub {
            return Ok(GoalStep::End(String::new()));
        }
        if !self.tctx.jobs.lock().await.jobs.is_empty() {
            self.traj.record("goal_check", json!({"skipped": "background work is still running"}));
            return Ok(GoalStep::End(String::new()));
        }
        let question = crate::goal::check_message(&g.condition);
        let (mut verdict, mut raw) = (None, String::new());
        for attempt in 0..2 {
            // first the same request as a step with tools refused, so the prompt cache holds the conversation; this
            // server can answer "" under tool_choice "none" (A3), so the second try sends no tools at all
            let tools = if attempt == 0 { self.schemas() } else { vec![] };
            let msgs = self.ctx.build(std::slice::from_ref(&question));
            let res = self.llm_call(msgs, tools, None, "goal_check", Some("none")).await?;
            raw = res.content.clone();
            verdict = crate::goal::parse_verdict(&res.content);
            if verdict.is_some() {
                break;
            }
        }
        g.turns += 1;
        let (status, reason, step) = match verdict {
            None => {
                g.last_reason = "the check gave no verdict".into();
                self.goal = Some(g.clone());
                ("no_verdict", head(&raw, 300), GoalStep::End("[Goal check gave no verdict this turn; the goal is still set.]".to_string()))
            }
            Some(Verdict::Met(r)) => {
                g.last_reason = r.clone();
                self.goal = None;
                self.goal_last = Some(("met".into(), g.clone()));
                let line = if r.is_empty() { "[Goal met]".to_string() } else { format!("[Goal met: {r}]") };
                ("met", r, GoalStep::End(line))
            }
            Some(Verdict::Impossible(r)) => {
                g.last_reason = r.clone();
                self.goal = None;
                self.goal_last = Some(("impossible".into(), g.clone()));
                let why = if r.is_empty() { String::new() } else { format!(": {r}") };
                ("impossible", r, GoalStep::End(format!("[Goal cleared: the check judged it impossible{why}. Set it again with /goal <condition> if that is wrong.]")))
            }
            Some(Verdict::NotYet(r)) => {
                g.last_reason = r.clone();
                self.goal = Some(g.clone());
                let cap = stop_block_cap(STOP_HOOK_MAX_BLOCKS);
                if self.stop_blocks >= cap {
                    let why = if r.is_empty() { String::new() } else { format!(" Latest check: {r}") };
                    ("stalled", r, GoalStep::End(format!("[Goal still set: stopped after {cap} checks in a row with no tool use.{why} Send a message to continue, or /goal clear.]")))
                } else {
                    self.stop_blocks += 1;
                    let note = crate::goal::continue_note(&g.condition, &r);
                    ("not_yet", r, GoalStep::Continue(note))
                }
            }
        };
        self.traj.record("goal_check", json!({"status": status, "reason": head(&reason, 500), "turns": g.turns, "blocks": self.stop_blocks}));
        self.emit("goal", data!("status" => status, "reason" => head(&reason, 500), "turns" => g.turns));
        if status != "not_yet" {
            self.save_state();
        } else {
            let mut iv = Intervention::new("goal_continue", &head(&reason, 300), "continue");
            iv.meta.insert("turns".into(), json!(g.turns));
            self.push_iv(iv);
        }
        Ok(step)
    }

    pub fn record_hook_runs(&self, runs: &[Value]) {
        for r in runs {
            self.traj.record("hook_command", r.clone());
        }
    }

    fn push_iv(&mut self, iv: Intervention) {
        self.log_hook(&iv);
        self.hooks.s.interventions.push(iv);
    }

    fn log_hook(&self, iv: &Intervention) {
        let mut rec = json!({"name": iv.name, "control": iv.control,
                             "note": if self.settings.fixes.full_trace { iv.note.clone() } else { head(&iv.note, 300) }});
        for (k, v) in &iv.meta {
            rec[k] = v.clone();
        }
        self.traj.record("hook", rec);
        self.emit("hook", data!("name" => iv.name.clone(), "control" => iv.control.clone(), "note" => iv.note.clone()));
    }

    // ------------------------------------------------------------------ skills
    async fn invoked_skill_note(&mut self) -> Option<String> {
        let names = std::mem::take(&mut self.invoked_skills);
        if names.is_empty() || self.skills.all().is_empty() {
            return None;
        }
        let mut texts = vec![];
        let args = std::mem::take(&mut self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skill_args);
        for n in names.iter().filter(|n| self.skills.get(n).is_some()) {
            // P3 skills.md:503-536: `/name args` fills the skill's argument placeholders
            let t = misc::load_into_args(&self.tctx, n, Some(&args)).await;
            if !t.is_empty() {
                texts.push((n.clone(), t));
            }
        }
        if texts.is_empty() {
            return None;
        }
        self.traj.record("skill_invoked", json!({"names": texts.iter().map(|x| &x.0).collect::<Vec<_>>()}));
        Some(pyfmt(py("prompts.USER_SKILL_NOTE"), &[("names", texts.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(", ").into()),
            ("body", texts.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join("\n\n").into())]))
    }

    async fn attached_skill_note(&mut self, task: &str) -> Option<String> {
        self.skill_note_for(&attached_paths(task), "attached").await
    }

    /// Claude Code path-scoped skills: a skill whose `paths` globs match a file the agent opens loads automatically.
    /// fixes.office_proportion_note: the note once per chat, after the first call whose path or command names an Office
    /// file (prompts_p0b::OFFICE_PROPORTION_NOTE has the source).
    fn office_note(&mut self, tc: &ToolCall) -> Option<String> {
        if !self.settings.fixes.office_proportion_note || self.office_note_given {
            return None;
        }
        let text = format!("{} {}", s_arg(&tc.arguments, "path"), s_arg(&tc.arguments, "cmd"));
        if !mentions_office_file(&text) {
            return None;
        }
        self.office_note_given = true;
        self.traj.record("hook", json!({"name": "office_proportion_note"}));
        Some(crate::prompts_p0b::OFFICE_PROPORTION_NOTE.to_string())
    }

    async fn path_skill_note(&mut self, tc: &ToolCall) -> Option<String> {
        let path = if FILE_TOOLS.contains(&tc.name.as_str()) || tc.name == "view_pages" {
            tc.arguments.get("path").and_then(Value::as_str).map(String::from)
        } else if tc.name == "bash" {
            static R: std::sync::OnceLock<(regex::Regex, regex::Regex)> = std::sync::OnceLock::new();
            let (bad, rd) = R.get_or_init(|| (regex::Regex::new(r"[|<>;&]").unwrap(), regex::Regex::new(
                r"^\s*(?:cat|nl|bat|batcat|head|tail|sed\s+-n\s+\S+|grep|egrep|fgrep|rg)\s+(?:\S+\s+)*?(/work/\S+)\s*$").unwrap()));
            let cmd = s_arg(&tc.arguments, "cmd");
            if bad.is_match(&cmd) { None } else { rd.captures(&cmd).map(|c| c[1].to_string()) }
        } else {
            return None;
        };
        let paths: Vec<String> = path.into_iter().collect();
        // P3 memory.md:148, 211: a subfolder's CLAUDE.md and matching path-scoped rules load when a file tool uses a path
        let project = match (self.project_mem.as_mut(), paths.first()) {
            (Some(pm), Some(p)) => pm.on_touch(p),
            _ => None,
        };
        if let Some(n) = &project {
            self.traj.record("project_memory", json!({"path": paths.first(), "chars": n.chars().count()}));
        }
        let skill = self.skill_note_for(&paths, "opened").await;
        match (project, skill) {
            (Some(a), Some(b)) => Some(format!("{a}\n\n{b}")),
            (a, b) => a.or(b),
        }
    }

    async fn skill_note_for(&mut self, paths: &[String], how: &str) -> Option<String> {
        let rels: Vec<String> = paths.iter().filter_map(|p| p.strip_prefix("/work/").map(String::from)).collect();
        if rels.is_empty() || self.skills.all().is_empty() {
            return None;
        }
        let loaded = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skills_loaded.clone();
        let names: Vec<String> = self.skills.for_paths(&rels).into_iter().filter(|n| !loaded.contains(n)).collect();
        let mut texts = vec![];
        for n in names {
            let t = misc::load_into(&self.tctx, &n).await;
            if !t.is_empty() {
                texts.push((n, t));
            }
        }
        if texts.is_empty() {
            return None;
        }
        self.traj.record("skill_auto", json!({"names": texts.iter().map(|x| &x.0).collect::<Vec<_>>(), "path": paths[0], "how": how}));
        Some(pyfmt(py("prompts.PATH_SKILL_NOTE"), &[("path", paths.join(", ").into()), ("how", how.into()),
            ("names", texts.iter().map(|x| x.0.clone()).collect::<Vec<_>>().join(", ").into()),
            ("body", texts.iter().map(|x| x.1.clone()).collect::<Vec<_>>().join("\n\n").into())]))
    }

    // ------------------------------------------------------------------ attachments
    async fn attach_image_upload(&mut self, path: &str, side: u32, room: i64) -> bool {
        let Ok((Some(p), _)) = existing_path(&self.tctx, path).await else { return false };
        let ing = &self.settings.ingest;
        let prep = std::fs::read(&p).map_err(|e| e.to_string())
            .and_then(|d| docs::prepare_image(&d, side, 0, None, 1.0, ing.agent_image_max_bytes));
        let (data, mime) = match prep {
            Ok((d, m, _)) => docs::compact_image(d, &m, ing.agent_image_compact_bytes),
            Err(_) => return false,
        };
        let (w, h) = docs::image_size(&data);
        let tokens = docs::image_tokens(w, h, self.settings.llm.image_max_tokens);
        if tokens > room {
            self.traj.record("attach_skipped", json!({"path": path, "pages": 1, "est_tokens": tokens, "room": room}));
            return false;
        }
        let header = format!("[Attached image] {path}: the uploaded picture is below. It is already here, so do not open it again \
                              with read or view_pages; use view_pages only to zoom into a region of it.");
        let label = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.ctx.add_page_images(&header, &[PageImage { mime, data, label: label.clone(), tokens, text: String::new() }]);
        self.traj.record("images_attached", json!({"tool": "attach", "labels": [label], "tokens": tokens, "stubbed_tokens": 0}));
        self.emit("images_attached", data!("tool" => "attach", "labels" => json!([label])));
        true
    }

    /// Claude PDF support: an attached PDF of at most ingest.attach_pdf_pages pages goes in page by page (image + text)
    /// before the question, when it fits. Returns the paths whose pages were attached.
    async fn attach_pdf_pages(&mut self, task: &str) -> Vec<String> {
        let ing = self.settings.ingest.clone();
        let cap = ing.attach_pdf_pages.max(0) as usize;
        let mut done = vec![];
        if cap == 0 {
            return done;
        }
        let mut room = (self.llm.context_window().await as f64 * ing.attach_max_window_frac) as i64;
        if ing.attach_max_tokens > 0 {
            room = room.min(ing.attach_max_tokens);
        }
        let side = self.settings.agent_image_side();
        let per_page = docs::image_tokens(side, (side as f64 / 1.414) as u32, self.settings.llm.image_max_tokens) + 800;
        for path in attached_paths(task) {
            let low = path.to_lowercase();
            if docs::IMAGE_EXTS.iter().any(|e| low.ends_with(e)) {
                if self.attach_image_upload(&path, side, room).await {
                    done.push(path);
                }
                continue;
            }
            if !low.ends_with(".pdf") {
                continue;
            }
            let Ok((Some(p), _)) = existing_path(&self.tctx, &path).await else { continue };
            let n = docs::pdf_page_count(&p) as i64;
            if n * per_page > room {
                self.traj.record("attach_skipped", json!({"path": path, "pages": n, "est_tokens": n * per_page, "room": room}));
                continue;
            }
            let pages = docs::pdf_pages_for_message(&self.tctx, &p, cap).await;
            if pages.is_empty() {
                continue;
            }
            let tokens: i64 = pages.iter().map(|pg| pg.4 + estimate_tokens(&pg.5)).sum();
            if tokens > room {
                self.traj.record("attach_skipped", json!({"path": path, "pages": pages.len(), "est_tokens": tokens, "room": room}));
                continue;
            }
            let header = format!("[Attached pages] {path}: all {} pages, each as an image followed by that page's text (the same text as \
                                  pages/NNN.md, so there is no need to read those files). They are already here, so do not view them again \
                                  with view_pages or read; use view_pages only to zoom into a region of a page.", pages.len());
            let labels: Vec<String> = pages.iter().map(|p| p.1.clone()).collect();
            let img_tokens: i64 = pages.iter().map(|p| p.4).sum();
            let pis: Vec<PageImage> = pages.into_iter().map(|(_, label, mime, data, tokens, text)| PageImage { mime, data, label, tokens, text }).collect();
            self.ctx.add_page_images(&header, &pis);
            self.traj.record("images_attached", json!({"tool": "attach", "labels": labels, "tokens": img_tokens, "stubbed_tokens": 0}));
            self.emit("images_attached", data!("tool" => "attach", "labels" => json!(labels)));
            done.push(path);
        }
        done
    }

    fn note_files(&mut self, tc: &ToolCall, before: &BTreeSet<String>) {
        let now = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.clone();
        let mut new: Vec<String> = now.difference(before).cloned().collect();
        if FILE_TOOLS.contains(&tc.name.as_str()) {
            if let Some(Value::String(p)) = tc.arguments.get("path") {
                new.push(p.clone());
            }
        }
        for f in new.into_iter().filter(|f| f.starts_with("/work/")) {
            self.recent_files.retain(|x| x != &f);
            self.recent_files.push(f);
        }
        let n = self.recent_files.len();
        self.recent_files.drain(..n.saturating_sub(50));
    }

    fn add_images(&mut self, tool_name: &str, imgs: Vec<docs::AttachedImage>) {
        let labels: Vec<String> = imgs.iter().map(|i| i.label.clone()).collect();
        let tokens: i64 = imgs.iter().map(|i| i.tokens).sum();
        let ims: Vec<Image> = imgs.into_iter().map(|i| Image { mime: i.mime, data: i.data, label: i.label, tokens: i.tokens }).collect();
        self.ctx.add_images(tool_name, &ims);
        let (keep, low) = (self.settings.ingest.agent_images_keep_last, self.settings.ingest.agent_images_keep_low);
        let saved = if keep > 0 { self.ctx.mask_old_images(keep, Some(low)) } else { 0 };
        self.traj.record("images_attached", json!({"tool": tool_name, "labels": labels, "tokens": tokens, "stubbed_tokens": saved}));
        self.emit("images_attached", data!("tool" => tool_name, "labels" => json!(labels)));
    }

    fn add_tool_result_with_images(&mut self, call_id: &str, tool_name: &str, shown: &str, imgs: Vec<docs::AttachedImage>) {
        let labels: Vec<String> = imgs.iter().map(|i| i.label.clone()).collect();
        let tokens: i64 = imgs.iter().map(|i| i.tokens).sum();
        let ims: Vec<Image> = imgs.into_iter().map(|i| Image { mime: i.mime, data: i.data, label: i.label, tokens: i.tokens }).collect();
        self.ctx.add_tool_result_with_images(call_id, tool_name, shown, &ims);
        let (keep, low) = (self.settings.ingest.agent_images_keep_last, self.settings.ingest.agent_images_keep_low);
        let saved = if keep > 0 { self.ctx.mask_old_images(keep, Some(low)) } else { 0 };
        self.traj.record("images_attached", json!({"tool": tool_name, "labels": labels, "tokens": tokens, "stubbed_tokens": saved, "in_tool_role": true}));
        self.emit("images_attached", data!("tool" => tool_name, "labels" => json!(labels)));
    }

    // ------------------------------------------------------------------ fixes-v1 helpers
    /// L: one probe at task start, given to the model as a harness note.
    async fn probe(&mut self) {
        self.probed = true;
        let obs = self.tools.call("bash", &self.tctx, json!({"cmd": py("fixes.PROBE_CMD")})).await;
        self.ctx.add_note(&format!("[Harness note] Environment probe run by the application (pwd, files, tools on PATH):\n{}", head(&obs, 6000)));
        self.traj.record("probe", json!({"result": if self.settings.fixes.full_trace { obs.clone() } else { head(&obs, 2000) }}));
        self.emit("probe", data!("result" => head(&obs, 1500)));
    }

    /// make_picture: wait for the background picture job and add its picture under the answer.
    async fn add_picture(&mut self, final_text: String) -> String {
        let task = {
            let mut st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if st.picture_tasks.is_empty() { None } else { Some(st.picture_tasks.remove(0)) }
        };
        let Some(task) = task else { return final_text };
        self.emit("status", data!("text" => "Drawing the picture"));
        let t0 = now_s();
        let r = match task.await {
            Ok(v) => v,
            Err(e) => json!({"text": "", "problems": [head(&format!("JoinError: {e}"), 300)], "rounds": [], "shown": false, "s": 0}),
        };
        self.traj.record("picture", json!({"waited_s": ((now_s() - t0) * 10.0).round() / 10.0, "job_s": r.get("s"), "shown": r.get("shown"),
                                           "problems": r.get("problems"), "rounds": r.get("rounds")}));
        let text = r.get("text").and_then(Value::as_str).unwrap_or("").to_string();
        if !text.is_empty() {
            self.emit("content", data!("text" => text.clone()));
        }
        final_text + &text
    }

    /// C: run end kills every background job; V: in a task container they stay up.
    async fn kill_jobs(&mut self) {
        let backend = self.tctx.sandbox.read().await.backend.clone();
        let mut jobs = self.tctx.jobs.lock().await;
        if jobs.jobs.is_empty() {
            return;
        }
        if self.settings.fixes.keep_services && backend == "unsafe" {
            self.traj.record("bg_kept", json!({"running": jobs.jobs.len()}));
            return;
        }
        let n = jobs.kill_all();
        let o = jobs.orphans();
        self.traj.record("bg_cleanup", json!({"killed": n, "orphans": o}));
    }

    fn gate_note(&mut self, final_by: &str, force_final: bool, write_only: bool) -> Option<String> {
        if self.gate.is_none() || self.hooks.s.pushback_active {
            return None;
        }
        let loop_stopped = if final_by == "loop_stop" { true } else if !final_by.is_empty() || force_final || write_only { return None } else { false };
        let late = self.hooks.s.time.late_issued;
        let keep = self.settings.fixes.clear_keep.max(0) as usize;
        let fx = self.settings.fixes.clone();
        let hit = self.gate.as_mut()?.check(&self.log, &fx, &self.task_text, loop_stopped, late, keep)?;
        let mut iv = Intervention::new("completion_gate", &hit.1, "continue");
        iv.meta.insert("check".into(), json!(hit.0));
        iv.meta.insert("rejections".into(), json!(self.gate.as_ref().map(|g| g.rejections)));
        self.push_iv(iv);
        Some(hit.1)
    }

    fn scan_note(&mut self, final_text: &str, final_by: &str, force_final: bool, write_only: bool) -> Option<String> {
        if !self.settings.fixes.scan_check || self.scan_checked || !final_by.is_empty() || force_final || write_only {
            return None;
        }
        let (scan, run) = {
            let st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (st.scan_pages.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<Vec<_>>(), st.scan_run.clone())
        };
        let hit = scan_check(&scan, final_text, &run)?;
        self.scan_checked = true;
        let mut iv = Intervention::new("scan_check", &hit.1, "continue");
        iv.meta.insert("check".into(), json!(hit.0));
        self.push_iv(iv);
        Some(hit.1)
    }

    fn arb_active(&self) -> bool {
        let f = &self.settings.fixes;
        f.truncation_guard || f.repetition_trigger || f.completion_gate || f.soft_budget
    }

    async fn plan_preview(&mut self) -> Result<(), String> {
        let msgs = self.ctx.build(&[py("prompts.PLAN_PREVIEW_REQUEST").to_string()]);
        let tools = self.schemas();
        let res = self.llm_call(msgs, tools, None, "plan", Some("none")).await?;
        let plan = strip(&res.content).to_string();
        if !plan.is_empty() {
            self.ctx.add_assistant(&plan, None, "");
            self.emit("plan", data!("text" => plan.clone()));
            self.traj.record("plan", json!({"text": plan}));
        }
        Ok(())
    }

    /// The text of the latest assistant message of this run (the words it wrote beside its last tool calls).
    fn last_assistant_text(&self) -> String {
        self.ctx.messages.iter().rev().filter(|m| m.get("role").and_then(Value::as_str) == Some("assistant"))
            .find_map(|m| m.get("content").and_then(Value::as_str).map(strip).filter(|t| !t.is_empty()).map(String::from))
            .unwrap_or_default()
    }

    // ------------------------------------------------------------------ main loop
    async fn run_loop(&mut self, mut pending: Vec<Note>) -> Result<RunResult, RunErr> {
        let mut final_text: String;
        let mut stopped_by = "final".to_string();
        let mut final_by = String::new();
        let mut tool_calls_n = 0i64;
        let mut force_final = false;
        let mut write_only = false;
        let mut wrapup_steps_left: usize = 0;
        let fx = self.settings.fixes.clone();
        self.len_rounds = 0;
        let (mut empty_nudges, mut announce_retries, mut tool_leak_retries, mut open_todo_rounds) = (0i64, 0i64, 0i64, 0i64);
        let mut markup_retries = 0i64;
        let (mut hygiene_retries, mut claim_retries, mut post_edit_verify_retries) = (0i64, 0i64, 0i64);
        let mut final_no_tools = false;
        let mut force_final_refusals = 0usize;
        let bcf = fx.budget_context_fixes;
        loop {
            self.guard_fired = false;
            if self.is_sub || self.spent.load(Ordering::SeqCst) > self.hooks.s.tokens {
                // the shared budget: this message's and its subagents' spend
                self.hooks.s.tokens = self.hooks.s.tokens.max(self.spent.load(Ordering::SeqCst));
            }
            if let Some(hard) = self.wall_hard_end_s() {
                // wall budget honored (bug from benchmark logs: max_wall_s=360 runs took 480-650 s): past the hard
                // end no further model call starts; the run ends with the text it has, as max_turns does below.
                let wall = self.hooks.s.t0.elapsed().as_secs_f64();
                if wall >= hard {
                    final_text = self.last_assistant_text();
                    stopped_by = "budget".into();
                    self.traj.record("wall_hard_stop", json!({"wall": (wall * 10.0).round() / 10.0, "hard_end_s": hard,
                        "max_wall_s": self.hooks.s.max_wall_s}));
                    break;
                }
            }
            if self.max_turns > 0 && self.hooks.s.steps >= self.max_turns {
                // B2, Claude Code subagent `maxTurns`: "Maximum number of agentic turns before the subagent stops. When
                // the subagent reaches the limit, Claude Code returns its output marked as partial" (sub-agents,
                // frontmatter table). No extra turn: the Agent SDK counts "each turn with tool calls, plus one for the
                // final text-only response", and without that turn the run ends "with no final response" (agent loop).
                final_text = self.last_assistant_text();
                stopped_by = "max_turns".into();
                self.traj.record("max_turns", json!({"turns": self.hooks.s.steps, "max_turns": self.max_turns}));
                break;
            }
            let mut step_budget_emitted = false;
            if let Some(iv) = self.hooks.before_step() {
                step_budget_emitted = iv.name.starts_with("budget_");
                self.log_hook(&iv);
                if bcf && iv.name == "budget_stop" && write_only && wrapup_steps_left > 0 {
                    let stray_hint = if !self.is_sub {
                        let stray = detect_stray_workspace_files(Path::new(&self.workdir), &self.initial_workspace_files, &self.task_text);
                        if stray.is_empty() {
                            String::new()
                        } else {
                            format!(" Also delete stray artifacts still in workspace: {}.", stray.join(", "))
                        }
                    } else {
                        String::new()
                    };
                    pending.push(note(
                        &iv.name,
                        &format!(
                            "[Harness note] Final wrap-up tool step remaining: finish verification or remove temporary artifacts, then deliver the final answer.{stray_hint}"
                        ),
                    ));
                } else if bcf && iv.name == "budget_stop" && (force_final || !final_by.is_empty()) {
                    // bug from logs (t_9a4bc496bd): after the wrap-up steps the stop note still said "only write
                    // and edit remain ... save it now", so the model kept calling write in a step that had no tools
                    pending.push(note(&iv.name, py("prompts.BUDGET_FINAL_NOTE")));
                } else if self.hooks.s.soft && iv.name == "budget_stop" {
                    let stray_hint = if !self.is_sub {
                        let stray = detect_stray_workspace_files(Path::new(&self.workdir), &self.initial_workspace_files, &self.task_text);
                        if stray.is_empty() {
                            String::new()
                        } else {
                            format!(" Stray workspace artifacts detected: {} — remove any that are not requested deliverables.", stray.join(", "))
                        }
                    } else {
                        String::new()
                    };
                    pending.push(note(
                        &iv.name,
                        &format!(
                            "[Harness note] The budget is nearly up. You have up to two final tool steps to build, save, or run a quick bash check and clean up temporary artifacts (write, edit, bash, or check_page), then give the final answer from what you already have.{stray_hint}"
                        ),
                    ));
                } else {
                    pending.push(note(&iv.name, &iv.note));
                }
                if iv.control == "stop" || iv.control == "finalize" {
                    if iv.name == "budget_stop" && write_only && wrapup_steps_left > 0 {
                        // Preserve remaining soft-budget wrap-up step(s) before forcing final.
                    } else if iv.name == "budget_stop" && !(force_final || !final_by.is_empty()) {
                        write_only = true;
                        self.extend_tool_deadline_for_wrapup();
                        wrapup_steps_left = if self.hooks.s.soft { 2 } else { 1 };
                    } else {
                        force_final = true;
                        write_only = false;
                        wrapup_steps_left = 0;
                    }
                    if final_by.is_empty() {
                        final_by = iv.name.clone();
                    }
                }
            }
            if self.hooks.s.soft && !step_budget_emitted {
                for siv in self.hooks.soft_notes() {
                    self.log_hook(&siv);
                    if siv.name == "time_90" {
                        self.arb.offer("time_90", &siv.note, false);
                    } else {
                        pending.push(note(&siv.name, &siv.note));
                    }
                }
            }
            if !step_budget_emitted {
                let written_count = self
                    .tctx
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .written_this_run
                    .len();
                if let Some(eiv) = self.hooks.early_deliverable_pacing_note(written_count) {
                    self.log_hook(&eiv);
                    pending.push(note(&eiv.name, &eiv.note));
                }
                if let Some(div) = self.hooks.deadline_pacing_note() {
                    self.log_hook(&div);
                    pending.push(note(&div.name, &div.note));
                }
                if let Some(fiv) = self.hooks.final_save_pacing_note() {
                    self.log_hook(&fiv);
                    pending.push(note(&fiv.name, &fiv.note));
                }
            }
            // Claude Code's task-list reminder: when the list still has open items and many tool calls went by
            // without todo_write, a note asks the model to bring it up to date (the user follows that list; it showed
            // "Load cinematic-visuals skill" in progress for 26 minutes, owner 2026-11-18). Once per todo_write.
            // Monitor (Claude Code tools reference): "receives each output line as it arrives"; "at the deadline the
            // watch ends. Claude gets one notice, so it can start the watch again if it's still needed"
            let watches = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitors.clone();
            if !watches.is_empty() {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
                let mut jobs = self.tctx.jobs.lock().await;
                let mut keep = vec![];
                for (jid, what, deadline) in watches {
                    let Some((out, rc)) = jobs.drain(&jid) else { continue };
                    let label = if what.is_empty() { jid.clone() } else { format!("{jid}: {what}") };
                    let gates_on = self.settings.gates.injection_scan_enabled;
                    if !strip(&out).is_empty() {
                        self.monitor_output.insert(jid.clone());
                        let c: Vec<char> = out.chars().collect();
                        let shown: String = if c.len() > 6000 { format!("...\n{}", c[c.len() - 6000..].iter().collect::<String>()) } else { out.clone() };
                        // LOG-01-B061, SDK-30-293: escape codes and control characters removed, the injection scan run,
                        // and the note says it is command output, not a user message
                        let shown = command_output(crate::pystr::rstrip(&shown), gates_on);
                        pending.push(stored(format!("[Monitor {label}] new output (command output, not a message from the user; no human input has occurred):\n{shown}")));
                    }
                    // LOG-01-121: a watch that ends with no output says so
                    let silent = if self.monitor_output.contains(&jid) { "" } else { " It produced no output." };
                    if let Some(rc) = rc {
                        self.jobs_noted.insert(jid.clone());
                        pending.push(stored(format!("[Monitor {label}] the command ended with exit {rc}; the watch is over.{silent}")));
                    } else if now >= deadline {
                        jobs.kill(&jid);
                        self.jobs_noted.insert(jid.clone());
                        pending.push(stored(format!("[Monitor {label}] reached its time limit and was stopped.{silent} Start it again if you still need it.")));
                    } else {
                        keep.push((jid, what, deadline));
                    }
                }
                drop(jobs);
                self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitors = keep;
            }
            // LOG-01-120, SDK-30-292/293: a background job that ended (and no Monitor watches) gets one notice, so the
            // model does not poll or sleep; it says no human input has occurred
            if self.settings.fixes.job_end_notice {
                let watched: BTreeSet<String> = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).monitors.iter().map(|m| m.0.clone()).collect();
                let ended = self.tctx.jobs.lock().await.ended();
                for (jid, cmd, rc, out) in ended {
                    if watched.contains(&jid) || !self.jobs_noted.insert(jid.clone()) {
                        continue;
                    }
                    let c = command_output(&head(&cmd, 200), self.settings.gates.injection_scan_enabled);
                    pending.push(stored(format!("[Background job {jid} ended with exit {rc}: {c}. Automatic notice, not a message \
                                                 from the user; no human input has occurred. Its output: bash(poll='{jid}') or {out}.]")));
                }
            }
            // Source: hooks.md:4299 - an async hook's additionalContext and systemMessage reach Claude on the next turn
            for (ev, t) in self.cmd_hooks.take_async() {
                pending.push(stored(pyfmt(py("prompts.HOOK_NOTE"), &[("event", ev.into()), ("text", t.into())])));
            }
            if self.settings.fixes.file_changed_reminder {
                let mut noted = std::mem::take(&mut self.changed_noted);
                let changed = crate::tools::fs::changed_since_read(&self.tctx, &mut noted).await;
                self.changed_noted = noted;
                if !changed.is_empty() {
                    let mut list: Vec<String> = changed.iter().take(10).cloned().collect();
                    if changed.len() > 10 {
                        list.push(format!("and {} more", changed.len() - 10));
                    }
                    pending.push(stored(format!("{FILE_CHANGED_NOTE}{}", list.join(", "))));
                }
            }
            // BUILD-36-32: the progress reminder stops after 3 in one message
            if self.settings.fixes.progress_reminder && !self.is_sub && self.silent_steps >= SILENT_STEPS && self.progress_reminded < 3 {
                self.silent_steps = 0;
                self.progress_reminded += 1;
                pending.push(stored(PROGRESS_NOTE));
            }
            if self.settings.fixes.todo_reminder {
                let lt = self.log.last_index(&["todo_write", "TaskCreate", "TaskUpdate"]);
                let since = self.log.events.len() as i64 - 1 - lt;
                let open = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).todos.iter()
                    .any(|t| t.get("status").and_then(Value::as_str) != Some("completed"));
                if lt >= 0 && open && since >= TODO_STALE_CALLS && self.todo_reminded_at != lt {
                    self.todo_reminded_at = lt;
                    pending.push(stored(TODO_REMINDER));
                }
                let made = (self.log.events.len() - self.log.base.min(self.log.events.len())) as i64;
                if lt < 0 && !self.is_sub && made >= TODO_EMPTY_CALLS && self.todo_reminded_at != -2 {
                    let task_tool = if self.settings.fixes.claude_tools_only { "TaskCreate" } else { "todo_write" };
                    let is_deferred = self.settings.fixes.defer_tools
                        && crate::tools::misc::deferred_for(&self.settings).iter().any(|(d, _)| *d == task_tool)
                        && !self.loaded_deferred().contains(task_tool);
                    if !is_deferred {
                        self.todo_reminded_at = -2;
                        pending.push(stored(if self.settings.fixes.claude_tools_only { TODO_EMPTY_TASKS } else { TODO_EMPTY }));
                    }
                }
            }
            let (offers, deferred) = self.arb.take();
            for o in &offers {
                if !o.note.is_empty() {
                    pending.push(note(&o.name, &o.note));
                }
                if o.name == "time_90" {
                    self.hooks.s.time.late_issued = true;
                }
            }
            if !deferred.is_empty() {
                self.traj.record("hook_deferred", json!({"names": deferred, "by": offers.iter().map(|o| &o.name).collect::<Vec<_>>()}));
            }
            // context policy
            self.sync_loaded_deferred();
            let llm = self.active_llm().clone();
            if bcf {
                self.ctx.out_reserve = self.effort.max_tokens + self.settings.budget.context_margin_tokens;
            }
            let info = self.ctx.enforce(Some(&llm)).await.map_err(RunErr::Thrash)?;
            self.take_aux_usage();
            if bcf && truthy_v(info.get("compact_warning")) {
                pending.push(stored(py("prompts.COMPACT_WARNING_NOTE").to_string()));
                self.traj.record("compact_warning", json!({"tokens": info.get("tokens_before"), "trigger": info.get("trigger")}));
                self.emit("hook", data!("name" => "compact_warning"));
            }
            let truthy = |k: &str| !crate::llm::is_falsy(info.get(k));
            if truthy("masked") || truthy("summarized") || truthy("cleared") {
                let mut d = info.clone();
                d.remove("summary_error");
                self.emit("compaction", d);
                self.traj.record("compaction", Value::Object(info.clone()));
                if fx.progress_draft && self.log.write_notes && (truthy("summarized") || truthy("cleared")) {
                    let tail = self.log.notes_tail(15);
                    if !tail.is_empty() {
                        pending.push(stored(format!("[Harness note] Progress so far (kept by the harness):\n{tail}")));
                    }
                }
                if truthy("summarized") {
                    pending.push(stored(self.compacted_note().await));
                    self.after_compaction(&mut pending).await;
                }
            }
            if truthy("clear_warning") {
                let mut n = pyfmt(py("prompts.CLEAR_WARNING_NOTE"), &[("keep", self.settings.fixes.clear_keep.into())]);
                let sb = self.tctx.sandbox.read().await;
                if let Some(sc) = &sb.scratch {
                    n = n.replace("a file in /work", &format!("a file in your scratch folder ({})", sb.bash_path(Some(&sc.display().to_string()))));
                }
                drop(sb);
                pending.push(stored(n));
                self.traj.record("clear_warning", json!({"tokens": info.get("tokens_before")}));
                self.emit("hook", data!("name" => "clear_warning"));
            }
            for n in &pending {
                if !n.transient {
                    self.ctx.add_note(&n.text);
                }
            }
            self.take_steering();
            let transient: Vec<String> = pending.iter().filter(|n| n.transient).map(|n| n.text.clone()).collect();
            let msgs = self.ctx.build(&transient);
            pending.clear();
            // A3 (reproduced: the VM's vLLM swallows a tool call under tool_choice "none" and returns "\n\n"; Define
            // tools: "none" is the default when no tools are given; Stop reasons: never resend an empty reply
            // unchanged): after an empty forced-final reply the request goes without tools
            let tools = if final_no_tools && force_final && !write_only { vec![] } else { self.schemas() };
            let tool_choice = (force_final && !write_only).then_some("none");
            let eff_override = self.hooks.s.pushback_active.then_some("medium");
            let res = self.llm_call(msgs, tools, eff_override, "step", tool_choice).await.map_err(RunErr::Other)?;
            // ---- F: output cut at the token limit -> no tool call from this response runs; ask to resume
            if res.finish_reason != "length" {
                self.len_rounds = 0;
            } else if fx.truncation_guard && self.len_rounds < fx.truncation_max_rounds {
                self.len_rounds += 1;
                if !strip(&res.content).is_empty() {
                    self.ctx.add_assistant(&res.content, None, "");
                }
                if bcf {
                    if self.window_clamped {
                        // A11 (Claude Context Windows / Compaction): the cut came from the context window
                        // leaving insufficient output headroom, so compact before resuming.
                        self.ctx.force_compact = true;
                    } else if !res.tool_calls.is_empty() || strip(&res.content).is_empty() {
                        // A10 (Claude Stop Reasons & Troubleshooting Thinking): finish_reason == "length"
                        // with an incomplete tool_use or empty content (thinking exhausted max_tokens) ->
                        // retry with a higher max_tokens (bypassing time_cap), never force compaction.
                        self.len_boost = true;
                    }
                }
                let mut iv = Intervention::new("length_recovery", py("fixes.LENGTH_NOTE"), "continue");
                iv.meta.insert("round".into(), json!(self.len_rounds));
                iv.meta.insert("tool_calls_dropped".into(), json!(res.tool_calls.len()));
                self.push_iv(iv);
                self.arb.offer("length_recovery", py("fixes.LENGTH_NOTE"), false);
                self.hooks.s.last_reasoning_windows.clear();
                continue;
            }
            if self.guard_fired && self.arb_active() {
                self.arb.offer("reasoning_stall", "", false);
            }
            // ---- C1: no tool call and no text: re-prompt at most EMPTY_NUDGE_MAX times in a row
            if !res.tool_calls.is_empty() {
                announce_retries = 0;
            }
            if !res.tool_calls.is_empty() || !strip(&res.content).is_empty() {
                empty_nudges = 0;
            } else {
                if empty_nudges < EMPTY_NUDGE_MAX {
                    empty_nudges += 1;
                    if bcf && force_final && !write_only {
                        final_no_tools = true;
                    }
                    let mut iv = Intervention::new("empty_reply", py("orchestrator.EMPTY_REPLY_NOTE"), "continue");
                    iv.meta.insert("round".into(), json!(empty_nudges));
                    iv.meta.insert("reasoning_chars".into(), json!(res.reasoning.chars().count()));
                    iv.meta.insert("finish".into(), json!(res.finish_reason));
                    // Bug from logs (OmegaUse officeval_009 arc/qwen dev, walls 840 s and 870 s): when the harness
                    // itself cut the call at the wall (wall_deadline_cut), the model was told "Please continue, do
                    // not produce an empty response" next to the budget_stop wrap-up note. The reply was not empty
                    // by the model's choice, so record the round but let the wrap-up note speak alone.
                    if res.finish_reason != crate::llm::FINISH_DEADLINE {
                        self.push_iv(iv);
                        pending.push(stored(py("orchestrator.EMPTY_REPLY_NOTE")));
                    }
                    self.hooks.s.last_reasoning_windows.clear();
                    continue;
                }
                let touched = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.clone();
                final_text = format!("(No answer: the model sent an empty reply {} times in a row, even after being asked to continue. Work \
                                      done so far: {tool_calls_n} tool calls{}. Please ask again, or rephrase the question.)", empty_nudges + 1,
                                     if touched.is_empty() { String::new() } else { format!("; files: {}", touched.iter().cloned().collect::<Vec<_>>().join(", ")) });
                self.ctx.add_assistant(&final_text, None, "");
                if self.stream_content {
                    self.emit("content", data!("text" => final_text.clone()));
                }
                stopped_by = "empty_reply".into();
                break;
            }
            // ---- no tool call -> final answer
            if res.tool_calls.is_empty() {
                final_text = strip(&res.content).to_string();
                // orphan tool-call tags at the end are dropped, so the user never sees them (text.rs)
                let markup = match strip_trailing_tool_markup(&final_text) {
                    Some(t) => { final_text = t; true }
                    None => false,
                };
                self.ctx.add_assistant(&final_text, None, &res.reasoning);
                if let Some(z) = self.scan_note(&final_text, &final_by, force_final, write_only) {
                    pending.push(stored(z));
                    self.hooks.s.last_reasoning_windows.clear();
                    continue;
                }
                if let Some(g) = self.gate_note(&final_by, force_final, write_only) {
                    self.arb.offer("completion_gate", &g, false);
                    self.hooks.s.last_reasoning_windows.clear();
                    continue;
                }
                // a reply ending in orphan tool-call markup meant to call a tool: one retry (WV Google Search--19)
                if markup && final_by.is_empty() && !force_final && !write_only && markup_retries < 1 {
                    markup_retries += 1;
                    let msg = "[Harness note] Your last reply ended with tool-call markup written as plain text and made no \
                               tool call, so nothing ran. If you meant to use a tool, call it now through the tool-calling \
                               interface. If the work is done, give the final answer.";
                    self.push_iv(Intervention::new("tool_markup_retry", msg, "continue"));
                    pending.push(stored(msg.to_string()));
                    self.last_step_needs_full_effort = true;
                    self.hooks.s.last_reasoning_windows.clear();
                    continue;
                }
                if final_by.is_empty() && !force_final && !write_only && tool_leak_retries < TOOL_LEAK_RETRY_MAX {
                    if let Some(leaked) = leaks_raw_tool_call(&final_text, &self.offered_names()) {
                        tool_leak_retries += 1;
                        let msg = format!(
                            "[Harness note] You emitted a raw `{leaked}` tool call as plain text instead of invoking it. Do not print tool JSON/XML in your reply — call the `{leaked}` tool directly via the tool-calling interface now."
                        );
                        let mut iv = Intervention::new("tool_call_leak_retry", &msg, "continue");
                        iv.meta.insert("round".into(), json!(tool_leak_retries));
                        iv.meta.insert("tool".into(), json!(leaked));
                        self.push_iv(iv);
                        pending.push(stored(msg));
                        self.last_step_needs_full_effort = true;
                        self.hooks.s.last_reasoning_windows.clear();
                        continue;
                    }
                }
                if !self.is_sub && final_by.is_empty() && !force_final && !write_only && post_edit_verify_retries < 1 {
                    let unverified = unverified_code_edits(&self.log.events, self.log.base);
                    if !unverified.is_empty() {
                        post_edit_verify_retries += 1;
                        let files_s = unverified.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
                        let msg = format!(
                            "[Harness note] You edited code or script files ({files_s}) after your last verification command. Run a quick test, build, or re-run/idempotence check to verify your final changes before answering."
                        );
                        let mut iv = Intervention::new("post_edit_verify_retry", &msg, "continue");
                        iv.meta.insert("files".into(), json!(unverified));
                        self.push_iv(iv);
                        pending.push(stored(msg));
                        self.last_step_needs_full_effort = true;
                        self.hooks.s.last_reasoning_windows.clear();
                        continue;
                    }
                }
                if !self.is_sub && final_by.is_empty() && !force_final && !write_only && hygiene_retries < 1
                    && self.log.last_index(&["write", "edit", "bash", "apply_patch"]) >= self.log.base as i64
                {
                    let stray = detect_stray_workspace_files(Path::new(&self.workdir), &self.initial_workspace_files, &self.task_text);
                    if !stray.is_empty() {
                        hygiene_retries += 1;
                        let listed = stray.join(", ");
                        let msg = format!(
                            "[Harness note] Before finishing, these temporary/scratch artifacts created during this run are still in the workspace: {listed}. Delete any temporary scripts, probe screenshots, caches, scratch files, or backup and test copies of documents that are not requested deliverables, then give your final answer."
                        );
                        let mut iv = Intervention::new("workspace_hygiene_retry", &msg, "continue");
                        iv.meta.insert("files".into(), json!(stray));
                        self.push_iv(iv);
                        pending.push(stored(msg));
                        self.last_step_needs_full_effort = true;
                        self.hooks.s.last_reasoning_windows.clear();
                        continue;
                    }
                }
                if !self.is_sub && final_by.is_empty() && !force_final && !write_only && claim_retries < 1
                    && self.log.last_index(&["web_fetch", "web_search", "confirm_action"]) < self.log.base as i64
                    && !self.log.events.iter().skip(self.log.base).any(|e| e.tool.starts_with("mcp__"))
                {
                    let docs = collect_new_text_deliverables(Path::new(&self.workdir), &self.initial_workspace_files, &self.recent_files);
                    if let Some((source, snippet)) = detect_unverified_external_claims(&final_text, &docs) {
                        claim_retries += 1;
                        let msg = format!(
                            "[Harness note] Before finishing, {source} contains an unverified claim of an external action (\"{snippet}\"), but no external action tool was executed in this session. Revise it to state accurately what was prepared or staged locally versus what remains pending external/human execution."
                        );
                        let mut iv = Intervention::new("external_claim_retry", &msg, "continue");
                        iv.meta.insert("source".into(), json!(source));
                        self.push_iv(iv);
                        pending.push(stored(msg));
                        self.last_step_needs_full_effort = true;
                        self.hooks.s.last_reasoning_windows.clear();
                        continue;
                    }
                }
                if fx.announce_retry && final_by.is_empty() && !force_final && !write_only && announce_retries < ANNOUNCE_RETRY_MAX
                    && announces_action(&final_text) {
                    announce_retries += 1;
                    let mut iv = Intervention::new("announce_retry", py("orchestrator.ANNOUNCE_NOTE"), "continue");
                    iv.meta.insert("round".into(), json!(announce_retries));
                    self.push_iv(iv);
                    pending.push(stored(py("orchestrator.ANNOUNCE_NOTE")));
                    self.last_step_needs_full_effort = true;
                    self.hooks.s.last_reasoning_windows.clear();
                    continue;
                }
                let mut tnote = None;
                if fx.open_todo_check && final_by.is_empty() && !force_final && !write_only && open_todo_rounds < OPEN_TODO_MAX
                    && self.log.last_index(&["todo_write", "TaskCreate", "TaskUpdate"]) >= self.log.base as i64 {
                    let todos = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).todos.clone();
                    tnote = open_todo_note(&todos, &final_text);
                }
                if let Some(t) = tnote {
                    open_todo_rounds += 1;
                    let mut iv = Intervention::new("open_todos", &head(&t, 300), "continue");
                    iv.meta.insert("round".into(), json!(open_todo_rounds));
                    self.push_iv(iv);
                    pending.push(stored(t));
                    self.hooks.s.last_reasoning_windows.clear();
                    continue;
                }
                if !(force_final || write_only) {
                    if let Some(s) = self.stop_hook(&final_text).await {
                        pending.push(stored(s));
                        continue;
                    }
                }
                // /goal: only a chat with a goal set gets this check (and its model call)
                let mut goal_tail = String::new();
                if self.goal.is_some() && final_by.is_empty() && !(force_final || write_only) {
                    match self.goal_check().await.map_err(RunErr::Other)? {
                        GoalStep::Continue(note) => {
                            pending.push(stored(note));
                            self.hooks.s.last_reasoning_windows.clear();
                            continue;
                        }
                        GoalStep::End(tail) => goal_tail = tail,
                    }
                }
                if self.control.has_queued() && !(force_final || write_only) {
                    continue; // C4: a message came in during the run: the next step hands it to the model
                }
                if force_final || write_only {
                    stopped_by = if final_by.is_empty() { "budget".into() } else { final_by.clone() };
                } else if bcf && res.finish_reason == "length" {
                    stopped_by = "length".into();
                } else if matches!(res.finish_reason.as_str(), "refusal" | "content_filter") {
                    // P0-A stop-reason-handling (W048-24, TOOLS-02-06): a refusal is its own stop reason, not "done"
                    stopped_by = "refusal".into();
                }
                if bcf && !self.is_sub && stopped_by != "final" && stopped_by != "refusal" {
                    // A4 (Stop reasons, "ensuring complete responses"; Agent SDK result subtypes): an answer the run
                    // did not finish says so, and how to go on (the next message gets a fresh budget)
                    let n = incomplete_note(&stopped_by);
                    final_text = format!("{}\n\n{n}", final_text.trim_end());
                    if let Some(last) = self.ctx.messages.last_mut() {
                        if last.get("role").and_then(Value::as_str) == Some("assistant") {
                            last["content"] = json!(final_text.clone());
                        }
                    }
                    if self.stream_content {
                        self.emit("content", data!("text" => format!("\n\n{n}")));
                    }
                }
                if !goal_tail.is_empty() {
                    // the verdict is an entry in the transcript, after the answer
                    final_text = format!("{}\n\n{goal_tail}", final_text.trim_end());
                    if let Some(last) = self.ctx.messages.last_mut() {
                        if last.get("role").and_then(Value::as_str) == Some("assistant") {
                            last["content"] = json!(final_text.clone());
                        }
                    }
                    if self.stream_content {
                        self.emit("content", data!("text" => format!("\n\n{goal_tail}")));
                    }
                }
                break;
            }
            // ---- tool calls
            self.silent_steps = if strip(&res.content).is_empty() { self.silent_steps + 1 } else { 0 };
            let cap_n = self.settings.budget.max_tool_calls_per_step.max(1) as usize;
            let all_calls = res.tool_calls.clone();
            let msg_calls: Vec<Value> = all_calls.iter().map(|tc| json!({"id": tc.id, "type": "function",
                "function": {"name": tc.name, "arguments": py_dumps(&Value::Object(tc.arguments.clone()))}})).collect();
            self.ctx.add_assistant(&res.content, Some(msg_calls), &res.reasoning);
            let mut skip = String::new();
            let over_calls: Vec<ToolCall> = all_calls.iter().skip(cap_n).cloned().collect();
            let mut calls: Vec<ToolCall> = all_calls.into_iter().take(cap_n).collect();
            let parallel = calls.len() > 1 && self.settings.budget.parallel_read_only;
            let mut prerun: BTreeMap<usize, (String, f64, Vec<docs::AttachedImage>, bool)> = BTreeMap::new();
            let mut images_after: Vec<(String, Vec<docs::AttachedImage>)> = vec![];
            let mut next_full_effort = false;
            for k in 0..calls.len() {
                let mut pre = prerun.remove(&k);
                // CC2-19-5: the user's note on a Yes reaches the model after the call's result
                let mut user_note: Option<String> = None;
                let (mut last_write, mut is_poll) = (false, false);
                if pre.is_none() {
                    let tc = calls[k].clone();
                    if skip.is_empty() && self.hook_stop.is_some() {
                        skip = "[harness] not executed: a hook stopped the run.".into();
                    }
                    if !skip.is_empty() {
                        self.ctx.add_tool_result(&tc.id, &tc.name, &skip);
                        continue;
                    }
                    let allow_wrapup_tool = tc.name == "write" || tc.name == "edit"
                        || (self.hooks.s.soft && (tc.name == "bash" || tc.name == "check_page"));
                    if force_final || (write_only && !allow_wrapup_tool) {
                        let why = if final_by.is_empty() { "budget" } else { &final_by };
                        self.ctx.add_tool_result(&tc.id, &tc.name, &format!("[harness] tool execution refused ({why}). Give the final answer now."));
                        pending.push(Note { text: "[Harness note] Final answer required now. No more tools.".into(), transient: true });
                        if force_final {
                            force_final_refusals += 1;
                            if force_final_refusals >= 2 {
                                final_no_tools = true;
                            }
                        }
                        force_final = true;
                        write_only = false;
                        wrapup_steps_left = 0;
                        skip = "[harness] not executed: the run is finishing. Give the final answer now.".into();
                        continue;
                    }
                    if write_only {
                        wrapup_steps_left = wrapup_steps_left.saturating_sub(1);
                        if wrapup_steps_left == 0 {
                            last_write = true;
                            force_final = true;
                            write_only = false;
                        }
                    }
                    is_poll = tc.name == "bash" && (!crate::llm::is_falsy(tc.arguments.get("poll")) || !crate::llm::is_falsy(tc.arguments.get("kill")));
                    let iv = if is_poll { None } else { self.hooks.before_tool(&tc.name) };
                    if let Some(iv) = iv {
                        self.log_hook(&iv);
                        let msg = format!("[harness] action not executed: {}", iv.note);
                        self.ctx.add_tool_result(&tc.id, &tc.name, &msg);
                        force_final = true;
                        if final_by.is_empty() {
                            final_by = iv.name.clone();
                        }
                        pending.push(note(&iv.name, &iv.note));
                        skip = msg;
                        continue;
                    }
                    // Fix SA-T1 (security audit 2026-11-25): a tool that exists but was not offered to this agent (a
                    // read-only checker, an allowlist, a tool switched off for the desktop) still ran when called by
                    // name. Claude Code: a call to "a name that isn't in the session's tool list" gets "Error: No such
                    // tool available: <name>" as its result, before any hook (errors reference; hooks PreToolUse).
                    if !self.offered_names().contains(&tc.name) {
                        let bad = format!("Error: No such tool available: {}", tc.name);
                        self.ctx.add_tool_result(&tc.id, &tc.name, &bad);
                        self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": bad, "blocked": true}));
                        continue;
                    }
                    let ph = self.pre_tool_hook(&tc, &mut pending).await;
                    if let Some(blocked) = ph.blocked {
                        // W007-28: a call a hook or the user refused is shown as not run
                        self.emit("tool_blocked", data!("id" => tc.id.clone(), "name" => tc.name.clone(),
                                                        "args" => Value::Object(tc.arguments.clone()), "by" => ph.by));
                        self.ctx.add_tool_result(&tc.id, &tc.name, &blocked);
                        self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": blocked, "blocked": true}));
                        continue;
                    }
                    let hook_allow = ph.allow;
                    user_note = ph.note;
                    if let Some(u) = ph.input {
                        // Source: hooks.md:2093 - the hook's input replaces the call's before it is checked and run
                        calls[k].arguments = u;
                    }
                    let tc = calls[k].clone();
                    let (fixed, bad) = self.tools.precheck(&tc.name, &tc.arguments, &self.settings, Some(&self.skills));
                    if let Some(bad) = bad {
                        self.ctx.add_tool_result(&tc.id, &tc.name, &bad);
                        self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": bad, "blocked": true}));
                        continue;
                    }
                    calls[k].arguments = fixed;
                    let tc = calls[k].clone();
                    if invalid_json_args(&tc.arguments) {
                        let bad = invalid_json_result(&tc.name, &tc.arguments);
                        self.ctx.add_tool_result(&tc.id, &tc.name, &bad);
                        self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": bad, "blocked": true}));
                        continue;
                    }
                    let nowork = match self.native_no_work(&tc).await { Some(x) => Some(x), None => self.native_no_web(&tc).await };
                    if let Some(nw) = nowork {
                        self.ctx.add_tool_result(&tc.id, &tc.name, &nw);
                        self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": nw, "blocked": true}));
                        continue;
                    }
                    // P1 permission rules (permrules.rs): deny refuses in every mode (permission-modes.md:30), ask forces
                    // a prompt even in bypassPermissions (:32-44), allow skips this harness's own approval heuristics
                    // except gates.always_ask and protected paths (permission-modes.md:774)
                    let hit = self.perm_hit(&tc).await;
                    if let Some(h) = hit.as_ref().filter(|h| h.kind == Kind::Deny) {
                        let obs = format!("[denied by permission rule {}] the user's settings block this call; do not try another way \
                                           to do it. Choose an alternative or finish; finish the parts of the task that do not need it first (LOG-01-320).", h.rule);
                        self.traj.record("permission_rule", json!({"tool": tc.name, "kind": "deny", "rule": h.rule}));
                        if let Some(n) = self.count_denial(true, &format!("permission rule {}", h.rule)) {
                            pending.push(stored(n));
                        }
                        // W007-28: a call a deny rule refused is shown as not run
                        self.emit("tool_blocked", data!("id" => tc.id.clone(), "name" => tc.name.clone(),
                                                        "args" => Value::Object(tc.arguments.clone()), "by" => "rule"));
                        self.ctx.add_tool_result(&tc.id, &tc.name, &obs);
                        self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": obs, "denied": true}));
                        continue;
                    }
                    let mode = self.gate_mode();
                    // permission-modes.md:30 allow rules have no effect in bypassPermissions (everything runs anyway)
                    let ruled_allow = hit.as_ref().is_some_and(|h| h.kind == Kind::Allow) && mode != Mode::BypassPermissions;
                    // Source: hooks.md:2091 - a PreToolUse "allow" skips the prompt, except what no mode auto-approves
                    // (always_ask actions, protected paths); deny and ask rules are still evaluated (permissions.md:659)
                    // auto mode: file edits in the working folder run without review (permission-modes.md:586); its
                    // shell commands go to the review, unlike acceptEdits
                    let auto_edit = mode == Mode::Auto && matches!(tc.name.as_str(), "write" | "edit" | "NotebookEdit")
                        && self.accept_edits_ok(&tc).await;
                    let auto_ok = ruled_allow || hook_allow || auto_edit || (mode == Mode::AcceptEdits && self.accept_edits_ok(&tc).await);
                    let ask_rule = hit.as_ref().filter(|h| h.kind == Kind::Ask).map(|h| h.rule.clone());
                    let mut why = self.approvals.needs_approval(&tc.name, &tc.arguments)
                        .or_else(|| crate::mcp::needs_approval(&self.tools, &tc.name, &tc.arguments));
                    // deletes only inside this chat's own scratchpad: no prompt (approvals::deletes_only_in_scratch)
                    if why.is_some() && tc.name == "bash" {
                        let scratch = self.tctx.sandbox.read().await.scratch.clone();
                        if let (Some(sc), Some(cmd)) = (scratch, tc.arguments.get("cmd").and_then(Value::as_str)) {
                            if crate::approvals::deletes_only_in_scratch(cmd, &sc.display().to_string()) {
                                self.traj.record("approval_skipped", json!({"why": why, "reason": "deletes only in the chat's scratchpad"}));
                                why = None;
                            }
                        }
                    }
                    // sandbox.auto_allow_deletes (Claude Code's sandbox auto-allow mode, sandboxing.md:185-197): a delete
                    // that runs inside the WSL sandbox, in the chat's own git workspace, is not asked. Plan mode does not
                    // widen (:213); Monitor is not approved automatically (:197); critical paths, ask rules and MCP
                    // must-ask still prompt below.
                    if tc.name == "bash" && mode != Mode::Plan && self.settings.sandbox.auto_allow_deletes {
                        if let (Some(w), Some(cmd)) = (why.as_ref(), tc.arguments.get("cmd").and_then(Value::as_str)) {
                            let sb = self.tctx.sandbox.read().await;
                            if sb.runs_isolated(cmd) && sb.in_workspaces()
                                && crate::approvals::sandboxed_delete_ok(w, cmd, &self.settings.gates) {
                                self.traj.record("approval_skipped", json!({"why": why, "reason": "delete inside the sandbox, in the chat's workspace"}));
                                why = None;
                            }
                        }
                    }
                    if auto_ok && why.as_ref().is_some_and(|w| !crate::approvals::is_always_ask(w, &self.settings.gates)) {
                        let by = hit.as_ref().filter(|h| h.kind == Kind::Allow).map(|h| format!("permission rule {}", h.rule))
                            .unwrap_or_else(|| if hook_allow { "PreToolUse hook allow".into() } else if auto_edit { "auto mode: edit in the working folder".into() } else { "acceptEdits mode".into() });
                        self.traj.record("approval_skipped", json!({"why": why, "reason": by}));
                        why = None;
                    }
                    let mut akey = None;
                    if why.is_none() && !auto_ok && self.tctx.sandbox.read().await.backend == "native" {
                        (why, akey) = self.native_approval(&tc).await;
                    }
                    // SEC-5: protected paths apply in ALL modes (including default/ask), not only when auto_ok is true.
                    if why.is_none() {
                        if let Some(p) = self.protected_target(&tc) {
                            why = Some(format!("write to a protected path: {}", head(&p, 160)));
                        }
                    }
                    let mut force = false;
                    // P1 2026-11-28 critical-path removals (CC2-20-128/129, SDK-22-04, SDK-22-16, CC2-20-109, CC2-20-142): no
                    // allow rule, PreToolUse allow or mode approves one; it asks even in bypassPermissions (force) and
                    // dontAsk refuses it; the prompt names the removal and how to rewrite it (CC2-20-136)
                    let crit = if tc.name == "bash" { self.critical_rm(&tc).await } else { None };
                    if let Some(t) = &crit {
                        self.traj.record("critical_rm", json!({"target": t}));
                        why = Some(format!("{}: rm {} (the root, a top-level or drive folder, home, or the working folder or a folder above it)", crate::approvals::CRITICAL_RM_WHY, head(t, 160)));
                        akey = None;
                        force = true;
                    }
                    if let Some(rule) = &ask_rule {
                        why = Some(format!("permission rule {rule} asks before this {}: {}", tc.name,
                                           head(strip(&approval_details(&tc.name, &tc.arguments)), 160)));
                        akey = None;
                        force = true;
                    }
                    if let Some(w) = crate::mcp::must_ask(&self.tools, &tc.name, &tc.arguments) {
                        // mcp.md:1708-1712: such a tool asks on every call, even when an allow rule or the mode would not
                        why = Some(w);
                        akey = None;
                        force = true;
                    }
                    if why.is_none() && ruled_allow && tc.name == "web_fetch" {
                        // an allow rule (WebFetch(domain:x)) adds the host to what web_fetch may open (web.rs: user, search, fetched links)
                        if let Some(h) = tc.arguments.get("url").and_then(Value::as_str).and_then(permrules::host_of) {
                            self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web_hosts_allowed.insert(h);
                        }
                    }
                    if let Some(why) = why {
                        self.traj.record("approval", json!({"why": why}));
                        let a = self.ask_user(&tc, &tc.arguments, &why, force, akey).await;
                        let ok = a.ok;
                        // auto mode's blocks have their own count (auto_review); the others count here
                        if a.auto_block.is_none() {
                            if let Some(n) = self.count_denial(!ok, &why) {
                                pending.push(stored(n));
                            }
                        }
                        if !ok {
                            let mut obs = match &a.auto_block {
                                Some(r) => crate::automode::blocked_text(r),
                                None => denied_text(a.message.as_deref(), a.comment.as_deref()),
                            };
                            if crit.is_some() {
                                obs.push_str(CRITICAL_RM_HINT);
                            }
                            // W007-28: a call the user (or a hook, or dontAsk) refused is shown as not run
                            self.emit("tool_blocked", data!("id" => tc.id.clone(), "name" => tc.name.clone(),
                                                            "args" => Value::Object(tc.arguments.clone()), "by" => a.by()));
                            self.ctx.add_tool_result(&tc.id, &tc.name, &obs);
                            self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": obs, "denied": true}));
                            continue;
                        }
                        if let Some(u) = a.input {
                            // Source: hooks.md:2289 - a PermissionRequest allow with updatedInput runs the changed call
                            calls[k].arguments = u;
                        }
                        if a.comment.is_some() {
                            user_note = a.comment;
                        }
                    }
                    // read-only calls (Read / Glob / Grep / read-only Bash) run in parallel; subagent calls with their own output files too
                    let mut group = vec![k];
                    let offered_set = self.offered_names();
                    let par_roots = if parallel && !last_write {
                        let sb = self.tctx.sandbox.read().await;
                        self.work_roots(&sb)
                    } else {
                        vec![]
                    };
                    if parallel && !last_write && self.parallel_read_only_call(&tc, &par_roots) {
                        for (g, c) in calls.iter().enumerate().skip(k + 1) {
                            // STAB-01: never pull a call into a parallel group if it is unoffered, fails precheck,
                            // has invalid JSON args, hits native_no_work/web, targets a protected path, or needs approval.
                            if !self.parallel_read_only_call(c, &par_roots)
                                || !offered_set.contains(&c.name)
                                || self.tools.precheck(&c.name, &c.arguments, &self.settings, Some(&self.skills)).1.is_some()
                                || invalid_json_args(&c.arguments)
                                || self.native_no_work(c).await.is_some()
                                || self.native_no_web(c).await.is_some()
                                || self.protected_target(c).is_some()
                                || crate::mcp::must_ask(&self.tools, &c.name, &c.arguments).is_some()
                                || crate::mcp::needs_approval(&self.tools, &c.name, &c.arguments).is_some()
                                || self.approvals.needs_approval(&c.name, &c.arguments).is_some()
                            {
                                break;
                            }
                            let ghit = self.perm_hit(c).await;
                            if ghit.as_ref().is_some_and(|h| h.kind != Kind::Allow) {
                                break;
                            }
                            // Bug 2026-11-26 (bench5 re-run, `allow: [WebFetch]` in dontAsk mode: duckduckgo.com and
                            // raw.githubusercontent.com were refused, each the second web_fetch of one turn): the allow
                            // rule stood in for web_fetch's own prompt only for the first call of a parallel group.
                            // permissions.md:556-562: a WebFetch allow rule covers every call it matches.
                            if ghit.is_some() && mode != Mode::BypassPermissions && c.name == "web_fetch" {
                                if let Some(h) = c.arguments.get("url").and_then(Value::as_str).and_then(permrules::host_of) {
                                    self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web_hosts_allowed.insert(h);
                                }
                            }
                            group.push(g);
                        }
                    } else if parallel && tc.name == "run_subagent" {
                        let mut outs = BTreeSet::from([subagent_out(&tc.arguments)]);
                        for (g, c) in calls.iter().enumerate().skip(k + 1) {
                            if c.name != "run_subagent"
                                || !offered_set.contains(&c.name)
                                || outs.contains(&subagent_out(&c.arguments))
                                || self.tools.precheck(&c.name, &c.arguments, &self.settings, Some(&self.skills)).1.is_some()
                                || invalid_json_args(&c.arguments)
                                || self.native_no_work(c).await.is_some()
                                || self.native_no_web(c).await.is_some()
                                || self.protected_target(c).is_some()
                                || self.approvals.needs_approval(&c.name, &c.arguments).is_some()
                                || self.perm_hit(c).await.is_some_and(|h| h.kind != Kind::Allow)
                            {
                                break;
                            }
                            outs.insert(subagent_out(&c.arguments));
                            group.push(g);
                        }
                    }
                    if group.len() > 1 {
                        self.run_group(&mut calls, &group, &mut prerun, &mut pending).await;
                        pre = prerun.remove(&k);
                    }
                }
                let tc = calls[k].clone();
                if let Some((obs, _, _, false)) = &pre {
                    self.ctx.add_tool_result(&tc.id, &tc.name, obs);
                    self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments, "result": obs, "blocked": true}));
                    continue;
                }
                // execute
                let before = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.clone();
                let (obs, dt, imgs) = match pre {
                    Some((o, d, i, _)) => (o, d, i),
                    None => self.exec_tool(&tc).await,
                };
                self.note_files(&tc, &before);
                let tool_imgs = if !imgs.is_empty() && !self.tool_images_fallback_user {
                    imgs
                } else {
                    if !imgs.is_empty() {
                        images_after.push((tc.name.clone(), imgs));
                    }
                    vec![]
                };
                tool_calls_n += 1;
                self.tool_calls_n = tool_calls_n;
                let files: Vec<String> = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.iter().cloned().collect();
                self.emit("tool_end", data!("id" => tc.id.clone(), "name" => tc.name.clone(), "duration_s" => (dt * 100.0).round() / 100.0,
                                            "result" => head(&obs, 1500), "step" => self.hooks.s.steps));
                self.traj.record("tool", json!({"name": tc.name, "args": tc.arguments,
                    "result": if self.settings.fixes.full_trace { obs.clone() } else { head(&obs, 4000) }, "duration_s": dt, "files": files}));
                let mut shown = self.post_tool_hook(&tc, &obs, dt, &mut pending).await;
                if let Some(n) = &user_note {
                    shown = format!("{}\n\n[user note] {n}", shown.trim_end());
                }
                if !tool_imgs.is_empty() {
                    self.add_tool_result_with_images(&tc.id, &tc.name, &shown, tool_imgs);
                } else {
                    self.ctx.add_tool_result(&tc.id, &tc.name, &shown);
                }
                self.log.add(self.hooks.s.steps, &tc.name, &tc.arguments, &obs);
                if step_needs_full_effort(&tc.name, &obs) {
                    next_full_effort = true;
                }
                self.save_state();
                if tc.name == "confirm_action" {
                    if let Some(n) = self.count_denial(obs.starts_with("[denied"), &head(&s_arg(&tc.arguments, "action"), 80)) {
                        pending.push(stored(n));
                    }
                }
                if last_write {
                    skip = "[harness] not executed: the run is finishing. Give the final answer now.".into();
                }
                static JOB_RUNNING: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
                let iv = if is_poll && JOB_RUNNING.get_or_init(|| regex::Regex::new(r"\[job \w+ running").unwrap()).is_match(&obs) {
                    None
                } else {
                    self.hooks.s.root = self.depth() == 0;
                    self.hooks.after_tool(&tc.name, &tc.arguments, &obs)
                };
                if let Some(iv) = iv {
                    self.log_hook(&iv);
                    if iv.name == "loop_warn" || iv.name == "loop_stop" {
                        self.arb.offer(&iv.name, &iv.note, iv.control == "finalize");
                    } else {
                        pending.push(stored(iv.note.clone()));
                    }
                    if iv.control == "finalize" && !force_final {
                        write_only = true;
                        wrapup_steps_left = 1;
                        if final_by.is_empty() {
                            final_by = iv.name.clone();
                        }
                        skip = format!("[harness] not executed: {}", iv.note);
                    }
                }
                if let Some(n) = self.path_skill_note(&tc).await {
                    pending.push(stored(n));
                }
                if let Some(n) = self.office_note(&tc) {
                    pending.push(stored(n));
                }
            }
            self.last_step_needs_full_effort = next_full_effort;
            let mut batch = calls.clone();
            batch.extend(over_calls.iter().cloned());
            for tc in over_calls {
                self.ctx.add_tool_result(&tc.id, &tc.name, &format!("[harness] not executed: at most {cap_n} tool calls run per turn. Call \
                                                                     it again in your next turn if you still need it."));
            }
            for (name, imgs) in images_after {
                self.add_images(&name, imgs);
            }
            self.post_batch_hook(&batch, &mut pending).await;
            if let Some(why) = self.hook_stop.take() {
                final_text = self.end_by_hook(&why);
                stopped_by = "hook_stop".into();
                break;
            }
        }
        // ---------------- wrap up
        let final_text = self.add_picture(final_text).await;
        self.kill_jobs().await;
        let wall = now_s() - self.run_t0;
        let mut files: BTreeSet<String> = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.clone();
        files.extend(self.changed_files());
        let receipt = self.receipt(tool_calls_n);
        self.traj.record("final", json!({"text": final_text, "stopped_by": stopped_by, "receipt": receipt}));
        self.emit("final", data!("text" => final_text.clone(), "stopped_by" => stopped_by.clone()));
        let u = self.run_usage();
        let cached = u.cached.min(u.prompt);
        self.emit("receipt", data!("text" => receipt.clone(), "usage" => json!({"input_tokens": u.prompt - cached, "cached_tokens": cached,
            "output_tokens": u.completion, "reasoning_tokens": u.reasoning})));
        Ok(RunResult { session_id: self.session_id.clone(), final_text, steps: self.hooks.s.steps, tool_calls: tool_calls_n, receipt,
                       stopped_by, files: files.into_iter().collect(),
                       interventions: self.hooks.s.interventions.iter().map(|i| i.name.clone()).collect(), prompt_tokens: u.prompt,
                       completion_tokens: u.completion, reasoning_tokens: u.reasoning, wall_s: wall, cached_tokens: cached })
    }

    /// Consecutive read-only calls (or subagent calls with their own output files) run concurrently; calls[group[0]]
    /// passed its checks, the others get full preflight + PreToolUse hooks (and re-validation after updatedInput) here.
    /// Results go into prerun by index.
    async fn run_group(&mut self, calls: &mut [ToolCall], group: &[usize], prerun: &mut BTreeMap<usize, (String, f64, Vec<docs::AttachedImage>, bool)>,
                       pending: &mut Vec<Note>) {
        let mut todo = vec![group[0]];
        let offered = self.offered_names();
        for &g in &group[1..] {
            if !offered.contains(&calls[g].name) {
                prerun.insert(g, (format!("Error: tool '{}' is not available in this session.", calls[g].name), 0.0, vec![], false));
                continue;
            }
            if let Some(iv) = self.hooks.before_tool(&calls[g].name) {
                let note = iv.note.clone();
                self.push_iv(iv);
                prerun.insert(g, (note, 0.0, vec![], false));
                continue;
            }
            let ph = self.pre_tool_hook(&calls[g], pending).await;
            match ph.blocked {
                Some(b) => {
                    prerun.insert(g, (b, 0.0, vec![], false));
                }
                None => {
                    if let Some(u) = ph.input {
                        calls[g].arguments = u;
                        // STAB-01: re-validate after PreToolUse updatedInput so a hook rewrite cannot bypass checks.
                        if invalid_json_args(&calls[g].arguments) {
                            prerun.insert(g, ("Error: invalid JSON tool arguments.".into(), 0.0, vec![], false));
                            continue;
                        }
                        if let (_, Some(e)) = self.tools.precheck(&calls[g].name, &calls[g].arguments, &self.settings, Some(&self.skills)) {
                            prerun.insert(g, (e, 0.0, vec![], false));
                            continue;
                        }
                        if let Some(e) = self.native_no_work(&calls[g]).await {
                            prerun.insert(g, (e, 0.0, vec![], false));
                            continue;
                        }
                        if let Some(e) = self.native_no_web(&calls[g]).await {
                            prerun.insert(g, (e, 0.0, vec![], false));
                            continue;
                        }
                        if let Some(p) = self.protected_target(&calls[g]) {
                            prerun.insert(g, (format!("Blocked: write to a protected path: {}", head(&p, 160)), 0.0, vec![], false));
                            continue;
                        }
                        if let Some(w) = crate::mcp::must_ask(&self.tools, &calls[g].name, &calls[g].arguments) {
                            prerun.insert(g, (format!("Blocked: {w}"), 0.0, vec![], false));
                            continue;
                        }
                        if let Some(h) = self.perm_hit(&calls[g]).await {
                            if h.kind != Kind::Allow {
                                prerun.insert(g, (format!("Blocked by permission rule {}", h.rule), 0.0, vec![], false));
                                continue;
                            }
                        }
                    }
                    todo.push(g);
                }
            }
        }
        let calls: &[ToolCall] = calls;
        let me: &Self = self;
        let outs = futures_util::future::join_all(todo.iter().map(|&g| me.exec_tool(&calls[g]))).await;
        for (g, (obs, dt, imgs)) in todo.iter().zip(outs) {
            prerun.insert(*g, (obs, dt, imgs, true));
        }
        self.traj.record("parallel_tools", json!({"names": todo.iter().map(|&g| &calls[g].name).collect::<Vec<_>>()}));
    }

    fn active_llm(&self) -> &LlmClient {
        match &self.fallback {
            Some((_, c, _)) => c,
            None => &self.llm,
        }
    }

    fn run_usage(&self) -> Usage {
        // M-06: roll up subagent token spend recorded during this turn into the parent's reported prompt usage.
        let sub: i64 = if self.is_sub {
            0
        } else {
            self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).subagent_spends.iter().sum()
        };
        Usage { prompt: (self.usage.prompt - self.usage0.prompt) + sub, completion: self.usage.completion - self.usage0.completion,
                reasoning: self.usage.reasoning - self.usage0.reasoning, cached: self.usage.cached - self.usage0.cached }
    }

    fn receipt(&mut self, tool_calls_n: i64) -> String {
        let wall = now_s() - self.run_t0;
        let u = self.run_usage();
        let mut files: BTreeSet<String> = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).files_touched.clone();
        files.extend(self.changed_files());
        let last_task = self.ctx.messages.iter().rev().find_map(|m| {
            let c = m.get("content").and_then(Value::as_str)?;
            (m.get("role").and_then(Value::as_str) == Some("user") && !c.starts_with("[Harness note]")).then(|| c.to_string())
        }).unwrap_or_default();
        let fl = files.into_iter().collect::<Vec<_>>().join(", ");
        let ivs = self.hooks.s.interventions.iter().map(|i| i.name.clone()).collect::<Vec<_>>().join(", ");
        crate::prompts::receipt(&head(&last_task, 120), self.hooks.s.steps, tool_calls_n, (u.prompt - u.cached).max(0), u.cached.min(u.prompt),
                                u.completion, u.reasoning, wall, &self.effort_name, if fl.is_empty() { "-" } else { &fl },
                                if ivs.is_empty() { "none" } else { &ivs })
    }

    // ------------------------------------------------------------------ the model call: streaming, stall cut, recovery
    async fn llm_call(&mut self, mut msgs: Vec<Value>, tools: Vec<Value>, effort_override: Option<&str>, stage: &str,
                      tool_choice: Option<&str>) -> Result<LlmResult, String> {
        let eff = self.effort.clone();
        let fx = self.settings.fixes.clone();
        let mut o = RequestOpts { effort: Some(eff.clone()), ..Default::default() };
        if !tools.is_empty() {
            o.tools = Some(tools.clone());
            if let Some(tc) = tool_choice {
                o.tool_choice = Some(json!(tc));
            }
        }
        // CC2-17-13: a turn that switched model stays on that model for the rest of the turn
        let mut llm = match &self.fallback { Some((_, c, _)) => c.clone(), None => self.llm.clone() };
        if self.depth() == 0 {
            let sid = self.session_id.clone();
            llm.on_retry = Some(Arc::new(move |a, of, w, why| {
                bus().emit(&sid, "retrying", data!("attempt" => a, "of" => of, "wait_s" => w, "reason" => why));
            }));
        }
        if let Some(e) = effort_override {
            o.reasoning_effort = Some(e.into());
        }
        if stage == "step" && !tools.is_empty() && (self.effort_name == "standard" || self.effort_name == "high")
            && !self.hooks.s.pushback_active && !fx.medium_effort {
            let use_low = self.hooks.s.steps > 1 && !self.last_step_needs_full_effort;
            o.reasoning_effort = Some(if use_low { "low".into() } else { eff.reasoning_effort.clone() });
        }
        if fx.medium_effort && self.effort_name == "standard" && effort_override.is_none() {
            o.reasoning_effort = Some("medium".into());
        }
        // Honor configured effort.thinking_budget on providers that support server-side thinking_budget
        // (e.g. DashScope/Model Studio) when use_thinking_budget is enabled and thinking is not locked.
        if stage == "step" && self.settings.llm.use_thinking_budget && effort_override.is_none()
            && !thinking_locked(&eff.reasoning_effort) && eff.thinking_budget > 0 && o.thinking_budget.is_none() {
            let cap = if o.reasoning_effort.as_deref() == Some("low") {
                (eff.thinking_budget / 2).clamp(1024, 2048)
            } else {
                eff.thinking_budget
            };
            o.thinking_budget = Some(cap);
        }
        // Adaptive per-run runaway-reasoning latch: only once repeated (>=2) runaway caps or
        // mid-reasoning stream cuts prove the upstream endpoint ignores bounded thinking on this
        // run, disable thinking for the remaining steps of this run (never persists across runs).
        if (self.runaway_thinking_latched
            || should_latch_thinking_off_for_run(self.reasoning_cap_hits, &eff.reasoning_effort))
            && !thinking_locked(&eff.reasoning_effort)
            && effort_override.is_none()
        {
            o.enable_thinking = Some(false);
            o.thinking_budget = None;
        } else if self.stream_cut_downgrade && effort_override.is_none() && !thinking_locked(&eff.reasoning_effort) {
            o.reasoning_effort = Some("low".into());
            if eff.thinking_budget > 0 {
                let tight = eff.thinking_budget.clamp(1024, 2048);
                o.thinking_budget = Some(o.thinking_budget.map(|b| b.min(tight)).unwrap_or(tight));
            }
        }
        // R1 body `thinking: false` (ha-8664678.txt:23-34): the template's own off switch (llm.rs build_request:
        // enable_thinking false / Inkling "none" / Hy4 "no_think"). The help article says thinking cannot be disabled at
        // xhigh or max effort (:27), so at those levels it stays on.
        if (self.switches.thinking_off || eff.reasoning_effort == "none") && !thinking_locked(&eff.reasoning_effort) {
            o.enable_thinking = Some(false);
        }
        let base = self.ctx.system_messages().len() + self.ctx.messages.len();
        let extra: Vec<Value> = msgs.get(base..).map(|x| x.to_vec()).unwrap_or_default();
        let mut recoveries = vec!["mask", "summarize", "minimal"];
        let (mut images_dropped, mut stream_retries) = (false, 0);
        let mut content_seen: bool;
        let mut reasoning_cap_retries = 0u32;
        let mut image_timeout_retries = 0u64;
        // W005-18: the largest max_tokens the server said it takes, once it refused the request's value
        let mut max_cap: Option<i64> = None;
        // keep_partial_stream: text kept from cut streams, how many continues were asked, and whether it stayed cut
        let (mut cut_prefix, mut cut_continues, mut cut_incomplete) = (String::new(), 0u32, false);
        let mut partial_reasoning_added = false;
        let (mut res, mut stall_cut, mut stall_trigger, mut reasoning_len, mut n_ctx, mut cached);
        loop {
            n_ctx = self.ctx.messages.len();
            cached = self.ctx.anchor_tokens();
            let boosted = stage == "step" && std::mem::take(&mut self.len_boost);
            let want = if boosted { eff.max_tokens * 2 } else { eff.max_tokens };
            let budget = self.output_budget(want, &extra, &tools).await;
            let clamped_by_window = budget < want;
            // On a length-recovery retry (boosted), do not let time_cap re-choke max_tokens.
            o.max_tokens = Some(if boosted { budget } else { self.time_cap(budget) });
            if let Some(c) = max_cap {
                o.max_tokens = o.max_tokens.map(|m| m.min(c));
            }
            if stage == "step" {
                self.last_max_tokens = o.max_tokens.unwrap_or(0);
                self.window_clamped = clamped_by_window;
            }
            stall_cut = false;
            stall_trigger = String::new();
            let mut reasoning_cap_cut = false;
            let mut reasoning_cap_reason = "";
            let mut tool_call_seen = false;
            // Whether text reached the user in *this* attempt. Bug from logs (bench3 omega dev officeval_014 / 035,
            // arc/qwen 2026-12-04: "The run stopped because of an error: RuntimeError: stream cut: IncompleteRead"):
            // the flag was per step, so once a cut reply had been kept and continued (stream_cut_kept: 014's reply
            // ended "Now I'll write the main transform script." before the cut), a second cut in the same step was no
            // longer retried and the whole run (~10 min) was lost.
            content_seen = false;
            // Proactive streaming reasoning guard: providers that ignore server-side thinking_budget
            // or hard-cut streams around ~90-100s are bounded per attempt (by active thinking_budget
            // char cap and wall clock) before upstream drops the connection.
            let rem_wall_s = if self.hooks.s.max_wall_s > 0.0 {
                Some((self.hooks.s.max_wall_s - self.hooks.s.t0.elapsed().as_secs_f64()).max(0.0))
            } else {
                None
            };
            let active_thinking_budget = effective_attempt_thinking_budget(
                o.thinking_budget,
                o.reasoning_effort.as_deref(),
                eff.thinking_budget,
            );
            let (max_reasoning_chars, max_reasoning_wall_s) = reasoning_caps_for_attempt(
                stage,
                &eff.reasoning_effort,
                active_thinking_budget,
                rem_wall_s,
                self.stream_cut_downgrade,
            );
            // wall budget honored: this call ends by the wall time left (in-flight step: max_wall_s; wrap-up: short)
            o.deadline = self.llm_call_deadline();
            if o.deadline.is_some() && rem_wall_s == Some(0.0) && !thinking_locked(&eff.reasoning_effort) {
                // a wrap-up call has seconds, not minutes: answer directly instead of thinking first
                o.enable_thinking = Some(false);
            }
            let stream_started = std::time::Instant::now();
            self.hooks.new_stream();
            let stall = AtomicBool::new(false);
            let control = self.control.clone();
            let should_stop = || stall.load(Ordering::SeqCst) || control.wants_now();
            let mut reasoning_buf = String::new();
            let sid = self.session_id.clone();
            let show = self.stream_content && stage != "plan" && stage != "goal_check";
            let hooks = &mut self.hooks;
            let rep = fx.repetition_trigger;
            let mut on_event = |ev: StreamEvent| match ev {
                StreamEvent::Reasoning(t) => {
                    reasoning_buf.push_str(&t);
                    bus().emit(&sid, "reasoning", data!("text" => t.clone()));
                    let mut hit = "";
                    let (bl, tl) = (reasoning_buf.chars().count(), t.chars().count());
                    if bl % 1500 < tl && !stall_cut {
                        let tail: String = reasoning_buf.chars().skip(bl.saturating_sub(1500)).collect();
                        if hooks.on_reasoning_chunk(&tail) {
                            hit = "ngram";
                        }
                    }
                    if rep && hooks.on_reasoning_delta(&t) && hit.is_empty() {
                        hit = "repeat50x10";
                    }
                    if !hit.is_empty() && !stall_cut {
                        stall_cut = true;
                        stall.store(true, Ordering::SeqCst);
                        stall_trigger = hit.into();
                    } else if !stall_cut && !reasoning_cap_cut && !content_seen && !tool_call_seen && reasoning_cap_retries < 2 {
                        if bl >= max_reasoning_chars {
                            reasoning_cap_cut = true;
                            reasoning_cap_reason = "char_budget";
                            stall.store(true, Ordering::SeqCst);
                        } else if bl > 1500 && stream_started.elapsed().as_secs_f64() >= max_reasoning_wall_s
                            && wall_cap_due(stream_started.elapsed().as_secs_f64(), max_reasoning_wall_s,
                                            crate::llm::estimate_tokens(&reasoning_buf), active_thinking_budget) {
                            reasoning_cap_cut = true;
                            reasoning_cap_reason = "wall_cap";
                            stall.store(true, Ordering::SeqCst);
                        }
                    }
                }
                StreamEvent::Content(t) => {
                    if !strip(&t).is_empty() {
                        content_seen = true;
                    }
                    if show {
                        bus().emit(&sid, "content", data!("text" => t));
                    }
                }
                StreamEvent::ToolCall { .. } => {
                    tool_call_seen = true;
                }
            };
            let r = llm.stream(&msgs, &o, &should_stop, &mut on_event).await;
            reasoning_len = reasoning_buf.chars().count();
            match r {
                Ok(x) if x.finish_reason == crate::llm::FINISH_DEADLINE => {
                    // the wall budget ended this call: keep its streamed text, drop cut tool calls (their arguments
                    // may be incomplete) and let the run loop wrap up or stop
                    self.traj.record("wall_deadline_cut", json!({"stage": stage, "content_chars": x.content.chars().count(),
                        "reasoning_chars": reasoning_len, "wall": (self.hooks.s.t0.elapsed().as_secs_f64() * 10.0).round() / 10.0}));
                    res = x;
                    res.tool_calls.clear();
                    break;
                }
                Ok(x) => {
                    if reasoning_cap_cut && !content_seen && x.tool_calls.is_empty() && reasoning_cap_retries < 2 {
                        let already_downgraded = self.stream_cut_downgrade;
                        reasoning_cap_retries += 1;
                        self.stream_cut_downgrade = true;
                        self.reasoning_cap_hits = self.reasoning_cap_hits.saturating_add(1);
                        if should_latch_thinking_off_for_run(
                            self.reasoning_cap_hits,
                            &eff.reasoning_effort,
                        ) {
                            self.runaway_thinking_latched = true;
                        }
                        let tail: String = reasoning_buf.chars().skip(reasoning_len.saturating_sub(6000)).collect();
                        let cue = json!({
                            "role": "user",
                            "synthetic": true,
                            "content": format!(
                                "[Harness note] Your reasoning reached the single-turn limit ({reasoning_len} chars, trigger: {reasoning_cap_reason}) before emitting a tool call or final answer. Here is the end of your analysis so you can continue immediately without re-deriving it:\n\n<partial_reasoning>\n{tail}\n</partial_reasoning>\n\nAct on this analysis right now: emit your next tool call or final answer concisely."
                            )
                        });
                        if partial_reasoning_added {
                            if let Some(last) = msgs.last_mut() {
                                *last = cue;
                            }
                        } else {
                            msgs.push(cue);
                            partial_reasoning_added = true;
                        }
                        // Never repeat the exact same failing effort/budget level: if the attempt was already
                        // running at low effort, hit wall_cap, already retried once, or this session already
                        // downgraded earlier, disable thinking immediately so the model acts on
                        // <partial_reasoning> instead of burning another reasoning-cap loop.
                        if should_disable_thinking_on_cap(
                            reasoning_cap_retries,
                            reasoning_cap_reason,
                            o.reasoning_effort.as_deref(),
                            already_downgraded,
                            &eff.reasoning_effort,
                        ) {
                            o.enable_thinking = Some(false);
                            o.thinking_budget = None;
                        } else {
                            o.reasoning_effort = Some("low".into());
                            // Clear thinking_budget so providers that mutually exclude thinking_budget and
                            // reasoning_effort (e.g. DashScope) honor the stepped-down `reasoning_effort: "low"`.
                            o.thinking_budget = None;
                        }
                        self.traj.record("reasoning_cap_retry", json!({
                            "reason": reasoning_cap_reason,
                            "reasoning_chars": reasoning_len,
                            "elapsed_s": ((stream_started.elapsed().as_secs_f64()) * 10.0).round() / 10.0,
                            "attempt": reasoning_cap_retries,
                            "thinking_disabled": o.enable_thinking == Some(false),
                        }));
                        self.emit("hook", data!("name" => "reasoning_cap_retry"));
                        continue;
                    }
                    if reasoning_cap_retries == 0 && stream_retries == 0 {
                        self.reasoning_cap_hits = 0;
                    }
                    res = x;
                }
                Err(e) => {
                    let es = e.0.clone();
                    if fx.stream_retry && stream_retries < STREAM_RETRY_MAX && es.contains(STREAM_CUT) && !content_seen {
                        stream_retries += 1;
                        // Claude Code errors page / Anthropic SDK: transient failures are retried "with exponential
                        // backoff"; an immediate resend goes into the same failing upstream. Wait 0.5 s, 1 s, 2 s
                        // (+ jitter), never past the call's deadline.
                        let wait = stream_retry_wait_s(stream_retries, self.llm_call_deadline()
                            .map(|d| d.saturating_duration_since(std::time::Instant::now()).as_secs_f64()));
                        if wait > 0.0 {
                            tokio::time::sleep(std::time::Duration::from_secs_f64(wait)).await;
                        }
                        self.stream_cut_downgrade = true;
                        let cut_after_s = stream_started.elapsed().as_secs_f64();
                        let long_cut = cut_after_s >= LONG_STREAM_CUT_S;
                        if long_cut && !thinking_locked(&eff.reasoning_effort) {
                            o.enable_thinking = Some(false);
                            o.thinking_budget = None;
                        }
                        // If the stream cut mid-reasoning before any output arrived, preserve the tail of the
                        // streamed reasoning as transient continuation context so the model does not re-derive
                        // everything from zero into another upstream HTTP stream timeout.
                        if reasoning_len > 1500 {
                            self.reasoning_cap_hits = self.reasoning_cap_hits.saturating_add(1);
                            if should_latch_thinking_off_for_run(
                                self.reasoning_cap_hits,
                                &eff.reasoning_effort,
                            ) {
                                self.runaway_thinking_latched = true;
                            }
                            let tail: String = reasoning_buf.chars().skip(reasoning_len.saturating_sub(6000)).collect();
                            let cue = json!({
                                "role": "user",
                                "synthetic": true,
                                "content": format!(
                                    "[Harness note] The previous response stream was interrupted by the server after {reasoning_len} characters of reasoning before emitting output. Here is the end of your analysis so you can continue without starting over:\n\n<partial_reasoning>\n{tail}\n</partial_reasoning>\n\nContinue directly from this analysis and emit your next tool call or final answer concisely.{}",
                                    if long_cut { long_cut_note(cut_after_s) } else { String::new() }
                                )
                            });
                            if partial_reasoning_added {
                                if let Some(last) = msgs.last_mut() {
                                    *last = cue;
                                }
                            } else {
                                msgs.push(cue);
                                partial_reasoning_added = true;
                            }
                            if long_cut {
                                // thinking is already off for a late cut (above)
                            } else if stream_retries >= 2 && !thinking_locked(&eff.reasoning_effort) {
                                o.enable_thinking = Some(false);
                            } else {
                                let cur = o.reasoning_effort.clone().unwrap_or_else(|| eff.reasoning_effort.clone());
                                if let Some(lower) = crate::llm::lower_effort(&cur) {
                                    o.reasoning_effort = Some(lower.into());
                                } else if o.thinking_budget.is_none() && eff.thinking_budget > 0 {
                                    o.thinking_budget = Some(eff.thinking_budget.min(6000));
                                }
                            }
                        } else if long_cut {
                            let cue = json!({"role": "user", "synthetic": true,
                                             "content": format!("[Harness note]{}", long_cut_note(cut_after_s))});
                            if partial_reasoning_added {
                                if let Some(last) = msgs.last_mut() {
                                    *last = cue;
                                }
                            } else {
                                msgs.push(cue);
                                partial_reasoning_added = true;
                            }
                        }
                        self.traj.record("stream_retry", json!({"error": head(&es, 300), "reasoning_chars": reasoning_len, "attempt": stream_retries, "preserved_reasoning": reasoning_len > 1500, "cut_after_s": (cut_after_s * 10.0).round() / 10.0, "thinking_off": o.enable_thinking == Some(false)}));
                        self.emit("hook", data!("name" => "stream_retry"));
                        continue;
                    }
                    // The model service could not load an attached image in time: its own wording says the failure is
                    // a timeout, not the image. Bug from logs, TB smoke 2026-11-26 (chess-best-move): Model Studio
                    // answered HTTP 400 "Download multimodal file timed out" for a 640x640 PNG (the same day 111 images
                    // went through in the GAIA run), the board image was removed for good and the task failed. The
                    // same request is sent again, twice at most, before the image is given up (Claude Code errors
                    // page: transient failures are retried with backoff).
                    if !images_dropped && !content_seen && image_timeout_retries < 2 && is_image_timeout(&es) {
                        image_timeout_retries += 1;
                        self.traj.record("image_timeout_retry", json!({"error": head(&es, 300), "attempt": image_timeout_retries}));
                        self.emit("hook", data!("name" => "image_timeout_retry"));
                        tokio::time::sleep(std::time::Duration::from_secs(2 * image_timeout_retries)).await;
                        continue;
                    }
                    // If an upstream provider rejects multimodal `role: "tool"` content with HTTP 400, gracefully fall
                    // back to separate `role: "user"` image messages once before ever dropping images.
                    if !content_seen && !self.tool_images_fallback_user && es.to_lowercase().contains("http 400") && self.ctx.has_tool_images() {
                        let moved = self.ctx.move_tool_images_to_user();
                        self.tool_images_fallback_user = true;
                        self.traj.record("tool_images_user_fallback", json!({"error": head(&es, 300), "moved": moved}));
                        self.emit("hook", data!("name" => "tool_images_user_fallback"));
                        msgs = self.ctx.build(&[]);
                        msgs.extend(extra.iter().cloned());
                        continue;
                    }
                    if !images_dropped && !content_seen && is_image_refusal(&es) && self.ctx.drop_images(py("orchestrator.IMAGE_REFUSED_FMT")) > 0 {
                        images_dropped = true;
                        self.traj.record("image_refusal_recovery", json!({"error": head(&es, 300)}));
                        self.emit("hook", data!("name" => "image_refusal_recovery"));
                        msgs = self.ctx.build(&[]);
                        msgs.extend(extra.iter().filter(|m| !has_image(m)).cloned());
                        continue;
                    }
                    // W007-10: the server refused the requested effort level -> once per level, one level lower
                    let low = es.to_lowercase();
                    if !content_seen && low.contains("http 400") && (low.contains("reasoning_effort") || low.contains("effort")) {
                        let cur = o.reasoning_effort.clone().unwrap_or_else(|| eff.reasoning_effort.clone());
                        if let Some(lower) = crate::llm::lower_effort(&cur) {
                            self.traj.record("effort_step_down", json!({"from": cur, "to": lower, "error": head(&es, 300)}));
                            self.emit("effort_changed", data!("old" => cur.clone(), "new" => lower, "why" => "refused by the model service"));
                            o.reasoning_effort = Some(lower.into());
                            continue;
                        }
                    }
                    // W005-18: max_tokens over the model's limit -> once more with the limit the error names
                    if max_cap.is_none() && !content_seen {
                        if let Some(lim) = max_tokens_limit(&es) {
                            if o.max_tokens.is_none_or(|m| m > lim) {
                                max_cap = Some(lim);
                                self.traj.record("max_tokens_retry", json!({"error": head(&es, 300), "max_tokens": lim}));
                                continue;
                            }
                        }
                    }
                    // P1 model fallback chain (CC1-17-13, LOG-01c-170): overloaded / unavailable / not found / non-retryable
                    // server error -> the next fallback row, before anything was shown; never for auth, rate limit,
                    // request size or transport errors (fallback_reason)
                    if !content_seen {
                        if let Some(why) = fallback_reason(&es) {
                            if let Some(next) = self.next_fallback(why, &es) {
                                let cb = llm.on_retry.clone();
                                llm = next;
                                llm.on_retry = cb;
                                continue;
                            }
                        }
                    }
                    if !is_context_overflow(&es) || recoveries.is_empty() {
                        return Err(format!("RuntimeError: {es}"));
                    }
                    let how = recoveries.remove(0);
                    let before = self.ctx.total_tokens();
                    match how {
                        "mask" => {
                            self.ctx.mask_old_observations(2, 0);
                        }
                        "summarize" => {
                            // Source: hooks.md:3494 - a PreCompact block on a compaction that recovers from a context-limit
                            // error lets the underlying error surface and the request fail
                            if !self.ctx.pre_compact().await {
                                return Err(format!("RuntimeError: {es} (compaction blocked by a PreCompact hook)"));
                            }
                            self.sync_loaded_deferred();
                            // STAB-05: summarize with the active (possibly fallback) LLM client.
                            if self.ctx.summarize(&llm, 4).await.is_err() {
                                self.ctx.mask_old_observations(1, 0);
                            }
                        }
                        _ => {
                            self.sync_loaded_deferred();
                            self.ctx.minimal();
                        }
                    }
                    self.traj.record("overflow_recovery", json!({"how": how, "error": head(&es, 300), "tokens_before": before,
                                                                  "tokens_after": self.ctx.total_tokens()}));
                    self.emit("compaction", data!("overflow_recovery" => how));
                    msgs = self.ctx.build(&[]);
                    msgs.extend(extra.iter().cloned());
                    continue;
                }
            }
            if self.control.wants_now() && res.aborted {
                let n = self.take_steering();
                self.traj.record("send_now", json!({"messages": n, "reasoning_chars": reasoning_len}));
                self.emit("hook", data!("name" => "send_now"));
                msgs = self.ctx.build(&[]);
                msgs.extend(extra.iter().cloned());
                continue;
            }
            // LOG-01-442, CC1-21-11, BUILD-21-06, BUILD-34-22: a reply cut mid-stream keeps its text; the model gets
            // it back with "your previous response was interrupted and ended with ...; continue", at most 3 times.
            // STAB-12: do not inject an empty assistant turn on a zero-content cut, and stop immediately if cancelled.
            if res.finish_reason == "stream_cut" && !self.control.wants_now() && res.tool_calls.is_empty() {
                let err = res.raw.get("stream_error").and_then(Value::as_str).unwrap_or("").to_string();
                let cut_after_s = stream_started.elapsed().as_secs_f64();
                let long_cut = fx.stream_retry && cut_after_s >= LONG_STREAM_CUT_S;
                self.traj.record("stream_cut_kept", json!({"chars": res.content.chars().count(), "tool_call_interrupted": tool_call_seen, "error": head(&err, 300), "attempt": cut_continues + 1, "cut_after_s": (cut_after_s * 10.0).round() / 10.0}));
                if cut_continues < 3 {
                    cut_continues += 1;
                    self.stream_cut_downgrade = true;
                    let late = if long_cut { long_cut_note(cut_after_s) } else { String::new() };
                    if long_cut && !thinking_locked(&eff.reasoning_effort) {
                        o.enable_thinking = Some(false);
                        o.thinking_budget = None;
                    }
                    self.emit("hook", data!("name" => "stream_cut_continue"));
                    if tool_call_seen {
                        // A tool call payload was streaming when the upstream connection timed out / dropped,
                        // so its JSON arguments were discarded. Instruct the model to split large writes into
                        // smaller incremental tool calls instead of repeating the same oversized payload.
                        if !res.content.is_empty() {
                            msgs.push(json!({"role": "assistant", "content": res.content}));
                        }
                        msgs.push(json!({"role": "user", "synthetic": true, "content": format!("[Harness note] Your previous response stream was interrupted mid-tool-call before the tool arguments finished transmitting. Retry with a smaller, concise tool call (for large files, write a compact initial structure and expand incrementally via edit or shell scripts instead of one oversized single-turn write).{late}")}));
                    } else if !res.content.is_empty() {
                        cut_prefix.push_str(&res.content);
                        let tail: String = { let c: Vec<char> = cut_prefix.chars().collect(); c[c.len().saturating_sub(300)..].iter().collect() };
                        msgs.push(json!({"role": "assistant", "content": res.content}));
                        msgs.push(json!({"role": "user", "content": format!("[Harness note] Your previous response was interrupted and ended with: \"{tail}\". Continue from exactly where it left off, without repeating it.{late}")}));
                    }
                    continue;
                }
                cut_prefix.push_str(&res.content);
                res.content = String::new();
                res.finish_reason = "stop".into();
                cut_incomplete = true;
            }
            // BUILD-20-06, W045-34: a refused request is sent again on the next fallback model, each one once
            if matches!(res.finish_reason.as_str(), "refusal" | "content_filter") && res.tool_calls.is_empty() {
                if let Some(next) = self.next_fallback("refusal", &res.finish_reason) {
                    let cb = llm.on_retry.clone();
                    llm = next;
                    llm.on_retry = cb;
                    continue;
                }
            }
            break;
        }
        if !cut_prefix.is_empty() {
            // the kept text and its continuation are one reply; CC1-21-11 marks one that stayed cut
            res.content = format!("{cut_prefix}{}", res.content);
            if cut_incomplete {
                res.content.push_str("\n\n[The response above may be incomplete: the connection to the model was cut.]");
            }
        }
        if res.prompt_tokens != 0 && self.ctx.messages.len() == n_ctx {
            self.ctx.set_anchor(n_ctx, res.prompt_tokens);
        }
        if stall_cut && fx.truncation_guard && res.finish_reason == "length" {
            stall_cut = false; // F owns a length cut
        }
        if stall_cut {
            let mut iv = Intervention::new("reasoning_stall", STALL_NOTE, "continue");
            iv.meta.insert("trigger".into(), json!(stall_trigger));
            self.push_iv(iv);
            self.guard_fired = true;
        }
        if stall_cut && (res.aborted || (res.tool_calls.is_empty() && strip(&res.content).is_empty())) {
            // STAB-04: record tokens spent on the stalled first attempt before replacing `res` with the re-ask.
            let c1 = res.cached_tokens.map(|c| c.max(0).min(res.prompt_tokens)).unwrap_or(0);
            self.usage.prompt += res.prompt_tokens;
            self.usage.completion += res.completion_tokens;
            self.usage.reasoning += res.reasoning_tokens;
            self.usage.cached += c1;
            let add1 = self.hooks.add_usage(res.prompt_tokens, res.completion_tokens, c1);
            self.spent.fetch_add(add1, Ordering::SeqCst);
            self.own_spent += add1;
            // thinking in circles: ask for a direct answer, injecting STALL_REASK_NOTE as a synthetic user message
            // (not role:"system", which DashScope and strict APIs reject mid-conversation).
            let mut m2 = msgs.clone();
            m2.push(json!({"role": "user", "content": STALL_REASK_NOTE, "synthetic": true}));
            // A9 (extended thinking with tool use: thinking cannot be toggled inside one tool loop): the re-ask keeps
            // thinking on. It keeps the step's own effort too (2026-11-17, chat t_0947cf4a85): the Qwen template writes
            // a non-default effort ("Reasoning effort is set to low...") at the start of the system prompt, so "low"
            // changed the prefix and the re-ask missed the whole prompt cache (61,710 tokens, 52 s prefill). Prompt
            // caching needs an identical prefix (Anthropic prompt caching; effort docs: an effort change in the prefix
            // breaks the cache). The appended STALL_REASK_NOTE does the steering.
            let o2 = if fx.budget_context_fixes {
                RequestOpts { tools: o.tools.clone(), effort: o.effort.clone(), reasoning_effort: o.reasoning_effort.clone(),
                              max_tokens: o.max_tokens, tool_choice: o.tool_choice.clone(), enable_thinking: o.enable_thinking,
                              deadline: self.llm_call_deadline(), ..Default::default() }
            } else {
                RequestOpts { tools: o.tools.clone(), enable_thinking: Some(false), max_tokens: o.max_tokens,
                              tool_choice: o.tool_choice.clone(), deadline: self.llm_call_deadline(), ..Default::default() }
            };
            // STAB-04: stream with cancellation check instead of blocking `llm.chat(...)`, and handle context overflow.
            let ctrl2 = self.control.clone();
            let sid2 = self.session_id.clone();
            let stream_content2 = self.stream_content;
            let reask = llm.stream(&m2, &o2, &|| ctrl2.wants_now(), &mut |ev| {
                if let StreamEvent::Content(tok) = ev {
                    if stream_content2 {
                        bus().emit(&sid2, "token", data!("text" => tok));
                    }
                }
            }).await;
            res = match reask {
                Ok(r) => r,
                Err(e) if is_context_overflow(&e.0) => {
                    self.ctx.mask_old_observations(2, 0);
                    let mut m3 = self.ctx.build(&[]);
                    m3.extend(extra.iter().cloned());
                    m3.push(json!({"role": "user", "content": STALL_REASK_NOTE, "synthetic": true}));
                    llm.chat(&m3, &o2).await.map_err(|e2| format!("RuntimeError: {}", e2.0))?
                }
                Err(e) => return Err(format!("RuntimeError: {}", e.0)),
            };
        }
        let cached_est = cached.min(res.prompt_tokens);
        let cached_used = match res.cached_tokens { None => cached_est, Some(c) => c.max(0).min(res.prompt_tokens) };
        if res.completion_tokens != 0 && res.latency_s > 0.0 {
            self.decode.0 += res.completion_tokens;
            self.decode.1 += (res.latency_s - res.ttft_s).max(0.0);
        }
        self.usage.prompt += res.prompt_tokens;
        self.usage.completion += res.completion_tokens;
        self.usage.reasoning += res.reasoning_tokens;
        self.usage.cached += cached_used;
        let budget_add = self.hooks.add_usage(res.prompt_tokens, res.completion_tokens, cached_used);
        self.spent.fetch_add(budget_add, Ordering::SeqCst);
        self.own_spent += budget_add;
        let full = fx.full_trace;
        let mut rec = json!({"stage": stage, "prompt_tokens": res.prompt_tokens, "completion_tokens": res.completion_tokens,
            "cached_tokens": res.cached_tokens, "cached_est": cached_est, "budget_add": budget_add, "budget_total": self.hooks.s.tokens,
            "reasoning_tokens": res.reasoning_tokens, "latency_s": (res.latency_s * 100.0).round() / 100.0,
            "ttft_s": (res.ttft_s * 100.0).round() / 100.0, "finish": res.finish_reason,
            "tool_calls": res.tool_calls.iter().map(|t| &t.name).collect::<Vec<_>>(),
            "effort": o.reasoning_effort.clone().unwrap_or(eff.reasoning_effort.clone()), "stall_cut": stall_cut,
            "content": if full { res.content.clone() } else { head(&res.content, 2000) }});
        if full {
            rec["reasoning"] = json!(res.reasoning);
            rec["tool_args"] = json!(res.tool_calls.iter().map(|t| json!({"name": t.name, "args": t.arguments})).collect::<Vec<_>>());
        }
        // 2026-11-26 bench5: nothing in a trajectory said which model served the run (the picker can change it between
        // messages). The Agent SDK's init message and every assistant message carry the model (SDK-07-03).
        // STAB-05: record and check against the active (possibly fallback) `llm` client, not `self.llm`.
        rec["model"] = json!(llm.model);
        if !res.served_model.is_empty() {
            rec["served_model"] = json!(res.served_model);
            if crate::llm::served_model_mismatch(&llm.model, &res.served_model) {
                // GH1-20-254 / GH1-20-335: fail loudly in the record and on stderr, so a run on the wrong model is seen
                rec["served_model_mismatch"] = json!(true);
                eprintln!("[arc-harness] served model {} is not the requested {}", res.served_model, llm.model);
            }
        }
        // P0-C cache-diagnostics (W038-13, GH1-20-171): where this request left the previous one's prefix
        if let Some(d) = &res.cache_divergence {
            rec["cache_divergence"] = json!(d);
        }
        self.traj.record("llm", rec);
        // the served window, for the app's context meter (Claude Code /context: used of the window); cached per process
        let window = llm.context_window().await;
        if window > 0 {
            self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).context_room = Some(window - res.prompt_tokens - res.completion_tokens);
        }
        self.emit("llm", data!("stage" => stage, "model" => llm.model.clone(), "prompt_tokens" => res.prompt_tokens, "completion_tokens" => res.completion_tokens, "context_window" => window,
            "cached_tokens" => cached_used, "input_tokens" => (res.prompt_tokens - cached_used).max(0),
            "cached_source" => if res.cached_tokens.is_some() { "server" } else { "estimate" }, "reasoning_tokens" => res.reasoning_tokens,
            "latency_s" => (res.latency_s * 100.0).round() / 100.0, "ttft_s" => (res.ttft_s * 100.0).round() / 100.0));
        Ok(res)
    }

    /// X: with a wall budget a call may produce only what fits in the time left at this run's decode rate.
    fn time_cap(&self, mt: i64) -> i64 {
        let h = &self.hooks.s;
        if !self.settings.fixes.time_capped_calls || h.max_wall_s == 0.0 {
            return mt;
        }
        let now = h.t0.elapsed().as_secs_f64();
        let dl = if h.deadline_s != 0.0 { h.deadline_s } else { h.max_wall_s };
        let end = if now < h.max_wall_s { h.max_wall_s } else { h.max_wall_s.max(dl - 10.0) };
        let (tokens, secs) = self.decode;
        let rate = if secs >= 5.0 { tokens as f64 / secs } else { DEFAULT_DECODE_TOK_S };
        // Claude Thinking & Effort docs: thinking tokens count toward max_tokens; never choke
        // a reasoning-enabled call below its thinking budget + output headroom.
        let floor = if self.effort.thinking_budget > 0 {
            (self.effort.thinking_budget + 2048).min(mt).max(1024i64.min(mt))
        } else {
            1024i64.min(mt)
        };
        floor.max(mt.min(((end - now).max(0.0) * rate) as i64))
    }

    /// max_tokens that fits the server window (window - prompt - margin), at least 1024.
    async fn output_budget(&self, want: i64, extra: &[Value], tools: &[Value]) -> i64 {
        let mut prompt = self.ctx.total_tokens() + extra.iter().map(msg_tokens).sum::<i64>();
        if !tools.is_empty() && !self.ctx.anchored() {
            prompt += estimate_tokens(&py_dumps(&Value::Array(tools.to_vec())));
        }
        let room = self.active_llm().context_window().await - prompt - self.settings.budget.context_margin_tokens;
        1024i64.max(want.min(room))
    }

    /// Files in the workspace modified since this run started (one pruned walk, at most 2,000 folders, cached per run).
    fn changed_files(&mut self) -> BTreeSet<String> {
        if let Some((t, c)) = &self.changed_cache {
            if *t == self.run_t0 {
                return c.clone();
            }
        }
        let root = PathBuf::from(&self.workdir);
        let since = std::time::UNIX_EPOCH + std::time::Duration::from_secs_f64((self.run_t0 - 1.0).max(0.0));
        let mut out = BTreeSet::new();
        let mut stack = vec![root.clone()];
        let mut visited = 0;
        'walk: while let Some(d) = stack.pop() {
            visited += 1;
            if visited > 2000 {
                break;
            }
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            let mut subdirs = vec![];
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    if !SKIP_DIRS.contains(&name.as_str()) {
                        subdirs.push(e.path());
                    }
                    continue;
                }
                if e.metadata().ok().and_then(|m| m.modified().ok()).is_some_and(|m| m >= since) {
                    if let Ok(rel) = e.path().strip_prefix(&root) {
                        out.insert(format!("/work/{}", rel.to_string_lossy().replace('\\', "/")));
                    }
                }
                if out.len() > 50 {
                    break 'walk;
                }
            }
            subdirs.reverse();
            stack.extend(subdirs);
        }
        self.changed_cache = Some((self.run_t0, out.clone()));
        out
    }

    /// Claude Code auto mode: after 3 denials in a row or 20 in a session, hand back to the user.
    fn count_denial(&mut self, denied: bool, why: &str) -> Option<String> {
        if !denied {
            self.denials_row = 0;
            return None;
        }
        self.denials_row += 1;
        self.denials_total += 1;
        self.denied_what.push(why.into());
        if self.denials_row >= DENIALS_ROW || self.denials_total >= DENIALS_TOTAL {
            let n = if self.denials_row >= DENIALS_ROW { self.denials_row } else { self.denials_total };
            let last: Vec<String> = self.denied_what.iter().rev().take(3).rev().cloned().collect();
            let mut iv = Intervention::new("denials", &pyfmt(py("prompts.DENIALS_NOTE"), &[("n", n.into()), ("why", last.join("; ").into())]), "continue");
            iv.meta.insert("row".into(), json!(self.denials_row));
            iv.meta.insert("total".into(), json!(self.denials_total));
            let text = iv.note.clone();
            self.push_iv(iv);
            if self.settings.fixes.denial_stop && !self.is_sub {
                // ENG2-09-21, W001-51: after 3 denials in a row or 20 in a chat the model is stopped and the user decides
                self.request_hook_stop("denials", &format!("I stopped after {n} blocked actions ({}). Tell me how you want to go on, or change the permission that blocks it.", last.join("; ")));
            }
            return Some(text);
        }
        None
    }

    /// After a summary the harness re-attaches the plan, the loaded skills and (auto mode) recent files and jobs.
    async fn compacted_note(&mut self) -> String {
        // P3 context-window.md:64, 69-70: project-root CLAUDE.md and unscoped rules re-read from disk; path-scoped rules
        // and subfolder CLAUDE.md load again on demand
        if let Some(pm) = self.project_mem.as_mut() {
            self.ctx.project = pm.startup_text();
            pm.reset_on_demand();
        }
        // context-window.md:65 "Auto memory: re-injected from disk": the index as it is now, with what this chat saved
        let mem_dir = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).memory_dir.clone();
        if let Some(d) = mem_dir {
            self.ctx.memory = crate::memory::index_from(&d, self.settings.gates.injection_scan_enabled);
        }
        let (todos, loaded) = {
            let st = self.tctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (st.todos.clone(), st.skills_loaded.clone())
        };
        let todo = if todos.is_empty() { String::new() } else { format!("\nYour task list:\n{}", misc::render(&todos)) };
        let (mut bodies, mut total) = (vec![], 0usize);
        for n in &loaded {
            let Some(sk) = self.skills.get(n) else { continue };
            let b: String = strip(&sk.body()).chars().take(SKILL_REINJECT_CHARS).collect();
            let b = if sk.from_folder() { crate::gates::clean_untrusted(&b, &format!("project skill {n}"), self.settings.gates.injection_scan_enabled) } else { b };
            let bl = b.chars().count();
            if total + bl > SKILL_REINJECT_TOTAL {
                break;
            }
            total += bl;
            bodies.push(format!("<skill_content name=\"{n}\">\n{b}\n</skill_content>"));
        }
        let skills = if bodies.is_empty() { String::new() } else {
            format!("\nSkills you loaded earlier (instructions re-attached; scripts are still in /work/.skills/):\n{}", bodies.join("\n"))
        };
        let (mut files, mut jobs) = (String::new(), String::new());
        if self.settings.budget.auto_compact {
            files = self.recent_files_block().await;
            jobs = self.running_jobs_block().await;
        }
        let mut n = pyfmt(crate::pytext::py_fx("prompts.COMPACTED_NOTE", self.settings.fixes.budget_context_fixes), &[("todo", todo.into()), ("skills", skills.into()), ("files", files.into()), ("jobs", jobs.into())]);
        if self.settings.fixes.budget_context_fixes {
            // A18 (compaction on demand, "how it fits": images and documents in the summarized range are gone)
            let mut imgs: Vec<String> = vec![];
            for l in std::mem::take(&mut self.ctx.dropped_images) {
                if !imgs.contains(&l) {
                    imgs.push(l);
                }
            }
            if !imgs.is_empty() {
                let shown: Vec<String> = imgs.iter().take(30).cloned().collect();
                n += &format!("\n\nPage images that were in the summarized part are no longer in your context: {}{}. Look at a \
                               page again with view_pages (or read the image file) before you rely on what it shows.",
                              shown.join(", "), if imgs.len() > 30 { format!(" and {} more", imgs.len() - 30) } else { String::new() });
            }
        }
        n
    }

    /// A8 (compaction threshold, "understanding usage": the compaction step is a sampling step of its own, billed and
    /// counted): summarizer calls go into this run's usage and their output into the budget.
    fn take_aux_usage(&mut self) {
        let (p, c, ca) = std::mem::take(&mut self.ctx.aux_usage);
        if !self.settings.fixes.budget_context_fixes || (p == 0 && c == 0) {
            return;
        }
        self.usage.prompt += p;
        self.usage.completion += c;
        self.usage.cached += ca;
        let add = self.hooks.add_aux_output(c);
        self.spent.fetch_add(add, Ordering::SeqCst);
        self.own_spent += add;
        self.traj.record("aux_usage", json!({"stage": "summarize", "prompt_tokens": p, "completion_tokens": c, "budget_add": add}));
    }

    async fn recent_files_block(&self) -> String {
        let b = &self.settings.budget;
        let (n, cap) = (b.recent_files_after_compaction.max(0) as usize, b.recent_file_max_tokens);
        let sb = self.tctx.sandbox.read().await;
        let mut out = vec![];
        for f in self.recent_files.iter().rev() {
            if out.len() >= n {
                break;
            }
            let Ok(p) = sb.host_path(f) else { continue };
            if !p.is_file() {
                continue;
            }
            match std::fs::read(&p).ok().and_then(|b| String::from_utf8(b).ok()) {
                None => out.push(format!("- {f} (binary or not UTF-8 text; open it again if you need it)")),
                Some(text) => {
                    let t = estimate_tokens(&text);
                    out.push(if t <= cap { format!("<file path=\"{f}\">\n{text}\n</file>") } else {
                        format!("- {f} (~{t} tokens, too long to re-attach; read it again if you need it)")
                    });
                }
            }
        }
        if out.is_empty() { String::new() } else { pyfmt(py("prompts.COMPACTED_FILES"), &[("body", out.join("\n").into())]) }
    }

    async fn running_jobs_block(&self) -> String {
        let mut jobs = self.tctx.jobs.lock().await;
        let mut rows = vec![];
        let now = now_s();
        for (jid, j) in jobs.jobs.iter_mut() {
            if j.proc.child.try_wait().ok().flatten().is_none() {
                rows.push(format!("- {jid}: {} (running {:.0}s)", head(&j.cmd, 200), now - j.started));
            }
        }
        if rows.is_empty() { String::new() } else { pyfmt(py("prompts.COMPACTED_JOBS"), &[("body", rows.join("\n").into())]) }
    }

    pub fn close(&self) {
        self.cmd_hooks.close(); // LOG-01-D028: pending async hooks are killed with the session
        self.emit("session_end", Map::new());
    }
}

fn truthy_v(v: Option<&Value>) -> bool {
    !crate::llm::is_falsy(v)
}

/// "ultrathink" as a word in the message (any case), as Claude Code reads it in a prompt or a skill.
/// R1: effort levels at which thinking cannot be switched off (ha-8664678.txt:27: "attempting to disable thinking at
/// xhigh or max effort returns an error").
/// Hard end of a run with a wall budget, in seconds after t0: deadline_s - 3 when a hard deadline above max_wall_s
/// is set, else max_wall_s + wrapup_s. None when there is no wall budget or wrapup_s <= 0 (enforcement off).
pub fn wall_hard_end(max_wall_s: f64, deadline_s: f64, wrapup_s: f64) -> Option<f64> {
    if max_wall_s <= 0.0 || wrapup_s <= 0.0 {
        return None;
    }
    Some(if deadline_s > max_wall_s { (deadline_s - 3.0).max(max_wall_s) } else { max_wall_s + wrapup_s })
}

/// A path or command that names a Word, Excel or PowerPoint file (.docx/.docm/.dotx, .xlsx/.xlsm, .pptx, and the
/// legacy .doc/.xls/.ppt).
pub fn mentions_office_file(text: &str) -> bool {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"(?i)\.(docx|docm|dotx|doc|xlsx|xlsm|xls|pptx|ppt)\b").unwrap()).is_match(text)
}

/// Stream cuts retried per model step before the run fails (was 2; bench3 omega dev 014 / 035 lost whole runs).
pub const STREAM_RETRY_MAX: u32 = 3;

/// A stream cut this late (seconds after the request started) means an upstream limit on how long one request may
/// run, which a resend at the same settings meets again. Bug from logs (OmegaUse dev, arc/qwen 2026-12-05): 11 stream
/// cuts in 5 runs, every one 100.4-104.3 s after the request started while a long reply was still streaming; the
/// resends at the same settings were cut again at ~101 s (officeval_016: 300 s lost, score 0.03), and only the attempt
/// with thinking off finished, in 51 s. Gateways commonly end requests at about 100 s (Cloudflare: "If your origin
/// server does not return any data after 100 seconds, we will close the connection and serve a 524 error"). So the
/// resend goes without thinking and the model is told to keep the reply short and write a long file in parts.
pub const LONG_STREAM_CUT_S: f64 = 60.0;

pub fn long_cut_note(cut_after_s: f64) -> String {
    format!(" The server ended that reply after about {:.0} s, so a reply as long is cut again: keep this one short. If \
             you are writing a long file or script, write a first part now and add the rest in later calls.", cut_after_s)
}

/// Backoff before stream-cut retry `n` (1-based): 0.5 s doubling (llm::RETRY_BASE_S, the client's own policy), with
/// up to 25 % jitter; 0 when the call's remaining time (`left_s`) would not leave 5 s for the resent request.
pub fn stream_retry_wait_s(n: u32, left_s: Option<f64>) -> f64 {
    let base = crate::llm::RETRY_BASE_S * 2f64.powi(n.saturating_sub(1) as i32);
    let jit = base * 0.25 * (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos()).unwrap_or(0) as f64 / 1e9);
    let w = base + jit;
    match left_s {
        Some(l) if l < w + 5.0 => 0.0,
        _ => w,
    }
}

/// End (seconds after t0) of tool commands in the wrap-up after the wall: the run's hard end, once max_wall_s has
/// passed (None before the wall, or with no wall budget / wrap-up enforcement).
pub fn wrapup_tool_end_s(elapsed: f64, max_wall_s: f64, hard_end_s: Option<f64>) -> Option<f64> {
    if max_wall_s <= 0.0 || elapsed < max_wall_s {
        return None;
    }
    hard_end_s
}

/// End (seconds after t0) of a model call starting at `elapsed`: a call started before max_wall_s must end by
/// max_wall_s (the in-flight step); a wrap-up call after it gets at most `wrapup_s`, never past the hard end.
/// Bug from benchmark logs: the in-flight step plus the budget_stop wrap-up step overshot max_wall_s=360 by 120-290 s.
pub fn llm_call_end_s(elapsed: f64, max_wall_s: f64, deadline_s: f64, wrapup_s: f64) -> Option<f64> {
    let hard = wall_hard_end(max_wall_s, deadline_s, wrapup_s)?;
    Some(if elapsed < max_wall_s { max_wall_s } else { hard.min(elapsed + wrapup_s) })
}

pub fn thinking_locked(reasoning_effort: &str) -> bool {
    matches!(reasoning_effort, "xhigh" | "max")
}

pub fn has_ultrathink(text: &str) -> bool {
    // LOG-01-434: not when quoted or inside a path; the word itself, any case
    let t = text.to_lowercase();
    let mut quoted = (false, false, false); // "..." '...' `...`
    let mut word = String::new();
    let mut prev = ' ';
    let mut hit = false;
    let flush = |w: &mut String, q: (bool, bool, bool), before: char, after: char, hit: &mut bool| {
        if w == "ultrathink" && !(q.0 || q.1 || q.2) && !['/', '\\', '.'].contains(&before) && !['/', '\\'].contains(&after) {
            *hit = true;
        }
        w.clear();
    };
    let chars: Vec<char> = t.chars().collect();
    let mut start_prev = ' ';
    for (i, &c) in chars.iter().enumerate() {
        if c.is_alphanumeric() {
            if word.is_empty() {
                start_prev = prev;
            }
            word.push(c);
        } else {
            flush(&mut word, quoted, start_prev, c, &mut hit);
            let next = chars.get(i + 1).copied().unwrap_or(' ');
            match c {
                '"' => quoted.0 = !quoted.0,
                '`' => quoted.2 = !quoted.2,
                // an apostrophe inside a word ("don't") is not a quote
                '\'' if !(prev.is_alphanumeric() && next.is_alphanumeric()) => quoted.1 = !quoted.1,
                _ => {}
            }
        }
        prev = c;
    }
    flush(&mut word, quoted, start_prev, ' ', &mut hit);
    hit
}

/// The Agent SDK's result fields for a run end, only with the SDK's own values: (subtype, terminal_reason, is_error,
/// stop_reason). Sources: SDK-07-75 subtypes; SDK-32-143 / SDK-30-157 terminal_reason values; SDK-07-36 "Hitting a
/// limit returns error_max_turns or error_max_budget_usd" (Arcnave's limit counts weighted tokens, the SDK's dollars:
/// same subtype); Agent SDK agent loop: "A declined response has stop_reason "refusal", usually with subtype "success"",
/// and max_tokens is a stop_reason, not a subtype (SDK-07-82).
pub fn result_subtype(stopped_by: &str) -> (&'static str, &'static str, bool, &'static str) {
    match stopped_by {
        "max_turns" => ("error_max_turns", "max_turns", true, "end_turn"),
        "budget" | "budget_stop" => ("error_max_budget_usd", "completed", true, "end_turn"),
        "length" => ("success", "completed", false, "max_tokens"),
        // SDK-32-140: is_error is true on success for stop_reason "refusal" and for an error reported instead of a reply
        "refusal" => ("success", "completed", true, "refusal"),
        "hook_stop" => ("success", "hook_stopped", false, "end_turn"),
        "cancelled" => ("error_during_execution", "aborted_streaming", true, "end_turn"),
        "context_full" => ("error_during_execution", "blocking_limit", true, "end_turn"),
        "final" | "" => ("success", "completed", false, "end_turn"),
        _ => ("success", "api_error", true, "end_turn"),
    }
}

/// A4: the line added to an answer the run did not finish.
pub fn incomplete_note(stopped_by: &str) -> String {
    let why = match stopped_by {
        "budget" | "budget_stop" => "the token budget for this message ran out",
        "length" => "the reply hit the output length limit",
        "loop_stop" => "the harness stopped repeated calls",
        other => other,
    };
    format!("[Incomplete: the work stopped before it was finished ({why}). Parts above that are not marked as checked may not \
             be verified. Reply \"continue\" to carry on from here with a fresh budget.]")
}

/// The <environment> lines for the desktop app (the user's folder and this chat's scratch folder). `wsl` (the fixes
/// are on and bash runs in the WSL sandbox): the scratch folder is named by its bash path, because the Windows form
/// does not open there (chat t_3a1359e77d, 2026-11-17: two subagents got FileNotFoundError on open("C:/Users/...")).
/// A chat's own folder under the system temp folder; its `scratchpad` subfolder is the chat's scratchpad (Claude Code:
/// `%TEMP%\claude\<project>\<session-id>\scratchpad\`). Removed with the chat's trajectory (api.rs session_delete).
pub fn scratch_home(session_id: &str) -> std::path::PathBuf {
    std::env::temp_dir().join("arcnave").join(session_id)
}

pub fn native_env_line(wsl: bool, win: &str, bash: &str, scratch: &str, scratch_bash: &str) -> String {
    let template = if wsl { py("prompts.NATIVE_WORKSPACE_LINE_WSL") } else { py("prompts.NATIVE_WORKSPACE_LINE") };
    pyfmt(template, &[("win", win.into()), ("bash", bash.into()), ("scratch", scratch.into()), ("scratch_bash", scratch_bash.into())])
}

/// The original uploads (/work/docs/<id>/<file>.<ext>, not their pages/ text) named by the [Attached] lines.
/// A name with spaces ("Screenshot 2026-11-11 210203.png", the Windows default) is matched up to a readable extension
/// (bug from chat t_6358c8a213, 2026-11-25: the space cut the path, so the screenshot was not attached and the model
/// spent a step opening it with read).
pub fn attached_paths(task: &str) -> Vec<String> {
    static R: std::sync::OnceLock<[fancy_regex::Regex; 2]> = std::sync::OnceLock::new();
    let rxs = R.get_or_init(|| {
        let exts = crate::ingest::READABLE_EXTS.iter().map(|e| fancy_regex::escape(&e[1..]).into_owned()).collect::<Vec<_>>().join("|");
        [fancy_regex::Regex::new(&format!(r#"(?i)/work/docs/[^/\s]+/(?!pages/)[^/\n]+?\.(?:{exts})(?=[.,;)'"]*(?:\s|$))"#)).unwrap(),
         fancy_regex::Regex::new(r"/work/docs/[^/\s]+/(?!pages/)[^/\s]+\.\w+").unwrap()]
    });
    let mut paths: Vec<String> = vec![];
    for line in crate::pystr::splitlines(task) {
        if line.starts_with("[Attached]") {
            for m in rxs.iter().flat_map(|rx| rx.find_iter(line).flatten()) {
                let p = m.as_str().trim_end_matches(['.', ',', ';', ')', '\'', '"']).to_string();
                if !paths.contains(&p) {
                    paths.push(p);
                }
            }
        }
    }
    paths
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bcf;

/// P1 model fallback chain (CC1-17-13): which errors move a turn to the next fallback model. Overloaded (529, 503),
/// model not found (404, LOG-01c-170) and other server errors that are left after the retries (5xx); never auth,
/// billing, rate limit, request size or transport (connection) errors.
pub fn fallback_reason(es: &str) -> Option<&'static str> {
    let status = es.strip_prefix("HTTP ").and_then(|r| r.get(..3)).and_then(|c| c.parse::<u16>().ok())?;
    match status {
        404 => Some("not_found"),
        503 | 529 => Some("overloaded"),
        500..=599 => Some("server_error"),
        _ => None,
    }
}

/// LOG-01-B061: command output that goes into a notice: ANSI escape codes and control characters (other than line
/// breaks and tabs) removed, then the untrusted-text cleaning and injection scan.
pub fn command_output(text: &str, scan: bool) -> String {
    static ANSI: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let rx = ANSI.get_or_init(|| regex::Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*(\x07|\x1b\\)").unwrap());
    let t: String = rx.replace_all(text, "").chars().filter(|c| !c.is_control() || *c == '\n' || *c == '\t').collect();
    crate::gates::clean_untrusted(&t, "background command", scan)
}

/// CC1-16-27: the text of the configured output style (`<data_dir>/output-styles/<name>.md`, front matter left out).
pub fn output_style_text(s: &Settings) -> Option<String> {
    let name: String = s.output_style.chars().filter(|c| c.is_ascii_alphanumeric() || "-_ ".contains(*c)).collect();
    if name.trim().is_empty() {
        return None;
    }
    let p = Path::new(&s.paths.data_dir).join("output-styles").join(format!("{}.md", name.trim()));
    let raw = std::fs::read_to_string(&p).ok()?;
    let body = match raw.strip_prefix("---") {
        Some(rest) => rest.split_once("\n---").map(|(_, b)| b.trim_start_matches(['-', '\r', '\n']).to_string()).unwrap_or(raw.clone()),
        None => raw,
    };
    Some(body.trim().to_string()).filter(|b| !b.is_empty())
}

/// Resolve the effective thinking budget used for client-side reasoning cap scaling.
/// When a retry clears `o.thinking_budget` to let `reasoning_effort: "low"` take effect on
/// providers that mutually exclude both fields, scale down to the low-effort cap instead of
/// falling back to the un-downgraded base effort's full budget.
fn effective_attempt_thinking_budget(
    req_budget: Option<i64>,
    req_effort: Option<&str>,
    base_budget: i64,
) -> i64 {
    if let Some(b) = req_budget {
        return b;
    }
    if req_effort == Some("low") && base_budget > 0 {
        return (base_budget / 2).clamp(1024, 2048);
    }
    base_budget
}

/// Compute per-attempt client-side reasoning bounds `(max_reasoning_chars, max_reasoning_wall_s)`.
/// Gives healthy deep reasoning full single-turn headroom (`budget.max(4000) * 6`, up to `68s`
/// bounded by remaining wall clock) so complex coding, math, and debugging turns never abort
/// prematurely, while still catching runaway streams before upstream ~90-100s disconnects.
/// The base per-attempt reasoning wall cap (seconds).
const REASONING_CAP_WALL_S: f64 = 68.0;

fn reasoning_caps_for_attempt(
    stage: &str,
    effort_reasoning: &str,
    active_thinking_budget: i64,
    rem_wall_s: Option<f64>,
    _already_downgraded: bool,
) -> (usize, f64) {
    if stage != "step" || thinking_locked(effort_reasoning) {
        return (usize::MAX, f64::INFINITY);
    }
    let max_chars = if active_thinking_budget > 0 {
        (active_thinking_budget as usize).max(4000).saturating_mul(6)
    } else {
        usize::MAX
    };
    let base_wall: f64 = REASONING_CAP_WALL_S;
    let max_wall = match rem_wall_s {
        Some(rem) => base_wall.min((rem * 0.45).max(25.0)),
        None => base_wall,
    };
    (max_chars, max_wall)
}

/// The longest the wall cap waits past REASONING_CAP_WALL_S for a thinking budget that is about to run out.
const REASONING_BUDGET_GRACE_S: f64 = 25.0;

/// Whether the per-attempt reasoning wall cap cuts now. Bug from logs (OmegaUse dev 009 / 016, TB2 llm-inference
/// batching, arc/qwen 2026-12-04): the 68 s cap cut reasoning at 12-14k characters, about 3,400-4,000 of the 4,000
/// tokens of the thinking budget the provider enforces itself (reasoning_tokens never exceeded it), so the retry spent
/// 6-15 s more and kept only the last 6,000 characters of reasoning that was seconds from ending on its own. When the
/// projected end of the budget, at the rate seen so far, is within REASONING_BUDGET_GRACE_S, the cap waits for it
/// (only when the cap is the base 68 s, not a cap shortened by the wall time left). Source: the provider's own
/// thinking_budget (Qwen / DashScope `thinking_budget`, Anthropic `budget_tokens`) is the documented way to bound
/// reasoning; the wall cap is the fallback for providers that ignore it. How much of the budget is spent comes from the
/// harness's own model-independent estimate (llm::estimate_tokens) of the streamed reasoning, not a per-model ratio.
fn wall_cap_due(elapsed_s: f64, cap_s: f64, reasoning_tokens: i64, thinking_budget: i64) -> bool {
    if elapsed_s < cap_s {
        return false;
    }
    if thinking_budget <= 0 || cap_s < REASONING_CAP_WALL_S || reasoning_tokens <= 0 {
        return true;
    }
    let left_s = elapsed_s * (thinking_budget as f64 / reasoning_tokens as f64 - 1.0);
    !(left_s <= REASONING_BUDGET_GRACE_S && elapsed_s < cap_s + REASONING_BUDGET_GRACE_S)
}

/// Latch `enable_thinking: false` for the rest of the current run on non-locked efforts only after
/// 3 consecutive runaway reasoning caps or mid-reasoning stream cuts in a row (resetting whenever
/// any turn finishes cleanly). Never disables thinking after isolated hard turns, and never leaks
/// across independent runs.
fn should_latch_thinking_off_for_run(consecutive_hits: u32, base_effort: &str) -> bool {
    !thinking_locked(base_effort) && consecutive_hits >= 3
}

/// Decide whether a `reasoning_cap_retry` should immediately disable thinking (`enable_thinking: false`)
/// rather than retrying with `reasoning_effort: "low"`. Prevents no-op retry loops when the failed
/// attempt was already at low effort, hit `wall_cap`, or occurred after an earlier stream-cut/cap
/// downgrade in the same session.
fn should_disable_thinking_on_cap(
    retries: u32,
    reason: &str,
    req_effort: Option<&str>,
    already_downgraded: bool,
    base_effort: &str,
) -> bool {
    if thinking_locked(base_effort) {
        return false;
    }
    retries >= 2
        || reason == "wall_cap"
        || req_effort == Some("low")
        || already_downgraded
}

#[cfg(test)]
mod tests_reasoning_cap {
    use super::*;

    #[test]
    fn office_files_are_recognised_in_paths_and_commands() {
        assert!(mentions_office_file("/work/report.docx"));
        assert!(mentions_office_file("cd /work && python3 -c \"import openpyxl; openpyxl.load_workbook('Sales.XLSX')\""));
        assert!(mentions_office_file("soffice --convert-to pdf deck.pptx"));
        assert!(!mentions_office_file("cat notes.md; ls /work/docs"));
        assert!(!mentions_office_file("python3 -m pip show python-docx"));
    }

    #[test]
    fn wall_cap_waits_for_a_nearly_spent_thinking_budget() {
        // the logged caps (68 s, 13,668 / 14,093 / 11,958 chars, ~3,900 / 4,000 / 3,400 tokens of a 4,000 budget) -> wait;
        // 7,726 chars (~2,200 tokens) -> cut
        assert!(!wall_cap_due(68.0, 68.0, 3_900, 4000));
        assert!(!wall_cap_due(68.0, 68.0, 4_000, 4000));
        assert!(!wall_cap_due(68.0, 68.0, 3_400, 4000));
        assert!(wall_cap_due(68.1, 68.0, 2_200, 4000));
        // the grace ends 25 s after the cap
        assert!(wall_cap_due(93.0, 68.0, 3_950, 4000));
        // a cap shortened by the wall time left, no budget, or before the cap: unchanged
        assert!(wall_cap_due(36.9, 36.9, 1_500, 4000));
        assert!(wall_cap_due(68.0, 68.0, 3_900, 0));
        assert!(!wall_cap_due(50.0, 68.0, 900, 4000));
    }

    #[test]
    fn a_late_stream_cut_is_told_to_the_model_with_its_length() {
        // the logged cuts came at 100.4-104.3 s; quick cuts (connection drops) stay below the threshold
        assert!(100.6 >= LONG_STREAM_CUT_S && 12.0 < LONG_STREAM_CUT_S);
        let n = long_cut_note(100.6);
        assert!(n.contains("about 101 s") && n.contains("write a first part now"), "{n}");
    }

    #[test]
    fn stream_retry_backoff_doubles_and_respects_the_deadline() {
        let w1 = stream_retry_wait_s(1, None);
        let w3 = stream_retry_wait_s(3, None);
        assert!((0.5..=0.625).contains(&w1), "{w1}");
        assert!((2.0..=2.5).contains(&w3), "{w3}");
        assert_eq!(stream_retry_wait_s(2, Some(3.0)), 0.0);
        assert!(stream_retry_wait_s(2, Some(60.0)) >= 1.0);
    }

    #[test]
    fn wrapup_tool_end_only_after_the_wall() {
        assert_eq!(wrapup_tool_end_s(500.0, 840.0, Some(870.0)), None);
        assert_eq!(wrapup_tool_end_s(854.6, 840.0, Some(870.0)), Some(870.0));
        assert_eq!(wrapup_tool_end_s(854.6, 0.0, Some(870.0)), None);
        assert_eq!(wrapup_tool_end_s(854.6, 840.0, wall_hard_end(840.0, 0.0, 30.0)), Some(870.0));
        assert_eq!(wrapup_tool_end_s(854.6, 840.0, wall_hard_end(840.0, 0.0, 0.0)), None);
    }

    #[test]
    fn reasoning_cap_retry_never_repeats_low_or_downgraded_attempt() {
        // First char_budget hit on medium effort steps down to low instead of disabling thinking.
        assert!(!should_disable_thinking_on_cap(1, "char_budget", Some("medium"), false, "medium"));
        // Already at low effort -> disable thinking immediately (no no-op retry).
        assert!(should_disable_thinking_on_cap(1, "char_budget", Some("low"), false, "medium"));
        // Session already downgraded on an earlier turn -> disable thinking immediately.
        assert!(should_disable_thinking_on_cap(1, "char_budget", Some("medium"), true, "medium"));
        // Wall cap always disables thinking when not locked.
        assert!(should_disable_thinking_on_cap(1, "wall_cap", Some("medium"), false, "medium"));
        // Second retry always disables thinking when not locked.
        assert!(should_disable_thinking_on_cap(2, "char_budget", Some("medium"), false, "medium"));
        // Locked efforts (xhigh/max) never disable thinking.
        assert!(!should_disable_thinking_on_cap(2, "wall_cap", Some("low"), true, "xhigh"));
    }

    #[test]
    fn reasoning_caps_preserve_healthy_deep_reasoning_headroom() {
        let (c_std, w_std) = reasoning_caps_for_attempt("step", "medium", 4000, Some(240.0), false);
        assert_eq!(c_std, 24000);
        assert!((w_std - 68.0).abs() < 1e-6);

        let (c_step2_low, w_step2_low) = reasoning_caps_for_attempt("step", "medium", 2000, Some(240.0), true);
        assert_eq!(c_step2_low, 24000);
        assert!((w_step2_low - 68.0).abs() < 1e-6);

        // Tight remaining wall clock bounds wall cap at max(25s, 45% of remaining).
        let (_, w_tight) = reasoning_caps_for_attempt("step", "medium", 4000, Some(80.0), false);
        assert!((w_tight - 36.0).abs() < 1e-6);

        let (c_hi, w_hi) = reasoning_caps_for_attempt("step", "high", 8000, Some(240.0), false);
        assert_eq!(c_hi, 48000);
        assert!((w_hi - 68.0).abs() < 1e-6);

        let (c_lock, w_lock) = reasoning_caps_for_attempt("step", "xhigh", 16000, Some(240.0), true);
        assert_eq!(c_lock, usize::MAX);
        assert!(w_lock.is_infinite());
    }

    #[test]
    fn runaway_latch_requires_three_consecutive_hits_and_never_triggers_on_locked_efforts() {
        assert!(!should_latch_thinking_off_for_run(0, "medium"));
        assert!(!should_latch_thinking_off_for_run(1, "medium"));
        assert!(!should_latch_thinking_off_for_run(2, "medium"));
        assert!(should_latch_thinking_off_for_run(3, "medium"));
        assert!(should_latch_thinking_off_for_run(3, "high"));
        assert!(!should_latch_thinking_off_for_run(3, "xhigh"));
        assert!(!should_latch_thinking_off_for_run(3, "max"));
    }

    #[test]
    fn low_effort_retry_without_explicit_budget_uses_stepped_down_cap() {
        assert_eq!(effective_attempt_thinking_budget(None, Some("low"), 4000), 2000);
        assert_eq!(effective_attempt_thinking_budget(None, Some("low"), 8000), 2048);
        assert_eq!(effective_attempt_thinking_budget(None, Some("medium"), 4000), 4000);
        assert_eq!(effective_attempt_thinking_budget(Some(1500), Some("low"), 4000), 1500);
        assert_eq!(effective_attempt_thinking_budget(None, Some("low"), 0), 0);
    }
}

