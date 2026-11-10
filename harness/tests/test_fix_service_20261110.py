"""Service-layer fixes of 2026-11-10 (review findings 1-13): path names, the shared subagent budget, owner checks,
run registration, eviction timers, rewind, uploads, blocking work off the event loop, child processes, the index key,
transcribe folders, the queue's recurring jobs, event replay, memory, and the bridge (steer, memory, run files).
Run: python -m unittest -v tests.test_fix_service_20261110"""
import asyncio
import concurrent.futures
import contextlib
import importlib.util
import io
import json
import os
import sqlite3
import tempfile
import time
import unittest
import uuid
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from tests.test_fix_transcribe_pages import FakeLLM as PageLLM, FakeSandbox
from harness import ingest as ingest_mod, memory as memory_mod, subagents, workspace as workspace_mod
from harness.config import settings
from harness.events import EventBus, bus, sse_format
from harness.hooks import Hooks, HookState
from harness.index import Index
from harness.memory import Memory
from harness.queue import Queue
from harness.tools import animation, picture, transcribe
from harness.tools.base import ToolContext
from harness.workspace import Workspace

ROOT = Path(__file__).resolve().parent.parent
MODEL = settings().llm.model


def run(coro):
    loop = asyncio.new_event_loop()
    try:
        return loop.run_until_complete(coro)
    finally:
        loop.close()


def uid(prefix: str) -> str:
    return prefix + uuid.uuid4().hex[:8]


def on_loop() -> bool:
    """True when the caller runs on an event loop's thread (a to_thread worker has no running loop)."""
    try:
        asyncio.get_running_loop()
        return True
    except RuntimeError:
        return False


@contextlib.contextmanager
def patched(obj, **kw):
    old = {k: getattr(obj, k) for k in kw}
    for k, v in kw.items():
        setattr(obj, k, v)
    try:
        yield obj
    finally:
        for k, v in old.items():
            setattr(obj, k, v)


@contextlib.contextmanager
def plain_model(delay: float = 0.0):
    """The mock model answers "ok" at once (or after `delay` seconds) with no tool calls."""
    def script(body):
        if delay:
            time.sleep(delay)
        return {"content": "ok"}
    had = th.mock_vllm.SCRIPTS.get(MODEL)
    th.mock_vllm.SCRIPTS[MODEL] = script
    try:
        yield
    finally:
        if had is None:
            th.mock_vllm.SCRIPTS.pop(MODEL, None)
        else:
            th.mock_vllm.SCRIPTS[MODEL] = had


def api_client():
    from starlette.testclient import TestClient
    from harness import api
    return TestClient(api.app), api


def chat(c, sid, text="hi", user=None, **extra):
    body = {"model": "arcnave", "session_id": sid, "messages": [{"role": "user", "content": text}], **extra}
    return c.post("/v1/chat/completions", json=body, headers={"X-User": user} if user else {})


# ------------------------------------------------------------------------------------------------ 1
class PathNames(unittest.TestCase):
    def test_dot_names_never_leave_the_data_folders(self):
        for fn in (workspace_mod._safe, memory_mod._safe):
            self.assertEqual([fn(".."), fn("."), fn(""), fn("...")], ["x", "x", "x", "x"])
            self.assertEqual(fn(".git"), "_git")
            self.assertEqual(fn("a.b-c_d"), "a.b-c_d")
        base = Path(settings().paths.workspaces_dir).resolve()
        ws = Workspace("..", "..")
        self.assertTrue(ws.path.resolve().is_relative_to(base))
        self.assertEqual(len(ws.path.resolve().relative_to(base).parts), 2)
        mbase = Path(settings().paths.memory_dir).resolve()
        m = Memory("..")
        self.assertTrue(m.root.resolve().is_relative_to(mbase))
        self.assertNotEqual(m.root.resolve(), mbase)
        self.assertNotEqual(m.file.resolve(), (Path(settings().paths.data_dir) / "MEMORY.md").resolve())

    def test_containment_is_checked_after_the_sanitiser(self):
        with mock.patch.object(workspace_mod, "_safe", return_value=".."):
            with self.assertRaises(ValueError):
                Workspace("u", "w")
        with mock.patch.object(memory_mod, "_safe", return_value=".."):
            with self.assertRaises(ValueError):
                Memory("u")


# ------------------------------------------------------------------------------------------------ 2
class FakeSub:
    """Stands in for the subagent's Orchestrator: one step that records usage."""
    made = []

    def __init__(self, **kw):
        self.session_id = kw["session_id"]
        self.settings = settings()
        self.hstate = HookState("standard")
        self.hooks = Hooks(self.hstate)
        self.tctx = SimpleNamespace(extra={})
        bus.emit(self.session_id, "session_start")
        FakeSub.made.append(self)

    def load_state(self):
        return False

    async def run(self, task):
        iv = self.hooks.before_step()
        self.stopped = iv is not None and iv.control == "stop"
        self.hooks.add_usage(700, 50, 0)
        if "hang" in task:
            await asyncio.sleep(3600)
        return SimpleNamespace(final="done", stopped_by="final", steps=1, receipt="")

    def save_state(self):
        pass

    def close(self):
        bus.emit(self.session_id, "session_end")


