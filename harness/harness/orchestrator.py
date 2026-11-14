"""Deterministic orchestrator loop.

"The orchestrator is deterministic harness code, not an LLM: it maintains
the loop, assembles context, and enforces policy. The local model proposes
the next action." — Perplexity, Aug 2026.

Loop per step:
  hooks.before_step -> build messages -> LLM (streamed) -> parse action
  -> policy (approval gate, hooks.before_tool) -> sandbox tool -> hooks.after_tool
  -> context.enforce -> repeat, until final answer / finalize / stop.
"""
from __future__ import annotations

import asyncio
import dataclasses
import json
import logging
import os
import time
import uuid
from collections.abc import MutableMapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, Iterator, List, Optional, Tuple

from .config import settings, EffortProfile
from .context import (Context, _msg_tokens, stub_images, CompactionThrashing,  # noqa: F401 (re-exported for callers)
                      repair_open_tool_calls)
from .events import bus
from .hooks import Hooks, HookState, Intervention, CommandHooks
from .llm import STREAM_CUT, VLLMClient, LLMResult, ToolCall, estimate_tokens
from .sandbox import Sandbox, make_sandbox, SandboxUnavailable
from .skills import SkillRegistry
from .tools import ToolRegistry, ToolContext, default_registry
from .tools import docs as docs_tool
from .tools import skill as skill_tool
from .tools.base import TRACE_KEY, existing_path, invalid_json_args, invalid_json_result
from .trajectory import Trajectory
from .workspace import files_note
from .tools.skill import native_paths
from .approvals import ApprovalGate, gate as default_gate
from .fixes import (BackgroundJobs, CompletionGate, EpisodeLog, NoteArbiter, DRAFT_NOTE, LENGTH_NOTE, PROBE_CMD,
                    scan_check)
from .tools.todo import render as render_todos
from . import prompts
import re

DENIALS_ROW, DENIALS_TOTAL = 3, 20          # Claude Code auto mode: 3 denials in a row / 20 per session -> back to the user
SKILL_REINJECT_CHARS, SKILL_REINJECT_TOTAL = 20_000, 100_000    # ~5k / 25k tokens (Claude Code compaction caps)
STOP_HOOK_MAX_BLOCKS = 8                    # Claude Code: a blocking Stop hook keeps the agent working, at most 8 times
ATTACH_KEY = "attach_images"                # ToolContext.extra key a tool appends its images to (docs/18 images row)
FILE_TOOLS = ("read", "write", "edit")      # tools whose `path` counts as a recently read / written file
EMPTY_NUDGE_MAX = 3                         # Anthropic computer-use loop: an empty reply is re-prompted, at most 3 times
EMPTY_REPLY_NOTE = "Please continue, do not produce an empty response."
ANNOUNCE_RETRY_MAX = 2                      # Claude Code: a reply that says it calls a tool but has none is asked again,
                                            # at most two times (CC1-21-5)
ANNOUNCE_NOTE = ("[Harness note] Your last reply says what you will do next but contains no tool call, so nothing ran. "
                 "Make that tool call now. If the work is already finished, give the final answer instead: the results, "
                 "the files written, and anything not done.")
# the last sentence announces an action: "Now let me run ...", "Next, I'll write ...", "Now generating ...", or a short
# reply that is only a gerund ("Patching the last engine fixes and saving a summary file"); "Let me know ..." is not one
_ANNOUNCE_VERB = re.compile(r"^(?:(?:now|next|then|first|so)[,\s]+)?(?:let me|let's|i'll|i will|i'm going to|i am going to"
                            r"|going to)\s+(?!know\b|be\b)\w+|^(?:now|next)[,\s]+\w+ing\b", re.I)
_ANNOUNCE_GERUND = re.compile(r"^[A-Z][a-z]+ing\b")
_DONE_WORDS = re.compile(r"\b(?:done|complete[d]?|finished|passed|saved|written)\b", re.I)


OPEN_TODO_MAX = 2                           # BUILD-36-30: stop after 2-3 automatic continuations
OPEN_TODO_NOTE = ("[Harness note] Your task list still has open items: {items}. Your reply is a report, not the end of "
                  "the task: do those items now. If something blocks one, say what blocks it in the final answer. "
                  # ARCNAVE-DESKTOP 2026-11-04 (APP-04-15: after tool calls, answer in one or two sentences and don't
                  # repeat what was already said): T7 Gemini had done the work, ticked the list and re-sent its whole report
                  "The user has already seen your reply: if an item is already done, mark it done with todo_write and "
                  "then say only what changed in one or two sentences; do not repeat your report.")
_BLOCKER = re.compile(r"\?\s*$|\b(?:blocked|cannot|can't|can not|unable|need you|needs you|waiting for|requires? your)\b", re.I)


def open_todo_note(todos: list, final_text: str) -> Optional[str]:
    """BUILD-36-30: a text-only end of turn with open items on the task list and no blocker stated gets a note naming
    them. Only lists written in the current message count (the caller checks), so "hi" after a finished task passes."""
    open_items = [t["content"] for t in todos or [] if t.get("status") in ("pending", "in_progress")]
    if not open_items or _BLOCKER.search(final_text or ""):
        return None
    return OPEN_TODO_NOTE.format(items="; ".join(open_items[:8]) + (" ..." if len(open_items) > 8 else ""))


def announces_action(text: str) -> bool:
    """A final reply whose last sentence announces a tool action instead of reporting a result (CC1-21-5; JB
    bookkeeping t2 r1, mechanical_engineering_technicians t1 r2, web_admin t1 r3 ended there with the work undone)."""
    t = (text or "").strip()
    if not t or len(t) > 1500:
        return False
    sentences = [s.strip(" .:…*_`\"'") for s in re.split(r"(?<=[.!?:…])\s+|\n+", t) if s.strip(" .:…*_`\"'")]
    if not sentences:
        return False
    last = sentences[-1]
    if _ANNOUNCE_VERB.search(last):
        return True
    # "Reading the file now..." / "Running the tests:" announce; "Testing shows it works." and a short answer whose last
    # sentence happens to start with an -ing word report. Only a one-sentence reply left open (no full stop) counts.
    open_end = t.endswith(("...", "…", ":")) or t[-1] not in ".!?)"
    return len(sentences) == 1 and len(t) <= 200 and open_end and bool(_ANNOUNCE_GERUND.search(last)) \
        and not _DONE_WORDS.search(t)
DEFAULT_DECODE_TOK_S = 40.0                 # X: assumed until a run has 5 s of measured decode (TB 2.1 BF16 at -n 4: 55)
log = logging.getLogger("harness.orchestrator")


class SessionStateError(RuntimeError):
    """The saved chat of a session cannot be read. The session is not run and the file is left as it is (Claude Code: "Failed to resume the conversation" instead of continuing in a partly loaded state; CC1-21-38)."""


class _Transient(str):
    """A harness note sent with one request only. Every other note is stored in the history at the point it was sent and
    never removed (GH1-20-152: no inject-then-delete; the model keeps seeing it and the prompt prefix stays stable).
    Transient: the budget and time notes (they restate counters that reset with each user message, so a stored copy
    would contradict the live state in the next message) and the notes that end the run (finalize / stop)."""


TRANSIENT_NOTES = {"budget_note", "budget_warn", "budget_stop", "time_note", "time_90", "verify_cap", "loop_stop"}


def _note(name: str, text: str) -> str:
    return _Transient(text) if name in TRANSIENT_NOTES else text


# The upload notice (ingest.manifest_summary) tells the agent to open scan pages with view_pages. Once every page is
# attached above the question, that advice made it view all of them a second time (t_3b98d77153, 2026-10-30: 12 pages
# twice, context to 85K, then compaction), against the attach header's "do not view them again".
_SCAN_VIEW_RE = re.compile(r" Pages ([\d, \-]+) are scans with no usable text layer and were NOT transcribed: .*?"
                           r"you see each page image with its text\.")
_ANY_VIEW_RE = re.compile(r" view_pages or read\(path=[^)]*\) shows any page as an image with its text\.")


def _subagent_out(tc: ToolCall) -> str:
    """The file a run_subagent call writes (its tool default when the model gives none)."""
    args = tc.arguments if isinstance(tc.arguments, dict) else {}
    return str(args.get("output_file") or "/work/subagent_result.md")


def attached_task_text(task: str, attached: List[str]) -> str:
    """The task with the view_pages advice of each attached PDF's upload notice replaced: its pages are already in the
    conversation. Only the notice that names the attached file is changed."""
    for path in attached:
        i = task.find(path)
        if i < 0:
            continue
        start = task.rfind("Document ", 0, i)
        end = task.find("Document ", i)
        start, end = (start if start >= 0 else 0), (end if end >= 0 else len(task))
        seg = _SCAN_VIEW_RE.sub(lambda m: f" Pages {m.group(1)} are scans with no usable text layer: their images are "
                                "attached above, so read them there (view_pages only to zoom into a region).", task[start:end])
        seg = _ANY_VIEW_RE.sub(" Every page is attached above as an image with its text.", seg)
        task = task[:start] + seg + task[end:]
    return task


class _CallExtra(MutableMapping):
    """ToolContext.extra for one of several concurrent read-only calls: its attached images stay its own, every other
    key is the shared session dict (files_read, todos, ...)."""

    def __init__(self, shared: Dict[str, Any]):
        self.shared = shared
        self.local: Dict[str, Any] = {}

    def _d(self, k: str) -> Dict[str, Any]:
        return self.local if k in (ATTACH_KEY, TRACE_KEY) else self.shared

    def __getitem__(self, k):
        return self._d(k)[k]

    def __setitem__(self, k, v):
        self._d(k)[k] = v

    def __delitem__(self, k):
        del self._d(k)[k]

    def __iter__(self) -> Iterator[str]:
        return iter(list(self.shared) + [k for k in self.local if k not in self.shared])

    def __len__(self) -> int:
        return len(set(self.shared) | set(self.local))


IMAGE_REFUSED_FMT = ("[image removed: the model service could not process it ({label}). If you still need it, view a "
                     "smaller part of it with view_pages (region and zoom), or save a smaller copy with python first.]")


def _is_image_refusal(err: str) -> bool:
    """An HTTP 400 that blames an attached image (DashScope: "Download multimodal file timed out"; Claude API: "Could
    not process image"; "unprocessable" image errors)."""
    e = err.lower()
    return "http 400" in e and any(k in e for k in ("multimodal", "image", "unprocessable"))


def _has_image(m: Dict[str, Any]) -> bool:
    c = m.get("content")
    return isinstance(c, list) and any(isinstance(p, dict) and p.get("type") in ("image_url", "image") for p in c)


def _is_context_overflow(err: str) -> bool:
    """vLLM's HTTP 400 when prompt + max_tokens > max_model_len ("This model's maximum context length is ...")."""
    e = err.lower()
    return "http 400" in e and ("maximum context length" in e or "max_model_len" in e or "context length" in e)


@dataclass
class RunResult:
    session_id: str
    final: str
    steps: int
    tool_calls: int
    receipt: str
    stopped_by: str = "final"
    files: List[str] = field(default_factory=list)
    interventions: List[str] = field(default_factory=list)
    prompt_tokens: int = 0
    completion_tokens: int = 0
    reasoning_tokens: int = 0
    wall_s: float = 0.0
    cached_tokens: int = 0          # part of prompt_tokens served from the prefix cache (server count, else estimate)


