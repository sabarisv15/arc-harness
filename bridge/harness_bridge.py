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
import base64
import contextlib
import hashlib
import hmac
import json
import os
import re
import shutil
import tempfile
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
from fastapi.responses import FileResponse, JSONResponse, RedirectResponse, Response, StreamingResponse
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
# 2026-11-28 parity: Extra high between High and Max (ha-8664678:9-20)
EFFORT = {"quick": "light", "think": "standard", "deep": "high", "xhigh": "xhigh", "max": "ultra"}
PERM_MODES = ("ask", "accept_edits", "plan", "auto")
# The reply format (chat answer in the user's language, LaTeX, a closing "Files:" line naming only the deliverables)
# is in the harness system prompt's <final_answer> section since 2026-10-28; the bridge no longer adds a note to
# every message pretending to be the user. FILES_LINE still reads that closing line.
FILES_LINE = re.compile(r"(?im)^[\s*_>`-]*files?\s*(?:made)?\s*[:\-][*_\s]*(.+)$")
TERMINAL = {"run.completed", "run.cancelled", "run.blocked", "error"}

_SAFETY_CANDIDATES = [
    Path(os.environ.get("BRIDGE_SAFETY_PATH", "")).expanduser() if os.environ.get("BRIDGE_SAFETY_PATH") else None,
    HERE.parent / "safety",
    HERE.parent / "src",
]
for _sp in _SAFETY_CANDIDATES:
    if _sp and (_sp / "arcnave" / "safety").is_dir():
        sys.path.insert(0, str(_sp))
        break
from arcnave.safety import reply_text, screen_input, screen_output, sensitive_footer  # noqa: E402  (fail closed: no screen, no start)

# ------------------------------------------------------------------ auth & multi-user config (M-09)
def hash_password(password: str, *, scheme: str = "pbkdf2_sha256", iterations: int = 200_000) -> str:
    """Hash a password with PBKDF2-HMAC-SHA256 or scrypt for storage in BRIDGE_PASSWORD / ARCNAVE_USERS_JSON."""
    salt = secrets.token_bytes(16)
    if scheme == "scrypt":
        dk = hashlib.scrypt(password.encode("utf-8"), salt=salt, n=16384, r=8, p=1, dklen=32)
        return f"scrypt$16384$8$1${base64.b64encode(salt).decode()}${base64.b64encode(dk).decode()}"
    dk = hashlib.pbkdf2_hmac("sha256", password.encode("utf-8"), salt, iterations, dklen=32)
    return f"pbkdf2_sha256${iterations}${base64.b64encode(salt).decode()}${base64.b64encode(dk).decode()}"


def verify_password(plain: str, stored: str) -> bool:
    """Verify a password against PBKDF2/scrypt hash or plaintext dev env using constant-time comparison (M-09)."""
    if not stored or plain is None:
        return False
    plain_b = str(plain).encode("utf-8")
    if stored.startswith("pbkdf2_sha256$"):
        try:
            _, it_s, salt_b64, dk_b64 = stored.split("$", 3)
            dk = hashlib.pbkdf2_hmac("sha256", plain_b, base64.b64decode(salt_b64), int(it_s), dklen=32)
            return hmac.compare_digest(dk, base64.b64decode(dk_b64))
        except Exception:
            return False
    if stored.startswith("scrypt$"):
        try:
            _, n_s, r_s, p_s, salt_b64, dk_b64 = stored.split("$", 5)
            dk = hashlib.scrypt(plain_b, salt=base64.b64decode(salt_b64), n=int(n_s), r=int(r_s), p=int(p_s), dklen=32)
            return hmac.compare_digest(dk, base64.b64decode(dk_b64))
        except Exception:
            return False
    return hmac.compare_digest(str(plain), stored)


def _load_users() -> dict[str, dict]:
    raw = os.environ.get("ARCNAVE_USERS_JSON", "").strip()
    users: dict[str, dict] = {}
    if raw:
        try:
            parsed = json.loads(raw)
            items = parsed.values() if isinstance(parsed, dict) else parsed
            for idx, item in enumerate(items or []):
                if not isinstance(item, dict) or not item.get("login") or not item.get("password"):
                    continue
                lg = str(item["login"]).strip()
                users[lg] = {
                    "id": str(item.get("id") or f"u{idx + 1}"),
                    "login": lg,
                    "name": str(item.get("name") or lg.capitalize()),
                    "role": str(item.get("role") or "user"),
                    "password": str(item["password"]),
                }
        except Exception:
            pass
    if not users:
        users[LOGIN] = {"id": "u1", "login": LOGIN, "name": LOGIN.capitalize(), "role": "admin", "password": PASSWORD}
    return users


USERS: dict[str, dict] = _load_users()
USER = {k: v for k, v in next(iter(USERS.values())).items() if k != "password"}
SESSIONS: dict[str, dict] = {}
THREADS: dict[str, dict] = {}
RUNS: dict[str, "Run"] = {}
UPLOADS: dict[str, dict] = {}
_ACTIVE_PROCS: set = set()
_BG_TASKS: list[asyncio.Task] = []
_LOGIN_FAILS: dict[str, list[float]] = {}
_LOGIN_LOCKED: dict[str, float] = {}
LOGIN_MAX_ATTEMPTS = int(os.environ.get("ARCNAVE_LOGIN_MAX_ATTEMPTS", "5"))
LOGIN_WINDOW_S = int(os.environ.get("ARCNAVE_LOGIN_WINDOW_S", "300"))
LOGIN_LOCKOUT_S = int(os.environ.get("ARCNAVE_LOGIN_LOCKOUT_S", "300"))
TRUST_PROXY = os.environ.get("ARCNAVE_TRUST_PROXY", "").strip() in ("1", "true", "yes")
ALLOWED_HOSTS: set[str] = {
    h.strip().lower() for h in os.environ.get("ARCNAVE_ALLOWED_HOSTS", "").split(",") if h.strip()
}
_ALLOWED_ROOTS_DYNAMIC: set[Path] = set()
_SENSITIVE_DIR_NAMES = frozenset({
    ".ssh", ".aws", ".gnupg", ".arcnave", ".kube", ".docker", "appdata", "system32", "syswow64", "startup",
})
_SENSITIVE_ABS_PREFIXES = ("/etc", "/proc", "/sys", "/dev", "/root", "/boot")


def register_allowed_root(path: str | Path) -> Path:
    """Register an OS-picker-approved workspace root (SEC-4)."""
    rp = Path(os.path.realpath(str(path)))
    _ALLOWED_ROOTS_DYNAMIC.add(rp)
    return rp


def _configured_allowed_roots() -> list[Path]:
    roots: list[Path] = list(_ALLOWED_ROOTS_DYNAMIC)
    env_roots = os.environ.get("ARCNAVE_ALLOWED_ROOTS", "").strip()
    if env_roots:
        for part in env_roots.split(os.pathsep):
            if part.strip():
                roots.append(Path(os.path.realpath(os.path.expanduser(part.strip()))))
    for managed in (DATA / "projects", HDATA / "workspaces"):
        roots.append(Path(os.path.realpath(str(managed))))
    return roots