class SubagentSharedBudget(unittest.TestCase):
    def parent(self, used=1000):
        root = Path(tempfile.mkdtemp(prefix="sub_"))
        hooks = Hooks(HookState("standard"))
        hooks.s.tokens = used
        ctx = ToolContext(sandbox=FakeSandbox(root), workdir=str(root), session_id=uid("par"))
        cap = lambda: settings().budget.max_total_tokens          # noqa: E731
        ctx.extra.update(add_usage=hooks.add_usage, budget_left=lambda: cap() - hooks.s.tokens if cap() else 1,
                         effort_name="standard")
        return ctx, hooks

    def test_usage_counts_on_the_parent_live_and_once(self):
        ctx, hooks = self.parent(1000)
        with mock.patch("harness.orchestrator.Orchestrator", FakeSub):
            out = run(subagents._run_sub(ctx, "general", "do it", "/work/o.md", "light"))
        sub = FakeSub.made[-1]
        self.assertIn("finished", out)
        self.assertEqual(hooks.s.tokens, 1750)                 # 1000 + 750, not billed again afterwards
        self.assertEqual(sub.hstate.tokens, 1750)              # the subagent started at the parent's 1000
        self.assertEqual(bus.history(sub.session_id), [])      # its event history was dropped after close()

    def test_a_stopped_subagent_has_been_billed_and_is_dropped(self):
        ctx, hooks = self.parent(1000)

        async def go():
            t = asyncio.create_task(subagents._run_sub(ctx, "general", "hang here", "/work/o.md", "light"))
            await asyncio.sleep(0.05)
            t.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await t
        with mock.patch("harness.orchestrator.Orchestrator", FakeSub):
            run(go())
        self.assertEqual(hooks.s.tokens, 1750)
        self.assertEqual(bus.history(FakeSub.made[-1].session_id), [])

    def test_a_siblings_spend_stops_this_subagent(self):
        with patched(settings().budget, max_total_tokens=1500):
            ctx, hooks = self.parent(1000)
            sub = FakeSub(session_id=uid("s"))
            subagents._share_budget(ctx, sub)
            self.assertEqual(sub.hstate.tokens, 1000)
            hooks.add_usage(600, 0, 0)                         # another subagent's usage, counted on the parent
            iv = sub.hooks.before_step()
            self.assertEqual(sub.hstate.tokens, 1600)
            self.assertEqual((iv.name, iv.control), ("budget_stop", "stop"))


# ------------------------------------------------------------------------------------------------ 3
class OwnerChecks(unittest.TestCase):
    def test_rewind_send_now_detail_and_list_are_the_owners(self):
        c, api = api_client()
        sid, a, b = uid("own"), {"X-User": "alice-o"}, {"X-User": "bob-o"}
        with plain_model():
            self.assertEqual(chat(c, sid, user="alice-o").status_code, 200)
        self.assertEqual(c.post(f"/sessions/{sid}/rewind", json={"user_turn": 1}, headers=b).status_code, 403)
        self.assertEqual(c.post(f"/sessions/{sid}/send_now", headers=b).status_code, 403)
        self.assertEqual(c.post(f"/sessions/{sid}/send_now", headers=a).status_code, 200)
        # evicted or after a restart: the session is unbound, the owner comes from the trajectory's first record
        api._sessions.pop(sid, None)
        api._session_user.pop(sid, None)
        self.assertEqual(api._owner_of(sid), "alice-o")
        self.assertEqual(c.get(f"/sessions/{sid}", headers=b).status_code, 403)
        self.assertEqual(c.get(f"/sessions/{sid}", headers=a).status_code, 200)
        self.assertEqual(c.post(f"/sessions/{sid}/cancel", headers=b).status_code, 403)
        with plain_model():
            self.assertEqual(chat(c, sid, user="bob-o").status_code, 403)
        self.assertEqual(api._owner_of(sid + "-subgen1"), "alice-o")       # a subagent's session is its chat's
        ids = lambda h: [s["id"] for s in c.get("/sessions", headers=h).json()["sessions"]]   # noqa: E731
        self.assertIn(sid, ids(a))
        self.assertNotIn(sid, ids(b))

    def test_memory_is_the_callers(self):
        c, _ = api_client()
        a, b = {"X-User": "alice-m"}, {"X-User": "bob-m"}
        r = c.post("/memory", json={"user": "bob-m", "fact": "alice keeps bees"}, headers=a)
        self.assertEqual(r.status_code, 200)
        self.assertIn("alice keeps bees", c.get("/memory", headers=a).text)
        self.assertNotIn("alice keeps bees", c.get("/memory?user=alice-m", headers=b).text)
        self.assertNotIn("alice keeps bees", Memory("bob-m").file.read_text(encoding="utf-8"))

    def test_tasks_are_the_callers_and_validated(self):
        c, api = api_client()
        a, b = {"X-User": "alice-t"}, {"X-User": "bob-t"}
        far = time.time() + 86400
        r = c.post("/tasks", json={"kind": "consolidate_memory", "payload": {"user": "bob-t"}, "run_at": far}, headers=a)
        jid = r.json()["id"]
        job = api._queue.get(jid)
        self.assertEqual((job["owner"], job["payload"]["user"]), ("alice-t", "alice-t"))
        self.assertNotIn(jid, [j["id"] for j in c.get("/tasks", headers=b).json()["jobs"]])
        self.assertIn(jid, [j["id"] for j in c.get("/tasks", headers=a).json()["jobs"]])
        self.assertFalse(c.post(f"/tasks/{jid}/cancel", headers=b).json()["ok"])
        self.assertTrue(c.post(f"/tasks/{jid}/cancel", headers=a).json()["ok"])
        bad = c.post("/tasks", json={"kind": "consolidate_memory", "run_at": "tomorrow"}, headers=a)
        self.assertEqual(bad.status_code, 400)
        self.assertIn("run_at must be", bad.json()["error"])
        bad = c.post("/tasks", json={"kind": "consolidate_memory", "every_s": 5, "run_at": far}, headers=a)
        self.assertEqual(bad.status_code, 400)
        self.assertIn("at least 60", bad.json()["error"])

    def test_approve_without_session_id_checks_the_asking_chat(self):
        c, api = api_client()
        sid, rid = uid("apr"), uid("r")
        api._session_user[sid] = "alice-a"
        loop = asyncio.new_event_loop()
        fut = loop.create_future()
        api.gate._pending[rid], api.gate._owner[rid] = fut, (sid, "confirm")
        try:
            r = c.post("/approve", json={"request_id": rid, "approved": True}, headers={"X-User": "bob-a"})
            self.assertEqual(r.status_code, 403)
            self.assertFalse(fut.done())
            r = c.post("/approve", json={"request_id": rid, "approved": True}, headers={"X-User": "alice-a"})
            self.assertTrue(r.json()["ok"])
            self.assertTrue(fut.result())
        finally:
            api.gate._pending.pop(rid, None)
            api.gate._owner.pop(rid, None)
            api._session_user.pop(sid, None)
            loop.close()