class Orchestrator:
    def __init__(self, *, workdir: str, effort: str = "standard",
                 llm: Optional[VLLMClient] = None, tools: Optional[ToolRegistry] = None,
                 tool_allowlist: Optional[List[str]] = None, skills: Optional[SkillRegistry] = None,
                 system_prompt: Optional[str] = None, memory_text: str = "", session_id: Optional[str] = None,
                 user: str = "local", approvals: Optional[ApprovalGate] = None, sandbox: Optional[Sandbox] = None,
                 model: Optional[str] = None, stream_content: bool = True, deadline_s: Optional[float] = None):
        self.settings = settings()
        self.session_id = session_id or uuid.uuid4().hex[:12]
        self.effort_name = effort if effort in self.settings.efforts else "standard"
        self.effort: EffortProfile = self.settings.efforts[self.effort_name]
        self.llm = llm or VLLMClient(model=model)
        self.workdir = str(Path(workdir).resolve())
        shared_sandbox = sandbox is not None                          # only a subagent gets its parent's sandbox
        self.sandbox = sandbox or make_sandbox(self.workdir)      # raises if fail-closed and broken
        self.tools = tools or default_registry
        self.tool_allow = tool_allowlist
        self.skills = skills or SkillRegistry()
        self.approvals = approvals or default_gate
        self.stream_content = stream_content
        skills_index = prompts.skills_index_block(self.skills.all())
        system = system_prompt or prompts.SYSTEM
        b = self.settings.budget
        if b.max_tool_calls_per_step > 1:
            system = system.replace(prompts.ONE_TOOL_RULE, prompts.PARALLEL_TOOLS_RULE if b.parallel_read_only
                                    else prompts.MANY_TOOLS_RULE)
        # per-session <environment> lines (SYSTEM stays static inside the session, so the prefix cache still hits)
        if self._offered("web_search"):
            system = system.replace(prompts.WEB_LINE, prompts.WEB_SEARCH_LINE)
        elif self._offered("web_fetch"):
            system = system.replace(prompts.WEB_LINE, prompts.WEB_TOOLS_LINE)
        if self.settings.fixes.container_env_line and self.sandbox.backend == "unsafe":   # U: the container as it is
            real = os.path.realpath(self.workdir)
            system = system.replace(prompts.WORKSPACE_LINE, prompts.CONTAINER_WORKSPACE_LINE.format(
                real=f"(its real path is {real})" if real != "/work" else ""), 1)
            net = prompts.CONTAINER_NET_LINE if self.sandbox.network else prompts.CONTAINER_NONET_LINE
            system = (system.replace(prompts.WEB_SEARCH_LINE, net, 1).replace(prompts.WEB_TOOLS_LINE, net, 1)
                      .replace(prompts.WEB_LINE, net, 1))
        if self.sandbox.backend == "native":           # ARCNAVE-DESKTOP: the real folder, as Claude Code's <env>
            # Claude Code's scratchpad: temporary and working files go in a session folder, never in the project
            # where Claude Code keeps it: the system temp folder, <temp>/claude/<project>/<session>/scratchpad
            # A subagent shares its parent's sandbox and uses the parent's scratch folder (one scratchpad per Claude
            # Code session); making its own replaced the parent's, so the parent's /work/rows moved (2026-11-01)
            if shared_sandbox and self.sandbox.scratch is not None:
                scratch = self.sandbox.scratch
            else:
                import tempfile
                scratch = Path(tempfile.gettempdir()) / "arcnave" / self.session_id / "scratchpad"
                scratch.mkdir(parents=True, exist_ok=True)
                self.sandbox.scratch = scratch
            env = prompts.NATIVE_WORKSPACE_LINE.format(
                win=self.workdir, bash=self.sandbox.bash_path(), scratch=str(scratch),
                scratch_bash=self.sandbox.bash_path(str(scratch)))
            if prompts.WORKSPACE_LINE in system:
                system = system.replace(prompts.WORKSPACE_LINE, env, 1)
            else:
                # the short subagent prompts (subagents.py) have no <environment>: without it a subagent took the
                # Windows folder for a Linux /work sandbox and wrote to /tmp and into the user's folder (2026-11-01)
                system += "\n\n<environment>\n" + env + "\n</environment>"
            system = system.replace(prompts.SAFETY_WORK_LINE, prompts.NATIVE_SAFETY_WORK_LINE, 1)
            system = system.replace(prompts.IDENTITY_LINUX, prompts.IDENTITY_NATIVE, 1)   # BUILD-15-10, 2026-11-06
            system = system.replace(prompts.PYTHON_LINE, prompts.PYTHON_LINE_WSL if self.sandbox.isolated
                                    else prompts.PYTHON_LINE_NATIVE, 1)
        if getattr(self.settings.ingest, "scan_route", "transcribe") == "image":
            system = system.replace(prompts.BRACKETS_LINE, prompts.IMAGES_LINE + "\n" + prompts.BRACKETS_LINE, 1)
        system = prompts.with_round_lines(system, self.settings.fixes, self.effort.max_tokens)
        self.ctx = Context(system, skills_index, memory_text)
        self.traj = Trajectory(self.session_id, user)
        self.hstate = HookState(self.effort_name, deadline_s)
        self.hooks = Hooks(self.hstate)
        self.tctx = ToolContext(self.sandbox, self.workdir, self.session_id, self.skills, bus, self.llm,
                                self.approvals)
        # hosts web_fetch may read in this chat also feed the WSL2 sandbox's allowlist (CC2-17-89); one set per chat, so
        # a subagent on its parent's sandbox adds to the parent's set
        if shared_sandbox:
            self.tctx.extra["web_hosts_allowed"] = self.sandbox.web_hosts
        else:
            self.sandbox.web_hosts = self.tctx.extra.setdefault("web_hosts_allowed", set())
        self.had_answer = False
        self._denials_row = self._denials_total = 0
        self._denied_what: List[str] = []
        # fixes-v1 state (every piece is behind its own flag in settings().fixes; see harness/fixes.py)
        fx = self.settings.fixes
        self.hstate.soft = bool(fx.soft_budget)                 # A
        self.log = EpisodeLog(self.session_id, write_notes=bool(fx.progress_draft))   # B / M evidence
        self.gate: Optional[CompletionGate] = None                                   # M, built per run
        self.arb = NoteArbiter()
        self.tctx.extra["wall_deadline"] = self._wall_deadline()    # C: polls never outlast the time limit
        # 2026-11-06 (Agent SDK agent-loop docs: the budget cap covers subagents, their spend counts toward the total;
        # audit 02 N06-09): subagents add their usage here, and none is started once the budget is spent
        self.tctx.extra["add_usage"] = self.hooks.add_usage
        self.tctx.extra["budget_left"] = lambda: (self.settings.budget.max_total_tokens - self.hstate.tokens
                                                  if self.settings.budget.max_total_tokens else 1)
        self.cmd_hooks = CommandHooks(self.settings.hooks, self.session_id, self.workdir, str(self.traj.path))
        self._stop_blocks = 0
        self._inbox: List[str] = []                # messages queued while a run is going (C4)
        self._send_now = False                     # the user asked for the queued messages now (send_now)
        self._tool_calls_n = 0
        self._state_failed = False
        self._recent_files: List[str] = []         # /work paths read or written, most recent last (re-read after compaction)
        self._probed = False
        self._len_rounds = 0
        self._guard_fired = False
        self._task_text = ""
        self.invoked_skills: List[str] = []        # skills the user named with /name for the next message (CC1-03-4)
        self._usage = {"prompt": 0, "completion": 0, "reasoning": 0, "cached": 0}     # the whole chat
        self._usage0 = dict(self._usage)           # ... as it stood when the current message began (see _run_usage)
        self._decode = [0, 0.0]                    # X: completion tokens, decode seconds (latency - ttft) so far
        self.t0 = time.time()
        self._run_t0 = self.t0
        bus.emit(self.session_id, "session_start", effort=self.effort_name, workdir=self.workdir,
                 sandbox=self.sandbox.backend)

    # ------------------------------------------------------------------ persistence
    def _state_path(self) -> Path:
        return Path(self.settings.paths.trajectories_dir) / f"{self.session_id}.state.json"

    def save_state(self) -> None:
        """Write the chat state next to the trajectory: to a temp file, then os.replace, so a crash in the middle never
        leaves a half-written file (SDK-10-15). A failed write is logged, recorded and sent as a state_save_failed event
        (Claude Code warns that recent messages may not be saved; CC1-21-55); the next good write sends state_saved."""
        x = self.tctx.extra
        try:
            # images are saved as their text stub, never as bytes (a reloaded chat views the page again if needed)
            data = json.dumps({"messages": stub_images(self.ctx.messages), "had_answer": self.had_answer,
                               "effort": self.effort_name,
                               "skills_loaded": sorted(x.get("skills_loaded", set())),
                               "files_touched": sorted(x.get("files_touched", set())),
                               "files_read": sorted(x.get("files_read", set())),
                               # read tracking of the file tools (tools/fs.py): a file read only in part, and the mtime + hash
                               # at the read; without them a resumed chat treats a part-read file as read whole (CC1-07-12)
                               "files_ranged": sorted(x.get("files_ranged", set())),
                               "files_partial": sorted(x.get("files_partial", set())),
                               "read_stamps": x.get("read_stamps", {}),
                               "todos": x.get("todos", []),
                               # Z: which scanned pages were OCR only, unclear, or looked at (a later message can claim them)
                               "scan_pages": {f: {k: sorted(v) for k, v in r.items()}
                                              for f, r in x.get("scan_pages", {}).items()},
                               # subagents that stopped PARTIAL are resumed by handle, and the next one must not
                               # reuse an earlier one's number (its state file); both were lost on eviction or restart
                               "subagent_handles": x.get("subagent_handles", {}),
                               "subagent_n": int(x.get("subagent_n", 0) or 0),
                               "user_texts": list(x.get("user_texts", []))[-200:],
                               "recent_files": self._recent_files[-50:]},
                              ensure_ascii=False, default=str)
            p = self._state_path()
            tmp = p.with_name(p.name + ".tmp")
            tmp.write_text(data, encoding="utf-8")
            os.replace(tmp, p)
            if self._state_failed:
                self._state_failed = False
                bus.emit(self.session_id, "state_saved")
        except Exception as e:
            self._state_failed = True
            err = f"{type(e).__name__}: {e}"[:300]
            log.error("save_state failed for session %s: %s", self.session_id, err, exc_info=True)
            try:
                self.traj.record("state_save_error", error=err)
            except Exception:
                pass
            bus.emit(self.session_id, "state_save_failed", error=err)

    def load_state(self) -> bool:
        """True when a saved chat was loaded, False when there is none. A file that cannot be read raises
        SessionStateError and nothing is loaded: the session must not start an empty chat that the next save would write over
        the saved one (CC1-21-38). The file is left untouched."""
        p = self._state_path()
        if not p.exists():
            return False
        try:
            d = json.loads(p.read_text(encoding="utf-8"))
            if not isinstance(d, dict) or not isinstance(d.get("messages", []), list) \
                    or not all(isinstance(m, dict) for m in d.get("messages", [])):
                raise ValueError("not a saved chat (expected an object with a list of messages)")
            msgs = d.get("messages", [])
            stamps = d.get("read_stamps", {})
            loaded = {"skills_loaded": set(d.get("skills_loaded", [])), "files_touched": set(d.get("files_touched", [])),
                      "files_read": set(d.get("files_read", [])), "files_ranged": set(d.get("files_ranged", [])),
                      "files_partial": set(d.get("files_partial", [])),
                      "read_stamps": {str(k): list(v) for k, v in stamps.items()} if isinstance(stamps, dict) else {},
                      "todos": list(d.get("todos", [])),
                      "subagent_handles": dict(d.get("subagent_handles") or {}),
                      "subagent_n": int(d.get("subagent_n") or 0),
                      "user_texts": [str(t) for t in d.get("user_texts") or []],
                      "scan_pages": {str(f): {k: set(int(x) for x in r.get(k, [])) for k in ("ocr", "unclear", "seen")}
                                     for f, r in (d.get("scan_pages") or {}).items() if isinstance(r, dict)}}
            recent = [str(x) for x in d.get("recent_files", [])]
            had_answer = bool(d.get("had_answer"))
        except Exception as e:
            err = f"{type(e).__name__}: {e}"[:300]
            self.traj.record("state_load_error", error=err, file=str(p))
            bus.emit(self.session_id, "state_load_error", error=err)
            raise SessionStateError(f"The saved chat of session {self.session_id} could not be read ({err}). The session was "
                                    f"not run and the file {p} was left as it is. Fix or remove that file, or use another "
                                    "session id.") from e
        # a run stopped in the middle of its tool calls left some without a result: answer them as interrupted (LOG-01-242)
        fixed = repair_open_tool_calls(msgs)
        if fixed:
            self.traj.record("interrupted_calls", count=fixed, why="load_state")
        self.ctx.messages = msgs
        self.had_answer = had_answer
        self.tctx.extra.update(loaded)
        self._recent_files = recent
        return True

    def rewind(self, user_turn: int) -> Dict[str, Any]:
        """docs/18 "Checkpoints and rewind" (Claude Code /rewind, conversation part): cut the conversation to just before
        user message number `user_turn` (0-based, counting the user's own messages in order; negative counts from the
        end) and save that state. Returns what was removed. Workspace files are restored by the caller (Workspace)."""
        if not self.ctx.messages:
            self.load_state()
        idx = [i for i, m in enumerate(self.ctx.messages)
               if m.get("role") == "user" and isinstance(m.get("content"), str)]
        if not idx:
            raise IndexError("no user message to rewind to")
        if not -len(idx) <= user_turn < len(idx):
            raise IndexError(f"user_turn {user_turn} out of range: this chat has {len(idx)} user messages")
        cut = idx[user_turn]
        # the pages attached to that message sit just before it (run() adds them first): they go with it, or a resend
        # has them twice and a different message still sees "[Attached pages]" of the removed one
        while cut > 0 and self.ctx.messages[cut - 1].get("role") == "user" \
                and isinstance(self.ctx.messages[cut - 1].get("content"), list):
            cut -= 1
        removed = stub_images(self.ctx.messages[cut:])
        self.ctx.messages = self.ctx.messages[:cut]
        self.ctx.drop_anchor()
        self.had_answer = any(m.get("role") == "assistant" and not m.get("tool_calls") for m in self.ctx.messages)
        self.traj.record("rewind", user_turn=user_turn, removed=len(removed), kept=len(self.ctx.messages))
        bus.emit(self.session_id, "rewind", user_turn=user_turn, removed=len(removed))
        self.save_state()
        # "ok": the API counts a rewind as done only when its result says so (a conversation-only rewind gave a 409; CC1-12-11)
        typed = next((m.get("content") for m in removed if isinstance(m.get("content"), str)), "")
        return {"ok": True, "user_turn": user_turn, "message": typed, "removed": removed,
                "removed_count": len(removed), "kept_count": len(self.ctx.messages)}

    # ------------------------------------------------------------------ queued messages, effort (C4, C7)
    def queue_message(self, text: str) -> int:
        """A user message for a run that is going (Claude Code queues it and the running loop takes it at the next step
        boundary; CC1-21-52, APP-31-24). The loop gives it to the model as a user message after the current tool results,
        or after the final answer if that comes first. Returns how many are waiting."""
        self._inbox.append(text)
        self.traj.record("queued_message", text=text[:2000], waiting=len(self._inbox))
        bus.emit(self.session_id, "message_queued", text=text[:500], waiting=len(self._inbox))
        return len(self._inbox)

    def has_queued(self) -> bool:
        return bool(self._inbox)

    def pop_queued(self) -> Optional[str]:
        """The oldest queued message not yet given to the loop (the caller runs it next, once the run has ended)."""
        return self._inbox.pop(0) if self._inbox else None

    def _take_steering(self) -> int:
        n = 0
        while self._inbox:
            text = self._inbox.pop(0)
            self.ctx.add_user(text)
            self._task_text += "\n" + text
            self.tctx.extra.setdefault("user_texts", []).append(text)
            self.traj.record("steer", text=text[:2000])
            bus.emit(self.session_id, "steer", text=text[:500])
            n += 1
        self._send_now = False
        return n

    def send_now(self) -> bool:
        """The user's "Send now" on a queued message (Claude desktop; Claude Code Esc: stop at once, keep the work so
        far, then send what is queued, CC1-01-46): a model call in progress is cut and called again with the queued
        messages; a running tool finishes first. False when nothing is queued."""
        if not self._inbox:
            return False
        self._send_now = True
        self.traj.record("send_now_requested", waiting=len(self._inbox))
        return True

    def set_effort(self, name: Optional[str]) -> bool:
        """Switch effort from the next model call on (APP-08-03, SDK-05-22: effort can change at any point of a chat). The
        step cap follows the new effort, the same rule HookState uses at creation. False when the name is unknown/unchanged."""
        if not name or name == self.effort_name or name not in self.settings.efforts:
            return False
        old = self.effort_name
        self.effort_name = name
        self.effort = self.settings.efforts[name]
        h = self.hstate
        h.effort_name = name
        b = self.settings.budget
        caps = [int(c) for c in (b.max_steps, self.effort.max_steps) if c and int(c) > 0]
        h.max_steps = min(caps) if caps else 0
        self.tctx.extra["effort_name"] = name
        self.traj.record("effort_changed", old=old, new=name)
        bus.emit(self.session_id, "effort_changed", old=old, new=name)
        return True

    # ------------------------------------------------------------------ public
    async def run(self, task: str) -> RunResult:
        self._run_t0 = time.time()
        self.traj.record("task", text=task)
        bus.emit(self.session_id, "task", text=task)
        iv = self.hooks.on_user_message(task, self.had_answer)
        fx = self.settings.fixes
        self._task_text = task
        self.tctx.extra["user_task"] = task             # make_picture's job draws for this question
        self.tctx.extra.setdefault("user_texts", []).append(task)   # web_fetch: hosts the user named (F12)
        self.tctx.extra.pop("picture_tasks", None)      # one picture per answer
        self._stop_blocks = 0
        self.tctx.extra["written_this_run"] = set()     # Y: files write made in this message (patch them with edit)
        self._scan_checked = False                      # Z: at most one scan note per message
        self.tctx.extra["scan_run"] = set()             # Z: PDFs transcribed in this message
        self.log.begin_episode()
        self.log.write_notes = bool(fx.progress_draft)
        self.gate = CompletionGate(self.log) if fx.completion_gate else None
        self._tool_calls_n = 0
        self.arb = NoteArbiter()                        # a note offered in the last step of the previous run is not this run's
        self._usage0 = dict(self._usage)                # the receipt reports this message, not the whole chat
        try:
            # inside the try: rendering the attached pages is awaited, and a Stop during it must still end the run
            # with final + receipt, a saved state and the user's message in the chat
            files = files_note(self.workdir) if self.settings.workspace_files else ""
            if files and self.sandbox.backend == "native":  # paths relative to the folder (bash has no /work)
                files = native_paths(self.sandbox, files.replace("Files in /work,", "Files in the folder,"))
            suffix = ("\n\n" + DRAFT_NOTE if fx.progress_draft and not self.had_answer else "") \
                + ("\n\n" + files if files else "")
            try:
                attached = await self._attach_pdf_pages(task)  # the attached pages first, the question after them (BUILD-25-10)
            except BaseException:
                self.ctx.add_user(task + suffix)
                raise
            if attached:
                task = attached_task_text(task, attached)
            self.ctx.add_user(task + suffix)
            notes: List[str] = []
            if iv:
                notes.append(iv.note)
                self._log_hook(iv)
            invoked_note = self._invoked_skill_note()
            if invoked_note:
                notes.append(invoked_note)
            skill_note = self._attached_skill_note(task)
            if skill_note:
                notes.append(skill_note)
            if fx.env_probe and not self._probed and not self.had_answer and (self.tool_allow is None or "bash" in self.tool_allow):
                await self._probe()
            if self.effort.plan_preview and not self.had_answer and self.tool_allow != []:
                await self._plan_preview()
            result = await self._loop(notes)
        except asyncio.CancelledError:
            # a stopped run keeps its context for the next message, every unfinished tool call is answered as interrupted, and
            # the stream still gets final + receipt (Agent SDK: an interrupted turn ends with a result whose terminal_reason is
            # aborted_*; SDK-32-44, SDK-32-143, SDK-13-12)
            self._end_interrupted("cancelled", "Run stopped by the user before it finished.")
            raise
        except CompactionThrashing as e:
            # Claude Code: when compaction cannot free room it stops with a message that says so, instead of looping or
            # dying with a stack trace (how-claude-code-works; audit 2026-11-07 F15). The chat keeps its state.
            msg = ("This chat has grown too large to continue: the context could not be compacted enough. Start a new "
                   "chat, or split the request into smaller parts. Files made so far are kept.")
            self._end_interrupted("context_full", msg, error=str(e)[:300])
            self.had_answer = True
            self.save_state()
            return RunResult(self.session_id, msg, self.hstate.steps, self._tool_calls_n, self._receipt(self._tool_calls_n),
                             "context_full", sorted(self.tctx.extra.get("files_touched", set())),
                             [i.name for i in self.hstate.interventions], *(self._run_usage()[k] for k in
                                                                            ("prompt", "completion", "reasoning")),
                             time.time() - self._run_t0, self._run_usage()["cached"])
        except Exception as e:
            # an error still ends with final + receipt (callers wait for them) and a saved state
            err = f"{type(e).__name__}: {e}"[:500]
            self._end_interrupted("error", f"Run stopped by an error: {err}", error=err)
            raise
        finally:
            self._kill_jobs()
            for t in self.tctx.extra.get("picture_tasks") or []:
                t.cancel()                              # a stopped or failed run leaves no picture job behind
        self.had_answer = True
        self.save_state()
        return result

    def _end_interrupted(self, stopped_by: str, header: str, error: str = "") -> None:
        """A run that ended by a stop or an error: unanswered tool calls get an "interrupted" result (LOG-01-140, LOG-01-501),
        final + receipt events go out so the chat stream ends cleanly, and the state is saved."""
        try:
            n = repair_open_tool_calls(self.ctx.messages)
            if n:
                self.traj.record("interrupted_calls", count=n, why=stopped_by)
            self._take_steering()               # messages queued during the run are in the chat for the next one
            receipt = header + "\n" + self._receipt(self._tool_calls_n)
            extra = {"error": error} if error else {}
            self.traj.record("final", text="", stopped_by=stopped_by, receipt=receipt, **extra)
            bus.emit(self.session_id, "final", text="", stopped_by=stopped_by)
            bus.emit(self.session_id, "receipt", text=receipt)
        except Exception:
            log.exception("could not close the interrupted run of session %s", self.session_id)
        self.save_state()

    async def follow_up(self, text: str) -> RunResult:
        """Continue the same session with a new user message (keeps context)."""
        self._new_message_budget()                     # ARCNAVE-UI
        return await self.run(text)

    async def run_session(self, task: str) -> RunResult:
        """What the chat API runs for a message: the task (a first message, or a follow-up when the chat has an answer), then
        every message queued after the loop took its last step, one after another (Claude Code: a message sent during a run
        waits and runs next if the run ends first; SDK-11-05, CC1-21-52). Returns the last run's result."""
        # a stopped first run leaves had_answer False but its budget spent: the next message still gets its own budget
        r = await (self.follow_up(task) if self.had_answer or self.hstate.steps or self.hstate.tokens else self.run(task))
        while self._inbox:
            text = self._inbox.pop(0)
            self.traj.record("steer", text=text[:2000], how="next_run")
            bus.emit(self.session_id, "steer", text=text[:500])    # the UI marks it delivered, as for a mid-run one
            r = await self.follow_up(text)
        return r

    def _new_message_budget(self) -> None:
        """ARCNAVE-UI: each user message in a chat gets its own steps / time / token budget; the session keeps its
        context. HookState lived per session, so a second message started with the first one's steps and with the wall
        time since the session began (idle time included): "85 % of the budget is used" after 8 s."""
        h = self.hstate
        h.steps, h.tokens, h.t0 = 0, 0, time.time()
        h.budget_warned = False
        h.next_reminder = self.settings.budget.budget_reminder_interval
        h.time = type(h.time)()
        h.calls.clear()
        h.stuck_count = h.verifications = h.same_error = h.solve_runs = 0
        h.solve_active = False
        h.last_error = None
        h.interventions = []
        self.tctx.extra["wall_deadline"] = self._wall_deadline()

    def _wall_deadline(self) -> Optional[float]:
        """Absolute end time of this message's wall budget; None when budget.max_wall_s is 0 (no cap) and no caller
        deadline was given."""
        h = self.hstate
        return h.t0 + h.max_wall_s if h.max_wall_s else None

    def _offered(self, name: str) -> bool:
        """The tool is registered, available, and in this orchestrator's allowlist."""
        t = self.tools.get(name)
        return t is not None and (t.available is None or bool(t.available())) and \
            (self.tool_allow is None or name in self.tool_allow)

    def _native_no_work(self, tc: ToolCall) -> Optional[str]:
        """ARCNAVE-DESKTOP native backend: Git Bash has no /work (there it means the Git install folder). A command that
        names it is returned unrun, before the user is asked to approve it (2026-11-01 test t2c: `mkdir -p /work/rows`)."""
        if self.sandbox.backend != "native" or tc.name != "bash":
            return None
        cmd = str(tc.arguments.get("cmd") or tc.arguments.get("command") or "")
        if not _WORK_IN_BASH.search(cmd):
            return None
        return ("[error] not run: bash on this computer has no /work. Every command starts in the user's folder "
                f"({self.sandbox.bash_path()}), so use paths relative to it (for example rows/p1.txt instead of "
                "/work/rows/p1.txt).")

    def _native_no_web(self, tc: ToolCall) -> Optional[str]:
        """ARCNAVE-DESKTOP native backend with Web off: a network command is returned unrun (audit item 3, see
        _NET_COMMAND), before the user is asked to approve it."""
        if self.sandbox.backend != "native" or tc.name != "bash" or self.sandbox.network:
            return None
        cmd = str(tc.arguments.get("cmd") or tc.arguments.get("command") or "")
        m = _NET_COMMAND.search(cmd)
        if not m:
            return None
        return (f"[error] not run: Web is off for this message, so commands that use the internet ({m.group(0).strip()}) "
                "are refused. Do not try another way to reach the internet; use what is installed and the files here, "
                "or tell the user that this needs Web on.")

    def _native_approval(self, tc: ToolCall) -> Tuple[Optional[str], Optional[str]]:
        """ARCNAVE-DESKTOP native backend: no sandbox, so ask first, as Claude Code does without one
        (code.claude.com/docs/en/iam, "Permission system": read-only tools need no approval; Bash commands and file
        modifications do). Read-only commands (the bash forms of Read / LS / Grep) and new files the agent makes run
        without asking; Claude Cowork also creates files in the chosen folder without asking. (reason, kind) or
        (None, None)."""
        if tc.name == "bash":
            cmd = str(tc.arguments.get("cmd") or tc.arguments.get("command") or "")
            if not cmd.strip():
                # bash(poll=...) / bash(kill=...) act on a job the user already approved, and a call with no command
                # is refused by the tool itself: nothing new runs, and the card would show an empty command
                return None, None
            if self.sandbox.runs_isolated(cmd):
                # 2026-11-10: runs in bubblewrap inside WSL2 (sandbox.native_isolation): sandboxed Bash runs without a
                # prompt (Claude Code autoAllowBashIfSandboxed, CC2-17-57); the delete / send asks (needs_approval)
                # were checked before this and still apply
                return None, None
            roots = [self.sandbox.bash_path()]
            if self.sandbox.scratch is not None:
                roots.append(self.sandbox.bash_path(str(self.sandbox.scratch)))
            try:
                roots.append(self.sandbox.bash_path(str(self.sandbox.skills_root())))   # a skill's own reference files
            except Exception:
                pass
            if read_only_command(cmd, roots):
                return None, None
            # 2026-11-06: "always" covers the command's prefixes, one per subcommand, not every later command
            # (Claude Code permissions docs, "Yes, and don't ask again" / compound commands; audit 02/03)
            keys = command_keys(cmd)
            if keys and all(self.approvals.always_allowed(self.session_id, k) for k in keys):
                return None, None
            return f"Run a command on your computer: {cmd.strip()[:200]}", (keys or None)
        if tc.name in ("write", "edit"):
            try:
                hp = self.sandbox.host_path(str(tc.arguments.get("path") or ""))
            except Exception:
                return None, None                       # the tool refuses the path itself
            made = self.tctx.extra.setdefault("native_made", set())
            if not hp.exists():
                made.add(str(hp))                       # a new file: the agent's own from now on
                return None, None
            if str(hp) in made or self.approvals.always_allowed(self.session_id, "edit"):
                return None, None
            return f"Change your file {hp.name}", "edit"
        return None, None

    def _read_only(self, name: str) -> bool:
        t = self.tools.get(name)
        return bool(t is not None and t.read_only)

    def _approval_details(self, tc: ToolCall) -> str:
        """What the approval card shows. 2026-11-07 (audit F06): the arguments were cut at 500 characters and an edit
        showed nothing, so the user approved what they could not see. Claude Code's permission prompt shows the whole
        command and, for an edit, the diff (permissions docs, "Edit: shows a diff"). bash: the full command; edit: a
        unified diff of the change; write: the new text (cut at 4,000 characters with a note); else the arguments."""
        import difflib
        a = tc.arguments if isinstance(tc.arguments, dict) else {}
        if tc.name == "bash":
            return str(a.get("cmd") or a.get("command") or "")
        if tc.name == "edit":
            old, new = str(a.get("old") or ""), str(a.get("new") or "")
            diff = "\n".join(difflib.unified_diff(old.splitlines(), new.splitlines(), fromfile=str(a.get("path") or ""),
                                                  tofile=str(a.get("path") or ""), lineterm="", n=2))
            if a.get("replace_all"):
                diff += "\n(every occurrence is replaced)"
            return diff[:8000]
        if tc.name == "write":
            text = str(a.get("content") or "")
            head = f"path: {a.get('path')}\n"
            return head + (text if len(text) <= 4000 else text[:4000] + f"\n... ({len(text) - 4000} more characters)")
        return json.dumps(a, ensure_ascii=False)[:4000]

    # ------------------------------------------------------------------ Claude Code replication helpers (docs/18)
    async def _exec_tool(self, tc: ToolCall, tctx: Optional[ToolContext] = None) -> Tuple[str, float, List[Dict[str, Any]]]:
        """Run one tool call. Returns (result text, seconds, images the tool attached to extra["attach_images"])."""
        ctx = tctx or self.tctx
        ctx.extra.pop(ATTACH_KEY, None)                  # never carry images over from an earlier call
        ctx.extra.pop(TRACE_KEY, None)
        bus.emit(self.session_id, "tool_start", name=tc.name, args=tc.arguments, step=self.hstate.steps)
        t1 = time.time()
        obs = await self.tools.call(tc.name, ctx, tc.arguments)
        if self.sandbox.backend == "native" and tc.name != "read" and isinstance(obs, str):
            obs = native_paths(self.sandbox, obs)     # ARCNAVE-DESKTOP: paths as bash can use them (no /work)
        imgs = ctx.extra.pop(ATTACH_KEY, None) or []
        tb = ctx.extra.pop(TRACE_KEY, None)
        if tb:                                           # TOOLS-14-17: the full stack trace goes to the trajectory, not to the model
            self.traj.record("tool_error", name=tc.name, args=tc.arguments, traceback=str(tb)[-8000:])
        return obs, time.time() - t1, [im for im in imgs if isinstance(im, dict) and im.get("data")]

    async def _run_group(self, calls: List[ToolCall], group: List[int], prerun: Dict[int, Tuple[str, float, list, bool]],
                         pending_notes: List[str]) -> None:
        """Consecutive read-only calls, or subagent calls with their own output files, run concurrently (Claude: Read /
        Glob / Grep in parallel; ENG1-07-01 for subagents). calls[group[0]] has
        passed its checks; the others get theirs here (PreToolUse hooks; read-only tools need no approval). Results go
        into prerun by index, so the loop appends them in the original call order."""
        todo: List[int] = [group[0]]
        for g in group[1:]:
            blocked = await self._pre_tool_hook(calls[g], pending_notes)
            if blocked is not None:
                prerun[g] = (blocked, 0.0, [], False)
            else:
                todo.append(g)
        outs = await asyncio.gather(*(self._exec_tool(calls[g], dataclasses.replace(self.tctx, extra=_CallExtra(self.tctx.extra)))
                                      for g in todo))
        for g, (obs, dt, imgs) in zip(todo, outs):
            prerun[g] = (obs, dt, imgs, True)
        self.traj.record("parallel_tools", names=[calls[g].name for g in todo])

    async def _pre_tool_hook(self, tc: ToolCall, pending_notes: List[str]) -> Optional[str]:
        """PreToolUse command hooks: a block returns the tool result for the model (the tool is not run); added context
        becomes a note. permissionDecision "ask" asks the user through the approval flow, even in auto mode (Claude
        Code, CC2-08-580/589); a denied question blocks the call."""
        self._stop_blocks = 0                       # Claude Code: the Stop-block count resets each time the model calls a tool
        if not self.cmd_hooks.active("PreToolUse"):
            return None
        r = await self.cmd_hooks.run("PreToolUse", tc.name, tool_input=tc.arguments)
        self._record_hook_runs(r)
        for c in r.context:
            pending_notes.append(prompts.HOOK_NOTE.format(event="PreToolUse", text=c))
        if r.blocked:
            iv = Intervention("hook_pre_tool", r.reason[:300], "continue", meta={"tool": tc.name})
            self.hstate.interventions.append(iv)
            self._log_hook(iv)
            return prompts.HOOK_BLOCKED_TOOL.format(reason=r.reason)
        if r.ask:
            why = f"hook asks before {tc.name}: {r.ask_reason or 'a PreToolUse hook wants your confirmation'}"[:300]
            self.traj.record("approval", why=why, hook=True)
            ok = await self.approvals.confirm(self.session_id, why, self._approval_details(tc), force=True)
            note = self._count_denial(not ok, why)
            if note:
                pending_notes.append(note)
            if not ok:
                iv = Intervention("hook_pre_tool", "the user did not approve: " + why[:260], "continue",
                                  meta={"tool": tc.name, "ask": True})
                self.hstate.interventions.append(iv)
                self._log_hook(iv)
                return "[denied by user] do not perform this action; choose an alternative or finish"
        return None

    async def _post_tool_hook(self, tc: ToolCall, obs: str, pending_notes: List[str]) -> None:
        """PostToolUse command hooks: the tool already ran, so a block or exit 2 only sends the reason to the model."""
        if not self.cmd_hooks.active("PostToolUse"):
            return
        r = await self.cmd_hooks.run("PostToolUse", tc.name, tool_input=tc.arguments, tool_response=obs)
        self._record_hook_runs(r)
        if r.blocked:
            iv = Intervention("hook_post_tool", r.reason[:300], "continue", meta={"tool": tc.name})
            self.hstate.interventions.append(iv)
            self._log_hook(iv)
            pending_notes.append(prompts.HOOK_NOTE.format(event="PostToolUse", text=r.reason))
        for c in r.context:
            pending_notes.append(prompts.HOOK_NOTE.format(event="PostToolUse", text=c))

    async def _stop_hook(self, final_text: str) -> Optional[str]:
        """Stop (SubagentStop inside a subagent) command hooks: a block keeps the agent working with the reason as a
        note. additionalContext alone is non-error feedback: the agent continues with it as a note (Claude Code, CC2-08-
        671/147/153). Both count toward the cap: after CLAUDE_CODE_STOP_HOOK_BLOCK_CAP (8) blocks in a row with no tool
        call between them the next one is overridden and the turn ends with a warning (CC2-08-665, CC2-09-63)."""
        from .hooks import stop_block_cap
        event = "SubagentStop" if int(self.tctx.extra.get("depth", 0) or 0) > 0 else "Stop"
        if not self.cmd_hooks.active(event):
            return None
        # picture_pending: make_picture's job adds the picture after this answer (tools/picture.py), so a hook that
        # looks for a picture in the answer lets it end
        r = await self.cmd_hooks.run(event, None, last_assistant_message=final_text, stop_hook_active=self._stop_blocks > 0,
                                     picture_pending=bool(self.tctx.extra.get("picture_tasks")))
        self._record_hook_runs(r)
        if not (r.blocked or r.context):
            return None
        cap = stop_block_cap(STOP_HOOK_MAX_BLOCKS)
        if self._stop_blocks >= cap:
            iv = Intervention("hook_stop_cap", f"{event} hook overridden after {cap} blocks in a row with no tool call between them",
                              "continue", meta={"blocks": self._stop_blocks, "event": event})
            self.hstate.interventions.append(iv)
            self._log_hook(iv)
            return None
        self._stop_blocks += 1
        iv = Intervention("hook_stop", (r.reason or "; ".join(r.context))[:300], "continue",
                          meta={"blocks": self._stop_blocks, "event": event})
        self.hstate.interventions.append(iv)
        self._log_hook(iv)
        notes = [prompts.HOOK_NOTE.format(event=event, text=r.reason)] if r.blocked else []
        notes += [f"[Harness note] {event} hook feedback: {c}" for c in r.context]
        return "\n".join(notes)

    def _record_hook_runs(self, r) -> None:
        for rec in r.runs:
            self.traj.record("hook_command", **rec)

    def _invoked_skill_note(self) -> Optional[str]:
        """Claude Code user-invoked skills (CC1-03-4 "`/name` prompts -> skills", CC2-01-120): a skill the user named
        with /name is loaded by the harness before the first model call, whatever the model would have chosen. Used
        once, for the message it came with."""
        names, self.invoked_skills = self.invoked_skills, []
        if not names or not self.skills.all():
            return None
        texts = [(n, skill_tool.load_into(self.tctx, n)) for n in names if self.skills.get(n) is not None]
        texts = [(n, t) for n, t in texts if t]
        if not texts:
            return None
        self.traj.record("skill_invoked", names=[n for n, _ in texts])
        return prompts.USER_SKILL_NOTE.format(names=", ".join(n for n, _ in texts),
                                              body="\n\n".join(t for _, t in texts))

    def _attached_skill_note(self, task: str) -> Optional[str]:
        """Attached files load their skills at the start of the message, before the first model call (Cursor auto-
        attached rules: a glob rule applies when the user tags a matching file; matched with the Claude Code `paths`
        globs). Measured 2026-10-29: Qwen called load_skill first for an uploaded PDF or CSV in 0 of 24 runs, whatever
        the prompt said; it reads the upload straight away. Only the application's [Attached] lines are read."""
        return self._skill_note_for(self._attached_paths(task), "attached")

    @staticmethod
    def _attached_paths(task: str) -> List[str]:
        """The original uploads (/work/docs/<id>/<file>.<ext>, not their pages/ text) named by the [Attached] lines."""
        paths: List[str] = []
        for line in task.splitlines():
            if line.startswith("[Attached]"):
                for p in re.findall(r"/work/docs/[^/\s]+/(?!pages/)[^/\s]+\.\w+", line):
                    p = p.rstrip(".,;)'\"")
                    if p not in paths:
                        paths.append(p)
        return paths

    def _attach_image_upload(self, path: str, side: int, room: int) -> bool:
        p, _ = existing_path(self.tctx, path)
        if p is None:
            return False
        try:
            data = p.read_bytes()
            if p.suffix.lower() == ".gif":
                data = docs_tool.gif_to_png(data)
                if data is None:
                    return False
            data, mime, _ = docs_tool.prepare_image(data, side)
            w, h = docs_tool.image_size(data)
            tokens = docs_tool.image_tokens(w, h)
        except Exception:
            log.exception("could not attach the image %s", path)
            return False
        if tokens > room:
            self.traj.record("attach_skipped", path=path, pages=1, est_tokens=tokens, room=room)
            return False
        header = (f"[Attached image] {path}: the uploaded picture is below. It is already here, so do not open it again "
                  "with read or view_pages; use view_pages only to zoom into a region of it.")
        label = f"{p.name}"
        self.ctx.add_page_images(header, [{"mime": mime, "data": data, "label": label, "tokens": tokens, "text": ""}])
        self.traj.record("images_attached", tool="attach", labels=[label], tokens=tokens, stubbed_tokens=0)
        bus.emit(self.session_id, "images_attached", tool="attach", labels=[label])
        return True

    async def _attach_pdf_pages(self, task: str) -> List[str]:
        """Claude PDF support for an attached PDF of at most ingest.attach_pdf_pages pages: every page image with its
        text goes into the conversation before the question (BUILD-25-07, BUILD-25-10), instead of waiting for the
        agent to call view_pages page by page. Returns the paths whose pages were attached."""
        ing = self.settings.ingest
        cap = int(getattr(ing, "attach_pdf_pages", 0) or 0)
        done: List[str] = []
        if cap <= 0:
            return done
        # BUILD-25-02: a dense PDF can fill the context before the page limit, so the pages must also fit in this share
        # of the window (the rest is left for the work); a PDF that does not fit keeps the view_pages route.
        # 2026-11-07 (audit F03): and in ingest.attach_max_tokens, whatever the window: half of a 974K window let 100
        # pages (~356K tokens, tens of MB of base64) into every request of the chat
        room = int(self.llm.context_window() * float(getattr(ing, "attach_max_window_frac", 0.5)))
        cap_tokens = int(getattr(ing, "attach_max_tokens", 0) or 0)
        if cap_tokens > 0:
            room = min(room, cap_tokens)
        side = max(200, int(ing.agent_image_long_side_px))
        per_page = docs_tool.image_tokens(side, int(side / 1.414)) + 800          # A4 page image + its text, estimated
        for path in self._attached_paths(task):
            if path.lower().endswith(docs_tool.IMAGE_EXTS):
                # 2026-11-06 (vision docs: images work best placed before the text about them; audit 05): an uploaded
                # photo goes into the message before the question, downscaled once before it is first sent (5.x
                # preserved-thinking docs: downscale before sending, never re-encode later). Before, the model read the
                # empty page stub first and spent an extra call to see the photo.
                if self._attach_image_upload(path, side, room):
                    done.append(path)
                continue
            if not path.lower().endswith(".pdf"):
                continue
            p, _ = existing_path(self.tctx, path)
            if p is None:
                continue
            n = docs_tool.pdf_page_count(p)
            if n * per_page > room:
                self.traj.record("attach_skipped", path=path, pages=n, est_tokens=n * per_page, room=room)
                continue
            try:
                pages = await docs_tool.pdf_pages_for_message(p, cap)
            except Exception:                         # a render failure leaves the view_pages route as before
                log.exception("could not attach the pages of %s", path)
                continue
            if not pages:
                continue
            tokens = sum(int(pg["tokens"]) + estimate_tokens(pg.get("text") or "") for pg in pages)
            if tokens > room:
                self.traj.record("attach_skipped", path=path, pages=len(pages), est_tokens=tokens, room=room)
                continue
            header = (f"[Attached pages] {path}: all {len(pages)} pages, each as an image followed by that page's text "
                      "(the same text as pages/NNN.md, so there is no need to read those files). They are "
                      "already here, so do not view them again with view_pages or read; use view_pages only to zoom into "
                      "a region of a page.")
            self.ctx.add_page_images(header, pages)
            labels = [pg["label"] for pg in pages]
            self.traj.record("images_attached", tool="attach", labels=labels,
                             tokens=sum(int(pg["tokens"]) for pg in pages), stubbed_tokens=0)
            bus.emit(self.session_id, "images_attached", tool="attach", labels=labels)
            done.append(path)
        return done

    def _path_skill_note(self, tc: ToolCall) -> Optional[str]:
        """Claude Code path-scoped skills: a skill whose `paths` globs match a file the agent reads, writes or edits
        (or views with a one-file Bash read such as cat or head) loads automatically, as if load_skill had been called."""
        args = tc.arguments if isinstance(tc.arguments, dict) else {}
        if tc.name in FILE_TOOLS or tc.name == "view_pages":
            path = args.get("path")
        elif tc.name == "bash":
            # Claude Code tools-reference: cat, nl, bat, batcat, head, tail, sed -n 'X,Yp', grep, egrep, fgrep, rg on one
            # file with no pipes or redirects count as reading it
            cmd = str(args.get("cmd", ""))
            m = None if re.search(r"[|<>;&]", cmd) else re.match(
                r"\s*(?:cat|nl|bat|batcat|head|tail|sed\s+-n\s+\S+|grep|egrep|fgrep|rg)\s+(?:\S+\s+)*?(/work/\S+)\s*$", cmd)
            path = m.group(1) if m else None
        else:
            return None
        return self._skill_note_for([path] if isinstance(path, str) else [], "opened")

    def _skill_note_for(self, paths: List[str], how: str) -> Optional[str]:
        """Load the not-yet-loaded skills whose `paths` globs match these /work paths; the note that carries them."""
        rels = [p[len("/work/"):] for p in paths if p.startswith("/work/")]
        if not rels or not self.skills.all():
            return None
        loaded = self.tctx.extra.get("skills_loaded", set())
        names = [n for n in self.skills.for_paths(rels) if n not in loaded]
        texts = [(n, skill_tool.load_into(self.tctx, n)) for n in names]
        texts = [(n, t) for n, t in texts if t]
        if not texts:
            return None
        self.traj.record("skill_auto", names=[n for n, _ in texts], path=paths[0], how=how)
        return prompts.PATH_SKILL_NOTE.format(path=", ".join(paths), how=how, names=", ".join(n for n, _ in texts),
                                              body="\n\n".join(t for _, t in texts))

    def _note_files(self, tc: ToolCall, before: set) -> None:
        """Remember which workspace files were read or written last (re-read after an auto-compaction)."""
        new = sorted(set(self.tctx.extra.get("files_touched", set())) - before)
        p = tc.arguments.get("path") if tc.name in FILE_TOOLS and isinstance(tc.arguments, dict) else None
        for f in new + ([p] if isinstance(p, str) else []):
            f = str(f)
            if not f.startswith("/work/"):
                continue
            if f in self._recent_files:
                self._recent_files.remove(f)
            self._recent_files.append(f)
        del self._recent_files[:-50]

    def _add_images(self, tool_name: str, imgs: List[Dict[str, Any]]) -> None:
        """One user message with the tool's images after its result; past agent_images_keep_last images the oldest are
        stubbed down to agent_images_keep_low in one batch (the prefix changes once per batch, not on every image)."""
        self.ctx.add_images(tool_name, imgs)
        keep = int(getattr(self.settings.ingest, "agent_images_keep_last", 40) or 0)
        low = int(getattr(self.settings.ingest, "agent_images_keep_low", 0) or 0)
        saved = self.ctx.mask_old_images(keep, low) if keep > 0 else 0
        labels = [str(im.get("label", "")) for im in imgs]
        self.traj.record("images_attached", tool=tool_name, labels=labels,
                         tokens=sum(int(im.get("tokens") or 0) for im in imgs), stubbed_tokens=saved)
        bus.emit(self.session_id, "images_attached", tool=tool_name, labels=labels)

    # ------------------------------------------------------------------ fixes-v1 helpers
    async def _probe(self) -> None:
        """L: one probe at task start (pwd, ls, command -v for common tools) as the first tool result. Runs once; it is
        not an agent tool use (not counted for the gate, the stuck detector or the step budget)."""
        self._probed = True
        args = {"cmd": PROBE_CMD}
        obs = await self.tools.call("bash", self.tctx, args)
        # the result goes in as a harness note, not as a tool call the model never made (audit 2026-11-07 F19; Claude
        # Code states the environment as text in <env>; an append-only history holds only the model's own turns)
        self.ctx.add_note("[Harness note] Environment probe run by the application (pwd, files, tools on PATH):\n" + obs[:6000])
        self.traj.record("probe", result=obs if self.settings.fixes.full_trace else obs[:2000])
        bus.emit(self.session_id, "probe", result=obs[:1500])

    async def _add_picture(self, final_text: str) -> str:
        """make_picture (tools/picture.py): wait for the background picture job and add its picture under the answer, as
        content, so the stream and the app show it like any widget block."""
        tasks = self.tctx.extra.get("picture_tasks") or []
        if not tasks:
            return final_text
        bus.emit(self.session_id, "status", text="Drawing the picture")
        t0 = time.time()
        try:
            r = await tasks[0]
        except asyncio.CancelledError:
            raise
        except Exception as e:
            r = {"text": "", "problems": [f"{type(e).__name__}: {e}"[:300]], "rounds": [], "shown": False, "s": 0}
        self.traj.record("picture", waited_s=round(time.time() - t0, 1), job_s=r.get("s"), shown=r.get("shown"),
                         problems=r.get("problems"), rounds=r.get("rounds"))
        text = r.get("text") or ""
        if text:
            bus.emit(self.session_id, "content", text=text)
        return (final_text or "") + text

    def _kill_jobs(self) -> None:
        """C: run end kills every background job (0 orphans). V: in a task container the jobs stay up, since a server
        the task started may be what its verifier checks; the container is removed after verification."""
        bg = self.tctx.extra.get("bg")
        if bg is not None and bg.jobs and self.settings.fixes.keep_services and self.sandbox.backend == "unsafe":
            self.traj.record("bg_kept", running=len(bg.jobs))
            return
        if bg is not None and bg.jobs:
            n = bg.kill_all()
            self.traj.record("bg_cleanup", killed=n, orphans=bg.orphans())

    def _gate_note(self, final_by: str, force_final: bool, write_only: bool) -> Optional[str]:
        """M: runs only on an agent-initiated final. Hard stops (budget_stop = deadline / steps cap, verify_cap) skip it;
        after a loop stop only check (1) applies."""
        if self.gate is None or self.hstate.pushback_active:      # the pushback verdict flow owns that final
            return None
        if final_by == "loop_stop":
            loop_stopped = True
        elif final_by or force_final or write_only:
            return None
        else:
            loop_stopped = False
        hit = self.gate.check(self._task_text, loop_stopped, self.hstate.time.late_issued, self.settings.fixes.clear_keep)
        if hit is None:
            return None
        iv = Intervention("completion_gate", hit[1], "continue", meta={"check": hit[0], "rejections": self.gate.rejections})
        self.hstate.interventions.append(iv)
        self._log_hook(iv)
        return hit[1]

    def _scan_note(self, final_text: str, final_by: str, force_final: bool, write_only: bool) -> Optional[str]:
        """Z: one note per message on an agent-initiated final: cut-off scanned pages never looked at, or an
        "image-verified" claim while some transcribed pages were never seen. Hard stops skip it."""
        if not self.settings.fixes.scan_check or self._scan_checked or final_by or force_final or write_only:
            return None
        hit = scan_check(self.tctx.extra.get("scan_pages", {}), final_text, self.tctx.extra.get("scan_run", set()))
        if hit is None:
            return None
        self._scan_checked = True
        iv = Intervention("scan_check", hit[1], "continue", meta={"check": hit[0]})
        self.hstate.interventions.append(iv)
        self._log_hook(iv)
        return hit[1]

    def _arb_active(self) -> bool:
        f = self.settings.fixes
        return bool(f.truncation_guard or f.repetition_trigger or f.completion_gate or f.soft_budget)

    # ------------------------------------------------------------------ plan preview
    async def _plan_preview(self) -> None:
        msgs = self.ctx.build([prompts.PLAN_PREVIEW_REQUEST])
        # the same tools as every later step with tool_choice "none" (audit 2026-11-07 F19): the chat template renders
        # the tools first, so a call without them put a different prefix in the cache (preserved-thinking edit table:
        # changing tools is an invalid edit, tool_choice is a valid one)
        res = await self._llm_call(msgs, tools=self.tools.schemas(self.tool_allow), effort_override=None, stage="plan",
                                   tool_choice="none")
        plan = res.content.strip()
        if plan:
            self.ctx.add_assistant(plan, None, "")
            bus.emit(self.session_id, "plan", text=plan)
            self.traj.record("plan", text=plan)

    # ------------------------------------------------------------------ main loop
    async def _loop(self, pending_notes: List[str]) -> RunResult:
        final_text = ""
        stopped_by = "final"
        final_by = ""               # the intervention that ended the run (later 'continue' notes do not overwrite it)
        tool_calls_n = 0
        force_final = False
        write_only = False          # one step with only write/edit after a loop stop, so the deliverable can be saved
        fx = self.settings.fixes
        self._len_rounds = 0
        empty_nudges = 0            # C1: empty replies in a row that were re-prompted
        announce_retries = 0        # CC1-21-5: announced-but-missing tool calls asked again since the last tool call
        open_todo_rounds = 0        # BUILD-36-30: continuations for open task-list items in this message
        while True:
            self._guard_fired = False
            iv = self.hooks.before_step()
            if iv:
                self._log_hook(iv)
                pending_notes.append(_note(iv.name, iv.note))
                if iv.control in ("stop", "finalize"):
                    if iv.name == "budget_stop" and not (force_final or final_by):
                        write_only = True        # one write/edit-only step to save a result (BUDGET_STOP_NOTE); the
                    else:                        # next step's budget_stop then ends the run
                        force_final = True
                        write_only = False
                    final_by = final_by or iv.name
            if self.hstate.soft:                      # A: time notes; the 90 % note is the lowest-priority blocking one
                for siv in self.hooks.soft_notes():
                    self._log_hook(siv)
                    if siv.name == "time_90":
                        self.arb.offer("time_90", siv.note)
                    else:
                        pending_notes.append(_note(siv.name, siv.note))
            offers, deferred = self.arb.take()        # at most one blocking note per step
            for o in offers:
                if o.note:
                    pending_notes.append(_note(o.name, o.note))
                if o.name == "time_90":
                    self.hstate.time.late_issued = True
            if deferred:
                self.traj.record("hook_deferred", names=deferred, by=[o.name for o in offers])
            # context policy
            info = await self.ctx.enforce(self.llm)
            if info.get("masked") or info.get("summarized") or info.get("cleared"):
                bus.emit(self.session_id, "compaction", **{k: v for k, v in info.items() if k != "summary_error"})
                self.traj.record("compaction", **info)
                if fx.progress_draft and self.log.write_notes and (info.get("summarized") or info.get("cleared")):
                    tail = self.log.notes_tail()
                    if tail:
                        pending_notes.append("[Harness note] Progress so far (kept by the harness):\n" + tail)
                if info.get("summarized"):
                    pending_notes.append(self._compacted_note())
            if info.get("clear_warning"):             # O (BUILD-08-15)
                note = prompts.CLEAR_WARNING_NOTE.format(keep=self.settings.fixes.clear_keep)
                if self.sandbox.scratch is not None:  # native: working files go in the scratch folder
                    note = note.replace("a file in /work", "a file in your scratch folder ("
                                        + self.sandbox.bash_path(str(self.sandbox.scratch)) + ")")
                pending_notes.append(note)
                self.traj.record("clear_warning", tokens=info.get("tokens_before"))
                bus.emit(self.session_id, "hook", name="clear_warning")
            # stored notes go into the history now (after the last tool result); transient ones ride this request only
            for n in pending_notes:
                if not isinstance(n, _Transient):
                    self.ctx.add_note(n)
            self._take_steering()                     # C4: messages sent during the run, after the current tool results
            msgs = self.ctx.build([n for n in pending_notes if isinstance(n, _Transient)])
            pending_notes = []
            # 2026-11-06: the tools list stays the same on every step. Claude 5.x docs (preserved-thinking edit table):
            # adding or removing tools is an invalid edit, changing tool_choice is valid; the Qwen template renders the
            # tools first, so dropping them re-read the whole context (4 times in the app log, ~47M chars). A final
            # step sends tool_choice "none"; a write-only step keeps "auto" and the refusal below turns away any other
            # tool, as before.
            tools = self.tools.schemas(self.tool_allow)
            tool_choice = "none" if (force_final and not write_only) else None
            eff_override = "medium" if self.hstate.pushback_active else None
            res = await self._llm_call(msgs, tools=tools, effort_override=eff_override, stage="step",
                                       tool_choice=tool_choice)
            # ---- F: output cut at the token limit -> execute no tool call from this response, ask to resume
            if res.finish_reason != "length":
                self._len_rounds = 0
            elif fx.truncation_guard and self._len_rounds < fx.truncation_max_rounds:
                self._len_rounds += 1
                if res.content.strip():
                    self.ctx.add_assistant(res.content, None, "")       # the cut text stays; its tool calls are dropped
                iv = Intervention("length_recovery", LENGTH_NOTE, "continue",
                                  meta={"round": self._len_rounds, "tool_calls_dropped": len(res.tool_calls)})
                self.hstate.interventions.append(iv)
                self._log_hook(iv)
                self.arb.offer("length_recovery", LENGTH_NOTE)
                self.hstate.last_reasoning_windows.clear()              # a recovery turn is not a stall
                continue
            if self._guard_fired and self._arb_active():
                self.arb.offer("reasoning_stall", "")                   # the guard owned this step: lower notes wait
            # ---- C1: no tool call and no text (also a reply that is only thinking): the empty reply is not added to the
            # history; the model is asked to continue, at most EMPTY_NUDGE_MAX times in a row (Anthropic computer-use loop,
            # LOG-01-430, GH2-04-40), then the run ends with an honest message instead of an empty answer
            if res.tool_calls:
                announce_retries = 0
            if res.tool_calls or res.content.strip():
                empty_nudges = 0
            else:
                if empty_nudges < EMPTY_NUDGE_MAX:
                    empty_nudges += 1
                    iv = Intervention("empty_reply", EMPTY_REPLY_NOTE, "continue",
                                      meta={"round": empty_nudges, "reasoning_chars": len(res.reasoning or ""),
                                            "finish": res.finish_reason})
                    self.hstate.interventions.append(iv)
                    self._log_hook(iv)
                    pending_notes.append(EMPTY_REPLY_NOTE)
                    self.hstate.last_reasoning_windows.clear()                  # a re-prompt turn is not a stall
                    continue
                final_text = (f"(No answer: the model sent an empty reply {empty_nudges + 1} times in a row, even after being asked "
                              f"to continue. Work done so far: {tool_calls_n} tool calls"
                              + (f"; files: {', '.join(sorted(self.tctx.extra.get('files_touched', set())))}"
                                 if self.tctx.extra.get("files_touched") else "")
                              + ". Please ask again, or rephrase the question.)")
                self.ctx.add_assistant(final_text, None, "")
                if self.stream_content:
                    bus.emit(self.session_id, "content", text=final_text)
                stopped_by = "empty_reply"
                break
            # ---- no tool call -> final answer
            if not res.tool_calls:
                final_text = res.content.strip()
                self.ctx.add_assistant(final_text, None, res.reasoning)
                znote = self._scan_note(final_text, final_by, force_final, write_only)   # Z
                if znote:
                    pending_notes.append(znote)
                    self.hstate.last_reasoning_windows.clear()                  # a rejection turn is not a stall
                    continue
                gnote = self._gate_note(final_by, force_final, write_only)      # M
                if gnote:
                    self.arb.offer("completion_gate", gnote)
                    self.hstate.last_reasoning_windows.clear()                  # a rejection turn is not a stall
                    continue
                if (fx.announce_retry and not (final_by or force_final or write_only)
                        and announce_retries < ANNOUNCE_RETRY_MAX and announces_action(final_text)):
                    announce_retries += 1                                       # CC1-21-5
                    iv = Intervention("announce_retry", ANNOUNCE_NOTE, "continue", meta={"round": announce_retries})
                    self.hstate.interventions.append(iv)
                    self._log_hook(iv)
                    pending_notes.append(ANNOUNCE_NOTE)
                    self.hstate.last_reasoning_windows.clear()                  # a re-prompt turn is not a stall
                    continue
                tnote = None
                if (fx.open_todo_check and not (final_by or force_final or write_only) and open_todo_rounds < OPEN_TODO_MAX
                        and self.log.last_index(("todo_write",)) >= self.log.base):   # list written in this message
                    tnote = open_todo_note(self.tctx.extra.get("todos") or [], final_text)
                if tnote:
                    open_todo_rounds += 1                                       # BUILD-36-30
                    iv = Intervention("open_todos", tnote[:300], "continue", meta={"round": open_todo_rounds})
                    self.hstate.interventions.append(iv)
                    self._log_hook(iv)
                    pending_notes.append(tnote)
                    self.hstate.last_reasoning_windows.clear()
                    continue
                if not (force_final or write_only):
                    snote = await self._stop_hook(final_text)                  # settings().hooks Stop
                    if snote:
                        pending_notes.append(snote)
                        continue
                if self._inbox and not (force_final or write_only):
                    continue                    # C4: a message came in during the run: the next step hands it to the model
                if force_final or write_only:
                    stopped_by = final_by or "budget"
                break
            # ---- tool calls: up to budget.max_tool_calls_per_step from one response, run in order (with
            # budget.parallel_read_only, consecutive read-only calls run concurrently; results keep the call order).
            # Every call gets a result (the chat template needs one per call); once the run must finish, the rest are
            # answered unrun. Images a tool attached go in one user message per tool after the step's tool results.
            cap_n = max(1, int(self.settings.budget.max_tool_calls_per_step))
            # 2026-11-06 (parallel tool use docs: a call you choose not to run still gets a tool_result; TOOLS-05-05):
            # calls past the cap stay in the history and are answered "not executed" instead of vanishing
            calls = res.tool_calls
            self.ctx.add_assistant(res.content or "", [{"id": tc.id, "type": "function",
                                                        "function": {"name": tc.name, "arguments": json.dumps(tc.arguments, ensure_ascii=False)}}
                                                       for tc in calls], res.reasoning)
            skip = ""
            over_calls = calls[cap_n:]
            calls = calls[:cap_n]
            parallel = len(calls) > 1 and bool(self.settings.budget.parallel_read_only)
            prerun: Dict[int, Tuple[str, float, list, bool]] = {}
            images_after: List[Tuple[str, List[Dict[str, Any]]]] = []
            for k, tc in enumerate(calls):
                pre = prerun.pop(k, None)               # already run (or blocked) as part of a parallel group
                last_write = is_poll = False
                if pre is None:
                    if skip:
                        self.ctx.add_tool_result(tc.id, tc.name, skip)
                        continue
                    if force_final or (write_only and tc.name not in ("write", "edit")):
                        # model ignored finalize request; answer with what we have
                        self.ctx.add_tool_result(tc.id, tc.name, f"[harness] tool execution refused ({final_by or 'budget'}). Give the final answer now.")
                        pending_notes.append(_Transient("[Harness note] Final answer required now. No more tools."))
                        force_final, write_only = True, False
                        skip = "[harness] not executed: the run is finishing. Give the final answer now."
                        continue
                    last_write = write_only
                    if write_only:
                        force_final, write_only = True, False      # this write/edit is the last tool call
                    # poll / kill are always in the bash schema now (background jobs work on bwrap too)
                    is_poll = bool(tc.name == "bash" and (tc.arguments.get("poll") or tc.arguments.get("kill")))
                    iv = None if is_poll else self.hooks.before_tool(tc.name)          # C: polls are not re-checks
                    if iv:
                        self._log_hook(iv)
                        self.ctx.add_tool_result(tc.id, tc.name, "[harness] action not executed: " + iv.note)
                        force_final = True
                        final_by = final_by or iv.name
                        pending_notes.append(_note(iv.name, iv.note))
                        skip = "[harness] action not executed: " + iv.note
                        continue
                    blocked = await self._pre_tool_hook(tc, pending_notes)          # settings().hooks PreToolUse
                    if blocked is not None:
                        self.ctx.add_tool_result(tc.id, tc.name, blocked)
                        self.traj.record("tool", name=tc.name, args=tc.arguments, result=blocked, blocked=True)
                        continue
                    # arguments first: a call that fails on them is answered with the error, never put to the user
                    fixed, bad = self.tools.precheck(tc.name, tc.arguments)
                    if bad:
                        self.ctx.add_tool_result(tc.id, tc.name, bad)
                        self.traj.record("tool", name=tc.name, args=tc.arguments, result=bad, blocked=True)
                        continue
                    tc.arguments = fixed
                    if invalid_json_args(tc.arguments):
                        # arguments that are not JSON cannot be shown on an approval card (it came up empty, or named
                        # the folder as the file to change) and the tool refuses them anyway: answer without asking
                        bad = invalid_json_result(tc.name, tc.arguments)
                        self.ctx.add_tool_result(tc.id, tc.name, bad)
                        self.traj.record("tool", name=tc.name, args=tc.arguments, result=bad, blocked=True)
                        continue
                    # approval gate
                    nowork = self._native_no_work(tc) or self._native_no_web(tc)
                    if nowork:
                        self.ctx.add_tool_result(tc.id, tc.name, nowork)
                        self.traj.record("tool", name=tc.name, args=tc.arguments, result=nowork, blocked=True)
                        continue
                    why = self.approvals.needs_approval(tc.name, tc.arguments)
                    akey = None
                    if not why and self.sandbox.backend == "native":
                        why, akey = self._native_approval(tc)
                    if why:
                        self.traj.record("approval", why=why)
                        ok = await self.approvals.confirm(self.session_id, why, self._approval_details(tc),
                                                          always_key=akey)
                        note = self._count_denial(not ok, why)
                        if note:
                            pending_notes.append(note)
                        if not ok:
                            obs = "[denied by user] do not perform this action; choose an alternative or finish"
                            self.ctx.add_tool_result(tc.id, tc.name, obs)
                            self.traj.record("tool", name=tc.name, args=tc.arguments, result=obs, denied=True)
                            continue
                    # Claude: read-only calls (Read / Glob / Grep) run in parallel, others in sequence
                    if parallel and not last_write and self._read_only(tc.name):
                        group = [k]
                        for g in range(k + 1, len(calls)):
                            if not self._read_only(calls[g].name) or self.approvals.needs_approval(calls[g].name, calls[g].arguments):
                                break
                            group.append(g)
                        if len(group) > 1:
                            await self._run_group(calls, group, prerun, pending_notes)
                            pre = prerun.pop(k)
                    # ENG1-07-01: Anthropic's lead agent runs 3-5 differently briefed subagents at the same time; the
                    # subagent calls of one turn run together when each writes its own output_file (2026-10-30,
                    # t_1997dc474b: three run_subagent calls ran one after another)
                    elif parallel and tc.name == "run_subagent":
                        group, outs = [k], {_subagent_out(tc)}
                        for g in range(k + 1, len(calls)):
                            c = calls[g]
                            if (c.name != "run_subagent" or _subagent_out(c) in outs
                                    or self.approvals.needs_approval(c.name, c.arguments)):
                                break
                            group.append(g)
                            outs.add(_subagent_out(c))
                        if len(group) > 1:
                            await self._run_group(calls, group, prerun, pending_notes)
                            pre = prerun.pop(k)
                if pre is not None and not pre[3]:             # blocked by a PreToolUse hook inside the group
                    self.ctx.add_tool_result(tc.id, tc.name, pre[0])
                    self.traj.record("tool", name=tc.name, args=tc.arguments, result=pre[0], blocked=True)
                    continue
                # execute
                before = set(self.tctx.extra.get("files_touched", set()))
                if pre is not None:
                    obs, dt, imgs = pre[0], pre[1], pre[2]
                else:
                    obs, dt, imgs = await self._exec_tool(tc)
                self._note_files(tc, before)
                if imgs:
                    images_after.append((tc.name, imgs))
                tool_calls_n += 1
                self._tool_calls_n = tool_calls_n
                files = sorted(self.tctx.extra.get("files_touched", set()))
                bus.emit(self.session_id, "tool_end", name=tc.name, duration_s=round(dt, 2), result=obs[:1500], step=self.hstate.steps)
                self.traj.record("tool", name=tc.name, args=tc.arguments, result=obs if self.settings.fixes.full_trace else obs[:4000], duration_s=dt, files=files)
                self.ctx.add_tool_result(tc.id, tc.name, obs)
                self.log.add(self.hstate.steps, tc.name, tc.arguments, obs)           # B / M evidence, outside the model context
                self.save_state()      # after every tool result, as Claude Code writes its transcript as it goes (audit F31)
                if tc.name == "confirm_action":
                    note = self._count_denial(obs.startswith("[denied"), str(tc.arguments.get("action", ""))[:80])
                    if note:
                        pending_notes.append(note)
                if last_write:
                    skip = "[harness] not executed: the run is finishing. Give the final answer now."
                if is_poll and re.search(r"\[job \w+ running", obs):
                    iv = None          # C: polling a running job is waiting, not a repeat (its limit is the time budget)
                else:
                    self.hstate.root = int(self.tctx.extra.get("depth", 0) or 0) == 0
                    iv = self.hooks.after_tool(tc.name, tc.arguments, obs)
                if iv:
                    self._log_hook(iv)
                    if iv.name in ("loop_warn", "loop_stop"):
                        self.arb.offer(iv.name, iv.note, force=iv.control == "finalize")
                    else:
                        pending_notes.append(iv.note)
                    if iv.control == "finalize" and not force_final:
                        write_only = True
                        final_by = final_by or iv.name
                        skip = "[harness] not executed: " + iv.note
                await self._post_tool_hook(tc, obs, pending_notes)                  # settings().hooks PostToolUse
                note = self._path_skill_note(tc)                                    # Claude Code `paths` skills
                if note:
                    pending_notes.append(note)
            for tc in over_calls:                  # results stay in call order: the cut calls are answered last
                self.ctx.add_tool_result(tc.id, tc.name, f"[harness] not executed: at most {cap_n} tool calls run per "
                                         "turn. Call it again in your next turn if you still need it.")
            for name, imgs in images_after:
                self._add_images(name, imgs)
        # ---------------- wrap up
        final_text = await self._add_picture(final_text)
        self._kill_jobs()
        wall = time.time() - self._run_t0
        files = sorted(self.tctx.extra.get("files_touched", set()) | self._changed_files())
        receipt = self._receipt(tool_calls_n)
        self.traj.record("final", text=final_text, stopped_by=stopped_by, receipt=receipt)
        bus.emit(self.session_id, "final", text=final_text, stopped_by=stopped_by)
        # input / cache read / output apart (Claude Code shows them separately); prompt_tokens stays the sum of the first two
        u = self._run_usage()
        cached = min(u["cached"], u["prompt"])
        usage = {"input_tokens": u["prompt"] - cached, "cached_tokens": cached,
                 "output_tokens": u["completion"], "reasoning_tokens": u["reasoning"]}
        bus.emit(self.session_id, "receipt", text=receipt, usage=usage)
        return RunResult(self.session_id, final_text, self.hstate.steps, tool_calls_n, receipt, stopped_by, files,
                         [i.name for i in self.hstate.interventions], u["prompt"], u["completion"],
                         u["reasoning"], wall, cached)

    def _run_usage(self) -> Dict[str, int]:
        """Tokens of the current message. One Orchestrator serves a whole chat, and steps and tool calls are counted
        per message: a receipt that added the earlier messages' tokens and the time since the chat was opened said a
        10-second follow-up took an hour."""
        return {k: v - self._usage0.get(k, 0) for k, v in self._usage.items()}

    def _receipt(self, tool_calls_n: int) -> str:
        wall = time.time() - self._run_t0
        u = self._run_usage()
        files = sorted(self.tctx.extra.get("files_touched", set()) | self._changed_files())
        last_task = next((m.get("content") for m in reversed(self.ctx.messages) if m.get("role") == "user"
                          and isinstance(m.get("content"), str)
                          and not str(m.get("content", "")).startswith("[Harness note]")), "")
        return prompts.RECEIPT_TEMPLATE.format(
            task=str(last_task or "")[:120],
            steps=self.hstate.steps, tool_calls=tool_calls_n,
            prompt_tokens=u["prompt"], completion_tokens=u["completion"],
            cached_tokens=min(u["cached"], u["prompt"]),
            input_tokens=max(0, u["prompt"] - u["cached"]),
            reasoning_tokens=u["reasoning"], wall_s=wall, effort=self.effort_name,
            files=", ".join(files) or "-", interventions=", ".join(i.name for i in self.hstate.interventions) or "none")

    # ------------------------------------------------------------------ llm call w/ streaming + stall cut
    async def _llm_call(self, msgs, *, tools, effort_override: Optional[str], stage: str,
                        tool_choice: Optional[str] = None) -> LLMResult:
        eff = self.effort
        kw: Dict[str, Any] = {"effort": eff}
        if tool_choice and tools:
            kw["tool_choice"] = tool_choice
        if int(self.tctx.extra.get("depth", 0) or 0) == 0:
            # retries run in the client's worker thread: the notice goes to the bus on this loop (Claude Code shows
            # "Retrying in Ns · attempt x/y"); subagents share the client, so their retries show in this chat
            loop = asyncio.get_running_loop()
            sid = self.session_id
            self.llm.on_retry = lambda a, of, w, why: loop.call_soon_threadsafe(
                lambda: bus.emit(sid, "retrying", attempt=a, of=of, wait_s=w, reason=why))
        if effort_override:
            kw["reasoning_effort"] = effort_override
        # tool steps after the plan use lower effort (routine), final/plan use profile effort
        fx = self.settings.fixes
        if stage == "step" and tools and self.effort_name in ("standard", "high") and not self.hstate.pushback_active \
                and not fx.medium_effort:
            kw["reasoning_effort"] = "low" if self.hstate.steps > 1 else eff.reasoning_effort
        if fx.medium_effort and self.effort_name == "standard" and not effort_override:
            # G: one effort value on every request of the standard mode, replacing the low-on-tool-steps override.
            # 2026-11-07 (audit F09): it used to override every mode, so the app's light / ultra modes and the pushback
            # override never reached the model (effort docs: the effort level is the user's cost / quality knob)
            kw["reasoning_effort"] = "medium"
        base = len(self.ctx.system_messages()) + len(self.ctx.messages)
        extra = msgs[base:]                       # this call's notes / requests, re-appended after any recovery
        recoveries = ["mask", "summarize", "minimal"]
        images_dropped = False                    # a refused image was removed once in this call (CC1-21-25/26)
        stream_retries = 0                        # P: re-sends of a cut stream (at most 2, only before answer text)
        content_seen = False                      # answer text already streamed to the user in this call
        while True:
            n_ctx = len(self.ctx.messages)
            cached = self.ctx.anchor_tokens()     # unchanged history since the last request: prefix-cache hit
            kw["max_tokens"] = self._time_cap(self._output_budget(eff.max_tokens, extra, tools))
            res: Optional[LLMResult] = None
            reasoning_buf = ""
            stall_cut = False
            stall = {"flag": False}
            stall_trigger = ""
            self.hooks.new_stream()
            stream = self.llm.stream(msgs, tools=tools,
                                     should_stop=lambda: stall["flag"] or (self._send_now and bool(self._inbox)),
                                     **kw)
            try:
                try:
                    async for ev in stream:
                        t = ev.get("type")
                        if t == "reasoning":
                            reasoning_buf += ev["text"]
                            bus.emit(self.session_id, "reasoning", text=ev["text"])
                            hit = ""
                            if len(reasoning_buf) % 1500 < len(ev["text"]):
                                if not stall_cut and self.hooks.on_reasoning_chunk(reasoning_buf[-1500:]):
                                    hit = "ngram"
                            if fx.repetition_trigger and self.hooks.on_reasoning_delta(ev["text"]) and not hit:
                                hit = "repeat50x10"           # H: second trigger of the same guard
                            if hit and not stall_cut:
                                stall_cut = True
                                stall["flag"] = True
                                stall_trigger = hit
                        elif t == "content":
                            if ev["text"].strip():
                                content_seen = True
                            if self.stream_content and stage != "plan":
                                bus.emit(self.session_id, "content", text=ev["text"])
                        elif t == "error":
                            raise RuntimeError(ev.get("error"))
                        elif t == "done":
                            res = ev["result"]
                finally:
                    # closed here, on every way out (error event, Stop, a normal end): the stream's own cleanup
                    # tells its reader thread to stop and close the connection, instead of waiting for the
                    # garbage collector to finalise an abandoned generator
                    closer = getattr(stream, "aclose", None)
                    if closer is not None:
                        await closer()
            except RuntimeError as e:
                # P (LOG-01-431), 2026-11-06 by stage as Claude Code does (errors page): a stream cut before any answer
                # text is sent again, up to 2 times; once answer text has streamed it is NOT re-sent (it would be shown
                # twice): the run ends with the error and the partial answer stays.
                if fx.stream_retry and stream_retries < 2 and STREAM_CUT in str(e) and not content_seen:
                    stream_retries += 1
                    self.traj.record("stream_retry", error=str(e)[:300], reasoning_chars=len(reasoning_buf),
                                     attempt=stream_retries)
                    bus.emit(self.session_id, "hook", name="stream_retry")
                    continue
                # 2026-11-14 (GAIA run 2, 872bfbb1): the model service refused a request because of an attached image
                # (HTTP 400 "Download multimodal file timed out") and the run ended. Claude Code removes a refused image
                # and re-sends, so the session continues (CC1-21-25, CC1-21-26); once per call, before anything streamed.
                if (not images_dropped and not content_seen and _is_image_refusal(str(e))
                        and self.ctx.drop_images(IMAGE_REFUSED_FMT)):
                    images_dropped = True
                    self.traj.record("image_refusal_recovery", error=str(e)[:300])
                    bus.emit(self.session_id, "hook", name="image_refusal_recovery")
                    msgs = self.ctx.build() + [m for m in extra if not _has_image(m)]
                    continue
                # context overflow (vLLM HTTP 400): recover instead of ending the run (Terminus 2 unwind ->
                # summarize -> minimal context; OpenHands CondensationRequest). Other errors propagate.
                if not _is_context_overflow(str(e)) or not recoveries:
                    raise
                how = recoveries.pop(0)
                before = self.ctx.total_tokens()
                if how == "mask":
                    self.ctx.mask_old_observations(2)
                elif how == "summarize":
                    try:
                        await self.ctx.summarize(self.llm, keep_last=4)
                    except Exception:
                        self.ctx.mask_old_observations(1)
                else:
                    self.ctx.minimal()
                self.traj.record("overflow_recovery", how=how, error=str(e)[:300], tokens_before=before,
                                 tokens_after=self.ctx.total_tokens())
                bus.emit(self.session_id, "compaction", overflow_recovery=how)
                msgs = self.ctx.build() + extra
                continue
            if self._send_now and self._inbox and (res is None or res.raw.get("aborted")):
                # "Send now": this call was cut for the queued messages; they join the context and the call runs again
                n = self._take_steering()
                self.traj.record("send_now", messages=n, reasoning_chars=len(reasoning_buf))
                bus.emit(self.session_id, "hook", name="send_now")
                msgs = self.ctx.build() + extra
                continue
            break
        if res is None:
            res = LLMResult(content="", finish_reason="error")
        if res.prompt_tokens and len(self.ctx.messages) == n_ctx:
            self.ctx.set_anchor(n_ctx, res.prompt_tokens)
        if stall_cut and fx.truncation_guard and res.finish_reason == "length":
            stall_cut = False                         # F owns a length cut: the stall guard (and H) do not act
        if stall_cut:
            iv = Intervention("reasoning_stall", "[Harness note] Your reasoning is repeating itself. Commit to the best-supported answer now.",
                              "continue", meta={"trigger": stall_trigger})
            self.hstate.interventions.append(iv)
            self._log_hook(iv)
            self._guard_fired = True
        if stall_cut and (res.raw.get("aborted") or (not res.tool_calls and not res.content.strip())):
            # model is thinking in circles: abort the stream, ask for a direct answer with thinking off
            res = await self.llm.chat(msgs + [{"role": "system", "content": "[Harness note] Answer directly now. Thinking is disabled for this turn."}],
                                      tools=tools, enable_thinking=False, max_tokens=kw["max_tokens"],
                                      # the step's own settings: on a forced-final step (tool_choice "none") a re-ask
                                      # without it could come back with tool calls, each refused at the cost of a step
                                      **{k: kw[k] for k in ("tool_choice",) if k in kw})
        # GH1-20-168: the server's own cache count (usage.prompt_tokens_details.cached_tokens) when it sent one, else the
        # harness estimate from the unchanged-prefix anchor
        cached_est = min(cached, res.prompt_tokens)
        cached_used = cached_est if res.cached_tokens is None else min(max(0, res.cached_tokens), res.prompt_tokens)
        if res.completion_tokens and res.latency_s > 0:   # X: this run's measured decode rate
            self._decode[0] += res.completion_tokens
            self._decode[1] += max(0.0, res.latency_s - (res.ttft_s or 0.0))
        self._usage["prompt"] += res.prompt_tokens
        self._usage["completion"] += res.completion_tokens
        self._usage["reasoning"] += res.reasoning_tokens
        self._usage["cached"] += cached_used
        budget_add = self.hooks.add_usage(res.prompt_tokens, res.completion_tokens, cached_used)
        full = self.settings.fixes.full_trace      # logging only (benchmarks): whole thinking, reply and tool args
        self.traj.record("llm", stage=stage, prompt_tokens=res.prompt_tokens, completion_tokens=res.completion_tokens,
                         cached_tokens=res.cached_tokens, cached_est=cached_est,
                         budget_add=budget_add, budget_total=self.hstate.tokens,
                         reasoning_tokens=res.reasoning_tokens, latency_s=round(res.latency_s, 2), ttft_s=round(res.ttft_s, 2),
                         finish=res.finish_reason, tool_calls=[tc.name for tc in res.tool_calls],
                         effort=kw.get("reasoning_effort") or eff.reasoning_effort, stall_cut=stall_cut,
                         content=res.content if full else res.content[:2000],
                         **({"reasoning": res.reasoning, "tool_args": [{"name": tc.name, "args": tc.arguments}
                                                                     for tc in res.tool_calls]} if full else {}))
        bus.emit(self.session_id, "llm", stage=stage, prompt_tokens=res.prompt_tokens, completion_tokens=res.completion_tokens,
                 cached_tokens=cached_used, input_tokens=max(0, res.prompt_tokens - cached_used),
                 cached_source="server" if res.cached_tokens is not None else "estimate",
                 reasoning_tokens=res.reasoning_tokens, latency_s=round(res.latency_s, 2), ttft_s=round(res.ttft_s, 2))
        return res

    def _time_cap(self, mt: int) -> int:
        """X (BUILD-34-31: a hard ceiling through max_tokens): with a wall budget, a call may produce only what fits in
        the time left at this run's measured decode rate, so it ends before budget.max_wall_s instead of running into
        the caller's hard deadline (TB 2.1: 5 Harbor kills mid-call, a 6000-token think took ~110 s against a 90 s
        margin). Past max_wall_s (the forced final answer) the margin up to the caller's deadline is the limit.
        thinking_token_budget follows: build_request keeps it <= max_tokens - 256."""
        h = self.hstate
        if not self.settings.fixes.time_capped_calls or not h.max_wall_s:
            return mt
        now = time.time() - h.t0
        end = h.max_wall_s if now < h.max_wall_s else max(h.max_wall_s, (h.deadline_s or h.max_wall_s) - 10.0)
        tokens, secs = self._decode
        rate = tokens / secs if secs >= 5.0 else DEFAULT_DECODE_TOK_S
        return max(1024, min(int(mt), int(max(0.0, end - now) * rate)))

    def _output_budget(self, want: int, extra: List[Dict[str, Any]], tools) -> int:
        """max_tokens that fits the server window: window - prompt - margin (Pi: compact at window - reserveTokens;
        Claude Code: output tokens come out of the context window). Below 1024 the request is sent anyway and the
        overflow recovery in _llm_call takes over."""
        prompt = self.ctx.total_tokens() + sum(_msg_tokens(m) for m in extra)
        if tools and not self.ctx.anchored():
            prompt += estimate_tokens(json.dumps(tools, ensure_ascii=False))
        room = self.llm.context_window() - prompt - self.settings.budget.context_margin_tokens
        return max(1024, min(int(want), room))

    _SKIP_DIRS = {"node_modules", "__pycache__", ".git", ".venv", "venv", ".cache", "site-packages", "dist", "build"}

    def _changed_files(self) -> set:
        """Files in the workspace modified since this run started (catches script-written outputs). 2026-11-07 (audit
        F25): one pruned os.walk per run end instead of two unpruned rglob passes (a user's folder can hold gigabytes);
        hidden and dependency folders are not entered, at most 2,000 directories are visited, the result is cached."""
        cached = getattr(self, "_changed_cache", None)
        if cached is not None and cached[0] == self._run_t0:
            return cached[1]
        out: set = set()
        try:
            root = Path(self.workdir)
            visited = 0
            for dp, dns, fns in os.walk(root):
                visited += 1
                if visited > 2000:
                    break
                dns[:] = [d for d in dns if not d.startswith(".") and d not in self._SKIP_DIRS]
                for fn in fns:
                    if fn.startswith("."):
                        continue
                    p = Path(dp) / fn
                    try:
                        if p.stat().st_mtime >= self._run_t0 - 1:
                            out.add("/work/" + p.relative_to(root).as_posix())
                    except OSError:
                        continue
                    if len(out) > 50:
                        break
                if len(out) > 50:
                    break
        except Exception:
            pass
        self._changed_cache = (self._run_t0, out)
        return out

    def _count_denial(self, denied: bool, why: str) -> Optional[str]:
        """Claude Code auto mode pauses after 3 denials in a row or 20 in a session and hands back to the user
        (anthropic.com/engineering/claude-code-auto-mode). An approval resets the row."""
        if not denied:
            self._denials_row = 0
            return None
        self._denials_row += 1
        self._denials_total += 1
        self._denied_what.append(why)
        if self._denials_row == DENIALS_ROW or self._denials_total == DENIALS_TOTAL:
            n = self._denials_row if self._denials_row == DENIALS_ROW else self._denials_total
            iv = Intervention("denials", prompts.DENIALS_NOTE.format(n=n, why="; ".join(self._denied_what[-3:])), "continue",
                              meta={"row": self._denials_row, "total": self._denials_total})
            self.hstate.interventions.append(iv)
            self._log_hook(iv)
            return iv.note
        return None

    def _compacted_note(self) -> str:
        """After a summary the harness re-attaches what must survive it, from its own state (Claude Code re-injects
        the plan and the loaded skills after compaction, capped per skill)."""
        todos = self.tctx.extra.get("todos") or []
        todo = ("\nYour task list:\n" + render_todos(todos)) if todos else ""
        bodies, total = [], 0
        for n in sorted(self.tctx.extra.get("skills_loaded", set())):
            sk = self.skills.get(n)
            if sk is None:
                continue
            b = sk.body().strip()[:SKILL_REINJECT_CHARS]
            if total + len(b) > SKILL_REINJECT_TOTAL:
                break
            total += len(b)
            bodies.append(f'<skill_content name="{n}">\n{b}\n</skill_content>')
        skills = ("\nSkills you loaded earlier (instructions re-attached; scripts are still in /work/.skills/):\n"
                  + "\n".join(bodies)) if bodies else ""
        files = jobs = ""
        if self.settings.budget.auto_compact:     # Claude Code also re-reads recent files and lists running jobs
            files, jobs = self._recent_files_block(), self._running_jobs_block()
        return prompts.COMPACTED_NOTE.format(todo=todo, skills=skills, files=files, jobs=jobs)

    def _recent_files_block(self) -> str:
        """Up to recent_files_after_compaction most recently read or written workspace files: the content when under
        recent_file_max_tokens, else the path (Claude Code: up to 5 files, over 5,000 tokens as a path reference)."""
        b = self.settings.budget
        n = int(getattr(b, "recent_files_after_compaction", 5) or 0)
        cap = int(getattr(b, "recent_file_max_tokens", 5000) or 0)
        out: List[str] = []
        for f in reversed(self._recent_files):
            if len(out) >= n:
                break
            try:
                p = self.sandbox.host_path(f)
            except Exception:
                continue
            if not p.is_file():
                continue
            try:
                text = p.read_bytes().decode("utf-8")
            except (OSError, UnicodeDecodeError):
                out.append(f"- {f} (binary or not UTF-8 text; open it again if you need it)")
                continue
            t = estimate_tokens(text)
            if t <= cap:
                out.append(f'<file path="{f}">\n{text}\n</file>')
            else:
                out.append(f"- {f} (~{t} tokens, too long to re-attach; read it again if you need it)")
        return prompts.COMPACTED_FILES.format(body="\n".join(out)) if out else ""

    def _running_jobs_block(self) -> str:
        bg = self.tctx.extra.get("bg")
        jobs = getattr(bg, "jobs", None) or {}
        rows = []
        for jid, j in jobs.items():
            try:
                running = j.proc.poll() is None
            except Exception:
                running = False
            if running:
                rows.append(f"- {jid}: {str(getattr(j, 'cmd', ''))[:200]} (running {time.time() - getattr(j, 'started', time.time()):.0f}s)")
        return prompts.COMPACTED_JOBS.format(body="\n".join(rows)) if rows else ""

    def _log_hook(self, iv: Intervention) -> None:
        self.traj.record("hook", name=iv.name, control=iv.control, note=iv.note if self.settings.fixes.full_trace else iv.note[:300], **{k: v for k, v in iv.meta.items()})
        bus.emit(self.session_id, "hook", name=iv.name, control=iv.control, note=iv.note)

    def close(self) -> None:
        bus.emit(self.session_id, "session_end")


