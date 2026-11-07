"""Claude Code replication, core loop (docs/18 sections 1-3): images in the agent's context, Claude-style
auto-compaction, 0 = no cap limits, parallel read-only calls, benign bash exit 1, the command hook protocol, rewind and
the per-session prompt lines. CPU only, mock model.
Run: python -m unittest -v tests.test_claude_core
"""
from __future__ import annotations

import asyncio
import contextlib
import json
import sys
import tempfile
import time
import unittest
from pathlib import Path

from tests import test_harness as th          # sets the test environment and starts the mock server
from tests import mock_vllm
from tests.mock_vllm import SCRIPTS, _tool_call, _has_note, _count_tool_msgs

from harness import prompts
from harness.config import settings
from harness.context import Context, CompactionThrashing, IMAGE_STUB_FMT, SUMMARY_PREFIX, _msg_tokens
from harness.hooks import Hooks, HookState, CommandHooks, benign_exit1
from harness.llm import LLMResult, VLLMClient, normalize_messages
from harness.orchestrator import Orchestrator
from harness.tools.base import Tool, ToolRegistry

run = th.run


@contextlib.contextmanager
def patched(obj, **kw):
    old = {k: getattr(obj, k, None) for k in kw}
    had = {k: hasattr(obj, k) for k in kw}
    for k, v in kw.items():
        setattr(obj, k, v)
    try:
        yield obj
    finally:
        for k, v in old.items():
            if had[k]:
                setattr(obj, k, v)
            else:
                delattr(obj, k)


def orch(model, tools=None, effort="light", **kw):
    return Orchestrator(workdir=tempfile.mkdtemp(), llm=VLLMClient(model=model), effort=effort, stream_content=False,
                        tools=tools, **kw)


def last_request(model):
    return [r for r in mock_vllm.REQUESTS if r["model"] == model][-1]["body"]


class FakeLLM:
    """Summariser stand-in for Context tests: records every chat call."""

    def __init__(self, window=20000, reply="summary text"):
        self.window, self.reply, self.calls = window, reply, []

    async def chat(self, messages, **kw):
        self.calls.append({"messages": messages, **kw})
        return LLMResult(content=self.reply)

    def context_window(self):
        return self.window


PNG = b"\x89PNG\r\n\x1a\n" + b"\x00" * 64


def image_registry(n_images=2):
    reg = ToolRegistry()

    async def snap(ctx, page: int = 1):
        for k in range(n_images):
            ctx.extra.setdefault("attach_images", []).append(
                {"mime": "image/png", "data": PNG, "label": f"Page {page + k} of statement.pdf", "tokens": 2745})
        return f"{n_images} page images attached"
    reg.register(Tool("snap", "attach page images", {"type": "object", "properties": {"page": {"type": "integer"}}},
                      snap, read_only=True))
    return reg


