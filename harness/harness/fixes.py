"""fixes-v1 building blocks (every one is behind its own flag in config.FixesConfig, default OFF).

Event owners (see FIXES_V1_IMPLEMENTATION.md):
  task start -> L (probe)          request config -> G (medium)       finish_reason=length -> F
  reasoning stream -> one guard (stall + H)                           tool call -> C (background)
  tool output -> cap + spill + D   context >= summarize trigger -> E then summarize
  final answer -> M                budget / time -> A notes           run end -> kill all C jobs

All interventions are user-role notes (Qwen rejects mid-conversation system messages):
Context.build() emits them as system dicts and llm.normalize_messages() turns them into user turns.
"""
from __future__ import annotations

import os
import re
import signal
import subprocess
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from .config import settings

# ---------------------------------------------------------------------------------------------- L
PROBE_TOOLS = "python3 pip pip3 git gcc make curl wget sed awk grep jq sqlite3 node tar unzip ip ss ps lsof"
PROBE_CMD = ("pwd; ls -la | head -50; echo '--- tools'; for t in " + PROBE_TOOLS + "; do "
             "p=$(command -v $t) && echo \"$t: $p\" || echo \"$t: MISSING\"; done; echo \"PATH=$PATH\"")
SANDBOX_PATH_L = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
SANDBOX_PATH = "/usr/local/bin:/usr/bin:/bin"


# ---------------------------------------------------------------------------------------------- F
LENGTH_NOTE = ("[Harness note] Output token limit hit. Resume directly — no apology, no recap of what you were doing. "
               "Pick up mid-thought if that is where the cut happened. Break remaining work into smaller pieces "
               "(e.g. write the file in parts / append).")

# ---------------------------------------------------------------------------------------------- D
STEERING_NOTE = ("Do not read this whole output again. Search it with grep(pattern=..., path=<that file>, output_mode='content') for the values "
                 "you need, or read(path=<that file>, offset=..., limit=...) for the lines around them (the "
                 "grep / sed -n 'A,Bp' approach). Several small targeted lookups cost fewer tokens than one broad one.")

# ---------------------------------------------------------------------------------------------- B
DRAFT_NOTE = ("[Harness note] Write a first complete draft of the deliverable early (within your first few tool calls) and "
              "keep updating that same file as you learn more, so a usable version always exists. The harness keeps only "
              "short tool-line notes of its own, not your data: write extracted rows, decisions and intermediate results "
              "to files in /work as you go (a notes or CSV file), because old tool output is cleared from context.")

# ---------------------------------------------------------------------------------------------- A
TIME_NOTES = {
    0.5: "[Harness note] Time: 50% of the time limit is used ({used:.0f}s of {limit:.0f}s). Make sure a draft of the deliverable exists.",
    0.75: "[Harness note] Time: 75% of the time limit is used ({used:.0f}s of {limit:.0f}s). Finish the main work and plan the final check.",
    0.9: "[Harness note] Time: 90% of the time limit is used ({used:.0f}s of {limit:.0f}s). Finish the deliverable and verify now.",
}
TOKEN_SOFT_NOTE = ("[Harness note] Token budget: {pct}% of the soft limit is used. This is a reminder only; no tool is removed. "
                   "Prefer short outputs and wrap up when the deliverable is complete.")

# ---------------------------------------------------------------------------------------------- M
GATE_NO_TOOLS = ("[Harness note] You gave a final answer without running any tool. Do the work with the tools first "
                 "(read the inputs, produce the deliverable), then give the final answer.")
GATE_NO_RUN = ("[Harness note] You changed a file but have run no command since your last write/edit. Run a command that "
               "checks the result (open or parse the file, run the tests), then give the final answer.")
GATE_VERIFY = ("[Harness note] Before you finish, do one verification pass: compare the deliverable against what was asked, "
               "not against your own code.\nTask as asked:\n{task}\n{evidence}")


