"""Trajectory log: one JSONL file per session. Everything the harness did,
replayable, and the raw material for later
rejection fine-tuning (Perplexity: trajectories stay on the machine)."""
from __future__ import annotations

import json
import time
from pathlib import Path
from typing import Any, Dict, Iterator, List, Optional

from .config import settings


class Trajectory:
    def __init__(self, session_id: str, user: str = "local", root: Optional[str] = None):
        self.session_id = session_id
        self.root = Path(root or settings().paths.trajectories_dir)
        self.root.mkdir(parents=True, exist_ok=True)
        self.path = self.root / f"{session_id}.jsonl"
        self.started = time.time()
        self.record("session_start", user=user)

    def record(self, kind: str, **data: Any) -> None:
        rec = {"t": round(time.time() - self.started, 3), "ts": time.time(), "kind": kind}
        rec.update(data)
        with open(self.path, "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False, default=_safe) + "\n")

    @staticmethod
    def read(path: str) -> Iterator[Dict[str, Any]]:
        with open(path, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line:
                    try:
                        yield json.loads(line)
                    except Exception:
                        continue

    @staticmethod
    def list_sessions(root: Optional[str] = None) -> List[Path]:
        r = Path(root or settings().paths.trajectories_dir)
        return sorted(r.glob("*.jsonl"), key=lambda p: p.stat().st_mtime, reverse=True)


def _safe(o: Any):
    if isinstance(o, set):
        return sorted(o)
    if hasattr(o, "__dict__"):
        return o.__dict__
    return str(o)


def summarize_session(path: str) -> Dict[str, Any]:
    """Compact stats used by receipts and the sessions list."""
    stats = {"steps": 0, "tool_calls": 0, "interventions": [], "prompt_tokens": 0,
             "completion_tokens": 0, "reasoning_tokens": 0, "cached_tokens": 0, "files": set(), "task": "", "user": "",
             "final": "", "errors": 0, "wall_s": 0.0, "approvals": 0}
    for rec in Trajectory.read(path):
        k = rec.get("kind")
        if k == "session_start":
            stats["user"] = rec.get("user", "")
        elif k == "task":
            stats["task"] = rec.get("text", "")[:300]
        elif k == "llm":
            stats["steps"] += 1
            stats["prompt_tokens"] += rec.get("prompt_tokens", 0)
            stats["completion_tokens"] += rec.get("completion_tokens", 0)
            stats["reasoning_tokens"] += rec.get("reasoning_tokens", 0)
            # the server's cache count when the record has one (GH1-20-168), else the harness estimate
            c = rec.get("cached_tokens")
            stats["cached_tokens"] += c if c is not None else rec.get("cached_est", 0)
        elif k == "tool":
            stats["tool_calls"] += 1
            if "[error]" in str(rec.get("result", ""))[:40]:
                stats["errors"] += 1
            for f in rec.get("files", []) or []:
                stats["files"].add(f)
        elif k == "hook":
            stats["interventions"].append(rec.get("name"))
        elif k == "approval":
            stats["approvals"] += 1
        elif k == "final":
            stats["final"] = rec.get("text", "")[:500]
        stats["wall_s"] = rec.get("t", stats["wall_s"])
    stats["files"] = sorted(stats["files"])
    return stats