# ARCNAVE-DESKTOP: commands that only read (the bash forms of Claude Code's Read / LS / Glob / Grep tools, which need no
# approval). Anything with a redirect into a file, command substitution or an unknown program is asked.
# 2026-11-06 (Claude Code permissions docs, "Read-only commands", "Compound commands", UNC paths; audit 02/03 N-05..N-08):
# the command is split with a quote-aware tokenizer (a quoted "a|b" is one argument, not a pipe); a command the
# tokenizer cannot parse, or longer than 10,000 characters, is asked; write-capable forms (sort -o, uniq IN OUT,
# tree -o, date -s, find -exec/-delete/-fprint), input redirects (<), network (UNC) paths and a cd outside the user's
# folder or scratch folder are asked.
_RO_WORDS = {"ls", "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "find", "wc", "pwd", "echo", "file", "stat",
             "du", "df", "which", "sort", "uniq", "tree", "date", "cd", "basename", "dirname", "realpath", "cut", "less"}
_RO_OPS = {";", "&&", "||", "|", "&", "\n"}
_RO_MAX_CHARS = 10_000


def _segments(cmd: str) -> Optional[List[List[str]]]:
    """Subcommands as word lists, quotes respected; None when the command cannot be parsed."""
    import shlex
    try:
        # A newline ends a command like ";". Left out of shlex's whitespace it was glued into the neighbouring word
        # ("ls a\npython evil.py" parsed as one `ls` with three arguments and ran unasked), so it becomes the operator
        # before tokenising; inside quotes that only changes an argument's text. shlex's "#" comments are off: bash
        # starts a comment only at the start of a word, shlex cut "echo a#b; rm x" at the "#".
        lx = shlex.shlex(cmd.replace("\r", "").replace("\n", " ; "), posix=True, punctuation_chars=";&|<>")
        lx.commenters = ""
        lx.whitespace = " \t"
        lx.whitespace_split = True
        toks = list(lx)
    except ValueError:
        return None
    segs: List[List[str]] = [[]]
    for t in toks:
        if t in _RO_OPS or t.strip() == "":
            segs.append([])
        else:
            segs[-1].append(t)
    return [s for s in segs if s]


