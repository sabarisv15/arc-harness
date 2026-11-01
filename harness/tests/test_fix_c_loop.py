"""Fix agent C-LOOP (docs/anthropic-rules/13-index-and-gaps.md C1-C5, C7, C8).

  C1  an empty or thinking-only reply is re-prompted, at most 3 times, then the run ends honestly   (LOG-01-430, GH2-04-40, LOG-01c-163)
  C2  stop / crash mid tool calls: interrupted results, final + receipt, repair on load             (LOG-01-140/501/242, SDK-32-44/143, SDK-13-12)
  C3  invalid JSON arguments, schema check and coercion, readable bad-argument errors, tracebacks  (TOOLS-12-09..11, TOOLS-04-18, GH1-20-94/97, LOG-01-443/206, TOOLS-14-17)
  C4  a message for a running session is queued and reaches the running loop                        (CC1-21-52, SDK-10-15, SDK-11-05, APP-31-24)
  C5  today's date is a per-message note, not in the system prompt                                  (LOG-01-238, APP-01-64..66)
  C7  an effort sent with a later message applies from that message on                              (APP-08-03, SDK-05-22)
  C8  rewind result, read tracking saved, unreadable state refused, save errors reported            (CC1-12-11, CC1-07-12, CC1-21-38, CC1-21-55)
No GPU: the model is a scripted stand-in. The API tests need starlette (the lead runs them on the VM).
Run: python -m pytest -q tests/test_fix_c_loop.py"""
from __future__ import annotations

import asyncio
import datetime
import importlib.util
import json
import tempfile
import time
import unittest
from pathlib import Path

from tests import test_harness as th          # sets the test environment
from tests.test_fix_loop import ScriptLLM, call, dump_registry, final_step, make, patched, tool_step

from harness.config import settings
from harness.context import INTERRUPTED_RESULT, repair_open_tool_calls
from harness.events import bus
from harness.llm import LLMResult, ToolCall, _parse_tool_args
from harness.orchestrator import Orchestrator, SessionStateError
from harness.tools.base import TRACE_KEY, Tool, ToolContext, ToolRegistry

run = th.run
HAS_STARLETTE = importlib.util.find_spec("starlette") is not None
NUDGE = "Please continue, do not produce an empty response."


def empty_step(reasoning="thinking about it"):
    return lambda msgs: LLMResult(content="", reasoning=reasoning, finish_reason="stop", prompt_tokens=10, completion_tokens=5)


def event_types(sid):
    return [e["type"] for e in bus.history(sid)]


def tctx(extra=None):
    return ToolContext(None, "/tmp", "s-test", extra=extra if extra is not None else {})


# ------------------------------------------------------------------------------------------------------------ C1
class TestEmptyReply(unittest.TestCase):
    def test_an_empty_reply_is_nudged_not_stored_and_the_next_answer_ends_the_run(self):
        o, llm = make([empty_step(), final_step("the answer")])
        r = run(o.run("question"))
        self.assertEqual((r.final, r.stopped_by), ("the answer", "final"))
        self.assertTrue(any(NUDGE in str(m.get("content")) for m in llm.requests[1]))
        # the empty reply is not in the history (GH2-04-40: do not append it)
        self.assertFalse([m for m in o.ctx.messages if m["role"] == "assistant" and not m["content"] and not m.get("tool_calls")])
        self.assertIn("empty_reply", r.interventions)

    def test_a_thinking_only_reply_is_nudged_too(self):
        o, llm = make([empty_step("long reasoning, no text and no tool call"), final_step("done")])
        self.assertEqual(run(o.run("q")).final, "done")
        self.assertEqual(len(llm.requests), 2)

    def test_three_nudges_then_an_honest_ending_with_text(self):
        o, llm = make([empty_step() for _ in range(5)])
        r = run(o.run("question"))
        self.assertEqual(len(llm.requests), 4)                       # the first reply + 3 re-prompts
        self.assertEqual(r.stopped_by, "empty_reply")
        self.assertIn("No answer", r.final)
        self.assertTrue(r.final.strip())
        self.assertEqual(o.ctx.messages[-1], {"role": "assistant", "content": r.final})
        self.assertEqual([i for i in r.interventions].count("empty_reply"), 3)

    def test_the_count_is_per_run_of_empty_replies_in_a_row(self):
        o, llm = make([empty_step(), empty_step(), tool_step(1), empty_step(), empty_step(), final_step("ok")])
        r = run(o.run("task"))
        self.assertEqual((r.final, r.stopped_by), ("ok", "final"))


