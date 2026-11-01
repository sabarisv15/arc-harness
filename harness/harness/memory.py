"""Brain-lite memory: per-user Markdown files in a Git-tracked folder.

  memory/<user>/MEMORY.md       durable facts (<= 2000 chars injected per session)
  memory/<user>/sessions/*.md   one short note per session (written at session end)
  nightly consolidate()         merges session notes into MEMORY.md (LLM, thinking off)

Rules (from Perplexity Brain + PASB sycophancy finding): user claims are
stored with the tag "(user claim)" and never promoted to facts automatically.
"""
from __future__ import annotations

import re
import time
from pathlib import Path
from typing import List, Optional

from .config import settings
from .gates import clean_untrusted, scan_pii
from .llm import VLLMClient

MAX_INJECT = 2000

CONSOLIDATE_SYSTEM = """You maintain a short memory file for a user of a local assistant.
Merge the new session notes into the existing MEMORY.md. Keep it under 2000 characters.
Keep: stable facts about the user, their projects, preferences, recurring files.
Mark anything the user merely asserted (not verified) with the suffix (user claim).
Drop: one-off task details, tool outputs, anything sensitive (IDs, phone numbers, credentials).
Output only the new MEMORY.md content."""


class Memory:
    def __init__(self, user: str):
        self.user = user
        self.root = Path(settings().paths.memory_dir) / _safe(user)
        (self.root / "sessions").mkdir(parents=True, exist_ok=True)
        self.file = self.root / "MEMORY.md"
        if not self.file.exists():
            self.file.write_text("# Memory\n", encoding="utf-8")

    def inject_text(self) -> str:
        t = self.file.read_text(encoding="utf-8")[:MAX_INJECT]
        # MEMORY.md reloads at every session start, so a planted line would too: scan it like other untrusted text
        # (Claude: memory is cleaned of invisible characters and imitation harness tags, LOG-01-411; ENG2-10-25)
        return clean_untrusted(t, "MEMORY.md")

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
        self.file.write_text("\n".join(keep) + "\n", encoding="utf-8")
        return len(lines) - len(keep)

    async def consolidate(self, llm: Optional[VLLMClient] = None) -> str:
        notes = sorted((self.root / "sessions").glob("*.md"))
        if not notes:
            return self.file.read_text(encoding="utf-8")
        llm = llm or VLLMClient()
        text = "\n\n".join(n.read_text(encoding="utf-8") for n in notes[-40:])
        cur = self.file.read_text(encoding="utf-8")
        r = await llm.chat([{"role": "system", "content": CONSOLIDATE_SYSTEM},
                            {"role": "user", "content": f"EXISTING MEMORY.md:\n{cur}\n\nNEW SESSION NOTES:\n{text[:30000]}"}],
                           enable_thinking=False, max_tokens=1200)
        new = r.content.strip()
        if new and len(new) < 4000:
            self.file.write_text(new + "\n", encoding="utf-8")
            archive = self.root / "sessions" / "archive"
            archive.mkdir(exist_ok=True)
            for n in notes:
                n.rename(archive / n.name)
        return self.file.read_text(encoding="utf-8")


def _safe(s: str) -> str:
    return re.sub(r"[^A-Za-z0-9_.-]", "_", s)[:64] or "x"
