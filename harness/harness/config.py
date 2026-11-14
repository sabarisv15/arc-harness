"""Central configuration for the Arcnave harness.

Loaded from (in priority order): environment variables (ARCNAVE_*),
a YAML file given by ARCNAVE_CONFIG, and the defaults below.

Design rule (Perplexity local-first agent): the harness is deterministic code.
Every policy knob lives here, not inside the model prompt.
"""
from __future__ import annotations

import logging
import os
import re
from dataclasses import dataclass, field, asdict
from pathlib import Path
from typing import Any, Dict, List, Optional

try:
    import yaml  # type: ignore
except Exception:  # pragma: no cover
    yaml = None


ROOT = Path(__file__).resolve().parent.parent


@dataclass
class LLMConfig:
    base_url: str = "http://127.0.0.1:8000/v1"
    model: str = "qwen3.8-27b"            # served model name in vLLM
    api_key: str = "EMPTY"
    # 2026-11-12: the key for a model server behind an API-key proxy (the VM's Caddy HTTPS link) stays out of this
    # config file (it is in git): read from this file at load, or from ARCNAVE_LLM_API_KEY (Claude Code apiKeyHelper /
    # SDK env-key practice). Used only while api_key is still "EMPTY". "~" expands.
    api_key_file: str = ""
    timeout_s: int = 600
    max_retries: int = 2                   # connection errors, 408/409/429/5xx: retried with 1 s, 2 s, ... waits
    max_model_len: int = 131072           # fallback when the server's /v1/models does not report max_model_len
    # Qwen3.8 reasoning levels: low | medium | xhigh. Default xhigh is the overthinking culprit.
    default_effort: str = "medium"
    # vLLM per-request thinking cap (merged PR #20859). Must stay <= max_tokens - 256.
    use_thinking_budget: bool = True
    temperature: float = 0.6
    top_p: float = 0.95
    top_k: int = 20
    min_p: float = 0.0            # >0 is rejected by vLLM when speculative decoding is on
    presence_penalty: float = 0.0
    # Non-thinking calls that set no temperature of their own (summaries, memory, the stall fallback). None = the values
    # above. Qwen3.6 card "Best Practices", instruct mode: 0.7 / 0.80 / presence 1.5. Calls that set a temperature (the
    # olmOCR transcription ladder, rotation, web extraction, the verdict) keep their own sampling and presence 0.
    nothink_temperature: Optional[float] = None
    nothink_top_p: Optional[float] = None
    nothink_presence_penalty: Optional[float] = None
    # ARCNAVE-DESKTOP 2026-11-02: chat template family of the served model. "qwen" sends reasoning_effort and
    # preserve_thinking; "nemotron" (Nemotron 3.5 Super VL model card + its chat_template.jinja) sends enable_thinking,
    # medium_effort for low effort, and truncate_history_thinking=false for fix N. top_k <= 0 is left out of the request.
    template: str = "qwen"
    # calls with an image in the messages and no temperature of their own (Nemotron card: vision 0.6). None = as text.
    vision_temperature: Optional[float] = None
    # ceiling of one image's context cost (tools/docs.image_tokens); 0 = w*h/1024 with no ceiling (Qwen3.8)
    image_max_tokens: int = 0