# ------------------------------------------------------------------------------------------------ 4
class RunLifecycle(unittest.TestCase):
    def test_two_stream_posts_at_once_start_one_run(self):
        import httpx
        from harness import api
        sid = uid("race")

        async def go():
            body = {"model": "arcnave", "session_id": sid, "stream": True, "messages": [{"role": "user", "content": "hi"}]}
            async with httpx.AsyncClient(transport=httpx.ASGITransport(app=api.app), base_url="http://t", timeout=60) as c:
                rs = await asyncio.gather(c.post("/v1/chat/completions", json=body),
                                          c.post("/v1/chat/completions", json=body))
            api._cancel_evict_timer(sid)
            return rs
        with plain_model(delay=0.4):
            rs = run(go())
        self.assertEqual([r.status_code for r in rs], [200, 200])
        self.assertEqual(sum("still answering" in r.text for r in rs), 1)      # the other one ran; this one was queued
        self.assertTrue(all("[DONE]" in r.text for r in rs))

    def test_only_the_last_run_ends_timer_evicts(self):
        from harness import api
        sid = uid("ev")
        closed = []

        class Orch:
            def save_state(self):
                pass

            def close(self):
                closed.append(1)

        async def go():
            api._sessions[sid] = Orch()
            api._arm_evict(sid)                       # the first answer ended
            first = api._evict_timers[sid]
            await asyncio.sleep(0.2)
            api._arm_evict(sid)                       # a later answer ended
            await asyncio.sleep(0.2)                  # the first timer's time has passed
            self.assertTrue(first.done())
            self.assertIn(sid, api._sessions)
            self.assertEqual(len([t for t in asyncio.all_tasks() if t.get_coro().__name__ == "_evict_later"]), 1)
            await asyncio.sleep(0.25)
            self.assertNotIn(sid, api._sessions)
        with patched(api, SESSION_IDLE_EVICT_S=0.3):
            run(go())
        self.assertEqual(closed, [1])

    def test_rewind_of_an_unloaded_session_is_not_kept_in_memory(self):
        c, api = api_client()
        sid, h = uid("rwx"), {"X-User": "rw-u"}
        with plain_model():
            self.assertEqual(chat(c, sid, "q1", user="rw-u", workspace="ws-rw").status_code, 200)
            self.assertEqual(chat(c, sid, "q2", user="rw-u", workspace="ws-rw").status_code, 200)
            api._sessions.pop(sid)
            r = c.post(f"/sessions/{sid}/rewind", json={"user_turn": 2, "workspace": "ws-rw"}, headers=h)
            self.assertEqual(r.status_code, 200, r.text)
            self.assertTrue(r.json()["conversation"]["ok"])
            self.assertNotIn(sid, api._sessions)
            self.assertEqual(chat(c, sid, "q2 again", user="rw-u", workspace="ws-rw").status_code, 200)
        o = api._sessions[sid]
        self.assertEqual(Path(o.workdir), Workspace("rw-u", "ws-rw").path.resolve())
        self.assertEqual(len([m for m in o.ctx.messages if m["role"] == "user"]), 2)

    def test_upload_copy_is_removed_and_the_size_is_capped(self):
        c, api = api_client()
        incoming = Path(settings().paths.uploads_dir) / "incoming"
        r = c.post("/ingest", data={"scope": uid("up")}, files={"file": ("n.txt", b"hello upload text", "text/plain")})
        self.assertEqual(r.status_code, 200, r.text)
        self.assertEqual(list(incoming.glob("*_n.txt")), [])
        self.assertEqual(api.MAX_UPLOAD_BYTES, 200 * 1024 * 1024)
        with patched(api, MAX_UPLOAD_BYTES=5):
            r = c.post("/ingest", data={"scope": uid("up")}, files={"file": ("big.txt", b"more than five", "text/plain")})
        self.assertEqual(r.status_code, 413)
        self.assertIn("upload limit", r.json()["error"])
        self.assertEqual(list(incoming.glob("*_big.txt")), [])
        dst = Path(tempfile.mkdtemp()) / "x.bin"
        self.assertFalse(api._save_upload(io.BytesIO(b"x" * 10), dst, 5))
        self.assertTrue(api._save_upload(io.BytesIO(b"x" * 5), dst, 5))