# ---------------------------------------------------------------------------------------------------------- 1
class TestImagesInContext(unittest.TestCase):
    def test_images_follow_the_tool_result_as_one_user_message(self):
        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "Page 5 shows 1,234.50."}
            return {"tool_calls": [_tool_call("snap", {"page": 5})]}
        SCRIPTS["mock-img"] = script
        o = orch("mock-img", tools=image_registry())
        r = run(o.run("what is on page 5?"))
        self.assertEqual(r.final, "Page 5 shows 1,234.50.")
        roles = [m["role"] for m in o.ctx.messages]
        self.assertEqual(roles[:4], ["user", "assistant", "tool", "user"])
        img = o.ctx.messages[3]["content"]
        self.assertEqual(img[0], {"type": "text", "text": "[Images from snap]"})
        self.assertEqual(img[1]["text"], "Image 1: Page 5 of statement.pdf")
        self.assertTrue(img[2]["image_url"]["url"].startswith("data:image/png;base64,"))
        self.assertEqual(img[3]["text"], "Image 2: Page 6 of statement.pdf")
        # token accounting uses the tool's estimate, not the flat 1,200
        self.assertGreaterEqual(_msg_tokens(o.ctx.messages[3]), 2 * 2745)
        # what reached the server: the image part without the harness's private keys
        sent = last_request("mock-img")["messages"]
        parts = [p for m in sent if isinstance(m.get("content"), list) for p in m["content"]]
        imgs = [p for p in parts if p.get("type") == "image_url"]
        self.assertEqual(len(imgs), 2)
        self.assertFalse(any(k.startswith("_") for p in imgs for k in p))
        self.assertNotIn("attach_images", o.tctx.extra)

    def test_old_images_become_stubs_and_state_keeps_no_bytes(self):
        def script(body):
            if _count_tool_msgs(body["messages"]) >= 3:
                return {"content": "done"}
            return {"tool_calls": [_tool_call("snap", {"page": 1 + 2 * _count_tool_msgs(body["messages"])})]}
        SCRIPTS["mock-img3"] = script
        with patched(settings().ingest, agent_images_keep_last=3):
            o = orch("mock-img3", tools=image_registry())
            run(o.run("look at six pages"))
        parts = [p for m in o.ctx.messages if isinstance(m.get("content"), list) for p in m["content"]]
        live = [p for p in parts if p.get("type") == "image_url"]
        stubs = [p["text"] for p in parts if p.get("type") == "text" and p["text"].startswith("[image removed")]
        self.assertEqual(len(live), 3)                               # the newest three
        self.assertEqual(stubs[0], IMAGE_STUB_FMT.format(label="Page 1 of statement.pdf"))
        self.assertEqual(len(stubs), 3)
        saved = o._state_path().read_text(encoding="utf-8")
        self.assertNotIn("base64", saved)
        self.assertIn("[image removed to save context: Page 6 of statement.pdf", saved)

    def test_parallel_calls_keep_their_own_images(self):
        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "done"}
            return {"tool_calls": [_tool_call("snap", {"page": 1}, 0), _tool_call("snap", {"page": 10}, 1)]}
        SCRIPTS["mock-img-par"] = script
        b = settings().budget
        with patched(b, max_tool_calls_per_step=4, parallel_read_only=True):
            o = orch("mock-img-par", tools=image_registry(1))
            run(o.run("two pages"))
        roles = [m["role"] for m in o.ctx.messages]
        self.assertEqual(roles[:6], ["user", "assistant", "tool", "tool", "user", "user"])   # results stay together
        self.assertEqual([m["content"][1]["text"] for m in o.ctx.messages[4:6]],
                         ["Image 1: Page 1 of statement.pdf", "Image 1: Page 10 of statement.pdf"])

    def test_a_note_next_to_an_image_message_is_one_user_turn(self):
        msgs = [{"role": "system", "content": "sys"}, {"role": "user", "content": "task"},
                {"role": "user", "content": [{"type": "text", "text": "[Images from x]"},
                                             {"type": "image_url", "image_url": {"url": "data:,"}, "_label": "p1", "_tokens": 9}]},
                {"role": "system", "content": "[Harness note] budget"}]
        out = normalize_messages(msgs)
        self.assertEqual([m["role"] for m in out], ["system", "user"])
        texts = [p.get("text") for p in out[1]["content"] if p.get("type") == "text"]
        self.assertEqual(texts, ["task", "[Images from x]", "[Harness note] budget"])
        self.assertNotIn("_label", out[1]["content"][2])
        self.assertIn("_label", msgs[2]["content"][1])               # the stored message keeps its metadata


# ---------------------------------------------------------------------------------------------------------- 2
def convo(c: Context, n_turns: int, size: int, users=()):
    """task, then n tool turns of ~size tokens; extra user messages after the given turn numbers."""
    c.add_user("task: audit the statement")
    for i in range(n_turns):
        c.add_assistant("", [{"id": f"c{i}", "type": "function", "function": {"name": "bash", "arguments": "{}"}}])
        c.add_tool_result(f"c{i}", "bash", f"row {i} " + "word " * int(size / 0.81))     # "word " ~0.81 tokens
        if i in users:
            c.add_user(f"follow-up {i}: also check page {i}")


