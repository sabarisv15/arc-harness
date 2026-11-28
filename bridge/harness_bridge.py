"""Arcnave harness bridge: the UI API of docs/16-harness-ui-contract.md on top of the REAL harness (fixes-v1).

Runs next to the harness on the VM (Linux, bwrap sandbox). It does not change how the agent works:
  * every message goes through arcnave.safety.screen_input first (CLAUDE.md "Screen first"); blocked -> fixed reply,
    no harness call;
  * the answer comes from the harness's own OpenAI endpoint (POST /v1/chat/completions, model arcnave,
    stream=true, one harness session per chat, one workspace per chat);
  * the timeline comes from the harness's own event bus (GET /events/{session}): plan, tool_start/tool_end, reasoning,
    content, hook, compaction, approvals, llm usage, final, receipt. The bridge only renames them to the UI events.
What the bridge adds around the harness: sign-in, chat list and history (JSON files), titles (one short call to the
model, thinking off), memory editing (the harness's MEMORY.md), file listing/preview (the chat's workspace), feedback.

  BRIDGE_HARNESS_URL  harness API          [http://127.0.0.1:8900]
  BRIDGE_HARNESS_TOKEN  the harness's ARCNAVE_API_TOKEN, sent on every harness call  [""]
  BRIDGE_LLM_URL      vLLM (chat titles)  [http://127.0.0.1:8000/v1]   BRIDGE_LLM_MODEL [served model]

Every message goes to the harness, which offers all its tools on every model call; the model decides whether it
needs them (as Claude Code and ChatGPT do). The chat shows a file for download only when the answer names it.
  ARCNAVE_DATA_DIR    the harness data dir (workspaces/, memory/)       [~/arcnave-ui/data]
  BRIDGE_DATA         bridge state (chats, feedback)                     [~/arcnave-ui/bridge-data]
  BRIDGE_WEB          the web/ folder (UI at /harness/)                  [<repo>/web]
  BRIDGE_SAFETY_PATH  folder that holds arcnave/safety                   [<repo>/src]
  BRIDGE_USER / BRIDGE_PASSWORD  the one test login (same test values as scripts/harness_mock.py by default)

  python harness_bridge.py [port]      (binds 127.0.0.1 only; reach it through an SSH/IAP tunnel)
"""

from __future__ import annotations

import asyncio
import contextlib
import hashlib
import json
import os
import re
from urllib.parse import urlparse
import secrets
import sys
import time
import uuid
from pathlib import Path
from urllib.parse import quote, unquote

import httpx
import uvicorn
from fastapi import FastAPI, Request
from fastapi.responses import JSONResponse, RedirectResponse, Response, StreamingResponse
from fastapi.staticfiles import StaticFiles

HERE = Path(__file__).resolve().parent
# 2026-11-20 (profiled: each httpx.AsyncClient(verify=SSL_CTX, ) built a new SSL context, load_verify_locations 0.38-0.53 s, on the
# event loop; two per message held run.started and the title back ~0.7 s and more, and /api/health every 5 s did it
# again). httpx docs (SSL / Clients): an ssl.SSLContext can be passed as verify= and reused; httpx.create_ssl_context()
# is the same default httpx builds per client (certifi bundle). Built once here, shared by every client below.
SSL_CTX = httpx.create_ssl_context()
HARNESS = os.environ.get("BRIDGE_HARNESS_URL", "http://127.0.0.1:8900").rstrip("/")
_TOKEN = os.environ.get("BRIDGE_HARNESS_TOKEN", "")
HHEAD = {"Authorization": f"Bearer {_TOKEN}"} if _TOKEN else {}      # on every harness call
LLM_URL = os.environ.get("BRIDGE_LLM_URL", "http://127.0.0.1:8000/v1").rstrip("/")
# unset = the model vLLM serves now (/v1/models), so a model switch does not break chat titles (2026-10-29: the server
# moved to qwen3.6-27b while this default still named qwen3.8-27b)
LLM_MODEL = os.environ.get("BRIDGE_LLM_MODEL", "")
# 2026-11-12: a model server behind an API-key proxy (the VM's Caddy HTTPS link): the key comes from this file (the
# harness reads the same file through llm.api_key_file); unset or missing = no header (vLLM through the tunnel)
_kf = Path(os.environ.get("BRIDGE_LLM_KEY_FILE", "") or os.devnull).expanduser()
LHEAD = ({"Authorization": f"Bearer {_kf.read_text(encoding='utf-8').strip()}"}
         if os.environ.get("BRIDGE_LLM_KEY_FILE") and _kf.is_file() else {})
_served_model = ""


async def title_model(c: httpx.AsyncClient) -> str:
    global _served_model
    if LLM_MODEL:
        return LLM_MODEL
    # 2026-11-12: the harness's own model first (its /health names it). A hosted API lists many models and the first one
    # is not ours: on Model Studio /models[0] was kimi-k3.1-pro, so titles went to another (billed) model. vLLM lists
    # only the served model, so /models stays the fallback.
    if not _served_model:
        with contextlib.suppress(Exception):
            _served_model = (await c.get(f"{HARNESS}/health", timeout=10)).json().get("model") or ""
    if not _served_model:
        with contextlib.suppress(Exception):
            _served_model = (await c.get(f"{LLM_URL}/models", headers=LHEAD)).json()["data"][0]["id"]
    return _served_model or "qwen3.6-27b"
HDATA = Path(os.environ.get("ARCNAVE_DATA_DIR", "~/arcnave-ui/data")).expanduser()
DATA = Path(os.environ.get("BRIDGE_DATA", "~/arcnave-ui/bridge-data")).expanduser()
WEB = Path(os.environ.get("BRIDGE_WEB", str(HERE.parent / "web"))).expanduser()
LOGIN = os.environ.get("BRIDGE_USER", "owner")
# ARCNAVE 2026-11-25 (security audit, hardening): no fixed default password. The desktop app passes a random one per
# launch (apps/desktop/local.cjs); a bridge started by hand gets a random one too, printed once on stderr, as Jupyter
# does with its launch token (OWASP ASVS: no default credentials). Was "arcnave-test".
PASSWORD = os.environ.get("BRIDGE_PASSWORD") or ""
if not PASSWORD:
    PASSWORD = secrets.token_urlsafe(18)
    print(f"harness_bridge: BRIDGE_PASSWORD not set; this run's password for user {os.environ.get('BRIDGE_USER', 'owner')!r}: {PASSWORD}",
          file=sys.stderr, flush=True)
def _huser(login: str) -> str:
    """The harness's folder name for a user (harness/memory.py _safe): only dots -> "x", a leading dot -> "_"."""
    out = re.sub(r"[^A-Za-z0-9_.-]", "_", login)[:64]
    if not out.strip("."):
        return "x"
    return "_" + out[1:] if out.startswith(".") else out


HUSER = _huser(LOGIN)                                          # the harness's user folder name (memory, workspaces)
# 2026-11-25 owner ("agent ku bathila models and efforts vei"): the composer's effort menu Low / Medium / High / Max
# sends quick / think / deep / max (the stored mode names stay, so old chats still load)
EFFORT = {"quick": "light", "think": "standard", "deep": "high", "max": "ultra"}
# The reply format (chat answer in the user's language, LaTeX, a closing "Files:" line naming only the deliverables)
# is in the harness system prompt's <final_answer> section since 2026-10-28; the bridge no longer adds a note to
# every message pretending to be the user. FILES_LINE still reads that closing line.
FILES_LINE = re.compile(r"(?im)^[\s*_>`-]*files?\s*(?:made)?\s*[:\-][*_\s]*(.+)$")
TERMINAL = {"run.completed", "run.cancelled", "run.blocked", "error"}

sys.path.insert(0, str(Path(os.environ.get("BRIDGE_SAFETY_PATH", str(HERE.parent / "src"))).expanduser()))
from arcnave.safety import reply_text, screen_input, sensitive_footer  # noqa: E402  (fail closed: no screen, no start)

USER = {"id": "u1", "login": LOGIN, "name": LOGIN.capitalize(), "role": "admin"}
SESSIONS: dict[str, dict] = {}
THREADS: dict[str, dict] = {}
RUNS: dict[str, "Run"] = {}
UPLOADS: dict[str, dict] = {}


def now() -> float:
    return time.time()


def new_id(prefix: str) -> str:
    return prefix + uuid.uuid4().hex[:10]


def err(status: int, code: str, message: str, retryable: bool = False) -> JSONResponse:
    return JSONResponse({"event": "error", "code": code, "message": message, "retryable": retryable, "status": status},
                        status_code=status)


# ------------------------------------------------------------------ storage (one JSON file per chat)

def tpath(tid: str) -> Path:
    return DATA / "threads" / f"{tid}.json"


def save(t: dict) -> None:
    p = tpath(t["id"])
    p.parent.mkdir(parents=True, exist_ok=True)
    keep = {k: v for k, v in t.items() if k != "running_run"}
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(keep, ensure_ascii=False), encoding="utf-8")
    tmp.replace(p)


def read_run_file(rp: Path) -> dict | None:
    """A running run's timeline as Run.persist left it: {"thread", "mode", "web", "events"}. runs/<id>.jsonl holds a
    header line and then one event per line; a last line cut off by the crash is skipped, and an event written twice
    (a flush that failed half way and was repeated) is kept once. runs/<id>.json is the older single-JSON form."""
    try:
        if rp.suffix == ".json":
            r = json.loads(rp.read_text(encoding="utf-8"))
            return r if isinstance(r, dict) else None
        head, events, seen = {}, [], set()
        for line in rp.read_text(encoding="utf-8").splitlines():
            try:
                d = json.loads(line)
            except ValueError:
                continue
            if not isinstance(d, dict):
                continue
            if d.get("run_header"):
                head = d
            elif d.get("seq") not in seen:
                seen.add(d.get("seq"))
                events.append(d)
        return {"thread": head.get("thread"), "mode": head.get("mode"), "web": head.get("web"), "events": events}
    except Exception:
        return None


def load_all() -> None:
    for p in sorted((DATA / "threads").glob("*.json")):
        try:
            t = json.loads(p.read_text(encoding="utf-8"))
        except Exception:
            continue
        t["running_run"] = None
        # a run cut off by a restart left a question without an answer: say so (contract error RUN_LOST). Its steps,
        # saved while it ran (Run.persist), stay with the thread so the user can see how far it got (audit F07).
        if t["messages"] and t["messages"][-1]["role"] == "user":
            partial = ""
            for rp in sorted((DATA / "runs").glob("r_*.json*")) if (DATA / "runs").exists() else []:
                r = read_run_file(rp)
                if r is None:
                    continue
                if r.get("thread") == t["id"]:
                    rid = rp.stem
                    t["runs"][rid] = {"status": "lost", "mode": r.get("mode"), "web": r.get("web"), "events": r.get("events") or []}
                    partial = "".join(e.get("text", "") for e in r.get("events") or [] if e.get("event") == "answer.delta")
                    with contextlib.suppress(Exception):
                        rp.unlink()
            t["messages"].append({"id": new_id("m_"), "role": "assistant", "created_at": now(), "stopped": True,
                                  "text": (partial + "\n\n" if partial.strip() else "") +
                                          "(This answer was lost: the server restarted while it was running. Send the "
                                          "message again.)", "error": "RUN_LOST"})
            save(t)
        THREADS[t["id"]] = t
    with contextlib.suppress(Exception):
        UPLOADS.update(json.loads((DATA / "uploads.json").read_text(encoding="utf-8")))
    load_projects()
    load_sessions()


SESSION_DAYS = 30                                   # = the arc_session cookie's max_age


def load_sessions() -> None:
    """ARCNAVE-DESKTOP: sign-ins survive a restart. The app starts a new bridge on every launch, and sessions kept only
    in memory made the owner sign in each time. Only SHA-256 hashes of the tokens are stored (never the tokens), and a
    session ends with its cookie (30 days) or at sign-out."""
    with contextlib.suppress(Exception):
        old = time.time() - SESSION_DAYS * 86400
        saved = json.loads((DATA / "sessions.json").read_text(encoding="utf-8"))
        SESSIONS.update({h: s for h, s in saved.items() if s.get("created", 0) > old})