# ------------------------------------------------------------------ atomic I/O, locking, streaming, audit & retention (BR-06, SEC-25, M-13)
def atomic_write_bytes(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", suffix=".tmp", dir=str(path.parent))
    try:
        with os.fdopen(fd, "wb") as f:
            f.write(data)
            f.flush()
            with contextlib.suppress(OSError):
                os.fsync(f.fileno())
        os.replace(tmp_name, path)
    except BaseException:
        with contextlib.suppress(OSError):
            os.unlink(tmp_name)
        raise


def atomic_write_text(path: Path, text: str) -> None:
    atomic_write_bytes(path, text.encode("utf-8"))


def load_json_safe(path: Path, default):
    if not path.is_file():
        return default
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except ValueError:
        with contextlib.suppress(OSError):
            quarantine = path.with_name(f"{path.name}.corrupt.{int(time.time())}")
            os.replace(path, quarantine)
        return default
    except OSError:
        return default


@contextlib.contextmanager
def _file_lock(lock_path: Path):
    """Cross-process exclusive file lock for MEMORY.md read-modify-write (BR-06)."""
    lock_path.parent.mkdir(parents=True, exist_ok=True)
    f = open(lock_path, "a+b")
    try:
        if os.name == "nt":
            import msvcrt
            msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(f.fileno(), fcntl.LOCK_EX)
        yield
    finally:
        with contextlib.suppress(OSError):
            if os.name == "nt":
                import msvcrt
                msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
            else:
                import fcntl
                fcntl.flock(f.fileno(), fcntl.LOCK_UN)
        f.close()


async def read_body_capped(req: Request, max_bytes: int) -> bytes | None:
    """Stream request body with a hard byte cap; returns None if payload exceeds max_bytes (SEC-25)."""
    cl = req.headers.get("content-length")
    if cl:
        try:
            if int(cl) > max_bytes:
                return None
        except ValueError:
            pass
    chunks: list[bytes] = []
    total = 0
    async for chunk in req.stream():
        total += len(chunk)
        if total > max_bytes:
            return None
        chunks.append(chunk)
    return b"".join(chunks)


def audit_log(event: str, **fields) -> None:
    """Append a structured security audit event to DATA/audit.jsonl (M-13)."""
    try:
        p = DATA / "audit.jsonl"
        p.parent.mkdir(parents=True, exist_ok=True)
        rec = {"ts": round(time.time(), 3), "event": event, **fields}
        with open(p, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
    except OSError:
        pass


def cleanup_stale_files(max_age_days: int = 30, render_cache_max_mb: int = 512) -> dict:
    """Disk retention/cleanup helper for render_cache, stale run logs, and temp files (M-13, BR-12)."""
    removed = 0
    cutoff = time.time() - max(1, max_age_days) * 86400
    runs_dir = DATA / "runs"
    if runs_dir.is_dir():
        for p in runs_dir.glob("*.jsonl"):
            with contextlib.suppress(OSError):
                if p.stat().st_mtime < cutoff:
                    p.unlink()
                    removed += 1
    rc = DATA / "render_cache"
    if rc.is_dir():
        entries = []
        total_bytes = 0
        for p in rc.iterdir():
            with contextlib.suppress(OSError):
                st = p.stat()
                sz = st.st_size if p.is_file() else sum(f.stat().st_size for f in p.rglob("*") if f.is_file())
                total_bytes += sz
                entries.append((st.st_mtime, sz, p))
        entries.sort(key=lambda x: x[0])
        cap = max(16, render_cache_max_mb) * 1024 * 1024
        for mtime, sz, p in entries:
            if mtime < cutoff or total_bytes > cap:
                with contextlib.suppress(OSError):
                    if p.is_dir():
                        shutil.rmtree(p, ignore_errors=True)
                    else:
                        p.unlink()
                    total_bytes -= sz
                    removed += 1
    return {"removed": removed}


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
    if t.get("incognito"):  # BR-16: incognito threads must never be written to disk
        return
    p = tpath(t["id"])
    keep = {k: v for k, v in t.items() if k != "running_run"}
    atomic_write_text(p, json.dumps(keep, ensure_ascii=False))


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
        t = load_json_safe(p, None)
        if not isinstance(t, dict) or not t.get("id"):
            continue
        t["running_run"] = None
        if t.get("incognito"):
            with contextlib.suppress(OSError):
                p.unlink()
            continue
        if t.get("deleted"):  # BR-12: do not load soft-deleted threads into RAM
            continue
        # a run cut off by a restart left a question without an answer: say so (contract error RUN_LOST). Its steps,
        # saved while it ran (Run.persist), stay with the thread so the user can see how far it got (audit F07).
        if t["messages"] and t["messages"][-1]["role"] == "user":
            partial = ""
            last_rid = None
            for rp in sorted((DATA / "runs").glob("r_*.json*")) if (DATA / "runs").exists() else []:
                r = read_run_file(rp)
                if r is None:
                    continue
                if r.get("thread") == t["id"]:
                    rid = rp.stem
                    last_rid = rid
                    t["runs"][rid] = {"status": "lost", "mode": r.get("mode"), "web": r.get("web"), "events": r.get("events") or []}
                    partial = "".join(e.get("text", "") for e in r.get("events") or [] if e.get("event") == "answer.delta")
                    with contextlib.suppress(Exception):
                        rp.unlink()
            t["messages"].append({"id": new_id("m_"), "role": "assistant", "created_at": now(), "stopped": True,
                                  "run_id": last_rid,  # BR-14: attach recovered run_id
                                  "text": (partial + "\n\n" if partial.strip() else "") +
                                          "(This answer was lost: the server restarted while it was running. Send the "
                                          "message again.)", "error": "RUN_LOST"})
            save(t)
        THREADS[t["id"]] = t
    saved_uploads = load_json_safe(DATA / "uploads.json", {})
    if isinstance(saved_uploads, dict):
        UPLOADS.update(saved_uploads)
    load_projects()
    load_sessions()


SESSION_DAYS = 30                                   # = the arc_session cookie's max_age


def load_sessions() -> None:
    """ARCNAVE-DESKTOP: sign-ins survive a restart. Only SHA-256 hashes of the tokens are stored (never the tokens),
    and a session ends with its cookie (30 days) or at sign-out."""
    old = time.time() - SESSION_DAYS * 86400
    saved = load_json_safe(DATA / "sessions.json", {})
    if isinstance(saved, dict):
        SESSIONS.update({h: s for h, s in saved.items() if isinstance(s, dict) and s.get("created", 0) > old})


def save_sessions() -> None:
    atomic_write_text(DATA / "sessions.json", json.dumps(SESSIONS))


PROJECTS: dict[str, dict] = {}


def load_projects() -> None:
    saved = load_json_safe(DATA / "projects.json", {})
    if isinstance(saved, dict):
        PROJECTS.update(saved)


def save_projects() -> None:
    """ARCNAVE-DESKTOP: Claude Projects: a name, instructions that apply to every chat in the project, and knowledge."""
    atomic_write_text(DATA / "projects.json", json.dumps(PROJECTS, ensure_ascii=False, indent=1))


def project_row(pr: dict) -> dict:
    row = {k: pr.get(k) for k in ("id", "name", "instructions", "folder", "created_at", "updated_at", "description")}
    row.update({"account_memory": pr.get("account_memory", True) is not False, "archived": bool(pr.get("archived")),
                "starred": bool(pr.get("starred", True)), "managed_folder": bool(pr.get("managed_folder")),
                "chats": sum(1 for t in THREADS.values() if t.get("project") == pr["id"] and not t["deleted"])})
    return row


def save_uploads() -> None:
    """Uploaded files stay attachable after a restart (the harness keeps their parsed pages by content hash)."""
    atomic_write_text(DATA / "uploads.json", json.dumps(UPLOADS, ensure_ascii=False))


def new_thread(folder: str | None = None, owner_id: str | None = None) -> dict:
    """folder: ARCNAVE-DESKTOP, the local folder a desktop-app chat works in (fixed when the chat is made). The harness
    works in it directly (native backend); None = the chat's own workspace."""
    t = {"id": new_id("t_"), "title": "New chat", "created_at": now(), "updated_at": now(), "pinned": False,
         "project": "default", "folder": folder, "deleted": False, "messages": [], "runs": {}, "gen": 0,
         "started_sessions": [], "running_run": None, "made": {}, "owner_id": owner_id or USER["id"]}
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
        ".pptx": "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ".jsx": "text/javascript", ".tsx": "text/javascript", ".mmd": "text/plain", ".css": "text/css", ".htm": "text/html",
        ".odt": "application/vnd.oasis.opendocument.text", ".epub": "application/epub+zip", ".rtf": "application/rtf"}


def mime_of(path: str) -> str:
    return MIME.get(Path(path).suffix.lower(), "application/octet-stream")


# 2026-11-28 parity (audit gap 1): files a user reads as a result (documents, pages, pictures, tables, diagrams) are
# artifacts as soon as they are made; scripts and data the model writes for itself stay in the Files panel unless the
# answer names them (Claude shows each artifact it creates, ha-17153992:60,65)
DELIVERABLE = {".html", ".htm", ".svg", ".pdf", ".docx", ".xlsx", ".pptx", ".png", ".jpg", ".jpeg", ".gif", ".webp",
               ".mp4", ".webm", ".csv", ".md", ".jsx", ".tsx", ".mmd", ".odt", ".ods", ".odp", ".epub", ".tex"}


def is_deliverable(p: str) -> bool:
    parts = Path(p).parts
    if any(x.startswith((".", "_")) or x.lower() in ("tmp", "temp", "scratch", "cache", "node_modules") for x in parts[:-1]):
        return False
    # 2026-11-29 (owner, chat t_9dc04e621f "research results epadi irukanumnu claude paaru"): a research run showed five
    # equal .md cards, the four subagent evidence notes beside the report. The deep-research skill keeps its working
    # notes in research/ (plan.md, <nn>-<topic>.md) and writes the report to outputs/; Claude presents only the
    # deliverable, never routine working files (Claude Code SendUserFile: "Do NOT send routine working files"; Claude's
    # research hands over one report). A file there still gets a card when the answer or the user names it (offer_files).
    if parts[:1] and parts[0].lower() == "research" and len(parts) > 1:
        return False
    name = Path(p).name.lower()
    if name in ("readme.md", "notes.md", "todo.md", "plan.md", "requirements.txt"):
        return False
    return Path(p).suffix.lower() in DELIVERABLE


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
    # 2026-11-28 parity tools
    if name == "conversation_search":
        return f"Searching your past chats for “{str(a.get('query') or '')[:40]}”", str(a.get("query") or "")
    if name == "recent_chats":
        return "Looking at your recent chats", ""
    if name == "image_search":
        return f"Searching images of “{str(a.get('query') or '')[:40]}”", str(a.get("query") or "")
    if name == "computer":
        act = str(a.get("action") or "")
        what = {"screenshot": "Looking at the screen", "type": "Typing", "key": f"Pressing {a.get('text') or ''}".strip(),
                "scroll": "Scrolling", "zoom": "Zooming in on the screen", "cursor_position": "Finding the pointer",
                "wait": "Waiting"}.get(act) or ("Clicking" if "click" in act else act.replace("_", " ").capitalize() or "Using the computer")
        return f"{what} (computer)", json.dumps({k: v for k, v in a.items() if k != "text" or act != "type"})[:300]
    if name == "browser":
        act = str(a.get("action") or "")
        if act == "navigate":
            return f"Opening {str(a.get('url') or '')[:60]}", str(a.get("url") or "")
        return {"screenshot": "Looking at the page", "read_page": "Reading the page", "get_text": "Reading the page",
                "find": f"Finding “{str(a.get('query') or '')[:30]}” on the page", "type": "Typing on the page",
                "click": "Clicking on the page", "scroll": "Scrolling the page"}.get(act, f"Browser: {act}"), json.dumps(a)[:300]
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
                 web: bool = False, opts: dict | None = None):
        self.id = new_id("r_")
        self.thread = thread
        self.mode = mode
        self.text = text
        self.user_msg_id = user_msg_id
        self.attachments = attachments
        self.context = context
        self.web = web                   # composer Web toggle: internet for this message (harness decides with its config)
        self.opts = opts or {}           # 2026-11-28 parity: thinking, research, permission mode, computer/browser, connectors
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
            if ok and changed:
                await self.stream_artifact(changed)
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
            # 2026-11-29 owner ("picture load aagrapa live widget varanum"): the chat also gets the picture's own events
            # for a live "creating" card under the answer (runview.js renderPicture)
            await self.emit("picture.started", topic=str(ev.get("topic") or "")[:200])
        elif t == "picture_progress":
            await self.emit("picture.progress", phase=str(ev.get("phase") or ""), round=int(ev.get("round") or 0),
                            tokens=int(ev.get("tokens") or 0))
        elif t == "picture_done":
            ps = getattr(self, "picture_step", None)
            if ps:
                self.picture_step = None
                probs = ev.get("problems") or []
                out = ("Checked in a browser." if not probs else "Shown with notes: " + "; ".join(probs)[:600]) \
                    if ev.get("shown") else "Could not be drawn: " + "; ".join(probs)[:600]
                await self.emit("step.finished", step_id=ps["id"], ok=bool(ev.get("shown")),
                                duration_s=round(now() - ps["t"], 1), output_preview=out, files_changed=[])
            await self.emit("picture.finished", shown=bool(ev.get("shown")))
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
            if "answer" in ev and (ev["answer"] is True or str(ev["answer"]).lower() in ("yes", "always")):
                data["approved"] = True   # 2026-11-28 audit: the card read approved, which an answer-only result never set (bug in code)
            if ev.get("comment"):             # CC2-19-5: the note the user attached to Yes or No
                data["comment"] = str(ev["comment"])[:2000]
            await self.emit("approval.resolved", request_id=ev.get("request_id"), auto=False, **data)
        elif t == "approval_auto":
            await self.emit("notice", kind="hook", name="auto_approval",
                            text=f"{'Allowed' if ev.get('approved') else 'Blocked'} automatically: {ev.get('action', '')}")
        elif t == "final":
            self.final_text = ev.get("text") or ""
            self.stopped_by = ev.get("stopped_by") or "answer"
            if ev.get("reason") == "context_full":      # harness R15: the UI offers "New chat" (ha-11647753:15-21,33)
                self.stopped_by = "context_full"
            if self.hold and not self.answer:
                await self.say(self.hold)
                self.hold = ""
            await self.close_verify()
        elif t == "notice":            # 2026-11-28 parity: sandbox down, thinking kept on at Extra high/Max, ...
            await self.emit("notice", kind="hook", name=str(ev.get("kind") or "notice"), text=str(ev.get("text") or "")[:600])
        elif t == "computer_action":   # 2026-11-28: the app shows that computer use is on (Claude Code computer-use:115-119)
            await self.emit("computer.action", action=str(ev.get("action") or "")[:40], title=str(ev.get("title") or "")[:120])
        elif t == "permission_mode":   # plan approved -> the composer's chip follows (permission-modes.md)
            await self.emit("permission.mode", mode=str(ev.get("mode") or "ask"), by=str(ev.get("by") or ""))
        elif t == "past_chats":        # past-chat citations: each chat found, a link back (ha-11817273:96-97)
            chats = [c for c in (ev.get("chats") or []) if isinstance(c, dict) and c.get("chat_id")]
            if chats:
                # the chat's own name in the list (the harness only knows the first message)
                await self.emit("past_chats", chats=[{"id": str(c["chat_id"]), "title": ((THREADS.get(str(c["chat_id"])) or {}).get("title") or str(c.get("title") or ""))[:120],
                                                      "date": str(c.get("date") or "")} for c in chats[:10]])
        elif t == "image_results":     # web image results (ha-10684626:37-44)
            imgs = [i for i in (ev.get("images") or []) if isinstance(i, dict) and str(i.get("image_url", "")).startswith("http")]
            if imgs:
                await self.emit("images", query=str(ev.get("query") or ""), images=[{
                    "title": str(i.get("title") or "")[:140], "src": i["image_url"], "page": str(i.get("source_url") or "")}
                    for i in imgs[:12]])
        elif t == "mcp_app":            # interactive connector (MCP Apps, ha-13454812): the view goes to the UI to render
            html = str(ev.get("html") or "")
            if html and len(html) <= 2_000_000:
                await self.emit("mcp_app", server=str(ev.get("server") or ""), tool=str(ev.get("tool") or ""),
                                tool_remote=str(ev.get("tool_remote") or ""), call_id=str(ev.get("call_id") or ""),
                                uri=str(ev.get("uri") or ""), html=html, csp=ev.get("csp") or {},
                                prefers_border=ev.get("prefers_border"), tool_input=ev.get("tool_input"),
                                tool_result=ev.get("tool_result"), is_error=bool(ev.get("is_error")))
        elif t == "mcp_app_error":
            await self.emit("notice", kind="hook", name="mcp_app_error",
                            text=f"The {ev.get('server', '')} app could not be shown: {str(ev.get('error') or '')[:200]}")
        elif t == "mcp_auth":
            await self.emit("notice", kind="hook", name="mcp_auth",
                            text=f"{ev.get('server', '')}: {'signed in' if ev.get('status') == 'signed_in' else ev.get('status')}")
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
        # 2026-11-29 (chat t_7d46e63f49, bug reproduced from its record): the model rendered JOLT-Perplexity.pdf next to
        # the deck to check it, the PDF became an artifact card, then the model deleted it; the card stayed and opened
        # an error. A file this run made and then removed is no longer one of its files: its card goes away.
        gone = [p for p in self.files_before if p not in cur and (p in self.changed or p in self.artifacts)]
        self.files_before = cur
        for p in changed:
            self.changed[p] = cur[p][1]
            if self.thread.get("folder"):
                self.thread.setdefault("made", {})[p] = cur[p][1]     # the Files panel of a folder chat
        for p in gone:
            self.changed.pop(p, None)
            (self.thread.get("made") or {}).pop(p, None)
            if self.artifacts.pop(p, None) is not None:
                await self.emit("artifact.removed", path=p)
        return changed

    def mem_on(self) -> bool:
        """Memory for this chat: the account switch, the chat's own "+ > Memory" (set when it starts) and incognito
        (ha-11817273:44-61, 82)."""
        t = self.thread
        return mem_enabled() and t.get("memory", True) is not False and not t.get("incognito")

    def extra_body(self, per_message: bool = True) -> dict:
        """The 2026-11-28 parity fields for the harness (absent = its old behaviour)."""
        o, t, st = self.opts, self.thread, settings_get()
        d: dict = {}
        if per_message:
            if "thinking" in o:
                d["thinking"] = bool(o["thinking"])
            if o.get("research"):
                d["research"] = True
            if o.get("permission_mode") in PERM_MODES:
                d["permission_mode"] = o["permission_mode"]
            if o.get("computer_use"):
                d["computer_use"] = True
            if o.get("browser") in ("pane", "chrome", "auto"):     # auto = preferred browser (2026-11-28, ha-16607400)
                d["browser"] = o["browser"]
            if o.get("output") in ("doc", "deck", "slides", "sheet", "pdf", "page", "dash", "diagram", "react"):
                d["output"] = o["output"]          # the message box's Output (ha-17153992:54); the harness adds how
            if isinstance(o.get("mcp_off"), list):
                d["mcp_off"] = [str(x)[:64] for x in o["mcp_off"]][:50]
        if t.get("incognito"):
            d["incognito"] = True
        d["past_chats"] = bool(st.get("past_chats")) and self.mem_on()
        d["file_tools"] = bool(st.get("file_tools"))
        d["memory_sensitive"] = bool(st.get("memory_sensitive"))
        pr = PROJECTS.get(t.get("project") or "")
        if pr:
            # Claude project memory: its own memory, plus the account memory unless "Use account memory" is off
            d["memory_scope"] = f"project:{pr['id']}"
            d["account_memory"] = pr.get("account_memory", True) is not False
        return d

    async def stream_artifact(self, paths: list[str]) -> None:
        """Claude shows an artifact as soon as it is made (ha-17153992:60,65): a deliverable file appears beside the
        chat when the tool that wrote it ends, not only when the answer names it at the end."""
        for p in paths:
            if p in self.artifacts or not is_deliverable(p):
                continue
            size = self.changed.get(p, 0)
            self.artifacts[p] = {"path": p, "size": size, "mime": mime_of(p)}
            await self.emit("artifact", path=p, size=size, mime=mime_of(p), url=f"/api/threads/{self.thread['id']}/files/{p}")

    async def offer_files(self) -> None:
        """Download cards only for the files the user asked for: the answer's last "Files: ..." line (system prompt <final_answer>),
        else the file names in the user's own message. Helper scripts and data files stay in the Files panel."""
        lines = FILES_LINE.findall(self.answer)
        wanted = (lines[-1] if lines else self.text).lower()
        for p, size in self.changed.items():
            # an explainer video (render_animation) is part of the answer, like a picture: the tool tells the model
            # the chat shows it by itself and not to name it, so it is always offered (2026-11-05: two videos made
            # for a static-electricity doubt never appeared)
            if p in self.artifacts:
                continue
            # 2026-11-29 (owner: "research result la ethuku ivalo .md files?", chat t_684e5be92e): the answer's Files line
            # named only the report, but every other .md the run wrote (the research subagents' evidence notes
            # research/01-paper.md ...) passed is_deliverable and got a card too. When the answer has a Files line, it
            # alone decides, as this docstring and <final_answer> say; is_deliverable is only the fallback without one.
            if Path(p).name.lower() in wanted or Path(p).suffix.lower() in (".mp4", ".webm") or (not lines and is_deliverable(p)):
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
                "attachments": attachments, "web": self.web, "queue_only": True, "memory": self.mem_on(),
                **self.extra_body(per_message=False),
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
            # SEC-27 / M-05: screen project instructions before injecting into model prompt
            pr_instr = pr["instructions"].strip()
            pr_dec = screen_input(pr_instr)
            pr_blocks = pr_dec.blocks_model() if callable(pr_dec.blocks_model) else pr_dec.blocks_model
            if pr_blocks:
                self.status = "blocked"
                self.answer = reply_text(pr_dec)
                await self.emit("run.blocked", reply=self.answer, category=getattr(pr_dec.category, "value", None) or "")
                return
            # Claude Projects: the project's instructions apply to every chat in it
            task = (f"Project instructions (set by the user for every chat in the project \"{pr['name']}\"):\n"
                    f"{pr_instr}\n\n" + task)
        # ARCNAVE: "/name ..." at the start of the typed text names skills to load (Claude Code user-invoked skills); sent
        # apart because older chat context may come before the text. The harness keeps only real skill names.
        # a design system picked for this message goes next to the question (ha-17153992.txt:61)
        ds = ds_load().get(str(self.opts.get("design") or "")) if self.opts.get("design") else None
        if ds:
            task = task + "\n\n" + ds_note(ds)
        skills = re.findall(r"/([a-z0-9][a-z0-9-]*)", (re.match(r"\s*(?:/[a-z0-9][a-z0-9-]*\s*)+", self.text) or [""])[0])
        body = {"model": "arcnave", "stream": True, "session_id": self.session, "effort": EFFORT[self.mode],
                **self.model_arg(), "skills": skills,
                "workspace": tid, "messages": [{"role": "user", "content": task}], "attachments": self.attachments,
                "include_reasoning": True, "web": self.web,
                # memory off: the harness injects no memory and writes no session note for this message
                "memory": self.mem_on(), **self.extra_body(),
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
                # BR-04: wait for receipt ONLY on normal stream completion, never on CancelledError or HTTP error
                with contextlib.suppress(asyncio.TimeoutError):
                    await asyncio.wait_for(self.saw_receipt.wait(), 5)
                await asyncio.sleep(0.15)           # brief drain for trailing bus events (final, receipt)
            finally:
                opened.cancel()
                bus_task.cancel()
                with contextlib.suppress(BaseException):
                    await bus_task
        await self.close_verify()
        if self.stopped_by == "error":
            raise HarnessError(*run_error(getattr(self, "receipt_text", "")))
        if not self.answer.strip() and self.final_text:
            await self.say(self.final_text)
        if not self.answer.strip():
            await self.say("(The agent finished without writing an answer. Open the steps above to see what it did.)")
        # SEC-27 / M-05: screen assistant output before finalizing
        out_dec = screen_output(self.answer, streamed=True)
        if not out_dec.ok:
            self.status = "blocked"
            self.answer = reply_text(out_dec)
            await self.emit("run.blocked", reply=self.answer, category=getattr(out_dec.category, "value", None) or "")
            return
        if footer:
            await self.say("\n\n" + footer)
        await self.diff_files()
        await self.offer_files()
        for p in list(self.artifacts):
            f = ws_file(self.thread["id"], p)
            if f and f.is_file():
                with contextlib.suppress(OSError):
                    ver_add(self.thread["id"], p, f.read_bytes(), "model")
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
            t["runs"][self.id] = {"status": self.status, "mode": self.mode, "web": self.web,
                                  "events": coalesce_deltas(self.events)}  # BR-12: compact deltas before persisting
            t["running_run"] = None
            t["updated_at"] = now()
            save(t)
            with contextlib.suppress(Exception):
                (DATA / "runs" / f"{self.id}.jsonl").unlink(missing_ok=True)   # the thread file holds it now
            # a finished run leaves memory after 10 minutes; its events live in the thread file (audit 2026-11-07 F05)
            asyncio.get_running_loop().call_later(600, RUNS.pop, self.id, None)
            if self.after and self.status == "done":  # BR-11: do not auto-fire queued messages after cancel/error/block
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
    """Change one line of the memory file under a cross-process file lock and atomic replace (BR-06)."""
    p = mem_off_file() if not mem_enabled() else mem_file()
    with _file_lock(p.with_name(p.name + ".lock")):
        lines = p.read_text(encoding="utf-8").splitlines() if p.exists() else ["# Memory"]
        if old_line is None:
            lines.append(new_line or "")
        elif old_line in lines:
            i = lines.index(old_line)
            lines[i:i + 1] = [] if new_line is None else [new_line]
        else:
            return False
        atomic_write_text(p, "\n".join(lines) + "\n")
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
    with contextlib.suppress(Exception):
        cleanup_stale_files()
    _BG_TASKS.clear()
    _BG_TASKS.append(asyncio.create_task(schedule_memory_consolidation()))
    _BG_TASKS.append(asyncio.create_task(learn_memory_tool()))
    _BG_TASKS.append(asyncio.create_task(sched_loop()))          # 2026-11-28 parity: scheduled tasks (ha-13854387)
    with contextlib.suppress(Exception):
        await share_server_sync()               # shared chat links (ha-9547008), only when there are any
    try:
        yield
    finally:
        # M-12: graceful shutdown — cancel active runs, background tasks, share server, and reap child processes
        run_tasks = []
        for r in list(RUNS.values()):
            if getattr(r, "task", None) and not r.task.done():
                r.task.cancel()
                run_tasks.append(r.task)
        for tsk in list(_BG_TASKS):
            if not tsk.done():
                tsk.cancel()
        if run_tasks or _BG_TASKS:
            with contextlib.suppress(BaseException):
                await asyncio.wait_for(
                    asyncio.gather(*run_tasks, *_BG_TASKS, return_exceptions=True),
                    timeout=5.0,
                )
        global _share_srv
        if _share_srv:
            _share_srv.close()
            with contextlib.suppress(Exception):
                await asyncio.wait_for(_share_srv.wait_closed(), timeout=2.0)
            _share_srv = None
        for proc in list(_ACTIVE_PROCS):
            with contextlib.suppress(Exception):
                if proc.returncode is None:
                    proc.kill()
                    await asyncio.wait_for(proc.wait(), timeout=2.0)
            _ACTIVE_PROCS.discard(proc)


app = FastAPI(docs_url=None, redoc_url=None, openapi_url=None, lifespan=lifespan)


def is_https_req(req: Request) -> bool:
    """Detect HTTPS directly or via trusted reverse proxy X-Forwarded-Proto (M-09, M-10)."""
    if req.url.scheme == "https":
        return True
    xfp = (req.headers.get("x-forwarded-proto") or "").split(",")[0].strip().lower()
    return xfp == "https"


def client_ip(req: Request) -> str:
    if TRUST_PROXY:
        xff = (req.headers.get("x-forwarded-for") or "").split(",")[0].strip()
        if xff:
            return xff
    return req.client.host if req.client else "127.0.0.1"


def session_of(req: Request) -> dict | None:
    tok = req.cookies.get("arc_session")
    if not tok:
        return None
    h = hashlib.sha256(tok.encode()).hexdigest()
    s = SESSIONS.get(h)
    if not s:
        return None
    # BR-18 / M-09: enforce runtime session TTL expiry
    if time.time() - float(s.get("created") or 0) > SESSION_DAYS * 86400:
        SESSIONS.pop(h, None)
        with contextlib.suppress(OSError):
            save_sessions()
        return None
    return s


def _user_of(req: Request) -> dict:
    s = session_of(req)
    if s and isinstance(s.get("user"), dict):
        return s["user"]
    return USER


def _can_access_thread(t: dict, user: dict) -> bool:
    """Tenant isolation when multi-user mode (ARCNAVE_USERS_JSON) is configured (M-09)."""
    if len(USERS) <= 1 or user.get("role") == "admin":
        return True
    owner = t.get("owner_id")
    return not owner or owner == user.get("id")


LOOPBACK_HOSTS = ("127.0.0.1", "localhost", "::1")
_LOOPBACK_HOST_RE = re.compile(r"^(?:localhost|127\.0\.0\.1|\[::1\])(?::(\d{1,5}))?$")
_HOST_PORT_RE = re.compile(r"^([a-z0-9.-]+|\[[0-9a-f:]+\])(?::(\d{1,5}))?$")


def host_is_loopback(host: str) -> bool:
    """Strict full-string Host header check for loopback only (BR-02): rejects `[::1]evil.com`."""
    h = (host or "").strip().lower()
    m = _LOOPBACK_HOST_RE.fullmatch(h)
    if not m:
        return False
    if m.group(1) is not None:
        port = int(m.group(1))
        if not (1 <= port <= 65535):
            return False
    return True


def host_is_allowed(host: str) -> bool:
    """Allow loopback hosts plus any explicit ARCNAVE_ALLOWED_HOSTS behind a TLS reverse proxy (BR-02, M-10)."""
    if host_is_loopback(host):
        return True
    if not ALLOWED_HOSTS:
        return False
    h = (host or "").strip().lower()
    m = _HOST_PORT_RE.fullmatch(h)
    if not m:
        return False
    if m.group(2) is not None and not (1 <= int(m.group(2)) <= 65535):
        return False
    return m.group(1) in ALLOWED_HOSTS


_EMBEDDABLE_PATH_RE = re.compile(r"^/api/(?:threads/[^/]+/(?:view|render)/|uploads/[^/]+/render$|slides/)")


@app.middleware("http")
async def auth_mw(req: Request, call_next):
    p = req.url.path
    # BR-02 / M-10: strict Host validation against DNS rebinding while supporting ARCNAVE_ALLOWED_HOSTS
    if not host_is_allowed(req.headers.get("host", "")):
        return err(403, "FORBIDDEN", "This address is not served here.")
    if p.startswith("/api/") and p not in ("/api/auth/login", "/api/health"):
        s = session_of(req)
        if not s:
            return err(401, "AUTH", "Please sign in.")
        # constant-time compare (Python docs, secrets.compare_digest: "reduce the risk of timing attacks")
        if req.method not in ("GET", "HEAD") and not secrets.compare_digest(str(req.headers.get("x-csrf-token") or ""), s["csrf"]):
            return err(403, "FORBIDDEN", "Missing or wrong CSRF token.")
    res = await call_next(req)
    # M-10: baseline security headers on all responses
    res.headers.setdefault("X-Content-Type-Options", "nosniff")
    res.headers.setdefault("Referrer-Policy", "no-referrer")
    if not _EMBEDDABLE_PATH_RE.match(p):
        res.headers.setdefault("X-Frame-Options", "DENY")
    if is_https_req(req):
        res.headers.setdefault("Strict-Transport-Security", "max-age=31536000; includeSubDomains")
    if not p.startswith("/api/") and p not in ("/livez", "/readyz"):
        res.headers["Cache-Control"] = "no-cache"
    return res


@app.get("/livez")
async def livez():
    """M-12: fast process liveness probe (no upstream model/harness calls)."""
    return {"ok": True, "pid": os.getpid()}


@app.get("/readyz")
async def readyz():
    """M-12: bounded readiness probe checking harness connectivity."""
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(connect=1.5, read=2.5, write=1.5, pool=1.5)) as c:
            r = await c.get(f"{HARNESS}/health", headers=HHEAD)
        if r.status_code == 200:
            return {"ok": True, "harness": "up"}
    except Exception:
        pass
    return JSONResponse({"ok": False, "harness": "down"}, status_code=503)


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
async def health(model: str = ""):
    # 2026-11-28 (owner's screenshot: Qwen 3.8 Flash picked, "model server is not answering"): the model the message box
    # will use is the one probed, not only the harness's default row
    params = {"model": model[:80]} if model else None
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=8) as c:
            h = (await c.get(f"{HARNESS}/health", headers=HHEAD, params=params)).json()
        return {"model": "up" if h.get("ok") else "down", "sandbox": h.get("sandbox"), "harness": "up", "llm": h.get("model")}
    except Exception:
        return {"model": "down", "harness": "down"}