# ------------------------------------------------------------------------------------------------------------ C2
def slow_registry(started: asyncio.Event):
    reg = ToolRegistry()

    async def slow(ctx, n: int = 0):
        started.set()
        await asyncio.sleep(30)
        return "never"
    reg.register(Tool("slow", "wait", {"type": "object", "properties": {"n": {"type": "integer"}}}, slow))
    return reg


def two_slow_calls(msgs):
    return LLMResult(tool_calls=[ToolCall("c1", "slow", {"n": 1}), ToolCall("c2", "slow", {"n": 2})], finish_reason="tool_calls",
                     prompt_tokens=10, completion_tokens=5)


class TestInterrupted(unittest.TestCase):
    def test_repair_adds_a_result_to_every_call_without_one(self):
        msgs = [{"role": "user", "content": "t"},
                {"role": "assistant", "content": "", "tool_calls": [
                    {"id": "a", "type": "function", "function": {"name": "read", "arguments": "{}"}},
                    {"id": "b", "type": "function", "function": {"name": "bash", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "a", "name": "read", "content": "fine"},
                {"role": "user", "content": "next"}]
        self.assertEqual(repair_open_tool_calls(msgs), 1)
        self.assertEqual([m["role"] for m in msgs], ["user", "assistant", "tool", "tool", "user"])
        self.assertEqual((msgs[2]["tool_call_id"], msgs[2]["content"]), ("a", "fine"))               # untouched
        self.assertEqual((msgs[3]["tool_call_id"], msgs[3]["content"]), ("b", INTERRUPTED_RESULT))
        self.assertIn("unknown", INTERRUPTED_RESULT)
        self.assertNotIn("reject", INTERRUPTED_RESULT)
        self.assertEqual(repair_open_tool_calls(msgs), 0)

    def test_stop_in_the_middle_of_tool_calls(self):
        started = asyncio.Event()
        llm = ScriptLLM([two_slow_calls])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=slow_registry(started))

        async def go():
            with patched(settings().budget, max_tool_calls_per_step=3, parallel_read_only=False):
                t = asyncio.create_task(o.run("do it"))
                await asyncio.wait_for(started.wait(), 10)
                t.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await t
        run(go())
        tools = [m for m in o.ctx.messages if m["role"] == "tool"]
        self.assertEqual([m["tool_call_id"] for m in tools], ["c1", "c2"])
        self.assertTrue(all(m["content"] == INTERRUPTED_RESULT for m in tools))
        types = event_types(o.session_id)
        self.assertIn("final", types)
        self.assertIn("receipt", types)
        fin = [e for e in bus.history(o.session_id) if e["type"] == "final"][-1]
        self.assertEqual(fin["stopped_by"], "cancelled")
        rec = [json.loads(l) for l in open(o.traj.path, encoding="utf-8")]
        self.assertEqual([r["stopped_by"] for r in rec if r["kind"] == "final"], ["cancelled"])
        # the saved state loads into a new session without an unanswered call
        o2 = Orchestrator(workdir=o.workdir, llm=ScriptLLM([]), effort="light", session_id=o.session_id, tools=slow_registry(started))
        self.assertTrue(o2.load_state())
        self.assertEqual([m["tool_call_id"] for m in o2.ctx.messages if m["role"] == "tool"], ["c1", "c2"])

    def test_an_error_ends_with_final_and_receipt_and_answered_calls(self):
        started = asyncio.Event()

        def boom(msgs):
            raise RuntimeError("server gone")
        llm = ScriptLLM([lambda m: LLMResult(tool_calls=[ToolCall("c1", "slow", {})], finish_reason="tool_calls"), boom])
        reg = ToolRegistry()

        async def quick(ctx):
            return "ok"
        reg.register(Tool("slow", "x", {"type": "object", "properties": {}}, quick))
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=reg)
        with self.assertRaises(RuntimeError):
            run(o.run("go"))
        types = event_types(o.session_id)
        self.assertIn("final", types)
        self.assertIn("receipt", types)
        fin = [e for e in bus.history(o.session_id) if e["type"] == "final"][-1]
        self.assertEqual(fin["stopped_by"], "error")

    def test_load_state_repairs_a_chat_saved_with_an_unanswered_call(self):
        o, _ = make([])
        o.ctx.add_user("task")
        o.ctx.add_assistant("", [{"id": "x1", "type": "function", "function": {"name": "dump", "arguments": "{}"}}], "")
        o.save_state()
        o2 = Orchestrator(workdir=o.workdir, llm=ScriptLLM([]), effort="light", session_id=o.session_id, tools=dump_registry())
        self.assertTrue(o2.load_state())
        last = o2.ctx.messages[-1]
        self.assertEqual((last["role"], last["tool_call_id"], last["content"]), ("tool", "x1", INTERRUPTED_RESULT))


# ------------------------------------------------------------------------------------------------------------ C3
def make_reg(seen: list):
    reg = ToolRegistry()

    async def write(ctx, path: str, content: str, limit: int = 0, flag: bool = False):
        seen.append((path, content, limit, flag))
        return "written"
    reg.register(Tool("write", "w", {"type": "object", "properties": {
        "path": {"type": "string"}, "content": {"type": "string"}, "limit": {"type": "integer"}, "flag": {"type": "boolean"}},
        "required": ["path", "content"]}, write))

    async def todo(ctx, todos):
        seen.append(("todos", todos))
        return "ok"
    reg.register(Tool("todo", "t", {"type": "object", "properties": {"todos": {"type": "array", "items": {"type": "object"}},
                                                                       "pages": {"type": "array", "items": {"type": "integer"}}},
                                    "required": ["todos"]}, todo))

    async def broken(ctx, a: int = 0):
        return {}["missing"]
    reg.register(Tool("broken", "b", {"type": "object", "properties": {"a": {"type": "integer"}}}, broken))

    async def typeerr(ctx):
        return len(5)
    reg.register(Tool("typeerr", "t", {"type": "object", "properties": {}}, typeerr))
    return reg


class TestToolArguments(unittest.TestCase):
    def setUp(self):
        self.seen = []
        self.reg = make_reg(self.seen)

    def call(self, name, args, ctx=None):
        return run(self.reg.call(name, ctx or tctx(), args))

    def test_unparseable_arguments_become_raw(self):
        self.assertEqual(_parse_tool_args('{"path": "/work/a", '), {"_raw": '{"path": "/work/a", '})
        self.assertEqual(_parse_tool_args("[1, 2]"), {"_raw": "[1, 2]"})            # valid JSON that is not an object
        self.assertEqual(_parse_tool_args('{"a": 1}'), {"a": 1})

    def test_invalid_json_does_not_run_the_tool_and_names_it(self):
        raw = '{"path": "/work/a.txt", "content": "say "hi" now'
        out = self.call("write", _parse_tool_args(raw))
        self.assertEqual(self.seen, [])
        self.assertTrue(out.startswith("[error] INVALID_JSON"), out)
        payload = out[out.index('{"INVALID_JSON"'):]
        self.assertEqual(json.loads(payload)["INVALID_JSON"], raw)                    # quotes escaped by a JSON library

    def test_long_raw_text_is_cut_to_an_excerpt(self):
        out = self.call("write", {"_raw": "x" * 5000})
        self.assertLess(len(out), 900)

    def test_missing_required_parameter_is_named_with_the_required_list(self):
        out = self.call("write", {"path": "/work/a"})
        self.assertEqual(self.seen, [])
        self.assertIn("missing required parameter 'content'", out)
        self.assertIn("Required: path (string), content (string)", out)
        self.assertNotIn("TypeError", out)
        self.assertNotIn("positional", out)

    def test_wrong_type_is_named(self):
        out = self.call("write", {"path": "/work/a", "content": "x", "limit": "many"})
        self.assertEqual(self.seen, [])
        self.assertIn("parameter 'limit' must be integer", out)
        self.assertIn("Required: path", out)

    def test_strings_are_coerced_to_the_schema_type(self):
        self.call("write", {"path": "/work/a", "content": "x", "limit": " 7 ", "flag": "true"})
        self.assertEqual(self.seen, [("/work/a", "x", 7, True)])
        self.call("todo", {"todos": '[{"content": "a", "status": "pending"}]', "pages": ["1", "2"]})
        self.assertEqual(self.seen[-1], ("todos", [{"content": "a", "status": "pending"}]))
        self.call("write", {"path": 5, "content": "x"})                                 # a number for a string parameter
        self.assertEqual(self.seen[-1][0], "5")

    def test_known_aliases_are_accepted(self):
        self.call("write", {"file_path": "/work/a", "file_text": "body"})
        self.assertEqual(self.seen, [("/work/a", "body", 0, False)])
        self.call("write", {"path": "/work/b", "file_content": "text"})
        self.assertEqual(self.seen[-1][:2], ("/work/b", "text"))

    def test_stray_parameters_are_ignored(self):
        self.call("write", {"path": "/work/a", "content": "x", "colour": "red"})
        self.assertEqual(len(self.seen), 1)

    def test_a_failing_tool_gives_a_short_error_and_the_full_traceback_goes_aside(self):
        ctx = tctx()
        out = self.call("broken", {"a": "3"}, ctx)
        self.assertEqual(out, "[error] broken failed: KeyError: 'missing'")
        self.assertIn("Traceback", ctx.extra[TRACE_KEY])
        self.assertIn("KeyError", ctx.extra[TRACE_KEY])

    def test_a_type_error_inside_the_tool_is_not_reported_as_bad_arguments(self):
        out = self.call("typeerr", {})
        self.assertTrue(out.startswith("[error] typeerr failed: TypeError"), out)

    def test_the_traceback_reaches_the_trajectory(self):
        reg = make_reg([])
        llm = ScriptLLM([lambda m: LLMResult(tool_calls=[ToolCall("c1", "broken", {})], finish_reason="tool_calls"), final_step("done")])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=reg)
        run(o.run("go"))
        rec = [json.loads(l) for l in open(o.traj.path, encoding="utf-8")]
        errs = [r for r in rec if r["kind"] == "tool_error"]
        self.assertEqual(len(errs), 1)
        self.assertIn("Traceback", errs[0]["traceback"])
        res = [m for m in o.ctx.messages if m["role"] == "tool"][0]["content"]
        self.assertNotIn("Traceback", res)                                                # not sent to the model

    def test_real_file_tools_still_work(self):
        from harness.tools import default_registry
        ctx = ToolContext(None, "/tmp", "s", extra={})
        out = run(default_registry.call("read", ctx, {}))
        self.assertIn("missing required parameter 'path'", out)
        self.assertIn("Required: path (string)", out)