def save_sessions() -> None:
    p = DATA / "sessions.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(SESSIONS), encoding="utf-8")
    tmp.replace(p)


PROJECTS: dict[str, dict] = {}


def load_projects() -> None:
    with contextlib.suppress(Exception):
        PROJECTS.update(json.loads((DATA / "projects.json").read_text(encoding="utf-8")))


def save_projects() -> None:
    """ARCNAVE-DESKTOP: Claude Projects (support.claude.com "What are projects?"): a name, instructions that apply to
    every chat in the project, and knowledge; here the knowledge is an optional local folder the project's chats work in."""
    pth = DATA / "projects.json"
    pth.parent.mkdir(parents=True, exist_ok=True)
    tmp = pth.with_suffix(".tmp")
    tmp.write_text(json.dumps(PROJECTS, ensure_ascii=False, indent=1), encoding="utf-8")
    tmp.replace(pth)


def project_row(pr: dict) -> dict:
    return {k: pr.get(k) for k in ("id", "name", "instructions", "folder", "created_at", "updated_at")}


def save_uploads() -> None:
    """Uploaded files stay attachable after a restart (the harness keeps their parsed pages by content hash)."""
    p = DATA / "uploads.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(UPLOADS, ensure_ascii=False), encoding="utf-8")
    tmp.replace(p)


def new_thread(folder: str | None = None) -> dict:
    """folder: ARCNAVE-DESKTOP, the local folder a desktop-app chat works in (fixed when the chat is made). The harness
    works in it directly (native backend); None = the chat's own workspace."""
    t = {"id": new_id("t_"), "title": "New chat", "created_at": now(), "updated_at": now(), "pinned": False,
         "project": "default", "folder": folder, "deleted": False, "messages": [], "runs": {}, "gen": 0,
         "started_sessions": [], "running_run": None, "made": {}}
    THREADS[t["id"]] = t
    save(t)
    return t


def get_thread(tid: str) -> dict | None:
    t = THREADS.get(tid)
    return t if t and not t["deleted"] else None


def workspace(tid: str) -> Path:
    t = THREADS.get(tid)
    if t and t.get("folder"):
        return Path(t["folder"])                 # ARCNAVE-DESKTOP: the user's own folder
    return HDATA / "workspaces" / HUSER / tid


SKIP_DIRS = {".git", "node_modules", "__pycache__", ".venv", "venv", "$RECYCLE.BIN", "System Volume Information"}


def snapshot(tid: str) -> dict[str, tuple[float, int]]:
    root = workspace(tid)
    out: dict[str, tuple[float, int]] = {}
    if not root.exists():
        return out
    folder = bool((THREADS.get(tid) or {}).get("folder"))
    # a user's folder can be big: walk it without hidden or dependency folders, at most 50,000 files
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if not d.startswith(".") and d not in SKIP_DIRS
                       and not (d == "docs" and not folder and Path(dirpath) == root)]
        for fn in filenames:
            if fn.startswith("."):
                continue
            p = Path(dirpath) / fn
            try:
                st = p.stat()
            except OSError:
                continue
            out[p.relative_to(root).as_posix()] = (st.st_mtime, st.st_size)
            if len(out) >= 50000:
                return out
    return out


MIME = {".py": "text/x-python", ".md": "text/markdown", ".txt": "text/plain", ".csv": "text/csv", ".json": "application/json",
        ".svg": "image/svg+xml", ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".gif": "image/gif",
        ".webp": "image/webp", ".mp4": "video/mp4", ".webm": "video/webm", ".pdf": "application/pdf", ".html": "text/html", ".sh": "text/x-sh", ".js": "text/javascript",
        ".docx": "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ".xlsx": "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ".pptx": "application/vnd.openxmlformats-officedocument.presentationml.presentation"}


def mime_of(path: str) -> str:
    return MIME.get(Path(path).suffix.lower(), "application/octet-stream")


# ------------------------------------------------------------------ step titles (harness tool -> words)

def _base(p: str) -> str:
    return Path(str(p or "")).name or str(p or "")


def question_options(options: list, details: str) -> tuple[list[dict], str]:
    """SDK-12-30: each ask_user option as {label, description}. The harness sends the labels and puts the descriptions
    in details as "label: description" lines; those lines become the options' descriptions and leave details."""
    descs: dict[str, str] = {}
    rest = []
    labels = [str(o.get("label", "")) if isinstance(o, dict) else str(o) for o in options]
    for line in details.splitlines():
        lab, sep, d = line.partition(": ")
        if sep and lab in labels and lab not in descs:
            descs[lab] = d.strip()
        else:
            rest.append(line)
    out = []
    for o, lab in zip(options, labels):
        d = str(o.get("description") or "") if isinstance(o, dict) else ""
        out.append({"label": lab, "description": d or descs.get(lab, "")})
    return out, "\n".join(rest).strip() if descs else details


def step_title(name: str, args: dict) -> tuple[str, str]:
    a = args if isinstance(args, dict) else {}
    if name == "bash":
        cmd = str(a.get("cmd") or a.get("command") or "")
        first = cmd.strip().splitlines()[0].strip() if cmd.strip() else ""
        first = re.sub(r"^(cd \S+ && )", "", first)
        short = first if len(first) <= 48 else first[:47] + "…"
        return (f"Running {short}" if short else "Running a command"), cmd
    if name == "read":
        return f"Reading {_base(a.get('path'))}", str(a.get("path") or "")
    if name == "write":
        return f"Writing {_base(a.get('path'))}", str(a.get("path") or "")
    if name == "edit":
        return f"Editing {_base(a.get('path'))}", str(a.get("path") or "")
    if name == "grep":
        return f"Searching for “{str(a.get('pattern') or '')[:40]}”", f"{a.get('pattern', '')}  {a.get('path', '')}".strip()
    if name == "glob":
        return "Finding files", str(a.get("pattern") or "")
    if name == "view_pages":
        pages = a.get("pages") or []
        rng = f"pages {pages[0]}–{pages[-1]}" if isinstance(pages, list) and len(pages) > 1 else (f"page {pages[0]}" if pages else "pages")
        return f"Looking at {rng} of {_base(a.get('path'))}", json.dumps(a, ensure_ascii=False)[:300]
    if name == "load_skill":
        return f"Using the {a.get('name', '')} skill", str(a.get("name") or "")
    if name == "run_subagent":
        return f"Asking a {a.get('type', a.get('kind', 'helper'))} helper", str(a.get("task") or "")[:300]
    if name == "wide_research":
        return "Researching in parallel", json.dumps(a, ensure_ascii=False)[:300]
    if name == "ask_user":
        return "Asking you a question", str(a.get("question") or "")
    if name == "confirm_action":
        return "Asking for your OK", str(a.get("action") or "")
    if name == "make_picture":
        return f"Planning a picture of {str(a.get('topic') or 'the idea')[:40]}", str(a.get("plan") or "")[:600]
    if name == "memory":          # 2026-11-28 harness fixes.memory_tool (Claude Code shows "Recalled / Saved N memories")
        cmd = str(a.get("command") or "")
        what = _base(a.get("path") or a.get("old_path")) if (a.get("path") or a.get("old_path")) else "memory"
        return ("Checking memory" if cmd == "view" else "Removing a memory" if cmd == "delete" else "Updating memory"), what
    # 2026-11-22 Claude Code's other tools (harness fixes.claude_tools_only)
    if name == "TaskCreate":
        return f"Adding a task: {str(a.get('subject') or '')[:48]}", str(a.get("description") or a.get("subject") or "")[:300]
    if name in ("TaskUpdate", "TaskList", "TaskGet"):
        return "Updating the task list" if name == "TaskUpdate" else "Checking the task list", json.dumps(a, ensure_ascii=False)[:300]
    if name == "TaskStop":
        return "Stopping a background job", str(a.get("task_id") or "")
    if name == "Monitor":
        return f"Watching {str(a.get('description') or 'a command')[:48]}", str(a.get("command") or "")
    if name == "NotebookEdit":
        return f"Editing {_base(a.get('notebook_path') or a.get('path'))}", str(a.get("notebook_path") or a.get("path") or "")
    if name == "PowerShell":
        cmd = str(a.get("command") or "")
        first = cmd.strip().splitlines()[0].strip() if cmd.strip() else ""
        return f"Running {first[:47]}" if first else "Running a PowerShell command", cmd
    if name == "EnterPlanMode":
        return "Planning before making changes", ""
    if name == "ExitPlanMode":
        return "Asking for your OK on the plan", str(a.get("plan") or "")[:600]
    if name == "ListAgents":
        return "Checking the helpers", ""
    if name == "SendMessage":
        return "Asking a helper to continue", str(a.get("message") or "")[:300]
    if name == "ReportFindings":
        return "Reporting review findings", json.dumps(a, ensure_ascii=False)[:300]
    return name, json.dumps(a, ensure_ascii=False)[:300]


HOOK_TEXT = {
    "loop_guard": "Stopped repeating the same action.", "verify_cap": "Stopped re-checking the same result.",
    "budget_warn": "Running low on time; wrapping up.", "budget_stop": "Time limit reached; finishing with what it has.",
    "pushback": "Checking your claim once before answering.", "reasoning_stall": "Thinking went in circles; answering directly.",
}


# ------------------------------------------------------------------ runs