@app.post("/api/auth/login")
async def login(req: Request):
    # ARCNAVE 2026-11-25 (hardening): only a JSON request, which a cross-site HTML form cannot send without a CORS
    # preflight (OWASP CSRF prevention cheat sheet, "custom request headers" / content type); the UI sends JSON.
    if not (req.headers.get("content-type") or "").lower().startswith("application/json"):
        return err(415, "UNSUPPORTED", "Send the sign-in as JSON.")
    ip = client_ip(req)
    t_now = time.time()
    # M-09: per-IP brute-force lockout
    if _LOGIN_LOCKED.get(ip, 0) > t_now:
        audit_log("auth.locked", ip=ip)
        return err(429, "RATE_LIMITED", "Too many failed sign-in attempts. Wait a few minutes and try again.", True)
    body = await req.json()
    await asyncio.sleep(0.3)
    req_login = str((body or {}).get("login") or "").strip()
    req_pass = str((body or {}).get("password") or "")
    u = USERS.get(req_login)
    if not u or not verify_password(req_pass, u["password"]):
        fails = [ts for ts in _LOGIN_FAILS.get(ip, []) if t_now - ts < LOGIN_WINDOW_S]
        fails.append(t_now)
        _LOGIN_FAILS[ip] = fails
        if len(fails) >= LOGIN_MAX_ATTEMPTS:
            _LOGIN_LOCKED[ip] = t_now + LOGIN_LOCKOUT_S
            _LOGIN_FAILS.pop(ip, None)
            audit_log("auth.lockout", ip=ip, login=req_login)
        else:
            audit_log("auth.failure", ip=ip, login=req_login)
        return err(401, "AUTH", "That user name and password do not match.")
    _LOGIN_FAILS.pop(ip, None)
    _LOGIN_LOCKED.pop(ip, None)
    # Prune expired sessions before creating a new one (M-09)
    cutoff = t_now - SESSION_DAYS * 86400
    for h_old in [h_k for h_k, sv in SESSIONS.items() if float(sv.get("created") or 0) <= cutoff]:
        SESSIONS.pop(h_old, None)
    tok, csrf = secrets.token_urlsafe(32), secrets.token_urlsafe(16)
    public_user = {k: v for k, v in u.items() if k != "password"}
    SESSIONS[hashlib.sha256(tok.encode()).hexdigest()] = {"csrf": csrf, "created": t_now, "user": public_user}
    save_sessions()
    audit_log("auth.login", ip=ip, login=req_login, user_id=public_user["id"])
    r = JSONResponse({"user": public_user, "csrf": csrf})
    r.set_cookie("arc_session", tok, httponly=True, samesite="lax", secure=is_https_req(req),
                 max_age=SESSION_DAYS * 86400, path="/")
    return r


@app.post("/api/auth/logout")
async def logout(req: Request):
    tok = req.cookies.get("arc_session")
    if tok:
        s = SESSIONS.pop(hashlib.sha256(tok.encode()).hexdigest(), None)
        save_sessions()
        audit_log("auth.logout", ip=client_ip(req), login=(s or {}).get("user", {}).get("login"))
    r = Response(status_code=204)
    r.delete_cookie("arc_session", path="/")
    return r


@app.get("/api/me")
async def me(req: Request):
    s = session_of(req) or {}
    u = s.get("user") if isinstance(s.get("user"), dict) else USER
    return {**u, "csrf": s.get("csrf", ""), "modes_allowed": list(EFFORT), "settings": {"memory": mem_enabled()}}


def thread_row(t: dict) -> dict:
    return {"id": t["id"], "title": t["title"], "updated_at": t["updated_at"], "created_at": t["created_at"],
            "pinned": t["pinned"], "project": t["project"], "folder": t.get("folder"), "model": t.get("model") or "", "running": bool(t["running_run"]),
            # a run waiting for the user's OK (Claude Code Projects: the Overview marks threads "Waiting on you")
            "needs_input": bool(t["running_run"] and getattr(RUNS.get(t["running_run"]), "pending_approvals", None)),
            "memory": t.get("memory", True) is not False, "incognito": bool(t.get("incognito")),
            "scheduled": t.get("scheduled") or None}


def folder_of(body: dict) -> str | None:
    """SEC-4: Restrict folder selection strictly to configured/registered workspace roots with realpath containment."""
    f = body.get("folder")
    if not isinstance(f, str) or not f.strip():
        return None
    try:
        real = Path(os.path.realpath(os.path.expanduser(f.strip())))
    except OSError:
        return None
    if not real.is_dir():
        return None
    # Reject filesystem roots (e.g. / or C:\)
    if real == real.parent:
        return None
    real_posix = real.as_posix().lower()
    for pref in _SENSITIVE_ABS_PREFIXES:
        if real_posix == pref or real_posix.startswith(pref + "/"):
            return None
    for part in real.parts:
        if part.lower() in _SENSITIVE_DIR_NAMES:
            return None
    allowed_roots = _configured_allowed_roots()
    for root in allowed_roots:
        with contextlib.suppress(ValueError, OSError):
            if real == root or real.is_relative_to(root):
                return str(real)
    return None