# Long options that make a "read-only" program run another program, write a file, or read a file named in the option
# (sort --compress-program=sh FILE runs sh; rg --pre CMD; sort --output; less --log-file; date --file; wc
# --files0-from). GNU tools accept any unambiguous prefix (--compress-prog, --ou), so a flag is refused when it is one
# of these names or a prefix of one.
_RO_BAD_LONG = ("compress-program", "pre", "pre-glob", "files-from", "files0-from", "log-file", "compile", "output",
                "outfile", "file", "set", "hostname-bin")
# Short option letters with the same effect, per program (tested inside a cluster: -Cm, -ofile)
_RO_BAD_SHORT = {"sort": "o", "tree": "o", "file": "Cf", "less": "oO", "date": "sf", "grep": "f", "egrep": "f",
                 "fgrep": "f", "rg": "f", "wc": "", "uniq": "", "find": ""}
_FIND_ACTIONS = ("-exec", "-execdir", "-delete", "-ok", "-okdir", "-fprint", "-fprint0", "-fprintf", "-fls")


def _write_form(words: List[str]) -> bool:
    """True when the flags take a read-only program out of "only reads files in the folder": it would run another
    program, write a file, or read a file the path check cannot see."""
    w0, rest = words[0], words[1:]
    ops = [w for w in rest if not w.startswith("-")]
    for f in rest:
        if f.startswith("--") and len(f) > 2:
            name = f[2:].split("=", 1)[0].lower()
            if name and any(bad.startswith(name) for bad in _RO_BAD_LONG):
                return True
        elif f.startswith("-") and len(f) > 1 and w0 != "find":
            if any(c in f[1:] for c in _RO_BAD_SHORT.get(w0, "")):
                return True
    if w0 == "find":
        return any(w in _FIND_ACTIONS for w in rest)
    if w0 == "uniq":
        return len(ops) >= 2                       # uniq IN OUT writes OUT
    return False