class TestAutoCompaction(unittest.TestCase):
    def setUp(self):
        self.b = settings().budget

    def test_nothing_happens_below_window_minus_reserve(self):
        c = Context("sys")
        convo(c, 8, 1000)                                            # ~8K tokens
        llm = FakeLLM(window=20000)
        with patched(self.b, auto_compact=True, auto_compact_window=0, auto_compact_reserve_tokens=5000,
                     mask_observations_after_tokens=1000, summarize_after_tokens=2000):
            info = run(c.enforce(llm))
        self.assertEqual((info["masked"], info["summarized"], info["trigger"]), (0, False, 15000))
        self.assertFalse(llm.calls)
        self.assertFalse(any(str(m.get("content")).startswith("[tool output masked") for m in c.messages))

    def test_summary_keeps_every_user_message_and_sees_every_part(self):
        c = Context("sys")
        convo(c, 20, 1000, users=(3, 9))                             # ~20K tokens, two follow-ups in the middle
        llm = FakeLLM(window=20000)
        with patched(self.b, auto_compact=True, auto_compact_window=0, auto_compact_reserve_tokens=5000,
                     keep_last_turns_unmasked=4):
            info = run(c.enforce(llm))
        self.assertTrue(info["summarized"])
        users = [m["content"] for m in c.messages if m["role"] == "user"]
        self.assertEqual(users, ["task: audit the statement", "follow-up 3: also check page 3", "follow-up 9: also check page 9"])
        summ = [m for m in c.messages if str(m.get("content", "")).startswith(SUMMARY_PREFIX)]
        self.assertEqual(len(summ), 1)
        self.assertEqual(c.messages[-1]["content"][:7], "row 19 ")   # the tail is kept
        self.assertEqual(c.messages[-4]["role"], "assistant")        # ... and never starts with a tool result
        # chunked: several summariser calls, each later one refines the summary so far, every row reaches one
        self.assertGreater(len(llm.calls), 1)
        seen = "\n".join(call["messages"][1]["content"] for call in llm.calls)
        for i in range(18):
            self.assertIn(f"row {i} ", seen)
        self.assertIn("Summary so far:\nsummary text", llm.calls[1]["messages"][1]["content"])
        self.assertEqual(llm.calls[0]["messages"][0]["content"], prompts.SUMMARIZER_AUTO_SYSTEM)
        self.assertIn("numbers established, with page and source", prompts.SUMMARIZER_AUTO_SYSTEM)

    def test_window_comes_from_the_server_when_not_set(self):
        llm = FakeLLM(window=1_048_576)
        with patched(self.b, auto_compact=True, auto_compact_window=0, auto_compact_reserve_tokens=33_000):
            c = Context("sys")
            convo(c, 2, 100)
            info = run(c.enforce(llm))
        self.assertEqual(info["trigger"], 1_048_576 - 33_000)

    def test_thrash_guard_stops_with_a_typed_error(self):
        c = Context("sys")
        convo(c, 3, 6000)                                            # the kept tail alone is over the trigger
        llm = FakeLLM(window=20000)
        with patched(self.b, auto_compact=True, auto_compact_window=0, auto_compact_reserve_tokens=5000,
                     keep_last_turns_unmasked=6):
            run(c.enforce(llm))
            run(c.enforce(llm))
            with self.assertRaises(CompactionThrashing):
                run(c.enforce(llm))

    def test_old_path_when_flag_off(self):
        c = Context("sys")
        convo(c, 8, 1000)
        with patched(self.b, auto_compact=False, mask_observations_after_tokens=1000):
            info = run(c.enforce(None))
        self.assertGreater(info["masked"], 0)

    def test_reattached_after_compaction_files_and_jobs(self):
        o = orch("mock-simple")
        wd = Path(o.workdir)
        (wd / "analyze.py").write_text("print('totals')\n", encoding="utf-8")
        (wd / "big.csv").write_text("1,2,3\n" * 5000, encoding="utf-8")
        o._recent_files = ["/work/big.csv", "/work/analyze.py"]

        class Proc:
            def poll(self):
                return None

        class Job:
            cmd, started, proc = "python3 serve.py", time.time() - 5, Proc()

        class Bg:
            jobs = {"job1": Job()}
        o.tctx.extra["bg"] = Bg()
        with patched(self.b, auto_compact=True, recent_files_after_compaction=5, recent_file_max_tokens=5000):
            note = o._compacted_note()
        self.assertIn('<file path="/work/analyze.py">\nprint(\'totals\')', note)
        self.assertIn("- /work/big.csv (~", note)                    # too long: path only
        self.assertIn("job1: python3 serve.py (running", note)
        with patched(self.b, auto_compact=False):
            self.assertNotIn("analyze.py", o._compacted_note())

    def test_recent_files_follow_tool_calls(self):
        def script(body):
            n = _count_tool_msgs(body["messages"])
            if n == 0:
                return {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]}
            if n == 1:
                return {"tool_calls": [_tool_call("write", {"path": "/work/b.txt", "content": "B"})]}
            if n == 2:
                return {"tool_calls": [_tool_call("read", {"path": "/work/a.txt"})]}
            return {"content": "done"}
        SCRIPTS["mock-recent"] = script
        o = orch("mock-recent")
        run(o.run("files"))
        self.assertEqual(o._recent_files, ["/work/b.txt", "/work/a.txt"])