@app.get("/api/threads")
async def list_threads(q: str = ""):
    rows = [t for t in THREADS.values() if not t["deleted"] and not t.get("incognito")]   # incognito: never listed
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
        if t["deleted"] or t.get("incognito"):
            continue
        for rid, r in (t.get("runs") or {}).items():
            for ev in r.get("events") or []:
                if ev.get("event") == "artifact" and ev.get("path"):
                    out.append({"thread_id": t["id"], "thread_title": t["title"], "path": ev["path"], "size": ev.get("size"),
                                "mime": ev.get("mime"), "url": ev.get("url"), "at": ev.get("ts") or t["updated_at"],
                                "project": t.get("project"), "folder": t.get("folder")})
    seen, rows = set(), []
    meta = art_meta()
    for a in sorted(out, key=lambda x: -(x["at"] or 0)):
        k = (a["thread_id"], a["path"])
        if k in seen:
            continue
        seen.add(k)
        m = meta.get(f"{a['thread_id']}|{a['path']}") or {}
        if m.get("hidden"):
            continue
        f = ws_file(a["thread_id"], a["path"])          # 2026-11-29: a file that is gone is not listed (drop_gone_files)
        if not (f and f.is_file()):
            continue
        a["title"] = m.get("title") or ""
        a["pinned"] = bool(m.get("pinned"))
        a["versions"] = len(ver_list(a["thread_id"], a["path"]))
        rows.append(a)
    rows.sort(key=lambda a: not a["pinned"])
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
        pr.pop("managed_folder", None)
    if "description" in body:
        pr["description"] = str(body.get("description") or "")[:500]
    for k in ("account_memory", "archived", "starred"):
        if k in body:
            pr[k] = bool(body[k])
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
async def delete_project(pid: str, chats: int = 0):
    """The project goes; its chats stay, outside any project, unless the user also chose to delete them (Claude asks
    before deleting chats with it, ha-9519177:80-91)."""
    if PROJECTS.pop(pid, None) is None:
        return err(404, "NOT_FOUND", "This project does not exist.")
    for t in THREADS.values():
        if t.get("project") == pid:
            t["project"] = "default"
            if chats:
                t["deleted"] = True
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


def drop_gone_files(tid: str, events: list[dict]) -> list[dict]:
    """2026-11-29: a stored chat shows no card for a file that is no longer in its workspace (the model deleted a check
    render, chat t_7d46e63f49; or the user removed it), the same rule diff_files applies while the run is live."""
    alive: dict[str, bool] = {}

    def here(p: str) -> bool:
        if p not in alive:
            f = ws_file(tid, p)
            alive[p] = bool(f and f.is_file())
        return alive[p]
    out = []
    for e in events:
        ev = e.get("event")
        if ev == "artifact" and e.get("path") and not here(e["path"]):
            continue
        if ev == "run.completed" and isinstance(e.get("files"), list):
            e = {**e, "files": [p for p in e["files"] if here(p)]}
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
            row["run"] = {"id": m["run_id"], "status": r["status"], "mode": r["mode"],
                          "events": drop_gone_files(tid, coalesce_deltas(r["events"]))}
        if m["role"] == "user":
            b = branch_rows(t).get(m.get("slot") or m["id"])
            if b and b["count"] > 1:
                row["branch"] = b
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
    if "project" in body:                     # Claude: add a chat to a project, move it, or take it out (ha-9519177:48-51)
        pid = body.get("project") or "default"
        if pid != "default" and pid not in PROJECTS:
            return err(404, "NOT_FOUND", "That project does not exist.")
        if t.get("incognito"):
            return err(400, "BAD_REQUEST", "Incognito chats cannot go into a project.")
        t["project"] = pid
        t["updated_at"] = now()
    save(t)
    return thread_row(t)


@app.delete("/api/threads/{tid}")
async def delete_thread(tid: str):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    # BR-11: cancel any active run on this thread before marking deleted
    rid = t.get("running_run")
    if rid and rid in RUNS:
        run_obj = RUNS[rid]
        if getattr(run_obj, "task", None) and not run_obj.task.done():
            run_obj.task.cancel()
    t["deleted"] = True
    save(t)
    audit_log("thread.delete", thread_id=tid)
    # 2026-11-28 audit: a deleted chat's shared links stop working (ha-9547008:81 "If you delete the artifact: Everyone
    # you invited loses access."); before, its snapshot stayed served
    sh = shares()
    gone = [k for k, v in sh.items() if v.get("thread_id") == tid]
    if gone:
        for k in gone:
            sh.pop(k)
            with contextlib.suppress(OSError):
                (DATA / "shares" / f"{k}.html").unlink()
        shares_save(sh)
        await share_server_sync()
    return Response(status_code=204)


async def sse_from(run: Run, after: int):
    i = max(0, int(after))  # BR-08: guard negative Last-Event-ID
    while True:
        while i < len(run.events):
            ev = run.events[i]
            i += 1
            yield f"id: {ev['seq']}\nevent: {ev['event']}\ndata: {json.dumps(ev, ensure_ascii=False)}\n\n"
            if ev["event"] in TERMINAL:
                return
        if run.status != "running":  # BR-08: never spin forever if a run ended without a terminal event
            return
        try:
            async with run.cond:
                await asyncio.wait_for(
                    run.cond.wait_for(lambda: len(run.events) > i or run.status != "running"),
                    15,
                )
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
    if tid == "new":
        # set when the chat starts and never changed after (ha-11817273:44-61; incognito ha-11817273:21-22, 82)
        t["memory"] = body.get("memory") is not False
        t["incognito"] = bool(body.get("incognito")) and not pr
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
    edit_slot = None
    if body.get("regenerate_of"):
        idx = next((i for i, m in enumerate(t["messages"]) if m["id"] == body["regenerate_of"]), None)
        if idx is None or t["messages"][idx]["role"] != "assistant":
            return err(400, "BAD_REQUEST", "Nothing to regenerate.")
        user_msg = next((m for m in reversed(t["messages"][:idx]) if m["role"] == "user"), None)
        if user_msg is None:  # BR-05: avoid StopIteration 500 if no preceding user message exists
            return err(400, "BAD_REQUEST", "Nothing to regenerate.")
        uidx = t["messages"].index(user_msg)
        # 2026-11-25 (UI premium plan phase 3): the replaced answer is kept as an earlier version of this question's
        # answer, shown with < 1/N > arrows (Claude "Try again" keeps 1/N versions; ChatGPT keeps regenerated answers).
        # Its run events stay in t["runs"] as before.
        old = t["messages"][idx]
        vers = t.setdefault("versions", {}).setdefault(user_msg["id"], [])
        vers.append({k: old.get(k) for k in ("id", "text", "run_id", "created_at", "model", "mode")})
        del vers[:-10]
        if len(t["messages"]) > idx + 1:
            # 2026-11-28 audit: Try again on an earlier answer kept only that answer and dropped the later turns; the
            # question and everything after it stay as a branch, as the edit path does (Claude: < k/N >, ha-16761823:56)
            slot = user_msg.get("slot") or user_msg["id"]
            b = t.setdefault("branches", {}).setdefault(slot, {"alts": [None], "cur": 0})
            b["alts"][b["cur"]] = [dict(m) for m in t["messages"][uidx:]]
            b["alts"].append(None)
            b["cur"] = len(b["alts"]) - 1
            if len(b["alts"]) > 10:
                drop = len(b["alts"]) - 10
                b["alts"] = b["alts"][drop:]
                b["cur"] -= drop
            user_msg["slot"] = slot
        del t["messages"][idx:]
        text, atts = user_msg["text"], [a["hash"] for a in user_msg.get("attachments", [])]
        t["gen"] += 1
        context = context_of(t["messages"][:uidx])
    else:
        # BR-05: validate non-empty text and target user message BEFORE mutating thread messages/branches
        if not text:
            return err(400, "BAD_REQUEST", "Type a message first.")
        if body.get("edit_of"):
            idx = next((i for i, m in enumerate(t["messages"]) if m["id"] == body["edit_of"]), None)
            if idx is None or t["messages"][idx].get("role") != "user":
                return err(400, "BAD_REQUEST", "The message to edit was not found.")
            # 2026-11-28 parity: the old question and everything after it stay as a branch of this message (Claude keeps
            # each edit as a version, < k/N >; ha-16761823:56), instead of being deleted
            slot = edit_slot = t["messages"][idx].get("slot") or t["messages"][idx]["id"]
            b = t.setdefault("branches", {}).setdefault(slot, {"alts": [None], "cur": 0})
            b["alts"][b["cur"]] = t["messages"][idx:]
            b["alts"].append(None)
            b["cur"] = len(b["alts"]) - 1
            if len(b["alts"]) > 10:              # the oldest go
                drop = len(b["alts"]) - 10
                b["alts"] = b["alts"][drop:]
                b["cur"] -= drop
            del t["messages"][idx:]
            t["gen"] += 1
            context = context_of(t["messages"])
        if not body.get("edit_of") and t.pop("needs_context", False):
            context = context_of(t["messages"])   # after a branch switch the new harness session needs the turns before
        atts = [h for h in body.get("attachments") or [] if h in UPLOADS]
        user_msg = {"id": new_id("m_"), "role": "user", "text": text[:20000], "created_at": now(),
                    "attachments": [{"hash": h, "name": UPLOADS[h]["name"], "size": UPLOADS[h]["size"], "mime": UPLOADS[h]["mime"]}
                                    for h in atts]}
        if edit_slot:
            user_msg["slot"] = edit_slot
        t["messages"].append(user_msg)
    opts = {k: body[k] for k in ("thinking", "research", "permission_mode", "computer_use", "browser", "mcp_off", "design", "output") if k in body}
    run = Run(t, mode, text, user_msg["id"], atts, context, web=bool(body.get("web")), opts=opts)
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
    """Stop one helper agent of a running answer; the answer goes on and the main agent gets the helper's partial result."""
    run = RUNS.get(rid)
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]{0,199}", agent) or ".." in agent:
        return err(400, "BAD_AGENT", "This helper is not known.")
    if not run or run.status != "running":
        return err(409, "NOT_RUNNING", "This answer has already finished.")
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(10)) as c:
            r = await c.post(f"{HARNESS}/sessions/{quote(run.session, safe='')}/subagents/{quote(agent, safe='')}/stop",
                             headers={"X-User": LOGIN, **HHEAD})
    except httpx.HTTPError:
        return err(502, "HARNESS_DOWN", "The harness is not reachable right now.", True)
    ok = r.status_code == 200 and bool(r.json().get("ok"))
    return JSONResponse({"ok": ok})


@app.post("/api/runs/{rid}/send_now")
async def send_now(rid: str):
    """Claude desktop "Send now" on a queued message: the harness cuts the model call in progress and gives the model
    the queued messages at once (a running tool finishes first)."""
    run = RUNS.get(rid)
    if not run or run.status != "running":
        return err(409, "NOT_RUNNING", "This answer has already finished.")
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(10)) as c:
            r = await c.post(f"{HARNESS}/sessions/{quote(run.session, safe='')}/send_now", headers={"X-User": LOGIN, **HHEAD})
    except httpx.HTTPError:
        return err(502, "HARNESS_DOWN", "The harness is not reachable right now.", True)
    ok = r.status_code == 200 and bool(r.json().get("ok"))
    return JSONResponse({"ok": ok})


@app.post("/api/runs/{rid}/permission_mode")
async def run_permission_mode(rid: str, req: Request):
    """2026-11-28: the picker changed while this answer runs; Claude Code applies a mode change to the running session."""
    run = RUNS.get(rid)
    if not run or run.status != "running":
        return JSONResponse({"ok": False, "next_message": True})
    body = await req.json()
    mode = str(body.get("mode") or "")
    if mode not in PERM_MODES:
        return err(400, "BAD_MODE", "Unknown permission mode.")
    run.opts["permission_mode"] = mode
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(10)) as c:
            r = await c.post(f"{HARNESS}/sessions/{quote(run.session, safe='')}/permission_mode", json={"mode": mode},
                             headers={"X-User": LOGIN, **HHEAD})
    except httpx.HTTPError:
        return err(502, "HARNESS_DOWN", "The harness is not reachable right now.", True)
    d = r.json() if r.status_code == 200 else {}
    return JSONResponse({"ok": bool(d.get("ok")), "mode": d.get("mode"), "next_message": bool(d.get("next_message"))})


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
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=15) as c:
            r = await c.post(f"{HARNESS}/approve", json=payload, headers={"X-User": LOGIN, **HHEAD})
    except httpx.HTTPError:
        return err(502, "HARNESS_DOWN", "The harness is not reachable right now.", True)
    if not r.json().get("ok"):
        return err(404, "NOT_FOUND", "This request is not waiting any more.")
    audit_log("run.approval", run_id=rid, approval_id=aid, approved=payload.get("approved"))
    return {"ok": True}


@app.post("/api/uploads")
async def upload(req: Request):
    name = Path(unquote(req.headers.get("x-filename") or "file")).name[:120]
    data = await read_body_capped(req, 30 * 1024 * 1024)  # SEC-25: stream with hard 30 MB cap
    if data is None:
        return err(413, "TOO_LARGE", "Files can be up to 30 MB.")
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
    if not h and r.status_code in (413, 415) and isinstance(m.get("error"), str):
        # 2026-11-28 (chat t_ad2287d011): the harness's own reason, e.g. a password-protected PDF, said as it is
        return err(r.status_code, "UNSUPPORTED_FILE", m["error"][:300])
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
    r = await hcall("GET", "/skills")
    if isinstance(r, dict) and isinstance(r.get("skills"), list):
        return {"skills": sorted(r["skills"], key=lambda x: str(x.get("name")))}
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
    if text:
        # SEC-27 / M-05: screen user instructions before saving
        dec = screen_input(text)
        blocks = dec.blocks_model() if callable(dec.blocks_model) else dec.blocks_model
        if blocks:
            return err(400, "BLOCKED", reply_text(dec))
    f = instructions_file()
    if text:
        atomic_write_text(f, text + "\n")
    elif f.exists():
        f.unlink()
    return {"text": text, "max": INSTRUCTIONS_MAX}


@app.get("/api/memory")
async def memory_get():
    return mem_payload()


@app.post("/api/memory")
async def memory_add(req: Request):
    text = re.sub(r"[\r\n\u2028\u2029]+", " ", str((await req.json()).get("text") or "")).strip()
    if not text:
        return err(400, "BAD_REQUEST", "Write something to remember.")
    # SEC-27 / M-05: screen memory additions before writing to MEMORY.md
    dec = screen_input(text)
    blocks = dec.blocks_model() if callable(dec.blocks_model) else dec.blocks_model
    if blocks:
        return err(400, "BLOCKED", reply_text(dec))
    mem_add(text)
    return mem_payload()


@app.patch("/api/memory/{mid}")
async def memory_edit(mid: str, req: Request):
    text = re.sub(r"[\r\n\u2028\u2029]+", " ", str((await req.json()).get("text") or "")).strip()
    if text:
        dec = screen_input(text)
        blocks = dec.blocks_model() if callable(dec.blocks_model) else dec.blocks_model
        if blocks:
            return err(400, "BLOCKED", reply_text(dec))
    for i in mem_items():
        if i["id"] == mid and text:
            new = "- " + text[:300] + (" (user claim)" if i["user_claim"] else "")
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
        f.write(json.dumps({"message_id": mid, "rating": body.get("rating"), "reason": body.get("reason"),
                            "comment": str(body.get("comment") or "")[:2000], "ts": now()},
                           ensure_ascii=False) + "\n")
    # 2026-11-25: the rating is kept on the message too, so the thumbs still show after the chat is opened again
    t = get_thread(str(body.get("thread_id") or "")) if body.get("thread_id") else None
    if t:
        m = next((x for x in t["messages"] if x["id"] == mid and x["role"] == "assistant"), None)
        if m is not None and body.get("rating") in ("up", "down", None):
            m["rating"] = body.get("rating")
            save(t)
    return {"ok": True}



