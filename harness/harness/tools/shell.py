"""bash tool — runs inside the sandbox. Python is available there.

Verification-like commands (re-running checks) are flagged so the
verification-cap hook can count them.

Claude Code Bash behaviour (code.claude.com/docs/en/tools-reference, "Bash tool behavior"):
- each command runs in its own process: every call starts in /work, cd and export do not carry over;
- run_in_background=true starts the command as a background job (id + output file), poll=<id> shows its new output,
  kill=<id> stops it;
- a foreground command still running at its timeout is moved to the background instead of being stopped, unless it
  starts with `sleep`; the result says so and names the timeout, the job id and the output file.
Jobs run in the same sandbox as foreground commands (Sandbox.popen) and every job is stopped at run end
(orchestrator _kill_jobs). Their output files live in /spill/<session>/jobs/, outside /work, readable with read.

fixes-v1 C (flag fixes.background_exec): the older `background=true` argument is accepted as well.
"""
from __future__ import annotations

import asyncio
import copy
import re
import time
from pathlib import Path

from .base import tool, ToolContext
from ..config import settings

_BASE_PARAMS = {"type": "object", "properties": {
    "cmd": {"type": "string", "description": "the shell command, run with bash in /work"},
    "timeout_s": {"type": "integer", "description": "seconds to wait for the command (max 600); a command still running "
                                                    "then is moved to the background", "default": 120},
    "run_in_background": {"type": "boolean", "description": "start cmd as a background job and return its job id at "
                                                            "once (servers, long builds or runs)", "default": False},
    "poll": {"type": "string", "description": "job id: return the job's new output (waits up to wait_s for output or exit)"},
    "kill": {"type": "string", "description": "job id: stop that background job"},
    "wait_s": {"type": "integer", "default": 10, "description": "poll wait in seconds (max 300)"}},
    "required": []}
_BASE_DESC = ("Run a shell command in the sandbox (workdir /work, Python 3) and get stdout, stderr and the exit code. "
              "Use it to run python scripts that read, compute and write files, and to run skill scripts; one script "
              "that does many steps is better than many small commands. Each call starts a new shell in /work: cd and "
              "export do not carry over to the next call, so chain steps with && in one call or use absolute paths. "
              "The default timeout is 120 s (max 600 s); a command still running at its timeout is moved to the "
              "background (not stopped) and the result gives its job id and output file. For a command that runs "
              "long (a server, a long build or training run) set run_in_background=true; then bash(poll='<job id>') "
              "shows its new output and bash(kill='<job id>') stops it. Jobs are stopped when this task ends. "
              "Long output is cut to its start and end, and the full text is saved to a /spill file you can read. "
              "There is no internet unless the message says Web is on. To look at files use read, grep or glob, and "
              "to change part of a file use edit, rather than cat, find or sed.")
_CD = re.compile(r"(^|[;&|\s(])(cd|pushd|popd|chdir)\b")
# fixes U / V on the unsafe backend (a task container): the description states the container as it is
_NET_SENTENCE = "There is no internet unless the message says Web is on. "
_JOBS_END = "Jobs are stopped when this task ends. "


def _keeps_jobs() -> bool:
    """V: in a task container background jobs outlive the task (a server its verifier checks)."""
    return settings().fixes.keep_services and settings().sandbox.backend == "unsafe"


