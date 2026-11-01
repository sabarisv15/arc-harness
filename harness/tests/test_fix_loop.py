"""Fix agent LOOP (docs/anthropic-rules/13-index-and-gaps.md B1, B2, B6 and the cache counts).

  B1  tool-result clearing also runs with budget.auto_compact (ENG1-02-32, GH2-12-09/11/12, TOOLS-06-06)
  B2  harness notes are stored in the history, not sent once and dropped (CC1-05-24, GH1-20-152, GH1-20-364)
  B6  images are pruned in batches at a high / low mark (TOOLS-22-40, GH2-04-19/20, GH1-20-365)
  --  the server's own cached_tokens count replaces the estimate when vLLM sends it (GH1-20-168/169/320)
No GPU and no shell tool needed: the model is a scripted stand-in.
"""
from __future__ import annotations

import contextlib
import http.server
import json
import tempfile
import threading
import unittest
from pathlib import Path

from tests import test_harness as th          # sets the test environment
from harness import llm as llm_mod
from harness.config import settings
from harness.context import Context, CLEARED_FMT, IMAGE_STUB_FMT, _msg_tokens
from harness.events import bus
from harness.hooks import Hooks, HookState
from harness.llm import LLMResult, ToolCall, VLLMClient, cached_from_usage
from harness.orchestrator import Orchestrator, _Transient, _note, TRANSIENT_NOTES
from harness.tools.base import Tool, ToolRegistry
from harness.trajectory import Trajectory, summarize_session

run = th.run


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


class FakeLLM:
    """Summariser stand-in for Context tests."""

    def __init__(self, window=1_000_000):
        self.window, self.calls = window, []

    async def chat(self, messages, **kw):
        self.calls.append(messages)
        return LLMResult(content="summary text")

    def context_window(self):
        return self.window


def words(n_tokens: int) -> str:
    return "word " * int(n_tokens / 0.81)        # "word " ~0.81 estimated tokens


def convo(c: Context, n: int, size: int, text=None):
    c.add_user("task: read the statement")
    for i in range(n):
        c.add_assistant("", [{"id": f"c{i}", "type": "function", "function": {"name": "bash", "arguments": json.dumps({"cmd": f"c{i}"})}}])
        c.add_tool_result(f"c{i}", "bash", f"row {i} " + (text or words(size)))


def cleared(c: Context):
    return [m for m in c.messages if m.get("role") == "tool" and str(m["content"]).startswith("[tool result cleared")]


