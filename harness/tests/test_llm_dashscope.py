"""template dashscope (2026-11-12): DeepSeek V4.1 Flash on Alibaba Model Studio. The request follows Model Studio's
DeepSeek page: enable_thinking + reasoning_effort (low | high | max) top-level, no vLLM-only fields, no penalties;
reasoning_content sent back only inside the current turn's tool loop (DeepSeek thinking-mode guide)."""
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from harness import config as hconfig
from harness.llm import VLLMClient


class DashscopeRequestTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        d = Path(self.tmp.name)
        cfg = d / "c.yaml"
        cfg.write_text("llm:\n  base_url: https://example.invalid/v1\n  model: deepseek-v4.1-flash\n"
                       "  template: dashscope\n  temperature: 1.0\n  top_p: 1.0\n  top_k: 20\n"
                       "  presence_penalty: 0.5\n  nothink_presence_penalty: 1.5\n  use_thinking_budget: true\n",
                       encoding="utf-8")
        with mock.patch.dict(os.environ, {"ARCNAVE_DATA_DIR": str(d / "data")}):
            hconfig.set_settings(hconfig.load_settings(str(cfg)))
        self.c = VLLMClient()

    def tearDown(self):
        hconfig.set_settings(None)
        self.tmp.cleanup()

    def test_no_vllm_only_fields_and_effort_mapped(self):
        r = self.c.build_request([{"role": "user", "content": "hi"}], reasoning_effort="medium", thinking_budget=4000)
        for k in ("chat_template_kwargs", "top_k", "min_p", "presence_penalty", "thinking_token_budget", "vllm_xargs"):
            self.assertNotIn(k, r)
        self.assertIs(r["enable_thinking"], True)
        self.assertEqual(r["reasoning_effort"], "high")
        self.assertEqual((r["temperature"], r["top_p"]), (1.0, 1.0))
        self.assertEqual(self.c.build_request([{"role": "user", "content": "x"}], reasoning_effort="xhigh")["reasoning_effort"], "max")
        self.assertEqual(self.c.build_request([{"role": "user", "content": "x"}], reasoning_effort="low")["reasoning_effort"], "low")

    def test_thinking_off(self):
        r = self.c.build_request([{"role": "user", "content": "hi"}], enable_thinking=False)
        self.assertIs(r["enable_thinking"], False)
        self.assertNotIn("reasoning_effort", r)
        self.assertNotIn("presence_penalty", r)

    def test_reasoning_kept_only_in_current_tool_loop(self):
        msgs = [{"role": "user", "content": "q1"},
                {"role": "assistant", "content": "a1", "reasoning_content": "old thinking"},
                {"role": "user", "content": "q2"},
                {"role": "assistant", "content": "", "reasoning": "new thinking",
                 "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "f", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "c1", "content": "ok", "extra_field": 1}]
        out = self.c.build_request(msgs)["messages"]
        self.assertNotIn("reasoning_content", out[1])
        self.assertEqual(out[3]["reasoning_content"], "new thinking")
        self.assertNotIn("reasoning", out[3])
        self.assertNotIn("extra_field", out[4])


if __name__ == "__main__":
    unittest.main()


class Qwen4RequestTest(DashscopeRequestTest):
    """qwen4-max-preview (2026-11-12, Model Studio's qwen4-max-preview page): effort low | medium | xhigh, earlier
    thinking kept in every assistant message (preserve_thinking), no sampling values from the page."""
    def setUp(self):
        super().setUp()
        self.c = VLLMClient(model="qwen4-max-preview")

    def test_no_vllm_only_fields_and_effort_mapped(self):
        r = self.c.build_request([{"role": "user", "content": "hi"}], reasoning_effort="medium", thinking_budget=4000)
        for k in ("chat_template_kwargs", "top_k", "min_p", "presence_penalty", "thinking_token_budget", "vllm_xargs",
                  "thinking_budget", "temperature", "top_p"):
            self.assertNotIn(k, r)
        self.assertEqual((r["model"], r["enable_thinking"], r["reasoning_effort"]), ("qwen4-max-preview", True, "medium"))
        for eff, want in (("low", "low"), ("high", "xhigh"), ("xhigh", "xhigh"), ("max", "xhigh")):
            self.assertEqual(self.c.build_request([{"role": "user", "content": "x"}], reasoning_effort=eff)["reasoning_effort"], want)

    def test_reasoning_kept_only_in_current_tool_loop(self):
        msgs = [{"role": "user", "content": "q1"},
                {"role": "assistant", "content": "a1", "reasoning_content": "old thinking"},
                {"role": "user", "content": "q2"},
                {"role": "assistant", "content": "a2", "reasoning": "new thinking"}]
        out = self.c.build_request(msgs)["messages"]
        self.assertEqual(out[1]["reasoning_content"], "old thinking")      # all turns, not only the current loop
        self.assertEqual(out[3]["reasoning_content"], "new thinking")

    def test_caller_temperature_is_kept(self):
        r = self.c.build_request([{"role": "user", "content": "hi"}], temperature=0.2)
        self.assertEqual(r["temperature"], 0.2)
        self.assertNotIn("top_p", r)


class DesktopConfigTest(unittest.TestCase):
    def test_desktop_app_uses_qwen4_on_singapore_token_plan(self):
        p = Path(__file__).resolve().parents[1] / "config.desktop.yaml"
        import yaml                                          # the file itself: the test run sets ARCNAVE_LLM_* env
        s = yaml.safe_load(p.read_text(encoding="utf-8"))["llm"]
        self.assertEqual((s["model"], s["template"]), ("qwen4-max-preview", "dashscope"))
        self.assertEqual(s["base_url"], "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1")
        self.assertEqual(s["max_model_len"], 1000000)