# ------------------------------------------------------------------------------------------------ 5
class OffTheEventLoop(unittest.TestCase):
    def test_ingest_hashes_and_indexes_in_worker_threads(self):
        d = Path(tempfile.mkdtemp(prefix="thr_"))
        src = d / "t.txt"
        src.write_text("thread test text", encoding="utf-8")
        ix = Index(str(d / "ix.sqlite"))
        seen = {}
        real_hash, real_add = ingest_mod.file_hash, ix.add_document

        def fake_hash(p):
            seen["hash"] = on_loop()
            return real_hash(p)

        def fake_add(*a, **k):
            seen["add"] = on_loop()
            return real_add(*a, **k)
        ix.add_document = fake_add
        with mock.patch.object(ingest_mod, "file_hash", fake_hash):
            run(ingest_mod.Ingestor(index=ix).ingest(src, scope="thr"))
        self.assertEqual(seen, {"hash": False, "add": False})

    def test_chat_runs_git_and_the_session_note_in_worker_threads(self):
        c, _ = api_client()
        seen = {}
        real_cp, real_note = Workspace.checkpoint, Memory.note_session

        def cp(self, sid):
            seen["checkpoint"] = on_loop()
            return real_cp(self, sid)

        def note(self, *a):
            seen["note"] = on_loop()
            return real_note(self, *a)
        with plain_model(), mock.patch.object(Workspace, "checkpoint", cp), mock.patch.object(Memory, "note_session", note):
            self.assertEqual(chat(c, uid("thr"), user="thr-u").status_code, 200)
        self.assertEqual(seen, {"checkpoint": False, "note": False})


# ------------------------------------------------------------------------------------------------ 6
class FakeProc:
    def __init__(self):
        self.returncode, self.killed, self.waited = None, False, False

    async def communicate(self):
        await asyncio.sleep(3600)

    def kill(self):
        self.killed = True

    async def wait(self):
        self.waited, self.returncode = True, -9
        return -9


class ChildProcesses(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="anim_"))
        self.ctx = ToolContext(sandbox=FakeSandbox(self.root), workdir=str(self.root), session_id="anim")
        self.procs, self.held = [], []

        async def spawn(*a, cwd=None, **k):
            if cwd:                                   # like a grandchild that still holds a file in the temp folder
                self.held.append(open(Path(cwd) / "held.bin", "wb"))
            self.procs.append(FakeProc())
            return self.procs[-1]
        self.p = [mock.patch.object(asyncio, "create_subprocess_exec", spawn),
                  mock.patch.object(animation, "check_scene", return_value=[])]
        for x in self.p:
            x.start()

    def tearDown(self):
        for x in self.p:
            x.stop()
        for f in self.held:
            f.close()

    def test_render_timeout_gives_its_own_result_and_reaps_the_child(self):
        with patched(settings().manim, python="py", timeout_s=0.05):
            out = run(animation.render_animation(self.ctx, "code", "S", "x"))
        self.assertIn("did not finish within 0.05s", out)
        self.assertIn("make the scene shorter", out)
        self.assertTrue(self.procs[0].killed and self.procs[0].waited)

    def test_stop_during_a_render_stays_a_cancel(self):
        async def go():
            t = asyncio.create_task(animation.render_animation(self.ctx, "code", "S", "x"))
            await asyncio.sleep(0.05)
            t.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await t
        with patched(settings().manim, python="py", timeout_s=30):
            run(go())
        self.assertTrue(self.procs[0].killed and self.procs[0].waited)

    def test_picture_probe_reaps_the_browser_on_timeout_and_on_cancel(self):
        async def cancelled():
            t = asyncio.create_task(picture.probe("<svg></svg>"))
            await asyncio.sleep(0.05)
            t.cancel()
            with self.assertRaises(asyncio.CancelledError):
                await t
        with patched(settings().browser, python="py"):
            with patched(picture, PROBE_TIMEOUT_S=0.05):
                r = run(picture.probe("<svg></svg>"))
            self.assertIn("Timeout", r["error"])
            run(cancelled())
        self.assertEqual([(p.killed, p.waited) for p in self.procs], [(True, True), (True, True)])


