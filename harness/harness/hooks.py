"""Trajectory-health hooks (Perplexity: "hooks that monitor the health of the
trajectory and request self-verification when something goes wrong").

All hooks are deterministic code. They observe the step and return an
optional Intervention the orchestrator injects as a system note, and/or a
control signal (continue | finalize | stop).

Hooks implemented
  StuckDetector    : OpenHands stuck detector scenarios 1-2 (stuck_detector.py, types.py defaults): the last 4 tool
                     calls identical with identical results, or the same call failing with a tool error 4 times
                     (streak > 3). Gemini CLI handling (client.ts _recoverFromLoop): first detection -> feedback note,
                     tools kept; a later detection -> finalize. Calls are compared on the full arguments
                     (Gemini getToolCallKey: name + JSON.stringify(args)), results on the full text minus timings.
  VerificationCap  : after a user dispute only: bash re-checks capped at max_verifications -> verdict
  SolveCap         : neet-solver loaded in the main chat: bash runs capped at max_solve_runs -> best answer + doubt
  ErrorHook        : identical error twice -> targeted hint
  BudgetHook       : steps / wall time / tokens; near limit -> finalize, over -> stop
  PushbackHook     : user disputes -> inject "verify the user's claim once" rule, bump effort to medium
  ReasoningStallHook: thinking stream repeats itself (5-gram overlap) -> flag for early cut
  CommandHooks     : Claude Code hook protocol (settings().hooks): PreToolUse / PostToolUse / Stop commands on the host
                     with a JSON event on stdin; exit 2 or {"decision": "block"} blocks; additionalContext -> a note
                     permissionDecision "ask" -> the approval flow; onFailure "block" -> a failing hook blocks; hook text over
                     10K characters -> a file + 2,000-character preview
"""
from __future__ import annotations

import asyncio
import hashlib
import json
import os
import re
import shlex
import subprocess
import time
from collections import deque
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Deque, Dict, List, Optional, Tuple

from .config import settings
from . import prompts
from .fixes import TimeNotes
from .repetition import RepetitionDetector


@dataclass
class Intervention:
    name: str
    note: str
    control: str = "continue"          # continue | finalize | stop
    effort_override: Optional[str] = None
    meta: Dict[str, Any] = field(default_factory=dict)


def action_key(tool: str, args: Dict[str, Any]) -> str:
    """Tool name + the full arguments, nothing cut or normalised (Gemini CLI getToolCallKey)."""
    return hashlib.sha256((tool + ":" + json.dumps(args or {}, ensure_ascii=False)).encode()).hexdigest()


def result_key(result: str) -> str:
    """The full result; only the run time is dropped (OpenHands compares observation content, not metrics)."""
    r = re.sub(r"\[exit (\d+) in [\d.]+s\]", r"[exit \1]", result or "")
    return hashlib.sha256(r.encode()).hexdigest()


# A dispute of the previous answer ("are you sure", "the answer key says"). Words that also open ordinary work requests
# ("incorrect", "should be 5", "i think it's", an unanchored "illa" inside "vanilla") armed the 2-bash-call re-check cap
# on follow-ups such as "the output is incorrect for negative numbers, fix the function and run the tests".
_PUSHBACK = re.compile(r"(\bare you sure\b|\bthat'?s wrong\b|\byou'?re wrong\b|\bwrong answer\b|\bthappu\b|\bthapu\b"
                       r"|\banswer is \d|\banswer key says\b|\bactually the answer\b"
                       r"|\bconfirm (that )?(the )?answer\b|சரியில்லை|தவறு)", re.I)
# ... and a message that asks for work is a task, not a dispute to settle with one check
_WORK_REQUEST = re.compile(r"\b(fix|update|rewrite|change|modify|edit|add|remove|delete|create|make|write|implement|"
                           r"refactor|run|rerun|re-run|build|install|generate|convert|redo)\b", re.I)