@dataclass
class SandboxConfig:
    backend: str = "bwrap"                 # bwrap | unshare | unsafe (dev only)
    fail_closed: bool = True               # if sandbox self-test fails -> harness refuses tools
    network: bool = False                  # Web on: internet through the proxy (never the host network)
    timeout_s: int = 120
    memory_mb: int = 4096
    cpu_seconds: int = 300
    max_file_mb: int = 2048                # RLIMIT_FSIZE: one runaway write cannot fill the disk
    # raw capture per stream; the model sees at most budget.tool_output_max_tokens, the rest is spilled to a file
    max_output_chars: int = 1_000_000
    ro_binds: List[str] = field(default_factory=lambda: ["/usr", "/lib", "/lib64", "/bin", "/sbin", "/etc/alternatives", "/etc/ssl", "/etc/python3",
                                                                   "/etc/matplotlibrc", "/etc/fonts", "/etc/libreoffice"])
    # The sandbox never shares the host network (bwrap --unshare-net, A1). Internet goes through the allowlist proxy
    # (harness/netproxy.py), which also refuses loopback, link-local (cloud metadata) and this machine's own addresses.
    # Web on  (network true, the chat's Web toggle): hosts in web_domains, "*" = every public host.
    # Web off: hosts in proxy_domains; empty = no network at all.
    proxy_domains: List[str] = field(default_factory=list)
    web_domains: List[str] = field(default_factory=lambda: ["*"])
    # ARCNAVE-DESKTOP 2026-11-10 (owner): native backend + "wsl" = bash commands run in bubblewrap inside a WSL2
    # distro, with only the chat's folder, its scratch folder and the skill copies mounted at their Git Bash paths.
    # Claude Code: "native Windows: use WSL2" for its sandbox (CC2-15-46); sandboxed Bash runs without a prompt
    # (autoAllowBashIfSandboxed, CC2-17-57); a command that cannot be sandboxed goes through the normal approval flow.
    # "" = no isolation (approvals only). If the self-test fails, commands fall back to that flow.
    # The launcher is Anthropic's open-source sandbox runtime (`srt`, @anthropic-ai/sandbox-runtime, CC2-22-4/21;
    # "adopt it rather than build their own", ENG2-08-12): bubblewrap, the seccomp filter that blocks Unix sockets
    # (CC2-17-92) and the allow-only domain proxy (ENG2-08-09).
    native_isolation: str = ""
    wsl_distro: str = "Ubuntu-24.04"
    # Web on: hosts sandboxed commands may reach (srt refuses "*"); plus every host web_fetch may read in the chat
    # (Claude Code: WebFetch(domain:...) allow rules feed sandbox.network, CC2-17-89; others denied, strictAllowlist,
    # CC2-17-97; owner's choice 2026-11-10). Web off: none.
    wsl_web_domains: List[str] = field(default_factory=lambda: [
        "pypi.org", "files.pythonhosted.org", "registry.npmjs.org", "github.com", "*.github.com",
        "*.githubusercontent.com", "nodejs.org"])


@dataclass
class BudgetConfig:
    max_steps: int = 40
    max_wall_s: int = 900                      # used only when the caller passes no deadline (Orchestrator deadline_s)
    deadline_margin_frac: float = 0.10         # leave this share of a caller deadline for the final answer ...
    deadline_margin_min_s: int = 60            # ... but at least this many seconds
    max_total_tokens: int = 600_000            # owner decision 2026-10-28 (was 150_000; = config_bench.yaml)
    # max_total_tokens counts completion + new prompt tokens at 1 and the prompt prefix served from vLLM's prefix
    # cache at this weight (Codex rollout_budget prefill weights; cache reads are billed at 0.1x input by the APIs)
    cached_prompt_weight: float = 0.1
    budget_reminder_interval: float = 0.1      # "budget used" note every 10% (Codex reminder_interval_tokens default)
    budget_notes: bool = True                  # False (A/B test only): no budget/time notes, the hard stop at 100% stays
    max_tool_calls_per_step: int = 1
    # Stuck detector (OpenHands StuckDetectionThresholds defaults; scan window MAX_EVENTS_TO_SCAN_FOR_STUCK_DETECTION)
    stuck_action_observation: int = 4
    stuck_action_error: int = 3
    stuck_window: int = 20
    # Re-check cap after a user dispute (pushback)
    max_verifications: int = 2
    # 2026-11-10: bash runs per message once neet-solver is loaded in the main chat (the skill's own rule: one compute
    # call, then at most 2 fix rounds, "give your best answer"). Guardrail per Anthropic's research-system post (ENG1-07-24
    # "explicit guardrails so agents do not spiral"; ENG1-07-17 a simple question needs 3-10 tool calls). t_b81d2fd2d6:
    # one MCQ took 60 bash runs and 61 approval cards. 0 = off.
    max_solve_runs: int = 3
    # Error hook
    same_error_repeats: int = 2
    # Context policy
    mask_observations_after_tokens: int = 60_000
    keep_last_turns_unmasked: int = 6
    summarize_after_tokens: int = 85_000
    hard_context_limit_tokens: int = 100_000     # Qwen3.8-27B degrades beyond ~100K (Perplexity)
    # per request max_tokens = min(effort max_tokens, window - prompt - margin); the margin covers the estimate error
    # of messages added since the last server-counted prompt (one capped tool result, notes)
    context_margin_tokens: int = 4_096
    read_tool_max_tokens: int = 8_000
    # Cap on any one tool result in context (Codex tool_output_token_limit; Claude Code ~30K chars inline, Terminus 2
    # 10 KB head+tail). Over the cap: full output saved under <data_dir>/spill, model gets head + tail + /spill path.
    tool_output_max_tokens: int = 8_000
    # Claude Code replication (docs/18). Claude has no default step, spend or session-time cap (Agent SDK hosting:
    # "No top-level session timeout"; max_turns / max_budget_usd are optional). 0 in max_steps / max_wall_s /
    # max_total_tokens means "no cap"; benchmark configs set their caps explicitly. The owner keeps a 600K token
    # budget per message (above) with thinking_token_budget, reasoning_stall, stuck/loop detectors and the stop button.
    # Auto-compaction near the window like Claude Code (1M models compact "at about 967K"): summarise when the
    # context reaches window - auto_compact_reserve_tokens. auto_compact_window 0 = the served max_model_len
    # (CLAUDE_CODE_AUTO_COMPACT_WINDOW). False = the older mask/summarize thresholds above.
    auto_compact: bool = False
    auto_compact_window: int = 0
    auto_compact_reserve_tokens: int = 33_000
    # Tool-result clearing in auto-compact mode (Anthropic context editing `clear_tool_uses`: trigger default 100K input
    # tokens, the last fixes.clear_keep=3 tool results kept, fixes.clear_at_least_tokens per pass). Runs before the
    # ~967K compaction when fixes.clear_tool_results is on; Qwen degrades past ~100K (context rot). 0 = never.
    clear_tool_results_after_tokens: int = 100_000
    recent_files_after_compaction: int = 5     # Claude Code re-reads up to 5 recently read/edited files after compacting
    recent_file_max_tokens: int = 5_000        # bigger files come back as a path reference
    parallel_read_only: bool = False           # several read-only calls in one turn run concurrently (Claude: Read/Glob/Grep)