# ------------------------------------------------------------------------------------------------ 7
class IndexKeyedByContent(unittest.TestCase):
    def test_two_files_with_one_name_keep_their_own_rows(self):
        d = Path(tempfile.mkdtemp(prefix="ix_"))
        ix = Index(str(d / "ix.sqlite"))
        for sub, text in (("a", "the heron stands in shallow water"), ("b", "the quartz vein crosses the granite")):
            (d / sub).mkdir()
            (d / sub / "notes.txt").write_text(text, encoding="utf-8")
        ing = ingest_mod.Ingestor(index=ix)
        ma = run(ing.ingest(d / "a" / "notes.txt", scope="same"))
        mb = run(ing.ingest(d / "b" / "notes.txt", scope="same"))
        self.assertNotEqual(ma["hash"], mb["hash"])
        self.assertEqual(ix.search("same", "heron")[0]["src"], ma["hash"])
        self.assertEqual(ix.search("same", "quartz")[0]["src"], mb["hash"])
        run(ing.ingest(d / "a" / "notes.txt", scope="same"))            # cached path: nothing lost, nothing doubled
        self.assertEqual(ix.list_documents("same"), [("notes.txt", 1), ("notes.txt", 1)])
        self.assertTrue(ix.has_document("same", "notes.txt", ma["hash"]))
        ix.conn.execute("DELETE FROM docs WHERE src=?", (ma["hash"],))
        ix.conn.commit()
        run(ing.ingest(d / "a" / "notes.txt", scope="same"))            # cached path re-indexes the missing one
        self.assertEqual(len(ix.search("same", "heron")), 1)
        self.assertEqual(len(ix.search("same", "quartz")), 1)

    def test_an_index_made_before_the_change_still_opens(self):
        db = str(Path(tempfile.mkdtemp(prefix="ixold_")) / "ix.sqlite")
        conn = sqlite3.connect(db)
        conn.execute("CREATE TABLE labels(scope TEXT, doc TEXT, page INTEGER, label TEXT, PRIMARY KEY(scope, doc, page))")
        conn.execute("CREATE TABLE docs(id INTEGER PRIMARY KEY, scope TEXT, doc TEXT, page INTEGER, chunk INTEGER, "
                     "text TEXT, hash TEXT, emb BLOB)")
        conn.execute("CREATE VIRTUAL TABLE fts USING fts5(text, scope UNINDEXED, doc UNINDEXED, page UNINDEXED, "
                     "chunk UNINDEXED, content='docs', content_rowid='id', tokenize='unicode61 remove_diacritics 0')")
        conn.execute("CREATE TRIGGER docs_ai AFTER INSERT ON docs BEGIN INSERT INTO fts(rowid, text, scope, doc, page, chunk) "
                     "VALUES (new.id, new.text, new.scope, new.doc, new.page, new.chunk); END")
        conn.execute("CREATE TRIGGER docs_ad AFTER DELETE ON docs BEGIN INSERT INTO fts(fts, rowid, text, scope, doc, page, chunk) "
                     "VALUES('delete', old.id, old.text, old.scope, old.doc, old.page, old.chunk); END")
        conn.execute("INSERT INTO docs(scope, doc, page, chunk, text, hash) VALUES ('s', 'old.pdf', 1, 0, 'ancient alphabet', 'h')")
        conn.execute("INSERT INTO labels VALUES ('s', 'old.pdf', 1, '12')")
        conn.commit()
        conn.close()
        ix = Index(db)
        hit = ix.search("s", "alphabet")[0]
        self.assertEqual((hit["doc"], hit["label"], hit["src"]), ("old.pdf", "12", ""))
        ix.add_document("s", "old.pdf", ["modern alphabet"], labels=["3"], src="abc")
        self.assertEqual(ix.list_documents("s"), [("old.pdf", 1)])       # the row of unknown source was replaced
        self.assertEqual(ix.search("s", "modern")[0]["label"], "3")


# ------------------------------------------------------------------------------------------------ 8
class TranscribeFolders(unittest.TestCase):
    def test_each_pdf_gets_its_own_rows_folder(self):
        root = Path(tempfile.mkdtemp(prefix="rows_"))
        for n in ("june.pdf", "july.pdf"):
            (root / n).write_bytes(b"%PDF-1.4 fake")
        ctx = ToolContext(sandbox=FakeSandbox(root), workdir=str(root), session_id="t", llm=PageLLM())
        with mock.patch.object(transcribe, "render_pdf_page_long_side", return_value=b"\xff\xd8jpeg"), \
                mock.patch.object(transcribe, "pdf_page_count", return_value=2):
            a = run(transcribe.transcribe_pages(ctx, "/work/june.pdf"))
            b = run(transcribe.transcribe_pages(ctx, "/work/july.pdf", pages=[1]))
        self.assertIn("/work/rows/june/page_002.md: 3 table lines", a)
        self.assertIn("written to /work/rows/june/page_NNN.md", a)
        self.assertIn("/work/rows/july/page_001.md", b)
        self.assertEqual(sorted(p.name for p in (root / "rows" / "june").iterdir()), ["page_001.md", "page_002.md"])
        self.assertEqual(sorted(p.name for p in (root / "rows" / "july").iterdir()), ["page_001.md"])
        self.assertEqual(list((root / "rows").glob("page_*.md")), [])
        desc = transcribe.default_registry.get("transcribe_pages").description if hasattr(transcribe, "default_registry") \
            else __import__("harness.tools.base", fromlist=["default_registry"]).default_registry.get("transcribe_pages").description
        self.assertIn("/work/rows/<pdf name>/page_NNN.md", desc)

    def test_uploads_with_one_name_do_not_share_a_folder(self):
        p = Path("/x/docs/0123456789abcdef/statement.pdf")
        self.assertEqual(transcribe.rows_dir(p, {"hash": "0123456789abcdef"}), "/work/rows/statement_012345")
        self.assertEqual(transcribe.rows_dir(p, {"hash": "fedcba9876543210"}), "/work/rows/statement_fedcba")
        self.assertEqual(transcribe.rows_dir(Path("/w/my report (1).pdf")), "/work/rows/my_report__1")