# ---------------------------------------------------------------------------------------------- arbiter
# Max ONE blocking note per step. Lower number wins; a loser waits (max MAX_AGE steps) unless it carries a control
# (finalize / stop), which is never delayed.
PRIORITY = {"length_recovery": 1, "reasoning_stall": 2, "loop_warn": 3, "loop_stop": 3, "completion_gate": 4, "time_90": 5}
MAX_AGE = 2


@dataclass
class Offer:
    name: str
    note: str
    prio: int
    force: bool = False
    age: int = 0
    seq: int = 0


class NoteArbiter:
    def __init__(self) -> None:
        self.queue: List[Offer] = []
        self._seq = 0
        self.dropped: List[str] = []
        self.deferred: List[str] = []

    def offer(self, name: str, note: str, force: bool = False) -> None:
        self._seq += 1
        self.queue.append(Offer(name, note, PRIORITY.get(name, 9), force, 0, self._seq))

    def pending(self, name: str) -> bool:
        return any(o.name == name for o in self.queue)

    def take(self) -> Tuple[List[Offer], List[str]]:
        """Offers to deliver with the next model call (their notes may be empty: a silent winner), and the names that
        were deferred by a higher priority."""
        if not self.queue:
            return [], []
        win = min(self.queue, key=lambda o: (o.prio, o.seq))
        out: List[Offer] = [win]
        rest: List[Offer] = []
        for o in self.queue:
            if o is win:
                continue
            (out if o.force else rest).append(o)
        kept: List[Offer] = []
        deferred: List[str] = []
        for o in rest:
            o.age += 1
            if o.age > MAX_AGE:
                self.dropped.append(o.name)
            else:
                kept.append(o)
                deferred.append(o.name)
        self.queue = kept
        self.deferred += deferred
        return sorted(out, key=lambda o: o.seq), deferred


# ---------------------------------------------------------------------------------------------- harness-side logs
@dataclass
class ToolEvent:
    step: int
    tool: str
    args: Dict[str, Any]
    result: str


class EpisodeLog:
    """What the run did, kept by the harness (not in the model context, so context clearing never hides it)."""

    def __init__(self, session_id: str, state_dir: Optional[str] = None, write_notes: bool = False):
        self.events: List[ToolEvent] = []
        self.base = 0                              # events before this index belong to earlier runs of the session
        self.write_notes = write_notes
        self.path = Path(state_dir or Path(settings().paths.data_dir) / "progress") / f"{session_id}.md"

    def add(self, step: int, tool: str, args: Dict[str, Any], result: str) -> None:
        self.events.append(ToolEvent(step, tool, args or {}, (result or "")[:2000]))
        if len(self.events) > 400:
            del self.events[:100]
            self.base = max(0, self.base - 100)
        if self.write_notes:
            try:
                self.path.parent.mkdir(parents=True, exist_ok=True)
                with open(self.path, "a", encoding="utf-8") as f:
                    f.write(self._line(self.events[-1]) + "\n")
            except Exception:
                pass

    @staticmethod
    def _line(e: ToolEvent) -> str:
        a = e.args
        what = a.get("path") or a.get("cmd") or a.get("poll") or a.get("kill") or a.get("pattern") or ""
        res = " ".join((e.result or "").split())[:120]
        return f"- step {e.step}: {e.tool} {str(what)[:100]} -> {res}"

    def begin_episode(self) -> None:
        self.base = len(self.events)

    @property
    def tool_calls(self) -> int:
        return len(self.events) - self.base

    def last_index(self, tools: Tuple[str, ...]) -> int:
        for i in range(len(self.events) - 1, self.base - 1, -1):
            if self.events[i].tool in tools:
                return i
        return -1

    def notes_tail(self, n: int = 15) -> str:
        try:
            lines = self.path.read_text(encoding="utf-8").splitlines() if self.write_notes else \
                [self._line(e) for e in self.events]
        except Exception:
            lines = [self._line(e) for e in self.events]
        return "\n".join(lines[-n:])

    def evidence(self, last_n: int) -> str:
        parts = []
        for e in self.events[-last_n:]:
            a = e.args.get("cmd") or e.args.get("path") or ""
            parts.append(f"- {e.tool} {str(a)[:150]}\n  result: {' '.join(e.result.split())[:300]}")
        return "\n".join(parts)


