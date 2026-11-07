"""Durable task queue + scheduler (SQLite). Survives restarts; runs as a
systemd service so scheduled jobs do not need an app window open
(the weakness Perplexity's local scheduler has).

Job kinds: agent_task (run the orchestrator), ingest, consolidate_memory,
custom (python callable name).
Schedules: one-shot (run_at) or cron-lite interval (every_s), plus
file-event triggers polled from watch folders (Automations-style).
"""
from __future__ import annotations

import asyncio
import json
import sqlite3
import time
import traceback
import uuid
from pathlib import Path
from typing import Any, Awaitable, Callable, Dict, Optional

from .config import settings
from .events import bus

Handler = Callable[[Dict[str, Any]], Awaitable[Dict[str, Any]]]


class Queue:
    def __init__(self, db_path: Optional[str] = None):
        self.db_path = db_path or settings().paths.queue_db
        Path(self.db_path).parent.mkdir(parents=True, exist_ok=True)
        self.conn = sqlite3.connect(self.db_path, check_same_thread=False)
        self.conn.execute("PRAGMA journal_mode=WAL")
        self.conn.execute("""CREATE TABLE IF NOT EXISTS jobs(
            id TEXT PRIMARY KEY, kind TEXT, payload TEXT, status TEXT, run_at REAL, every_s REAL,
            created REAL, started REAL, finished REAL, attempts INTEGER DEFAULT 0, result TEXT, error TEXT, owner TEXT)""")
        self.conn.execute("""CREATE TABLE IF NOT EXISTS watches(
            id TEXT PRIMARY KEY, folder TEXT, pattern TEXT, kind TEXT, payload TEXT, seen TEXT)""")
        self.conn.commit()
        self.handlers: Dict[str, Handler] = {}
        self._running = False

    # ---------------- enqueue ----------------
    def add(self, kind: str, payload: Dict[str, Any], run_at: Optional[float] = None, every_s: Optional[float] = None,
            owner: str = "local") -> str:
        jid = uuid.uuid4().hex[:10]
        self.conn.execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner) VALUES (?,?,?,?,?,?,?,?)",
                          (jid, kind, json.dumps(payload, ensure_ascii=False), "pending", run_at or time.time(), every_s, time.time(), owner))
        self.conn.commit()
        return jid

    def add_watch(self, folder: str, pattern: str, kind: str, payload: Dict[str, Any]) -> str:
        wid = uuid.uuid4().hex[:8]
        self.conn.execute("INSERT INTO watches(id, folder, pattern, kind, payload, seen) VALUES (?,?,?,?,?,?)",
                          (wid, folder, pattern, kind, json.dumps(payload), "[]"))
        self.conn.commit()
        return wid

    def cancel(self, jid: str) -> bool:
        cur = self.conn.execute("UPDATE jobs SET status='cancelled' WHERE id=? AND status IN ('pending','scheduled')", (jid,))
        self.conn.commit()
        return cur.rowcount > 0

    def list(self, limit: int = 50) -> list:
        cur = self.conn.execute("SELECT id, kind, status, run_at, every_s, attempts, error, owner, created FROM jobs ORDER BY created DESC LIMIT ?", (limit,))
        return [dict(zip(["id", "kind", "status", "run_at", "every_s", "attempts", "error", "owner", "created"], r)) for r in cur.fetchall()]

    def get(self, jid: str) -> Optional[Dict[str, Any]]:
        cur = self.conn.execute("SELECT id, kind, payload, status, run_at, every_s, attempts, result, error FROM jobs WHERE id=?", (jid,))
        r = cur.fetchone()
        if not r:
            return None
        d = dict(zip(["id", "kind", "payload", "status", "run_at", "every_s", "attempts", "result", "error"], r))
        d["payload"] = json.loads(d["payload"] or "{}")
        return d

    # ---------------- run ----------------
    def register(self, kind: str, handler: Handler) -> None:
        self.handlers[kind] = handler

    async def run_forever(self, poll_s: float = 2.0, concurrency: int = 2) -> None:
        self._running = True
        # a job still marked running was cut off by a restart: run it again (its attempt is already counted)
        self.conn.execute("UPDATE jobs SET status='pending', run_at=? WHERE status='running'", (time.time(),))
        self.conn.commit()
        sem = asyncio.Semaphore(concurrency)
        while self._running:
            await self._poll_watches()
            now = time.time()
            cur = self.conn.execute("SELECT id FROM jobs WHERE status='pending' AND run_at<=? ORDER BY run_at LIMIT ?", (now, concurrency))
            ids = [r[0] for r in cur.fetchall()]
            for jid in ids:
                cur = self.conn.execute("UPDATE jobs SET status='running', started=?, attempts=attempts+1 WHERE id=? AND status='pending'", (now, jid))
                self.conn.commit()
                if cur.rowcount != 1:            # claimed by another poller already (audit 2026-11-07 F23)
                    continue
                asyncio.create_task(self._run_one(jid, sem))
            await asyncio.sleep(poll_s)

    def stop(self) -> None:
        self._running = False

    async def _run_one(self, jid: str, sem: asyncio.Semaphore) -> None:
        async with sem:
            job = self.get(jid)
            if not job:
                return
            h = self.handlers.get(job["kind"])
            bus.emit("queue", "job_start", id=jid, kind=job["kind"])
            try:
                if h is None:
                    raise RuntimeError(f"no handler for kind {job['kind']}")
                res = await h(job["payload"])
                self.conn.execute("UPDATE jobs SET status='done', finished=?, result=? WHERE id=?",
                                  (time.time(), json.dumps(res, ensure_ascii=False, default=str)[:20000], jid))
                bus.emit("queue", "job_done", id=jid, kind=job["kind"])
            except Exception as e:
                err = f"{type(e).__name__}: {e}\n{traceback.format_exc()[-1500:]}"
                status = "pending" if job["attempts"] < 3 else "failed"
                self.conn.execute("UPDATE jobs SET status=?, finished=?, error=?, run_at=? WHERE id=?",
                                  (status, time.time(), err, time.time() + 60 * job["attempts"], jid))
                bus.emit("queue", "job_error", id=jid, kind=job["kind"], error=err[:300])
            else:
                status = "done"
            # reschedule recurring once the job is finished for good (a retry is not a new occurrence)
            if job.get("every_s") and status != "pending":
                self.conn.execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner) VALUES (?,?,?,?,?,?,?,?)",
                                  (uuid.uuid4().hex[:10], job["kind"], json.dumps(job["payload"]), "pending",
                                   time.time() + float(job["every_s"]), job["every_s"], time.time(), "scheduler"))
            self.conn.commit()

    async def _poll_watches(self) -> None:
        cur = self.conn.execute("SELECT id, folder, pattern, kind, payload, seen FROM watches")
        for wid, folder, pattern, kind, payload, seen in cur.fetchall():
            seen_set = set(json.loads(seen or "[]"))
            p = Path(folder)
            if not p.exists():
                continue
            new = [str(f) for f in p.glob(pattern) if f.is_file() and str(f) not in seen_set]
            for f in new[:20]:
                pl = json.loads(payload)
                pl["file"] = f
                self.add(kind, pl, owner=f"watch:{wid}")
                seen_set.add(f)
            if new:
                self.conn.execute("UPDATE watches SET seen=? WHERE id=?", (json.dumps(sorted(seen_set)[-5000:]), wid))
                self.conn.commit()