@dataclass
class EffortProfile:
    """Perplexity-style effort mode -> harness knobs."""
    reasoning_effort: str
    thinking_budget: int
    max_tokens: int
    max_steps: int                 # step cap for this effort, under budget.max_steps (hooks.HookState); 0 = budget's
    subagents_allowed: int
    plan_preview: bool


DEFAULT_EFFORTS: Dict[str, EffortProfile] = {
    "light":    EffortProfile("low",    2048,  8192,  40, 0, False),   # 40, not 12: the cap was never applied before
    "standard": EffortProfile("medium", 6000,  32768, 40, 2, True),
    "high":     EffortProfile("medium", 12000, 32768, 60, 4, True),
    "ultra":    EffortProfile("xhigh",  24000, 65536, 80, 8, True),
}


@dataclass
class PathsConfig:
    data_dir: str = str(ROOT / "data")
    workspaces_dir: str = str(ROOT / "data" / "workspaces")
    trajectories_dir: str = str(ROOT / "data" / "trajectories")
    skills_dir: str = str(ROOT / "skills")
    memory_dir: str = str(ROOT / "data" / "memory")
    index_db: str = str(ROOT / "data" / "index.sqlite")
    queue_db: str = str(ROOT / "data" / "queue.sqlite")
    uploads_dir: str = str(ROOT / "data" / "uploads")