# ---------------------------------------------------------------------------------------------- M
class CompletionGate:
    """Pre-completion verification gate. See orchestrator for when it runs."""

    def __init__(self, log: EpisodeLog):
        self.log = log
        self.rejections = 0
        self.verify_asked = False
        self.history: List[str] = []

    def cap(self, late: bool) -> int:
        f = settings().fixes
        return f.gate_max_rejections_late if late else f.gate_max_rejections

    def check(self, task: str, loop_stopped: bool, late: bool, keep: int) -> Optional[Tuple[int, str]]:
        """(check number, note) when the final answer should be rejected, else None."""
        if self.rejections >= self.cap(late):
            return None
        hit: Optional[Tuple[int, str]] = None
        if self.log.tool_calls == 0:
            hit = (1, GATE_NO_TOOLS)
        elif loop_stopped:
            return None                                   # after a loop stop only check (1) applies
        else:
            w = self.log.last_index(("write", "edit"))
            if w >= 0 and self.log.last_index(("bash",)) < w:
                hit = (2, GATE_NO_RUN)
            elif not self.verify_asked:
                self.verify_asked = True
                ev = self.log.evidence(max(1, keep))
                notes = self.log.notes_tail(12)
                extra = ("Recent commands and results:\n" + ev if ev else "") + ("\nProgress notes:\n" + notes if notes else "")
                hit = (3, GATE_VERIFY.format(task=task[:1500], evidence=extra))
        if hit:
            self.rejections += 1
            self.history.append(f"check{hit[0]}")
        return hit


# ---------------------------------------------------------------------------------------------- Z
# What the agent saw of each scanned PDF, kept in ToolContext.extra["scan_pages"] and saved with the chat:
# {path: {"ocr": pages transcribe_pages read, "unclear": pages it could not read cleanly, "seen": pages looked at}}
SCAN_UNSEEN_NOTE = ("[Harness note] transcribe_pages could not read these scanned pages cleanly, and you have not looked at "
                    "them: {pages}. Look at each with view_pages before you answer, or name them in your answer as pages "
                    "whose rows are unverified.")
SCAN_CLAIM_NOTE = ("[Harness note] Your answer says the entries were checked against the page images, but in this chat the "
                   "page images you looked at are {seen}; {unseen} come only from the OCR text of transcribe_pages. Say "
                   "which pages you checked against the image and which rest on the OCR text, or look at the others with "
                   "view_pages first.")
_IMAGE_CLAIM = re.compile(r"(?i)(verif|check|confirm|compar)\w*[^.\n]{0,80}\bimages?\b|\bimages?\b[^.\n]{0,40}"
                          r"(verif|confirm|clearly shows?|shows? clearly)|\bzoom(ed)?\b")


def scan_record(extra: Dict[str, Any], path: str, key: str, pages: List[int]) -> None:
    rec = extra.setdefault("scan_pages", {}).setdefault(path, {"ocr": set(), "unclear": set(), "seen": set()})
    rec[key].update(int(x) for x in pages)
    if key == "ocr":
        extra.setdefault("scan_run", set()).add(path)


def _page_list(by_file: Dict[str, List[int]]) -> str:
    from .ingest import _ranges
    return "; ".join(f"{Path(f).name} page(s) {_ranges(sorted(p))}" for f, p in by_file.items())