class Run:
    def __init__(self, thread: dict, mode: str, text: str, user_msg_id: str, attachments: list[str], context: str,
                 web: bool = False):
        self.id = new_id("r_")
        self.thread = thread
        self.mode = mode
        self.text = text
        self.user_msg_id = user_msg_id
        self.attachments = attachments
        self.context = context
        self.web = web                   # composer Web toggle: internet for this message (harness decides with its config)
        self.events: list[dict] = []
        self.cond = asyncio.Condition()
        self.status = "running"
        self.answer = ""
        self.task: asyncio.Task | None = None
        self.t0 = now()
        self.session = f"{thread['id']}-g{thread['gen']}"
        self.step_n = 0
        self.web_src = {}          # url -> source number, web_search hits shown as sources (premium plan B4)
        self.open_steps: dict[str, list[str]] = {}
        self.step_by_call: dict[str, str] = {}
        self.files_before: dict = {}
        self.artifacts: dict[str, dict] = {}     # files offered for download (named in the answer)
        self.changed: dict[str, int] = {}        # every file this run created or changed -> size
        # cached_tokens: input the provider served from its prompt cache; context_tokens: the last call's whole input
        # (what Claude's context meter shows). 2026-11-18 owner: "oru image ku 392K tokens en?" was the sum of every
        # call's full input, 90% of it cache hits.
        self.usage ={"prompt_tokens": 0, "completion_tokens": 0, "reasoning_tokens": 0, "cached_tokens": 0, "context_tokens": 0}
        self.pending_approvals: set[str] = set()  # request ids waiting for the user (thread list "needs_input", U04)
        self.first_token_ms = None
        self.final_text = ""
        self.stopped_by = "answer"
        self.call_text = ""          # answer text of the model call in progress
        self.ended_call = ""         # text of the call that just ended (may be narration before a tool call)
        self.hold = ""               # content held back while the plan preview call is running
        self.expect_plan = False
        self.verify: dict | None = None   # fixes-v1 completion_gate pass: {"id", "buf", "tools"}
        self.saw_receipt = asyncio.Event()
        self.saved_n = 0             # events already appended to runs/<id>.jsonl (persist)
        self.after: list[dict] = []  # messages sent during this run that the harness could not queue: run next

    async def web_sources(self, out: str) -> None:
        """2026-11-25 (UI audit B4): each web_search hit becomes a numbered source of the answer, as Perplexity lists
        every search result as a source (perplexity.ai/help-center/en/articles/20260806-understanding-source-labels).
        The tool prints '1. Title' then '   https://url  (date)' per hit (harness/src/tools/search.rs)."""
        for m in re.finditer(r"^\s*\d+\.\s+(.+)\n\s+(https?://\S+)(?:\s+\((\d{4}-\d{2}-\d{2})\))?", out, re.M):
            title, url, day = m.group(1).strip()[:200], m.group(2)[:600], m.group(3) or ""
            if url in self.web_src or len(self.web_src) >= 40:
                continue
            n = 100 + len(self.web_src) + 1          # 101.. so they never take a textbook source's [n]
            self.web_src[url] = n
            host = re.sub(r"^www\.", "", urlparse(url).netloc)
            await self.emit("source", n=n, source_id=f"web{n}", doc=title, doc_id=host, page_label=day or None,
                            pdf_page=None, snippet=host, kind="web", url=url)

    async def emit(self, _event: str, **data) -> dict:
        ev = {"event": _event, "run_id": self.id, "seq": len(self.events) + 1, "ts": now(), **data}
        self.events.append(ev)
        async with self.cond:
            self.cond.notify_all()
        # 2026-11-07 (audit F07): the run's timeline reaches disk while it runs (every 50 events and at the end), so a
        # bridge crash keeps the steps the user saw (Claude Code writes its transcript as it goes); before, events were
        # saved only in Run.run()'s finally and a crash lost the whole run
        if len(self.events) % 50 == 0 or _event in TERMINAL:
            self.persist()
        return ev

    def persist(self) -> None:
        """Append the events not yet on disk to runs/<id>.jsonl (a header line first). Before 2026-11-10 every call
        rewrote the whole event list, so a long run wrote its timeline again every 50 events (quadratic) on the event
        loop. read_run_file() reads the file back; a reloaded chat shows the same steps as before."""
        p = DATA / "runs" / f"{self.id}.jsonl"
        try:
            new = self.events[self.saved_n:]
            lines = [json.dumps(ev, ensure_ascii=False) for ev in new]
            if self.saved_n == 0:
                p.parent.mkdir(parents=True, exist_ok=True)
                lines.insert(0, json.dumps({"run_header": True, "mode": self.mode, "web": self.web,
                                            "thread": self.thread["id"]}, ensure_ascii=False))
            if lines:
                with open(p, "a", encoding="utf-8") as f:
                    f.write("\n".join(lines) + "\n")
            self.saved_n += len(new)
        except Exception:
            pass

    async def say(self, text: str) -> None:
        if not text:
            return
        if self.first_token_ms is None:
            self.first_token_ms = int((now() - self.t0) * 1000)
            await self.emit("run.status", phase="answering")
        self.answer += text
        self.call_text += text
        await self.emit("answer.delta", text=text)

    async def retract(self, text: str, narration: bool) -> None:
        if text and self.answer.endswith(text):
            self.answer = self.answer[: len(self.answer) - len(text)]
            await self.emit("answer.retract", text=text, narration=narration)

    # ---------------------------------------------------------------- harness events -> UI events
    async def on_bus(self, ev: dict) -> None:
        t = ev.get("type")
        if t == "reasoning":
            await self.emit("thinking.delta", text=ev.get("text", ""))
        elif t == "content":
            piece = ev.get("text", "")
            if self.verify is not None:       # the check's words go into its timeline step, not the answer
                self.verify["buf"] += piece
                return
            if self.expect_plan:
                self.hold += piece
                return
            if self.ended_call and not self.call_text:
                self.ended_call = ""          # a new call started writing: the previous text stays in the answer
            await self.say(piece)
        elif t == "steer":
            # a message queued during this run reached the model (UI: the "Send now" link goes away)
            await self.emit("message.delivered", text=ev.get("text", ""))
        elif t == "llm":
            for k in ("prompt_tokens", "completion_tokens", "reasoning_tokens", "cached_tokens"):
                self.usage[k] += int(ev.get(k) or 0)
            self.usage["context_tokens"] = int(ev.get("prompt_tokens") or 0) + int(ev.get("completion_tokens") or 0)
            if ev.get("context_window"):
                self.usage["context_window"] = int(ev["context_window"])
            self.ended_call, self.call_text = self.call_text, ""
            # 2026-11-18 owner ("live tokens spend ithula varanum"): the running totals after every model call, as
            # Claude Code's live line counts tokens while it works ("(12s · ↓ 3.4k tokens)") and its /context meter
            # tracks the window; before, usage reached the UI only once the run ended
            await self.emit("usage", **self.usage, live=True)
        elif t == "plan":
            self.expect_plan = False
            self.hold = ""
            text = ev.get("text", "")
            steps = [{"n": i + 1, "text": re.sub(r"^(\d+[.)]|[-*•])\s*", "", line.strip())}
                     for i, line in enumerate(l for l in text.splitlines() if l.strip())]
            await self.emit("run.status", phase="planning")
            await self.emit("plan", text=text, steps=steps)
        elif t == "tool_start":
            if self.verify is not None:
                self.verify["tools"] += 1
                if self.verify["buf"].strip():
                    await self.emit("notice", kind="narration", name="narration", text=self.verify["buf"].strip()[:600])
                self.verify["buf"] = ""
            if self.hold:
                await self.emit("notice", kind="narration", name="narration", text=self.hold.strip()[:600])
                self.hold, self.expect_plan = "", False
            if self.ended_call:
                await self.retract(self.ended_call, narration=True)
                self.ended_call = ""
            self.step_n += 1
            sid = f"s{self.step_n}"
            name = ev.get("name", "tool")
            self.open_steps.setdefault(name, []).append(sid)
            # 2026-11-19: parallel calls (4 subagents) end in any order; match each result to its call by the call id
            # (Agent SDK SDK-14-18: match tool results by tool_use_id). Before, the oldest open step of that name closed.
            if ev.get("id"):
                self.step_by_call[ev["id"]] = sid
            title, preview = step_title(name, ev.get("args") or {})
            if name == "todo_write":      # Claude Code's task list: the UI's Progress shows it and ticks items live
                todos = [{"content": str(x.get("content", ""))[:200], "status": str(x.get("status", "pending"))}
                         for x in ((ev.get("args") or {}).get("todos") or []) if isinstance(x, dict)]
                if todos:
                    await self.emit("todos", todos=todos[:30])
            await self.emit("run.status", phase="working")
            await self.emit("step.started", step_id=sid, tool=name, title=title, args_preview=preview[:600])
        elif t == "todo":             # 2026-11-22: the harness's task list as it stands (todo_write or the Task tools)
            todos = [{"content": str(x.get("content", ""))[:200], "status": str(x.get("status", "pending"))}
                     for x in (ev.get("todos") or []) if isinstance(x, dict)]
            await self.emit("todos", todos=todos[:30])
        elif t == "memory":           # 2026-11-28: the model saved, changed or removed a memory (harness memory tool)
            await self.emit("memory.updated", action=str(ev.get("action") or "added"), id=str(ev.get("path") or ""),
                            text=str(ev.get("text") or "")[:300])
        elif t == "tool_end":
            name = ev.get("name", "tool")
            ids = self.open_steps.get(name) or []
            sid = self.step_by_call.pop(ev.get("id") or "", None)
            if sid and sid in ids:
                ids.remove(sid)
            elif not sid:
                sid = ids.pop(0) if ids else f"s{self.step_n}"
            out = str(ev.get("result", ""))
            ok = not re.match(r"^\s*(\[harness\] action not executed|\[denied|\[error\]|error|Error|Traceback)", out)
            changed = await self.diff_files()
            if self.verify is not None:
                self.verify["changed"] += len(changed)
            await self.emit("step.finished", step_id=sid, ok=ok, duration_s=ev.get("duration_s"), output_preview=out[:1500],
                            files_changed=changed)
            if ok and name == "web_search":
                await self.web_sources(out)
        elif t == "subagent_start":
            # 2026-11-19 owner: Claude's agent view (each running agent, what it does now, a Stop for each)
            await self.emit("agent.started", agent=ev.get("agent", ""), kind=ev.get("kind", "general"),
                            task=str(ev.get("task", ""))[:400], output_file=ev.get("output_file", ""),
                            description=str(ev.get("description", ""))[:80])
        elif t == "subagent_step":
            phase = ev.get("phase", "")
            data = {"agent": ev.get("agent", ""), "phase": phase, "tools": ev.get("tools", 0), "tokens": ev.get("tokens", 0)}
            if phase == "tool":
                data["title"] = step_title(ev.get("name", "tool"), ev.get("args") or {})[0]
            await self.emit("agent.activity", **data)
        elif t == "subagent_end":
            await self.emit("agent.finished", agent=ev.get("agent", ""), status=ev.get("status", "done"), steps=ev.get("steps", 0))
        elif t == "hook":
            name = ev.get("name", "")
            if name == "completion_gate" and self.verify is None:
                self.ended_call = ""          # the text so far is the answer; the check runs next
                self.step_n += 1
                self.verify = {"id": f"s{self.step_n}", "buf": "", "tools": 0, "changed": 0, "t": now()}
                await self.emit("step.started", step_id=self.verify["id"], tool="verify",
                                title="Checking the work against your request", args_preview="")
            elif name in HOOK_TEXT:           # other harness notes (budget %, gate texts) are internal
                await self.emit("notice", kind="hook", name=name, text=HOOK_TEXT[name])
        elif t == "retrying":                 # 2026-11-06: Claude Code shows "Retrying in Ns · attempt x/y" (errors page)
            await self.emit("notice", kind="hook", name="retrying",
                            text=f"The model did not answer; retrying in {ev.get('wait_s', 0)} s (attempt {ev.get('attempt', 1)}"
                                 f" of {ev.get('of', 1)}).")
        elif t == "compaction_started":
            # W039-20: tell the user when compaction starts (and, with "compaction" below, when it completes)
            await self.emit("notice", kind="compaction", name="compaction_started", text="Summarising older steps…")
        elif t == "compaction":
            await self.emit("notice", kind="compaction", name="compaction", text="Older steps were summarised to save room.")
        elif t == "tool_blocked":
            # W007-28: a call refused by a permission rule, a hook or the user is shown as not run (not as failed)
            self.step_n += 1
            sid = f"s{self.step_n}"
            name = ev.get("name", "tool")
            title, preview = step_title(name, ev.get("args") or {})
            by = str(ev.get("by") or "")
            why = {"rule": "a permission rule", "hook": "a hook", "user": "you", "mode": "the permission mode"}.get(by, "a check")
            await self.emit("step.started", step_id=sid, tool=name, title=title, args_preview=preview[:600])
            await self.emit("step.finished", step_id=sid, ok=False, blocked=True, by=by, duration_s=0,
                            output_preview=f"Not run: refused by {why}.", files_changed=[])
        elif t == "picture_start":
            # 2026-11-07 make_picture: the picture is drawn and checked in the background while the answer streams; it
            # arrives as content under the answer. The step shows that it is coming (no app rebuild needed).
            self.step_n += 1
            self.picture_step = {"id": f"s{self.step_n}", "t": now()}
            await self.emit("step.started", step_id=self.picture_step["id"], tool="picture",
                            title="Drawing the picture and checking it", args_preview=str(ev.get("topic") or "")[:200])
        elif t == "picture_done":
            ps = getattr(self, "picture_step", None)
            if ps:
                self.picture_step = None
                probs = ev.get("problems") or []
                out = ("Checked in a browser." if not probs else "Shown with notes: " + "; ".join(probs)[:600]) \
                    if ev.get("shown") else "Could not be drawn: " + "; ".join(probs)[:600]
                await self.emit("step.finished", step_id=ps["id"], ok=bool(ev.get("shown")),
                                duration_s=round(now() - ps["t"], 1), output_preview=out, files_changed=[])
        elif t == "approval_request":
            # multi_select / header are ask_user's AskUserQuestion fields (approvals.py); they were dropped here, so a
            # multi-choice question rendered as single choice (audit 2026-11-07 F27)
            options, details = question_options(ev.get("options") or [], str(ev.get("details") or ""))
            await self.emit("approval.requested", request_id=ev.get("request_id"), kind=ev.get("kind", "confirm"),
                            action=ev.get("action", ""), details=details, options=options,
                            allow_always=bool(ev.get("allow_always")), multi_select=bool(ev.get("multi_select")),
                            header=str(ev.get("header") or ""), always_keys=list(ev.get("always_keys") or []),
                            comment_ok=bool(ev.get("comment_ok")))   # CC2-19-4: the card offers a note only then
            self.pending_approvals.add(str(ev.get("request_id") or ""))
        elif t == "approval_result":
            self.pending_approvals.discard(str(ev.get("request_id") or ""))
            data = {"answer": ev["answer"]} if "answer" in ev else {"approved": bool(ev.get("approved"))}
            if ev.get("comment"):             # CC2-19-5: the note the user attached to Yes or No
                data["comment"] = str(ev["comment"])[:2000]
            await self.emit("approval.resolved", request_id=ev.get("request_id"), auto=False, **data)
        elif t == "approval_auto":
            await self.emit("notice", kind="hook", name="auto_approval",
                            text=f"{'Allowed' if ev.get('approved') else 'Blocked'} automatically: {ev.get('action', '')}")
        elif t == "final":
            self.final_text = ev.get("text") or ""
            self.stopped_by = ev.get("stopped_by") or "answer"
            if self.hold and not self.answer:
                await self.say(self.hold)
                self.hold = ""
            await self.close_verify()
        elif t == "receipt":
            self.receipt_text = ev.get("text") or ""
            self.saw_receipt.set()

    async def close_verify(self) -> None:
        """End the check step. A check that changed files wrote a corrected answer: it replaces the draft. Read-only checks
        (listing files, viewing the image) keep the draft as the answer and show their notes inside the step."""
        v, self.verify = self.verify, None
        if v is None:
            return
        text = (v["buf"] or "").strip()
        if v["changed"] and text:
            if self.answer.strip():
                await self.retract(self.answer, narration=False)
            await self.say(text)
            out = "The check changed the work; its corrected answer is shown below."
        elif not self.answer.strip() and text:
            await self.say(text)
            out = "Checked."
        else:
            out = text or "Checked."
        await self.emit("step.finished", step_id=v["id"], ok=True, duration_s=round(now() - v["t"], 1),
                        output_preview=out[:2500], files_changed=[])

    async def diff_files(self) -> list[str]:
        """Files the run created or changed. They show inside their step (and in the Files panel); the chat offers a
        download only for the ones the answer names (offer_files), like ChatGPT, so working scripts stay out of it."""
        cur = await asyncio.to_thread(snapshot, self.thread["id"])
        changed = [p for p, v in cur.items() if self.files_before.get(p) != v]
        self.files_before = cur
        for p in changed:
            self.changed[p] = cur[p][1]
            if self.thread.get("folder"):
                self.thread.setdefault("made", {})[p] = cur[p][1]     # the Files panel of a folder chat
        return changed

    async def offer_files(self) -> None:
        """Download cards only for the files the user asked for: the answer's last "Files: ..." line (system prompt <final_answer>),
        else the file names in the user's own message. Helper scripts and data files stay in the Files panel."""
        lines = FILES_LINE.findall(self.answer)
        wanted = (lines[-1] if lines else self.text).lower()
        for p, size in self.changed.items():
            # an explainer video (render_animation) is part of the answer, like a picture: the tool tells the model
            # the chat shows it by itself and not to name it, so it is always offered (2026-11-05: two videos made
            # for a static-electricity doubt never appeared)
            if Path(p).name.lower() in wanted or Path(p).suffix.lower() in (".mp4", ".webm"):
                self.artifacts[p] = {"path": p, "size": size, "mime": mime_of(p)}
                await self.emit("artifact", path=p, size=size, mime=mime_of(p),
                                url=f"/api/threads/{self.thread['id']}/files/{p}")

    # ---------------------------------------------------------------- one run
    def model_arg(self) -> dict:
        """The composer's model picker row for this chat (the harness's `models` list); none = the harness default."""
        return {"arc_model": self.thread["model"]} if self.thread.get("model") else {}

    async def title(self) -> None:
        text = self.text
        title = ""
        try:
            # 2026-11-25: through the harness (POST /complete, thinking off) on the chat's own model; the direct call to
            # BRIDGE_LLM_URL went to the VM link, which answers nothing while the VM is off and is not the chosen model
            async with httpx.AsyncClient(verify=SSL_CTX, timeout=25) as c:
                r = await c.post(f"{HARNESS}/complete", headers=HHEAD, json={
                    **self.model_arg(), "max_tokens": 24,
                    "messages": [{"role": "system", "content": "You name chats. Read the user's message and write a title of 3 to 6 "
                                  "words that names its topic, like a file name. Never answer or explain the message. Same "
                                  "language as the message. Output the title only."},
                                 {"role": "user", "content": f'Message:\n"""\n{text[:600]}\n"""\nTitle:'}]})
                title = r.json().get("content") or ""
        except Exception:
            title = ""
        title = re.sub(r"^[\"'“”‘’#*\s]+|[\"'“”‘’.*\s]+$", "", title.strip().splitlines()[0] if title.strip() else "")[:80]
        title = re.sub(r"(?i)^title:\s*", "", title)
        if len(title.split()) > 8:
            title = " ".join(title.split()[:8])
        if not title:
            words = re.sub(r"\s+", " ", text).strip().split(" ")
            title = " ".join(words[:7])[:80] or "New chat"
        self.thread["title"] = title
        save(self.thread)
        if self.status == "running":
            await self.emit("thread.title", title=title)

    async def steer(self, text: str, attachments: list[str]) -> bool:
        """A message the user sent while this run works: posted to the same harness session, which queues it for the
        running loop's next step (harness api.py, busy session -> orch.queue_message). True when it was queued.
        False when the harness has no run going in the session at this moment: this run has not reached the harness
        yet (screening, file snapshot) or the harness finished while this run is still closing. "queue_only" makes
        the harness answer 409 then; without it the harness started a second, complete run whose answer nobody saw
        (2026-11-10). The caller then runs the message after this run. Raises when the harness says no otherwise."""
        body = {"model": "arcnave", "stream": False, "session_id": self.session, "effort": EFFORT[self.mode],
                **self.model_arg(), "workspace": self.thread["id"], "messages": [{"role": "user", "content": text}],
                "attachments": attachments, "web": self.web, "queue_only": True, "memory": mem_enabled(),
                **({"folder": self.thread["folder"]} if self.thread.get("folder") else {})}
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(connect=10, read=120, write=60, pool=10)) as c:
            r = await c.post(f"{HARNESS}/v1/chat/completions", json=body, headers={"X-User": LOGIN, **HHEAD})
        if r.status_code == 409:
            with contextlib.suppress(Exception):
                if (r.json().get("error") or {}).get("type") == "not_busy":
                    return False
        if r.status_code != 200:
            raise RuntimeError(f"harness HTTP {r.status_code}: {r.text[:200]}")
        if not (r.json().get("arcnave") or {}).get("queued"):
            raise RuntimeError("the harness did not queue the message (the run may have just ended)")
        return True

    def unseen_chat(self) -> list[dict]:
        """Direct-chat turns since the last harness turn: the harness session never saw them."""
        out = []
        for m in reversed([m for m in self.thread["messages"] if m["id"] != self.user_msg_id]):
            if m.get("route") != "chat":
                break
            out.append(m)
        return out[::-1]

    async def play(self) -> None:
        tid = self.thread["id"]
        await self.emit("run.started", thread_id=tid, run_id=self.id, user_msg_id=self.user_msg_id, mode=self.mode,
                        model=self.thread.get("model") or "")
        await self.emit("run.status", phase="screening")
        decision = screen_input(self.text)                 # before ANY model call, the title call included
        blocks = decision.blocks_model() if callable(decision.blocks_model) else decision.blocks_model
        if blocks:
            self.status = "blocked"
            self.answer = reply_text(decision)
            if self.thread["title"] == "New chat":
                self.thread["title"] = "Message not answered"
                await self.emit("thread.title", title=self.thread["title"])
            await self.emit("run.blocked", reply=self.answer, category=getattr(decision.category, "value", None) or "")
            return
        if self.thread["title"] == "New chat":
            asyncio.create_task(self.title())
        footer = sensitive_footer(decision) if decision.sensitive else ""
        await maybe_remember(self)
        # Every message goes to the harness with all its tools; the model decides whether to use them (as Claude Code
        # and ChatGPT do). The old CHAT/TASK router sent file questions to a tool-less chat route that then denied or
        # invented the data (2026-10-28).
        self.route = "agent"
        for m in self.thread["messages"]:
            if m["id"] == self.user_msg_id:
                m["route"] = self.route
        self.files_before = await asyncio.to_thread(snapshot, tid)
        first_in_session = self.session not in self.thread["started_sessions"]
        unseen = self.unseen_chat()             # direct-chat turns from older threads (before the router was removed)
        if first_in_session and self.context:
            task = self.context + self.text
        else:
            task = (context_of(unseen) + self.text) if unseen else self.text
        pr = PROJECTS.get(self.thread.get("project") or "")
        if first_in_session and pr and (pr.get("instructions") or "").strip():
            # Claude Projects: the project's instructions apply to every chat in it
            task = (f"Project instructions (set by the user for every chat in the project \"{pr['name']}\"):\n"
                    f"{pr['instructions'].strip()}\n\n" + task)
        # ARCNAVE: "/name ..." at the start of the typed text names skills to load (Claude Code user-invoked skills); sent
        # apart because older chat context may come before the text. The harness keeps only real skill names.
        skills = re.findall(r"/([a-z0-9][a-z0-9-]*)", (re.match(r"\s*(?:/[a-z0-9][a-z0-9-]*\s*)+", self.text) or [""])[0])
        body = {"model": "arcnave", "stream": True, "session_id": self.session, "effort": EFFORT[self.mode],
                **self.model_arg(), "skills": skills,
                "workspace": tid, "messages": [{"role": "user", "content": task}], "attachments": self.attachments,
                "include_reasoning": True, "web": self.web,
                # memory off: the harness injects no memory and writes no session note for this message
                "memory": mem_enabled(),
                **({"folder": self.thread["folder"]} if self.thread.get("folder") else {})}
        headers = {"X-User": LOGIN, **HHEAD}
        await self.emit("run.status", phase="reading_files" if self.attachments else "thinking")
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(connect=10, read=None, write=60, pool=10)) as c:
            started = asyncio.Event()
            bus_task = asyncio.create_task(self.follow_bus(c, started))
            opened = asyncio.create_task(started.wait())
            await asyncio.wait({opened, bus_task}, timeout=15, return_when=asyncio.FIRST_COMPLETED)
            if not started.is_set():
                opened.cancel()
                if bus_task.done() and bus_task.exception() is not None:
                    raise bus_task.exception()      # e.g. the harness refused the stream: show that cause
                bus_task.cancel()
                raise HarnessDown("The harness event stream did not open.")
            t_post = now()
            self.t_bus_min = t_post - 0.5
            if first_in_session:
                self.thread["started_sessions"].append(self.session)
            try:
                async with c.stream("POST", f"{HARNESS}/v1/chat/completions", json=body, headers=headers) as r:
                    if r.status_code != 200:
                        raw = (await r.aread()).decode("utf-8", "replace")
                        try:
                            msg = json.loads(raw)["error"]["message"]
                        except Exception:
                            msg = raw[:300]
                        code = "SANDBOX_UNAVAILABLE" if r.status_code == 503 else f"UPSTREAM_{r.status_code}"
                        raise HarnessError(code, msg)
                    async for _ in r.aiter_raw():
                        pass                        # the content is taken from the event bus; this keeps the run going
            finally:
                with contextlib.suppress(asyncio.TimeoutError):
                    await asyncio.wait_for(self.saw_receipt.wait(), 20)
                await asyncio.sleep(0.3)            # the last bus events (final, receipt) arrive just after the stream
                bus_task.cancel()
                with contextlib.suppress(BaseException):
                    await bus_task
        await self.close_verify()
        if self.stopped_by == "error":
            # 2026-11-06: the harness ends an errored run with an empty final and the cause in the receipt's first line
            # ("Run stopped by an error: ..."); it was dropped and the user read "finished without writing an answer".
            # Claude Code names the cause of a failed request (code.claude.com/docs/en/errors), so it goes to the
            # error event the UI labels; a partial answer stays in the chat (run() keeps self.answer).
            raise HarnessError(*run_error(getattr(self, "receipt_text", "")))
        if not self.answer.strip() and self.final_text:
            await self.say(self.final_text)
        if not self.answer.strip():
            await self.say("(The agent finished without writing an answer. Open the steps above to see what it did.)")
        if footer:
            await self.say("\n\n" + footer)
        await self.diff_files()
        await self.offer_files()
        await self.finish()

    async def follow_bus(self, c: httpx.AsyncClient, started: asyncio.Event) -> None:
        # 2026-11-07: X-User on every session call; without it the harness (F22 owner check) saw user "local" and gave the
        # second message of each chat 403 -> "event stream did not open" -> "model stopped answering" (bridge/harness log)
        async with c.stream("GET", f"{HARNESS}/events/{self.session}", headers={"X-User": LOGIN, **HHEAD}) as r:
            if r.status_code != 200:            # say why instead of a silent 15 s wait
                raise HarnessError(f"UPSTREAM_{r.status_code}", f"The harness refused the event stream (HTTP {r.status_code}).")
            data = []
            async for line in r.aiter_lines():
                if line.startswith("data:"):
                    data.append(line[5:].strip())
                elif line == "" and data:
                    try:
                        ev = json.loads("\n".join(data))
                    except Exception:
                        ev = None
                    data = []
                    if not ev:
                        continue
                    if ev.get("type") == "hello":
                        started.set()
                        continue
                    if ev.get("ts", 0) < getattr(self, "t_bus_min", 1e18):
                        continue                    # replayed history of earlier runs in this session
                    await self.on_bus(ev)

    async def finish(self) -> None:
        msg = {"id": new_id("m_"), "role": "assistant", "text": self.answer, "run_id": self.id, "created_at": now(),
               "route": getattr(self, "route", "agent")}
        self.thread["messages"].append(msg)
        usage = {**self.usage, "latency_s": round(now() - self.t0, 1), "first_token_ms": self.first_token_ms}
        await self.emit("usage", **usage)
        self.status = "done"
        await self.emit("run.completed", answer_msg_id=msg["id"], stopped_by=self.stopped_by, files=list(self.artifacts),
                        usage=usage, receipt={"steps": self.step_n, "tool_calls": self.step_n, "wall_s": round(now() - self.t0, 1)})

    async def run(self) -> None:
        try:
            await self.play()
        except asyncio.CancelledError:
            self.status = "cancelled"
            with contextlib.suppress(Exception):
                async with httpx.AsyncClient(verify=SSL_CTX, timeout=10) as c:
                    await c.post(f"{HARNESS}/sessions/{self.session}/cancel", headers={"X-User": LOGIN, **HHEAD})
            await self.emit("run.cancelled", answer_msg_id=None, partial=self.answer)
        except HarnessError as e:
            self.status = "error"
            await self.emit("error", code=e.code, message=e.msg, retryable=True)
        except (HarnessDown, httpx.ConnectError, httpx.RemoteProtocolError, httpx.ReadError) as e:
            self.status = "error"
            await self.emit("error", code="MODEL_DOWN", message=f"The harness is not answering ({type(e).__name__}).", retryable=True)
        except Exception as e:                                          # never leave the UI spinning
            self.status = "error"
            await self.emit("error", code="INTERNAL", message=f"{type(e).__name__}: {e}"[:300], retryable=True)
        finally:
            t = self.thread
            if not any(m.get("run_id") == self.id for m in t["messages"]):
                t["messages"].append({"id": new_id("m_"), "role": "assistant", "text": self.answer, "run_id": self.id,
                                      "created_at": now(), "stopped": self.status == "cancelled",
                                      "route": getattr(self, "route", "agent")})
            t["runs"][self.id] = {"status": self.status, "mode": self.mode, "web": self.web, "events": self.events}
            t["running_run"] = None
            t["updated_at"] = now()
            save(t)
            with contextlib.suppress(Exception):
                (DATA / "runs" / f"{self.id}.jsonl").unlink(missing_ok=True)   # the thread file holds it now
            # a finished run leaves memory after 10 minutes; its events live in the thread file (audit 2026-11-07 F05)
            asyncio.get_running_loop().call_later(600, RUNS.pop, self.id, None)
            if self.after:
                # messages sent during this run that the harness could not add to it: the first runs now as a normal
                # message, the others wait behind it
                start_followup(t, self.after[0], self.after[1:])