@dataclass
class IngestConfig:
    # Scanned pages go to the VLM one page per call (6-page calls cut dense tables off at max_tokens and filed
    # text under the page numbers the model wrote, 2026-10-28). The page is rendered to a fixed long side, so a
    # phone-photo PDF and an A4 scan get the same pixels per line.
    vlm_parallel: int = 6
    vlm_long_side_px: int = 2800
    vlm_page_max_tokens: int = 8000
    vlm_min_chars: int = 20                    # below this a VLM page counts as empty
    # One attempt per temperature. A reply that does not end with "stop" (cut off, e.g. a repetition loop) or is
    # empty is retried warmer: olmOCR's pipeline (TEMPERATURE_BY_ATTEMPT, max 8000 tokens), shortened to 3 tries.
    vlm_temperatures: List[float] = field(default_factory=lambda: [0.1, 0.3, 0.5])
    min_text_chars_for_text_route: int = 200   # below this per page -> treat as scanned
    max_pages_per_view: int = 8
    tamil_vlm_on_defects: bool = True            # Tamil page with residual text-layer damage -> VLM transcription
    tamil_defect_threshold: float = 0.03
    # Batch 3 pluggable page parser (harness/parsers.py). "off" keeps the route above unchanged;
    # nemotron | paddleocr_vl | qwen_self parse every page, failures fall back to the route above.
    parser_backend: str = "off"
    parser_url: str = ""                         # backend server (OpenAI-compatible /v1); "" = backend default
    parser_model: str = ""                       # served model name; "" = backend default
    parser_mode: str = "double"                  # nemotron: single | double | triple
    parser_dpi: int = 150
    parser_parallel: int = 4
    parser_timeout_s: int = 600
    # fixes-v1 parser flags (default OFF; ingest / bench_public route only)
    parser_prompt_c2: bool = False               # I  ParseBench paper App. C.2 layout prompt (verbatim) for qwen_self
    parser_runaway_guard: bool = False           # J  page max_tokens cap + repetition detector + one retry without thinking
    parser_max_tokens: int = 8000                #    J  per-page cap (the value qwen_self already used)
    parser_thinking: bool = False                #    J  thinking on for the first attempt (default: off, as before)
    parser_format_lines: bool = False            # K  bold / strikethrough / superscript / link lines, appended after I
    # Claude PDF design (platform.claude.com PDF support: "converts each page ... into an image", the page text is
    # "provided alongside"). "image": scanned pages are not transcribed at upload; the agent sees page images itself
    # (view_pages / read attach them to its context). "transcribe": the older VLM transcription route.
    scan_route: str = "transcribe"
    layout_text: bool = False                    # also store pages/NNN.layout.txt from pdftotext -layout (tables)
    auto_rotate: bool = False                    # turn sideways pages upright before use (Claude PDF advice)
    agent_image_long_side_px: int = 2000         # page images in the agent's context (measured: ~2,745 tokens/page)
    # 2026-11-14: an image file over this many bytes is re-encoded as JPEG before it is attached (BUILD-26-07). The
    # value is a setting, not from a source: the API limit is 10 MB (5 MB Bedrock), but the model service failed on 4.7 MB.
    agent_image_max_bytes: int = 2_000_000
    agent_image_max_pages: int = 20              # pages per call (Claude Read: up to 20 PDF pages per call)
    agent_images_keep_last: int = 40             # high mark: past this many images in context, older ones become a text stub
    agent_images_keep_low: int = 30              # low mark: one pass stubs down to this many, so the prefix changes once per batch (Anthropic computer-use interval pruning)
    # an attached PDF up to this many pages goes into the message itself, each page image with its text, before the
    # question (Claude PDF support BUILD-25-07 / BUILD-25-10; Claude's own cap is 100 pages under a 1M window). 20 = the
    # per-call cap above, under agent_images_keep_last so the pages are not stubbed. 0 = off (pages only via view_pages)
    attach_pdf_pages: int = 20
    # ... and only while the pages (images + text, estimated) fit in this share of the served window (BUILD-25-02: dense
    # PDFs fill the context before the page limit) AND under attach_max_tokens (audit 2026-11-07 F03: half of a 974K
    # window admitted ~356K tokens of page images into every request of the chat). 0 = no token cap.
    attach_max_window_frac: float = 0.5
    attach_max_tokens: int = 60_000


@dataclass
class BrowserConfig:
    """check_page (tools/browser.py): headless Chromium through Playwright, outside the sandbox. Off until `python`
    names a python that has Playwright (env ARCNAVE_BROWSER_PYTHON). Pages reach only these hosts (and subdomains);
    "*" = any host."""
    python: str = ""
    allowed_domains: List[str] = field(default_factory=lambda: [
        "cdnjs.cloudflare.com", "cdn.jsdelivr.net", "unpkg.com", "cdn.tailwindcss.com", "code.jquery.com",
        "fonts.googleapis.com", "fonts.gstatic.com"])
    timeout_s: int = 90


@dataclass
class ManimConfig:
    """render_animation (tools/animation.py): renders one Manim Community scene to an mp4, in its own venv outside the
    sandbox (like check_page). Off until `python` names a python that has manim (env ARCNAVE_MANIM_PYTHON)."""
    python: str = ""
    font: str = "Nirmala UI"        # default Text font: Windows' Tamil + Latin font (Pango shapes Tamil correctly)
    quality: str = "low_quality"    # manim -ql: 854x480, 15 fps; ~12 s to render a 10 s scene on the laptop
    timeout_s: int = 120