# ================================================================== 2026-11-28 parity pass (apps/docs/claude-parity-audit-20261128.md)
# Each block names the Claude Help Center article it follows (docs/reference/anthropic-raw/inv/raw/APP/ha-*.txt).

# ------------------------------------------------------------------ settings: Capabilities (ha-16761823:44, ha-12111783:21)
SETTINGS_DEFAULT = {"past_chats": True, "file_tools": True, "memory_sensitive": False, "share_lan": False,
                    "share_port": 47870, "beta": True}


def settings_get() -> dict:
    out = dict(SETTINGS_DEFAULT)
    with contextlib.suppress(Exception):
        out.update(json.loads((DATA / "settings.json").read_text(encoding="utf-8")))
    return out


def settings_put(d: dict) -> dict:
    cur = settings_get()
    for k, v in d.items():
        if k in SETTINGS_DEFAULT and type(v) is type(SETTINGS_DEFAULT[k]):
            cur[k] = v
    p = DATA / "settings.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(cur), encoding="utf-8")
    tmp.replace(p)
    return cur


@app.get("/api/settings")
async def get_settings():
    return settings_get()


@app.put("/api/settings")
async def put_settings(req: Request):
    body = await req.json()
    cur = settings_put(body if isinstance(body, dict) else {})
    if "share_lan" in (body or {}) or "share_port" in (body or {}):
        await share_server_sync()
    return cur


# ------------------------------------------------------------------ branches: an edited question keeps the old answer path
# (Claude: editing a message creates a new branch; < k/N > moves between them, ha-16761823:56, ha-17153992:70)

def branch_rows(t: dict) -> dict:
    out = {}
    for slot, b in (t.get("branches") or {}).items():
        out[slot] = {"slot": slot, "count": len(b.get("alts") or []), "index": b.get("cur", 0)}
    return out


@app.post("/api/threads/{tid}/branches/{slot}")
async def switch_branch(tid: str, slot: str, req: Request):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    if t["running_run"]:
        return err(409, "THREAD_BUSY", "This chat is still answering. Stop it first.")
    b = (t.get("branches") or {}).get(slot)
    body = await req.json()
    j = body.get("index")
    if not b or not isinstance(j, int) or not 0 <= j < len(b["alts"]):
        return err(400, "BAD_REQUEST", "No such version of this message.")
    idx = next((i for i, m in enumerate(t["messages"]) if (m.get("slot") or m["id"]) == slot and m["role"] == "user"), None)
    if idx is None:
        return err(400, "BAD_REQUEST", "That message is not in the chat now.")
    if j != b["cur"]:
        b["alts"][b["cur"]] = t["messages"][idx:]
        t["messages"] = t["messages"][:idx] + list(b["alts"][j] or [])
        b["alts"][j] = None
        b["cur"] = j
        t["gen"] += 1                       # a fresh harness session, given the turns before as context
        t["needs_context"] = True
        t["updated_at"] = now()
        save(t)
    return {"ok": True}


# ------------------------------------------------------------------ artifacts: rename / pin / delete, versions, edit in place
# (Claude artifacts: open, rename, delete; versions; edit in the panel, ha-17153992:60-71)

def art_meta() -> dict:
    with contextlib.suppress(Exception):
        return json.loads((DATA / "artifact_meta.json").read_text(encoding="utf-8"))
    return {}


def art_meta_save(m: dict) -> None:
    p = DATA / "artifact_meta.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(m, ensure_ascii=False), encoding="utf-8")
    tmp.replace(p)


def ver_dir(tid: str, path: str) -> Path:
    return DATA / "versions" / tid / hashlib.sha1(path.encode("utf-8")).hexdigest()[:16]


def ver_list(tid: str, path: str) -> list[dict]:
    with contextlib.suppress(Exception):
        return json.loads((ver_dir(tid, path) / "index.json").read_text(encoding="utf-8"))
    return []


VERSION_MAX_BYTES = 20 * 1024 * 1024
VERSION_KEEP = 30


def ver_add(tid: str, path: str, data: bytes, source: str) -> None:
    """One saved copy of a file (the model's run end, or a save in the panel). The same bytes twice in a row are one."""
    if len(data) > VERSION_MAX_BYTES:
        return
    d = ver_dir(tid, path)
    d.mkdir(parents=True, exist_ok=True)
    rows = ver_list(tid, path)
    h = hashlib.sha1(data).hexdigest()
    if rows and rows[-1].get("sha1") == h:
        return
    n = (rows[-1]["n"] + 1) if rows else 1
    (d / f"{n}.bin").write_bytes(data)
    rows.append({"n": n, "at": now(), "size": len(data), "sha1": h, "source": source, "path": path})
    for old in rows[:-VERSION_KEEP]:
        with contextlib.suppress(OSError):
            (d / f"{old['n']}.bin").unlink()
    rows = rows[-VERSION_KEEP:]
    (d / "index.json").write_text(json.dumps(rows), encoding="utf-8")


def ws_file(tid: str, path: str) -> Path | None:
    root = workspace(tid).resolve()
    with contextlib.suppress(Exception):
        f = (root / path).resolve()
        if root in f.parents:
            return f
    return None


@app.patch("/api/artifacts")
async def artifact_patch(req: Request):
    body = await req.json()
    key = f"{body.get('thread_id')}|{body.get('path')}"
    m = art_meta()
    row = m.setdefault(key, {})
    if "title" in body:
        title = str(body.get("title") or "").strip()[:120]
        if title:
            row["title"] = title
        else:
            row.pop("title", None)
    if "pinned" in body:
        row["pinned"] = bool(body["pinned"])
    art_meta_save(m)
    return {"ok": True}


@app.delete("/api/artifacts")
async def artifact_delete(thread_id: str, path: str):
    t = get_thread(thread_id)
    f = ws_file(thread_id, path) if t else None
    if not t or not f:
        return err(404, "NOT_FOUND", "Artifact not found.")
    if f.is_file():
        with contextlib.suppress(OSError):
            ver_add(thread_id, path, f.read_bytes(), "deleted")     # one copy kept, so a mistake can be undone
            f.unlink()
    m = art_meta()
    m.setdefault(f"{thread_id}|{path}", {})["hidden"] = True
    art_meta_save(m)
    return Response(status_code=204)


@app.get("/api/threads/{tid}/versions/{path:path}")
async def versions_get(tid: str, path: str, n: int = 0):
    if not get_thread(tid):
        return err(404, "NOT_FOUND", "This chat does not exist.")
    rows = ver_list(tid, path)
    if not n:
        return {"versions": [{k: v for k, v in r.items() if k != "sha1"} for r in rows]}
    f = ver_dir(tid, path) / f"{n}.bin"
    if not f.is_file():
        return err(404, "NOT_FOUND", "That version is gone.")
    m = mime_of(path)
    if m == "text/html":
        m = "text/plain"
    return Response(f.read_bytes(), media_type=m + ("; charset=utf-8" if m.startswith("text/") else ""),
                    headers={"Content-Security-Policy": "default-src 'none'", "X-Content-Type-Options": "nosniff"})


@app.post("/api/threads/{tid}/versions/{path:path}")
async def version_restore(tid: str, path: str, req: Request):
    body = await req.json()
    t = get_thread(tid)
    f = ws_file(tid, path) if t else None
    src = ver_dir(tid, path) / f"{int(body.get('n') or 0)}.bin"
    if not f or not src.is_file():
        return err(404, "NOT_FOUND", "That version is gone.")
    if t["running_run"]:                 # 2026-11-28 audit: same 409 as file_put; a restore mid-run raced the model's writes
        return err(409, "THREAD_BUSY", "Wait for the answer to finish before restoring a version.")
    if f.is_file():
        ver_add(tid, path, f.read_bytes(), "before restore")
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_bytes(src.read_bytes())
    ver_add(tid, path, f.read_bytes(), f"restored v{body.get('n')}")
    return {"ok": True}


TEXT_EDIT = {".html", ".htm", ".svg", ".md", ".txt", ".csv", ".json", ".py", ".js", ".jsx", ".ts", ".tsx", ".css", ".mmd",
             ".sh", ".yaml", ".yml", ".xml", ".tex"}


@app.put("/api/threads/{tid}/files/{path:path}")
async def file_put(tid: str, path: str, req: Request):
    """The user's own edit of a text artifact in the panel (Claude: edit an artifact directly, ha-17153992:68)."""
    t = get_thread(tid)
    f = ws_file(tid, path) if t else None
    if not f or not f.is_file() or f.suffix.lower() not in TEXT_EDIT:
        return err(404, "NOT_FOUND", "Only text files made in this chat can be edited here.")
    if t["running_run"]:
        return err(409, "THREAD_BUSY", "Wait for the answer to finish before editing its files.")
    data = await read_body_capped(req, VIEW_MAX)  # SEC-25
    if data is None:
        return err(413, "TOO_LARGE", "This file is too large to edit here.")
    ver_add(tid, path, f.read_bytes(), "model")
    atomic_write_bytes(f, data)
    ver_add(tid, path, data, "you")
    return {"ok": True, "size": len(data)}


@app.post("/api/threads/{tid}/save")
async def save_visual(tid: str, req: Request):
    """A visual from an answer saved as a file of the chat (Claude: save a visual as an artifact, ha-13979539:20)."""
    t = get_thread(tid)
    body = await req.json()
    name = Path(str(body.get("name") or "visual.html")).name
    if not t or not re.fullmatch(r"[\w.-]{1,80}\.(html|svg)", name):
        return err(400, "BAD_REQUEST", "That cannot be saved.")
    data = str(body.get("text") or "").encode("utf-8")
    if not data or len(data) > VIEW_MAX:
        return err(413, "TOO_LARGE", "This visual is too large to save.")
    rel = f"visuals/{name}"
    f = ws_file(tid, rel)
    f.parent.mkdir(parents=True, exist_ok=True)
    f.write_bytes(data)
    if t.get("folder"):
        t.setdefault("made", {})[rel] = len(data)
    rid = t.get("runs") and list(t["runs"])[-1]
    if rid:                                    # listed on the Artifacts page like a file a run made
        t["runs"][rid].setdefault("events", []).append({"event": "artifact", "path": rel, "size": len(data), "mime": mime_of(rel),
                                                        "url": f"/api/threads/{tid}/files/{rel}", "ts": now()})
    save(t)
    ver_add(tid, rel, data, "you")
    return {"ok": True, "path": rel}


# ------------------------------------------------------------------ projects: page, knowledge files, move chats
# (Claude Projects: project page with its chats and knowledge, add/move chats, description, archive, ha-9519177)

def free_name(d: Path, name: str) -> Path:
    """2026-11-28 audit: an added file never overwrites one already there; it becomes "name (2).ext", as Windows
    Explorer and macOS Finder name a copy (the same name silently replaced the earlier file before)."""
    p = d / name
    stem, ext = Path(name).stem, Path(name).suffix
    n = 2
    while p.exists() and n < 10000:
        p = d / f"{stem} ({n}){ext}"
        n += 1
    return p


def project_knowledge_dir(pr: dict) -> Path:
    if pr.get("folder") and Path(pr["folder"]).is_dir():
        return Path(pr["folder"])
    d = DATA / "projects" / pr["id"] / "knowledge"
    d.mkdir(parents=True, exist_ok=True)
    pr["folder"] = str(d.resolve())
    pr["managed_folder"] = True
    save_projects()
    return d


@app.get("/api/projects/{pid}")
async def project_detail(pid: str):
    pr = PROJECTS.get(pid)
    if not pr:
        return err(404, "NOT_FOUND", "This project does not exist.")
    chats = sorted((t for t in THREADS.values() if not t["deleted"] and not t.get("incognito") and t.get("project") == pid),
                   key=lambda t: -t["updated_at"])
    files = []
    folder = Path(pr["folder"]) if pr.get("folder") else None
    if folder and folder.is_dir():
        for p in sorted(folder.iterdir(), key=lambda x: x.name.lower())[:300]:
            if p.is_file() and not p.name.startswith("."):
                st = p.stat()
                files.append({"name": p.name, "size": st.st_size, "modified": st.st_mtime, "mime": mime_of(p.name)})
    return {"project": project_row(pr), "chats": [thread_row(t) for t in chats], "files": files}


@app.post("/api/projects/{pid}/files")
async def project_file_add(pid: str, req: Request):
    """Project knowledge (ha-9519177:11-15): a file the user adds goes into the project's folder, where its chats read it.
    A project without a folder gets one of its own under the bridge data."""
    pr = PROJECTS.get(pid)
    if not pr:
        return err(404, "NOT_FOUND", "This project does not exist.")
    name = Path(unquote(req.headers.get("x-filename") or "file")).name[:120]
    if not name or name.startswith("."):
        return err(400, "BAD_REQUEST", "That file name cannot be used.")
    data = await read_body_capped(req, 30 * 1024 * 1024)  # SEC-25
    if data is None:
        return err(413, "TOO_LARGE", "Files can be up to 30 MB.")
    if not data:
        return err(400, "BAD_REQUEST", "The file is empty.")
    d = project_knowledge_dir(pr)
    p = free_name(d, name)
    atomic_write_bytes(p, data)
    name = p.name
    pr["updated_at"] = now()
    save_projects()
    return {"ok": True, "name": name, "size": len(data)}


@app.post("/api/projects/{pid}/text")
async def project_text_add(pid: str, req: Request):
    """'Add text content' to project knowledge (ha-9519177:13): saved as a Markdown file in the project folder."""
    pr = PROJECTS.get(pid)
    if not pr:
        return err(404, "NOT_FOUND", "This project does not exist.")
    body = await req.json()
    title = re.sub(r"[^\w .-]+", " ", str(body.get("title") or "Notes")).strip()[:60] or "Notes"
    text = str(body.get("text") or "")
    if not text.strip():
        return err(400, "BAD_REQUEST", "Write something first.")
    if len(text.encode("utf-8")) > 2 * 1024 * 1024:  # SEC-25: cap project text note to 2 MB
        return err(413, "TOO_LARGE", "Text notes can be up to 2 MB.")
    d = project_knowledge_dir(pr)
    p = free_name(d, f"{title}.md")
    atomic_write_text(p, text)
    return {"ok": True, "name": p.name}


@app.delete("/api/projects/{pid}/files/{name}")
async def project_file_delete(pid: str, name: str):
    pr = PROJECTS.get(pid)
    if not pr or not pr.get("folder"):
        return err(404, "NOT_FOUND", "File not found.")
    root = Path(pr["folder"]).resolve()
    f = (root / Path(name).name).resolve()
    if not f.is_file() or f.parent != root:
        return err(404, "NOT_FOUND", "File not found.")
    if not pr.get("managed_folder"):
        return err(403, "FORBIDDEN", "This file is in your own folder; remove it there.")
    f.unlink()
    return Response(status_code=204)


# ------------------------------------------------------------------ memory: reset, read a topic, import, export
# (ha-11817273:40-43,93-95; ha-12123587 import)