def start_followup(t: dict, item: dict, rest: list[dict]) -> "Run | None":
    """Start a normal run for a message that was sent while a run worked but could not join it (Run.steer False).
    item: {"text", "attachments", "user_msg_id", "mode", "web"}; its user message is in the thread already."""
    if t.get("deleted") or t.get("running_run"):
        return None
    for m in t["messages"]:
        if m["id"] == item["user_msg_id"]:
            m.pop("queued", None)
    run = Run(t, item["mode"], item["text"], item["user_msg_id"], item["attachments"], "", web=item["web"])
    run.after = list(rest)
    RUNS[run.id] = run
    t["running_run"] = run.id
    t["updated_at"] = now()
    save(t)
    run.task = asyncio.create_task(run.run())
    return run


class HarnessError(Exception):
    def __init__(self, code: str, msg: str):
        super().__init__(msg)
        self.code, self.msg = code, msg


_CONN_WORDS = ("connection", "refused", "reset", "timed out", "timeout", "unreachable", "remotedisconnected",
               "stream cut", "name or service", "getaddrinfo")


def run_error(receipt: str) -> tuple[str, str]:
    """(code, message) for a run the harness ended with stopped_by="error": the cause from the receipt's first line, in
    words the user can act on. A lost connection to the model (tunnel or VM down) is MODEL_DOWN, which the UI labels."""
    first = (receipt or "").strip().splitlines()[0] if (receipt or "").strip() else ""
    cause = first.split(":", 1)[1].strip() if first.lower().startswith("run stopped by an error") and ":" in first else first
    cause = cause[:300] or "unknown error"
    if any(w in cause.lower() for w in _CONN_WORDS):
        return "MODEL_DOWN", (f"The model could not be reached ({cause}). Check that the VM is on and the connection "
                              "is up, then send the message again.")
    # 2026-11-25 (owner: "premium ah maathu"): provider refusals in words, not the raw JSON (the model picker made a
    # refused key on one provider an everyday case: Qwen Cloud 401 while Claude answers)
    low = cause.lower()
    if "http 401" in low or "http 403" in low or "invalid_api_key" in low or "api-key" in low or "api key" in low:
        return "MODEL_KEY", ("This model's provider refused its API key. Pick another model from the model menu beside "
                             "Send, or renew the key for this one.")
    if "http 429" in low or "rate limit" in low or "overloaded" in low:
        return "MODEL_BUSY", "This model is busy or over its rate limit right now. Wait a minute and send again, or pick another model."
    if re.search(r"http 5\d\d", low):
        return "MODEL_BUSY", "This model's provider had a server error. Send the message again, or pick another model."
    return "MODEL_ERROR", f"The model stopped with an error: {cause}. Send the message again; if it repeats, start a new chat."