# ---------------------------------------------------------------------------------------------------------- 3
class TestLimits(unittest.TestCase):
    def test_zero_means_no_cap_and_no_notes(self):
        b = settings().budget
        light = settings().efforts["light"]
        with patched(b, max_steps=0, max_wall_s=0, max_total_tokens=0), patched(light, max_steps=0):
            st = HookState("light")
            self.assertEqual((st.max_steps, st.max_wall_s), (0, 0.0))
            h = Hooks(st)
            st.tokens = 10_000_000
            st.t0 -= 100_000
            self.assertEqual([h.before_step() for _ in range(500)], [None] * 500)
            st.soft = True
            self.assertIsNone(h.before_step())
            self.assertEqual(h.soft_notes(), [])
            o = orch("mock-tutor")
            self.assertIsNone(o.tctx.extra["wall_deadline"])

    def test_one_zero_cap_leaves_the_others(self):
        b = settings().budget
        with patched(b, max_steps=0, max_wall_s=0, max_total_tokens=1000):
            st = HookState("standard")
            self.assertEqual(st.max_steps, settings().efforts["standard"].max_steps)   # the effort's cap still applies
            st.tokens = 2000
            self.assertEqual(Hooks(st).before_step().name, "budget_stop")

    def test_caller_deadline_still_works(self):
        with patched(settings().budget, max_wall_s=0):
            st = HookState("standard", deadline_s=600)
            self.assertGreater(st.max_wall_s, 0)
            st.t0 -= 700
            self.assertEqual(Hooks(st).before_step().name, "budget_stop")


# ---------------------------------------------------------------------------------------------------------- 4
def timing_registry(log):
    reg = ToolRegistry()

    def mk(name, ro):
        async def fn(ctx, tag: str = ""):
            t0 = time.time()
            await asyncio.sleep(0.3)
            log.append((name, tag, t0, time.time()))
            return f"{name} {tag} done"
        reg.register(Tool(name, name, {"type": "object", "properties": {"tag": {"type": "string"}}}, fn, read_only=ro))
    mk("look", True)
    mk("change", False)
    return reg