@dataclass
class FixesConfig:
    """fixes-v1 flags, all default OFF (docs: FIXES_V1_IMPLEMENTATION.md). Env: ARCNAVE_FIX_<NAME>=1."""
    env_probe: bool = False              # L  PATH with sbin dirs + one probe as the first tool result
    medium_effort: bool = False          # G  reasoning_effort=medium on every request (replaces the low-on-tool-steps override)
    truncation_guard: bool = False       # F  finish_reason=length: run no tool call, send the resume text
    truncation_max_rounds: int = 3
    repetition_trigger: bool = False     # H  50-char x10 repetition as a second trigger of the reasoning_stall guard
    background_exec: bool = False        # C  bash background / poll / kill (unsafe = container backend only)
    bash_benign_exit1: bool = False      #    exit 1 of grep/rg/find/diff/test/[/git diff/git grep is not an error (Claude Bash)
    background_poll_max_s: int = 300     #    poll window (Codex background_terminal_max_timeout default 300000 ms)
    spill_steering: bool = False         # D  steering text after the output cap / spill message
    clear_tool_results: bool = False     # E  clear old tool results before LLM summarization
    clear_keep: int = 3                  #    tool uses kept (context-editing default `keep`: 3)
    clear_at_least_tokens: int = 10_000  #    context-editing `clear_at_least` (cookbook context_engineering_tools: 10K; a pass that frees less is skipped, so the cached prefix is rewritten in batches)
    clear_exclude_tools: List[str] = field(default_factory=list)   # context-editing `exclude_tools`
    progress_draft: bool = False         # B  early-draft instruction + harness-side progress notes
    soft_budget: bool = False            # A  time notes at 50/75/90 %, per-10% reminders on steps/time only (tokens still stop: F10)
    completion_gate: bool = False        # M  pre-completion verification gate
    announce_retry: bool = True          #    CC1-21-5: a final reply that announces a tool action but has no tool call is
                                         #    asked again (max 2); JB 2026-11-03: three runs ended on "Now let me run ..."
    open_todo_check: bool = True         #    BUILD-36-30: a final reply with open items on a task list written in this
                                         #    message and no blocker stated is sent back naming them (max 2)
    gate_max_rejections: int = 2
    gate_max_rejections_late: int = 1    #    after the 90 % time note
    # 2026-10-29 round (eval/harness_fulltest/failure_classification_20261029.md), each one alone for ablation:
    keep_loop_thinking: bool = False     # N  BUILD-01-14 / BUILD-10-12: every step's thinking in the current user turn goes
                                         #    back whole (no 4,000-char cut); older turns' thinking is dropped at the next
                                         #    user message (BUILD-01-16). Sends chat_template_kwargs.preserve_thinking
                                         #    (Qwen3.6 card "Preserve Thinking"): harness notes and images are user turns,
                                         #    which would otherwise end the template's in-loop window
    keep_prior_thinking: bool = False    #    2026-11-06: with N, earlier turns' thinking is kept too (Claude 5.x "Keep all prior
                                         #    turns", thinking docs; append-only history, preserved-thinking docs) instead
                                         #    of being dropped at each user message (BUILD-01-16, older models)
    clear_warning: bool = False          # O  BUILD-08-15: one note when the context nears the tool-result clearing point,
    clear_warning_frac: float = 0.85     #    so the model saves what it still needs to files first
    stream_retry: bool = False           # P  LOG-01-431: a stream cut mid-reply (dropped connection) is sent again once
    prompt_reflect: bool = False         # Q  BUILD-34-32 line: after a tool result, judge it, then plan the next step
    prompt_visual_explain: bool = False  # owner 2026-11-05: technical questions get an interactive picture: Lab sim or widget:html step player (prompts.VISUAL_EXPLAIN; 2026-11-06)
    prompt_student_safety: bool = False  # 2026-11-07 audit item 20: model-side student safety rules (prompts.STUDENT_SAFETY; Claude <user_wellbeing>, dosing block)
    picture_job: bool = False  # 2026-11-07 owner: explanation first, the widget:html picture drawn + browser-checked by a background job (tools/picture.py)
    prompt_output_limit: bool = False    # R  BUILD-36-15 line: thinking and reply share one limit; write the output once
    prompt_claim_check: bool = False     # S  BUILD-37-03 line: find support for each claim before finishing, drop the rest
    patch_in_place: bool = False         # Y  owner 2026-10-31 (Qwen tester's rule; logs: cube.html and junction.html were
                                         #    rewritten whole before one test, ~270 s each): a file `write` made in this
                                         #    message is changed with edit, never written whole again until a new message
    # 2026-10-31 round: bugs reproduced from the TB 2.1 BF16 logs (results/2026-10-31_tb21_bf16_full/ANALYSIS.md).
    # T-W act only on the unsafe backend (the task container is the sandbox); the UI's bwrap sandbox is unchanged.
    container_paths: bool = False        # T  file tools take absolute paths (TB files live in /app, 71/89 tasks hit
                                         #    "path outside workspace"); ENG1-01-42 / CC1-15-83: tools take absolute paths
    container_env_line: bool = False     # U  <environment> states the container as it is: task dir and internet (the
                                         #    prompt said "no internet" in tasks that had it); BUILD-15-10 facts as facts
    keep_services: bool = False          # V  run end leaves background jobs running (kv-store-grpc: the server the
                                         #    verifier needed was killed); ENG1-16-09 background tasks keep servers up
    bash_shell: bool = False             # W  the bash tool runs /bin/bash, not /bin/sh (dash broke ${PIPESTATUS}); MA-35-11
    time_capped_calls: bool = False      # X  with a wall budget, max_tokens = time left x measured decode rate, so no
                                         #    call runs past it (5 Harbor kills mid-call); BUILD-34-31 hard ceiling
    full_trace: bool = False             #    logging only: the trajectory keeps whole thinking, replies, tool arguments,
                                         #    tool results, probe output and hook notes, and every request body goes to
                                         #    <data_dir>/llm_requests.jsonl (benchmark runs; the owner: no log missed)
    # ARCNAVE-DESKTOP 2026-11-02 (E-waste stock register, t_e7a3919e36 / t_e33a2e30f1): 15 of 38 scanned pages came back
    # cut off and were never looked at, and a later answer said entries were "re-verified against the page images" for
    # pages whose image was never attached. BUILD-36-22 (audit each claim against a tool result; say what is unverified)
    # + BUILD-25-07 (Claude's PDF support gives the model each page's image) + Claude Code Stop hook (a block keeps the
    # agent working with the reason) / Harness² plugin rule (a step the model must not skip goes in the tool loop).
    scan_check: bool = False             # Z  one note on a final answer: cut-off scanned pages not looked at, or an
                                         #    "image-verified" claim while some transcribed pages were never seen