class HarnessDown(Exception):
    pass


# ------------------------------------------------------------------ memory (the harness's MEMORY.md for this user)

def mem_file() -> Path:
    return HDATA / "memory" / HUSER / "MEMORY.md"


def mem_off_file() -> Path:
    return DATA / "memory_off.md"


def instructions_file() -> Path:
    """2026-11-15: the user's standing instructions (Claude app "Instructions for Claude" in Settings, applied to every
    conversation). The harness reads this file at the start of each chat (memory.Memory.instructions_text)."""
    return HDATA / "memory" / HUSER / "INSTRUCTIONS.md"


INSTRUCTIONS_MAX = 2000


# 2026-11-28 (harness fixes.memory_tool): the model keeps MEMORY.md as an index, one line per memory file:
# "- [Title](file.md) — one-line hook" (Claude Code auto memory, docs/reference/anthropic-raw/inv/raw/CC-20261125/
# memory.md:532-542). Plain "- fact" lines (added here or before that change) stay as they are.
MEM_LINK_RX = re.compile(r"^- \[(.+?)\]\(([^)\s]+)\)\s*(?:[—–-]+\s*)?(.*)$")


def mem_linked_file(line: str) -> Path | None:
    """The memory file an index line points to, when it is a file inside the user's memory folder (never MEMORY.md or
    the user's INSTRUCTIONS.md)."""
    m = MEM_LINK_RX.match(line)
    if not m:
        return None
    root = mem_file().parent.resolve()
    rel = m.group(2).removeprefix("/memories/")
    with contextlib.suppress(Exception):
        f = (root / rel).resolve()
        if f.is_file() and root in f.parents and f.name.lower() not in ("memory.md", "instructions.md") \
                and "sessions" not in f.relative_to(root).parts[:1]:
            return f
    return None


def mem_drop_file(line: str) -> None:
    """A memory removed or rewritten in Settings takes its file with it: left behind, the model would still find the old
    text in the memory folder (Claude help 11817273: "Fix something in one topic and the change applies to every
    conversation from then on")."""
    f = mem_linked_file(line)
    if f:
        with contextlib.suppress(OSError):
            f.unlink()


def mem_items() -> list[dict]:
    p = mem_off_file() if not mem_enabled() else mem_file()
    lines = p.read_text(encoding="utf-8").splitlines() if p.exists() else []
    out = []
    for line in lines:
        if line.startswith("- "):
            text = line[2:].strip()
            claim = text.endswith("(user claim)")
            m = MEM_LINK_RX.match(line)
            if m:                         # shown as "Title — hook", not as Markdown
                text = m.group(1).strip() + (" — " + m.group(3).strip() if m.group(3).strip() else "")
            out.append({"id": hashlib.sha1(line.encode()).hexdigest()[:10], "text": text.replace(" (user claim)", ""),
                        "user_claim": claim, "_line": line})
    return out


def mem_enabled() -> bool:
    return not mem_off_file().exists()


def mem_change(old_line: str | None, new_line: str | None) -> bool:
    """Change one line of the memory file and leave the rest of its text as it is: old_line None appends new_line,
    new_line None removes old_line, both replace it. Before 2026-11-10 every edit rebuilt the file from its "- "
    lines only, which deleted the headings, sub-bullets and prose the harness's consolidation writes. False when
    old_line is not in the file."""
    p = mem_off_file() if not mem_enabled() else mem_file()
    lines = p.read_text(encoding="utf-8").splitlines() if p.exists() else ["# Memory"]
    if old_line is None:
        lines.append(new_line or "")
    elif old_line in lines:
        i = lines.index(old_line)
        lines[i:i + 1] = [] if new_line is None else [new_line]
    else:
        return False
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_name(p.name + ".tmp")
    tmp.write_text("\n".join(lines) + "\n", encoding="utf-8")
    tmp.replace(p)
    return True


def mem_payload() -> dict:
    items = mem_items()
    # 2026-11-28: with the harness's memory tool a chat loads the first 200 lines of MEMORY.md, not 2,000 characters
    # (Claude Code auto memory: "the first 200 lines or 25KB"); the Memory dialog's meter shows the limit that applies
    return {"enabled": mem_enabled(), "items": [{k: v for k, v in i.items() if k != "_line"} for i in items],
            "chars": sum(len(i["_line"]) + 1 for i in items), "limit": 2000,
            "tool": _memory_tool is True, "lines": len(items), "line_limit": 200}


def mem_add(text: str) -> dict:
    line = "- " + text.strip().replace("\n", " ")[:300] + " (user claim)"
    mem_change(None, line)
    return {"_line": line, "id": hashlib.sha1(line.encode()).hexdigest()[:10], "text": text}


REMEMBER_RX = re.compile(r"^\s*(?:please\s+)?remember\s+(?:that\s+)?(.{3,300}?)[.!]?\s*$", re.I)


async def maybe_remember(run: Run) -> None:
    """An explicit "remember that ..." is saved to the harness memory (as the user's claim) before the agent answers."""
    m = REMEMBER_RX.match(run.text)
    # 2026-11-28: with the harness's memory tool the model saves it itself, in any wording or language (Claude help
    # 11817273: "you can also tell Claude to 'remember this'"); saving it here as well would store it twice.
    if not m or not mem_enabled() or _memory_tool is not False:
        return
    it = mem_add(m.group(1))
    await run.emit("memory.updated", action="added", id=it["id"], text=m.group(1))


# ------------------------------------------------------------------ app

# Whether the harness runs with fixes.memory_tool (its /health says so). None = not known yet: until the harness has
# answered, "remember that ..." is left to the model, so a start with the tool on never saves a fact twice.
_memory_tool: bool | None = None