@app.post("/api/memory/reset")
async def memory_reset():
    """Reset memory: every memory is deleted, project memories too; Instructions stay (they are not memory)."""
    root = (HDATA / "memory" / HUSER).resolve()
    if root.is_dir():
        for p in list(root.iterdir()):
            if p.name.lower() == "instructions.md":
                continue
            with contextlib.suppress(OSError):
                if p.is_dir():
                    import shutil
                    shutil.rmtree(p)
                else:
                    p.unlink()
    with contextlib.suppress(OSError):
        mem_off_file().unlink()
    with contextlib.suppress(Exception):
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=10) as c:
            await c.post(f"{HARNESS}/memory/reset", headers={"X-User": LOGIN, **HHEAD}, json={})
    mem_file().parent.mkdir(parents=True, exist_ok=True)
    mem_file().write_text("# Memory\n", encoding="utf-8")
    return mem_payload()


@app.get("/api/memory/{mid}/full")
async def memory_full(mid: str):
    for i in mem_items():
        if i["id"] == mid:
            f = mem_linked_file(i["_line"])
            text = f.read_text(encoding="utf-8", errors="replace") if f else i["text"]
            return {"id": mid, "text": text, "file": f.name if f else None}
    return err(404, "NOT_FOUND", "Memory item not found.")


@app.put("/api/memory/{mid}/full")
async def memory_full_put(mid: str, req: Request):
    """Edit one topic in full: its file is rewritten in place (it used to be replaced by a one-line memory)."""
    text = str((await req.json()).get("text") or "").replace("\r\n", "\n")
    for i in mem_items():
        if i["id"] == mid:
            f = mem_linked_file(i["_line"])
            if not f:
                return await memory_edit(mid, _FakeReq({"text": text}))
            f.write_text(text.rstrip() + "\n", encoding="utf-8")
            return mem_payload()
    return err(404, "NOT_FOUND", "Memory item not found.")


class _FakeReq:
    def __init__(self, body):
        self._b = body

    async def json(self):
        return self._b


@app.post("/api/memory/import")
async def memory_import(req: Request):
    """Import memory from another assistant (ha-12123587): the pasted text, one memory per line or bullet."""
    text = str((await req.json()).get("text") or "")
    n = 0
    for raw in text.replace("\r\n", "\n").split("\n"):
        line = re.sub(r"^\s*(?:[-*•]|\d+[.)])\s*", "", raw).strip()
        if len(line) >= 3 and not line.startswith("#"):
            mem_add(line[:300])
            n += 1
            if n >= 200:
                break
    return {**mem_payload(), "imported": n}


@app.get("/api/memory/export")
async def memory_export():
    root = (HDATA / "memory" / HUSER).resolve()
    parts = []
    if root.is_dir():
        for p in sorted(root.rglob("*.md")):
            if "sessions" in p.relative_to(root).parts[:1]:
                continue
            parts.append(f"<!-- {p.relative_to(root).as_posix()} -->\n" + p.read_text(encoding="utf-8", errors="replace"))
    return Response("\n\n".join(parts) or "# Memory\n", media_type="text/markdown; charset=utf-8",
                    headers={"Content-Disposition": "attachment; filename=arcnave-memory.md"})


# ------------------------------------------------------------------ all your data in one file (ha-11817273:88, ha-15520349:32-35)

@app.get("/api/export")
async def export_all():
    import io
    import zipfile
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for t in THREADS.values():
            if t["deleted"] or t.get("incognito"):
                continue
            keep = {k: v for k, v in t.items() if k not in ("running_run", "runs")}
            z.writestr(f"chats/{t['id']}.json", json.dumps(keep, ensure_ascii=False, indent=1))
        z.writestr("projects.json", json.dumps(PROJECTS, ensure_ascii=False, indent=1))
        root = (HDATA / "memory" / HUSER)
        if root.is_dir():
            for p in root.rglob("*"):
                if p.is_file() and p.stat().st_size < 5_000_000:
                    z.write(p, "memory/" + p.relative_to(root).as_posix())
        # 2026-11-28 audit: the export promises "All your chats, projects and memory" (ha-11817273:88): project knowledge
        # files (the files the project page lists), scheduled tasks and design systems were missing
        for pid, pr in PROJECTS.items():
            pdir = Path(pr["folder"]) if pr.get("folder") else None
            if pdir and pdir.is_dir():
                for p in sorted(pdir.iterdir(), key=lambda x: x.name.lower())[:300]:
                    if p.is_file() and not p.name.startswith(".") and p.stat().st_size <= 30 * 1024 * 1024:
                        z.write(p, f"projects/{pid}/knowledge/{p.name}")
        for extra in ("schedules.json", "design_systems.json"):
            if (DATA / extra).is_file():
                z.write(DATA / extra, extra)
    return Response(buf.getvalue(), media_type="application/zip",
                    headers={"Content-Disposition": f"attachment; filename=arcnave-export-{time.strftime('%Y%m%d')}.zip"})


# ------------------------------------------------------------------ skills, connectors, plugins: the harness's own lists
# (ha-12512180 skills on/off, upload, delete; ha-11176164 connectors; ha-16761823:34 plugins)

_SAFE_SEG_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")
_SAFE_CONN_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$")


def _valid_seg(name: str, *, allow_colon: bool = False) -> bool:
    """BR-01: Prevent internal API path traversal in skill/connector/plugin names."""
    if not name or ".." in name or "/" in name or "\\" in name:
        return False
    rx = _SAFE_CONN_RE if allow_colon else _SAFE_SEG_RE
    return bool(rx.fullmatch(name))


async def hcall(method: str, path: str, **kw):
    try:
        async with httpx.AsyncClient(verify=SSL_CTX, timeout=httpx.Timeout(connect=5, read=60, write=60, pool=5)) as c:
            r = await c.request(method, f"{HARNESS}{path}", headers={"X-User": LOGIN, **HHEAD, **kw.pop("headers", {})}, **kw)
    except httpx.HTTPError as e:  # BR-15: structured 502 instead of raw 500 traceback
        return err(502, "HARNESS_DOWN", f"The harness is not reachable ({type(e).__name__}).", True)
    try:
        data = r.json()
    except Exception:
        data = {"error": r.text[:300]}
    if r.status_code >= 400:
        msg = data.get("error") if isinstance(data, dict) else None
        if isinstance(msg, dict):
            msg = msg.get("message")
        return err(r.status_code, f"HARNESS_{r.status_code}", str(msg or f"The harness said HTTP {r.status_code}.")[:300])
    return data


@app.post("/api/skills/{name}/enabled")
async def skill_enable(name: str, req: Request):
    if not _valid_seg(name):
        return err(400, "BAD_REQUEST", "Invalid skill name.")
    return await hcall("POST", f"/skills/{quote(name, safe='')}/enabled", json=await req.json())


@app.post("/api/skills/install")
async def skill_install(req: Request):
    data = await read_body_capped(req, 30 * 1024 * 1024)  # SEC-25
    if data is None:
        return err(413, "TOO_LARGE", "A skill ZIP can be up to 30 MB.")
    if not data:
        return err(400, "BAD_REQUEST", "The file is empty.")
    return await hcall("POST", "/skills/install", content=data, headers={"Content-Type": "application/zip"})


@app.delete("/api/skills/{name}")
async def skill_delete(name: str):
    if not _valid_seg(name):
        return err(400, "BAD_REQUEST", "Invalid skill name.")
    return await hcall("DELETE", f"/skills/{quote(name, safe='')}")


@app.get("/api/skills/{name}/files")
async def skill_files(name: str):
    if not _valid_seg(name):
        return err(400, "BAD_REQUEST", "Invalid skill name.")
    return await hcall("GET", f"/skills/{quote(name, safe='')}/files")


@app.get("/api/skills/{name}/file")
async def skill_file(name: str, path: str):
    if not _valid_seg(name):
        return err(400, "BAD_REQUEST", "Invalid skill name.")
    return await hcall("GET", f"/skills/{quote(name, safe='')}/file", params={"path": path})


@app.get("/api/connectors")
async def connectors_list():
    r = await hcall("GET", "/mcp/servers")
    if isinstance(r, JSONResponse):
        return {"servers": [], "error": "The harness has no connector list yet."}
    return r


# 2026-11-28 audit: ':' stays literal in connector paths ("plugin:<p>:<s>"); it is a valid path character (RFC 3986
# 3.3 pchar) and the harness matches raw path segments without decoding, so %3A never matched
@app.put("/api/connectors/{name}")
async def connector_put(name: str, req: Request):
    if not _valid_seg(name, allow_colon=True):
        return err(400, "BAD_REQUEST", "Invalid connector name.")
    return await hcall("PUT", f"/mcp/servers/{quote(name, safe=':')}", json=await req.json())


@app.delete("/api/connectors/{name}")
async def connector_delete(name: str):
    if not _valid_seg(name, allow_colon=True):
        return err(400, "BAD_REQUEST", "Invalid connector name.")
    return await hcall("DELETE", f"/mcp/servers/{quote(name, safe=':')}")


@app.post("/api/connectors/{name}/enabled")
async def connector_enable(name: str, req: Request):
    if not _valid_seg(name, allow_colon=True):
        return err(400, "BAD_REQUEST", "Invalid connector name.")
    return await hcall("POST", f"/mcp/servers/{quote(name, safe=':')}/enabled", json=await req.json())


@app.get("/api/connectors-directory")
async def connectors_directory():
    """The connectors directory (ha-11176164:6-29): servers named in the local docs, from the harness."""
    r = await hcall("GET", "/mcp/directory")
    return r if not isinstance(r, JSONResponse) else {"servers": []}


@app.post("/api/connectors/{name}/auth/start")
async def connector_auth_start(name: str):
    if not _valid_seg(name, allow_colon=True):
        return err(400, "BAD_REQUEST", "Invalid connector name.")
    return await hcall("POST", f"/mcp/servers/{quote(name, safe=':')}/auth/start", json={})


@app.post("/api/connectors/{name}/logout")
async def connector_logout(name: str):
    if not _valid_seg(name, allow_colon=True):
        return err(400, "BAD_REQUEST", "Invalid connector name.")
    return await hcall("POST", f"/mcp/servers/{quote(name, safe=':')}/logout", json={})


@app.post("/api/threads/{tid}/mcp-call")
async def mcp_call(tid: str, req: Request):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    body = await req.json()
    return await hcall("POST", "/mcp/call", json={"session_id": f"{tid}-g{t['gen']}", "server": str(body.get("server") or ""),
                                                  "tool": str(body.get("tool") or ""), "arguments": body.get("arguments") or {}})


@app.get("/api/plugins")
async def plugins_list():
    r = await hcall("GET", "/plugins")
    if isinstance(r, JSONResponse):
        return {"plugins": []}
    return r


@app.post("/api/plugins/{name}/enabled")
async def plugin_enable(name: str, req: Request):
    if not _valid_seg(name):
        return err(400, "BAD_REQUEST", "Invalid plugin name.")
    return await hcall("POST", f"/plugins/{quote(name, safe='')}/enabled", json=await req.json())


# ------------------------------------------------------------------ scheduled tasks (ha-13854387)
# Saved here; each run is its own chat (Claude: "Each scheduled task runs as its own Cowork session"), so its answer, steps
# and files are read like any chat. Cadences: hourly, daily, weekdays, weekly, manual. Runs while the app is open.

SCHEDULES: dict[str, dict] = {}
CADENCES = ("hourly", "daily", "weekdays", "weekly", "manual")


def sched_load() -> None:
    with contextlib.suppress(Exception):
        SCHEDULES.update(json.loads((DATA / "schedules.json").read_text(encoding="utf-8")))


def sched_save() -> None:
    p = DATA / "schedules.json"
    p.parent.mkdir(parents=True, exist_ok=True)
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(SCHEDULES, ensure_ascii=False, indent=1), encoding="utf-8")
    tmp.replace(p)


def sched_next(s: dict, after: float) -> float | None:
    """The next local time this task is due after `after` (None for manual)."""
    cad = s.get("cadence")
    if cad == "manual":
        return None
    hh, mm = (int(x) for x in (str(s.get("time") or "09:00") + ":0").split(":")[:2])
    lt = time.localtime(after)
    if cad == "hourly":
        base = time.mktime((lt.tm_year, lt.tm_mon, lt.tm_mday, lt.tm_hour, mm, 0, 0, 0, -1))
        return base if base > after else base + 3600
    for d in range(0, 9):
        day = time.localtime(after + d * 86400)
        at = time.mktime((day.tm_year, day.tm_mon, day.tm_mday, hh, mm, 0, 0, 0, -1))
        if at <= after:
            continue
        wd = time.localtime(at).tm_wday
        if cad == "weekdays" and wd > 4:
            continue
        if cad == "weekly" and wd != int(s.get("weekday", 0)):
            continue
        return at
    return None


def sched_row(s: dict) -> dict:
    return {**{k: v for k, v in s.items() if k != "runs"}, "runs": (s.get("runs") or [])[-20:][::-1]}


def sched_fields(body: dict, s: dict) -> str | None:
    if "name" in body:
        s["name"] = str(body.get("name") or "").strip()[:80]
    if "prompt" in body:
        s["prompt"] = str(body.get("prompt") or "").strip()[:8000]
    if "cadence" in body:
        if body["cadence"] not in CADENCES:
            return "Pick how often it runs."
        s["cadence"] = body["cadence"]
    if "time" in body:
        if not re.fullmatch(r"\d{1,2}:\d{2}", str(body["time"] or "")):
            return "The time must look like 09:00."
        s["time"] = str(body["time"])
    if "weekday" in body:
        s["weekday"] = max(0, min(6, int(body.get("weekday") or 0)))
    for k in ("model", "mode"):
        if k in body:
            s[k] = str(body.get(k) or "")[:64]
    if "approval" in body:
        s["approval"] = "auto" if body.get("approval") == "auto" else "ask"
    if "folder" in body:
        s["folder"] = folder_of(body)
    if "paused" in body:
        s["paused"] = bool(body["paused"])
    if not s.get("name") or not s.get("prompt"):
        return "Give the task a name and say what it should do."
    s["next_at"] = None if s.get("paused") else sched_next(s, now())
    return None


@app.get("/api/schedules")
async def schedules_list():
    return {"schedules": [sched_row(s) for s in sorted(SCHEDULES.values(), key=lambda x: x.get("created_at", 0))]}


@app.post("/api/schedules")
async def schedule_create(req: Request):
    s = {"id": new_id("sc_"), "created_at": now(), "cadence": "daily", "time": "09:00", "approval": "ask", "runs": [],
         "paused": False}
    e = sched_fields(await req.json(), s)
    if e:
        return err(400, "BAD_REQUEST", e)
    SCHEDULES[s["id"]] = s
    sched_save()
    return sched_row(s)


@app.patch("/api/schedules/{sid}")
async def schedule_edit(sid: str, req: Request):
    s = SCHEDULES.get(sid)
    if not s:
        return err(404, "NOT_FOUND", "This scheduled task does not exist.")
    e = sched_fields(await req.json(), s)
    if e:
        return err(400, "BAD_REQUEST", e)
    sched_save()
    return sched_row(s)


@app.delete("/api/schedules/{sid}")
async def schedule_delete(sid: str):
    if SCHEDULES.pop(sid, None) is None:
        return err(404, "NOT_FOUND", "This scheduled task does not exist.")
    sched_save()
    return Response(status_code=204)