# ------------------------------------------------------------------------------------------------ 9
class RecurringJobs(unittest.TestCase):
    def q(self):
        return Queue(str(Path(tempfile.mkdtemp(prefix="q_")) / "q.sqlite"))

    def test_next_occurrence_keeps_series_owner_and_grid(self):
        q = self.q()

        async def ok(payload):
            return {}
        q.register("k", ok)
        t0 = time.time() - 10000
        jid = q.add("k", {"user": "u1"}, run_at=t0, every_s=3600, owner="u1")
        q.conn.execute("UPDATE jobs SET status='running', attempts=1 WHERE id=?", (jid,))
        run(q._run_one(jid, asyncio.Semaphore(1)))
        nxt = [j for j in q.list() if j["status"] == "pending"]
        self.assertEqual(len(nxt), 1)
        self.assertEqual((nxt[0]["owner"], nxt[0]["series"]), ("u1", jid))
        self.assertGreater(nxt[0]["run_at"], time.time())
        self.assertLess(nxt[0]["run_at"], time.time() + 3600)
        self.assertAlmostEqual((nxt[0]["run_at"] - t0) % 3600, 0, places=3)
        # any occurrence's id cancels the series; another owner cannot
        self.assertFalse(q.cancel(jid, owner="someone-else"))
        self.assertTrue(q.cancel(jid, owner="u1"))
        self.assertEqual(q.get(nxt[0]["id"])["status"], "cancelled")

    def test_cancel_while_an_occurrence_runs_stops_the_series(self):
        q = self.q()
        gate = {}

        async def slow(payload):
            await gate["ev"].wait()
            return {}
        q.register("k", slow)
        jid = q.add("k", {}, every_s=3600, owner="u1")
        q.conn.execute("UPDATE jobs SET status='running', attempts=1 WHERE id=?", (jid,))

        async def go():
            gate["ev"] = asyncio.Event()
            t = asyncio.create_task(q._run_one(jid, asyncio.Semaphore(1)))
            await asyncio.sleep(0.05)
            self.assertTrue(q.cancel(jid))
            gate["ev"].set()
            await t
        run(go())
        self.assertEqual([(j["id"], j["status"]) for j in q.list()], [(jid, "done")])     # no next occurrence

    def test_times_must_be_numbers(self):
        q = self.q()
        for kw in ({"run_at": "tomorrow"}, {"every_s": "60"}, {"run_at": True}, {"every_s": -5}):
            with self.assertRaises(ValueError):
                q.add("k", {}, **kw)

    def test_a_queue_made_before_the_change_is_migrated(self):
        db = str(Path(tempfile.mkdtemp(prefix="qold_")) / "q.sqlite")
        conn = sqlite3.connect(db)
        conn.execute("CREATE TABLE jobs(id TEXT PRIMARY KEY, kind TEXT, payload TEXT, status TEXT, run_at REAL, every_s REAL, "
                     "created REAL, started REAL, finished REAL, attempts INTEGER DEFAULT 0, result TEXT, error TEXT, owner TEXT)")
        conn.execute("INSERT INTO jobs(id, kind, payload, status, run_at, every_s, created, owner) VALUES "
                     "('old1', 'k', '{\"user\": \"u9\"}', 'pending', 1.0, 86400, 1.0, 'scheduler')")
        conn.commit()
        conn.close()
        q = Queue(db)
        self.assertEqual([j["id"] for j in q.list(owner="u9")], ["old1"])
        self.assertTrue(q.cancel("old1", owner="u9"))


# ------------------------------------------------------------------------------------------------ 10
class EventReplay(unittest.TestCase):
    def test_replay_of_a_finished_session_ends(self):
        b = EventBus()
        b.emit("s", "a")
        b.emit("s", "session_end")

        async def go():
            return [ev["type"] async for ev in b.subscribe("s", replay=True)]
        self.assertEqual(run(asyncio.wait_for(go(), 2)), ["a", "session_end"])
        self.assertEqual(b.subscribers("s"), 0)

    def test_sequence_numbers_and_replay_after_an_id(self):
        b = EventBus()
        e1, e2 = b.emit("s", "a"), b.emit("s", "b")
        b.emit("s", "session_end")
        self.assertEqual(e2["seq"], e1["seq"] + 1)
        self.assertTrue(sse_format(e2).startswith(f"id: {e2['seq']}\nevent: b\n"))

        async def go():
            return [ev["type"] async for ev in b.subscribe("s", replay=True, after=e1["seq"])]
        self.assertEqual(run(asyncio.wait_for(go(), 2)), ["b", "session_end"])
        b.drop("s")
        self.assertGreater(b.emit("s", "c")["seq"], e2["seq"])          # ids keep rising after the history was dropped

    def test_events_route_honours_last_event_id(self):
        c, _ = api_client()
        sid = uid("evt")
        e1, e2 = bus.emit(sid, "alpha_ev"), bus.emit(sid, "beta_ev")
        bus.emit(sid, "session_end")
        try:
            text = c.get(f"/events/{sid}", headers={"Last-Event-ID": str(e1["seq"])}).text
            self.assertIn(f"id: {e2['seq']}\nevent: beta_ev", text)
            self.assertNotIn("alpha_ev", text)
            self.assertIn("alpha_ev", c.get(f"/events/{sid}").text)
        finally:
            bus.drop(sid)

    def test_a_jobs_event_history_is_dropped(self):
        from harness import api
        with plain_model():
            res = run(api._h_agent_task({"task": "say ok", "user": "job-u", "effort": "light"}))
        self.assertTrue(res["session"].startswith("job-"))
        self.assertEqual(bus.history(res["session"]), [])