@dataclass
class WebConfig:
    """web_fetch (Claude WebFetch behaviour, tools-reference). Used only while the message has Web on; reads the page
    in the harness, outside the sandbox. web_search (owner 2026-11-10, reversing 2026-10-28): SearXNG JSON API at
    search_url ("" = no web_search tool); search_start_cmd (argv) starts the service when it is not up;
    search_max_per_session = Claude Code's WebSearch default cap (CC2-24-120); search_results = results per call."""
    fetch_enabled: bool = True
    fetch_max_chars: int = 100_000               # per call; the result says how much went unread (offset to continue)
    fetch_timeout_s: int = 300                   # Claude WebFetch: 5 min deadline
    fetch_cache_ttl_s: int = 900                 # Claude WebFetch: 15 min cache
    search_url: str = ""
    search_start_cmd: List[str] = field(default_factory=list)
    search_stop_cmd: List[str] = field(default_factory=list)    # run at harness shutdown if this harness started it
    search_max_per_session: int = 200
    search_results: int = 10


@dataclass
class GatesConfig:
    pii_enabled: bool = True
    pii_tracer_url: str = ""                # optional PII-Tracer service; regex fallback always on
    injection_scan_enabled: bool = True
    decider_url: str = ""                   # optional pplx-decider / sglang /v1/systemone endpoint
    # bash commands that wait for the user's approval (approvals.py). "publish" and "cloud" had no check behind them.
    require_approval_for: List[str] = field(default_factory=lambda: ["delete", "send", "network"])
    # asked even when approvals run in auto_allow (Claude Code: some prompts appear in every permission mode)
    always_ask: List[str] = field(default_factory=lambda: ["delete_upload", "send"])
    protected_scopes: List[str] = field(default_factory=lambda: ["syllabus"])   # POST /ingest cannot write these