def _outside_roots(words: List[str], roots: Optional[List[str]]) -> bool:
    """True when a path argument points outside the user's folder, the scratch folder or the skill copies. 2026-11-07
    (audit F01): `cat /c/Users/<me>/.ssh/id_rsa`, `find / -name '*.pem'` and `grep -r password /c/Users/<me>/AppData`
    ran with no prompt. Claude Code's Read / Glob / Grep auto-approve inside the working directory and prompt for a
    path outside it (permissions docs, "Working directory restrictions"); the bash forms follow the same rule here.
    Relative paths that climb out with `..` count as outside too. Flags and option values are not paths."""
    for w in words[1:]:
        if w in ("/dev/null", "/dev/stdin", "/dev/stdout", "-"):
            continue
        if w.startswith("-"):
            # a path can ride inside an option: --opt=/abs/path, or glued to a short flag (-f/abs/path)
            w = w.split("=", 1)[1] if "=" in w else re.sub(r"^-[A-Za-z0-9]*?(?=[/~]|[A-Za-z]:[\\/]|\.\.)", "", w)
            if not w or w.startswith("-"):
                continue
        t = w.replace("\\", "/")
        if t.startswith("~"):
            return True
        if t.startswith("/") or re.match(r"^[A-Za-z]:", t):
            if not _cd_inside(t, roots):
                return True
        elif not _cd_inside(t, roots):             # a relative path: only `..` past the folder fails
            return True
    return False