# ------------------------------------------------------------------------------------------------------------ B1
class TestAutoClearing(unittest.TestCase):
    def setUp(self):
        self.b, self.f = settings().budget, settings().fixes

    def auto(self, trigger=2000, **kw):
        return patched(self.b, auto_compact=True, auto_compact_window=1_000_000, auto_compact_reserve_tokens=33_000,
                       clear_tool_results_after_tokens=trigger, **kw)

    def test_default_trigger_is_100k_and_keep_is_3(self):
        self.assertEqual(self.b.clear_tool_results_after_tokens, 100_000)          # GH2-12-11 default trigger
        self.assertEqual(self.f.clear_keep, 3)                                       # GH2-12-11 default keep
        self.assertGreater(self.f.clear_at_least_tokens, 0)                          # GH2-12-12 non-zero clear_at_least

    def test_auto_mode_clears_old_results_and_keeps_calls_and_last_three(self):
        c = Context("sys")
        convo(c, 8, 1000)
        with self.auto(), patched(self.f, clear_tool_results=True, clear_at_least_tokens=3000):
            info = run(c.enforce(FakeLLM()))
        tools = [m for m in c.messages if m["role"] == "tool"]
        self.assertTrue(all(m["content"].startswith("[tool result cleared") for m in tools[:-3]))
        self.assertTrue(all(not m["content"].startswith("[tool result cleared") for m in tools[-3:]))
        self.assertEqual(len([m for m in c.messages if m.get("tool_calls")]), 8)     # the call records stay
        self.assertGreater(info["cleared"], 0)
        self.assertFalse(info["summarized"])                                           # compaction stays at window - reserve
        self.assertEqual(info["tokens_after"], c.total_tokens())

    def test_placeholder_says_how_to_get_the_content_back(self):
        c = Context("sys")
        convo(c, 7, 1000)
        spilled = ("head\n...\n[output capped: 900 lines, ~9000 tokens; Full output saved to /spill/s1/002-bash.txt; page "
                   "through it with read(path='/spill/s1/002-bash.txt')]\n...\ntail")
        c.messages[2]["content"] = spilled + " " + words(1500)
        with self.auto(), patched(self.f, clear_tool_results=True, clear_at_least_tokens=3000):
            run(c.enforce(FakeLLM()))
        first, second = cleared(c)[0]["content"], cleared(c)[1]["content"]
        self.assertIn("/spill/s1/002-bash.txt", first)                                 # spilled: the saved path
        self.assertIn("read it from there", first)
        self.assertIn("run it again", second)                                          # else: re-run the call above
        self.assertTrue(second.startswith(CLEARED_FMT.split("{")[0]))

    def test_below_the_trigger_or_flag_off_nothing_is_cleared(self):
        c = Context("sys")
        convo(c, 8, 1000)
        with self.auto(trigger=100_000), patched(self.f, clear_tool_results=True):
            info = run(c.enforce(FakeLLM()))
        self.assertNotIn("cleared", info)
        self.assertFalse(cleared(c))
        with self.auto(), patched(self.f, clear_tool_results=False):
            info = run(c.enforce(FakeLLM()))
        self.assertNotIn("cleared", info)
        self.assertFalse(cleared(c))
        with self.auto(trigger=0), patched(self.f, clear_tool_results=True):          # 0 = never
            run(c.enforce(FakeLLM()))
        self.assertFalse(cleared(c))

    def test_clear_at_least_batches_the_prefix_rewrites(self):
        c = Context("sys")
        convo(c, 8, 1000)
        with self.auto(), patched(self.f, clear_tool_results=True, clear_at_least_tokens=3000):
            run(c.enforce(FakeLLM()))
            n = len(cleared(c))
            snapshot = json.dumps(c.messages)
            # one more tool use ages one result out of the keep window: ~1,000 tokens < clear_at_least, so nothing changes
            c.add_assistant("", [{"id": "cx", "type": "function", "function": {"name": "bash", "arguments": "{}"}}])
            c.add_tool_result("cx", "bash", words(1000))
            info = run(c.enforce(FakeLLM()))
            self.assertNotIn("cleared", info)
            self.assertEqual(len(cleared(c)), n)
            self.assertEqual(json.dumps(c.messages[:len(json.loads(snapshot))]), snapshot)       # the earlier prefix is untouched
            # two more: now >= 3,000 tokens would go, so one pass clears them together
            for k in range(2):
                c.add_assistant("", [{"id": f"cy{k}", "type": "function", "function": {"name": "bash", "arguments": "{}"}}])
                c.add_tool_result(f"cy{k}", "bash", words(1000))
            info = run(c.enforce(FakeLLM()))
            self.assertGreater(info["cleared"], 0)
            self.assertEqual(len(cleared(c)), n + 3)

    def test_compaction_still_runs_at_window_minus_reserve_after_clearing(self):
        c = Context("sys")
        convo(c, 12, 1000)                                                              # ~12K tokens
        llm = FakeLLM(window=12000)
        with patched(self.b, auto_compact=True, auto_compact_window=0, auto_compact_reserve_tokens=3000,
                     clear_tool_results_after_tokens=5000, keep_last_turns_unmasked=4), patched(self.f, clear_tool_results=True,
                                                                                        clear_at_least_tokens=3000):
            info = run(c.enforce(llm))
        self.assertGreater(info["cleared"], 0)
        self.assertEqual(info["trigger"], 9000)
        self.assertGreater(info["tokens_before_clear"], info["tokens_before"])          # the guard measures what is left
        # what is left (~4K kept tail + cleared stubs) is under 9,000, so no summary is needed
        self.assertFalse(info["summarized"])


