"""HTTP API (Starlette + uvicorn; no FastAPI dependency).

OpenAI-compatible (LibreChat / any client):
  GET  /v1/models
  POST /v1/chat/completions      one assistant (any model name; `arcnave` is listed)
                                 stream=true -> SSE chat chunks; tool steps are streamed as reasoning_content lines
Harness:
  GET  /events/{session_id}      SSE: full trajectory events (UI panel)
  POST /approve                  {request_id, approved|answer}
  POST /ingest                   multipart file upload -> parse + index (scope = user)
  GET  /docs?scope=..            indexed documents
  GET  /search?scope=..&q=..     local index search
  POST /verdict                  {question, options[], user_text, answer_key}
  GET/POST /tasks                scheduled tasks (queue)
  GET  /sessions, /sessions/{id} trajectory list / replay
  POST /sessions/{id}/rewind     {user_turn, files, conversation}: back to before user message N (Claude /rewind)
  GET  /health
  GET  /                         UI (static)
"""
from __future__ import annotations

import asyncio
import datetime
import hmac
import json
import os
import re
import time
import uuid
from pathlib import Path
from typing import Any, Dict, List, Optional

from starlette.applications import Starlette
from starlette.requests import Request
from starlette.responses import JSONResponse, StreamingResponse, HTMLResponse, PlainTextResponse, FileResponse
from starlette.routing import Route, Mount
from starlette.staticfiles import StaticFiles

from .config import settings
from .events import bus, sse_format
from .approvals import gate
from .llm import VLLMClient
from .orchestrator import Orchestrator, SessionStateError
from .skills import SkillRegistry
from .tools import default_registry, AGENT_TOOLS
from . import subagents  # noqa: F401  (registers tools)
from .workspace import FolderWorkspace, Workspace
from .memory import Memory
from .index import Index
from .ingest import Ingestor, UnsupportedFormat
from .verdict import Verdict, extract_key
from .queue import Queue
from .trajectory import Trajectory, summarize_session
from .gates import neutralise_markers, scan_pii
from .sandbox import SandboxUnavailable

ROOT = Path(__file__).resolve().parent.parent
UI_DIR = ROOT / "ui"

_sessions: Dict[str, Orchestrator] = {}
WEB_ON_NOTE = ("[Web is on for this message: the sandbox has internet (curl, pip install, downloads), web_fetch can "
               "read a web page and answer a question about it, and check_page pages can load any site.]")
WEB_OFF_NOTE = ("[Web is off for this message: no internet in the sandbox (pip install and downloads will fail), "
                "web_fetch is refused, and check_page pages can load only files from /work, so a page that loads "
                "scripts or fonts from a CDN shows blocked requests there. If you need the internet, say so; the user "
                "can turn Web on.]")
# 2026-11-07 (audit item 3): the desktop runs Git Bash on the user's computer, which the OS does not cut off from the
# internet, so the note says what is true there: the harness refuses network commands (orchestrator._NET_COMMAND).
WEB_OFF_NOTE_NATIVE = ("[Web is off for this message: web_fetch is refused, and the harness refuses shell commands "
                       "that use the internet (curl, wget, pip install, npm install, git clone and the like). Do not "
                       "reach the internet any other way (for example from a Python script); use what is installed "
                       "and the files here. If you need the internet, say so; the user can turn Web on.]")
QUEUED_NOTE = ("[harness] This chat is still answering. Your message was added to the running task: the model sees it at its "
               "next step, or answers it right after if the task ends first.")
_run_tasks: Dict[str, asyncio.Task] = {}     # ARCNAVE-UI: running agent task per session (for cancel)
_session_user: Dict[str, str] = {}           # session id -> the user who opened it (audit 2026-11-07 F22)
_health_cache: Dict[str, Any] = {}           # sandbox self-test result, refreshed at most every HEALTH_TTL_S (F30)
HEALTH_TTL_S = 60.0
# 2026-11-07 (audit F05): a chat that nobody streams any more leaves memory after this long; its state file is on disk
# and the next message reloads it (Claude Code keeps sessions on disk and resumes them; the process holds the live ones)
SESSION_IDLE_EVICT_S = float(os.environ.get("ARCNAVE_SESSION_IDLE_S", "900"))
_queue = Queue()
_index = Index()
_skills = SkillRegistry()


