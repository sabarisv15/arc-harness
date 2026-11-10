"""Per-user / per-session workspaces versioned with Git (Perplexity Projects =
Git forge; here a plain repo per user, one commit per agent step)."""
from __future__ import annotations

import json
import re
import subprocess
import threading
from pathlib import Path
from typing import Dict, Optional

from .config import settings


# Host-side git runs in a folder the sandbox can write. Claude Code protects .git/hooks and .git/config for the same
# reason (2.1.149) and neutralises repo-local filter drivers (2.1.247): nothing planted in the repo may run on the host
# (A2: LOG2E-W23-01, CC2-07-55, CC2-22-63).
GIT_SAFE = ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false"]


def _git(cwd: Path, *args: str) -> str:
    try:
        r = subprocess.run(["git", *GIT_SAFE, *args], cwd=str(cwd), capture_output=True, text=True, timeout=60)
        return (r.stdout + r.stderr).strip()
    except Exception as e:
        return f"git error: {e}"


# One lock per workspace folder: the API runs git in worker threads (asyncio.to_thread), and two git commands in one
# repository at the same time fail on .git/index.lock, which _git would swallow (a lost checkpoint).
_LOCKS: Dict[str, threading.RLock] = {}
_LOCKS_GUARD = threading.Lock()


def _lock_for(path: Path) -> threading.RLock:
    with _LOCKS_GUARD:
        return _LOCKS.setdefault(str(path), threading.RLock())


class Workspace:
    def __init__(self, user: str, name: str = "default"):
        base = Path(settings().paths.workspaces_dir)
        root = base / _safe(user) / _safe(name)
        # the folder must lie inside the workspaces folder whatever the names were (2026-11-10: user ".." gave the
        # parent of the data folder as the workspace)
        rb, rr = base.resolve(), root.resolve()
        if rr == rb or not rr.is_relative_to(rb):
            raise ValueError(f"workspace {user!r}/{name!r} is outside the workspaces folder")
        root.mkdir(parents=True, exist_ok=True)
        self.path = root
        self._lock = _lock_for(rr)
        with self._lock:
            if not (root / ".git").exists():
                _git(root, "init", "-q")
                _git(root, "config", "user.email", "agent@arcnave.local")
                _git(root, "config", "user.name", "arcnave-agent")
                (root / ".gitignore").write_text(".skills/\n*.pyc\n__pycache__/\n.cache/\n")
                _git(root, "add", "-A")
                _git(root, "commit", "-qm", "init", "--allow-empty")

    def commit(self, message: str) -> str:
        with self._lock:
            _git(self.path, "add", "-A")
            out = _git(self.path, "commit", "-qm", message[:200])
        return out

    def log(self, n: int = 20) -> str:
        return _git(self.path, "log", f"-{n}", "--oneline")

    def diff_stat(self) -> str:
        return _git(self.path, "diff", "--stat", "HEAD~1", "HEAD")

    def restore(self, ref: str = "HEAD~1") -> str:
        """Make the files exactly as they were at ref: changed files go back, files made since are removed (ignored
        folders such as .skills stay). The current state is committed first, so a restore can itself be undone."""
        with self._lock:
            self.commit(f"before restore to {ref[:12]}")
            return _git(self.path, "read-tree", "-u", "--reset", ref)

    # ---- checkpoints and rewind (Claude Code checkpointing: each user prompt is a checkpoint; /rewind restores
    # the files and/or the conversation to before a prompt). Git also covers files changed by bash.
    def _subjects(self, n: int = 5000):
        try:
            r = subprocess.run(["git", *GIT_SAFE, "log", f"-{n}", "--format=%H %s"], cwd=str(self.path),
                               capture_output=True, text=True, timeout=60)
            return [line.split(" ", 1) for line in r.stdout.splitlines() if " " in line]
        except Exception:
            return []

    def next_turn(self, session_id: str) -> int:
        """1-based number of the next user message of this session (follows a rewind)."""
        rx = re.compile(rf"^(checkpoint|rewind) {re.escape(session_id)} (?:to )?turn (\d+):")
        for _, subj in self._subjects():
            m = rx.match(subj)
            if m:
                return int(m.group(2)) + (1 if m.group(1) == "checkpoint" else 0)
        return 1

    def checkpoint(self, session_id: str) -> int:
        """Commit the files as they are before user message N of this session (an empty commit when nothing
        changed, so every message has one). Returns N."""
        with self._lock:
            n = self.next_turn(session_id)
            _git(self.path, "add", "-A")
            _git(self.path, "commit", "-qm", f"checkpoint {session_id} turn {n}: before user message {n}", "--allow-empty")
        return n

    def checkpoint_ref(self, session_id: str, turn: int) -> Optional[str]:
        head = f"checkpoint {session_id} turn {int(turn)}:"
        for sha, subj in self._subjects():
            if subj.startswith(head):
                return sha
        return None

    def rewind_files(self, session_id: str, turn: int) -> dict:
        ref = self.checkpoint_ref(session_id, turn)
        if ref is None:
            return {"ok": False, "error": f"no checkpoint before user message {turn} of session {session_id}"}
        out = self.restore(ref)
        return {"ok": not out.lower().startswith(("fatal", "error", "git error")), "ref": ref, "git": out}

    def mark_rewind(self, session_id: str, turn: int) -> None:
        """Record the rewind, so the next message of this session is number `turn` again."""
        with self._lock:
            _git(self.path, "add", "-A")
            _git(self.path, "commit", "-qm", f"rewind {session_id} to turn {int(turn)}: as before user message {int(turn)}",
                 "--allow-empty")