class TestParallelReadOnly(unittest.TestCase):
    def _run(self, parallel):
        log = []

        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "done"}
            return {"tool_calls": [_tool_call("look", {"tag": "a"}, 0), _tool_call("look", {"tag": "b"}, 1),
                                   _tool_call("change", {"tag": "c"}, 2), _tool_call("look", {"tag": "d"}, 3),
                                   _tool_call("look", {"tag": "e"}, 4)]}
        SCRIPTS["mock-par"] = script
        with patched(settings().budget, max_tool_calls_per_step=5, parallel_read_only=parallel):
            o = orch("mock-par", tools=timing_registry(log))
            r = run(o.run("five calls"))
        return o, r, {tag: (s, e) for _, tag, s, e in log}

    def test_read_only_calls_overlap_and_results_keep_call_order(self):
        o, r, t = self._run(True)
        self.assertIn(prompts.PARALLEL_TOOLS_RULE, o.ctx.system_messages()[0]["content"])
        self.assertEqual(r.tool_calls, 5)
        self.assertLess(t["b"][0], t["a"][1])                        # a and b ran at the same time
        self.assertGreaterEqual(t["c"][0], max(t["a"][1], t["b"][1]))   # the write-type call waits for both
        self.assertGreaterEqual(t["d"][0], t["c"][1])                # ... and runs before d / e
        self.assertLess(t["e"][0], t["d"][1])
        tools = [m["content"] for m in o.ctx.messages if m["role"] == "tool"]
        self.assertEqual(tools, ["look a done", "look b done", "change c done", "look d done", "look e done"])

    def test_off_runs_in_order(self):
        o, r, t = self._run(False)
        self.assertIn(prompts.MANY_TOOLS_RULE, o.ctx.system_messages()[0]["content"])
        self.assertGreaterEqual(t["b"][0], t["a"][1])


# ---------------------------------------------------------------------------------------------------------- 5
class TestBenignExit1(unittest.TestCase):
    def test_which_commands(self):
        for cmd in ("grep -n total statement.txt", "cd /work && git diff a.txt b.txt", "cat x | grep foo",
                    "FOO=1 rg pattern", "[ -f out.csv ]", "test -s out.csv", "find . -name '*.csv'", "diff a b",
                    "/usr/bin/grep x y", "git --no-pager grep foo", "egrep x f", "fgrep x f"):
            self.assertTrue(benign_exit1(cmd), cmd)
        for cmd in ("python3 run.py", "grep x f | wc -l", "grep x f; python3 y.py", "git status", ""):   # egrep/fgrep benign since 2026-11-06 (CC1-15-44)
            self.assertFalse(benign_exit1(cmd), cmd)

    def test_no_match_is_not_an_error_when_on(self):
        with patched(settings().fixes, bash_benign_exit1=True):
            h = Hooks(HookState("standard"))
            for _ in range(3):
                self.assertIsNone(h.after_tool("bash", {"cmd": "grep -c zzz /work/a.txt"}, "0\n[exit 1 in 0.0s]"))
            self.assertIsNone(h.s.last_error)
            h.after_tool("bash", {"cmd": "python3 bad.py"}, "boom\n[exit 1 in 0.0s]")
            iv = h.after_tool("bash", {"cmd": "python3 bad.py 2"}, "boom\n[exit 1 in 0.0s]")
            self.assertEqual(iv.name, "error_hint")
            h.after_tool("bash", {"cmd": "grep x missing.txt"}, "grep: missing.txt: No such file or directory\n[exit 2 in 0.0s]")
            self.assertIn("No such file", h.s.last_error)                # exit 2 from grep is a real error

    def test_off_keeps_the_old_rule(self):
        with patched(settings().fixes, bash_benign_exit1=False):
            h = Hooks(HookState("standard"))
            h.after_tool("bash", {"cmd": "grep zzz a"}, "[exit 1 in 0.0s]")
            self.assertEqual(h.after_tool("bash", {"cmd": "grep zzz b"}, "[exit 1 in 0.0s]").name, "error_hint")


# ---------------------------------------------------------------------------------------------------------- 6
def hook_cmd(tmp: Path, body: str) -> str:
    p = tmp / f"hook_{abs(hash(body)) % 10**8}.py"
    p.write_text("import json, sys, os\nev = json.load(sys.stdin)\n" + body, encoding="utf-8")
    return f'"{sys.executable}" "{p}"'