def _owner_ok(req: Request, sid: str, body: Optional[Dict[str, Any]] = None) -> bool:
    """A session belongs to the user who opened it in this process (X-User); another user gets 403. Unknown sessions
    (opened before a restart) are not bound until their next message (Agent SDK secure deployment: per-user isolation)."""
    user = _user_of(req, body or {})
    owner = _session_user.get(sid)
    return owner is None or owner == user


def _forbidden() -> JSONResponse:
    return JSONResponse({"error": {"message": "this session belongs to another user", "type": "forbidden"}}, status_code=403)


async def _evict_later(sid: str) -> None:
    """After a run ends: once the session has had no run and no event subscriber for SESSION_IDLE_EVICT_S, drop it from
    memory (state is on disk), resolve any approval still waiting, and forget its event history."""
    try:
        await asyncio.sleep(SESSION_IDLE_EVICT_S)
    except asyncio.CancelledError:
        return
    t = _run_tasks.get(sid)
    if t is not None and not t.done():
        return                                   # a new run started; its own eviction follows its end
    if bus.subscribers(sid):
        asyncio.create_task(_evict_later(sid))   # someone still watches: look again later
        return
    orch = _sessions.pop(sid, None)
    _run_tasks.pop(sid, None)
    _session_user.pop(sid, None)
    if orch is not None:
        try:
            gate.cancel_session(sid)
            orch.save_state()
            orch.close()
        except Exception:
            pass
    bus.drop(sid)


# ids the harness makes are hex, "job-<hex>" or "<id>-sub<kind><n>"; a client id is used in file names (trajectories,
# state, memory notes), so only a plain name is accepted, never a path (Agent SDK secure deployment; SDK-09-24, SDK-32-56)
_SESSION_ID = re.compile(r"[A-Za-z0-9_][A-Za-z0-9_.-]{0,79}")


def _valid_session_id(sid: Any) -> bool:
    return isinstance(sid, str) and _SESSION_ID.fullmatch(sid) is not None


def _bad_session_id() -> JSONResponse:
    return JSONResponse({"error": {"message": "invalid session_id (use letters, digits, '_', '-', '.'; at most 80 "
                                              "characters)", "type": "invalid_session_id"}}, status_code=400)


def date_note(today: Optional[datetime.date] = None) -> str:
    """Today's date as a per-message note, not in the system prompt (Claude Code 2.1.42 moved the date out of the system
    prompt so the prompt prefix stays the same all day and the cache hits; LOG-01-238, APP-01-64)."""
    d = today or datetime.date.today()
    return f"[Today's date: {d.strftime('%A')} {d.day} {d.strftime('%B %Y')}.]"


_SKILL_CMD = re.compile(r"\A\s*/([a-z0-9][a-z0-9-]*)(?=\s|\Z)")


def split_skill_command(text: str, names: List[str]) -> "tuple[List[str], str]":
    """Claude Code user-invoked skills: a message that starts with /name (a listed skill) loads that skill and the text
    after the name is the request (CC2-01-120: `/fix-issue 123`). Several in a row (`/pdf-tools /chart ...`) all load.
    Anything else, including an unknown /word or a path such as /work/x.csv, is left as typed."""
    found: List[str] = []
    rest = text
    while True:
        m = _SKILL_CMD.match(rest)
        if not m or m.group(1) not in names or m.group(1) in found:
            break
        found.append(m.group(1))
        rest = rest[m.end():]
    return found, (rest.strip() if found else text)


def _user_of(req: Request, body: Dict[str, Any]) -> str:
    return (req.headers.get("x-user") or body.get("user") or "local")[:64]


# ------------------------------------------------------------------ OpenAI-compatible
async def models(req: Request):
    return JSONResponse({"object": "list", "data": [{"id": "arcnave", "object": "model", "owned_by": "arcnave"}]})


