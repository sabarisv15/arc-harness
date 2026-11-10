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
        self._seq: Dict[str, int] = {}
        self._top = 0                 # highest seq given so far, so a dropped session never restarts below its old ids
        self._history = history

    def emit(self, session_id: str, type_: str, **data) -> Dict[str, Any]:
        # "seq" rises by one per event of a session and is the SSE id (Last-Event-ID on reconnect). It starts at the
        # clock in milliseconds, so it keeps rising when the session's history was dropped or the process restarted
        # and a client still holds an id from before.
        seq = (self._seq.get(session_id) or max(int(time.time() * 1000), self._top)) + 1
        self._seq[session_id] = seq
        self._top = max(self._top, seq)
        ev = {"ts": time.time(), "session": session_id, "type": type_, "seq": seq, **data}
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

    def attach(self, session_id: str) -> asyncio.Queue:
        """Register a subscriber now and return its queue for subscribe(queue=...). subscribe() alone registers only
        when the consumer first reads; the API attaches before it starts a run so the run's first events are not lost."""
        q: asyncio.Queue = asyncio.Queue()
        self._subs[session_id].append(q)
        return q

    def detach(self, session_id: str, q: asyncio.Queue) -> None:
        try:
            self._subs[session_id].remove(q)
        except (KeyError, ValueError):
            pass

    async def subscribe(self, session_id: str, replay: bool = True, after: int = 0,
                        queue: Optional[asyncio.Queue] = None) -> AsyncIterator[Dict[str, Any]]:
        """Events of a session until its session_end. replay: the kept history first; after: only history events with a
        seq above it (the client's Last-Event-ID); queue: a queue from attach()."""
        q = queue if queue is not None else self.attach(session_id)
        try:
            if replay:
                last = None
                for ev in list(self._hist.get(session_id, [])):
                    last = ev
                    if int(ev.get("seq") or 0) > after:
                        yield ev
                # a session that has ended sends nothing more: without this the stream of a finished session stayed
                # open for ever after the replay
                if last is not None and last.get("type") == "session_end" and q.empty():
                    return
            while True:
                ev = await q.get()
                yield ev
                if ev.get("type") in ("session_end",):
                    break
        finally:
            self.detach(session_id, q)

    def history(self, session_id: str) -> List[Dict[str, Any]]:
        return list(self._hist.get(session_id, []))

    def drop(self, session_id: str) -> None:
        """Forget a session's history once nobody listens (audit 2026-11-07 F05: histories were kept for every session
        the process ever saw). A subscriber that is still attached keeps its queue."""
        self._hist.pop(session_id, None)
        self._seq.pop(session_id, None)
        if not self._subs.get(session_id):
            self._subs.pop(session_id, None)

    def subscribers(self, session_id: str) -> int:
        return len(self._subs.get(session_id, []))


def sse_format(ev: Dict[str, Any]) -> str:
    sid = f"id: {ev['seq']}\n" if ev.get("seq") is not None else ""
    return f"{sid}event: {ev.get('type','message')}\ndata: {json.dumps(ev, ensure_ascii=False, default=str)}\n\n"


bus = EventBus()