def sched_fire(s: dict) -> dict:
    """One run: a new chat titled with the task's name, the saved prompt as its message."""
    folder = s.get("folder")
    note = ""
    if folder and not Path(folder).is_dir():   # 2026-11-28 audit: a moved/deleted folder made every run fail (bug in code)
        note = f"The folder {folder} no longer exists; this run used the chat's own workspace."
        folder = None
    t = new_thread(folder)
    t["title"] = s["name"][:120]
    t["scheduled"] = s["id"]
    if s.get("model"):
        t["model"] = s["model"]
    text = s["prompt"]
    user_msg = {"id": new_id("m_"), "role": "user", "text": text, "created_at": now(), "attachments": []}
    t["messages"].append(user_msg)
    mode = s.get("mode") if s.get("mode") in EFFORT else "think"
    run = Run(t, mode, text, user_msg["id"], [], "", web=True,
              opts={"permission_mode": "auto" if s.get("approval") == "auto" else "ask"})
    RUNS[run.id] = run
    t["running_run"] = run.id
    t["updated_at"] = now()
    save(t)
    run.task = asyncio.create_task(run.run())
    s.setdefault("runs", []).append({"at": now(), "thread_id": t["id"], "run_id": run.id, **({"note": note} if note else {})})
    del s["runs"][:-50]
    s["last_at"] = now()
    return {"thread_id": t["id"], "run_id": run.id}


@app.post("/api/schedules/{sid}/run")
async def schedule_run_now(sid: str):
    s = SCHEDULES.get(sid)
    if not s:
        return err(404, "NOT_FOUND", "This scheduled task does not exist.")
    out = sched_fire(s)
    sched_save()
    return out


async def sched_loop() -> None:
    sched_load()
    for s in SCHEDULES.values():                       # a time missed while the app was closed runs once now
        if not s.get("paused") and s.get("next_at") is None and s.get("cadence") != "manual":
            s["next_at"] = sched_next(s, now())
    while True:
        changed = False
        for s in list(SCHEDULES.values()):
            if s.get("paused") or not s.get("next_at") or s["next_at"] > now():
                continue
            # 2026-11-28 audit: one task's error no longer stops the others or leaves next_at in the past (it refired every
            # 30 s); a run still going is not started again (systemd.timer: a timer does not restart a unit still active)
            try:
                last = (s.get("runs") or [{}])[-1].get("run_id")
                prev = RUNS.get(last) if last else None
                if prev is not None and prev.status == "running":
                    s.setdefault("skipped", []).append(now())
                    del s["skipped"][:-20]
                else:
                    sched_fire(s)
            except Exception as e:
                print(f"harness_bridge: scheduler {s.get('id')}: {type(e).__name__}: {e}", file=sys.stderr, flush=True)
            finally:
                try:
                    s["next_at"] = sched_next(s, now() + 1)
                except Exception:
                    s["next_at"] = None
                changed = True
        if changed:
            with contextlib.suppress(Exception):
                sched_save()
        await asyncio.sleep(30)


# ------------------------------------------------------------------ share a chat (ha-9547008: a snapshot of the chat up to
# now, later messages not included; anyone with the link can read it). Offline rule: the link is served by this
# computer on the local network only, when Settings > "Share on my network" is on; the snapshot is a static page.

# 2026-11-28 audit: URL attributes keep only http, https, mailto or a relative/# link; the value is checked after the
# HTML parser decoded its entities (a.value) and with C0 controls/spaces removed, as the WHATWG URL parser strips them
# (WHATWG URL Standard "basic URL parser"; OWASP XSS Prevention Cheat Sheet, URL contexts)
SHARE_PAGE = """<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · shared from Arcnave</title><style>
:root{{color-scheme:light dark;--bg:#fff;--fg:#1d1f1e;--mut:#5d6461;--bubble:#f1f3f2;--line:#e3e6e4}}
@media (prefers-color-scheme:dark){{:root{{--bg:#151716;--fg:#e8ebe9;--mut:#a3aaa6;--bubble:#222624;--line:#2e3330}}}}
body{{margin:0;background:var(--bg);color:var(--fg);font:16px/1.6 system-ui,-apple-system,"Segoe UI",sans-serif}}
main{{max-width:760px;margin:0 auto;padding:32px 16px 64px}} h1{{font-size:22px;margin:0 0 4px}} .meta{{color:var(--mut);font-size:13px;margin-bottom:28px}}
.u{{background:var(--bubble);border-radius:16px;padding:10px 14px;margin:24px 0 12px auto;max-width:85%;width:fit-content;white-space:pre-wrap}}
.a{{margin:8px 0 8px}} .a pre{{overflow:auto;background:var(--bubble);padding:12px;border-radius:10px}} .a table{{border-collapse:collapse}}
.a td,.a th{{border:1px solid var(--line);padding:4px 8px}} footer{{color:var(--mut);font-size:12px;border-top:1px solid var(--line);margin-top:40px;padding-top:12px}}
</style></head><body><main><h1>{title}</h1><div class="meta">Shared {when} · a snapshot; later messages are not included</div>
<div id="c"></div><footer>Shared from Arcnave. Arcnave can make mistakes; check important facts.</footer></main>
<script nonce="__ARC_NONCE__">{marked}</script><script nonce="__ARC_NONCE__">
const M={msgs};const c=document.getElementById('c');
const _esc=s=>String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
const _ren={{html(t){{return _esc(typeof t==='string'?t:(t&&t.raw)||'');}}}};
if(typeof marked!=='undefined'&&marked.use)marked.use({{renderer:_ren}});
for(const m of M){{const d=document.createElement('div');d.className=m.r==='user'?'u':'a';
if(m.r==='user')d.textContent=m.t;else{{d.innerHTML=(typeof marked!=='undefined')?marked.parse(m.t,{{async:false}}):_esc(m.t);
d.querySelectorAll('script,iframe,object,embed,template,svg,style,meta,base,form,link,math,noscript').forEach(n=>n.remove());
d.querySelectorAll('*').forEach(n=>[...n.attributes].forEach(a=>{{const v=a.value.replace(/[\\u0000-\\u0020\\u007f]+/g,'');
if(/^on/i.test(a.name)||/^javascript:/i.test(v)||/^data:/i.test(v)||/^vbscript:/i.test(v)){{n.removeAttribute(a.name);return}}
if(/^(href|src|xlink:href|action|formaction|poster|srcset)$/i.test(a.name)){{const s=/^([a-z][a-z0-9+.\\-]*):/i.exec(v);if(s&&!/^(https?|mailto)$/i.test(s[1]))n.removeAttribute(a.name)}}}}));}}c.appendChild(d);}}
</script></body></html>"""


def shares() -> dict:
    d = load_json_safe(DATA / "shares.json", {})
    return d if isinstance(d, dict) else {}


def shares_save(d: dict) -> None:
    atomic_write_text(DATA / "shares.json", json.dumps(d, ensure_ascii=False, indent=1))


def lan_ip() -> str:
    import socket
    with contextlib.suppress(Exception):
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("10.255.255.255", 1))              # no packet is sent; this only picks the outgoing interface
        ip = s.getsockname()[0]
        s.close()
        return ip
    return "127.0.0.1"


def share_url(token: str) -> str:
    st = settings_get()
    host = lan_ip() if st.get("share_lan") else "127.0.0.1"
    return f"http://{host}:{st.get('share_port', 47870)}/s/{token}"


@app.post("/api/threads/{tid}/share")
async def share_create(tid: str):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    if t.get("incognito"):
        return err(400, "BAD_REQUEST", "Incognito chats cannot be shared.")
    msgs = [{"r": m["role"], "t": m.get("text") or ""} for m in t["messages"] if (m.get("text") or "").strip()]
    marked_js = (WEB / "vendor" / "marked.umd.js").read_text(encoding="utf-8") if (WEB / "vendor" / "marked.umd.js").is_file() else ""
    import html as _h
    safe_msgs = (
        json.dumps(msgs, ensure_ascii=False)
        .replace("</", "<\\/")
        .replace("<!--", "<\\!--")
        .replace("\u2028", "\\u2028")
        .replace("\u2029", "\\u2029")
    )
    page = SHARE_PAGE.format(title=_h.escape(t["title"]), when=time.strftime("%b %d, %Y"),
                             marked=marked_js.replace("</script", "<\\/script"),
                             msgs=safe_msgs)
    token = secrets.token_urlsafe(16)
    d = DATA / "shares"
    d.mkdir(parents=True, exist_ok=True)
    atomic_write_text(d / f"{token}.html", page)
    sh = shares()
    sh[token] = {"thread_id": tid, "title": t["title"], "at": now(), "messages": len(msgs)}
    shares_save(sh)
    audit_log("share.create", thread_id=tid, token=token)
    bind_err = await share_server_sync()
    if bind_err:                         # 2026-11-28 audit: a failed bind was hidden and the link never opened (bug in code)
        return err(503, "SHARE_SERVER_DOWN", f"The link was saved, but this computer could not serve it: {bind_err}", True)
    return {"token": token, "url": share_url(token), "lan": bool(settings_get().get("share_lan"))}


@app.get("/api/shares")
async def shares_list():
    return {"shares": [{"token": k, **v, "url": share_url(k)} for k, v in sorted(shares().items(), key=lambda kv: -kv[1]["at"])],
            "lan": bool(settings_get().get("share_lan"))}


@app.delete("/api/shares/{token}")
async def share_delete(token: str):
    sh = shares()
    if token not in sh:
        return err(404, "NOT_FOUND", "This link does not exist.")
    sh.pop(token)
    shares_save(sh)
    with contextlib.suppress(OSError):
        (DATA / "shares" / f"{token}.html").unlink()
    audit_log("share.delete", token=token)
    await share_server_sync()            # 2026-11-28 audit: the server stops when no links remain (its own docstring)
    return Response(status_code=204)


_share_srv = None
_share_lock = asyncio.Lock()


async def share_server_sync() -> str:
    """A tiny read-only server for shared snapshots only: GET /s/<token>. Guarded by _share_lock (BR-13)."""
    global _share_srv
    async with _share_lock:
        st = settings_get()
        want = (lan_ip() if st.get("share_lan") else "127.0.0.1", int(st.get("share_port") or 47870))
        if _share_srv and getattr(_share_srv, "_arc_bind", None) == want and shares():
            return ""
        if _share_srv:
            _share_srv.close()
            with contextlib.suppress(Exception):
                await _share_srv.wait_closed()
            _share_srv = None
        if not shares():
            return ""

        async def handle(reader, writer):
            try:
                # SEC-26: bounded Slowloris-resistant header reader (10s total deadline, max 64 headers, 8 KB lines)
                deadline = asyncio.get_running_loop().time() + 10.0
                raw_line = await asyncio.wait_for(reader.readuntil(b"\n"), max(0.5, deadline - asyncio.get_running_loop().time()))
                if len(raw_line) > 8192:
                    return
                line = raw_line.decode("latin-1")
                for _ in range(64):
                    rem = deadline - asyncio.get_running_loop().time()
                    if rem <= 0:
                        return
                    hdr = await asyncio.wait_for(reader.readuntil(b"\n"), rem)
                    if len(hdr) > 8192:
                        return
                    if hdr in (b"\r\n", b"\n", b""):
                        break
                m = re.match(r"GET /s/([A-Za-z0-9_-]{16,40}) HTTP/1\.[01]", line)
                f = DATA / "shares" / f"{m.group(1)}.html" if m else None
                nonce = secrets.token_urlsafe(16)
                if f and f.is_file() and m.group(1) in shares():
                    body = f.read_text(encoding="utf-8").replace("__ARC_NONCE__", nonce).encode("utf-8")
                    status = "200 OK"
                else:
                    body, status = b"Not found", "404 Not Found"
                csp = f"default-src 'none'; script-src 'nonce-{nonce}'; style-src 'unsafe-inline'; img-src data:"
                writer.write((f"HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {len(body)}\r\n"
                              f"Content-Security-Policy: {csp}\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n"
                              f"Referrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").encode() + body)
                await writer.drain()
            except Exception:
                pass
            finally:
                writer.close()

        try:
            _share_srv = await asyncio.start_server(handle, want[0], want[1])
            _share_srv._arc_bind = want
        except OSError as e:
            print(f"harness_bridge: share server {want[0]}:{want[1]}: {e}", file=sys.stderr, flush=True)
            return f"port {want[1]} on {want[0]} is not available ({e.strerror or e})."
        return ""


# ------------------------------------------------------------------ dictation: local whisper.cpp (owner OK 2026-11-28)

WHISPER = HERE.parent / "tools" / "whisper"
_whisper_sem = asyncio.Semaphore(1)  # BR-07: serialize CPU-heavy whisper subprocesses