def scan_check(scan: Dict[str, Dict[str, Any]], final_text: str, run_files: Any = ()) -> Optional[Tuple[str, str]]:
    """(check name, note) when a final answer leaves cut-off pages of a PDF transcribed in this message (run_files)
    unseen, or claims image verification while some transcribed pages of the chat were never looked at; else None."""
    unseen = {f: sorted(set(r["unclear"]) - set(r["seen"])) for f, r in (scan or {}).items() if f in set(run_files)}
    unseen = {f: p for f, p in unseen.items() if p}
    if unseen:
        return "unclear_unseen", SCAN_UNSEEN_NOTE.format(pages=_page_list(unseen))
    if not _IMAGE_CLAIM.search(final_text or ""):
        return None
    ocr_only = {f: sorted(set(r["ocr"]) - set(r["seen"])) for f, r in (scan or {}).items()}
    ocr_only = {f: p for f, p in ocr_only.items() if p}
    if not ocr_only:
        return None
    seen = {f: sorted(r["seen"]) for f, r in scan.items() if r["seen"]}
    return "image_claim", SCAN_CLAIM_NOTE.format(seen=_page_list(seen) if seen else "none",
                                                 unseen=_page_list(ocr_only))


# ---------------------------------------------------------------------------------------------- A
class TimeNotes:
    """Time notes at 50/75/90 % of the wall limit (hstate.max_wall_s = the caller deadline minus its margin)."""

    def __init__(self) -> None:
        self.done: set = set()
        self.late_issued = False          # the 90 % note has been delivered
        self.token_soft_sent = False

    def due(self, wall: float, limit: float) -> Optional[Tuple[float, str]]:
        frac = wall / max(1.0, limit)
        hit = None
        for t in sorted(TIME_NOTES):
            if frac >= t and t not in self.done:
                hit = t
        if hit is None:
            return None
        for t in TIME_NOTES:
            if t <= hit:
                self.done.add(t)
        return hit, TIME_NOTES[hit].format(used=wall, limit=limit)


# ---------------------------------------------------------------------------------------------- C
@dataclass
class Job:
    id: str
    cmd: str
    proc: subprocess.Popen
    out_path: Path
    started: float
    offset: int = 0
    killed: bool = False