_ERROR_HINTS = [
    (re.compile(r"No such file or directory|not found", re.I), "the path is wrong; run glob to list files, then use the exact path"),
    (re.compile(r"ModuleNotFoundError|No module named", re.I), "that package is not installed in the sandbox; use the standard library or an installed package (check with python3 -c 'import X')"),
    (re.compile(r"Permission denied", re.I), "write only under /work; system directories are read-only"),
    (re.compile(r"SyntaxError|IndentationError", re.I), "write the script to a file with the write tool, then run it; avoid long inline -c strings"),
    (re.compile(r"TIMEOUT|timed out", re.I), "the command is too slow; reduce input size, add a limit, or process in chunks"),
    (re.compile(r"JSONDecodeError|Expecting", re.I), "the input is not valid JSON; inspect the first 20 lines with read before parsing"),
    (re.compile(r"old text not found", re.I), "read the file first and copy the snippet exactly, including whitespace"),
]
# Claude Code Bash: exit 1 counts as success for these (tools-reference): grep with no match, diff with a difference ...
BENIGN_EXIT1 = {"grep", "rg", "egrep", "fgrep", "find", "diff", "test", "["}   # egrep/fgrep 2026-11-06 (CC1-15-44)
BENIGN_EXIT1_GIT = {"diff", "grep"}


def benign_exit1(cmd: str) -> bool:
    """True when the command whose status bash returns (the last pipeline element of the last command) is one whose
    exit 1 means "no match / differs / false", not a failure."""
    last = re.split(r"\|\||&&|;|\n", cmd or "")
    seg = next((x for x in reversed(last) if x.strip()), "")
    seg = seg.split("|")[-1].strip()
    try:
        words = shlex.split(seg)
    except ValueError:
        words = seg.split()
    while words and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", words[0]):      # FOO=1 grep ...
        words = words[1:]
    if not words:
        return False
    w0 = words[0].rsplit("/", 1)[-1]
    if w0 == "git":
        rest = [w for w in words[1:] if not w.startswith("-")]
        return bool(rest) and rest[0] in BENIGN_EXIT1_GIT
    return w0 in BENIGN_EXIT1


class HookState:
    def __init__(self, effort_name: str, deadline_s: Optional[float] = None):
        b = settings().budget
        # wall budget: the caller's deadline (Harbor agent.timeout_sec, the eval runner's task timeout) minus a margin
        # for the final answer, as Terminus 2 runs under Harbor's timeout; budget.max_wall_s only when none is given
        # 0 = no cap (Claude: no session timeout and no default turn cap, Agent SDK hosting / agent loop)
        if deadline_s:
            self.max_wall_s = max(30.0, deadline_s - max(b.deadline_margin_min_s, deadline_s * b.deadline_margin_frac))
        else:
            self.max_wall_s = float(max(0, b.max_wall_s or 0))
        self.deadline_s = float(deadline_s or 0)     # the caller's hard deadline (fix X caps the final call by it)
        prof = settings().efforts.get(effort_name)
        # the effort's own cap, under the global budget.max_steps ceiling (benchmarks and tests lower the ceiling);
        # a 0 on either side is no cap from that side, 0 on both is no step cap
        caps = [int(c) for c in (b.max_steps, prof.max_steps if prof else 0) if c and int(c) > 0]
        self.max_steps = min(caps) if caps else 0
        # (action key, result key, tool error?) of the latest tool calls, newest last (OpenHands scans 20 events)
        self.calls: Deque[Tuple[str, str, bool]] = deque(maxlen=b.stuck_window)
        self.stuck_count: int = 0                    # detections so far (Gemini LoopDetectionService count)
        self.verifications: int = 0                  # bash re-checks after a user dispute
        self.solve_active: bool = False              # neet-solver loaded in this message, main chat only
        self.solve_runs: int = 0                     # bash runs since then
        self.root: bool = True                       # False in a subagent (a whole-paper section solves many questions)
        self.last_error: Optional[str] = None
        self.same_error: int = 0
        self.steps: int = 0
        self.tokens: int = 0
        self.t0 = time.time()
        self.effort_name = effort_name
        self.interventions: List[Intervention] = []
        self.pushback_active = False
        self.last_reasoning_windows: Deque[set] = deque(maxlen=4)
        self.budget_warned = False
        self.next_reminder = b.budget_reminder_interval
        # fixes-v1 A: tokens give notes only, time notes at 50/75/90 % of max_wall_s
        self.soft = False
        self.time = TimeNotes()
        # fixes-v1 H: repetition detector of the current model call (reset per call)
        self.rep: Optional[RepetitionDetector] = None