# ------------------------------------------------------------------------------------------------ 12
class MemoryFile(unittest.TestCase):
    def test_a_full_file_shows_its_heading_and_newest_lines(self):
        m = Memory(uid("mem"))
        for i in range(120):
            m.remember(f"fact number {i} about the user's project")
        m.remember("the newest fact of all")
        t = m.inject_text()
        self.assertLessEqual(len(t), memory_mod.MAX_INJECT + 200)        # clean_untrusted may add a short header
        self.assertIn("# Memory", t)
        self.assertIn("the newest fact of all", t)
        self.assertNotIn("fact number 0 ", t)
        self.assertIn("older lines of this memory file are not shown", t)
        self.assertEqual(memory_mod.newest_within("short\n"), "short\n")

    def test_consolidate_keeps_changes_made_during_the_model_call_and_archives_what_it_read(self):
        m = Memory(uid("mem"))
        m.remember("the user's cat is called Mittens")
        for i in range(45):
            (m.root / "sessions" / f"{1000 + i}_s{i}.md").write_text(f"# session s{i}\ntask: t{i}\n", encoding="utf-8")
        seen = {}

        class LLM:
            async def chat(self, msgs, **kw):
                seen["notes"] = msgs[1]["content"]
                m.remember("prefers answers in Tamil")           # during the model call
                m.forget("Mittens")
                return SimpleNamespace(content="# Memory\n## Pets\n- The user's cat is called Mittens\n- Works on a physics book")
        out = run(m.consolidate(LLM()))
        self.assertIn("Works on a physics book", out)
        self.assertIn("prefers answers in Tamil", out)
        self.assertNotIn("Mittens", out)
        self.assertNotIn("session s4\n", seen["notes"])           # the 5 oldest were not read ...
        self.assertIn("session s44", seen["notes"])
        left = sorted(p.name for p in (m.root / "sessions").glob("*.md"))
        self.assertEqual(left, [f"{1000 + i}_s{i}.md" for i in range(5)])   # ... and wait for the next run
        self.assertEqual(len(list((m.root / "sessions" / "archive").glob("*.md"))), 40)
        self.assertFalse((m.root / "MEMORY.md.tmp").exists())

    def test_memory_off_injects_nothing_and_writes_no_note(self):
        c, api = api_client()
        user, off, on = uid("memu"), uid("moff"), uid("mon")
        Memory(user).remember("drinks filter coffee")
        with plain_model():
            self.assertEqual(chat(c, off, user=user, memory=False).status_code, 200)
            self.assertEqual(chat(c, on, user=user).status_code, 200)
        sys_text = lambda sid: " ".join(m["content"] for m in api._sessions[sid].ctx.system_messages())   # noqa: E731
        self.assertNotIn("filter coffee", sys_text(off))
        self.assertIn("filter coffee", sys_text(on))
        notes = [p.name for p in (Memory(user).root / "sessions").glob("*.md")]
        self.assertTrue(any(on in n for n in notes))
        self.assertFalse(any(off in n for n in notes))


# ------------------------------------------------------------------------------------------------ 13 (harness side)
class QueueOnly(unittest.TestCase):
    def test_queue_only_is_refused_when_no_run_is_going(self):
        c, api = api_client()
        sid = uid("qo")
        r = chat(c, sid, "steer", queue_only=True)
        self.assertEqual(r.status_code, 409)
        self.assertEqual(r.json()["error"]["type"], "not_busy")
        self.assertNotIn(sid, api._sessions)                       # nothing was started or loaded
        with plain_model():
            self.assertEqual(chat(c, sid, "first").status_code, 200)
        steps = api._sessions[sid].hstate.steps
        api._run_tasks[sid] = concurrent.futures.Future()          # a run that has not finished
        try:
            r = chat(c, sid, "steer", queue_only=True)
            self.assertEqual(r.status_code, 200)
            self.assertTrue(r.json()["arcnave"]["queued"])
            self.assertEqual(api._sessions[sid].hstate.steps, steps)
        finally:
            api._run_tasks.pop(sid, None)