@dataclass
class Settings:
    llm: LLMConfig = field(default_factory=LLMConfig)
    sandbox: SandboxConfig = field(default_factory=SandboxConfig)
    budget: BudgetConfig = field(default_factory=BudgetConfig)
    paths: PathsConfig = field(default_factory=PathsConfig)
    ingest: IngestConfig = field(default_factory=IngestConfig)
    browser: BrowserConfig = field(default_factory=BrowserConfig)
    manim: ManimConfig = field(default_factory=ManimConfig)
    gates: GatesConfig = field(default_factory=GatesConfig)
    fixes: FixesConfig = field(default_factory=FixesConfig)
    web: WebConfig = field(default_factory=WebConfig)
    # Claude Code hook protocol (code.claude.com/docs/en/hooks): {"PreToolUse"|"PostToolUse"|"Stop": [{"matcher":
    # "<tool regex>", "hooks": [{"type": "command", "command": "...", "timeout": 60}]}]}. JSON event on stdin;
    # exit 2 blocks and returns stderr to the model; a blocking Stop hook keeps the agent working (cap 8).
    hooks: Dict[str, List[Dict[str, Any]]] = field(default_factory=dict)
    efforts: Dict[str, EffortProfile] = field(default_factory=lambda: dict(DEFAULT_EFFORTS))
    host: str = "127.0.0.1"                # loopback by default; another host needs api_token (api.main; audit F22)
    port: int = 8080
    offline_mode: bool = True              # True: the sandbox never gets network, whatever sandbox.network says
    api_token: str = ""                    # set: every API route but /health needs it (Bearer or X-Api-Token)
    workspace_files: bool = False          # chat UI: exact /work paths (documents + files made) under every user message

    def ensure_dirs(self) -> None:
        for p in [self.paths.data_dir, self.paths.workspaces_dir, self.paths.trajectories_dir,
                  self.paths.memory_dir, self.paths.uploads_dir]:
            Path(p).mkdir(parents=True, exist_ok=True)

    def to_dict(self) -> Dict[str, Any]:
        d = asdict(self)
        return d


log = logging.getLogger("harness.config")
_TRUE, _FALSE = ("1", "true", "yes", "on"), ("0", "false", "no", "off", "")


def _truthy(v: Any) -> bool:
    """One reading of an on/off value for every env switch ("on" turned ARCNAVE_SANDBOX_FAIL_CLOSED off)."""
    return str(v).strip().lower() in _TRUE


def _coerce(key: str, cur: Any, v: Any) -> Any:
    """A config value in the type of the setting's default, or a ValueError that names the key. Values were assigned
    as they came, so `max_steps: '40'` stayed a string and failed much later in a comparison."""
    if cur is None or v is None:
        return v
    if isinstance(cur, bool):
        if isinstance(v, bool):
            return v
        if isinstance(v, str) and v.strip().lower() in _TRUE + _FALSE:
            return _truthy(v)
    elif isinstance(cur, int):
        if isinstance(v, int) and not isinstance(v, bool):
            return v
        if isinstance(v, float) and v == int(v):
            return int(v)
        if isinstance(v, str) and re.fullmatch(r"\s*-?\d+\s*", v):
            return int(v)
    elif isinstance(cur, float):
        if isinstance(v, (int, float)) and not isinstance(v, bool):
            return float(v)
        if isinstance(v, str):
            try:
                return float(v)
            except ValueError:
                pass
    elif isinstance(cur, str):
        if isinstance(v, (str, int, float)) and not isinstance(v, bool):
            return str(v)
    elif isinstance(cur, (list, dict)):
        if isinstance(v, type(cur)):
            return v
    else:
        return v
    raise ValueError(f"config: {key} must be {type(cur).__name__}, got {type(v).__name__} ({v!r})")


def _apply_dict(obj: Any, d: Dict[str, Any], path: str = "") -> None:
    if not isinstance(d, dict):
        raise ValueError(f"config: {path or 'the file'} must be a mapping, got {type(d).__name__}")
    for k, v in d.items():
        key = f"{path}{k}"
        if not hasattr(obj, k):
            log.warning("config: unknown setting %s (ignored; check the spelling)", key)
            continue
        cur = getattr(obj, k)
        if hasattr(cur, "__dataclass_fields__"):
            # a section whose lines are all commented out loads as None: keep the defaults (it used to replace the
            # whole section with None, and the first read of a setting in it raised AttributeError)
            if v is not None:
                _apply_dict(cur, v, key + ".")
        elif k == "efforts":
            if not isinstance(v, dict):
                raise ValueError(f"config: {key} must be a mapping of effort names")
            for name, prof in v.items():
                obj.efforts[name] = EffortProfile(**prof)
        else:
            setattr(obj, k, _coerce(key, cur, v))