# ------------------------------------------------------------------------------------------------------------ B2
class TestNotesStayInHistory(unittest.TestCase):
    def test_add_note_stores_and_skips_an_immediate_duplicate(self):
        c = Context("sys")
        c.add_user("task")
        c.add_note("[Harness note] one")
        c.add_note("[Harness note] one")
        c.add_note("[Harness note] two")
        self.assertEqual([m["content"] for m in c.messages if m["role"] == "system"], ["[Harness note] one", "[Harness note] two"])
        sent = c.build()
        self.assertEqual(sum(1 for m in sent if m.get("content") == "[Harness note] one"), 1)

    def test_which_notes_are_transient(self):
        for name in ("budget_note", "budget_warn", "budget_stop", "time_note", "time_90", "token_soft", "verify_cap", "loop_stop"):
            self.assertIsInstance(_note(name, "x"), _Transient)
        for name in ("loop_warn", "error_hint", "length_recovery", "completion_gate", "denials", "pushback", "hook_stop",
                     "compacted", "progress"):
            self.assertNotIsInstance(_note(name, "x"), _Transient)
        self.assertEqual(set(TRANSIENT_NOTES), {"budget_note", "budget_warn", "budget_stop", "time_note", "time_90",
                                                "token_soft", "verify_cap", "loop_stop"})


class TestNotesDoNotCostTailSlots(unittest.TestCase):
    """test_context_overflow_recovers on the VM: a stored note at the end of the history took a slot of minimal()'s
    2-message tail, so the last assistant/tool pair was dropped, the model saw no tool result and looped."""

    def pair_then_note(self):
        c = Context("sys")
        convo(c, 3, 50)
        c.add_note("[Harness note] Potential loop detected")
        return c

    def roles(self, c):
        return [m["role"] for m in c.messages]

    def test_minimal_keeps_the_last_pair_and_the_note_in_time_order(self):
        c = self.pair_then_note()
        c.minimal()
        self.assertEqual(self.roles(c), ["user", "assistant", "tool", "system"])
        self.assertEqual(c.messages[1]["tool_calls"][0]["id"], "c2")                     # the newest call record
        self.assertEqual(c.messages[2]["tool_call_id"], "c2")
        self.assertEqual(c.messages[3]["content"], "[Harness note] Potential loop detected")   # after the result, not at index 1

    def test_old_path_summary_keeps_the_same_tail(self):
        c = Context("sys")
        convo(c, 6, 50)
        c.add_note("[Harness note] n1")
        with patched(settings().budget, auto_compact=False):
            run(c.summarize(FakeLLM(), keep_last=4))
        self.assertEqual(self.roles(c), ["user", "system", "assistant", "tool", "assistant", "tool", "system"])
        self.assertTrue(c.messages[1]["content"].startswith("[Conversation summary"))
        self.assertEqual(c.messages[-1]["content"], "[Harness note] n1")
        self.assertEqual([m["tool_call_id"] for m in c.messages if m["role"] == "tool"], ["c4", "c5"])

    def test_auto_compaction_keeps_the_same_tail(self):
        c = Context("sys")
        convo(c, 8, 50)
        c.add_note("[Harness note] n1")
        run(c.summarize_all_users(FakeLLM(), keep_last=4))
        self.assertEqual([m["tool_call_id"] for m in c.messages if m["role"] == "tool"], ["c6", "c7"])
        self.assertEqual(c.messages[-1]["content"], "[Harness note] n1")
        self.assertEqual(c.messages[-2]["role"], "tool")

    def test_overflow_recovery_in_the_loop_keeps_the_tool_call_records(self):
        o, llm = make([tool_step(1), tool_step(2), "overflow", "overflow", "overflow", final_step("answer")])
        o.ctx.add_note("[Harness note] earlier note")

        orig = llm.stream

        async def stream(messages, should_stop=None, **kw):
            step = llm.steps[0]
            if step == "overflow":
                llm.steps.pop(0)
                yield {"type": "error", "error": "HTTP 400 from /chat/completions: This model's maximum context length is 131072"}
                return
            async for ev in orig(messages, should_stop, **kw):
                yield ev
        llm.stream = stream
        r = run(o.run("task"))
        self.assertEqual(r.final, "answer")
        self.assertEqual(r.stopped_by, "final")
        last = llm.requests[-1]                                                          # the request after "minimal"
        roles = [m["role"] for m in last]
        self.assertIn("tool", roles)                                                      # the newest call + result are still there
        i = roles.index("tool")
        self.assertEqual(roles[i - 1], "assistant")


class ScriptLLM(VLLMClient):
    """Scripted model: each step is a callable(messages) -> LLMResult. Records what each request carried (after
    normalize_messages, i.e. what vLLM would see)."""

    def __init__(self, steps, window=1_000_000):
        super().__init__(model="stub")
        self.steps, self.window, self.requests, self.chats = list(steps), window, [], []

    def context_window(self):
        return self.window

    async def stream(self, messages, should_stop=None, **kw):
        self.requests.append(llm_mod.normalize_messages(messages))
        yield {"type": "done", "result": self.steps.pop(0)(messages)}

    async def chat(self, messages, **kw):
        self.chats.append(messages)
        return LLMResult(content="summary of the earlier work", finish_reason="stop", prompt_tokens=10, completion_tokens=5)