class TestCommandHooks(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())

    def _hooks(self, cfg):
        return patched(settings(), hooks=cfg)

    def test_pre_tool_exit_2_blocks_and_stderr_reaches_the_model(self):
        log = self.tmp / "events.jsonl"
        cmd = hook_cmd(self.tmp, f"open(r'{log}', 'a').write(json.dumps(ev) + '\\n')\n"
                                 "sys.stderr.write('writes outside reports/ are not allowed'); sys.exit(2)\n")

        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "could not write"}
            return {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]}
        SCRIPTS["mock-hook-pre"] = script
        with self._hooks({"PreToolUse": [{"matcher": "write|edit", "hooks": [{"type": "command", "command": cmd}]}]}):
            o = orch("mock-hook-pre")
            run(o.run("write a.txt"))
        self.assertFalse(Path(o.workdir, "a.txt").exists())
        tool = [m for m in o.ctx.messages if m["role"] == "tool"][0]["content"]
        self.assertIn("PreToolUse hook blocked", tool)
        self.assertIn("writes outside reports/ are not allowed", tool)
        ev = json.loads(log.read_text(encoding="utf-8").splitlines()[0])
        self.assertEqual((ev["hook_event_name"], ev["tool_name"], ev["tool_input"]["path"]), ("PreToolUse", "write", "/work/a.txt"))
        self.assertEqual((ev["session_id"], ev["cwd"]), (o.session_id, o.workdir))

    def test_matcher_and_json_block(self):
        cmd = hook_cmd(self.tmp, "print(json.dumps({'decision': 'block', 'reason': 'no bash today'}))\n")

        def script(body):
            n = _count_tool_msgs(body["messages"])
            if n == 0:
                return {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]}
            if n == 1:
                return {"tool_calls": [_tool_call("bash", {"cmd": "echo hi > b.txt"})]}
            return {"content": "done"}
        SCRIPTS["mock-hook-match"] = script
        with self._hooks({"PreToolUse": [{"matcher": "bash", "hooks": [{"type": "command", "command": cmd}]}]}):
            o = orch("mock-hook-match")
            run(o.run("two calls"))
        self.assertTrue(Path(o.workdir, "a.txt").exists())          # write does not match "bash"
        self.assertFalse(Path(o.workdir, "b.txt").exists())
        self.assertIn("no bash today", [m for m in o.ctx.messages if m["role"] == "tool"][1]["content"])

    def test_post_tool_context_and_response(self):
        log = self.tmp / "post.json"
        cmd = hook_cmd(self.tmp, f"open(r'{log}', 'w').write(json.dumps(ev))\n"
                                 "print(json.dumps({'additionalContext': 'remember to reconcile the totals'}))\n")

        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "done"}
            return {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]}
        SCRIPTS["mock-hook-post"] = script
        with self._hooks({"PostToolUse": [{"matcher": "*", "hooks": [{"type": "command", "command": cmd}]}]}):
            o = orch("mock-hook-post")
            run(o.run("write"))
        ev = json.loads(log.read_text(encoding="utf-8"))
        self.assertEqual(ev["hook_event_name"], "PostToolUse")
        self.assertIn("created /work/a.txt", ev["tool_response"])
        self.assertTrue(_has_note(last_request("mock-hook-post")["messages"],
                                  "[Harness note] PostToolUse hook: remember to reconcile the totals"))

    def test_stop_hook_keeps_the_agent_working(self):
        cmd = hook_cmd(self.tmp, "if os.path.exists(os.path.join(ev['cwd'], 'out.txt')): sys.exit(0)\n"
                                 "sys.stderr.write('out.txt is missing: write it before you finish'); sys.exit(2)\n")

        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "Wrote out.txt."}
            if _has_note(body["messages"], "out.txt is missing"):
                return {"tool_calls": [_tool_call("write", {"path": "/work/out.txt", "content": "x"})]}
            return {"content": "All done (nothing written)."}
        SCRIPTS["mock-hook-stop"] = script
        with self._hooks({"Stop": [{"hooks": [{"type": "command", "command": cmd}]}]}):
            o = orch("mock-hook-stop")
            r = run(o.run("make out.txt"))
        self.assertTrue(Path(o.workdir, "out.txt").exists())
        self.assertEqual(r.final, "Wrote out.txt.")
        self.assertEqual(r.interventions.count("hook_stop"), 1)

    def test_stop_hook_blocks_at_most_8_times(self):
        cmd = hook_cmd(self.tmp, "sys.stderr.write('not yet'); sys.exit(2)\n")
        SCRIPTS["mock-hook-stop8"] = lambda body: {"content": "final"}
        with self._hooks({"Stop": [{"hooks": [{"type": "command", "command": cmd}]}]}), \
                patched(settings().budget, max_steps=50):
            o = orch("mock-hook-stop8")
            r = run(o.run("x"))
        self.assertEqual(r.interventions.count("hook_stop"), 8)
        self.assertEqual(r.stopped_by, "final")

    def test_other_exit_codes_are_logged_and_ignored(self):
        cmd = hook_cmd(self.tmp, "sys.stderr.write('hook crashed'); sys.exit(3)\n")

        def script(body):
            if _count_tool_msgs(body["messages"]):
                return {"content": "done"}
            return {"tool_calls": [_tool_call("write", {"path": "/work/a.txt", "content": "A"})]}
        SCRIPTS["mock-hook-3"] = script
        with self._hooks({"PreToolUse": [{"matcher": "", "hooks": [{"type": "command", "command": cmd}]}]}):
            o = orch("mock-hook-3")
            run(o.run("write"))
        self.assertTrue(Path(o.workdir, "a.txt").exists())
        kinds = [json.loads(l) for l in Path(o.traj.path).read_text(encoding="utf-8").splitlines()]
        rec = [k for k in kinds if k.get("kind") == "hook_command"][0]
        self.assertEqual((rec["exit"], rec["stderr"]), (3, "hook crashed"))

    def test_no_config_no_commands(self):
        h = CommandHooks({}, "s", "/tmp")
        self.assertFalse(h.active("PreToolUse"))
        self.assertFalse(run(h.run("PreToolUse", "bash", tool_input={})).blocked)