def _apply_env(s: Settings) -> None:
    env = os.environ
    m = {
        "ARCNAVE_LLM_BASE_URL": ("llm", "base_url"),
        "ARCNAVE_LLM_MODEL": ("llm", "model"),
        "ARCNAVE_LLM_API_KEY": ("llm", "api_key"),
        "ARCNAVE_API_TOKEN": (None, "api_token"),
        "ARCNAVE_BROWSER_PYTHON": ("browser", "python"),
        "ARCNAVE_MANIM_PYTHON": ("manim", "python"),
        "ARCNAVE_LLM_EFFORT": ("llm", "default_effort"),
        "ARCNAVE_SANDBOX_BACKEND": ("sandbox", "backend"),
        "ARCNAVE_DATA_DIR": ("paths", "data_dir"),
        "ARCNAVE_SKILLS_DIR": ("paths", "skills_dir"),
        "ARCNAVE_DECIDER_URL": ("gates", "decider_url"),
        "ARCNAVE_PII_TRACER_URL": ("gates", "pii_tracer_url"),
        "ARCNAVE_PARSER_BACKEND": ("ingest", "parser_backend"),
        "ARCNAVE_PARSER_URL": ("ingest", "parser_url"),
        "ARCNAVE_PARSER_MODEL": ("ingest", "parser_model"),
        "ARCNAVE_PARSER_MODE": ("ingest", "parser_mode"),
        "ARCNAVE_SCAN_ROUTE": ("ingest", "scan_route"),
    }
    for k, (sec, attr) in m.items():
        if k in env:
            setattr(s if sec is None else getattr(s, sec), attr, env[k])
    if _truthy(env.get("ARCNAVE_FIXES_ALL", "")):      # every fixes-v1 flag (test runs)
        for f in s.fixes.__dataclass_fields__:
            if isinstance(getattr(s.fixes, f), bool):
                setattr(s.fixes, f, True)
    for sec in (s.fixes, s.ingest):                 # ARCNAVE_FIX_<FLAG>=1 for every fixes-v1 flag
        for f in sec.__dataclass_fields__:
            v = env.get("ARCNAVE_FIX_" + f.upper())
            if v is not None and isinstance(getattr(sec, f), bool):
                setattr(sec, f, _truthy(v))
    if "ARCNAVE_PORT" in env:
        s.port = int(env["ARCNAVE_PORT"])
    if "ARCNAVE_SANDBOX_NETWORK" in env:            # the TB adapter: the task's own allow_internet
        s.sandbox.network = _truthy(env["ARCNAVE_SANDBOX_NETWORK"])
    if "ARCNAVE_SANDBOX_FAIL_CLOSED" in env:
        s.sandbox.fail_closed = _truthy(env["ARCNAVE_SANDBOX_FAIL_CLOSED"])
    if "ARCNAVE_DATA_DIR" in env:
        d = Path(env["ARCNAVE_DATA_DIR"])
        s.paths.workspaces_dir = str(d / "workspaces")
        s.paths.trajectories_dir = str(d / "trajectories")
        s.paths.memory_dir = str(d / "memory")
        s.paths.index_db = str(d / "index.sqlite")
        s.paths.queue_db = str(d / "queue.sqlite")
        s.paths.uploads_dir = str(d / "uploads")


def load_settings(path: Optional[str] = None) -> Settings:
    s = Settings()
    cfg_path = path or os.environ.get("ARCNAVE_CONFIG")
    if cfg_path:
        # a config file that was asked for and cannot be used is an error: starting on the built-in defaults instead
        # (another sandbox backend, other budgets) is a different harness than the one the caller configured
        if not Path(cfg_path).exists():
            raise FileNotFoundError(f"config file not found: {cfg_path} (ARCNAVE_CONFIG or the path given)")
        if yaml is None:
            raise RuntimeError(f"cannot read {cfg_path}: PyYAML is not installed (pip install pyyaml)")
        with open(cfg_path, "r", encoding="utf-8") as f:
            _apply_dict(s, yaml.safe_load(f) or {})
    _apply_env(s)
    if s.llm.api_key_file and s.llm.api_key in ("", "EMPTY"):
        kf = Path(os.path.expanduser(s.llm.api_key_file))
        # asked for and missing = an error (as for the config file): without the key every model call would get a 401
        if not kf.is_file():
            raise FileNotFoundError(f"llm.api_key_file not found: {kf}")
        s.llm.api_key = kf.read_text(encoding="utf-8").strip()
    if s.offline_mode:
        s.sandbox.network = False          # offline_mode is the switch; sandbox.network cannot override it
    s.ensure_dirs()
    return s


_SETTINGS: Optional[Settings] = None


def settings() -> Settings:
    global _SETTINGS
    if _SETTINGS is None:
        _SETTINGS = load_settings()
    return _SETTINGS


def set_settings(s: Settings) -> None:
    global _SETTINGS
    _SETTINGS = s