def _expands(raw: str) -> bool:
    """True when the shell would rewrite a word before the program sees it: a `$` outside single quotes ($HOME,
    ${VAR}, $'\\x2f') or a brace outside all quotes ({/etc/passwd,}). The path check reads words as typed, so
    `cat $HOME/.ssh/id_rsa` and `cat {/c/Users/me/.ssh/id_rsa,}` looked like relative paths inside the folder."""
    q, i = "", 0
    while i < len(raw):
        c = raw[i]
        if q == "'":
            if c == "'":
                q = ""
        elif c == "\\":
            i += 1
        elif q == '"':
            if c == '"':
                q = ""
            elif c == "$":
                return True
        elif c in "'\"":
            q = c
        elif c in "${}":
            return True
        i += 1
    return False


def read_only_command(cmd: str, roots: Optional[List[str]] = None) -> bool:
    raw = cmd or ""
    if not raw.strip() or len(raw) > _RO_MAX_CHARS or "`" in raw or "$(" in raw or _expands(raw):
        return False
    segs = _segments(raw)
    if segs is None:
        return False
    for words in segs:
        # an operator the splitter does not know ("|&", "&|", ";;") stays in the words as a token of ;&| characters
        if any(w and not w.strip(";&|") for w in words):
            return False
        # redirects (shlex tokens): "> /dev/null", "2> /dev/null", "&> /dev/null" and "2>&1" are read-only; any "<"
        # and any other ">" target are asked
        clean: List[str] = []
        i = 0
        while i < len(words):
            w, nxt = words[i], (words[i + 1] if i + 1 < len(words) else "")
            if w.startswith("<"):
                return False
            if w in (">", ">>", ">|", "&>", "&>>"):
                if nxt != "/dev/null":
                    return False
            elif w == ">&":
                if nxt not in ("1", "2"):
                    return False
            elif ">" in w:
                return False                       # any other redirect form
            else:
                clean.append(w)
                i += 1
                continue
            if clean and clean[-1].isdigit():      # the fd number before the redirect ("2" in 2>/dev/null)
                clean.pop()
            i += 2
        if not clean:
            continue
        if clean[0] not in _RO_WORDS:
            return False
        if any(w.startswith("//") or w.startswith("\\\\") for w in clean[1:]):
            return False                           # network (UNC) path: can send Windows credentials
        if _write_form(clean):
            return False
        if clean[0] == "cd" and (len(clean) < 2 or not _cd_inside(clean[1], roots)):
            return False                           # a bare `cd` goes to the home folder
        if clean[0] != "cd" and roots and _outside_roots(clean, roots):
            return False                           # reads outside the folder are asked (F01)
    return True