# ------------------------------------------------------------------------------------------------------------ C4
class TestQueuedMessages(unittest.TestCase):
    def test_a_message_queued_during_a_tool_call_reaches_the_next_request(self):
        reg = ToolRegistry()
        holder = {}

        async def work(ctx):
            holder["o"].queue_message("also check page 4")
            return "tool done"
        reg.register(Tool("work", "w", {"type": "object", "properties": {}}, work))
        llm = ScriptLLM([lambda m: LLMResult(tool_calls=[ToolCall("c1", "work", {})], finish_reason="tool_calls"), final_step("both done")])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=reg)
        holder["o"] = o
        r = run(o.run("check page 3"))
        self.assertEqual(r.final, "both done")
        second = llm.requests[1]
        roles = [m["role"] for m in second]
        i = next(k for k, m in enumerate(second) if m["role"] == "tool")
        self.assertEqual(roles[i + 1], "user")                                           # after the tool result
        self.assertIn("also check page 4", second[-1]["content"])
        self.assertEqual(len(llm.requests), 2)                                           # one loop, not two
        self.assertFalse(o.has_queued())

    def test_a_message_queued_while_the_model_answers_gets_its_own_answer(self):
        holder = {}

        def first(msgs):
            holder["o"].queue_message("and the second question")
            return LLMResult(content="answer one", finish_reason="stop", prompt_tokens=10, completion_tokens=5)
        llm = ScriptLLM([first, final_step("answer two")])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=dump_registry())
        holder["o"] = o
        r = run(o.run("first question"))
        self.assertEqual(r.final, "answer two")
        self.assertEqual([m["content"] for m in o.ctx.messages if m["role"] == "assistant"], ["answer one", "answer two"])

    def test_a_message_left_when_the_run_ends_runs_next(self):
        class Late(Orchestrator):
            n = 0

            async def run(self, task):
                r = await super().run(task)
                if Late.n == 0:
                    Late.n = 1
                    self.queue_message("late message")             # arrived after the loop's last step
                return r
        llm = ScriptLLM([final_step("one"), final_step("two")])
        o = Late(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=dump_registry())
        r = run(o.run_session("first"))
        self.assertEqual(r.final, "two")
        self.assertEqual([m["content"].split("\n")[0] for m in o.ctx.messages if m["role"] == "user"][:2], ["first", "late message"])

    def test_queued_messages_are_kept_when_the_run_is_stopped(self):
        started = asyncio.Event()
        llm = ScriptLLM([two_slow_calls])
        o = Orchestrator(workdir=tempfile.mkdtemp(), llm=llm, effort="light", stream_content=False, tools=slow_registry(started))

        async def go():
            with patched(settings().budget, max_tool_calls_per_step=3, parallel_read_only=False):
                t = asyncio.create_task(o.run("do it"))
                await asyncio.wait_for(started.wait(), 10)
                o.queue_message("never mind, do this instead")
                t.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await t
        run(go())
        self.assertEqual(o.ctx.messages[-1], {"role": "user", "content": "never mind, do this instead"})
        self.assertFalse(o.has_queued())


