"""In-process event bus. Every harness action emits an event; the API streams
them over SSE to the UI (trajectory panel, approvals, ingest progress)."""
from __future__ import annotations

import asyncio
import json
import time
from collections import defaultdict
from typing import Any, AsyncIterator, Dict, List, Optional


class EventBus:
    def __init__(self, history: int = 2000):
        self._subs: Dict[str, List[asyncio.Queue]] = defaultdict(list)
        self._hist: Dict[str, List[Dict[str, Any]]] = defaultdict(list)
        self._history = history

    def emit(self, session_id: str, type_: str, **data) -> Dict[str, Any]:
        ev = {"ts": time.time(), "session": session_id, "type": type_, **data}
        h = self._hist[session_id]
        h.append(ev)
        if len(h) > self._history:
            del h[: len(h) - self._history]
        for q in list(self._subs.get(session_id, [])) + list(self._subs.get("*", [])):
            try:
                q.put_nowait(ev)
            except Exception:
                pass
        return ev

    async def subscribe(self, session_id: str, replay: bool = True) -> AsyncIterator[Dict[str, Any]]:
        q: asyncio.Queue = asyncio.Queue()
        self._subs[session_id].append(q)
        try:
            if replay:
                for ev in list(self._hist.get(session_id, [])):
                    yield ev
            while True:
                ev = await q.get()
                yield ev
                if ev.get("type") in ("session_end",):
                    break
        finally:
            try:
                self._subs[session_id].remove(q)
            except ValueError:
                pass

    def history(self, session_id: str) -> List[Dict[str, Any]]:
        return list(self._hist.get(session_id, []))

    def drop(self, session_id: str) -> None:
        """Forget a session's history once nobody listens (audit 2026-11-07 F05: histories were kept for every session
        the process ever saw). A subscriber that is still attached keeps its queue."""
        self._hist.pop(session_id, None)
        if not self._subs.get(session_id):
            self._subs.pop(session_id, None)

    def subscribers(self, session_id: str) -> int:
        return len(self._subs.get(session_id, []))


def sse_format(ev: Dict[str, Any]) -> str:
    return f"event: {ev.get('type','message')}\ndata: {json.dumps(ev, ensure_ascii=False, default=str)}\n\n"


bus = EventBus()
