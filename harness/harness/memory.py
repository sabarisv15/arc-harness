"""Brain-lite memory: per-user Markdown files in a Git-tracked folder.

  memory/<user>/MEMORY.md       durable facts (<= 2000 chars injected per session)
  memory/<user>/sessions/*.md   one short note per session (written at session end)
  nightly consolidate()         merges session notes into MEMORY.md (LLM, thinking off)

Rules (from Perplexity Brain + PASB sycophancy finding): user claims are
stored with the tag "(user claim)" and never promoted to facts automatically.
"""
from __future__ import annotations

import os
import re
import time
from pathlib import Path
from typing import List, Optional

from .config import settings
from .gates import clean_untrusted, scan_pii
from .llm import VLLMClient

MAX_INJECT = 2000
CONSOLIDATE_NOTES = 40          # session notes read per consolidation
CONSOLIDATE_CHARS = 30000       # ... and their total size

CONSOLIDATE_SYSTEM = """You maintain a short memory file for a user of a local assistant.
Merge the new session notes into the existing MEMORY.md. Keep it under 2000 characters.
Keep: stable facts about the user, their projects, preferences, recurring files.
Mark anything the user merely asserted (not verified) with the suffix (user claim).
Drop: one-off task details, tool outputs, anything sensitive (IDs, phone numbers, credentials).
Output only the new MEMORY.md content."""


class Memory:
    def __init__(self, user: str):
        self.user = user
        base = Path(settings().paths.memory_dir)
        self.root = base / _safe(user)
        # the folder must lie inside the memory folder whatever the name was (2026-11-10: user ".." made the data
        # folder's own MEMORY.md this user's memory)
        rb, rr = base.resolve(), self.root.resolve()
        if rr == rb or not rr.is_relative_to(rb):
            raise ValueError(f"memory folder of user {user!r} is outside the memory folder")
        (self.root / "sessions").mkdir(parents=True, exist_ok=True)
        self.file = self.root / "MEMORY.md"
        if not self.file.exists():
            self.file.write_text("# Memory\n", encoding="utf-8")

    def inject_text(self) -> str:
        t = newest_within(self.file.read_text(encoding="utf-8"), MAX_INJECT)
        # MEMORY.md reloads at every session start, so a planted line would too: scan it like other untrusted text
        # (Claude: memory is cleaned of invisible characters and imitation harness tags, LOG-01-411; ENG2-10-25)
        return clean_untrusted(t, "MEMORY.md")

    def _write(self, text: str) -> None:
        """Temp file, then os.replace: a crash in the middle never leaves a half-written MEMORY.md."""
        tmp = self.file.with_name(self.file.name + ".tmp")
        tmp.write_text(text, encoding="utf-8")
        os.replace(tmp, self.file)

    def note_session(self, session_id: str, task: str, final: str, files: List[str]) -> None:
        p = self.root / "sessions" / f"{int(time.time())}_{session_id}.md"
        text = f"# session {session_id}\ntask: {task[:400]}\nresult: {final[:600]}\nfiles: {', '.join(files)[:400]}\n"
        p.write_text(scan_pii(text).redacted, encoding="utf-8")      # notes feed MEMORY.md: no IDs, phones or keys

    def remember(self, fact: str, user_claim: bool = False) -> None:
        line = "- " + fact.strip().replace("\n", " ")[:300] + (" (user claim)" if user_claim else "")
        with open(self.file, "a", encoding="utf-8") as f:
            f.write(line + "\n")

    def forget(self, needle: str) -> int:
        lines = self.file.read_text(encoding="utf-8").splitlines()
        keep = [l for l in lines if needle.lower() not in l.lower()]
        self._write("\n".join(keep) + "\n")
        return len(lines) - len(keep)

    async def consolidate(self, llm: Optional[VLLMClient] = None) -> str:
        notes = sorted((self.root / "sessions").glob("*.md"))
        if not notes:
            return self.file.read_text(encoding="utf-8")
        llm = llm or VLLMClient()
        # the newest notes that fit, whole; only these are archived afterwards, the others wait for the next run
        read: List[Path] = []
        parts: List[str] = []
        size = 0
        for n in reversed(notes[-CONSOLIDATE_NOTES:]):
            t = n.read_text(encoding="utf-8")
            if read and size + len(t) + 2 > CONSOLIDATE_CHARS:
                break
            read.append(n)
            parts.append(t)
            size += len(t) + 2
        text = "\n\n".join(reversed(parts))
        cur = self.file.read_text(encoding="utf-8")
        r = await llm.chat([{"role": "system", "content": CONSOLIDATE_SYSTEM},
                            {"role": "user", "content": f"EXISTING MEMORY.md:\n{cur}\n\nNEW SESSION NOTES:\n{text[:CONSOLIDATE_CHARS]}"}],
                           enable_thinking=False, max_tokens=1200)
        new = r.content.strip()
        if new and len(new) < 4000:
            # the model call took a while: a fact remembered or forgotten meanwhile is in the file now, not in `cur`
            self._write(merge_changes(cur, self.file.read_text(encoding="utf-8"), new))
            archive = self.root / "sessions" / "archive"
            archive.mkdir(exist_ok=True)
            for n in read:
                os.replace(n, archive / n.name)
        return self.file.read_text(encoding="utf-8")


def newest_within(text: str, limit: int = MAX_INJECT) -> str:
    """The memory text for a session, at most `limit` characters. A longer file keeps its heading and its newest
    lines (remember() appends, so the end of the file is the newest), with one line saying older lines were left out;
    the first `limit` characters would hide every new fact once the file is full."""
    if len(text) <= limit:
        return text
    lines = text.splitlines()
    head = lines[:1] if lines and lines[0].startswith("#") else []
    body = lines[len(head):]
    note = f"[older lines of this memory file are not shown: the file is longer than {limit} characters]"
    room = limit - sum(len(l) + 1 for l in head) - len(note) - 1
    keep: List[str] = []
    for l in reversed(body):
        if len(l) + 1 > room:
            break
        keep.append(l)
        room -= len(l) + 1
    if not keep and body and room > 1:
        keep = [body[-1][-(room - 1):]]          # one line longer than the limit: its end
    return "\n".join(head + [note] + keep[::-1]) + "\n"


def _fact(line: str) -> str:
    return line.strip().lstrip("-").strip().removesuffix("(user claim)").strip().lower()


def merge_changes(before: str, now: str, new: str) -> str:
    """`new` was written from `before`; `now` is the file as it is. Lines added since `before` are appended to `new`,
    and lines removed since `before` (forget) are taken out of `new`, also when the rewrite only contains the fact."""
    b = [l for l in before.splitlines() if l.strip()]
    n = [l for l in now.splitlines() if l.strip()]
    added = [l for l in n if l not in b]
    gone = [f for f in (_fact(l) for l in b if l not in n) if f]
    # a short fact is matched as a whole line only (the word "pdf" must not remove every line that mentions a PDF)
    out = [l for l in new.splitlines()
           if not any(_fact(l) == f or (len(f) >= 12 and f in l.lower()) for f in gone)]
    out += [l for l in added if l not in out]
    return "\n".join(out).rstrip("\n") + "\n"


def _safe(s: str) -> str:
    """One path component from a user name: "", "." and ".." (only dots) become "x" and a leading dot becomes "_"."""
    out = re.sub(r"[^A-Za-z0-9_.-]", "_", str(s))[:64]
    if not out.strip("."):
        return "x"
    return "_" + out[1:] if out.startswith(".") else out