def call(name="dump", **args):
    return [ToolCall(f"call_{abs(hash(json.dumps(args, sort_keys=True))) % 10 ** 6}", name, args)]


def _prompt(msgs, kw):
    """The server's prompt_tokens: given, else the harness's own estimate of what was sent."""
    return kw["prompt"] if kw.get("prompt") is not None else sum(_msg_tokens(m) for m in msgs)


def tool_step(n, **kw):
    return lambda msgs: LLMResult(tool_calls=call(n=n), finish_reason="tool_calls", prompt_tokens=_prompt(msgs, kw),
                                  completion_tokens=kw.get("completion", 20), cached_tokens=kw.get("cached"))


def final_step(text="done", **kw):
    return lambda msgs: LLMResult(content=text, finish_reason="stop", prompt_tokens=_prompt(msgs, kw),
                                  completion_tokens=kw.get("completion", 20), cached_tokens=kw.get("cached"))


def dump_registry(size=1500):
    reg = ToolRegistry()

    async def dump(ctx, n: int = 0):
        return f"output {n}: " + words(size)
    reg.register(Tool("dump", "return a block of text", {"type": "object", "properties": {"n": {"type": "integer"}}}, dump,
                      read_only=True))
    return reg


def make(steps, size=1500, window=1_000_000):
    llm = ScriptLLM(steps, window)
    o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=dump_registry(size))
    return o, llm


def sys_notes(msgs):
    return [m["content"] for m in msgs if m.get("role") == "system"]


class TestOrchestratorNotes(unittest.TestCase):
    def test_a_pushback_note_stays_in_the_history_and_in_every_later_request(self):
        o, llm = make([final_step("first answer"), tool_step(1), tool_step(2), final_step("second answer")])
        run(o.run("what is 3*4?"))
        run(o.follow_up("that's wrong, the answer is 13"))
        stored = [m["content"] for m in o.ctx.messages if m["role"] == "system"]
        self.assertTrue(any("disputes your previous answer" in s for s in stored))
        # the 2nd request of the follow-up (after the first tool result) still carries it, and its prefix is unchanged
        later = llm.requests[-1]
        self.assertTrue(any("disputes your previous answer" in str(m.get("content")) for m in later))
        first, second = llm.requests[-3], llm.requests[-2]
        self.assertEqual(json.dumps(second[:len(first)]), json.dumps(first))          # append-only: stable prefix

    def test_the_post_compaction_note_persists_for_the_rest_of_the_conversation(self):
        o, llm = make([tool_step(i) for i in range(1, 5)] + [final_step("ok")], size=1500, window=4000)
        o.tctx.extra["todos"] = [{"content": "check page 2", "status": "in_progress", "activeForm": "Checking page 2"}]
        b = settings().budget
        with patched(b, auto_compact=True, auto_compact_window=4000, auto_compact_reserve_tokens=1000,
                     keep_last_turns_unmasked=2, clear_tool_results_after_tokens=0):
            run(o.run("audit the file"))
        self.assertTrue(llm.chats, "an auto-compaction summary was made")
        # find the first request that carries the note, then check every later one does too
        has = [any("Earlier messages were summarized" in str(m.get("content")) for m in req) for req in llm.requests]
        self.assertTrue(any(has))
        first = has.index(True)
        self.assertTrue(all(has[first:]), has)
        stored = [m["content"] for m in o.ctx.messages if m["role"] == "system" and "Earlier messages were summarized" in m["content"]]
        self.assertEqual(len(stored), 1)
        self.assertIn("check page 2", stored[0])                                       # the task list came back with it

    def test_budget_notes_are_not_stored(self):
        o, llm = make([tool_step(1, prompt=600), tool_step(2, prompt=600), final_step("ok", prompt=600)])
        with patched(settings().budget, max_total_tokens=1000):
            run(o.run("do the work"))
        seen = [any("Budget used" in str(m.get("content")) for m in req) for req in llm.requests]
        self.assertTrue(any(seen), "the budget note reached the model")
        self.assertFalse([m for m in o.ctx.messages if "Budget used" in str(m.get("content"))])