async def learn_memory_tool() -> None:
    global _memory_tool
    for _ in range(40):
        with contextlib.suppress(Exception):
            async with httpx.AsyncClient(verify=SSL_CTX, timeout=20) as c:
                h = (await c.get(f"{HARNESS}/health", headers=HHEAD)).json()
                _memory_tool = bool(h.get("memory_tool"))      # an older harness has no such field: False
                return
        await asyncio.sleep(3)
    _memory_tool = False


async def schedule_memory_consolidation() -> None:
    """2026-11-07 (audit F08): the harness's nightly memory consolidation ran only through a systemd timer on the VM; on
    the desktop MEMORY.md stayed at "# Memory" while 165 session notes piled up. The harness queue already runs
    recurring jobs (every_s), so the bridge asks for one daily consolidation job when none is pending (Perplexity Brain
    nightly merge, the harness's own design in memory.py).
    2026-11-10: not while memory is off. The job rebuilt MEMORY.md from the session notes and the harness injected it
    again although the user had turned memory off; turning it off (and a start with it off) now cancels the job."""
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=10) as c:
            # X-User: the harness lists and cancels only the caller's jobs
            jobs = (await c.get(f"{HARNESS}/tasks", headers={"X-User": LOGIN, **HHEAD})).json().get("jobs", [])
            mine = [j for j in jobs if j.get("kind") == "consolidate_memory" and j.get("status") in ("pending", "running")
                    and j.get("every_s")]
            if not mem_enabled():
                for j in mine:           # any occurrence's id stops the whole daily series
                    await c.post(f"{HARNESS}/tasks/{j['id']}/cancel", headers={"X-User": LOGIN, **HHEAD})
                return
            if mine:
                return
            await c.post(f"{HARNESS}/tasks", headers={"X-User": LOGIN, **HHEAD},
                         json={"kind": "consolidate_memory", "payload": {"user": HUSER}, "every_s": 86400,
                               "run_at": time.time() + 600})
    except Exception:
        pass                                      # the harness may still be starting; the next launch tries again


@contextlib.asynccontextmanager
async def lifespan(_app):
    (DATA / "threads").mkdir(parents=True, exist_ok=True)
    load_all()
    asyncio.create_task(schedule_memory_consolidation())
    asyncio.create_task(learn_memory_tool())
    yield


app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None, lifespan=lifespan)


def session_of(req: Request) -> dict | None:
    tok = req.cookies.get("arc_session")
    return SESSIONS.get(hashlib.sha256(tok.encode()).hexdigest()) if tok else None


LOOPBACK_HOSTS = ("127.0.0.1", "localhost", "::1")


def host_is_loopback(host: str) -> bool:
    """The Host header names this machine (port ignored). `[::1]:8766` -> ::1."""
    h = (host or "").strip().lower()
    if h.startswith("["):
        h = h[1:h.find("]")] if "]" in h else h[1:]
    else:
        h = h.rsplit(":", 1)[0] if h.count(":") == 1 else h
    return h in LOOPBACK_HOSTS


@app.middleware("http")
async def auth_mw(req: Request, call_next):
    p = req.url.path
    # ARCNAVE 2026-11-25 (security audit, hardening): DNS rebinding. The bridge listens on 127.0.0.1 only, so a request
    # whose Host is another name came through a rebound DNS name. MCP transport spec (Streamable HTTP, security
    # warning): validate Origin/Host to prevent DNS rebinding and bind to localhost; the harness guard does the same.
    if not host_is_loopback(req.headers.get("host", "")):
        return err(403, "FORBIDDEN", "This address is not served here.")
    if p.startswith("/api/") and p not in ("/api/auth/login", "/api/health"):
        s = session_of(req)
        if not s:
            return err(401, "AUTH", "Please sign in.")
        # constant-time compare (Python docs, secrets.compare_digest: "reduce the risk of timing attacks")
        if req.method not in ("GET", "HEAD") and not secrets.compare_digest(str(req.headers.get("x-csrf-token") or ""), s["csrf"]):
            return err(403, "FORBIDDEN", "Missing or wrong CSRF token.")
    res = await call_next(req)
    if not p.startswith("/api/"):
        res.headers["Cache-Control"] = "no-cache"
    return res


@app.get("/")
async def root():
    return RedirectResponse("/harness/")


@app.get("/api/models")
async def models():
    """The composer's model picker: the harness's `models` rows (labels only; no URLs or keys) and its default."""
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=8) as c:
            return (await c.get(f"{HARNESS}/models", headers=HHEAD)).json()
    except Exception:
        return {"default": "", "models": []}


@app.get("/api/health")
async def health():
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=8) as c:
            h = (await c.get(f"{HARNESS}/health", headers=HHEAD)).json()
        return {"model": "up" if h.get("ok") else "down", "sandbox": h.get("sandbox"), "harness": "up", "llm": h.get("model")}
    except Exception:
        return {"model": "down", "harness": "down"}


@app.post("/api/auth/login")
async def login(req: Request):
    # ARCNAVE 2026-11-25 (hardening): only a JSON request, which a cross-site HTML form cannot send without a CORS
    # preflight (OWASP CSRF prevention cheat sheet, "custom request headers" / content type); the UI sends JSON.
    if not (req.headers.get("content-type") or "").lower().startswith("application/json"):
        return err(415, "UNSUPPORTED", "Send the sign-in as JSON.")
    body = await req.json()
    await asyncio.sleep(0.3)
    if body.get("login") != LOGIN or not secrets.compare_digest(str(body.get("password") or ""), PASSWORD):
        return err(401, "AUTH", "That user name and password do not match.")
    tok, csrf = secrets.token_urlsafe(32), secrets.token_urlsafe(16)
    SESSIONS[hashlib.sha256(tok.encode()).hexdigest()] = {"csrf": csrf, "created": time.time()}
    save_sessions()
    r = JSONResponse({"user": USER, "csrf": csrf})
    r.set_cookie("arc_session", tok, httponly=True, samesite="lax", max_age=30 * 86400, path="/")
    return r


@app.post("/api/auth/logout")
async def logout(req: Request):
    tok = req.cookies.get("arc_session")
    if tok:
        SESSIONS.pop(hashlib.sha256(tok.encode()).hexdigest(), None)
        save_sessions()
    r = Response(status_code=204)
    r.delete_cookie("arc_session", path="/")
    return r


@app.get("/api/me")
async def me(req: Request):
    return {**USER, "csrf": session_of(req)["csrf"], "modes_allowed": list(EFFORT), "settings": {"memory": mem_enabled()}}


def thread_row(t: dict) -> dict:
    return {"id": t["id"], "title": t["title"], "updated_at": t["updated_at"], "created_at": t["created_at"],
            "pinned": t["pinned"], "project": t["project"], "folder": t.get("folder"), "model": t.get("model") or "", "running": bool(t["running_run"]),
            # a run waiting for the user's OK (Claude Code Projects: the Overview marks threads "Waiting on you")
            "needs_input": bool(t["running_run"] and getattr(RUNS.get(t["running_run"]), "pending_approvals", None))}


def folder_of(body: dict) -> str | None:
    """ARCNAVE-DESKTOP: an existing local folder from the request, else None."""
    f = body.get("folder")
    if isinstance(f, str) and f.strip() and Path(f).is_dir():
        return str(Path(f).resolve())
    return None


@app.get("/api/threads")
async def list_threads(q: str = ""):
    rows = [t for t in THREADS.values() if not t["deleted"]]
    if q.strip():
        ql = q.lower()
        rows = [t for t in rows if ql in t["title"].lower() or any(ql in (m.get("text") or "").lower() for m in t["messages"])]
    rows.sort(key=lambda t: t["updated_at"], reverse=True)
    return {"threads": [thread_row(t) for t in rows], "next": None}


@app.get("/api/artifacts")
async def list_artifacts():
    """ARCNAVE-DESKTOP: Claude's Artifacts page, every file a chat offered for download (newest first), with its chat."""
    out = []
    for t in THREADS.values():
        if t["deleted"]:
            continue
        for rid, r in (t.get("runs") or {}).items():
            for ev in r.get("events") or []:
                if ev.get("event") == "artifact" and ev.get("path"):
                    out.append({"thread_id": t["id"], "thread_title": t["title"], "path": ev["path"], "size": ev.get("size"),
                                "mime": ev.get("mime"), "url": ev.get("url"), "at": ev.get("ts") or t["updated_at"],
                                "project": t.get("project"), "folder": t.get("folder")})
    seen, rows = set(), []
    for a in sorted(out, key=lambda x: -(x["at"] or 0)):
        k = (a["thread_id"], a["path"])
        if k not in seen:
            seen.add(k)
            rows.append(a)
    return {"artifacts": rows[:500]}


@app.get("/api/projects")
async def list_projects():
    rows = sorted(PROJECTS.values(), key=lambda x: -x.get("updated_at", 0))
    return {"projects": [project_row(x) for x in rows]}


def _project_fields(body: dict, pr: dict) -> dict | None:
    if "name" in body:
        name = str(body.get("name") or "").strip()[:80]
        if not name:
            return None
        pr["name"] = name
    if "instructions" in body:
        pr["instructions"] = str(body.get("instructions") or "")[:8000]
    if "folder" in body:
        pr["folder"] = folder_of(body)
    pr["updated_at"] = now()
    return pr


@app.post("/api/projects")
async def create_project(req: Request):
    body = await req.json()
    pr = _project_fields(body, {"id": new_id("p_"), "name": "", "instructions": "", "folder": None, "created_at": now()})
    if not pr:
        return err(400, "BAD_REQUEST", "Give the project a name.")
    PROJECTS[pr["id"]] = pr
    save_projects()
    return project_row(pr)


@app.patch("/api/projects/{pid}")
async def edit_project(pid: str, req: Request):
    pr = PROJECTS.get(pid)
    if not pr:
        return err(404, "NOT_FOUND", "This project does not exist.")
    if not _project_fields(await req.json(), pr):
        return err(400, "BAD_REQUEST", "Give the project a name.")
    save_projects()
    return project_row(pr)


@app.delete("/api/projects/{pid}")
async def delete_project(pid: str):
    """The project goes; its chats stay, outside any project (Claude asks before deleting chats with it)."""
    if PROJECTS.pop(pid, None) is None:
        return err(404, "NOT_FOUND", "This project does not exist.")
    for t in THREADS.values():
        if t.get("project") == pid:
            t["project"] = "default"
            save(t)
    save_projects()
    return Response(status_code=204)


@app.post("/api/threads")
async def create_thread(req: Request):
    body = {}
    with contextlib.suppress(Exception):
        body = await req.json()
    return {"id": new_thread(folder_of(body if isinstance(body, dict) else {}))["id"]}


_DELTAS = ("thinking.delta", "answer.delta")


def coalesce_deltas(events: list[dict]) -> list[dict]:
    """ARCNAVE 2026-11-10: join runs of consecutive thinking/answer deltas of a finished run into one event each, the
    way the Anthropic and OpenAI SDKs accumulate a stream's deltas into the final message. Every token was its own stored
    event (16,025 events, 1.6 MB for one chat), so opening a chat sent and replayed all of them (audit 2026-11-07 U25).
    The joined event keeps the last ts and seq and carries the first ts as ts0 (the UI's "Thought for 12s")."""
    out: list[dict] = []
    for e in events:
        p = out[-1] if out else None
        if p is not None and e.get("event") in _DELTAS and p.get("event") == e.get("event"):
            if "ts0" not in p:
                p = out[-1] = {**p, "ts0": p.get("ts")}
            p["text"] = (p.get("text") or "") + (e.get("text") or "")
            p["ts"] = e.get("ts", p.get("ts"))
            p["seq"] = e.get("seq", p.get("seq"))
            continue
        out.append(e)
    return out