# ------------------------------------------------------------------------------------------------ bridge (5, 11, 13)
def load_bridge():
    path = ROOT.parent / "bridge" / "harness_bridge.py"
    safety = ROOT.parent / "safety"
    if not path.is_file() or not (safety / "arcnave").is_dir():
        return None
    os.environ.setdefault("BRIDGE_DATA", tempfile.mkdtemp(prefix="bridge_data_"))
    os.environ.setdefault("BRIDGE_WEB", tempfile.mkdtemp(prefix="bridge_web_"))
    os.environ.setdefault("BRIDGE_SAFETY_PATH", str(safety))
    os.environ.setdefault("BRIDGE_HARNESS_URL", "http://127.0.0.1:9")       # never reached: httpx is faked below
    try:
        spec = importlib.util.spec_from_file_location("harness_bridge_under_test", path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod
    except Exception as e:                                                  # fastapi / httpx / the safety package missing
        print(f"bridge not loaded: {type(e).__name__}: {e}")
        return None


BRIDGE = load_bridge()


class FakeResp:
    def __init__(self, status, data):
        self.status_code, self._data, self.text = status, data, json.dumps(data)

    def json(self):
        return self._data


def fake_httpx(calls, post=None, get=None):
    class Client:
        def __init__(self, *a, **k):
            pass

        async def __aenter__(self):
            return self

        async def __aexit__(self, *a):
            return False

        async def post(self, url, json=None, headers=None, **k):
            calls.append(("POST", url, json))
            return post(url, json) if post else FakeResp(200, {})

        async def get(self, url, headers=None, **k):
            calls.append(("GET", url, None))
            return get(url) if get else FakeResp(200, {})
    return Client


@unittest.skipUnless(BRIDGE is not None, "the bridge (bridge/harness_bridge.py with its safety package) is not here")
class Bridge(unittest.TestCase):
    def new_run(self, text="first"):
        b = BRIDGE
        t = b.new_thread()
        t["messages"].append({"id": "m_u1", "role": "user", "text": text, "created_at": b.now()})
        r = b.Run(t, "think", text, "m_u1", [], "")
        b.RUNS[r.id] = r
        t["running_run"] = r.id
        return t, r

    def test_run_file_is_appended_and_reads_back_the_same(self):
        b = BRIDGE
        t, r = self.new_run()

        async def go():
            for i in range(120):
                await r.emit("answer.delta", text=str(i))
        run(go())
        p = b.DATA / "runs" / f"{r.id}.jsonl"
        self.assertEqual(len(p.read_text(encoding="utf-8").splitlines()), 101)      # header + the first 100 events
        r.persist()
        r.persist()                                                                  # nothing new: nothing written
        self.assertEqual(len(p.read_text(encoding="utf-8").splitlines()), 121)
        with open(p, "a", encoding="utf-8") as f:
            f.write('{"event": "answer.delta", "seq": 121, "te')                     # cut off by a crash
        back = b.read_run_file(p)
        self.assertEqual(back["events"], r.events)
        self.assertEqual((back["thread"], back["mode"]), (t["id"], "think"))
        old = b.DATA / "runs" / "r_legacy.json"
        old.write_text(json.dumps({"thread": "t_x", "mode": "think", "web": False, "events": [{"event": "x", "seq": 1}]}),
                       encoding="utf-8")
        self.assertEqual(b.read_run_file(old)["events"], [{"event": "x", "seq": 1}])
        old.unlink()
        p.unlink()

    def test_steer_sends_queue_only_and_reports_not_busy(self):
        b = BRIDGE
        _, r = self.new_run()
        calls = []
        not_busy = lambda url, body: FakeResp(409, {"error": {"type": "not_busy"}})          # noqa: E731
        with mock.patch.object(b.httpx, "AsyncClient", fake_httpx(calls, post=not_busy)):
            self.assertFalse(run(r.steer("more", [])))
        self.assertTrue(calls[0][2]["queue_only"])
        queued = lambda url, body: FakeResp(200, {"arcnave": {"queued": True}})              # noqa: E731
        with mock.patch.object(b.httpx, "AsyncClient", fake_httpx([], post=queued)):
            self.assertTrue(run(r.steer("more", [])))
        other = lambda url, body: FakeResp(409, {"error": {"type": "session_state_unreadable"}})   # noqa: E731
        with mock.patch.object(b.httpx, "AsyncClient", fake_httpx([], post=other)):
            with self.assertRaises(RuntimeError):
                run(r.steer("more", []))

    def test_a_message_the_harness_could_not_queue_runs_after_the_current_run(self):
        from starlette.testclient import TestClient
        b = BRIDGE
        t, r = self.new_run()
        c = TestClient(b.app)
        csrf = c.post("/api/auth/login", json={"login": b.LOGIN, "password": b.PASSWORD}).json()["csrf"]

        async def no_run(self, text, atts):
            return False

        async def play(self):
            await self.say("answer to " + self.text)
            await self.finish()
        with mock.patch.object(b.Run, "steer", no_run):
            res = c.post(f"/api/threads/{t['id']}/runs", json={"text": "second"}, headers={"X-CSRF-Token": csrf})
        self.assertEqual(res.status_code, 200, res.text)
        self.assertEqual((res.json()["queued"], res.json()["after_run"]), (True, True))
        self.assertEqual([i["text"] for i in r.after], ["second"])

        async def go():
            await r.run()
            nxt = b.RUNS[t["running_run"]]                         # the follow-up run started when the first ended
            await nxt.task
            return nxt
        with mock.patch.object(b.Run, "play", play):
            nxt = run(go())
        self.assertEqual(nxt.user_msg_id, res.json()["user_msg_id"])
        self.assertIsNone(t["running_run"])
        self.assertEqual([m["text"] for m in t["messages"]], ["first", "second", "answer to first", "answer to second"])
        self.assertNotIn("queued", t["messages"][1])
        self.assertEqual(len(t["runs"]), 2)

    def test_memory_edits_change_one_line_only(self):
        b = BRIDGE
        f = b.mem_file()
        f.parent.mkdir(parents=True, exist_ok=True)
        text = "# Memory\n\n## Projects\nThe user writes a physics book.\n- uses LaTeX\n  - with TikZ figures\n- likes tea (user claim)\n"
        f.write_text(text, encoding="utf-8")
        b.mem_add("lives in Madurai")
        self.assertEqual(f.read_text(encoding="utf-8"), text + "- lives in Madurai (user claim)\n")
        tea = next(i for i in b.mem_items() if i["text"] == "likes tea")
        self.assertTrue(b.mem_change(tea["_line"], "- likes coffee (user claim)"))
        latex = next(i for i in b.mem_items() if i["text"] == "uses LaTeX")
        self.assertTrue(b.mem_change(latex["_line"], None))
        self.assertEqual(f.read_text(encoding="utf-8"),
                         "# Memory\n\n## Projects\nThe user writes a physics book.\n  - with TikZ figures\n"
                         "- likes coffee (user claim)\n- lives in Madurai (user claim)\n")
        self.assertFalse(b.mem_change("- not in the file", "- x"))

    def test_no_consolidation_job_while_memory_is_off(self):
        b = BRIDGE
        jobs = {"jobs": [{"id": "j1", "kind": "consolidate_memory", "status": "pending", "every_s": 86400}]}
        calls = []
        b.mem_off_file().parent.mkdir(parents=True, exist_ok=True)
        b.mem_off_file().write_text("# Memory\n", encoding="utf-8")
        try:
            with mock.patch.object(b.httpx, "AsyncClient", fake_httpx(calls, get=lambda url: FakeResp(200, jobs))):
                run(b.schedule_memory_consolidation())
            posts = [u for m, u, _ in calls if m == "POST"]
            self.assertEqual(len(posts), 1)
            self.assertTrue(posts[0].endswith("/tasks/j1/cancel"))
        finally:
            b.mem_off_file().unlink()
        calls.clear()
        with mock.patch.object(b.httpx, "AsyncClient", fake_httpx(calls, get=lambda url: FakeResp(200, {"jobs": []}))):
            run(b.schedule_memory_consolidation())
        posts = [(u, j) for m, u, j in calls if m == "POST"]
        self.assertEqual(len(posts), 1)
        self.assertTrue(posts[0][0].endswith("/tasks"))
        self.assertEqual((posts[0][1]["kind"], posts[0][1]["every_s"]), ("consolidate_memory", 86400))


if __name__ == "__main__":
    unittest.main()