# ------------------------------------------------------------------------------------------------------------ B6
PNG = b"\x89PNG\r\n\x1a\n" + b"\x00" * 16


def add_image(c: Context, k: int):
    c.add_images("snap", [{"mime": "image/png", "data": PNG, "label": f"Page {k}", "tokens": 100}])


def live_labels(c: Context):
    return [p["_label"] for m in c.messages if isinstance(m.get("content"), list) for p in m["content"]
            if p.get("type") == "image_url"]


class TestImageBatchPruning(unittest.TestCase):
    def test_stubbed_set_changes_once_per_batch(self):
        c = Context("sys")
        c.add_user("task")
        changes, live_counts = [], []
        for k in range(1, 31):
            add_image(c, k)
            before = json.dumps(c.messages[:-1])
            saved = c.mask_old_images(10, 6)
            live_counts.append(len(live_labels(c)))
            if saved:
                changes.append(k)
            else:
                self.assertEqual(json.dumps(c.messages[:-1]), before)                  # nothing earlier was touched
        # high mark 10, low mark 6: the first batch at image 11 (down to 6), then every 5 images
        self.assertEqual(changes, [11, 16, 21, 26])
        self.assertEqual(live_counts[:12], [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 6, 7])
        self.assertTrue(all(6 <= n <= 10 for n in live_counts[10:]))
        # the newest images are always live; the stubs name their image
        self.assertEqual(live_labels(c)[-1], "Page 30")
        stubs = [p["text"] for m in c.messages if isinstance(m.get("content"), list) for p in m["content"]
                 if p.get("type") == "text" and p["text"].startswith("[image removed")]
        self.assertEqual(stubs[0], IMAGE_STUB_FMT.format(label="Page 1"))

    def test_the_old_one_by_one_rule_would_have_changed_the_prefix_on_every_image(self):
        c = Context("sys")
        c.add_user("task")
        changes = 0
        for k in range(1, 31):
            add_image(c, k)
            if c.mask_old_images(10):                                                  # no low mark: the previous behaviour
                changes += 1
        self.assertEqual(changes, 20)

    def test_low_mark_is_clamped_to_the_high_mark(self):
        c = Context("sys")
        c.add_user("task")
        for k in range(1, 8):
            add_image(c, k)
        c.mask_old_images(5, 50)
        self.assertEqual(len(live_labels(c)), 5)
        c.mask_old_images(0)                                                           # 0 = keep none (old meaning)
        self.assertEqual(live_labels(c), [])

    def test_defaults(self):
        ing = settings().ingest
        self.assertEqual((ing.agent_images_keep_last, ing.agent_images_keep_low), (40, 30))

    def test_orchestrator_uses_the_low_mark(self):
        o, _ = make([final_step()])
        with patched(settings().ingest, agent_images_keep_last=4, agent_images_keep_low=2):
            for k in range(1, 6):
                o._add_images("snap", [{"mime": "image/png", "data": PNG, "label": f"Page {k}", "tokens": 100}])
        self.assertEqual(live_labels(o.ctx), ["Page 4", "Page 5"])                      # 5th image passed 4 -> down to 2