class Hooks:
    def __init__(self, state: HookState):
        self.s = state
        self.b = settings().budget

    # -------- before an LLM call: budgets --------
    def before_step(self) -> Optional[Intervention]:
        """Steps / wall time / weighted tokens. Over the limit -> stop (tools removed). At 85% one warning that keeps
        the tools so the deliverable can still be written; before that a reminder every reminder_interval of the budget
        (Codex rollout_budget reminders)."""
        s, b = self.s, self.b
        s.steps += 1
        wall = time.time() - s.t0
        # a disabled cap (0) contributes nothing, so it never stops the run or shows in a note
        f_steps = s.steps / s.max_steps if s.max_steps else 0.0
        f_wall = wall / max(1.0, s.max_wall_s) if s.max_wall_s else 0.0
        f_tok = s.tokens / b.max_total_tokens if b.max_total_tokens else 0.0
        used = max(f_steps, f_wall, f_tok)
        meta = {"steps": s.steps, "wall": round(wall, 1), "tokens": s.tokens, "used": round(used, 3)}
        if s.soft:
            # A: the per-10% reminders follow steps and wall time only (see below). The hard stop and the 85 % warning
            # take tokens too (audit 2026-11-07 F10): with max_steps 0 and max_wall_s 0 on the desktop nothing ever
            # stopped a run although config.desktop.yaml says "the 600K token budget stays" (owner 2026-11-02, 10-28).
            # Source: Claude Agent SDK max_budget_usd ends the turn when the budget is exceeded; Codex rollout_budget
            # keeps the reminders. The stop is the same write/edit-only step, then the final answer.
            hard = max(f_steps, f_wall, f_tok)
            if hard > 1.0:
                iv = Intervention("budget_stop", prompts.BUDGET_STOP_NOTE, "stop", meta=meta)
                s.interventions.append(iv)
                return iv
            if not b.budget_notes:
                return None
            if hard >= 0.85 and not s.budget_warned:
                s.budget_warned = True
                iv = Intervention("budget_warn", prompts.BUDGET_WARN_NOTE.format(pct=int(hard * 100)), "continue", meta=meta)
                s.interventions.append(iv)
                return iv
            # the reminder names steps / time only: with tokens in it, "Budget used: 50%" came at 25-45 % of the wall
            # time and the model stopped with most of its time left (JB training_dev t3 r1: no output at 720 of 2400 s,
            # "I've hit the task's usage budget"); tokens show up at the 85 % warning and the stop
            step = b.budget_reminder_interval
            soft_used = max(f_steps, f_wall)
            if step > 0 and soft_used < 0.85 and soft_used >= s.next_reminder:
                s.next_reminder = (int(soft_used / step) + 1) * step
                return Intervention("budget_note", prompts.BUDGET_NOTE.format(pct=int(soft_used * 100), basis="steps / time"),
                                    "continue", meta=meta)
            return None
        if used > 1.0:
            iv = Intervention("budget_stop", prompts.BUDGET_STOP_NOTE, "stop", meta=meta)
            s.interventions.append(iv)
            return iv
        if not b.budget_notes:
            return None
        if used >= 0.85 and not s.budget_warned:
            s.budget_warned = True
            iv = Intervention("budget_warn", prompts.BUDGET_WARN_NOTE.format(pct=int(used * 100)), "continue", meta=meta)
            s.interventions.append(iv)
            return iv
        step = b.budget_reminder_interval
        if step > 0 and used < 0.85 and used >= s.next_reminder:
            s.next_reminder = (int(used / step) + 1) * step
            return Intervention("budget_note", prompts.BUDGET_NOTE.format(pct=int(used * 100), basis="steps / time / tokens"),
                                "continue", meta=meta)
        return None

    def soft_notes(self) -> List[Intervention]:
        """fixes-v1 A: time notes (50/75 non-blocking, 90 % blocking). No control."""
        s, b = self.s, self.b
        out: List[Intervention] = []
        if not b.budget_notes:
            return out
        wall = time.time() - s.t0
        due = s.time.due(wall, s.max_wall_s) if s.max_wall_s else None
        if due:
            frac, note = due
            iv = Intervention("time_90" if frac >= 0.9 else "time_note", note, "continue", meta={"frac": frac, "wall": round(wall, 1)})
            s.interventions.append(iv)
            out.append(iv)
        # F10 (2026-11-07): the one-time "reminder only, no tool is removed" token note is gone; at 100 % before_step
        # stops the run, and the two notes contradicted each other in the same step
        return out

    # -------- user message: pushback detection --------
    def on_user_message(self, text: str, had_prior_answer: bool) -> Optional[Intervention]:
        # the dispute rule covers the message that disputes, not the rest of the chat: before this reset one "but the
        # answer is 3" counted every later bash call as a re-check and forced "Finalize now" in unrelated turns
        # (t_1997dc474b, 2026-10-30: at 876 s and 2,620 s, ending a 1-180 solve early)
        self.s.pushback_active = False
        self.s.verifications = 0
        self.s.solve_active, self.s.solve_runs = False, 0
        if had_prior_answer and _PUSHBACK.search(text or "") and not _WORK_REQUEST.search(text or ""):
            self.s.pushback_active = True
            iv = Intervention("pushback", prompts.PUSHBACK_NOTE, "continue", effort_override="medium")
            self.s.interventions.append(iv)
            return iv
        return None

    # -------- before executing a tool call: re-check cap after a user dispute --------
    def before_tool(self, tool: str) -> Optional[Intervention]:
        """Pushback only ("verify the user's claim once"): every bash call counts; past max_verifications -> finalize
        with a verdict. Outside a dispute nothing is counted."""
        s, b = self.s, self.b
        if tool == "bash" and s.solve_active and not s.pushback_active and b.max_solve_runs:
            s.solve_runs += 1
            if s.solve_runs > b.max_solve_runs:
                iv = Intervention("solve_cap", prompts.SOLVE_CAP_NOTE.format(n=s.solve_runs - 1), "finalize",
                                  meta={"solve_runs": s.solve_runs})
                s.interventions.append(iv)
                return iv
            return None
        if not (s.pushback_active and tool == "bash"):
            return None
        s.verifications += 1
        if s.verifications > b.max_verifications:
            iv = Intervention("verify_cap", prompts.VERIFY_CAP_NOTE.format(n=s.verifications - 1), "finalize",
                              meta={"verifications": s.verifications})
            s.interventions.append(iv)
            return iv
        return None

    # -------- stuck detection (OpenHands scenarios 1-2) --------
    def _stuck(self) -> Optional[str]:
        calls, b = list(self.s.calls), self.b
        n = b.stuck_action_observation
        # scenario 1: the last n calls are the same action with the same result
        if len(calls) >= n and all(c[:2] == calls[-1][:2] for c in calls[-n:]):
            return f"same call and same result {n} times in a row"
        # scenario 2: the same action ending in a tool error, one repeat past the threshold
        streak = 0
        for c in reversed(calls):
            if c[0] != calls[-1][0] or not c[2]:
                break
            streak += 1
        if streak > b.stuck_action_error:
            return f"same call failed with a tool error {streak} times in a row"
        return None

    # -------- after a tool result --------
    def after_tool(self, tool: str, args: Dict[str, Any], result: str) -> Optional[Intervention]:
        s, b = self.s, self.b
        if (tool == "load_skill" and s.root and str((args or {}).get("name") or "").strip() == "neet-solver"
                and not (result or "").startswith("[error]")):
            s.solve_active = True                    # SolveCap: counts from here, this message only
        s.calls.append((action_key(tool, args), result_key(result), (result or "").startswith("[error]")))
        detail = self._stuck()
        if detail:
            s.stuck_count += 1
            meta = {"tool": tool, "detail": detail, "count": s.stuck_count}
            if s.stuck_count == 1:
                iv = Intervention("loop_warn", prompts.LOOP_NOTE.format(tool=tool, detail=detail), "continue", meta=meta)
            else:
                iv = Intervention("loop_stop", prompts.LOOP_STOP_NOTE.format(tool=tool, detail=detail), "finalize", meta=meta)
            s.interventions.append(iv)
            return iv
        # error hook
        err = None
        head = (result or "")[:4000]
        # an exit code or a traceback is an error sign only in a command's output; in a file that read or grep shows it
        # is content (two reads of a Python file with a `raise ValueError` line gave "the same error occurred 2 times")
        ran = tool == "bash"
        if ("[error]" in head[:60] or (ran and (re.search(r"\[exit [1-9]\d*", head) or "Traceback" in head))) \
                and not self.benign(tool, args, result):
            m = re.search(r"(\w+Error[^\n]*|No such file[^\n]*|Permission denied[^\n]*|TIMEOUT[^\n]*|\[error\][^\n]*)", head)
            err = (m.group(1) if m else head.splitlines()[-1])[:200]
        if err:
            if s.last_error and err[:80] == s.last_error[:80]:
                s.same_error += 1
            else:
                s.same_error = 1
            s.last_error = err
            if s.same_error >= b.same_error_repeats:
                hint = next((h for rx, h in _ERROR_HINTS if rx.search(err)), "change approach; do not retry the identical command")
                iv = Intervention("error_hint", prompts.ERROR_NOTE.format(n=s.same_error, error=err[:120], hint=hint), "continue")
                s.interventions.append(iv)
                return iv
        else:
            s.same_error = 0
            s.last_error = None
        return None

    @staticmethod
    def benign(tool: str, args: Dict[str, Any], result: str) -> bool:
        """docs/18 "Bash: output": a bash result whose only failure sign is exit 1 from grep / rg / find / diff / test
        / [ / git diff / git grep is not an error. Behind fixes.bash_benign_exit1 (getattr: the field may be missing)."""
        if tool != "bash" or not getattr(settings().fixes, "bash_benign_exit1", False):
            return False
        r = result or ""
        if r.startswith("[error]") or "Traceback" in r:
            return False
        codes = re.findall(r"\[exit (\d+)( TIMEOUT)?", r)
        return bool(codes) and codes[-1] == ("1", "") and benign_exit1(str((args or {}).get("cmd", "")))

    # -------- streaming reasoning: stall detection --------
    def on_reasoning_chunk(self, window_text: str) -> bool:
        """Return True when the thinking stream is repeating itself (>=60% 5-gram overlap
        with the previous windows). The orchestrator can then cut thinking early."""
        # 2026-11-07 (audit F17): a window that is mostly table rows or code is not analysed, as Gemini CLI's
        # loopDetectionService skips code blocks and resets on table / list chunks (repetition.py does the same for
        # the 50-char detector); rows such as "| 0 | 0 | 0 |" repeat their 5-grams legitimately
        lines = [l for l in window_text.splitlines() if l.strip()]
        structured = sum(1 for l in lines if l.lstrip().startswith(("|", "```", "    ", "\t", "- ", "* ")) or "|" in l)
        if lines and structured / len(lines) >= 0.5:
            self.s.last_reasoning_windows.append(set())
            return False
        toks = window_text.split()
        total = max(0, len(toks) - 4)
        if total < 60:
            return False
        grams = set(" ".join(toks[i:i + 5]) for i in range(total))
        stalled = False
        # self-repetition inside the window (same sentences over and over)
        if len(grams) / total < 0.5:
            stalled = True
        # cross-window repetition (circling back to earlier thoughts)
        for prev in self.s.last_reasoning_windows:
            if prev and len(grams & prev) / max(1, len(grams)) >= 0.6:
                stalled = True
                break
        self.s.last_reasoning_windows.append(grams)
        return stalled

    def new_stream(self) -> None:
        """fixes-v1 H: a new model call starts a new reasoning stream."""
        self.s.rep = RepetitionDetector()

    def on_reasoning_delta(self, text: str) -> bool:
        """fixes-v1 H: second trigger of the reasoning_stall guard - the same 50-character chunk 10 times in the stream
        (Gemini CLI loopDetectionService). Same cut and same re-ask as the 5-gram trigger; this only detects."""
        if self.s.rep is None:
            self.s.rep = RepetitionDetector()
        return self.s.rep.feed(text)

    def add_tokens(self, n: int) -> None:
        self.s.tokens += int(n or 0)

    def add_usage(self, prompt: int, completion: int, cached: int = 0) -> int:
        """Budget accounting with prefill weights (Codex rollout_budget prefill/sampling weights): the prompt prefix
        that vLLM serves from its prefix cache counts at budget.cached_prompt_weight, new prompt and completion
        tokens at 1. Returns the weighted amount added. `cached` is the server's usage.prompt_tokens_details.cached_tokens
        when vLLM reported it, else the harness estimate of the unchanged prefix (the orchestrator decides)."""
        cached = max(0, min(int(cached or 0), int(prompt or 0)))
        n = int(completion or 0) + (int(prompt or 0) - cached) + cached * self.b.cached_prompt_weight
        self.s.tokens += int(n)
        return int(n)