async def chat_completions(req: Request):
    body = await req.json()
    model = body.get("model", "arcnave")
    user = _user_of(req, body)
    stream = bool(body.get("stream"))
    msgs = body.get("messages", [])
    last_user = next((m for m in reversed(msgs) if m.get("role") == "user"), None)
    # what the user typed cannot pass as an application block: the harness adds its real [Attached] and Web notes below
    # (Claude: tagged content in the user turn is treated with caution; APP-01-55)
    text = neutralise_markers(_content_text(last_user.get("content") if last_user else ""))
    session_id = body.get("session_id") or req.headers.get("x-session") or uuid.uuid4().hex[:12]
    if not _valid_session_id(session_id):
        return _bad_session_id()
    effort_req = body.get("effort") or req.headers.get("x-effort") or ""
    effort = effort_req or "standard"
    created = int(time.time())
    cid = "chatcmpl-" + uuid.uuid4().hex[:12]

    # ARCNAVE-DESKTOP: "folder" = the user's own folder (desktop app, native backend only); the chat works in it
    folder = body.get("folder")
    if folder:
        if settings().sandbox.backend != "native" or not isinstance(folder, str) or not Path(folder).is_dir():
            return JSONResponse({"error": {"message": f"this harness cannot work in the folder {str(folder)[:200]}",
                                           "type": "bad_folder"}}, status_code=400)
        ws = FolderWorkspace(folder)
    else:
        ws = Workspace(user, body.get("workspace", "default"))
    mem = Memory(user)
    orch = _sessions.get(session_id)
    if not _owner_ok(req, session_id, body):
        return _forbidden()
    try:
        if orch is None:
            orch = Orchestrator(workdir=str(ws.path), effort=effort, llm=VLLMClient(),
                                tools=default_registry, tool_allowlist=AGENT_TOOLS, skills=_skills,
                                memory_text=mem.inject_text(), session_id=session_id,
                                user=user, approvals=gate)
            orch.tctx.extra["effort_name"] = effort
            if orch.load_state():
                bus.emit(session_id, "session_resumed", messages=len(orch.ctx.messages))
            _sessions[session_id] = orch
        _session_user[session_id] = user
    except SandboxUnavailable as e:
        return JSONResponse({"error": {"message": f"sandbox unavailable (fail-closed): {e}", "type": "sandbox_unavailable"}}, status_code=503)
    except SessionStateError as e:       # the saved chat is unreadable: refuse the session, the file stays as it is (CC1-21-38)
        return JSONResponse({"error": {"message": str(e), "type": "session_state_unreadable", "session_id": session_id}}, status_code=409)
    if orch.set_effort(effort_req):      # an effort sent with a later message applies from that message on (APP-08-03, SDK-05-22)
        bus.emit(session_id, "effort_changed", effort=effort_req)
    running = _run_tasks.get(session_id)
    busy = running is not None and not running.done()
    ws.checkpoint(session_id)            # files as before this user message (POST /sessions/{id}/rewind restores them)
    # Claude Code user-invoked skills: "/name rest" loads the skill and the rest is the request (CC1-03-4, CC2-01-120);
    # a client can also send the names in body["skills"]
    invoked, text = split_skill_command(text, _skills.names())
    invoked += [n for n in body.get("skills") or [] if isinstance(n, str) and n in _skills.names() and n not in invoked]
    task = text + "\n\n" + date_note()
    if "web" in body:
        # the chat UI's Web toggle, per message: the sandbox (subagents share it) and check_page get the internet only
        # when it is on, and only when the config allows network at all (offline_mode forces sandbox.network off)
        web = bool(body.get("web")) and settings().sandbox.network
        orch.sandbox.network = web
        orch.tctx.extra["web"] = web
        off = WEB_OFF_NOTE_NATIVE if orch.sandbox.backend == "native" else WEB_OFF_NOTE
        task += "\n\n" + (WEB_ON_NOTE if web else off)
    # attachments referenced by hash (already ingested) get linked into the workspace. Their summaries go BEFORE the
    # question (Anthropic long-context tip: documents first, query last)
    docs = []
    for h in body.get("attachments", []) or []:
        m = _manifest(h)
        if m:
            Ingestor(index=_index).link_into_workspace(m, str(ws.path))
            docs.append("[Attached] " + Ingestor(index=_index).manifest_summary(m))
    if docs:
        task = "\n\n".join(docs) + "\n\n" + task

    if busy:
        # a message for a chat whose run is still going: no second loop on the same session. The running loop takes it at its
        # next step boundary (or runs it next if it ends first); Claude Code queues a mid-run message the same way
        # (CC1-21-52, SDK-10-15, SDK-11-05, APP-31-24)
        waiting = orch.queue_message(task)
        if stream:
            async def queued_gen():
                yield _chunk(cid, created, model, {"reasoning_content": "\n" + QUEUED_NOTE + "\n"})
                yield _chunk(cid, created, model, {}, finish="stop")
                yield "data: [DONE]\n\n"
            return StreamingResponse(queued_gen(), media_type="text/event-stream")
        out = _completion(cid, created, model, QUEUED_NOTE, 0, 0)
        out["arcnave"] = {"session_id": session_id, "queued": True, "waiting": waiting}
        return JSONResponse(out)

    def start_run() -> asyncio.Task:
        orch.invoked_skills = invoked
        t = asyncio.create_task(orch.run_session(task))
        _run_tasks[session_id] = t                    # ARCNAVE-UI: POST /sessions/{id}/cancel
        # the stream ends on this event, so it ends however the run ended (result, error, stop)

        def _done(_t):
            bus.emit(session_id, "run_end")
            gate.cancel_session(session_id)           # nothing of this run waits for an answer any more (F07)
            asyncio.create_task(_evict_later(session_id))
        t.add_done_callback(_done)
        return t

    if stream:
        async def gen():
            run_task = start_run()
            try:
                async for chunk in _chunks(run_task):
                    yield chunk
            finally:
                # the client went away before the run ended (bridge crash, LibreChat tab closed): nobody can read the
                # answer or approve anything, so the run stops instead of running on as an orphan (Agent SDK: an
                # interrupted turn still ends with its message_stop, SDK-13-12; audit 2026-11-07 U02/U16)
                if not run_task.done():
                    run_task.cancel()

        async def _chunks(run_task):
            async for ev in bus.subscribe(session_id, replay=False):
                t = ev.get("type")
                if t == "content":
                    yield _chunk(cid, created, model, {"content": ev["text"]})
                elif t in ("tool_start",):
                    yield _chunk(cid, created, model, {"reasoning_content": f"\n⚙ {ev['name']}({_short(ev.get('args'))})\n"})
                elif t == "tool_end":
                    yield _chunk(cid, created, model, {"reasoning_content": f"↳ {str(ev.get('result',''))[:300]}\n"})
                elif t == "hook":
                    yield _chunk(cid, created, model, {"reasoning_content": f"\n[harness:{ev['name']}]\n"})
                elif t == "plan":
                    yield _chunk(cid, created, model, {"reasoning_content": f"\nPlan:\n{ev['text']}\n"})
                elif t == "approval_request":
                    yield _chunk(cid, created, model, {"reasoning_content": f"\n⚠ Approval needed [{ev['request_id']}]: {ev['action']} — POST /approve\n"})
                elif t == "receipt":
                    yield _chunk(cid, created, model, {"reasoning_content": "\n" + ev["text"]})
                elif t == "run_end":
                    break
            # however the run ended, the stream ends with its text, a stop chunk and [DONE] (Agent SDK: a cut-off message
            # still gets its message_stop; SDK-13-12), so the UI never stays "in progress"
            await asyncio.wait({run_task})
            r = None
            if run_task.cancelled():
                yield _chunk(cid, created, model, {"reasoning_content": "\n[stopped by the user]\n"})
            elif run_task.exception() is not None:
                e = run_task.exception()
                yield _chunk(cid, created, model, {"content": f"\n(The run stopped because of an error: {type(e).__name__}: {str(e)[:300]})"})
            else:
                r = run_task.result()
                if not r.final:
                    yield _chunk(cid, created, model, {"content": "(no final answer; see receipt)"})
            ws.commit(f"session {session_id}: {task[:60]}")
            if r is not None:
                mem.note_session(session_id, task, r.final, r.files)
            yield _chunk(cid, created, model, {}, finish="stop")
            yield "data: [DONE]\n\n"
        return StreamingResponse(gen(), media_type="text/event-stream")
    r = await start_run()
    ws.commit(f"session {session_id}: {task[:60]}")
    mem.note_session(session_id, task, r.final, r.files)
    out = _completion(cid, created, model, r.final + "\n\n" + r.receipt, r.prompt_tokens, r.completion_tokens,
                      cached=getattr(r, "cached_tokens", None))
    out["arcnave"] = {"session_id": session_id, "steps": r.steps, "tool_calls": r.tool_calls, "interventions": r.interventions, "files": r.files}
    return JSONResponse(out)