# ------------------------------------------------------------------------------------------------------------ C7
class TestEffortChange(unittest.TestCase):
    def test_set_effort_switches_profile_and_step_cap(self):
        o, _ = make([])
        names = [n for n in settings().efforts if n != o.effort_name]
        new = names[0]
        self.assertTrue(o.set_effort(new))
        self.assertEqual((o.effort_name, o.hstate.effort_name, o.tctx.extra["effort_name"]), (new, new, new))
        self.assertIs(o.effort, settings().efforts[new])
        self.assertFalse(o.set_effort(new))
        self.assertFalse(o.set_effort(""))
        self.assertFalse(o.set_effort("no-such-effort"))
        self.assertEqual(o.effort_name, new)

    def test_the_new_effort_is_used_by_the_next_request(self):
        o, llm = make([final_step("a"), final_step("b")])
        run(o.run("q1"))
        o.set_effort("high" if o.effort_name != "high" else "light")
        run(o.follow_up("q2"))
        rec = [json.loads(l) for l in open(o.traj.path, encoding="utf-8")]
        self.assertEqual([r["new"] for r in rec if r["kind"] == "effort_changed"], [o.effort_name])


# ------------------------------------------------------------------------------------------------------------ C8
class TestState(unittest.TestCase):
    def test_rewind_result_says_ok(self):
        o, _ = make([final_step("a"), final_step("b")])
        run(o.run("q1"))
        run(o.follow_up("q2"))
        out = o.rewind(1)
        self.assertIs(out["ok"], True)
        self.assertEqual(out["kept_count"], len(o.ctx.messages))

    def test_read_tracking_survives_a_resume(self):
        o, _ = make([])
        x = o.tctx.extra
        x["files_read"] = {"/h/a.txt", "/h/b.txt"}
        x["files_ranged"] = {"/h/b.txt"}
        x["files_partial"] = {"/h/c.txt"}
        x["read_stamps"] = {"/h/a.txt": [123, "abc"]}
        o.save_state()
        o2 = Orchestrator(workdir=o.workdir, llm=ScriptLLM([]), effort="light", session_id=o.session_id, tools=dump_registry())
        self.assertTrue(o2.load_state())
        y = o2.tctx.extra
        self.assertEqual((y["files_ranged"], y["files_partial"]), ({"/h/b.txt"}, {"/h/c.txt"}))
        self.assertEqual(y["read_stamps"], {"/h/a.txt": [123, "abc"]})
        self.assertEqual(y["files_read"], {"/h/a.txt", "/h/b.txt"})

    def test_an_old_state_file_without_the_new_keys_loads(self):
        o, _ = make([])
        o._state_path().write_text(json.dumps({"messages": [{"role": "user", "content": "hi"}], "had_answer": False}), encoding="utf-8")
        self.assertTrue(o.load_state())
        self.assertEqual(o.tctx.extra["read_stamps"], {})

    def test_an_unreadable_state_file_refuses_the_session_and_stays_as_it_is(self):
        o, _ = make([])
        p = o._state_path()
        p.write_text('{"messages": [{"role": "user", "cont', encoding="utf-8")
        before = p.read_bytes()
        with self.assertRaises(SessionStateError) as cm:
            o.load_state()
        self.assertIn(o.session_id, str(cm.exception))
        self.assertEqual(p.read_bytes(), before)
        self.assertFalse(list(p.parent.glob(p.name + "*corrupt*")))                       # not renamed
        self.assertEqual(o.ctx.messages, [])                                              # nothing half-loaded
        self.assertIn("state_load_error", event_types(o.session_id))
        for bad in ("[1, 2]", '{"messages": "text"}', '{"messages": [1]}'):
            p.write_text(bad, encoding="utf-8")
            with self.assertRaises(SessionStateError):
                o.load_state()

    def test_a_save_error_is_reported_and_clears_with_the_next_good_save(self):
        o, _ = make([])
        o.ctx.add_user("hi")
        good = o._state_path()
        good.mkdir()                                                                      # a folder where the file belongs
        o.save_state()                                                                    # must not raise
        types = event_types(o.session_id)
        self.assertIn("state_save_failed", types)
        rec = [json.loads(l) for l in open(o.traj.path, encoding="utf-8")]
        self.assertTrue([r for r in rec if r["kind"] == "state_save_error"])
        good.rmdir()
        o.save_state()
        self.assertTrue(good.is_file())
        self.assertIn("state_saved", event_types(o.session_id))
        self.assertFalse(list(good.parent.glob(good.name + ".tmp")))                      # written through a temp file, replaced