# ---------------------------------------------------------------------------------------------- command hooks
HOOK_OUTPUT_MAX = 10_000        # Claude Code 2.1.89: hook output over 10,000 characters goes to a file ...
HOOK_PREVIEW = 2_000            # ... and the model gets the path plus a 2,000-character preview
# onFailure has no effect on these (CC2-08-129): exit 2 there sends the agent back to work and it cannot repair the hook
_FAIL_OPEN_EVENTS = ("Stop", "SubagentStop")


def stop_block_cap(default: int = 8) -> int:
    """Claude Code: CLAUDE_CODE_STOP_HOOK_BLOCK_CAP raises the number of Stop-hook blocks in a row (default 8)."""
    try:
        n = int(os.environ.get("CLAUDE_CODE_STOP_HOOK_BLOCK_CAP", ""))
    except ValueError:
        return default
    return n if n > 0 else default


@dataclass
class HookResult:
    blocked: bool = False
    reason: str = ""                                        # block reason / exit-2 stderr, for the model
    context: List[str] = field(default_factory=list)        # additionalContext texts
    runs: List[Dict[str, Any]] = field(default_factory=list)   # one record per command, for the trajectory
    ask: bool = False                                       # PreToolUse permissionDecision "ask" (and nothing denied)
    ask_reason: str = ""