def _cd_inside(target: str, roots: Optional[List[str]]) -> bool:
    """cd is read-only only into the user's folder or the scratch folder (Claude Code: a cd inside the working
    directory is read-only)."""
    t = target.replace("\\", "/")
    if t in ("-", "~") or t.startswith("~"):
        return False
    if not t.startswith("/") and not re.match(r"^[A-Za-z]:", t):
        parts = [p for p in t.split("/") if p not in ("", ".")]
        depth = 0
        for p in parts:
            depth += -1 if p == ".." else 1
            if depth < 0:
                return False
        return True
    low = t.lower().rstrip("/")
    if re.match(r"^[a-z]:", low):                    # D:/x -> /d/x, the Git Bash form the roots use
        low = "/" + low[0] + low[2:]
    for r in roots or []:
        rr = str(r).replace("\\", "/").lower().rstrip("/")
        if re.match(r"^[a-z]:", rr):
            rr = "/" + rr[0] + rr[2:]
        if rr and (low == rr or low.startswith(rr + "/")):
            return ".." not in low.split("/")
    return False


_SUBCOMMAND_PROGRAMS = {"git", "npm", "pnpm", "yarn", "npx", "pip", "pip3", "uv", "conda", "cargo", "go", "docker",
                        "kubectl", "dotnet", "gcloud", "apt", "apt-get", "brew", "winget", "choco", "make", "poetry"}


