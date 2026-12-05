//! Central configuration (port of harness/config.py).
//!
//! Loaded from, in priority order: environment variables (ARCNAVE_*), a YAML file given by ARCNAVE_CONFIG (or the
//! path passed in), and the defaults below. Same keys, same defaults and same coercion rules as the Python harness,
//! so the existing config.yaml / config.desktop.yaml files load unchanged.
//!
//! Fixes over the Python version (each reproduced first, see BUGS.md):
//!  - C1 `paths.data_dir` set in YAML now moves the paths under it that the file does not set itself (Python moved
//!    them only for ARCNAVE_DATA_DIR; the YAML value left workspaces/trajectories in the repo).
//!  - C2 a partial `efforts.<name>` override is merged over the existing profile; a new effort with missing fields
//!    is an error that names them (Python raised a bare TypeError).
//!  - C3 the optional float settings (nothink_*, vision_temperature) are coerced like every other number (Python kept
//!    "0.7" as a string, which then went into the request body as a string).
//!  - C4 a bad ARCNAVE_PORT is an error that names the variable.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LlmConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub api_key_file: String,
    pub timeout_s: i64,
    pub max_retries: i64,
    pub max_model_len: i64,
    pub default_effort: String,
    pub use_thinking_budget: bool,
    pub temperature: f64,
    pub top_p: f64,
    pub top_k: i64,
    pub min_p: f64,
    pub presence_penalty: f64,
    pub nothink_temperature: Option<f64>,
    pub nothink_top_p: Option<f64>,
    pub nothink_presence_penalty: Option<f64>,
    pub template: String,
    pub vision_temperature: Option<f64>,
    pub image_max_tokens: i64,
    /// Whether this endpoint's protocol needs the current tool loop's past thinking sent back (DeepSeek and Kimi
    /// thinking with tool calls, Anthropic signed thinking blocks). true (default) keeps it all; false lets
    /// fixes.loop_thinking_keep_last drop older steps' thinking. A protocol property of the endpoint, set per endpoint
    /// or per `models` entry, never inferred from the model name.
    pub reasoning_replay_required: bool,
    /// Long side (px) of the images this model is sent (read, attached uploads, PDF pages); 0 = the
    /// ingest.agent_image_long_side_px default. Claude vision docs: resize to the model's limit before sending, since
    /// larger images only add time to first token. 2026-11-26 measured on qwen3.8-flash (10 images, cached prompt):
    /// 2000 px 16.1 s, 1568 px 10.5 s to the first chunk, because the provider re-reads every image on every request.
    pub image_long_side_px: i64,
    /// Most tokens one call may spend on thinking; 0 = no cap (the model's own choice, as before). Claude Code's
    /// MAX_THINKING_TOKENS: "Fixed token budget for extended thinking. Claude Code caps it at one token below the
    /// request's max output tokens and never below 1,024." Anthropic's extended-thinking page: "For complex tasks,
    /// start with a larger budget of 16,000 tokens or more"; "Pushing the model to think beyond 32k tokens produces
    /// long-running requests that can hit system timeouts". Used by the Model Studio template (`thinking_budget`,
    /// checked live on qwen3.8-flash 2026-11-26: thinking stops at the budget and the answer follows). Bug from logs,
    /// Terminal-Bench 2026-11-26: single calls of 499 s, 609 s and 1,020 s (24,549 to 34,770 thinking tokens) inside
    /// 870 s and 2,328 s tasks, and a first call that thought for 750 of 870 s.
    pub max_thinking_tokens: i64,
    /// P0-A api-timeout (CC2-24-23 `API_FORCE_IDLE_TIMEOUT`, CC2-24-38): seconds a streamed reply may send no bytes
    /// before it is cut; 0 = no idle cut ("off" for a slow gateway or a local model). Default 300 = Claude Code's
    /// 5-minute body idle timeout.
    pub stream_idle_s: i64,
    /// P0-A api-timeout (CC1-21-10, CC2-24-179): a streamed request whose response headers have not arrived after this
    /// many seconds is cut and sent again once; 0 = off (wait the whole timeout_s). Claude Code: 180 s on the direct
    /// Anthropic API; off on gateways it does not know.
    pub first_byte_timeout_s: i64,
    /// P1 2026-11-28 model fallback chain (CC1-17-13, CC2-17-13, SDK-05-09/10, LOG-01c-170): `models:` row ids tried in
    /// order (at most 3, distinct, not the primary) when the primary is overloaded, unavailable, not found or answers
    /// a non-retryable server error, and when it refuses (BUILD-20-06, W045-34); empty = no other model
    pub fallback_models: Vec<String>,
    /// P1 2026-11-28 (CC2-17-18, W017-32, LOG2E-W37-03): the highest reasoning effort sent (none | minimal | low |
    /// medium | high | xhigh | max); empty or "max" = no cap
    pub max_effort: String,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:8000/v1".into(),
            model: "qwen3.8-27b".into(),
            api_key: "EMPTY".into(),
            api_key_file: String::new(),
            timeout_s: 600,
            max_retries: 2,
            max_model_len: 131072,
            default_effort: "medium".into(),
            use_thinking_budget: true,
            temperature: 0.6,
            top_p: 0.95,
            top_k: 20,
            min_p: 0.0,
            presence_penalty: 0.0,
            nothink_temperature: None,
            nothink_top_p: None,
            nothink_presence_penalty: None,
            template: "qwen".into(),
            vision_temperature: None,
            image_max_tokens: 0,
            reasoning_replay_required: true,
            image_long_side_px: 0,
            max_thinking_tokens: 0,
            stream_idle_s: 300,
            first_byte_timeout_s: 0,
            fallback_models: vec![],
            max_effort: String::new(),
        }
    }
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct SandboxConfig {
    /// P3 2026-11-28 (CC2-24-146): command substring -> how many times per chat a bash command containing it may run
    pub script_caps: BTreeMap<String, i64>,
    pub backend: String,
    pub fail_closed: bool,
    pub network: bool,
    pub timeout_s: i64,
    pub memory_mb: i64,
    pub cpu_seconds: i64,
    pub max_file_mb: i64,
    pub max_output_chars: i64,
    pub ro_binds: Vec<String>,
    pub proxy_domains: Vec<String>,
    pub web_domains: Vec<String>,
    pub native_isolation: String,
    pub wsl_distro: String,
    pub wsl_web_domains: Vec<String>,
    /// Rust only (2026-11-17): with the WSL sandbox each chat gets its own writable /tmp (see Sandbox::wsl_prepare)
    pub wsl_private_tmp: bool,
    /// Rust only (2026-11-18, owner "strict + log"): Claude Code's sandbox.failIfUnavailable. When the WSL sandbox
    /// probe fails, the chat stops with the reason instead of running bash on Windows unsandboxed.
    pub wsl_fail_if_unavailable: bool,
    /// Rust only (2026-11-28, owner "Aama, neekku"): Claude Code's sandbox auto-allow mode for the delete gate
    /// (sandboxing.md:185-197). A bash command that runs inside the WSL sandbox in a chat's own git workspace is not
    /// asked for its rm / rmdir / shred / truncate / unlink (approvals::sandboxed_delete_ok).
    pub auto_allow_deletes: bool,
    /// P1 2026-11-25, Claude Code's sandbox.filesystem (sandboxing.md:266-297; settings-reference.md:1470-1491 path
    /// prefixes). Merged into the WSL `srt` settings (Sandbox::wsl_prepare). Empty = today's lists only.
    pub filesystem: SandboxFilesystem,
    /// Claude Code's sandbox.network.deniedDomains (sandboxing.md:33, 698): blocked for sandboxed commands even inside
    /// an allowed wildcard. Written in YAML as `sandbox.network: {denied_domains: [...]}` too (sandbox.network stays
    /// the on/off switch when it is true / false).
    pub denied_domains: Vec<String>,
    /// Claude Code's sandbox.credentials (sandboxing.md:403-442): `deny` entries only (`mask` is not ported and is
    /// ignored with a warning).
    pub credentials: SandboxCredentials,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SandboxFilesystem {
    pub allow_write: Vec<String>,
    pub deny_write: Vec<String>,
    pub deny_read: Vec<String>,
    pub allow_read: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct SandboxCredentials {
    /// {path, mode}: a `deny` file joins denyRead (sandboxing.md:407)
    pub files: Vec<CredentialEntry>,
    /// {name, mode}: a `deny` variable is unset before each sandboxed command (sandboxing.md:407)
    pub env_vars: Vec<CredentialEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CredentialEntry {
    pub path: String,
    pub name: String,
    pub mode: String,
}

impl Default for CredentialEntry {
    fn default() -> Self {
        Self { path: String::new(), name: String::new(), mode: "deny".into() }
    }
}

/// P1 2026-11-25, Claude Code's `permissions` settings (settings-reference.md:905-1045; permissions.md:48-89).
/// Defaults reproduce the harness before P1: no rules, mode "default" (the approval gate's own interactive mode).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PermissionsConfig {
    /// default | acceptEdits | plan | dontAsk | bypassPermissions (permission-modes.md:20-26; `manual` = default;
    /// `auto` is not ported and runs as default with a warning)
    pub default_mode: String,
    pub allow: Vec<String>,
    pub ask: Vec<String>,
    pub deny: Vec<String>,
    /// more working directories (permissions.md:691-699): read-only commands and acceptEdits reach them and the WSL
    /// sandbox may write there (sandboxing.md:266)
    pub additional_directories: Vec<String>,
    /// the folder of the config file the rules came from: where a `/path` rule anchors (permissions.md:404-412)
    #[serde(skip)]
    pub config_dir: String,
}

impl Default for PermissionsConfig {
    fn default() -> Self {
        Self { default_mode: "default".into(), allow: vec![], ask: vec![], deny: vec![], additional_directories: vec![],
               config_dir: String::new() }
    }
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            backend: "bwrap".into(),
            fail_closed: true,
            network: false,
            timeout_s: 120,
            memory_mb: 4096,
            cpu_seconds: 300,
            max_file_mb: 2048,
            max_output_chars: 1_000_000,
            ro_binds: strs(&["/usr", "/lib", "/lib64", "/bin", "/sbin", "/etc/alternatives", "/etc/ssl", "/etc/python3",
                             "/etc/matplotlibrc", "/etc/fonts", "/etc/libreoffice"]),
            proxy_domains: vec![],
            web_domains: strs(&["*"]),
            native_isolation: String::new(),
            wsl_distro: "Ubuntu-24.04".into(),
            wsl_web_domains: strs(&["pypi.org", "files.pythonhosted.org", "registry.npmjs.org", "github.com",
                                    "*.github.com", "*.githubusercontent.com", "nodejs.org"]),
            wsl_private_tmp: false,
            wsl_fail_if_unavailable: false,
            auto_allow_deletes: false,
            filesystem: SandboxFilesystem::default(),
            denied_domains: vec![],
            credentials: SandboxCredentials::default(),
            script_caps: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BudgetConfig {
    pub max_steps: i64,
    pub max_wall_s: i64,
    pub deadline_margin_frac: f64,
    pub deadline_margin_min_s: i64,
    pub max_total_tokens: i64,
    pub cached_prompt_weight: f64,
    pub budget_reminder_interval: f64,
    pub budget_notes: bool,
    pub max_tool_calls_per_step: i64,
    pub stuck_action_observation: i64,
    pub stuck_action_error: i64,
    pub stuck_window: i64,
    pub max_verifications: i64,
    pub max_solve_runs: i64,
    pub same_error_repeats: i64,
    pub mask_observations_after_tokens: i64,
    pub keep_last_turns_unmasked: i64,
    pub summarize_after_tokens: i64,
    pub hard_context_limit_tokens: i64,
    pub context_margin_tokens: i64,
    pub read_tool_max_tokens: i64,
    pub tool_output_max_tokens: i64,
    pub auto_compact: bool,
    pub auto_compact_window: i64,
    pub auto_compact_reserve_tokens: i64,
    pub clear_tool_results_after_tokens: i64,
    pub recent_files_after_compaction: i64,
    pub recent_file_max_tokens: i64,
    pub parallel_read_only: bool,
    /// A1 (2026-11-17): expected spend of one subagent, used to refuse spawns that would pass the cap before any
    /// subagent of this message has finished. Default = the largest of 11 measured desktop subagents (counted the A2
    /// way): Task budgets "size the budget from measured usage"; Agent SDK agent loop "leave headroom".
    pub subagent_spend_estimate_tokens: i64,
    /// B2 (owner 2026-11-22 "proven fix", docs only): turn cap for each subagent run, 0 = none. Claude Code subagent
    /// `maxTurns` (sub-agents, "Supported frontmatter fields"; tools-reference "To cap how many turns a subagent runs"):
    /// the subagent stops at the limit and its output comes back marked partial; the parent can resume it.
    pub subagent_max_steps: i64,
    /// P0-A (W050-5): a note after each step with the tokens left of max_total_tokens. Off by default (GH1-20-77).
    pub token_countdown: bool,
    /// Wall-budget enforcement (bug from benchmark logs: max_wall_s=360 runs took 480-650 s). With a wall budget,
    /// a model call in flight at max_wall_s is cut there (keeping its streamed text), and each wrap-up call after it
    /// gets at most this many seconds (and never past deadline_s - 3 when a hard deadline is set). 0 = off.
    pub wrapup_timeout_s: i64,
}

impl Default for BudgetConfig {
    fn default() -> Self {
        Self {
            max_steps: 40,
            max_wall_s: 900,
            deadline_margin_frac: 0.10,
            deadline_margin_min_s: 60,
            max_total_tokens: 600_000,
            cached_prompt_weight: 0.1,
            budget_reminder_interval: 0.1,
            budget_notes: true,
            max_tool_calls_per_step: 1,
            stuck_action_observation: 4,
            stuck_action_error: 3,
            stuck_window: 20,
            max_verifications: 2,
            max_solve_runs: 3,
            same_error_repeats: 2,
            mask_observations_after_tokens: 60_000,
            keep_last_turns_unmasked: 6,
            summarize_after_tokens: 85_000,
            hard_context_limit_tokens: 100_000,
            context_margin_tokens: 4_096,
            read_tool_max_tokens: 8_000,
            tool_output_max_tokens: 8_000,
            auto_compact: false,
            auto_compact_window: 0,
            auto_compact_reserve_tokens: 33_000,
            clear_tool_results_after_tokens: 100_000,
            recent_files_after_compaction: 5,
            recent_file_max_tokens: 5_000,
            parallel_read_only: false,
            subagent_spend_estimate_tokens: 115_000,
            subagent_max_steps: 0, // Agent SDK default: no limit; config.desktop.yaml sets it
            token_countdown: false,
            wrapup_timeout_s: 30,
        }
    }
}

/// Perplexity-style effort mode -> harness knobs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EffortProfile {
    pub reasoning_effort: String,
    pub thinking_budget: i64,
    pub max_tokens: i64,
    pub max_steps: i64,
    pub subagents_allowed: i64,
    pub plan_preview: bool,
}

impl EffortProfile {
    fn new(re: &str, tb: i64, mt: i64, ms: i64, sa: i64, pp: bool) -> Self {
        Self { reasoning_effort: re.into(), thinking_budget: tb, max_tokens: mt, max_steps: ms, subagents_allowed: sa,
               plan_preview: pp }
    }
}

pub fn default_efforts() -> BTreeMap<String, EffortProfile> {
    let mut m = BTreeMap::new();
    // Economy/fast preset: disables reasoning tokens across templates for low-cost routine tasks and Q&A.
    m.insert("fast".into(), EffortProfile::new("none", 0, 8192, 40, 0, false));
    m.insert("light".into(), EffortProfile::new("low", 2048, 8192, 40, 0, false));
    m.insert("standard".into(), EffortProfile::new("medium", 6000, 32768, 40, 2, true));
    m.insert("high".into(), EffortProfile::new("medium", 12000, 32768, 60, 4, true));
    // R1 2026-11-28: Claude's fourth level, Extra high (xhigh), between High and Max (ha-8664678.txt:17-19)
    m.insert("xhigh".into(), EffortProfile::new("xhigh", 16000, 65536, 70, 6, true));
    m.insert("ultra".into(), EffortProfile::new("xhigh", 24000, 65536, 80, 8, true));
    m
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PathsConfig {
    pub data_dir: String,
    pub workspaces_dir: String,
    pub trajectories_dir: String,
    pub skills_dir: String,
    pub memory_dir: String,
    pub index_db: String,
    pub queue_db: String,
    pub uploads_dir: String,
}

impl PathsConfig {
    pub fn under(root: &Path) -> Self {
        let data = root.join("data");
        let mut p = Self { skills_dir: s(&root.join("skills")), ..Self::empty() };
        p.set_data_dir(&data);
        p
    }
    fn empty() -> Self {
        Self { data_dir: String::new(), workspaces_dir: String::new(), trajectories_dir: String::new(),
               skills_dir: String::new(), memory_dir: String::new(), index_db: String::new(), queue_db: String::new(),
               uploads_dir: String::new() }
    }
    /// data_dir and every path that lives under it (what Python did for ARCNAVE_DATA_DIR).
    fn set_data_dir(&mut self, d: &Path) {
        self.data_dir = s(d);
        self.workspaces_dir = s(&d.join("workspaces"));
        self.trajectories_dir = s(&d.join("trajectories"));
        self.memory_dir = s(&d.join("memory"));
        self.index_db = s(&d.join("index.sqlite"));
        self.queue_db = s(&d.join("queue.sqlite"));
        self.uploads_dir = s(&d.join("uploads"));
    }
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self::under(&install_root())
    }
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// The harness folder (Python: the parent of the `harness` package). ARCNAVE_ROOT, else the current directory: the
/// desktop app starts the harness from D:\arcnave\harness.
pub fn install_root() -> PathBuf {
    std::env::var_os("ARCNAVE_ROOT").map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct IngestConfig {
    pub vlm_parallel: i64,
    pub vlm_long_side_px: i64,
    pub vlm_page_max_tokens: i64,
    pub vlm_min_chars: i64,
    pub vlm_temperatures: Vec<f64>,
    pub min_text_chars_for_text_route: i64,
    pub max_pages_per_view: i64,
    pub tamil_vlm_on_defects: bool,
    pub tamil_defect_threshold: f64,
    pub parser_backend: String,
    pub parser_url: String,
    pub parser_model: String,
    pub parser_mode: String,
    pub parser_dpi: i64,
    pub parser_parallel: i64,
    pub parser_timeout_s: i64,
    pub parser_prompt_c2: bool,
    pub parser_runaway_guard: bool,
    pub parser_max_tokens: i64,
    pub parser_thinking: bool,
    pub parser_format_lines: bool,
    pub scan_route: String,
    pub layout_text: bool,
    pub auto_rotate: bool,
    pub agent_image_long_side_px: i64,
    pub agent_image_max_bytes: i64,
    /// an image sent to the model above this many bytes is encoded again as JPEG when that is smaller (docs.rs
    /// compact_image; DashScope hung on 1.4 MB PNGs); 0 = off
    pub agent_image_compact_bytes: i64,
    pub agent_image_max_pages: i64,
    pub agent_images_keep_last: i64,
    pub agent_images_keep_low: i64,
    pub attach_pdf_pages: i64,
    pub attach_max_window_frac: f64,
    pub attach_max_tokens: i64,
}

impl Default for IngestConfig {
    fn default() -> Self {
        Self {
            vlm_parallel: 6,
            vlm_long_side_px: 2800,
            vlm_page_max_tokens: 8000,
            vlm_min_chars: 20,
            vlm_temperatures: vec![0.1, 0.3, 0.5],
            min_text_chars_for_text_route: 200,
            max_pages_per_view: 8,
            tamil_vlm_on_defects: true,
            tamil_defect_threshold: 0.03,
            parser_backend: "off".into(),
            parser_url: String::new(),
            parser_model: String::new(),
            parser_mode: "double".into(),
            parser_dpi: 150,
            parser_parallel: 4,
            parser_timeout_s: 600,
            parser_prompt_c2: false,
            parser_runaway_guard: false,
            parser_max_tokens: 8000,
            parser_thinking: false,
            parser_format_lines: false,
            scan_route: "transcribe".into(),
            layout_text: false,
            auto_rotate: false,
            agent_image_long_side_px: 2000,
            agent_image_max_bytes: 2_000_000,
            agent_image_compact_bytes: 150_000,
            agent_image_max_pages: 20,
            agent_images_keep_last: 40,
            agent_images_keep_low: 30,
            attach_pdf_pages: 20,
            attach_max_window_frac: 0.5,
            attach_max_tokens: 60_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BrowserConfig {
    pub python: String,
    pub allowed_domains: Vec<String>,
    pub timeout_s: i64,
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            python: String::new(),
            allowed_domains: strs(&["cdnjs.cloudflare.com", "cdn.jsdelivr.net", "unpkg.com", "cdn.tailwindcss.com",
                                    "code.jquery.com", "fonts.googleapis.com", "fonts.gstatic.com"]),
            timeout_s: 90,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ManimConfig {
    pub python: String,
    pub font: String,
    pub quality: String,
    pub timeout_s: i64,
}

impl Default for ManimConfig {
    fn default() -> Self {
        Self { python: String::new(), font: "Nirmala UI".into(), quality: "low_quality".into(), timeout_s: 120 }
    }
}

/// fixes-v1 flags (Python FixesConfig); same names, same defaults. Env: ARCNAVE_FIX_<NAME>=1.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct FixesConfig {
    pub env_probe: bool,
    pub medium_effort: bool,
    pub truncation_guard: bool,
    pub truncation_max_rounds: i64,
    pub repetition_trigger: bool,
    pub background_exec: bool,
    pub bash_benign_exit1: bool,
    pub background_poll_max_s: i64,
    pub spill_steering: bool,
    pub clear_tool_results: bool,
    pub clear_keep: i64,
    pub clear_at_least_tokens: i64,
    pub clear_exclude_tools: Vec<String>,
    pub progress_draft: bool,
    pub soft_budget: bool,
    pub completion_gate: bool,
    pub announce_retry: bool,
    pub open_todo_check: bool,
    pub gate_max_rejections: i64,
    pub gate_max_rejections_late: i64,
    pub keep_loop_thinking: bool,
    pub keep_prior_thinking: bool,
    pub clear_warning: bool,
    pub clear_warning_frac: f64,
    pub stream_retry: bool,
    pub prompt_reflect: bool,
    pub prompt_visual_explain: bool,
    pub prompt_student_safety: bool,
    pub picture_job: bool,
    pub prompt_output_limit: bool,
    pub prompt_claim_check: bool,
    pub patch_in_place: bool,
    pub container_paths: bool,
    pub container_env_line: bool,
    pub keep_services: bool,
    pub bash_shell: bool,
    pub time_capped_calls: bool,
    pub full_trace: bool,
    pub scan_check: bool,
    /// 2026-11-17 budget / context fixes A1-A24 (docs/reference/anthropic-raw/research_notes/Agent budget and context
    /// limits audit/00-merged-gap-list.md). Default off = Python's behaviour (parity tests); config.desktop.yaml turns it on.
    pub budget_context_fixes: bool,
    /// 2026-11-18 Claude Code's tool search: rarely used tools leave the first request until tool_search loads them
    pub defer_tools: bool,
    /// 2026-11-18 explicit prompt cache: cache_control on the system prompt and the last message (Claude Code's
    /// breakpoints); Model Studio (dashscope template) only
    pub explicit_cache: bool,
    /// 2026-11-18 Claude Code's task-list reminder: a note after several tool calls without todo_write
    pub todo_reminder: bool,
    /// P1 2026-11-28 (W045-13, BUILD-36-32): a progress-update reminder after 5 tool steps with no text for the user
    pub progress_reminder: bool,
    /// P1 2026-11-28 (CC1-01-29, CC1-05-33, SDK-19-66): a note on the next step when a file read earlier in the chat
    /// changed on disk after that read (a command, another program or the user)
    pub file_changed_reminder: bool,
    /// 2026-11-22 owner: "arcnave only tools ah remove paniru": the tools Claude Code has no counterpart for
    /// (pytext::ARCNAVE_ONLY_TOOLS) are not offered, tool_search goes with them (nothing is deferred any more), and
    /// harness texts that name them are reworded (pytext::cto_text). Off = the tools are back.
    pub claude_tools_only: bool,
    /// 2026-11-26 bench5 (freon_72c06643: a value read on a web page went out with no source, in place of the run's own
    /// result): two <grounding> lines, name the page a web fact comes from and keep a computed and a found value apart
    /// (prompts.WEB_SOURCES_LINES, and api.WEB_SOURCES_NOTE in the per-message Web note; web search tool docs "Citations", research_lead_agent.md:147-148)
    pub prompt_web_sources: bool,
    /// 2026-11-26 bench5 (the injection warning on 21 of 93 fetches, set off by MediaWiki's "Upload file" menu link):
    /// web_fetch warns the agent when the text that enters its context (the extraction answer) looks like an
    /// instruction, not whenever the page it never sees does; the extraction call keeps the page-level warning
    /// (Claude Code auto mode: the probe "screens the result before the agent sees it", ENG2-09-03)
    pub fetch_scan_result: bool,
    /// P1 2026-11-28 (SDK-32-197): grep's paging note gives the total before head_limit / offset and the limit and
    /// offset applied
    pub grep_totals: bool,
    /// P1 2026-11-28 (ENG2-09-21, W001-51): the run ends and hands back to the user at the denial threshold
    pub denial_stop: bool,
    /// P1 2026-11-28 (LOG-01-120, SDK-30-292/293): a notice when a background job that no Monitor watches has ended
    pub job_end_notice: bool,
    /// P1 2026-11-28 (LOG-01-442, CC1-21-11, BUILD-21-06, BUILD-34-22): a stream cut after some text keeps the text,
    /// marked incomplete, and the model is asked to continue from where it ended (at most 3 times)
    pub keep_partial_stream: bool,
    /// 2026-11-28 owner ("unwanted ah neraya info"): a short reply-style reminder at the end of every chat message
    /// (prompts_p0b::REPLY_STYLE_NOTE). Anthropic, Prompting Claude Opus 5 "Response length and verbosity": in a long
    /// system prompt pair the conciseness rule with a short reminder near the end; the long_conversation_reminder is
    /// appended to the person's message (Opus 5.5 system prompt); measured here 2026-11-26 (bench5): per-message rules held
    pub reply_style_note: bool,
    /// 2026-11-28 owner ("complete system prompt rewrite ... gpt 6.2 astra mari"): the main chat uses
    /// prompts_rw::SYSTEM, written in the GPT-6.2 Astra guidance layout, in place of bcf:prompts.SYSTEM + prompts_p0b
    pub system_rewrite: bool,
    /// 2026-11-28 owner ("claude la iruka mari implement paniru"): the model keeps the user's memory itself with the
    /// `memory` tool (tools/memory.rs): a MEMORY.md index plus one file per memory, saved during the chat. Off = the
    /// earlier design (a note after each run, a nightly merge into one 2,000-character MEMORY.md).
    pub memory_tool: bool,
    /// 2026-12-05 (an office formatting task, arc/qwen: 46 tool calls / 2.49M prompt tokens on a format task, a
    /// hand-written raw-XML script patched 14 times; Anthropic prompting guide "Avoid over-engineering"): the first time
    /// a chat touches an Office file, one short note on doing the simplest edit with the document libraries and
    /// verifying once (prompts_p0b::OFFICE_PROPORTION_NOTE)
    pub office_proportion_note: bool,
    /// 2026-12-05 (terminal tasks, arc/qwen: 30-40 step runs of ~2M prompt tokens, where each step's 3-4k tokens of
    /// thinking go back for the rest of the tool loop): when the endpoint does not need past thinking sent back
    /// (llm.reasoning_replay_required: false), keep the thinking of only the last N assistant steps of the current
    /// turn (0 = keep all, the earlier behaviour). Older steps' thinking is dropped in batches of at least
    /// loop_thinking_trim_at_least_tokens, so the cached prefix changes only now and then. Qwen3 model card, best
    /// practices: "the historical model output should only include the final output part and does not need to include
    /// the thinking content".
    pub loop_thinking_keep_last: i64,
    pub loop_thinking_trim_at_least_tokens: i64,
}

impl Default for FixesConfig {
    fn default() -> Self {
        Self {
            env_probe: false, medium_effort: false, truncation_guard: false, truncation_max_rounds: 3,
            repetition_trigger: false, background_exec: false, bash_benign_exit1: false, background_poll_max_s: 300,
            spill_steering: false, clear_tool_results: false, clear_keep: 3, clear_at_least_tokens: 10_000,
            clear_exclude_tools: vec![], progress_draft: false, soft_budget: false, completion_gate: false,
            announce_retry: true, open_todo_check: true, gate_max_rejections: 2, gate_max_rejections_late: 1,
            keep_loop_thinking: false, keep_prior_thinking: false, clear_warning: false, clear_warning_frac: 0.85,
            stream_retry: false, prompt_reflect: false, prompt_visual_explain: false, prompt_student_safety: false,
            picture_job: false, prompt_output_limit: false, prompt_claim_check: false, patch_in_place: false,
            container_paths: false, container_env_line: false, keep_services: false, bash_shell: false,
            time_capped_calls: false, full_trace: false, scan_check: false, budget_context_fixes: false,
            defer_tools: false, explicit_cache: false, todo_reminder: false, progress_reminder: false, file_changed_reminder: false, claude_tools_only: false,
            prompt_web_sources: false, fetch_scan_result: false, grep_totals: false, denial_stop: false, job_end_notice: false, keep_partial_stream: false, reply_style_note: false, system_rewrite: false, memory_tool: false,
            office_proportion_note: false, loop_thinking_keep_last: 0, loop_thinking_trim_at_least_tokens: 12_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WebConfig {
    pub fetch_enabled: bool,
    pub fetch_max_chars: i64,
    pub fetch_timeout_s: i64,
    pub fetch_cache_ttl_s: i64,
    pub search_url: String,
    pub search_start_cmd: Vec<String>,
    pub search_stop_cmd: Vec<String>,
    pub search_max_per_session: i64,
    pub search_results: i64,
    /// web_browser (tools/browser.rs): "auto" = on when node, Playwright and Chromium are found; "off" hides it
    pub browser: String,
    /// "open" (default): web_fetch / web_browser open any public http(s) URL, as Claude Code's WebFetch takes any URL;
    /// "strict": only URLs from the user, a web_search result or a page opened in this chat (tools/web.rs url_gate)
    pub url_policy: String,
    /// web_browser resources (tools/browser_driver.js LIM): chats with an open browser context at once (least
    /// recently used closed first), tabs per chat, minutes idle before a chat's context closes, and the memory (PSS) of
    /// the whole Chromium tree in MB above which idle contexts close and then Chromium restarts (0 = no guard).
    /// A chat's contexts also close when its run ends; cookies are kept. Production bug of 2026-12-05 (3.7 GB leak).
    pub browser_max_contexts: u32,
    pub browser_max_tabs: u32,
    pub browser_idle_min: u32,
    pub browser_max_rss_mb: u32,
    /// Contact (e.g. "Example Org ops@example.org") that web_fetch adds to its User-Agent; empty (default) = none.
    /// SEC EDGAR fair access (https://www.sec.gov/os/accessing-edgar-data): "Please declare your user agent in request
    /// headers", sample "Sample Company Name AdminContact@<sample company domain>.com"; its 403 page says "Please declare your traffic by updating your user agent to include
    /// company specific information." Off by default so no address is sent unless the owner sets one.
    pub fetch_contact: String,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self { fetch_enabled: true, fetch_max_chars: 100_000, fetch_timeout_s: 300, fetch_cache_ttl_s: 900,
               search_url: String::new(), search_start_cmd: vec![], search_stop_cmd: vec![],
               search_max_per_session: 200, search_results: 10, browser: "auto".into(),
               url_policy: "open".into(), browser_max_contexts: 4, browser_max_tabs: 5, browser_idle_min: 10,
               browser_max_rss_mb: 1536, fetch_contact: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GatesConfig {
    pub pii_enabled: bool,
    pub pii_tracer_url: String,
    pub injection_scan_enabled: bool,
    pub decider_url: String,
    pub require_approval_for: Vec<String>,
    pub always_ask: Vec<String>,
    pub protected_scopes: Vec<String>,
}

impl Default for GatesConfig {
    fn default() -> Self {
        Self { pii_enabled: true, pii_tracer_url: String::new(), injection_scan_enabled: true,
               decider_url: String::new(), require_approval_for: strs(&["delete", "send", "network"]),
               always_ask: strs(&["delete_upload", "send"]), protected_scopes: strs(&["syllabus"]) }
    }
}

/// API rate limit on the heavy endpoints (/v1/chat/completions, /ingest, /complete). Bug from benchmark logs: the
/// old fixed 120 requests/min for every caller together returned 429 to local parallel eval workers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RateLimitConfig {
    /// Requests per minute per user (x-user header, else "local") and endpoint; 0 = no limit.
    /// ARCNAVE_RATE_LIMIT_PER_MIN overrides it.
    pub per_user_per_min: i64,
    /// Requests from a loopback peer (127.0.0.1 / ::1) are not limited.
    pub exempt_loopback: bool,
    /// Users (x-user values) that are never limited, e.g. an eval runner.
    pub exempt_users: Vec<String>,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self { per_user_per_min: 600, exempt_loopback: false, exempt_users: Vec::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub llm: LlmConfig,
    pub rate_limit: RateLimitConfig,
    pub sandbox: SandboxConfig,
    pub budget: BudgetConfig,
    pub paths: PathsConfig,
    pub ingest: IngestConfig,
    pub browser: BrowserConfig,
    pub manim: ManimConfig,
    pub gates: GatesConfig,
    pub permissions: PermissionsConfig,
    pub fixes: FixesConfig,
    pub web: WebConfig,
    /// Claude Code hook protocol entries, kept as JSON (hooks phase reads them).
    pub hooks: BTreeMap<String, Vec<Value>>,
    /// P3 2026-11-28 (CC2-08-91, W030-5): every hook (config and plugins) is off without being removed
    pub disable_all_hooks: bool,
    pub efforts: BTreeMap<String, EffortProfile>,
    pub host: String,
    pub port: i64,
    pub offline_mode: bool,
    pub api_token: String,
    pub workspace_files: bool,
    /// 2026-11-25 owner: "sonnet 5.5, haiku 5.5, opus 5.5 ... elathaum connect panu, agent ku bathila models and efforts
    /// vei": the app's model picker. Each entry overrides only the `llm` fields it names; a chat sends the entry's id
    /// (`arc_model`) and runs on it (Claude desktop / claude.ai: the model picker beside the message box).
    pub models: Vec<ModelChoice>,
    /// the entry a chat runs on when it names none; empty = the `llm` section itself
    pub default_model: String,
    /// P2 2026-11-28 (CC2-24-20, W017-18): the `models:` row for background work (chat titles, memory consolidation);
    /// empty = the chat's own model
    pub background_model: String,
    /// P3 2026-11-28 (CC1-16-27, SDK-19-26): an output style: `<data_dir>/output-styles/<name>.md` (front matter
    /// left out); its text goes with every main-chat request, not to subagents; empty = none
    pub output_style: String,
    /// P3 (memory.md:57-64): load the chosen folder's CLAUDE.md / AGENTS.md / .claude/rules (project_memory.rs)
    pub project_memory: bool,
    /// P3 (memory.md:387-396): claude-md-or-agents-md (default) | claude-md-and-agents-md | claude-md | managed-only
    pub instruction_files: String,
    /// P3 (skills.md:734-824): which skills may run their !`cmd` lines: bundled-only (default) | all | none
    pub skill_shell_execution: String,
    /// P5: MCP stdio servers (mcp.rs)
    pub mcp: McpConfig,
    /// P5: load the owner's plugins from <data_dir>/plugins/*/ (plugins.rs; plugins-reference.md:30, 120-124)
    pub plugins_enabled: bool,
    /// P5: plugin names not to load (Claude Code's `claude plugin disable`, plugins.md:58)
    pub disabled_plugins: Vec<String>,
}

/// P5 2026-11-25, Claude Code's MCP client settings (docs CC-20261125/mcp.md). The environment variables Claude Code
/// reads for these (MCP_TIMEOUT, MCP_TOOL_TIMEOUT, MAX_MCP_OUTPUT_TOKENS) are config keys here.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct McpConfig {
    /// connect the configured stdio servers at all
    pub enabled: bool,
    /// MCP_TIMEOUT (mcp.md:454): how long a server may take to start, answer `initialize` and list its tools
    pub startup_timeout_ms: u64,
    /// MCP_TOOL_TIMEOUT (mcp.md:460-466): wall-clock limit per tool call when the server sets no `timeout` of at least
    /// 1000; 0 = only the run's own time limit
    pub tool_timeout_ms: u64,
    /// MAX_MCP_OUTPUT_TOKENS (mcp.md:1614-1615): a successful result above this is saved to a file
    pub max_output_tokens: i64,
    /// disabledMcpServers (mcp.md:333-336): servers not to connect, by configured name
    pub disabled_servers: Vec<String>,
    /// M3 2026-11-28: MCP Apps (ext-apps 2026-01-26): advertise the io.modelcontextprotocol/ui extension, read a tool's
    /// ui:// resource after its call and send it to the UI (`mcp_app` event); false = text-only tools
    pub apps: bool,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self { enabled: true, startup_timeout_ms: 30_000, tool_timeout_ms: 0, max_output_tokens: 25_000, disabled_servers: vec![], apps: true }
    }
}

/// One row of the model picker: `llm` holds the llm.* fields that differ from the `llm` section (base_url, model,
/// template, api_key_file, sampling, max_model_len).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ModelChoice {
    pub id: String,
    pub label: String,
    pub maker: String,
    pub note: String,
    pub llm: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            llm: LlmConfig::default(), sandbox: SandboxConfig::default(), budget: BudgetConfig::default(),
            paths: PathsConfig::default(), ingest: IngestConfig::default(), browser: BrowserConfig::default(),
            manim: ManimConfig::default(), gates: GatesConfig::default(), permissions: PermissionsConfig::default(),
            fixes: FixesConfig::default(), web: WebConfig::default(), rate_limit: RateLimitConfig::default(), hooks: BTreeMap::new(), disable_all_hooks: false, efforts: default_efforts(),
            host: "127.0.0.1".into(), port: 8080, offline_mode: true, api_token: String::new(),
            workspace_files: false, models: vec![], default_model: String::new(), background_model: String::new(), output_style: String::new(),
            project_memory: true, instruction_files: "claude-md-or-agents-md".into(), skill_shell_execution: "bundled-only".into(),
            mcp: McpConfig::default(), plugins_enabled: true, disabled_plugins: vec![],
        }
    }
}

#[derive(Debug)]
pub struct ConfigError(pub String);

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ConfigError {}

fn err<T>(m: impl Into<String>) -> Result<T, ConfigError> {
    Err(ConfigError(m.into()))
}

const TRUE: [&str; 4] = ["1", "true", "yes", "on"];
const FALSE: [&str; 5] = ["0", "false", "no", "off", ""];

/// One reading of an on/off value for every env switch.
pub fn truthy(v: &str) -> bool {
    TRUE.contains(&v.trim().to_lowercase().as_str())
}

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

/// A config value in the type of the setting's default (Python `_coerce`), or an error that names the key.
/// `cur` Null = an optional float setting (all of Settings' None defaults are Optional[float]): numbers and numeric
/// strings become floats (fix C3); null stays null.
pub fn coerce(key: &str, cur: &Value, v: &Value) -> Result<Value, ConfigError> {
    if v.is_null() {
        return Ok(Value::Null);
    }
    let bad = || err(format!("config: {key} must be {}, got {} ({v})", type_name(cur), type_name(v)));
    match cur {
        Value::Null => match v {
            Value::Number(n) => Ok(Value::from(n.as_f64().unwrap_or(0.0))),
            Value::String(t) => match t.trim().parse::<f64>() {
                Ok(f) if f.is_finite() => Ok(Value::from(f)),
                _ => err(format!("config: {key} must be float, got str ({v})")),
            },
            _ => err(format!("config: {key} must be float, got {} ({v})", type_name(v))),
        },
        Value::Bool(_) => match v {
            Value::Bool(_) => Ok(v.clone()),
            Value::String(t) => {
                let l = t.trim().to_lowercase();
                if TRUE.contains(&l.as_str()) || FALSE.contains(&l.as_str()) { Ok(Value::Bool(truthy(t))) } else { bad() }
            }
            _ => bad(),
        },
        Value::Number(n) if !n.is_f64() => match v {
            Value::Number(m) if !m.is_f64() => Ok(v.clone()),
            Value::Number(m) => {
                let f = m.as_f64().unwrap_or(f64::NAN);
                if f.is_finite() && f == f.trunc() { Ok(Value::from(f as i64)) } else { bad() }
            }
            Value::String(t) => t.trim().parse::<i64>().map(Value::from).or_else(|_| bad()),
            _ => bad(),
        },
        Value::Number(_) => match v {
            Value::Number(m) => Ok(Value::from(m.as_f64().unwrap_or(0.0))),
            Value::String(t) => t.trim().parse::<f64>().map(Value::from).or_else(|_| bad()),
            _ => bad(),
        },
        Value::String(_) => match v {
            Value::String(_) => Ok(v.clone()),
            Value::Number(m) => Ok(Value::String(py_num_str(m))),
            _ => bad(),
        },
        Value::Array(_) => if v.is_array() { Ok(v.clone()) } else { bad() },
        Value::Object(_) => if v.is_object() { Ok(v.clone()) } else { bad() },
    }
}

/// str() of a Python number: 5 -> "5", 1.5 -> "1.5", 2.0 -> "2.0".
fn py_num_str(n: &serde_json::Number) -> String {
    if n.is_f64() {
        let f = n.as_f64().unwrap_or(0.0);
        if f == f.trunc() && f.abs() < 1e16 { format!("{f:.1}") } else { format!("{f}") }
    } else {
        n.to_string()
    }
}

fn apply_dict(obj: &mut Map<String, Value>, d: &Value, path: &str, set: &mut Vec<String>,
              warn: &mut Vec<String>) -> Result<(), ConfigError> {
    let Some(d) = d.as_object() else {
        let what = if path.is_empty() { "the file".to_string() } else { path.trim_end_matches('.').to_string() };
        return err(format!("config: {what} must be a mapping, got {}", type_name(d)));
    };
    for (k, v) in d {
        let key = format!("{path}{k}");
        let Some(cur) = obj.get(k).cloned() else {
            warn.push(format!("config: unknown setting {key} (ignored; check the spelling)"));
            continue;
        };
        if path.is_empty() && k == "efforts" {
            merge_efforts(obj, v, &key)?;
            set.push(key);
        } else if path.is_empty() && k == "models" {
            // a list of picker rows, checked when the settings are rebuilt (ModelChoice) and per row in for_model
            if !v.is_array() {
                return err(format!("config: {key} must be a list"));
            }
            obj.insert(k.clone(), v.clone());
            set.push(key);
        } else if path == "sandbox." && k == "network" && v.is_object() {
            // P1: Claude Code's sandbox.network mapping (sandboxing.md:33); `enabled` is this harness's on/off switch
            for (nk, nv) in v.as_object().into_iter().flatten() {
                let (field, nkey) = match nk.as_str() {
                    "denied_domains" => ("denied_domains", format!("{key}.denied_domains")),
                    "enabled" => ("network", format!("{key}.enabled")),
                    _ => {
                        warn.push(format!("config: unknown setting {key}.{nk} (ignored; check the spelling)"));
                        continue;
                    }
                };
                let c = obj.get(field).cloned().unwrap_or(Value::Null);
                obj.insert(field.into(), coerce(&nkey, &c, nv)?);
                set.push(nkey);
            }
        } else if path.is_empty() && k == "hooks" {
            obj.insert(k.clone(), coerce(&key, &cur, v)?);
            set.push(key);
        } else if cur.is_object() && path.is_empty() {
            // a section whose lines are all commented out loads as null: keep the defaults
            if !v.is_null() {
                let mut sec = cur.as_object().cloned().unwrap_or_default();
                apply_dict(&mut sec, v, &format!("{key}."), set, warn)?;
                obj.insert(k.clone(), Value::Object(sec));
            }
        } else {
            obj.insert(k.clone(), coerce(&key, &cur, v)?);
            set.push(key);
        }
    }
    Ok(())
}

/// efforts.<name>: fields merged over the existing profile (fix C2); a new name needs every field.
fn merge_efforts(obj: &mut Map<String, Value>, v: &Value, key: &str) -> Result<(), ConfigError> {
    let Some(v) = v.as_object() else { return err(format!("config: {key} must be a mapping of effort names")) };
    let mut all = obj.get("efforts").and_then(|e| e.as_object().cloned()).unwrap_or_default();
    let template = serde_json::to_value(EffortProfile::new("", 0, 0, 0, 0, false)).unwrap_or_default();
    for (name, prof) in v {
        let Some(prof) = prof.as_object() else {
            return err(format!("config: {key}.{name} must be a mapping"));
        };
        let existing = all.get(name).and_then(|e| e.as_object().cloned());
        let mut cur = existing.clone().unwrap_or_default();
        for (f, fv) in prof {
            let Some(def) = template.get(f) else {
                return err(format!("config: {key}.{name}: unknown field {f}"));
            };
            cur.insert(f.clone(), coerce(&format!("{key}.{name}.{f}"), def, fv)?);
        }
        if existing.is_none() {
            let missing: Vec<&str> = template.as_object().into_iter().flatten().map(|(f, _)| f.as_str())
                .filter(|f| !cur.contains_key(*f)).collect();
            if !missing.is_empty() {
                return err(format!("config: {key}.{name} is a new effort and needs {}", missing.join(", ")));
            }
        }
        all.insert(name.clone(), Value::Object(cur));
    }
    obj.insert("efforts".into(), Value::Object(all));
    Ok(())
}

fn expand_user(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') {
            if let Some(h) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
                return PathBuf::from(h).join(rest.trim_start_matches(['/', '\\']));
            }
        }
    }
    PathBuf::from(p)
}

/// Env lookups go through this so tests can pass their own environment.
pub trait Env {
    fn get(&self, k: &str) -> Option<String>;
}
pub struct ProcessEnv;
impl Env for ProcessEnv {
    fn get(&self, k: &str) -> Option<String> {
        std::env::var(k).ok()
    }
}
impl Env for BTreeMap<String, String> {
    fn get(&self, k: &str) -> Option<String> {
        BTreeMap::get(self, k).cloned()
    }
}

fn apply_env(s: &mut Settings, env: &dyn Env) -> Result<(), ConfigError> {
    let set = |s: &mut Settings, name: &str, v: String| match name {
        "llm.base_url" => s.llm.base_url = v,
        "llm.model" => s.llm.model = v,
        "llm.api_key" => s.llm.api_key = v,
        "api_token" => s.api_token = v,
        "browser.python" => s.browser.python = v,
        "manim.python" => s.manim.python = v,
        "llm.default_effort" => s.llm.default_effort = v,
        "sandbox.backend" => s.sandbox.backend = v,
        "paths.data_dir" => s.paths.data_dir = v,
        "paths.skills_dir" => s.paths.skills_dir = v,
        "gates.decider_url" => s.gates.decider_url = v,
        "gates.pii_tracer_url" => s.gates.pii_tracer_url = v,
        "ingest.parser_backend" => s.ingest.parser_backend = v,
        "ingest.parser_url" => s.ingest.parser_url = v,
        "ingest.parser_model" => s.ingest.parser_model = v,
        "ingest.parser_mode" => s.ingest.parser_mode = v,
        "ingest.scan_route" => s.ingest.scan_route = v,
        _ => {}
    };
    for (k, name) in [
        ("ARCNAVE_LLM_BASE_URL", "llm.base_url"), ("ARCNAVE_LLM_MODEL", "llm.model"),
        ("ARCNAVE_LLM_API_KEY", "llm.api_key"), ("ARCNAVE_API_TOKEN", "api_token"),
        ("ARCNAVE_BROWSER_PYTHON", "browser.python"), ("ARCNAVE_MANIM_PYTHON", "manim.python"),
        ("ARCNAVE_LLM_EFFORT", "llm.default_effort"), ("ARCNAVE_SANDBOX_BACKEND", "sandbox.backend"),
        ("ARCNAVE_DATA_DIR", "paths.data_dir"), ("ARCNAVE_SKILLS_DIR", "paths.skills_dir"),
        ("ARCNAVE_DECIDER_URL", "gates.decider_url"), ("ARCNAVE_PII_TRACER_URL", "gates.pii_tracer_url"),
        ("ARCNAVE_PARSER_BACKEND", "ingest.parser_backend"), ("ARCNAVE_PARSER_URL", "ingest.parser_url"),
        ("ARCNAVE_PARSER_MODEL", "ingest.parser_model"), ("ARCNAVE_PARSER_MODE", "ingest.parser_mode"),
        ("ARCNAVE_SCAN_ROUTE", "ingest.scan_route"),
    ] {
        if let Some(v) = env.get(k) {
            set(s, name, v);
        }
    }
    // the boolean fixes-v1 flags (and ingest's): ARCNAVE_FIXES_ALL, then ARCNAVE_FIX_<FLAG>
    for section in ["fixes", "ingest"] {
        let mut tree = serde_json::to_value(&*s).map_err(|e| ConfigError(e.to_string()))?;
        let all = section == "fixes" && env.get("ARCNAVE_FIXES_ALL").map(|v| truthy(&v)).unwrap_or(false);
        if let Some(sec) = tree.get_mut(section).and_then(|v| v.as_object_mut()) {
            for (f, val) in sec.iter_mut() {
                if !val.is_boolean() {
                    continue;
                }
                if all {
                    *val = Value::Bool(true);
                }
                if let Some(v) = env.get(&format!("ARCNAVE_FIX_{}", f.to_uppercase())) {
                    *val = Value::Bool(truthy(&v));
                }
            }
        }
        *s = serde_json::from_value(tree).map_err(|e| ConfigError(e.to_string()))?;
    }
    if let Some(v) = env.get("ARCNAVE_PORT") {
        s.port = v.trim().parse().map_err(|_| ConfigError(format!("ARCNAVE_PORT must be a port number, got {v:?}")))?;
    }
    if let Some(v) = env.get("ARCNAVE_SANDBOX_NETWORK") {
        s.sandbox.network = truthy(&v);
    }
    if let Some(v) = env.get("ARCNAVE_SANDBOX_FAIL_CLOSED") {
        s.sandbox.fail_closed = truthy(&v);
    }
    if let Some(d) = env.get("ARCNAVE_DATA_DIR") {
        s.paths.set_data_dir(Path::new(&d));
    }
    Ok(())
}

/// Result of loading: the settings plus the warnings Python logged (unknown keys).
#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    pub warnings: Vec<String>,
}

/// Python `load_settings`: defaults, then the YAML file (path or ARCNAVE_CONFIG), then env, then the api key file and
/// offline_mode. Does not create directories (call `ensure_dirs`).
pub fn load_settings_with(path: Option<&str>, env: &dyn Env) -> Result<Loaded, ConfigError> {
    let mut s = Settings::default();
    let mut warnings = vec![];
    let cfg_path = path.map(String::from).or_else(|| env.get("ARCNAVE_CONFIG")).filter(|p| !p.is_empty());
    if let Some(p) = cfg_path {
        // a config file that was asked for and cannot be used is an error
        let text = std::fs::read_to_string(&p)
            .map_err(|e| ConfigError(format!("config file not found or unreadable: {p} ({e})")))?;
        load_yaml_into(&mut s, &text, &mut warnings)?;
    }
    permission_warnings(&s, &mut warnings);
    apply_env(&mut s, env)?;
    // permissions.md:411: a `/path` rule from a settings file anchors at that file's folder (set after the settings'
    // last rebuild: the field is not serialized)
    if let Some(p) = path.map(String::from).or_else(|| env.get("ARCNAVE_CONFIG")).filter(|p| !p.is_empty()) {
        s.permissions.config_dir = crate::sandbox::resolve(Path::new(&p)).parent().map(|d| d.display().to_string()).unwrap_or_default();
    }
    if !s.llm.api_key_file.is_empty() && (s.llm.api_key.is_empty() || s.llm.api_key == "EMPTY") {
        let kf = expand_user(&s.llm.api_key_file);
        if !kf.is_file() {
            return err(format!("llm.api_key_file not found: {}", kf.display()));
        }
        s.llm.api_key = std::fs::read_to_string(&kf).map_err(|e| ConfigError(format!("{}: {e}", kf.display())))?
            .trim().to_string();
    }
    if s.offline_mode {
        s.sandbox.network = false; // offline_mode is the switch; sandbox.network cannot override it
    }
    Ok(Loaded { settings: s, warnings })
}

/// P1: the permission and sandbox settings this harness does not port are named, not silently dropped.
fn permission_warnings(s: &Settings, warnings: &mut Vec<String>) {
    let m = s.permissions.default_mode.as_str();
    if crate::approvals::Mode::parse(m).is_none() {
        warnings.push(format!("config: permissions.default_mode {m:?} is not a permission mode here; running in default mode"));
    }
    // CC2-17-81 / CC2-17-84: a mask entry is enforced as deny, invalid env names are dropped (sandbox.rs)
    warnings.extend(crate::sandbox::credential_warnings(s));
}

pub fn load_yaml_into(s: &mut Settings, text: &str, warnings: &mut Vec<String>) -> Result<(), ConfigError> {
    let y: serde_yaml::Value = serde_yaml::from_str(text).map_err(|e| ConfigError(format!("config: {e}")))?;
    let d: Value = serde_json::to_value(y).map_err(|e| ConfigError(format!("config: {e}")))?;
    if d.is_null() {
        return Ok(());
    }
    let mut tree = serde_json::to_value(&*s).map_err(|e| ConfigError(e.to_string()))?;
    let mut set = vec![];
    if let Some(obj) = tree.as_object_mut() {
        apply_dict(obj, &d, "", &mut set, warnings)?;
    }
    // fix C1: paths.data_dir from the file moves the paths under it that the file does not set itself
    if set.iter().any(|k| k == "paths.data_dir") {
        let d = tree["paths"]["data_dir"].as_str().unwrap_or_default().to_string();
        let mut moved = PathsConfig::empty();
        moved.set_data_dir(Path::new(&d));
        let moved = serde_json::to_value(moved).unwrap_or_default();
        for f in ["workspaces_dir", "trajectories_dir", "memory_dir", "index_db", "queue_db", "uploads_dir"] {
            if !set.iter().any(|k| k == &format!("paths.{f}")) {
                tree["paths"][f] = moved[f].clone();
            }
        }
    }
    *s = serde_json::from_value(tree).map_err(|e| ConfigError(format!("config: {e}")))?;
    Ok(())
}

pub fn load_settings(path: Option<&str>) -> Result<Loaded, ConfigError> {
    load_settings_with(path, &ProcessEnv)
}

impl Settings {
    /// The long side images are sent at for this model: llm.image_long_side_px when set, else the ingest default.
    pub fn agent_image_side(&self) -> u32 {
        let px = if self.llm.image_long_side_px > 0 { self.llm.image_long_side_px } else { self.ingest.agent_image_long_side_px };
        px.max(200) as u32
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for p in [&self.paths.data_dir, &self.paths.workspaces_dir, &self.paths.trajectories_dir,
                  &self.paths.memory_dir, &self.paths.uploads_dir] {
            std::fs::create_dir_all(p)?;
        }
        Ok(())
    }

    pub fn effort(&self, name: &str) -> Option<&EffortProfile> {
        self.efforts.get(name)
    }

    /// The settings a chat on picker row `id` runs with: these settings with the row's llm fields laid over `llm`.
    /// The key is read again from the row's api_key_file (or the inherited one), never carried over from `llm`.
    pub fn for_model(&self, id: &str) -> Result<Settings, ConfigError> {
        let Some(m) = self.models.iter().find(|m| m.id == id) else {
            return err(format!("unknown model {id:?}"));
        };
        let mut llm = serde_json::to_value(&self.llm).map_err(|e| ConfigError(e.to_string()))?;
        let o = llm.as_object_mut().expect("llm is a mapping");
        o.insert("api_key".into(), Value::String("EMPTY".into()));
        for (k, v) in &m.llm {
            if !o.contains_key(k) {
                return err(format!("config: models.{id}.llm.{k} is not an llm setting"));
            }
            o.insert(k.clone(), v.clone());
        }
        let mut l: LlmConfig = serde_json::from_value(llm).map_err(|e| ConfigError(format!("config: models.{id}: {e}")))?;
        if !l.api_key_file.is_empty() && (l.api_key.is_empty() || l.api_key == "EMPTY") {
            let kf = expand_user(&l.api_key_file);
            l.api_key = std::fs::read_to_string(&kf).map_err(|e| ConfigError(format!("{}: {e}", kf.display())))?.trim().to_string();
        }
        let mut s = self.clone();
        s.llm = l;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("arc-harness-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn load_text(yaml: &str, e: &BTreeMap<String, String>, tag: &str) -> Result<Loaded, ConfigError> {
        let d = tmpdir(tag);
        let p = d.join("c.yaml");
        std::fs::write(&p, yaml).unwrap();
        load_settings_with(Some(p.to_str().unwrap()), e)
    }

    #[test]
    fn defaults_match_python() {
        let golden: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden.json")).unwrap();
        let mut mine = serde_json::to_value(Settings::default()).unwrap();
        mine.as_object_mut().unwrap().remove("paths");
        mine.as_object_mut().unwrap().remove("background_model");
        mine.as_object_mut().unwrap().remove("output_style");
        mine.as_object_mut().unwrap().remove("disable_all_hooks");
        // Rust-only keys of the 2026-11-17 budget / context fixes (Python has no counterpart yet)
        mine["budget"].as_object_mut().unwrap().remove("subagent_spend_estimate_tokens");
        mine["budget"].as_object_mut().unwrap().remove("subagent_max_steps");
        mine["fixes"].as_object_mut().unwrap().remove("budget_context_fixes");
        mine["fixes"].as_object_mut().unwrap().remove("defer_tools");
        mine["fixes"].as_object_mut().unwrap().remove("explicit_cache");
        mine["fixes"].as_object_mut().unwrap().remove("todo_reminder");
        mine["fixes"].as_object_mut().unwrap().remove("progress_reminder");
        mine["fixes"].as_object_mut().unwrap().remove("file_changed_reminder");
        mine["fixes"].as_object_mut().unwrap().remove("claude_tools_only");
        // Rust-only keys of 2026-11-26 (bench5: web sources, fetch warning on the result)
        for k in ["prompt_web_sources", "fetch_scan_result", "grep_totals", "denial_stop", "job_end_notice", "keep_partial_stream", "reply_style_note", "system_rewrite", "memory_tool", "office_proportion_note", "loop_thinking_keep_last", "loop_thinking_trim_at_least_tokens"] {
            mine["fixes"].as_object_mut().unwrap().remove(k);
        }
        // Rust-only key: a private /tmp per chat in the WSL sandbox
        mine["sandbox"].as_object_mut().unwrap().remove("wsl_private_tmp");
        mine["sandbox"].as_object_mut().unwrap().remove("wsl_fail_if_unavailable");
        mine["sandbox"].as_object_mut().unwrap().remove("auto_allow_deletes");
        // Rust-only keys of P1 (2026-11-25 Claude Code permissions and sandbox settings)
        for k in ["filesystem", "denied_domains", "credentials", "script_caps"] {
            mine["sandbox"].as_object_mut().unwrap().remove(k);
        }
        mine.as_object_mut().unwrap().remove("permissions");
        // Rust-only keys of the 2026-11-25 model picker
        mine.as_object_mut().unwrap().remove("models");
        mine.as_object_mut().unwrap().remove("default_model");
        // Rust-only keys of P3 (2026-11-25 project memory, folder skill shell policy)
        for k in ["project_memory", "instruction_files", "skill_shell_execution"] {
            mine.as_object_mut().unwrap().remove(k);
        }
        // Rust-only keys of P5 (2026-11-25 MCP stdio client, plugin folders)
        for k in ["mcp", "plugins_enabled", "disabled_plugins"] {
            mine.as_object_mut().unwrap().remove(k);
        }
        // Rust-only key of 2026-12-05 (endpoint needs past loop thinking sent back)
        mine["llm"].as_object_mut().unwrap().remove("reasoning_replay_required");
        // Rust-only key of 2026-11-26 (per-model image size)
        mine["llm"].as_object_mut().unwrap().remove("image_long_side_px");
        // Rust-only key of 2026-11-26 (thinking cap per model)
        mine["llm"].as_object_mut().unwrap().remove("max_thinking_tokens");
        // Rust-only keys of 2026-11-27 P0-A (stream idle / first-byte timeouts, token countdown)
        mine["llm"].as_object_mut().unwrap().remove("stream_idle_s");
        mine["llm"].as_object_mut().unwrap().remove("first_byte_timeout_s");
        mine["llm"].as_object_mut().unwrap().remove("fallback_models");
        mine["llm"].as_object_mut().unwrap().remove("max_effort");
        mine["budget"].as_object_mut().unwrap().remove("token_countdown");
        // Rust-only keys of 2026-12-04 (eval-found bugs: wall wrap-up timeout, image compaction, rate limit)
        mine["budget"].as_object_mut().unwrap().remove("wrapup_timeout_s");
        mine["ingest"].as_object_mut().unwrap().remove("agent_image_compact_bytes");
        mine.as_object_mut().unwrap().remove("rate_limit");
        // Rust-only key of 2026-12-05 (web_browser, tools/browser.rs)
        mine["web"].as_object_mut().unwrap().remove("browser");
        mine["web"].as_object_mut().unwrap().remove("url_policy");
        for k in ["browser_max_contexts", "browser_max_tabs", "browser_idle_min", "browser_max_rss_mb", "fetch_contact"] {
            mine["web"].as_object_mut().unwrap().remove(k);
        }
        // Rust-only efforts: xhigh (Claude Extra high) and fast (zero-thinking economy profile).
        mine["efforts"].as_object_mut().unwrap().remove("xhigh");
        mine["efforts"].as_object_mut().unwrap().remove("fast");
        assert_eq!(mine, golden["default_settings"]);
    }

    #[test]
    fn coerce_matches_python() {
        let golden: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden.json")).unwrap();
        for c in golden["coerce"].as_array().unwrap() {
            let got = coerce("k", &c["cur"], &c["v"]);
            if c.get("error").is_some() {
                assert!(got.is_err(), "{c}: expected an error, got {got:?}");
            } else if c["expected"] == "NOERROR" {
                assert!(got.is_ok(), "{c}");
            } else {
                assert_eq!(got.unwrap(), c["expected"], "{c}");
            }
        }
    }

    #[test]
    fn p1_permissions_and_sandbox_keys_load() {
        let y = "permissions:\n  default_mode: acceptEdits\n  allow: ['Bash(npm run *)']\n  deny: ['Read(./.env)']\n  \
                 additional_directories: ['D:/extra']\nsandbox:\n  network: {denied_domains: [evil.com]}\n  \
                 filesystem: {deny_read: ['~/.aws']}\n  credentials:\n    files: [{path: ~/.ssh, mode: deny}]\n    \
                 env_vars: [{name: GITHUB_TOKEN, mode: deny}, {name: NPM_TOKEN, mode: mask}]\n";
        let l = load_text(y, &env(&[]), "p1").unwrap();
        let p = &l.settings.permissions;
        assert_eq!(p.default_mode, "acceptEdits");
        assert_eq!(p.allow, vec!["Bash(npm run *)"]);
        assert_eq!(p.additional_directories, vec!["D:/extra"]);
        assert!(p.config_dir.ends_with(&format!("arc-harness-test-p1-{}", std::process::id())), "{}", p.config_dir);
        assert!(!l.settings.sandbox.network, "network stays off");
        assert_eq!(l.settings.sandbox.denied_domains, vec!["evil.com"]);
        assert_eq!(l.settings.sandbox.filesystem.deny_read, vec!["~/.aws"]);
        assert_eq!(l.settings.sandbox.credentials.files[0].path, "~/.ssh");
        assert_eq!(l.settings.sandbox.credentials.env_vars[0].mode, "deny");
        assert!(l.warnings.iter().any(|w| w.contains("NPM_TOKEN") && w.contains("mask")), "{:?}", l.warnings);
        // a plain on/off sandbox.network still loads; defaults are today's behaviour (no rules, default mode)
        let l = load_text("offline_mode: false\nsandbox:\n  network: true\npermissions:\n  default_mode: auto\n", &env(&[]), "p1b").unwrap();
        assert!(l.settings.sandbox.network);
        // 2026-11-29: auto mode is ported (automode.rs), so `auto` loads without a warning; an unknown value still warns
        assert!(!l.warnings.iter().any(|w| w.contains("default_mode")), "{:?}", l.warnings);
        let l = load_text("permissions:\n  default_mode: yolo\n", &env(&[]), "p1c").unwrap();
        assert!(l.warnings.iter().any(|w| w.contains("yolo")), "{:?}", l.warnings);
        let d = Settings::default();
        assert!(d.permissions.allow.is_empty() && d.permissions.deny.is_empty() && d.permissions.default_mode == "default");
    }

    #[test]
    fn yaml_values_coerced_and_unknown_warned() {
        let l = load_text("budget:\n  max_steps: '12'\nfixes:\n  full_trace: 'on'\nllm:\n  bogus: 1\n", &env(&[]), "a")
            .unwrap();
        assert_eq!(l.settings.budget.max_steps, 12);
        assert!(l.settings.fixes.full_trace);
        assert_eq!(l.warnings, vec!["config: unknown setting llm.bogus (ignored; check the spelling)"]);
        assert!(load_text("budget:\n  max_steps: 'many'\n", &env(&[]), "b").unwrap_err().0.contains("budget.max_steps"));
    }

    #[test]
    fn commented_out_section_keeps_defaults() {
        let l = load_text("llm:\nbudget:\n  max_steps: 3\n", &env(&[]), "c").unwrap();
        assert_eq!(l.settings.llm, LlmConfig::default());
    }

    #[test]
    fn c1_yaml_data_dir_moves_sub_paths() {
        let l = load_text("paths:\n  data_dir: X:/d\n  uploads_dir: X:/up\n", &env(&[]), "d").unwrap();
        let p = &l.settings.paths;
        assert_eq!(Path::new(&p.workspaces_dir), Path::new("X:/d").join("workspaces"));
        assert_eq!(p.uploads_dir, "X:/up"); // set in the file: kept
    }

    #[test]
    fn c2_partial_effort_merged_new_effort_needs_all() {
        let l = load_text("efforts:\n  standard:\n    max_tokens: 16000\n", &env(&[]), "e").unwrap();
        let st = &l.settings.efforts["standard"];
        assert_eq!((st.max_tokens, st.thinking_budget), (16000, 6000));
        let e = load_text("efforts:\n  quick:\n    max_tokens: 100\n", &env(&[]), "f").unwrap_err();
        assert!(e.0.contains("efforts.quick") && e.0.contains("reasoning_effort"), "{e}");
    }

    #[test]
    fn c3_optional_floats_coerced() {
        let l = load_text("llm:\n  nothink_temperature: '0.7'\n  vision_temperature: 1\n", &env(&[]), "g").unwrap();
        assert_eq!(l.settings.llm.nothink_temperature, Some(0.7));
        assert_eq!(l.settings.llm.vision_temperature, Some(1.0));
    }

    #[test]
    fn env_overrides() {
        let e = env(&[("ARCNAVE_LLM_MODEL", "m"), ("ARCNAVE_FIX_FULL_TRACE", "1"), ("ARCNAVE_PORT", "47900"),
                      ("ARCNAVE_DATA_DIR", "Y:/data"), ("ARCNAVE_SANDBOX_FAIL_CLOSED", "off")]);
        let s = load_settings_with(None, &e).unwrap().settings;
        assert_eq!((s.llm.model.as_str(), s.fixes.full_trace, s.port), ("m", true, 47900));
        assert_eq!(Path::new(&s.paths.queue_db), Path::new("Y:/data").join("queue.sqlite"));
        assert!(!s.sandbox.fail_closed);
        let all = load_settings_with(None, &env(&[("ARCNAVE_FIXES_ALL", "yes"), ("ARCNAVE_FIX_SCAN_CHECK", "0")]))
            .unwrap().settings;
        assert!(all.fixes.keep_loop_thinking && !all.fixes.scan_check);
        assert!(!all.ingest.layout_text); // FIXES_ALL is fixes only, as in Python
        // C4
        let e = load_settings_with(None, &env(&[("ARCNAVE_PORT", "abc")])).err().unwrap();
        assert!(e.0.contains("ARCNAVE_PORT"));
    }

    #[test]
    fn offline_mode_forces_network_off() {
        let l = load_text("sandbox:\n  network: true\n", &env(&[("ARCNAVE_SANDBOX_NETWORK", "1")]), "h").unwrap();
        assert!(!l.settings.sandbox.network);
        let l = load_text("offline_mode: false\nsandbox:\n  network: true\n", &env(&[]), "i").unwrap();
        assert!(l.settings.sandbox.network);
    }

    #[test]
    fn models_override_only_their_llm_fields() {
        let d = tmpdir("models");
        let kf = d.join("k.txt");
        std::fs::write(&kf, "  sk-row  
").unwrap();
        let y = format!("llm:
  base_url: http://base/v1
  model: base
  api_key: base-key
  top_p: 0.9
default_model: b
models:
  - id: a
    label: A
    llm: {{model: m-a, template: dashscope, api_key_file: {}}}
  - id: b
    label: B
    llm: {{base_url: http://b/v1, model: m-b}}
", serde_json::to_string(kf.to_str().unwrap()).unwrap());
        let s = load_text(&y, &env(&[]), "models2").unwrap().settings;
        assert_eq!(s.models.len(), 2);
        assert_eq!(s.default_model, "b");
        let a = s.for_model("a").unwrap();
        assert_eq!((a.llm.base_url.as_str(), a.llm.model.as_str(), a.llm.template.as_str()), ("http://base/v1", "m-a", "dashscope"));
        assert_eq!(a.llm.api_key, "sk-row");
        assert_eq!(a.llm.top_p, 0.9);
        let b = s.for_model("b").unwrap();
        assert_eq!((b.llm.base_url.as_str(), b.llm.api_key.as_str()), ("http://b/v1", "EMPTY"));   // the base key stays put
        assert_eq!(s.llm.model, "base");
        assert!(s.for_model("zzz").is_err());
        let bad = "models:
  - id: c
    llm: {modle: x}
";
        assert!(load_text(bad, &env(&[]), "models3").unwrap().settings.for_model("c").unwrap_err().0.contains("not an llm setting"));
    }

    #[test]
    fn api_key_file() {
        // test_llm_api_key_file.py: read and stripped; missing = error; env key wins; no file keeps default
        let d = tmpdir("k");
        let kf = d.join("key.txt");
        std::fs::write(&kf, "  sk-123\n").unwrap();
        let y = format!("llm:\n  api_key_file: {}\n", serde_json::to_string(kf.to_str().unwrap()).unwrap());
        assert_eq!(load_text(&y, &env(&[]), "k1").unwrap().settings.llm.api_key, "sk-123");
        let y2 = "llm:\n  api_key_file: Z:/nope/key.txt\n";
        assert!(load_text(y2, &env(&[]), "k2").unwrap_err().0.contains("api_key_file not found"));
        assert_eq!(load_text(y2, &env(&[("ARCNAVE_LLM_API_KEY", "envkey")]), "k3").unwrap().settings.llm.api_key,
                   "envkey");
        assert_eq!(load_settings_with(None, &env(&[])).unwrap().settings.llm.api_key, "EMPTY");
    }

    #[test]
    fn missing_config_file_is_an_error() {
        assert!(load_settings_with(Some("Z:/no/such.yaml"), &env(&[])).is_err());
    }

    #[test]
    fn desktop_config_loads() {
        // the real file, read-only: every key must be known and every value coercible
        let p = r"D:\arcnave\harness\config.desktop.yaml";
        if let Ok(text) = std::fs::read_to_string(p) {
            let mut s = Settings::default();
            let mut w = vec![];
            load_yaml_into(&mut s, &text, &mut w).unwrap();
            assert!(w.is_empty(), "{w:?}");
            assert_eq!(s.budget.subagent_max_steps, 30, "B2 subagent turn cap is set for the desktop app");
            assert_eq!(s.budget.max_steps, 0, "the main chat stays uncapped");
        }
    }
}