def _schema():
    fx, sb = settings().fixes, settings().sandbox
    o: dict = {}
    if fx.background_exec:
        p = copy.deepcopy(_BASE_PARAMS)
        p["properties"]["background"] = {"type": "boolean", "description": "same as run_in_background"}
        o["parameters"] = p
    if sb.backend == "unsafe" and (fx.container_env_line or fx.keep_services):
        d = _BASE_DESC
        if fx.container_env_line:
            d = d.replace(_NET_SENTENCE, "This container has internet: pip install, apt-get install and downloads work. "
                          if sb.network else "This container has no internet. ")
        if _keeps_jobs():
            d = d.replace(_JOBS_END, "Jobs keep running after this task ends, so a server the task needs stays up. ")
        o["description"] = d
    if sb.backend == "native":
        # 2026-11-06 (define-tools docs: the description is the most important factor; audit TOOLS-03-07): on the
        # desktop the text said "workdir /work" while the system prompt says bash has no /work; the model wrote /work
        # paths and was refused. Same text, with the folder as it really is. The internet sentence is left as it was
        # (whether Web off is enforced on the desktop is an owner decision, audit item 3).
        d = (_BASE_DESC.replace("Run a shell command in the sandbox (workdir /work, Python 3)",
                                "Run a command with Git Bash in the user's folder on their Windows computer (python is "
                                "their Windows Python)")
             .replace("Each call starts a new shell in /work:",
                      "Each call starts a new shell in the user's folder (bash has no /work; use paths relative to the "
                      "folder, or the scratch folder's Git Bash path):"))
        o["description"] = d
        p = copy.deepcopy(o.get("parameters") or _BASE_PARAMS)
        p["properties"]["cmd"] = {"type": "string",
                                  "description": "the command, run with Git Bash in the user's folder (no /work)"}
        o["parameters"] = p
    return o


def _track(ctx: ToolContext, cmd: str) -> None:
    """File names in the command, for the run receipt only (files_touched). A name in a command is not a read or a
    write of that file, so fs._known (read before write / edit) does not look at files_touched."""
    for m in re.findall(r"(?:>|>>|-o\s+|open\(['\"])\s*(/work/[^\s'\")]+|[\w./-]+\.(?:md|csv|xlsx|docx|pptx|pdf|png|json|txt|py))", cmd):
        ctx.extra.setdefault("files_touched", set()).add(m)


def _jobs(ctx: ToolContext):
    """The run's job table (fixes.BackgroundJobs: ids, poll, kill, kill_all at run end). Output files go to
    /spill/<session>/jobs/ so the model can also read them with read (Claude reads a background task's output file)."""
    jobs = ctx.extra.get("bg")
    if jobs is None:
        from ..fixes import BackgroundJobs
        jobs = ctx.extra["bg"] = BackgroundJobs(ctx.session_id)
        jobs.dir = Path(settings().paths.data_dir) / "spill" / ctx.session_id / "jobs"
    return jobs


def _spill_name(p: Path) -> str:
    try:
        return "/spill/" + p.resolve().relative_to((Path(settings().paths.data_dir) / "spill").resolve()).as_posix()
    except Exception:
        return str(p)