@app.get("/api/threads/{tid}")
async def thread_detail(tid: str):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist or was deleted.")
    msgs = []
    for m in t["messages"]:
        row = dict(m)
        r = t["runs"].get(m.get("run_id")) if m["role"] == "assistant" else None
        if r:
            row["run"] = {"id": m["run_id"], "status": r["status"], "mode": r["mode"], "events": coalesce_deltas(r["events"])}
        if m["role"] == "assistant" and msgs:
            q = next((x for x in reversed(msgs) if x["role"] == "user"), None)
            if q and (t.get("versions") or {}).get(q["id"]):
                row["versions"] = t["versions"][q["id"]]
        msgs.append(row)
    live = None
    run = RUNS.get(t["running_run"]) if t["running_run"] else None
    if run:
        live = {"id": run.id, "status": run.status, "mode": run.mode, "user_msg_id": run.user_msg_id, "events": run.events}
    return {"thread": thread_row(t), "messages": msgs, "live_run": live}


@app.patch("/api/threads/{tid}")
async def patch_thread(tid: str, req: Request):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    body = await req.json()
    if str(body.get("title") or "").strip():
        t["title"] = str(body["title"]).strip()[:120]
    if "pinned" in body:
        t["pinned"] = bool(body["pinned"])
    save(t)
    return thread_row(t)


@app.delete("/api/threads/{tid}")
async def delete_thread(tid: str):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    t["deleted"] = True
    save(t)
    return Response(status_code=204)


async def sse_from(run: Run, after: int):
    i = after
    while True:
        while i < len(run.events):
            ev = run.events[i]
            i += 1
            yield f"id: {ev['seq']}\nevent: {ev['event']}\ndata: {json.dumps(ev, ensure_ascii=False)}\n\n"
            if ev["event"] in TERMINAL:
                return
        try:
            async with run.cond:
                await asyncio.wait_for(run.cond.wait_for(lambda: len(run.events) > i), 15)
        except asyncio.TimeoutError:
            yield ": ping\n\n"


def sse_response(run: Run, after: int = 0) -> StreamingResponse:
    return StreamingResponse(sse_from(run, after), media_type="text/event-stream",
                             headers={"Cache-Control": "no-cache", "X-Request-Id": run.id, "X-Accel-Buffering": "no"})


def context_of(messages: list[dict]) -> str:
    """After an edit or a regenerate the harness starts a fresh session; it gets the earlier turns as plain context."""
    if not messages:
        return ""
    lines = []
    for m in messages[-12:]:
        who = "User" if m["role"] == "user" else "Arcnave"
        lines.append(f"{who}: {(m.get('text') or '')[:1500]}")
    return "Earlier in this chat (context only):\n" + "\n".join(lines) + "\n\nNew message:\n"


@app.post("/api/threads/{tid}/runs")
async def start_run(tid: str, req: Request):
    body = await req.json()
    text = str(body.get("text") or "").strip()
    mode = body.get("mode") if body.get("mode") in EFFORT else "think"
    if tid == "new" and body.get("folder") and not folder_of(body):
        return err(400, "BAD_REQUEST", "That folder does not exist on this computer any more.")
    pr = PROJECTS.get(body.get("project") or "") if tid == "new" else None
    t = new_thread(folder_of(body) or (pr or {}).get("folder")) if tid == "new" else get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    if isinstance(body.get("model"), str) and re.fullmatch(r"[A-Za-z0-9._-]{1,64}", body["model"]):
        t["model"] = body["model"]       # the composer's model picker: this chat's model from this message on
    if pr:
        t["project"] = pr["id"]
    if t.get("folder") and not Path(t["folder"]).is_dir():
        return err(409, "FOLDER_MISSING", f"The folder {t['folder']} is not on this computer any more.")
    if t["running_run"]:
        # ARCNAVE-DESKTOP 2026-11-02: a new message during a run goes to that run (Claude Code: a message sent while it
        # works is queued and the agent sees it at its next step; the harness queues it, api.py QUEUED_NOTE / C4).
        # Regenerate and edit still need the run to end first.
        run = RUNS.get(t["running_run"])
        if body.get("regenerate_of") or body.get("edit_of") or not text or run is None or run.status != "running":
            return err(409, "THREAD_BUSY", "This chat is still answering. Stop it first.")
        decision = screen_input(text)                      # screen first, as for every chat message
        blocks = decision.blocks_model() if callable(decision.blocks_model) else decision.blocks_model
        if blocks:
            return err(400, "BLOCKED", reply_text(decision))
        atts = [h for h in body.get("attachments") or [] if h in UPLOADS]
        try:
            joined = await run.steer(text, atts)
        except Exception as e:
            return err(502, "HARNESS_DOWN", f"Could not add the message to the running task: {e}")
        user_msg = {"id": new_id("m_"), "role": "user", "text": text[:20000], "created_at": now(), "queued": True,
                    "route": "agent",
                    "attachments": [{"hash": h, "name": UPLOADS[h]["name"], "size": UPLOADS[h]["size"],
                                     "mime": UPLOADS[h]["mime"]} for h in atts]}
        t["messages"].append(user_msg)
        t["updated_at"] = now()
        save(t)
        next_run = None
        if not joined:
            # the harness had no run going for this chat at that moment: the message runs as a normal message right
            # after the current run ("after_run"), or now when that run ended while the harness was asked
            item = {"text": text, "attachments": atts, "user_msg_id": user_msg["id"], "mode": mode,
                    "web": bool(body.get("web")) if "web" in body else run.web}
            cur = RUNS.get(t["running_run"]) if t["running_run"] else None
            if cur is not None:
                cur.after.append(item)
            else:
                next_run = start_followup(t, item, [])
        return JSONResponse({"queued": True, "user_msg_id": user_msg["id"], "run_id": next_run.id if next_run else run.id,
                             "after_run": not joined})
    context = ""
    if body.get("regenerate_of"):
        idx = next((i for i, m in enumerate(t["messages"]) if m["id"] == body["regenerate_of"]), None)
        if idx is None or t["messages"][idx]["role"] != "assistant":
            return err(400, "BAD_REQUEST", "Nothing to regenerate.")
        user_msg = next(m for m in reversed(t["messages"][:idx]) if m["role"] == "user")
        uidx = t["messages"].index(user_msg)
        # 2026-11-25 (UI premium plan phase 3): the replaced answer is kept as an earlier version of this question's
        # answer, shown with < 1/N > arrows (Claude "Try again" keeps 1/N versions; ChatGPT keeps regenerated answers).
        # Its run events stay in t["runs"] as before.
        old = t["messages"][idx]
        vers = t.setdefault("versions", {}).setdefault(user_msg["id"], [])
        vers.append({k: old.get(k) for k in ("id", "text", "run_id", "created_at", "model", "mode")})
        del vers[:-10]
        del t["messages"][idx:]
        text, atts = user_msg["text"], [a["hash"] for a in user_msg.get("attachments", [])]
        t["gen"] += 1
        context = context_of(t["messages"][:uidx])
    else:
        if body.get("edit_of"):
            idx = next((i for i, m in enumerate(t["messages"]) if m["id"] == body["edit_of"]), None)
            if idx is None:
                return err(400, "BAD_REQUEST", "The message to edit was not found.")
            del t["messages"][idx:]
            t["gen"] += 1
            context = context_of(t["messages"])
        if not text:
            return err(400, "BAD_REQUEST", "Type a message first.")
        atts = [h for h in body.get("attachments") or [] if h in UPLOADS]
        user_msg = {"id": new_id("m_"), "role": "user", "text": text[:20000], "created_at": now(),
                    "attachments": [{"hash": h, "name": UPLOADS[h]["name"], "size": UPLOADS[h]["size"], "mime": UPLOADS[h]["mime"]}
                                    for h in atts]}
        t["messages"].append(user_msg)
    run = Run(t, mode, text, user_msg["id"], atts, context, web=bool(body.get("web")))
    RUNS[run.id] = run
    t["running_run"] = run.id
    t["updated_at"] = now()
    save(t)
    run.task = asyncio.create_task(run.run())
    return sse_response(run)


@app.get("/api/runs/{rid}/events")
async def resume(rid: str, req: Request):
    run = RUNS.get(rid)
    if not run:
        return err(404, "RUN_LOST", "This answer was lost: the server restarted while it was running.")
    try:
        after = int(req.headers.get("last-event-id") or 0)
    except ValueError:
        after = 0
    return sse_response(run, after)


@app.post("/api/runs/{rid}/cancel")
async def cancel(rid: str):
    run = RUNS.get(rid)
    if not run:
        return err(404, "NOT_FOUND", "This run is not known.")
    if run.task and not run.task.done():
        run.task.cancel()
    return Response(status_code=202)


@app.post("/api/runs/{rid}/agents/{agent}/stop")
async def stop_agent(rid: str, agent: str):
    """Stop one helper agent of a running answer (Claude Code's agent view: stop a single agent); the answer goes on and
    the main agent gets the helper's partial result."""
    run = RUNS.get(rid)
    if not re.fullmatch(r"[\w.-]{1,200}", agent):
        return err(400, "BAD_AGENT", "This helper is not known.")
    if not run or run.status != "running":
        return err(409, "NOT_RUNNING", "This answer has already finished.")
    async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(10)) as c:
        r = await c.post(f"{HARNESS}/sessions/{run.session}/subagents/{agent}/stop", headers={"X-User": LOGIN, **HHEAD})
    ok = r.status_code == 200 and bool(r.json().get("ok"))
    return JSONResponse({"ok": ok})


@app.post("/api/runs/{rid}/send_now")
async def send_now(rid: str):
    """Claude desktop "Send now" on a queued message: the harness cuts the model call in progress and gives the model
    the queued messages at once (a running tool finishes first)."""
    run = RUNS.get(rid)
    if not run or run.status != "running":
        return err(409, "NOT_RUNNING", "This answer has already finished.")
    async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(10)) as c:
        r = await c.post(f"{HARNESS}/sessions/{run.session}/send_now", headers={"X-User": LOGIN, **HHEAD})
    ok = r.status_code == 200 and bool(r.json().get("ok"))
    return JSONResponse({"ok": ok})


@app.post("/api/runs/{rid}/approvals/{aid}")
async def approve(rid: str, aid: str, req: Request):
    if rid not in RUNS:
        return err(404, "NOT_FOUND", "This run is not known.")
    body = await req.json()
    # the answer names its run's session: the harness accepts it only for that session's requests (audit 2026-11-07 F22)
    payload = {"request_id": aid, "session_id": RUNS[rid].session}
    if "answer" in body:
        payload["answer"] = body["answer"]
    else:
        payload["approved"] = bool(body.get("approved"))
    # CC2-19-4, LOG-01-326, SDK-12-19: the user's note on Yes or No goes on to the harness (POST /approve comment)
    comment = body.get("comment")
    if isinstance(comment, str) and comment.strip():
        payload["comment"] = comment.strip()[:2000]
    async with httpx.AsyncClient(verify=SSL_CTX, timeout=15) as c:
        r = await c.post(f"{HARNESS}/approve", json=payload, headers={"X-User": LOGIN, **HHEAD})
    if not r.json().get("ok"):
        return err(404, "NOT_FOUND", "This request is not waiting any more.")
    return {"ok": True}


@app.post("/api/uploads")
async def upload(req: Request):
    name = Path(unquote(req.headers.get("x-filename") or "file")).name[:120]
    data = await req.body()
    if len(data) > 25 * 1024 * 1024:
        return err(413, "TOO_LARGE", "Files can be up to 25 MB.")
    if not data:
        return err(400, "BAD_REQUEST", "The file is empty.")
    mime = req.headers.get("content-type") or "application/octet-stream"
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(connect=10, read=900, write=120, pool=10)) as c:
            r = await c.post(f"{HARNESS}/ingest", files={"file": (name, data, mime)}, data={"scope": LOGIN, "session_id": "ingest"},
                             headers={"X-User": LOGIN, **HHEAD})
        m = r.json()
    except Exception as e:
        return err(502, "MODEL_DOWN", f"The harness could not read the file ({type(e).__name__}).", True)
    h = m.get("hash")
    if not h:
        return err(502, "INTERNAL", f"The harness could not read the file: {str(m)[:200]}")
    UPLOADS[h] = {"name": name, "size": len(data), "mime": mime, "pages": m.get("pages") or 1}
    save_uploads()
    return {"hash": h, "name": name, "size": len(data), "mime": mime, "pages": m.get("pages") or 1, "status": "ready"}