# ------------------------------------------------------------------------------------------------------------ cache counts
class TestServerCacheCounts(unittest.TestCase):
    def test_cached_tokens_read_from_the_usage(self):
        c = VLLMClient(base_url="http://127.0.0.1:1/v1/a", model="m")
        p = {"choices": [{"message": {"content": "hi"}, "finish_reason": "stop"}],
             "usage": {"prompt_tokens": 900, "completion_tokens": 5, "prompt_tokens_details": {"cached_tokens": 640}}}
        self.assertEqual(c._result_from_payload(p, 0).cached_tokens, 640)

    def test_absent_means_unknown_until_the_server_has_shown_the_field(self):
        usage = {"prompt_tokens": 100}
        self.assertIsNone(cached_from_usage(usage, "http://x1/v1"))                    # flag off: fall back to the estimate
        self.assertEqual(cached_from_usage({"prompt_tokens_details": {"cached_tokens": 48}}, "http://x1/v1"), 48)
        self.assertEqual(cached_from_usage(usage, "http://x1/v1"), 0)                  # vLLM leaves it out when nothing hit
        self.assertEqual(cached_from_usage({"prompt_tokens_details": None}, "http://x1/v1"), 0)
        self.assertIsNone(cached_from_usage(usage, "http://x2/v1"))                    # another server is still unknown

    def test_streamed_usage_and_a_second_identical_request_reads_from_the_cache(self):
        seen = set()

        class H(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.0"

            def log_message(self, *a):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                key = json.dumps(body["messages"])
                usage = {"prompt_tokens": 512, "completion_tokens": 3}
                if key in seen:                                                         # a vLLM stand-in with a prefix cache
                    usage["prompt_tokens_details"] = {"cached_tokens": 496}
                seen.add(key)
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream")
                self.end_headers()
                for ev in ({"choices": [{"index": 0, "delta": {"content": "ok"}}]},
                           {"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]},
                           {"choices": [], "usage": usage}):
                    self.wfile.write(f"data: {json.dumps(ev)}\n\n".encode())
                self.wfile.write(b"data: [DONE]\n\n")

        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            c = VLLMClient(base_url=f"http://127.0.0.1:{srv.server_port}/v1", model="m")
            msgs = [{"role": "system", "content": "sys"}, {"role": "user", "content": "same prefix"}]

            def one():
                res = None
                for ev in c.stream_sync(msgs):
                    if ev["type"] == "done":
                        res = ev["result"]
                return res
            first, second = one(), one()
        finally:
            srv.shutdown()
        self.assertIsNone(first.cached_tokens)                                          # not reported yet: no field, no history
        self.assertEqual(second.prompt_tokens, 512)
        self.assertGreater(second.cached_tokens, 0)                                     # GH1-20-169: the 2nd request hits the cache
        self.assertEqual(second.cached_tokens, 496)

    def test_add_usage_charges_the_cached_share_at_the_cache_weight(self):
        h = Hooks(HookState("light"))
        w = settings().budget.cached_prompt_weight
        n = h.add_usage(1000, 50, 800)
        self.assertEqual(n, int(50 + 200 + 800 * w))


class TestUsageSplit(unittest.TestCase):
    def events(self, sid):
        got = []
        orig = bus.emit

        def spy(session, type_, **kw):
            if session == sid:
                got.append((type_, kw))
            return orig(session, type_, **kw)
        return got, spy

    def test_server_count_is_used_and_split_into_input_cached_output(self):
        o, llm = make([tool_step(1, prompt=1000, completion=40, cached=0), final_step("ok", prompt=1200, completion=30, cached=1000)])
        got, spy = self.events(o.session_id)
        bus.emit = spy
        try:
            r = run(o.run("task"))
        finally:
            del bus.emit                                                                # back to the class method
        recs = [x for x in Trajectory.read(str(o.traj.path)) if x["kind"] == "llm"]
        self.assertEqual([x["cached_tokens"] for x in recs], [0, 1000])
        self.assertIn("cached_est", recs[0])
        w = settings().budget.cached_prompt_weight
        self.assertEqual(recs[1]["budget_add"], int(30 + 200 + 1000 * w))                # real count in add_usage
        self.assertEqual((r.prompt_tokens, r.cached_tokens, r.completion_tokens), (2200, 1000, 70))
        llm_ev = [kw for t, kw in got if t == "llm"]
        self.assertEqual([(e["input_tokens"], e["cached_tokens"], e["cached_source"]) for e in llm_ev],
                         [(1000, 0, "server"), (200, 1000, "server")])
        receipt = [kw for t, kw in got if t == "receipt"][0]
        self.assertEqual(receipt["usage"], {"input_tokens": 1200, "cached_tokens": 1000, "output_tokens": 70, "reasoning_tokens": 0})
        stats = summarize_session(str(o.traj.path))
        self.assertEqual(stats["cached_tokens"], 1000)

    def test_estimate_is_the_fallback_when_the_server_sends_nothing(self):
        o, llm = make([tool_step(1, prompt=1000), final_step("ok", prompt=1200)])
        r = run(o.run("task"))
        recs = [x for x in Trajectory.read(str(o.traj.path)) if x["kind"] == "llm"]
        self.assertIsNone(recs[1]["cached_tokens"])
        self.assertEqual(recs[1]["cached_est"], min(1000, 1200))                         # the anchor of the first request
        self.assertEqual(r.cached_tokens, recs[0]["cached_est"] + recs[1]["cached_est"])
        self.assertEqual(summarize_session(str(o.traj.path))["cached_tokens"], r.cached_tokens)


if __name__ == "__main__":
    unittest.main()
