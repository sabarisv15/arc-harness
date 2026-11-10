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
MIN_EVERY_S = 60.0          # shortest repeat interval the API accepts (a smaller one re-ran an agent at every poll)


def _number(v: Any, name: str) -> Optional[float]:
    """None stays None; anything else must be a finite number that is not negative (bool is not a number here)."""
    if v is None:
        return None
    if isinstance(v, bool) or not isinstance(v, (int, float)) or v != v or v in (float("inf"), float("-inf")) or v < 0:
        raise ValueError(f"{name} must be a number of seconds (not negative), got {v!r}")
    return float(v)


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
        # 2026-11-10: series = the id of a recurring job's first occurrence (every occurrence is its own row), due = the
        # time the occurrence was planned for (run_at moves when a failed job is retried). Added to an existing table.
        cols = {r[1] for r in self.conn.execute("PRAGMA table_info(jobs)").fetchall()}
        for col, typ in (("series", "TEXT"), ("due", "REAL")):
            if col not in cols:
                self.conn.execute(f"ALTER TABLE jobs ADD COLUMN {col} {typ}")
        # occurrences re-inserted before this change lost their owner ("scheduler"): give them the user of their payload
        for jid, payload in self.conn.execute("SELECT id, payload FROM jobs WHERE owner='scheduler'").fetchall():
            try:
                user = json.loads(payload or "{}").get("user")
            except ValueError:
                user = None
            if isinstance(user, str) and user:
                self.conn.execute("UPDATE jobs SET owner=? WHERE id=?", (user, jid))
        self.conn.commit()
        self.handlers: Dict[str, Handler] = {}
        self._running = False

    # ---------------- enqueue ----------------
    def add(self, kind: str, payload: Dict[str, Any], run_at: Optional[float] = None, every_s: Optional[float] = None,
            owner: str = "local") -> str:
        """run_at: Unix time of the (first) run, default now. every_s: repeat interval in seconds. Both must be numbers
        (ValueError otherwise): a run_at stored as text never compared as due, so the job stayed pending for ever."""
        run_at = _number(run_at, "run_at") or time.time()
        every_s = _number(every_s, "every_s") or None
        jid = uuid.uuid4().hex[:10]
        self.conn.execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner, series, due) "
                          "VALUES (?,?,?,?,?,?,?,?,?,?)",
                          (jid, kind, json.dumps(payload, ensure_ascii=False), "pending", run_at, every_s, time.time(), owner,
                           jid if every_s else None, run_at))
        self.conn.commit()
        return jid

    def add_watch(self, folder: str, pattern: str, kind: str, payload: Dict[str, Any]) -> str:
        wid = uuid.uuid4().hex[:8]
        self.conn.execute("INSERT INTO watches(id, folder, pattern, kind, payload, seen) VALUES (?,?,?,?,?,?)",
                          (wid, folder, pattern, kind, json.dumps(payload), "[]"))
        self.conn.commit()
        return wid

    def cancel(self, jid: str, owner: Optional[str] = None) -> bool:
        """Cancel a job that has not started and, for a recurring job, its whole series: jid may be any occurrence.
        Waiting occurrences are cancelled; one that is running finishes, but it is not retried and no next occurrence
        is added (_run_one sees every_s cleared). With owner, only that owner's job. False when nothing was changed
        (unknown id, another owner, a one-time job that is already running or finished)."""
        row = self.conn.execute("SELECT series, owner FROM jobs WHERE id=?", (jid,)).fetchone()
        if row is None or (owner is not None and row[1] != owner):
            return False
        series = row[0] or jid
        cur = self.conn.execute("UPDATE jobs SET status='cancelled' WHERE (id=? OR series=?) AND status IN ('pending','scheduled')",
                                (jid, series))
        n = cur.rowcount
        cur = self.conn.execute("UPDATE jobs SET every_s=NULL WHERE (id=? OR series=?) AND status='running' "
                                "AND every_s IS NOT NULL", (jid, series))
        n += cur.rowcount
        self.conn.commit()
        return n > 0

    def list(self, limit: int = 50, owner: Optional[str] = None) -> list:
        """Newest first. With owner, only that owner's jobs."""
        cols = ["id", "kind", "status", "run_at", "every_s", "attempts", "error", "owner", "created", "series"]
        where, args = ("WHERE owner=? ", (owner, limit)) if owner is not None else ("", (limit,))
        cur = self.conn.execute(f"SELECT {', '.join(cols)} FROM jobs {where}ORDER BY created DESC LIMIT ?", args)
        return [dict(zip(cols, r)) for r in cur.fetchall()]

    def get(self, jid: str) -> Optional[Dict[str, Any]]:
        cols = ["id", "kind", "payload", "status", "run_at", "every_s", "attempts", "result", "error", "owner", "series", "due"]
        r = self.conn.execute(f"SELECT {', '.join(cols)} FROM jobs WHERE id=?", (jid,)).fetchone()
        if not r:
            return None
        d = dict(zip(cols, r))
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
                if job.get("every_s") and self._series_cancelled(jid):
                    status = "cancelled"                 # cancelled while it ran: no retry either
                self.conn.execute("UPDATE jobs SET status=?, finished=?, error=?, run_at=? WHERE id=?",
                                  (status, time.time(), err, time.time() + 60 * job["attempts"], jid))
                bus.emit("queue", "job_error", id=jid, kind=job["kind"], error=err[:300])
            else:
                status = "done"
            # reschedule recurring once the job is finished for good (a retry is not a new occurrence), unless the series
            # was cancelled while this occurrence ran. The next occurrence keeps the series id and the owner, and is
            # planned from this one's planned time (not from when it finished, which drifted later every run), moved
            # past now in whole intervals when occurrences were missed.
            if job.get("every_s") and status != "pending" and not self._series_cancelled(jid):
                every, now = float(job["every_s"]), time.time()
                nxt = float(job.get("due") or job["run_at"] or now) + every
                if nxt <= now:
                    nxt += (int((now - nxt) // every) + 1) * every
                self.conn.execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner, series, due) "
                                  "VALUES (?,?,?,?,?,?,?,?,?,?)",
                                  (uuid.uuid4().hex[:10], job["kind"], json.dumps(job["payload"]), "pending", nxt, every,
                                   now, job.get("owner") or "local", job.get("series") or jid, nxt))
            self.conn.commit()

    def _series_cancelled(self, jid: str) -> bool:
        """True when cancel() cleared every_s of this running occurrence."""
        r = self.conn.execute("SELECT every_s FROM jobs WHERE id=?", (jid,)).fetchone()
        return r is None or r[0] is None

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