# ---------------------------------------------------------------------------------------------------------- 7
class TestRewind(unittest.TestCase):
    def test_rewind_cuts_before_the_user_message(self):
        o = orch("mock-tutor", effort="light")
        run(o.run("first question"))
        run(o.follow_up("second question"))
        run(o.follow_up("third question"))
        out = o.rewind(1)
        self.assertTrue(str(out["message"]).startswith("second question"))
        self.assertEqual([m["content"] for m in o.ctx.messages if m["role"] == "user"], ["first question"])
        self.assertEqual(out["removed_count"], 4)                     # two user messages and two answers
        saved = json.loads(o._state_path().read_text(encoding="utf-8"))
        self.assertEqual(len(saved["messages"]), len(o.ctx.messages))
        o2 = Orchestrator(workdir=o.workdir, llm=VLLMClient(model="mock-tutor"), effort="light", stream_content=False,
                          session_id=o.session_id)
        self.assertEqual(o2.rewind(0)["kept_count"], 0)              # a fresh orchestrator loads the saved state
        self.assertFalse(o2.had_answer)
        with self.assertRaises(IndexError):
            o.rewind(5)


# ---------------------------------------------------------------------------------------------------------- 8
class TestSessionPromptLines(unittest.TestCase):
    def test_default_system_prompt_is_unchanged(self):
        o = orch("mock-tutor", tools=image_registry())                # no web tools registered, images route off
        self.assertEqual(o.ctx.system, prompts.SYSTEM)
        self.assertIn(prompts.WEB_LINE, prompts.SYSTEM)
        self.assertIn(prompts.BRACKETS_LINE, prompts.SYSTEM)

    def test_image_and_web_lines_when_on(self):
        reg = image_registry()
        reg.register(Tool("web_fetch", "fetch", {"type": "object", "properties": {}}, lambda ctx: "x", read_only=True))
        with patched(settings().ingest, scan_route="image"):
            o = orch("mock-tutor", tools=reg)
        env = o.ctx.system.split("<environment>")[1].split("</environment>")[0]
        self.assertIn(prompts.IMAGES_LINE, env)
        self.assertIn(prompts.WEB_TOOLS_LINE, env)
        self.assertNotIn(prompts.WEB_LINE, env)
        self.assertLess(env.index(prompts.IMAGES_LINE), env.index(prompts.BRACKETS_LINE))
        self.assertIn("check_page", env)


if __name__ == "__main__":
    unittest.main(verbosity=2)