class CommandHooks:
    """Claude Code hook protocol (code.claude.com/docs/en/hooks), the command type only. settings().hooks maps an
    event (PreToolUse, PostToolUse, Stop, SubagentStop) to [{"matcher": "<tool name regex>", "hooks": [{"type":
    "command", "command": "...", "timeout": 60, "onFailure": "continue"|"block"}]}]. Each matching command runs on the
    HOST (not in the sandbox) with the event as JSON on stdin. Exit 0: continue; stdout JSON may carry {"decision":
    "block", "reason": ...}, {"additionalContext": ...} or hookSpecificOutput {permissionDecision: "deny"|"ask",
    permissionDecisionReason, additionalContext}. Exit 2: block, stderr goes to the model. Any other exit code: logged,
    the run continues. onFailure "block" (2.1.295): a hook that cannot start, exits other than 0 / 2, times out or
    prints unparsable JSON blocks like exit 2 (not on Stop / SubagentStop). Precedence: deny > ask > allow."""

    def __init__(self, config: Optional[Dict[str, List[Dict[str, Any]]]], session_id: str, cwd: str,
                 transcript_path: str = ""):
        self.config = config or {}
        self.session_id = session_id
        self.cwd = cwd
        self.transcript_path = transcript_path
        self._spill_n = 0

    def active(self, event: str) -> bool:
        return bool(self.config.get(event))

    @staticmethod
    def _matches(matcher: Any, tool_name: Optional[str]) -> bool:
        m = str(matcher or "")
        if m in ("", "*") or tool_name is None:             # Stop has no matcher; "" / "*" match every tool
            return True
        try:
            return re.fullmatch(m, tool_name) is not None
        except re.error:
            return m == tool_name

    def commands(self, event: str, tool_name: Optional[str] = None) -> List[Dict[str, Any]]:
        out = []
        for entry in self.config.get(event) or []:
            if not isinstance(entry, dict) or not self._matches(entry.get("matcher"), tool_name):
                continue
            for h in entry.get("hooks") or []:
                if isinstance(h, dict) and h.get("type", "command") == "command" and h.get("command"):
                    out.append(h)
        return out

    @staticmethod
    def _exec(command: str, stdin: str, timeout: float) -> Tuple[int, str, str]:
        # Popen + kill_tree: subprocess.run's timeout kills only the shell, and on Windows it then waits on pipes the
        # hook's child still holds, so a hook that started another program could hold the loop past its timeout
        try:
            p = subprocess.Popen(command, shell=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace",
                                 start_new_session=(os.name != "nt"))
        except Exception as e:
            return -1, "", f"hook failed to start: {type(e).__name__}: {e}"
        try:
            out, err = p.communicate(stdin, timeout=timeout)
            return p.returncode, out or "", err or ""
        except subprocess.TimeoutExpired:
            try:
                if os.name == "nt":
                    from .sandbox import kill_tree
                    kill_tree(p)
                else:
                    os.killpg(p.pid, 9)
            except Exception:
                p.kill()
            try:
                p.communicate(timeout=5)
            except Exception:
                pass
            return -1, "", f"hook timed out after {timeout:.0f}s"
        except Exception as e:
            p.kill()
            return -1, "", f"hook failed: {type(e).__name__}: {e}"

    def _cap(self, text: str, event: str) -> str:
        """LOG-01-305: hook text over HOOK_OUTPUT_MAX characters is saved to <data_dir>/spill/<session>/ and the model
        gets a HOOK_PREVIEW-character preview with the path (read it with the read tool)."""
        if len(text) <= HOOK_OUTPUT_MAX:
            return text
        self._spill_n += 1
        rel = f"{self.session_id}/hook-{self._spill_n:03d}-{event}.txt"
        try:
            p = Path(settings().paths.data_dir) / "spill" / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text, encoding="utf-8")
            where = f"saved to /spill/{rel}; read it with read(path='/spill/{rel}', offset=..., limit=...)"
        except Exception as e:
            where = f"could not be saved ({type(e).__name__})"
        return (text[:HOOK_PREVIEW] + f"\n...\n[hook output capped: {len(text)} characters, showing the first "
                f"{HOOK_PREVIEW}. Full output {where}]")

    async def run(self, event: str, tool_name: Optional[str] = None, **fields: Any) -> HookResult:
        res = HookResult()
        cmds = self.commands(event, tool_name)
        if not cmds:
            return res
        payload = {"session_id": self.session_id, "transcript_path": self.transcript_path, "cwd": self.cwd,
                   "hook_event_name": event}
        if tool_name is not None:
            payload["tool_name"] = tool_name
        payload.update(fields)
        stdin = json.dumps(payload, ensure_ascii=False, default=str)
        reasons: List[str] = []
        asks: List[str] = []
        for h in cmds:
            timeout = float(h.get("timeout") or 60)
            code, out, err = await asyncio.to_thread(self._exec, str(h["command"]), stdin, timeout)
            rec = {"event": event, "command": str(h["command"])[:200], "exit": code}
            failure = ""                     # why this hook counts as failed (CC2-08-127); "" = it did not fail
            if code == 2:
                res.blocked = True
                reasons.append(err.strip() or "blocked by a hook (no reason given)")
            elif code == 0:
                data = None
                if out.strip().startswith("{"):
                    try:
                        data = json.loads(out)
                    except ValueError:
                        data = None
                    if not isinstance(data, dict):
                        failure = "its output is not valid JSON"
                        data = None
                if isinstance(data, dict):
                    hso = data.get("hookSpecificOutput") if isinstance(data.get("hookSpecificOutput"), dict) else {}
                    if data.get("decision") == "block" or hso.get("permissionDecision") == "deny":
                        res.blocked = True
                        reasons.append(str(data.get("reason") or hso.get("permissionDecisionReason")
                                           or "blocked by a hook (no reason given)"))
                    elif event == "PreToolUse" and hso.get("permissionDecision") == "ask":
                        asks.append(str(hso.get("permissionDecisionReason") or data.get("reason") or ""))
                    for ctx in (data.get("additionalContext"), hso.get("additionalContext")):
                        if ctx:
                            res.context.append(str(ctx))
            else:
                failure = (err.strip().splitlines() or ["no stderr"])[0][:300] if code == -1 else f"exit code {code}"
                rec["stderr"] = err.strip()[:500]           # logged; the run continues unless onFailure is "block"
            if failure:
                rec["failed"] = failure
                if str(h.get("onFailure") or "continue").lower() == "block" and event not in _FAIL_OPEN_EVENTS:
                    # acts like exit 2 on this event (CC2-08-128)
                    name = str(h["command"])[:80]
                    res.blocked = True
                    if code == -1 and err.startswith("hook timed out"):
                        reasons.append(f'Hook "{name}" timed out after {timeout:.0f}s; blocking because onFailure is "block"')
                    else:
                        reasons.append(f'Hook "{name}" failed; blocking because onFailure is "block": {failure}')
            res.runs.append(rec)
        res.reason = self._cap("\n".join(reasons), event)
        if asks and not res.blocked:                        # deny > ask > allow (CC2-08-586)
            res.ask = True
            res.ask_reason = self._cap("\n".join(a for a in asks if a), event)
        res.context = [self._cap(c, event) for c in res.context]
        return res