@app.get("/api/threads/{tid}/files")
async def files(tid: str):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    snap = await asyncio.to_thread(snapshot, tid)
    if t.get("folder"):
        snap = {p: v for p, v in snap.items() if p in t.get("made", {})}
    made = [{"path": p, "size": v[1], "mime": mime_of(p), "modified": v[0], "run_id": None}
            for p, v in sorted(snap.items(), key=lambda kv: -kv[1][0])]
    # 2026-11-18 owner ("files la na onu attach paniruken but files la 0 nu kaatuthu"): the files the user attached
    # are this chat's files too, as in Claude's and ChatGPT's file lists; they open from the harness's upload copy
    seen, attached = set(), []
    for m in t["messages"]:
        for a in m.get("attachments") or []:
            h = a.get("hash")
            if h in seen or h not in UPLOADS:
                continue
            seen.add(h)
            attached.append({"path": a.get("name") or UPLOADS[h]["name"], "size": a.get("size"), "mime": a.get("mime") or UPLOADS[h]["mime"],
                             "modified": m.get("created_at"), "run_id": None, "upload": h})
    return {"files": attached[::-1] + made}


def upload_original(h: str) -> Path | None:
    """The original bytes of an upload: the harness keeps them in <data>/uploads/<hash>/<source> (manifest "source")."""
    if not re.fullmatch(r"[0-9a-f]{16}", h or "") or h not in UPLOADS:
        return None
    d = (HDATA / "uploads" / h).resolve()
    try:
        src = json.loads((d / "manifest.json").read_text(encoding="utf-8")).get("source") or ""
    except (OSError, ValueError):
        return None
    f = (d / Path(src).name).resolve() if src else None
    return f if f and f.is_file() and d in f.parents else None


@app.get("/api/uploads/{h}/file")
async def upload_get(h: str, download: int = 0):
    f = upload_original(h)
    if not f:
        return err(404, "NOT_FOUND", "File not found.")
    name = UPLOADS[h]["name"]
    m = mime_of(name)
    if m == "text/html":
        m = "text/plain"                         # same rule as agent files: never run HTML on this origin
    headers = {"Content-Disposition": f"attachment; filename*=UTF-8''{quote(name)}"} if download else {}
    headers["Content-Security-Policy"] = "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'"
    headers["X-Content-Type-Options"] = "nosniff"     # (OWASP secure headers; the harness /files sends it too)
    return Response(f.read_bytes(), media_type=m + ("; charset=utf-8" if m.startswith("text/") else ""), headers=headers)


@app.get("/api/threads/{tid}/files/{path:path}")
async def file_get(tid: str, path: str, download: int = 0):
    t = get_thread(tid)
    root = workspace(tid).resolve()
    f = (root / path).resolve()
    if not t or not f.is_file() or root not in f.parents:
        return err(404, "NOT_FOUND", "File not found.")
    m = mime_of(path)
    if m == "text/html":
        m = "text/plain"                         # never run agent-written HTML on this origin
    # ARCNAVE 2026-11-25: RFC 6266 / RFC 5987 filename* (as upload_get): a Tamil file name in filename="..." failed
    # latin-1 header encoding and the download was a 500
    headers = {"Content-Disposition": f"attachment; filename*=UTF-8''{quote(f.name)}"} if download else {}
    headers["Content-Security-Policy"] = "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'"
    headers["X-Content-Type-Options"] = "nosniff"
    return Response(f.read_bytes(), media_type=m + ("; charset=utf-8" if m.startswith("text/") else ""), headers=headers)


# ARCNAVE 2026-11-12: an agent-made .html file (frontend-design, algorithmic-art, a three.js scene) shown as a page.
# Source: Claude artifacts run model HTML in a sandboxed frame with a CSP that blocks the network (support 13979539;
# js/sandbox.js), and the CSP `sandbox` directive (MDN, CSP3) gives the page an opaque origin even when it is opened
# in its own tab, so it can never read this app's cookies, storage or /api. Nothing can be fetched or sent.
# With the composer's Web on (?web=1) the page may also load libraries from the public CDNs Claude artifacts allow:
# scripts from cdnjs, jsdelivr (npm), unpkg, the Tailwind CDN and jQuery's CDN, stylesheets and fonts from Google Fonts
# (three.js, p5.js, Tailwind). It still cannot fetch, post or open a connection anywhere (connect-src stays 'none').
VIEW_CDN = "https://cdnjs.cloudflare.com https://cdn.jsdelivr.net/npm/ https://unpkg.com https://cdn.tailwindcss.com https://code.jquery.com"
VIEW_MAX = 5_000_000


# three.js kept on this machine (tools/vendor/three): the desktop app answers this address from the local copy, so it
# is allowed with Web off too; any three@ version a page names is pointed at it (2026-11-18, apps/desktop vendorThree)
THREE_LOCAL = "https://cdn.jsdelivr.net/npm/three@0.170.0/"
THREE_ANY = re.compile(rb"https://(?:cdn\.jsdelivr\.net/npm|unpkg\.com)/three@[^/\"'\s]*")


def view_csp(web: bool) -> str:
    cdn = (" " + VIEW_CDN) if web else " " + THREE_LOCAL
    return ("sandbox allow-scripts; default-src 'none'; "
            f"script-src 'unsafe-inline' 'unsafe-eval' blob:{cdn}; "
            f"style-src 'unsafe-inline'{cdn}{' https://fonts.googleapis.com' if web else ''}; "
            f"img-src data: blob:{cdn}; font-src data:{cdn}{' https://fonts.gstatic.com' if web else ''}; "
            "media-src data: blob:; worker-src blob:; webrtc 'block'")


@app.get("/api/threads/{tid}/view/{path:path}")
async def file_view(tid: str, path: str, web: int = 0):
    t = get_thread(tid)
    root = workspace(tid).resolve()
    f = (root / path).resolve()
    if not t or not f.is_file() or root not in f.parents or f.suffix.lower() not in (".html", ".htm"):
        return err(404, "NOT_FOUND", "File not found.")
    if f.stat().st_size > VIEW_MAX:
        return err(413, "TOO_LARGE", "This page is too large to show here; download it instead.")
    body = THREE_ANY.sub(THREE_LOCAL[:-1].encode(), f.read_bytes())
    return Response(body, media_type="text/html; charset=utf-8",
                    headers={"Content-Security-Policy": view_csp(bool(web)), "X-Content-Type-Options": "nosniff",
                             "Referrer-Policy": "no-referrer", "Cache-Control": "no-store"})


@app.get("/api/sources/{doc_id}/pages/{page}.png")
async def page_image(doc_id: str, page: int):
    return err(404, "NOT_FOUND", "Page pictures are not available from this harness yet.")


def _skill_description(folder: Path) -> str:
    """The `description:` line of a skill's SKILL.md front matter (first 400 characters), or ''."""
    try:
        head = (folder / "SKILL.md").read_text(encoding="utf-8", errors="replace")[:4000]
    except OSError:
        return ""
    m = re.search(r"^description:[ \t]*(.*)$", head, re.M)
    if not m:
        return ""
    text = m.group(1).strip()
    if text in ("", ">", "|", ">-", "|-"):            # a YAML block: the indented lines that follow
        block = re.match(r"((?:[ \t]+\S.*\n?)+)", head[m.end():].lstrip("\r\n"))
        text = " ".join(line.strip() for line in block.group(1).splitlines()) if block else ""
    return text.strip("\"'")[:400]


@app.get("/api/skills")
async def list_skills():
    """ARCNAVE-DESKTOP: the Customize page (Claude's Customize lists Skills with a "Try" button; seen live 2026-11-16).
    The list is the harness's skills folder (every folder with a SKILL.md, which is what the harness loads). It is read
    here, not from the harness's /health, because /health also probes the model and takes seconds while the model is off."""
    root = HERE.parent / "harness" / "skills"
    try:
        names = sorted(d.name for d in root.iterdir() if d.is_dir() and (d / "SKILL.md").is_file())
    except OSError:
        names = []
    return {"skills": [{"name": n, "description": _skill_description(root / n)} for n in names]}


@app.get("/api/instructions")
async def instructions_get():
    f = instructions_file()
    return {"text": f.read_text(encoding="utf-8") if f.exists() else "", "max": INSTRUCTIONS_MAX}


@app.put("/api/instructions")
async def instructions_put(req: Request):
    body = await req.json()
    text = str((body or {}).get("text") or "").replace("\r\n", "\n").strip()
    if len(text) > INSTRUCTIONS_MAX:
        return err(400, "BAD_REQUEST", f"Keep the instructions under {INSTRUCTIONS_MAX} characters.")
    f = instructions_file()
    f.parent.mkdir(parents=True, exist_ok=True)
    if text:
        tmp = f.with_name(f.name + ".tmp")
        tmp.write_text(text + "\n", encoding="utf-8")
        os.replace(tmp, f)
    elif f.exists():
        f.unlink()
    return {"text": text, "max": INSTRUCTIONS_MAX}


@app.get("/api/memory")
async def memory_get():
    return mem_payload()


@app.post("/api/memory")
async def memory_add(req: Request):
    text = str((await req.json()).get("text") or "").strip()
    if not text:
        return err(400, "BAD_REQUEST", "Write something to remember.")
    mem_add(text)
    return mem_payload()


@app.patch("/api/memory/{mid}")
async def memory_edit(mid: str, req: Request):
    text = str((await req.json()).get("text") or "").strip()
    for i in mem_items():
        if i["id"] == mid and text:
            new = "- " + text.replace("\n", " ")[:300] + (" (user claim)" if i["user_claim"] else "")
            f_line = i["_line"]
            if mem_change(f_line, new):
                mem_drop_file(f_line)        # the edited text is the memory now; its old file must not contradict it
                return mem_payload()
    return err(404, "NOT_FOUND", "Memory item not found.")


@app.delete("/api/memory/{mid}")
async def memory_delete(mid: str):
    for i in mem_items():
        if i["id"] == mid:
            f = mem_linked_file(i["_line"])      # found before the line goes
            if mem_change(i["_line"], None):
                if f:
                    with contextlib.suppress(OSError):
                        f.unlink()
                return mem_payload()
    return err(404, "NOT_FOUND", "Memory item not found.")


@app.put("/api/memory/settings")
async def memory_settings(req: Request):
    on = bool((await req.json()).get("enabled"))
    if on and not mem_enabled():                 # move the saved items back to where the harness reads them
        mem_file().parent.mkdir(parents=True, exist_ok=True)
        mem_file().write_text(mem_off_file().read_text(encoding="utf-8"), encoding="utf-8")
        mem_off_file().unlink()
    elif not on and mem_enabled():               # park them; the harness then injects an empty memory
        mem_off_file().parent.mkdir(parents=True, exist_ok=True)
        mem_off_file().write_text(mem_file().read_text(encoding="utf-8") if mem_file().exists() else "# Memory\n", encoding="utf-8")
        mem_file().parent.mkdir(parents=True, exist_ok=True)
        mem_file().write_text("# Memory\n", encoding="utf-8")
    # off: the daily consolidation job is cancelled (it rebuilt MEMORY.md from session notes); on: it is scheduled
    asyncio.create_task(schedule_memory_consolidation())
    return mem_payload()


@app.post("/api/messages/{mid}/feedback")
async def feedback(mid: str, req: Request):
    body = await req.json()
    DATA.mkdir(parents=True, exist_ok=True)
    with open(DATA / "feedback.jsonl", "a", encoding="utf-8") as f:
        f.write(json.dumps({"message_id": mid, "rating": body.get("rating"), "reason": body.get("reason"), "ts": now()},
                           ensure_ascii=False) + "\n")
    # 2026-11-25: the rating is kept on the message too, so the thumbs still show after the chat is opened again
    t = get_thread(str(body.get("thread_id") or "")) if body.get("thread_id") else None
    if t:
        m = next((x for x in t["messages"] if x["id"] == mid and x["role"] == "assistant"), None)
        if m is not None and body.get("rating") in ("up", "down", None):
            m["rating"] = body.get("rating")
            save(t)
    return {"ok": True}


app.mount("/", StaticFiles(directory=str(WEB), html=True), name="web")


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
    uvicorn.run(app, host="127.0.0.1", port=port, log_level="warning")