# programs whose argument is itself a command: a key for them would mean "run anything"
_NO_KEY_PROGRAMS = {"bash", "sh", "zsh", "dash", "cmd", "cmd.exe", "powershell", "powershell.exe", "pwsh", "env",
                    "xargs", "eval", "exec", "sudo", "nohup", "time", "timeout", "start", "wsl"}


def _strip_heredocs(raw: str) -> Optional[str]:
    """The command with each here-document taken out (`python3 << 'EOF' ... EOF` -> `python3`), for command_keys only.
    A heredoc body is the program's stdin, not shell words: parsed as shell, a Python body's `{...}` and `<` cost the
    "always" button on every card (t_b81d2fd2d6, 2026-11-10: 32 of 61 cards). Claude Code parses heredoc delimiters and
    its rules still match heredoc forms (changelog, LOG-01-D003). The scan respects quotes, so `1<<2` inside a quoted
    script is not a heredoc. With an unquoted delimiter the shell still expands the body, so a `$(` or backtick there
    keeps the command keyless (None); so does a body with no closing delimiter."""
    if "<<" not in raw:
        return raw
    out: List[str] = []
    q, i, n = "", 0, len(raw)
    pending: List[Tuple[str, bool, bool]] = []          # (delimiter, quoted, strip leading tabs)
    while i < n:
        c = raw[i]
        if q == "'":
            q = "" if c == "'" else q
        elif q == '"':
            if c == "\\":
                out.append(c); i += 1
                c = raw[i] if i < n else ""
            elif c == '"':
                q = ""
        elif c == "\\":
            out.append(c); i += 1
            c = raw[i] if i < n else ""
        elif c in "'\"":
            q = c
        elif raw.startswith("<<", i) and not raw.startswith("<<<", i):
            m = re.match(r"<<(-?)[ \t]*(?:'([^'\n]+)'|\"([^\"\n]+)\"|(\\?)([A-Za-z0-9_.-]+))", raw[i:])
            if not m:
                return None
            # quoted ('EOF', "EOF" or \EOF): the body is literal; bare EOF: the shell expands it
            pending.append((m.group(2) or m.group(3) or m.group(5), m.group(5) is None or bool(m.group(4)),
                            m.group(1) == "-"))
            i += m.end()
            continue
        elif c == "\n" and pending:
            out.append(c)
            i += 1
            for delim, quoted, tabs in pending:
                while True:
                    if i >= n:
                        return None                     # no closing delimiter
                    j = raw.find("\n", i)
                    line = raw[i:] if j < 0 else raw[i:j]
                    i = n if j < 0 else j + 1
                    if (line.lstrip("\t") if tabs else line).rstrip("\r") == delim:
                        break
                    if not quoted and ("$(" in line or "`" in line):
                        return None
            pending = []
            continue
        out.append(c)
        i += 1
    return None if pending else "".join(out)


def command_keys(cmd: str) -> List[str]:
    """Approval keys for "always": one per subcommand, its program plus a subcommand word when there is one
    ("npm run", "git commit", "python"), like Claude Code's Bash(npm run test:*) rules. No keys (so the command is
    asked every time and no "always" is offered) when a key would cover more than the card shows: command
    substitution, a subshell or group, a redirect into a file, an operator the splitter does not know, a program
    that runs its argument as a command, or a subcommand program whose subcommand is hidden behind options
    (`git -C /x commit` would give "git", which then covers `git push`)."""
    raw = _strip_heredocs(cmd or "")
    if raw is None or "`" in raw or "$(" in raw or _expands(raw):
        return []
    segs = _segments(raw)
    if not segs:
        return []
    keys: List[str] = []
    for words in segs:
        if any(w and not w.strip(";&|") for w in words) or any(w.startswith(("(", ")")) for w in words):
            return []
        for i, w in enumerate(words):                               # redirects: only the /dev/null and fd forms
            # 2026-11-10: a redirect is an operator token (shlex splits unquoted < and > into their own tokens); a
            # quoted argument that contains them is text (python3 -c "print('-> out')" lost its key, t_b81d2fd2d6)
            if not (w and not w.strip("<>&") and ("<" in w or ">" in w)):
                continue
            if "<" in w or not (w == ">&" or (i + 1 < len(words) and words[i + 1] == "/dev/null")):
                return []
        words = [w for w in words if not re.match(r"^\w+=", w)]      # leading VAR=value assignments
        if not words:
            continue
        k = words[0]
        if k.rsplit("/", 1)[-1].lower() in _NO_KEY_PROGRAMS:
            return []
        if k in _SUBCOMMAND_PROGRAMS:
            if len(words) > 1 and re.match(r"^[a-z][a-z0-9_-]*$", words[1]):
                k += " " + words[1]
            else:
                return []
        key = "bash:" + k
        if key not in keys:
            keys.append(key)
    return keys
_WORK_IN_BASH = re.compile(r"(?<![\w.~$-])/work(?=/|\s|$|[\"';)|&])")
# 2026-11-07 (audit item 3): on the desktop (native Git Bash) Web off cannot be enforced by the OS, so the network
# commands are refused while Web is off, as a Claude Code deny rule (`Bash(curl *)`) does (permissions docs, CC2-18-32,
# CC2-19-53: deny curl/wget and keep page reads to the web tool). Like a deny rule it matches the command text, not
# the program (CC2-19-47), so it is not a boundary: the note to the model says Web is off and asks it not to work
# around it. Matched anywhere in the command, so `/usr/bin/curl` and `sh -c 'curl ...'` are caught too.
_NET_COMMAND = re.compile(
    r"(?<![\w.-])(curl|wget|ssh|scp|sftp|rsync|ftp|telnet|nc|ncat|socat|invoke-webrequest|invoke-restmethod|iwr|irm|"
    r"start-bitstransfer|bitsadmin|certutil\s+-urlcache|winget|choco|scoop|"
    r"(pip3?|python3?\s+-m\s+pip|py\s+-m\s+pip|uv\s+pip|conda|mamba)\s+(install|download)|uv\s+(add|sync)|uvx|pipx|"
    r"(npm|pnpm)\s+(install|i|ci|add|update)|npx|yarn(\s+(add|install))?|"
    r"git\s+(clone|fetch|pull|push|ls-remote|submodule\s+update)|apt(-get)?\s+install)(?![\w-])", re.I)