def _content_text(c) -> str:
    if isinstance(c, list):
        return " ".join(p.get("text", "") for p in c if isinstance(p, dict) and p.get("type") == "text")
    return c or ""


def _short(args) -> str:
    s = json.dumps(args or {}, ensure_ascii=False)
    return s[:120] + ("…" if len(s) > 120 else "")


def _chunk(cid, created, model, delta: Dict[str, Any], finish: Optional[str] = None) -> str:
    payload = {"id": cid, "object": "chat.completion.chunk", "created": created, "model": model,
               "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]}
    return f"data: {json.dumps(payload, ensure_ascii=False)}\n\n"


def _completion(cid, created, model, content, pt, ct, cached: Optional[int] = None) -> Dict[str, Any]:
    usage = {"prompt_tokens": pt, "completion_tokens": ct, "total_tokens": pt + ct}
    if cached is not None:       # OpenAI / vLLM shape; Claude Code shows cache read apart from input
        usage["prompt_tokens_details"] = {"cached_tokens": int(cached)}
    return {"id": cid, "object": "chat.completion", "created": created, "model": model,
            "choices": [{"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}],
            "usage": usage}


# ------------------------------------------------------------------ harness endpoints
async def events(req: Request):
    sid = req.path_params["session_id"]
    if not _valid_session_id(sid):
        return _bad_session_id()
    if not _owner_ok(req, sid):
        return _forbidden()

    async def gen():
        yield sse_format({"type": "hello", "session": sid, "ts": time.time()})
        async for ev in bus.subscribe(sid, replay=True):
            yield sse_format(ev)
    return StreamingResponse(gen(), media_type="text/event-stream", headers={"Cache-Control": "no-cache"})


async def approve(req: Request):
    body = await req.json()
    rid = body.get("request_id")
    if "answer" in body:
        val = body.get("answer")                     # ask_user text; for a confirm only an explicit yes approves
    else:
        a = body.get("approved")
        val = a if isinstance(a, bool) else str(a).strip().lower() in ("1", "true", "yes")
    # with session_id the answer must come from the chat that asked (its subagents count); F22
    sid = body.get("session_id") or req.headers.get("x-session")
    if sid is not None and not (_valid_session_id(sid) and _owner_ok(req, sid, body)):
        return _forbidden()
    ok = gate.resolve(rid, val, session_id=sid if isinstance(sid, str) else None)
    return JSONResponse({"ok": ok})


async def ingest(req: Request):
    form = await req.form()
    up = form.get("file")
    scope = form.get("scope") or req.headers.get("x-user") or "local"
    session_id = form.get("session_id") or "ingest"
    if not _valid_session_id(session_id):
        return _bad_session_id()
    force = str(form.get("force_vlm", "")).lower() in ("1", "true")
    if up is None:
        return JSONResponse({"error": "file missing"}, status_code=400)
    if scope in settings().gates.protected_scopes:      # the syllabus is loaded with scripts/ingest_folder.py only
        return JSONResponse({"error": f"scope '{scope}' cannot be written through the API"}, status_code=403)
    tmp = Path(settings().paths.uploads_dir) / "incoming"
    tmp.mkdir(parents=True, exist_ok=True)
    dst = tmp / (uuid.uuid4().hex[:6] + "_" + Path(up.filename).name)
    with open(dst, "wb") as f:
        f.write(await up.read())
    try:
        m = await Ingestor(index=_index).ingest(dst, scope, session_id, force_vlm=force)
    except UnsupportedFormat as e:                      # a type nothing here can read: the user's file, not a server fault
        return JSONResponse({"error": str(e)}, status_code=415)
    return JSONResponse(m)


def _manifest(h: str) -> Optional[Dict[str, Any]]:
    if not isinstance(h, str) or not re.fullmatch(r"[0-9a-f]{16}", h):     # a content hash, never a path
        return None
    p = Path(settings().paths.uploads_dir) / h / "manifest.json"
    return json.loads(p.read_text()) if p.exists() else None


async def docs(req: Request):
    scope = req.query_params.get("scope", "local")
    return JSONResponse({"scope": scope, "documents": [{"doc": d, "chunks": n} for d, n in _index.list_documents(scope)]})


async def search(req: Request):
    scope = req.query_params.get("scope", "local")
    q = req.query_params.get("q", "")
    k = int(req.query_params.get("k", "8"))
    return JSONResponse({"hits": _index.search(scope, q, k=k)})


async def verdict(req: Request):
    body = await req.json()
    v = Verdict()
    key = body.get("answer_key") or extract_key(body.get("user_text", ""))
    r = await v.run(body.get("question", ""), body.get("options", []), body.get("user_text", ""), key,
                    n_samples=int(body.get("n_samples", 3)), explain=bool(body.get("explain", True)))
    return JSONResponse({k: getattr(r, k) for k in ("answer", "confidence", "votes", "probs", "user_claim", "user_claim_supported",
                                                     "answer_key", "key_matches", "explanation", "decider")})


async def tasks(req: Request):
    if req.method == "GET":
        return JSONResponse({"jobs": _queue.list()})
    body = await req.json()
    kind = body.get("kind", "agent_task")
    payload = body.get("payload", {}) if isinstance(body.get("payload", {}), dict) else {}
    if kind not in _queue.handlers:
        return JSONResponse({"error": f"unknown job kind {kind!r}"}, status_code=400)
    if kind == "ingest":
        # 2026-11-07 (audit F22): a job payload named any file on the disk and the index then served its text through
        # /search; only files already uploaded (the uploads folder) may be indexed this way
        f = Path(str(payload.get("file", ""))).resolve()
        if not f.is_relative_to(Path(settings().paths.uploads_dir).resolve()):
            return JSONResponse({"error": "ingest jobs may only name files under the uploads folder"}, status_code=400)
    payload.setdefault("user", _user_of(req, body))
    jid = _queue.add(kind, payload, body.get("run_at"), body.get("every_s"), owner=_user_of(req, body))
    return JSONResponse({"id": jid})


async def task_cancel(req: Request):
    return JSONResponse({"ok": _queue.cancel(req.path_params["job_id"])})


async def sessions(req: Request):
    out = []
    for p in Trajectory.list_sessions()[:100]:
        try:
            s = summarize_session(str(p))
            s["id"] = p.stem
            out.append(s)
        except Exception:
            continue
    return JSONResponse({"sessions": out})


async def session_rewind(req: Request):
    """Claude Code /rewind (code.claude.com/docs/en/checkpointing): restore the workspace files and/or the conversation
    to before user message N (1-based) of this session. Body: {"user_turn": N, "files": true, "conversation": true,
    "user": .., "workspace": ..}. Files come from the checkpoint commit made before message N (git, so changes made by
    bash are covered too); the conversation is cut by Orchestrator.rewind(N) when the harness has it."""
    sid = req.path_params["session_id"]
    if not _valid_session_id(sid):
        return _bad_session_id()
    try:
        body = await req.json()
    except Exception:
        body = {}
    try:
        turn = int(body.get("user_turn"))
    except (TypeError, ValueError):
        return JSONResponse({"error": "user_turn (1-based number of a user message) is required"}, status_code=400)
    if turn < 1:
        return JSONResponse({"error": "user_turn starts at 1"}, status_code=400)
    t = _run_tasks.get(sid)
    if t and not t.done():
        return JSONResponse({"error": "a run is in progress in this session; stop it first"}, status_code=409)
    user = _user_of(req, body)
    ws = Workspace(user, body.get("workspace", "default"))
    out: Dict[str, Any] = {"session_id": sid, "user_turn": turn}
    if body.get("files", True) is not False:
        out["files"] = ws.rewind_files(sid, turn)
    if body.get("conversation", True) is not False:
        orch = _sessions.get(sid)
        try:
            if orch is None:
                orch = Orchestrator(workdir=str(ws.path), effort=body.get("effort", "standard"), llm=VLLMClient(),
                                    tools=default_registry, tool_allowlist=AGENT_TOOLS, skills=_skills,
                                    session_id=sid, user=user, approvals=gate)
                if orch.load_state():
                    _sessions[sid] = orch
        except SandboxUnavailable as e:
            return JSONResponse({"error": {"message": f"sandbox unavailable (fail-closed): {e}", "type": "sandbox_unavailable"}}, status_code=503)
        except SessionStateError as e:
            return JSONResponse({"error": {"message": str(e), "type": "session_state_unreadable", "session_id": sid}}, status_code=409)
        fn = getattr(orch, "rewind", None)
        if fn is None:
            out["conversation"] = {"ok": False, "error": "this harness cannot rewind the conversation (no Orchestrator.rewind)"}
        else:
            try:
                r = fn(turn - 1)           # API: 1-based user message; Orchestrator.rewind: 0-based
                if asyncio.iscoroutine(r) or isinstance(r, asyncio.Future):
                    r = await r
                out["conversation"] = r if isinstance(r, dict) else {"ok": r is not False, "result": r}
            except Exception as e:
                out["conversation"] = {"ok": False, "error": f"{type(e).__name__}: {e}"}
    done = [k for k in ("files", "conversation") if isinstance(out.get(k), dict) and out[k].get("ok")]
    if done:
        ws.mark_rewind(sid, turn)          # the next message of this session is number `turn` again
    out["ok"] = bool(done)
    return JSONResponse(out, status_code=200 if done else 409)


async def session_cancel(req: Request):
    """ARCNAVE-UI: stop the running agent task of a session (the UI's Stop button)."""
    sid = req.path_params["session_id"]
    if not _owner_ok(req, sid):
        return _forbidden()
    t = _run_tasks.get(sid)
    if t and not t.done():
        gate.cancel_session(sid)                 # a waiting approval ends with the run (F07)
        t.cancel()
        return JSONResponse({"ok": True})
    return JSONResponse({"ok": False})


async def session_send_now(req: Request):
    """ARCNAVE-DESKTOP: "Send now" on a queued message (Claude desktop): the running loop takes its queued messages at
    once instead of after the current step (Orchestrator.send_now). ok false when nothing is queued or no run is going."""
    sid = req.path_params["session_id"]
    t, orch = _run_tasks.get(sid), _sessions.get(sid)
    ok = bool(t and not t.done() and orch is not None and orch.send_now())
    return JSONResponse({"ok": ok})


async def session_detail(req: Request):
    sid = req.path_params["session_id"]
    if not _valid_session_id(sid):
        return _bad_session_id()
    if not _owner_ok(req, sid):
        return _forbidden()
    p = Path(settings().paths.trajectories_dir) / f"{sid}.jsonl"
    if not p.exists():
        return JSONResponse({"error": "not found"}, status_code=404)
    return JSONResponse({"id": sid, "records": list(Trajectory.read(str(p)))})


async def memory_get(req: Request):
    user = req.query_params.get("user", "local")
    return PlainTextResponse(Memory(user).inject_text())


async def memory_post(req: Request):
    body = await req.json()
    m = Memory(body.get("user", "local"))
    if body.get("forget"):
        return JSONResponse({"removed": m.forget(body["forget"])})
    m.remember(body.get("fact", ""), bool(body.get("user_claim", True)))
    return JSONResponse({"ok": True})


async def pii_check(req: Request):
    body = await req.json()
    r = scan_pii(body.get("text", ""))
    return JSONResponse({"found": r.found, "redacted": r.redacted, "blocked": r.blocked})


async def health(req: Request):
    llm = VLLMClient()
    ok = await asyncio.to_thread(llm.healthy)
    # the sandbox self-test spawns a shell and Python; the app polls /health every few seconds, so the result is kept
    # for HEALTH_TTL_S (audit 2026-11-07 F30: health is a liveness check, not a self-test on every poll)
    if time.time() - float(_health_cache.get("t", 0)) > HEALTH_TTL_S:
        sb = "unknown"
        try:
            from .sandbox import Sandbox
            s = Sandbox(str(Path(settings().paths.data_dir) / "_probe"))
            await asyncio.to_thread(s.self_test)
            sb = s.reason
        except Exception as e:
            sb = f"error: {e}"
        _health_cache.update({"t": time.time(), "sandbox": sb})
    sb = _health_cache.get("sandbox", "unknown")
    return JSONResponse({"ok": ok, "llm": settings().llm.base_url, "model": settings().llm.model, "sandbox": sb,
                         "skills": _skills.names(), "sessions": len(_sessions), "offline_mode": settings().offline_mode})


async def ui_index(req: Request):
    f = UI_DIR / "index.html"
    return HTMLResponse(f.read_text(encoding="utf-8")) if f.exists() else PlainTextResponse("UI not built")


# ------------------------------------------------------------------ queue handlers
async def _h_agent_task(payload: Dict[str, Any]) -> Dict[str, Any]:
    user = payload.get("user", "scheduler")
    ws = Workspace(user, payload.get("workspace", "default"))
    sid = "job-" + uuid.uuid4().hex[:8]
    # nobody watches a scheduled job, so an action that needs approval is denied instead of waiting forever (audit
    # 2026-11-07 F23; approvals.py "deny_all: headless default when nobody can answer")
    from .approvals import ApprovalGate
    orch = Orchestrator(workdir=str(ws.path), effort=payload.get("effort", "standard"), llm=VLLMClient(),
                        tools=default_registry, tool_allowlist=AGENT_TOOLS, skills=_skills,
                        session_id=sid, user=user, approvals=ApprovalGate("deny_all"))
    r = await orch.run(payload.get("task", ""))
    orch.close()
    ws.commit(f"job {sid}")
    return {"session": sid, "final": r.final[:2000], "steps": r.steps, "files": r.files}


async def _h_ingest(payload: Dict[str, Any]) -> Dict[str, Any]:
    return await Ingestor(index=_index).ingest(Path(payload["file"]), payload.get("scope", "local"))


async def _h_consolidate(payload: Dict[str, Any]) -> Dict[str, Any]:
    return {"memory": await Memory(payload.get("user", "local")).consolidate()}


for kind, h in [("agent_task", _h_agent_task), ("ingest", _h_ingest), ("consolidate_memory", _h_consolidate)]:
    _queue.register(kind, h)


import contextlib


@contextlib.asynccontextmanager
async def lifespan(app):
    settings().ensure_dirs()
    task = None
    if os.environ.get("ARCNAVE_RUN_QUEUE", "1") == "1":
        task = asyncio.create_task(_queue.run_forever())
    yield
    _queue.stop()
    if task:
        task.cancel()


routes = [
    Route("/v1/models", models),
    Route("/v1/chat/completions", chat_completions, methods=["POST"]),
    Route("/events/{session_id}", events),
    Route("/approve", approve, methods=["POST"]),
    Route("/ingest", ingest, methods=["POST"]),
    Route("/docs", docs),
    Route("/search", search),
    Route("/verdict", verdict, methods=["POST"]),
    Route("/tasks", tasks, methods=["GET", "POST"]),
    Route("/tasks/{job_id}/cancel", task_cancel, methods=["POST"]),
    Route("/sessions", sessions),
    Route("/sessions/{session_id}/cancel", session_cancel, methods=["POST"]),
    Route("/sessions/{session_id}/send_now", session_send_now, methods=["POST"]),
    Route("/sessions/{session_id}/rewind", session_rewind, methods=["POST"]),
    Route("/sessions/{session_id}", session_detail),
    Route("/memory", memory_get),
    Route("/memory", memory_post, methods=["POST"]),
    Route("/pii", pii_check, methods=["POST"]),
    Route("/health", health),
    Route("/", ui_index),
]
if UI_DIR.exists():
    routes.append(Mount("/static", StaticFiles(directory=str(UI_DIR)), name="static"))

class _TokenGate:
    """With settings.api_token set, every route except /health needs it (Authorization: Bearer <token> or
    X-Api-Token). Unset keeps the API open, as before, for local clients (LibreChat, the TB and ARC adapters)."""

    def __init__(self, app):
        self.app = app

    async def __call__(self, scope, receive, send):
        tok = settings().api_token
        if tok and scope["type"] == "http" and scope.get("path") != "/health":
            h = {k.decode().lower(): v.decode() for k, v in scope.get("headers") or []}
            got = h.get("x-api-token") or h.get("authorization", "").removeprefix("Bearer ").strip()
            if not hmac.compare_digest(got.encode(), tok.encode()):
                await JSONResponse({"error": "unauthorized"}, status_code=401)(scope, receive, send)
                return
        await self.app(scope, receive, send)


app = _TokenGate(Starlette(routes=routes, lifespan=lifespan))


def main():
    import uvicorn
    s = settings()
    if s.host not in ("127.0.0.1", "localhost", "::1") and not s.api_token:
        # 2026-11-07 (audit F22; Agent SDK secure deployment: never expose an unauthenticated agent endpoint): a
        # harness reachable from other machines needs ARCNAVE_API_TOKEN
        raise SystemExit(f"refusing to listen on {s.host} without ARCNAVE_API_TOKEN (set it, or use host 127.0.0.1)")
    uvicorn.run("harness.api:app", host=s.host, port=s.port, log_level="info")


if __name__ == "__main__":
    main()