@app.post("/api/transcribe")
async def transcribe(req: Request):
    exe = WHISPER / "bin" / "Release" / ("whisper-cli.exe" if os.name == "nt" else "whisper-cli")
    model = WHISPER / "ggml-base.bin"
    if not exe.is_file() or not model.is_file():
        return err(503, "NO_SPEECH_MODEL", "Dictation needs the local speech model (tools/whisper), which is not installed.")
    data = await read_body_capped(req, 20 * 1024 * 1024)  # SEC-25
    if data is None:
        return err(413, "TOO_LARGE", "Audio recordings can be up to 20 MB.")
    if len(data) < 1000 or data[:4] != b"RIFF":
        return err(400, "BAD_REQUEST", "Send a WAV recording.")
    async with _whisper_sem:
        with tempfile.TemporaryDirectory() as d:
            wav = Path(d) / "take.wav"
            wav.write_bytes(data)
            proc = await asyncio.create_subprocess_exec(
                str(exe), "-m", str(model), "-f", str(wav), "-l", "auto", "-nt", "-np", "-sns", "-t", str(max(2, (os.cpu_count() or 4) // 2)),
                stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                creationflags=getattr(__import__("subprocess"), "CREATE_NO_WINDOW", 0))
            _ACTIVE_PROCS.add(proc)
            try:
                out, errb = await asyncio.wait_for(proc.communicate(), 180)
            except asyncio.TimeoutError:
                with contextlib.suppress(ProcessLookupError):
                    proc.kill()
                with contextlib.suppress(Exception):
                    await proc.wait()  # BR-07: reap zombie whisper process before TemporaryDirectory cleanup
                return err(504, "TIMEOUT", "Turning the speech into text took too long.")
            finally:
                _ACTIVE_PROCS.discard(proc)
    if proc.returncode != 0:
        return err(500, "SPEECH_FAILED", (errb.decode("utf-8", "replace").strip().splitlines() or ["whisper failed"])[-1][:200])
    text = re.sub(r"\[(?:BLANK_AUDIO|MUSIC|Music|SOUND|silence)\]|\((?:music|silence)\)", "", out.decode("utf-8", "replace"))
    text = re.sub(r"\s+", " ", text).strip()
    if re.fullmatch(r"(?i)\W*(you|thank you|thanks for watching)\W*", text):
        text = ""
    return {"text": text}





# ================================================================== 2026-11-28 parity pass, part 2 (owner: "paniru")

# ------------------------------------------------------------------ artifacts that use the model, and keep data
# Claude Help "Artifacts" (ha-17153992.txt:218-236): an artifact can call Claude and store data between sessions;
# new artifacts ask permission the first time they use Claude (the UI asks); storage is text only, 20 MB per artifact.
# Here: the page posts to the app (artifacts2.js), the app calls these routes; every prompt goes through the safety
# screen first (CLAUDE.md "Screen first"), runs on the chat's model with thinking off, and is rate-limited.
ART_STORE_MAX = 20 * 1024 * 1024
_art_calls: dict[str, list[float]] = {}


def art_store_file(tid: str, path: str) -> Path:
    return DATA / "artifact_storage" / tid / (hashlib.sha1(path.encode("utf-8")).hexdigest()[:16] + ".json")


def art_store_load(tid: str, path: str) -> dict:
    with contextlib.suppress(Exception):
        return json.loads(art_store_file(tid, path).read_text(encoding="utf-8"))
    return {}


@app.post("/api/threads/{tid}/artifact-api")
async def artifact_api(tid: str, req: Request):
    t = get_thread(tid)
    if not t:
        return err(404, "NOT_FOUND", "This chat does not exist.")
    body = await req.json()
    path, op = str(body.get("path") or ""), str(body.get("op") or "")
    art_f = ws_file(tid, path) if path else None
    if not art_f or not art_f.is_file():  # BR-03: require existing regular file & canonical path
        return err(400, "BAD_REQUEST", "Unknown artifact.")
    canon_path = art_f.relative_to(workspace(tid).resolve()).as_posix()
    if op == "complete":
        prompt = str(body.get("prompt") or "")[:20000]
        if not prompt.strip():
            return err(400, "BAD_REQUEST", "Empty prompt.")
        t_now = now()
        key = f"{tid}|{canon_path}"
        calls = [x for x in _art_calls.get(key, []) if x > t_now - 60]
        if len(calls) >= 20:
            return err(429, "RATE_LIMITED", "This page asked the model too often; wait a minute.")
        # BR-03: global per-thread cap (60/min) and prune stale keys
        t_key = f"thread:{tid}"
        t_calls = [x for x in _art_calls.get(t_key, []) if x > t_now - 60]
        if len(t_calls) >= 60:
            return err(429, "RATE_LIMITED", "Too many artifact model requests in this chat; wait a minute.")
        _art_calls[key] = calls + [t_now]
        _art_calls[t_key] = t_calls + [t_now]
        if len(_art_calls) > 2000:
            for k_old in [k for k, vs in list(_art_calls.items()) if not vs or vs[-1] <= t_now - 60]:
                _art_calls.pop(k_old, None)
        decision = screen_input(prompt)
        blocks = decision.blocks_model() if callable(decision.blocks_model) else decision.blocks_model
        if blocks:
            return err(400, "BLOCKED", reply_text(decision))
        try:
            async with httpx.AsyncClient(verify=SSL_CTX, timeout=120) as c:
                r = await c.post(f"{HARNESS}/complete", headers=HHEAD, json={
                    **({"arc_model": t["model"]} if t.get("model") else {}), "max_tokens": 2048,
                    "messages": [{"role": "user", "content": prompt}]})
            if r.status_code != 200:
                return err(502, "MODEL_DOWN", f"The model did not answer (HTTP {r.status_code}).", True)
            out_txt = r.json().get("content") or ""
            od = screen_output(out_txt)
            if not od.ok:
                return err(400, "BLOCKED", reply_text(od))
            return {"text": out_txt}
        except Exception as e:
            return err(502, "MODEL_DOWN", f"The model did not answer ({type(e).__name__}).", True)
    store = art_store_load(tid, canon_path)
    shared = "shared" if body.get("shared") else "personal"
    space = store.setdefault(shared, {})
    k = str(body.get("key") or "")[:200]
    if op == "get":
        return {"value": space.get(k)}
    if op == "list":
        pre = str(body.get("prefix") or "")
        return {"keys": sorted(x for x in space if x.startswith(pre))[:1000]}
    if op in ("set", "delete"):
        if not k:
            return err(400, "BAD_REQUEST", "A key is needed.")
        if op == "set":
            v = body.get("value")
            if not isinstance(v, str):
                return err(400, "BAD_REQUEST", "Storage keeps text only.")
            space[k] = v
        else:
            space.pop(k, None)
        data = json.dumps(store, ensure_ascii=False)
        if len(data.encode("utf-8")) > ART_STORE_MAX:
            return err(413, "TOO_LARGE", "This artifact's storage is full (20 MB).")
        atomic_write_text(art_store_file(tid, canon_path), data)
        return {"ok": True}
    return err(400, "BAD_REQUEST", "Unknown operation.")


# ------------------------------------------------------------------ design systems (ha-17153992.txt:61: "Designs and decks
# can use a design system, so new work picks up your colors, fonts, and components")

def ds_load() -> dict:
    d = load_json_safe(DATA / "design_systems.json", {})
    return d if isinstance(d, dict) else {}


def ds_save(d: dict) -> None:
    atomic_write_text(DATA / "design_systems.json", json.dumps(d, ensure_ascii=False, indent=1))


def ds_note(ds: dict) -> str:
    """The design system as a short note next to the question (rules near the question are followed better than ones
    in the long system prompt: memory "prompt rules near the question", 2026-11-26)."""
    c = ds.get("colors") or {}
    lines = [f"[Design system \"{ds.get('name')}\" — use it for any page, deck, design or chart you make in this message]"]
    if c:
        lines.append("Colours: " + ", ".join(f"{k} {v}" for k, v in c.items() if v))
    if ds.get("fonts"):
        lines.append("Fonts: " + ", ".join(f"{k}: {v}" for k, v in ds["fonts"].items() if v))
    if ds.get("radius"):
        lines.append(f"Corner radius: {ds['radius']}")
    if (ds.get("notes") or "").strip():
        lines.append("Components and rules: " + ds["notes"].strip()[:3000])
    return "\n".join(lines)


@app.get("/api/design-systems")
async def ds_list():
    d = ds_load()
    return {"design_systems": sorted(d.values(), key=lambda x: x.get("created_at", 0)),
            "default": next((k for k, v in d.items() if v.get("default")), None)}


@app.put("/api/design-systems/{did}")
async def ds_put(did: str, req: Request):
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,40}", did):
        return err(400, "BAD_REQUEST", "Bad id.")
    body = await req.json()
    name = str(body.get("name") or "").strip()[:60]
    if not name:
        return err(400, "BAD_REQUEST", "Give the design system a name.")
    d = ds_load()
    hexok = lambda v: isinstance(v, str) and re.fullmatch(r"#[0-9A-Fa-f]{3,8}", v)
    row = {"id": did, "name": name, "created_at": (d.get(did) or {}).get("created_at") or now(),
           "colors": {k: v for k, v in (body.get("colors") or {}).items() if k in ("primary", "accent", "background", "surface", "text", "muted") and hexok(v)},
           "fonts": {k: str(v)[:80] for k, v in (body.get("fonts") or {}).items() if k in ("heading", "body", "mono") and v},
           "radius": str(body.get("radius") or "")[:20], "notes": str(body.get("notes") or "")[:4000],
           "default": bool(body.get("default"))}
    if row["default"]:
        for v in d.values():
            v["default"] = False
    d[did] = row
    ds_save(d)
    return row


@app.delete("/api/design-systems/{did}")
async def ds_delete(did: str):
    d = ds_load()
    if d.pop(did, None) is None:
        return err(404, "NOT_FOUND", "Not found.")
    ds_save(d)
    return Response(status_code=204)


# ------------------------------------------------------------------ Office files rendered as they look (LibreOffice in the
# WSL distro the harness sandbox already uses, headless --convert-to pdf; the same route Claude's file previews take
# for Office files is a rendered view, ha-15520349:59). Cached by content hash. Nothing goes online.
RENDER_EXT = {".docx", ".doc", ".pptx", ".ppt", ".xlsx", ".xls", ".odt", ".odp", ".ods", ".rtf"}
_render_lock = asyncio.Lock()
WSL_DISTRO = os.environ.get("ARCNAVE_WSL_DISTRO", "Ubuntu-24.04")


def wsl_path(p: Path) -> str:
    s = str(p.resolve())
    m = re.match(r"^([A-Za-z]):\\(.*)$", s)
    return f"/mnt/{m.group(1).lower()}/{m.group(2).replace(chr(92), '/')}" if m else s


async def render_pdf(src: Path) -> Path | None:
    data = src.read_bytes()
    out_dir = DATA / "render_cache"
    out_dir.mkdir(parents=True, exist_ok=True)
    h = hashlib.sha1(data).hexdigest()[:20]
    pdf = out_dir / f"{h}.pdf"
    if pdf.is_file():
        return pdf
    async with _render_lock:
        if pdf.is_file():
            return pdf
        work = out_dir / f"in-{h}"
        work.mkdir(exist_ok=True)
        inp = work / f"doc{src.suffix.lower()}"
        inp.write_bytes(data)
        # 2026-11-28 audit: killing wsl.exe on timeout left a hung soffice running inside WSL; coreutils
        # `timeout -k 5 110` kills it there first (GNU coreutils timeout(1): TERM at 110 s, KILL 5 s later)
        if os.name == "nt":
            cmd = ["wsl.exe", "-d", WSL_DISTRO, "--", "timeout", "-k", "5", "110", "soffice", "--headless", "--norestore",
                   "--convert-to", "pdf", "--outdir", wsl_path(work), wsl_path(inp)]
        else:
            cmd = ["timeout", "-k", "5", "110", "soffice", "--headless", "--norestore", "--convert-to", "pdf",
                   "--outdir", str(work), str(inp)]
        proc = await asyncio.create_subprocess_exec(*cmd, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                                                    creationflags=getattr(__import__("subprocess"), "CREATE_NO_WINDOW", 0))
        _ACTIVE_PROCS.add(proc)
        try:
            try:
                await asyncio.wait_for(proc.communicate(), 120)
            except asyncio.TimeoutError:
                with contextlib.suppress(ProcessLookupError):
                    proc.kill()
                with contextlib.suppress(Exception):
                    await proc.wait()
                return None
            made = work / "doc.pdf"
            if made.is_file():
                made.replace(pdf)
        finally:
            _ACTIVE_PROCS.discard(proc)
            shutil.rmtree(work, ignore_errors=True)
    return pdf if pdf.is_file() else None


@app.get("/api/threads/{tid}/render/{path:path}")
async def file_render(tid: str, path: str):
    t = get_thread(tid)
    f = ws_file(tid, path) if t else None
    if not f or not f.is_file() or f.suffix.lower() not in RENDER_EXT:
        return err(404, "NOT_FOUND", "File not found.")
    if f.stat().st_size > 30 * 1024 * 1024:
        return err(413, "TOO_LARGE", "This file is too large to show here; download it instead.")
    pdf = await render_pdf(f)
    if not pdf:
        return err(503, "RENDER_FAILED", "This file could not be shown (the converter did not finish).")
    return Response(pdf.read_bytes(), media_type="application/pdf",
                    headers={"Content-Security-Policy": "default-src 'none'", "X-Content-Type-Options": "nosniff"})


# 2026-11-29 owner ("ppt is good, but artifact UI is like old school"): a deck opened as a raw PDF in the browser's PDF
# viewer. Claude Slides shows the slide being viewed with a list of slide thumbnails and Present (Help Center, Work with
# artifacts > Use Claude Slides with a keyboard, ha-17153992:86, 100-108). The rendered PDF's pages become PNGs with the
# poppler pdftoppm the app already ships (tools\poppler, also used by the harness ingest), cached beside the PDF.
POPPLER_BIN = HERE.parent / "tools" / "poppler" / "poppler-26.09.0" / "Library" / "bin"
_slides_lock = asyncio.Lock()


def _slide_pngs(d: Path) -> list[Path]:
    return sorted(d.glob("p-*.png"), key=lambda p: int(re.sub(r"\D", "", p.stem) or 0))


async def render_slides(pdf: Path) -> int:
    d = pdf.parent / f"{pdf.stem}-pages"
    if (d / "done").is_file():
        return len(_slide_pngs(d))
    async with _slides_lock:
        if (d / "done").is_file():
            return len(_slide_pngs(d))
        d.mkdir(exist_ok=True)
        exe = POPPLER_BIN / "pdftoppm.exe"
        cmd = [str(exe) if exe.is_file() else "pdftoppm", "-png", "-r", "110", str(pdf), str(d / "p")]
        proc = await asyncio.create_subprocess_exec(*cmd, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
                                                    creationflags=getattr(__import__("subprocess"), "CREATE_NO_WINDOW", 0))
        _ACTIVE_PROCS.add(proc)
        try:
            await asyncio.wait_for(proc.communicate(), 120)
        except asyncio.TimeoutError:
            with contextlib.suppress(ProcessLookupError):
                proc.kill()
            with contextlib.suppress(Exception):
                await proc.wait()
            return 0
        finally:
            _ACTIVE_PROCS.discard(proc)
        n = len(_slide_pngs(d))
        if proc.returncode == 0 and n:
            atomic_write_text(d / "done", str(n))
        return n


async def slides_reply(f: Path):
    if f.stat().st_size > 30 * 1024 * 1024:
        return err(413, "TOO_LARGE", "This file is too large to show here; download it instead.")
    pdf = await render_pdf(f)
    if not pdf:
        return err(503, "RENDER_FAILED", "This file could not be shown (the converter did not finish).")
    n = await render_slides(pdf)
    if not n:
        return err(503, "RENDER_FAILED", "The slides could not be drawn.")
    return {"count": n, "key": pdf.stem}


@app.get("/api/threads/{tid}/slides/{path:path}")
async def file_slides(tid: str, path: str):
    t = get_thread(tid)
    f = ws_file(tid, path) if t else None
    if not f or not f.is_file() or f.suffix.lower() not in RENDER_EXT:
        return err(404, "NOT_FOUND", "File not found.")
    return await slides_reply(f)


@app.get("/api/uploads/{h}/slides")
async def upload_slides(h: str):
    f = upload_original(h)
    if not f or f.suffix.lower() not in RENDER_EXT:
        return err(404, "NOT_FOUND", "File not found.")
    return await slides_reply(f)


@app.get("/api/slides/{key}/{n}.png")
async def slide_png(key: str, n: int):
    if not re.fullmatch(r"[0-9a-f]{20}", key) or n < 1:
        return err(404, "NOT_FOUND", "Not found.")
    pngs = _slide_pngs(DATA / "render_cache" / f"{key}-pages")
    if n > len(pngs):
        return err(404, "NOT_FOUND", "Not found.")
    return Response(pngs[n - 1].read_bytes(), media_type="image/png",
                    headers={"Cache-Control": "private, max-age=86400", "X-Content-Type-Options": "nosniff"})


@app.get("/api/uploads/{h}/render")
async def upload_render(h: str):
    f = upload_original(h)
    if not f or f.suffix.lower() not in RENDER_EXT:
        return err(404, "NOT_FOUND", "File not found.")
    if f.stat().st_size > 30 * 1024 * 1024:   # 2026-11-28 audit: the same 30 MB cap as file_render (ha-8241126:32)
        return err(413, "TOO_LARGE", "This file is too large to show here; download it instead.")
    pdf = await render_pdf(f)
    if not pdf:
        return err(503, "RENDER_FAILED", "This file could not be shown.")
    return Response(pdf.read_bytes(), media_type="application/pdf",
                    headers={"Content-Security-Policy": "default-src 'none'", "X-Content-Type-Options": "nosniff"})



app.mount("/", StaticFiles(directory=str(WEB), html=True), name="web")


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
    uvicorn.run(app, host="127.0.0.1", port=port, log_level="warning")