class FolderWorkspace:
    """ARCNAVE-DESKTOP: the user's own folder (Claude Code works in the folder it is opened in). No git repository is
    made in it: a per-message checkpoint commits every file, which would copy the whole folder (a 9.8 GB book folder),
    so rewind is not offered for folder chats."""

    def __init__(self, folder: str):
        self.path = Path(folder).resolve()

    def commit(self, message: str) -> str:
        return ""

    def checkpoint(self, session_id: str) -> int:
        return 0

    def rewind_files(self, session_id: str, turn: int) -> dict:
        return {"ok": False, "error": "files in the user's own folder have no checkpoints"}

    def mark_rewind(self, session_id: str, turn: int) -> None:
        return None


FILES_NOTE_MAX = 30
REUSE_RULE = ("When a question needs data you already put in one of these files and checked (for example a table whose "
              "totals you verified), use that file instead of extracting the data again. If you find a mistake in it, fix "
              "the file first, then use it.")


def files_note(workdir: str) -> str:
    """Settings.workspace_files: the exact /work paths, sent with every user message (ChatGPT lists /mnt/data, Claude
    lists its uploads each turn) so the model copies names instead of retyping them, and sees the files it made in
    earlier messages. Hidden folders (.git, .skills, .cache) and page text are left out. "" when /work is empty."""
    root = Path(workdir)
    docs, made = [], []
    for man in sorted(root.glob("docs/*/manifest.json")):
        d = man.parent
        try:
            m = json.loads(man.read_text(encoding="utf-8"))
        except Exception:
            m = {}
        for f in sorted(x for x in d.iterdir() if x.is_file() and x.name not in ("manifest.json", "full.md")):
            docs.append(f"- /work/docs/{d.name}/{f.name} ({m.get('pages', '?')} pages; page text: "
                        f"/work/docs/{d.name}/pages/NNN.md)")
    for f in root.rglob("*"):
        rel = f.relative_to(root)
        if (f.is_file() and rel.parts[0] != "docs" and not any(p.startswith(".") or p == "__pycache__" for p in rel.parts)
                and len(rel.parts) <= 3):
            made.append((f.stat().st_mtime, f"- /work/{rel.as_posix()} ({max(1, f.stat().st_size // 1024)} KB)"))
    made = [line for _, line in sorted(made, reverse=True)]
    if not docs and not made:
        return ""
    out = ["[Workspace files: exact paths; copy them, do not retype names]"]
    if docs:
        out += ["Documents:"] + docs
    if made:
        out += ["Files in /work, newest first:"] + made[:FILES_NOTE_MAX]
        if len(made) > FILES_NOTE_MAX:
            out.append(f"- ... {len(made) - FILES_NOTE_MAX} more (use glob)")
        out.append(REUSE_RULE)
    return "\n".join(out)


def _safe(s: str) -> str:
    """One path component from a user or workspace name. "", "." and ".." (only dots) become "x" and a leading dot
    becomes "_", so the name can never mean the folder itself, its parent or a hidden folder."""
    out = "".join(ch if ch.isalnum() or ch in "-_." else "_" for ch in str(s))[:64]
    if not out.strip("."):
        return "x"
    return "_" + out[1:] if out.startswith(".") else out