def _read_capped(p: Path, limit: int) -> str:
    """A finished command's output file as text, head + tail when over limit (as Sandbox.run caps its pipes)."""
    try:
        n = p.stat().st_size
        with open(p, "rb") as f:
            if n <= limit:
                return f.read().decode("utf-8", "replace")
            head = f.read(limit // 2)
            f.seek(n - limit // 2)
            tail = f.read()
        return (head.decode("utf-8", "replace") + f"\n...[truncated {n - limit} chars]...\n"
                + tail.decode("utf-8", "replace"))
    except Exception:
        return ""


def _run_or_move(ctx: ToolContext, cmd: str, timeout_s: int):
    """Run cmd; if it is still running at timeout_s, leave it running as a job. Returns (ExecResult or None, job id)."""
    import subprocess
    from ..sandbox import ExecResult
    jobs = _jobs(ctx)
    jobs.n += 1
    jid = f"job{jobs.n}"
    jobs.dir.mkdir(parents=True, exist_ok=True)
    out, err = jobs.dir / f"{jid}.out", jobs.dir / f"{jid}.err"
    t0 = time.time()
    from ..fixes import Job
    proc = ctx.sandbox.popen(cmd, out, err)
    # 2026-11-07 (audit F04): the process is in the job table from the start, so a Stop during the foreground wait
    # kills it too (orchestrator._kill_jobs / kill_tree, as Claude Code's tree-kill ends a command's whole tree on
    # stop); before, it was registered only after its timeout and a stopped run left it running in the user's folder
    jobs.jobs[jid] = Job(jid, cmd, proc, out, t0)
    try:
        code = proc.wait(timeout=timeout_s)
    except subprocess.TimeoutExpired:                   # still running: it stays a background job
        return None, jid
    lim = int(getattr(ctx.sandbox, "max_output", 0) or 1_000_000)
    r = ExecResult(_read_capped(out, lim), _read_capped(err, lim // 4), code, time.time() - t0)
    jobs.jobs.pop(jid, None)
    jobs.n -= 1                                         # finished in time: no job was made, the id is free again
    for f in (out, err):
        try:
            f.unlink()
        except OSError:
            pass
    return r, ""


@tool("bash", _BASE_DESC, _BASE_PARAMS, schema_fn=_schema)
async def bash(ctx: ToolContext, cmd: str = "", timeout_s: int = 120, run_in_background: bool = False, poll: str = "",
               kill: str = "", wait_s: int = 10, background: bool = False) -> str:
    if background and settings().fixes.background_exec:
        run_in_background = True
    if run_in_background or poll or kill:
        jobs = _jobs(ctx)
        if kill:
            return jobs.kill(str(kill))
        if poll:
            text, _ = await jobs.apoll(str(poll), wait_s, ctx.extra.get("wall_deadline"))
            return text
        if not cmd:
            return "[error] bash(run_in_background=true) needs cmd"
        _track(ctx, cmd)
        out = jobs.start(ctx.sandbox, cmd)
        j = jobs.jobs.get(f"job{jobs.n}")
        if j is not None and not out.startswith("[error]"):
            out += f" Output file: {_spill_name(j.out_path)} (stdout and stderr)."
        return out
    if not cmd:
        return "[error] bash needs cmd"
    timeout_s = max(1, min(int(timeout_s or 120), 600))
    dl = ctx.extra.get("wall_deadline")
    if dl is not None:               # like polls: a foreground wait never outlasts the time limit (TB polyglot-rust-c r1/r2,
        timeout_s = max(1, min(timeout_s, int(dl - time.time())))   # mcmc r2: killed mid-command at the cap, nothing saved)
    if getattr(ctx.sandbox, "supports_background", False) and not cmd.lstrip().startswith("sleep"):
        r, jid = await asyncio.to_thread(_run_or_move, ctx, cmd, timeout_s)
        _track(ctx, cmd)             # track files for receipt
        if r is None:
            j = _jobs(ctx).jobs[jid]
            msg = (f"Command did not complete within its {timeout_s}s timeout and was moved to the background as job "
                   f"{jid}. Its output is being written to {_spill_name(j.out_path)} (stderr: "
                   f"{_spill_name(j.out_path.with_suffix('.err'))}). Use bash(poll='{jid}', wait_s=...) for new "
                   f"output or bash(kill='{jid}') to stop it; "
                   + ("it keeps running after this task ends." if _keeps_jobs() else "it is stopped when this task ends."))
            if _CD.search(cmd):
                msg += (" Shell cwd remains /work; directory changes made by the backgrounded command do not apply "
                        "to later commands.")
            return msg
    else:                            # a `sleep` command, or a sandbox that cannot keep jobs: stopped at its timeout
        r = await asyncio.to_thread(ctx.sandbox.run, cmd, timeout_s)
        _track(ctx, cmd)
    parts = []
    if r.stdout.strip():
        parts.append(r.stdout.rstrip())
    if r.stderr.strip():
        parts.append("[stderr]\n" + r.stderr.rstrip())
    parts.append(f"[exit {r.exit_code}{' TIMEOUT' if r.timed_out else ''} in {r.duration_s:.1f}s]")
    return "\n".join(parts)