# ------------------------------------------------------------------------------------------------------------ C5 + API
class TestDateNote(unittest.TestCase):
    @unittest.skipUnless(HAS_STARLETTE, "needs starlette")
    def test_the_note_text(self):
        from harness import api
        self.assertEqual(api.date_note(datetime.date(2026, 10, 29)), "[Today's date: Thursday 29 October 2026.]")
        self.assertEqual(api.date_note(datetime.date(2026, 1, 5)), "[Today's date: Monday 5 January 2026.]")

    def test_the_system_prompt_has_no_date(self):
        from harness import prompts
        import re
        self.assertNotRegex(prompts.SYSTEM, r"20\d\d-\d\d-\d\d")
        self.assertNotIn("Today's date", prompts.SYSTEM)


@unittest.skipUnless(HAS_STARLETTE, "needs starlette")
class TestApi(unittest.TestCase):
    def client(self):
        from starlette.testclient import TestClient
        from harness import api
        return TestClient(api.app), api

    def post(self, c, sid, text="hi", **extra):
        body = {"model": "arcnave", "session_id": sid, "messages": [{"role": "user", "content": text}], **extra}
        return c.post("/v1/chat/completions", json=body)

    def test_each_message_carries_todays_date_and_the_system_prompt_does_not(self):
        th.mock_vllm.SCRIPTS["mock-plain"] = lambda body: {"content": "ok"}
        c, api = self.client()
        sid = f"date{time.time()}"
        self.assertEqual(self.post(c, sid, "q1").status_code, 200)
        self.assertEqual(self.post(c, sid, "q2").status_code, 200)
        o = api._sessions[sid]
        users = [m["content"] for m in o.ctx.messages if m["role"] == "user"]
        self.assertTrue(all(api.date_note() in u for u in users), users)
        self.assertNotIn(api.date_note(), o.ctx.system_messages()[0]["content"])

    def test_an_effort_sent_with_a_later_message_applies_and_a_missing_one_keeps_it(self):
        c, api = self.client()
        sid = f"eff{time.time()}"
        self.assertEqual(self.post(c, sid, effort="light").status_code, 200)
        self.assertEqual(api._sessions[sid].effort_name, "light")
        self.assertEqual(self.post(c, sid, effort="high").status_code, 200)
        self.assertEqual(api._sessions[sid].effort_name, "high")
        self.assertEqual(api._sessions[sid].hstate.effort_name, "high")
        self.assertEqual(self.post(c, sid).status_code, 200)
        self.assertEqual(api._sessions[sid].effort_name, "high")

    def test_a_message_for_a_running_session_is_queued_not_run(self):
        import concurrent.futures
        c, api = self.client()
        sid = f"busy{time.time()}"
        self.assertEqual(self.post(c, sid, "first").status_code, 200)
        o = api._sessions[sid]
        steps = o.hstate.steps
        api._run_tasks[sid] = concurrent.futures.Future()                                  # a run that has not finished
        try:
            r = self.post(c, sid, "steer this way")
            self.assertEqual(r.status_code, 200)
            self.assertTrue(r.json()["arcnave"]["queued"])
            self.assertTrue(o.has_queued())
            self.assertEqual(o.hstate.steps, steps)                                         # no second loop started
            r = self.post(c, sid, "second steer", stream=True)
            self.assertIn("[DONE]", r.text)
            self.assertIn("still answering", r.text)
            self.assertEqual(len(o._inbox), 2)
        finally:
            api._run_tasks.pop(sid, None)

    def test_a_stopped_stream_ends_with_a_stop_chunk_and_done(self):
        c, api = self.client()
        sid = f"stop{time.time()}"
        th.mock_vllm.SCRIPTS["mock-plain"] = lambda body: {"content": "ok"}

        async def boom(self, task):
            raise RuntimeError("model server down")
        orig = Orchestrator.run_session
        Orchestrator.run_session = boom
        try:
            r = self.post(c, sid, "go", stream=True)
        finally:
            Orchestrator.run_session = orig
        self.assertEqual(r.status_code, 200)
        self.assertIn("model server down", r.text)
        self.assertIn('"finish_reason": "stop"', r.text)
        self.assertTrue(r.text.rstrip().endswith("[DONE]"))

    def test_conversation_only_rewind_is_not_a_409(self):
        c, api = self.client()
        sid = f"rw{time.time()}"
        self.assertEqual(self.post(c, sid, "q1").status_code, 200)
        self.assertEqual(self.post(c, sid, "q2").status_code, 200)
        r = c.post(f"/sessions/{sid}/rewind", json={"user_turn": 2, "files": False})
        self.assertEqual(r.status_code, 200, r.text)
        self.assertTrue(r.json()["ok"])
        self.assertEqual(len([m for m in api._sessions[sid].ctx.messages if m["role"] == "user"]), 1)

    def test_an_unreadable_state_file_gives_an_error_naming_the_session(self):
        c, api = self.client()
        sid = f"bad{time.time()}"
        p = Path(settings().paths.trajectories_dir) / f"{sid}.state.json"
        p.write_text("{not json", encoding="utf-8")
        r = self.post(c, sid)
        self.assertEqual(r.status_code, 409)
        self.assertIn(sid, r.json()["error"]["message"])
        self.assertEqual(r.json()["error"]["session_id"], sid)
        self.assertEqual(p.read_text(encoding="utf-8"), "{not json")
        self.assertNotIn(sid, api._sessions)


if __name__ == "__main__":
    unittest.main()