class BackgroundJobs:
    """Background shell jobs of one run. Ids are issued here; run end kills every job (0 orphans)."""

    def __init__(self, session_id: str):
        self.jobs: Dict[str, Job] = {}
        self.dir = Path(settings().paths.data_dir) / "jobs" / session_id      # harness state dir, never /work
        self.n = 0

    def start(self, sandbox: Any, cmd: str) -> str:
        if not getattr(sandbox, "supports_background", False):
            return (f"[error] background commands are not available on the '{sandbox.backend}' sandbox backend "
                    f"(each command runs as its own process). Run it in the foreground with timeout_s, or split the work.")
        self.n += 1
        jid = f"job{self.n}"
        self.dir.mkdir(parents=True, exist_ok=True)
        out = self.dir / f"{jid}.out"
        proc = sandbox.start_background(cmd, out)
        self.jobs[jid] = Job(jid, cmd, proc, out, time.time())
        keep = settings().fixes.keep_services and getattr(sandbox, "backend", "") == "unsafe"     # V
        return (f"started background job {jid} (pid {proc.pid}). Poll it with bash(poll='{jid}', wait_s=...) and stop it "
                f"with bash(kill='{jid}'). " + ("It keeps running after this task ends." if keep
                                                 else "It is stopped automatically when this task ends."))

    def _new_output(self, j: Job) -> str:
        try:
            with open(j.out_path, "rb") as f:
                f.seek(j.offset)
                data = f.read()
            j.offset += len(data)
            return data.decode("utf-8", "replace")
        except Exception:
            return ""

    def poll(self, jid: str, wait_s: float, hard_deadline: Optional[float] = None) -> Tuple[str, bool]:
        """Wait up to wait_s (also capped by the poll window and the run's time limit) for the job to end or print.
        Returns (text, still_running)."""
        j = self.jobs.get(jid)
        if j is None:
            return f"[error] unknown job id {jid}. Known: {', '.join(self.jobs) or 'none'}", False
        cap = float(settings().fixes.background_poll_max_s)
        wait = max(0.0, min(float(wait_s or 0), cap))
        if hard_deadline is not None:
            wait = max(0.0, min(wait, hard_deadline - time.time()))
        t_end = time.time() + wait
        out = self._new_output(j)
        while j.proc.poll() is None and not out and time.time() < t_end:
            time.sleep(0.2)
            out = self._new_output(j)
        out += self._new_output(j) if j.proc.poll() is not None else ""
        rc = j.proc.poll()
        el = time.time() - j.started
        head = out.rstrip()
        if rc is None:
            return (head + "\n" if head else "") + f"[job {jid} running, {el:.0f}s elapsed]", True
        return (head + "\n" if head else "") + f"[job {jid} exit {rc}{' (killed)' if j.killed else ''} after {el:.0f}s]", False

    async def apoll(self, jid: str, wait_s: float, hard_deadline: Optional[float] = None) -> Tuple[str, bool]:
        """poll() for the event loop: waits with asyncio.sleep instead of holding a worker thread for up to 300 s
        (audit 2026-11-07 F18: the default executor has min(32, cpus+4) threads shared with every model stream)."""
        import asyncio
        j = self.jobs.get(jid)
        if j is None:
            return f"[error] unknown job id {jid}. Known: {', '.join(self.jobs) or 'none'}", False
        cap = float(settings().fixes.background_poll_max_s)
        wait = max(0.0, min(float(wait_s or 0), cap))
        if hard_deadline is not None:
            wait = max(0.0, min(wait, hard_deadline - time.time()))
        t_end = time.time() + wait
        out = self._new_output(j)
        while j.proc.poll() is None and not out and time.time() < t_end:
            await asyncio.sleep(0.2)
            out = self._new_output(j)
        return self._poll_text(j, jid, out)

    def _poll_text(self, j: Job, jid: str, out: str) -> Tuple[str, bool]:
        out += self._new_output(j) if j.proc.poll() is not None else ""
        rc = j.proc.poll()
        el = time.time() - j.started
        head = out.rstrip()
        if rc is None:
            return (head + "\n" if head else "") + f"[job {jid} running, {el:.0f}s elapsed]", True
        return (head + "\n" if head else "") + f"[job {jid} exit {rc}{' (killed)' if j.killed else ''} after {el:.0f}s]", False

    def kill(self, jid: str) -> str:
        j = self.jobs.get(jid)
        if j is None:
            return f"[error] unknown job id {jid}. Known: {', '.join(self.jobs) or 'none'}"
        if j.proc.poll() is not None:
            return f"[job {jid} already ended with exit {j.proc.returncode}]"
        self._terminate(j)
        return f"[job {jid} killed]"

    @staticmethod
    def _terminate(j: Job) -> None:
        j.killed = True
        try:
            if os.name != "nt":
                os.killpg(os.getpgid(j.proc.pid), signal.SIGTERM)
            else:
                from .sandbox import kill_tree        # ARCNAVE-DESKTOP: terminate() left the job's children running
                kill_tree(j.proc)
                return
            try:
                j.proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                if os.name != "nt":
                    os.killpg(os.getpgid(j.proc.pid), signal.SIGKILL)
                else:
                    j.proc.kill()
                j.proc.wait(timeout=3)
        except Exception:
            try:
                j.proc.kill()
            except Exception:
                pass

    def kill_all(self) -> int:
        n = 0
        for j in self.jobs.values():
            if j.proc.poll() is None:
                self._terminate(j)
                n += 1
        return n

    def orphans(self) -> int:
        return sum(1 for j in self.jobs.values() if j.proc.poll() is None)
