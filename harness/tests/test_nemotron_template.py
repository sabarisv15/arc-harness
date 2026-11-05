"""llm.template = nemotron: chat_template_kwargs and sampling from the Nemotron 3.5 Super VL model card.
Run: python -m unittest -v tests.test_nemotron_template"""
import unittest

from harness import config
from harness.llm import VLLMClient

IMG = {"role": "user", "content": [{"type": "text", "text": "what is this?"},
                                   {"type": "image_url", "image_url": {"url": "data:image/png;base64,AA=="}}]}
TXT = [{"role": "user", "content": "hi"}]


class TestNemotronTemplate(unittest.TestCase):
    def setUp(self):
        self.s = config.settings()
        self.old = (self.s.llm.template, self.s.llm.temperature, self.s.llm.top_k, self.s.llm.vision_temperature,
                    self.s.fixes.keep_loop_thinking)
        self.s.llm.template, self.s.llm.temperature, self.s.llm.top_k = "nemotron", 1.0, 0
        self.s.llm.vision_temperature = 0.6
        self.s.fixes.keep_loop_thinking = True
        self.c = VLLMClient(base_url="http://127.0.0.1:1/v1", model="m")

    def tearDown(self):
        (self.s.llm.template, self.s.llm.temperature, self.s.llm.top_k, self.s.llm.vision_temperature,
         self.s.fixes.keep_loop_thinking) = self.old

    def test_effort_levels(self):
        low = self.c.build_request(TXT, reasoning_effort="low")["chat_template_kwargs"]
        self.assertEqual(low, {"enable_thinking": True, "medium_effort": True, "truncate_history_thinking": False})
        for eff in ("medium", "xhigh"):
            ctk = self.c.build_request(TXT, reasoning_effort=eff)["chat_template_kwargs"]
            self.assertEqual(ctk, {"enable_thinking": True, "truncate_history_thinking": False})
        off = self.c.build_request(TXT, enable_thinking=False)["chat_template_kwargs"]
        self.assertEqual(off, {"enable_thinking": False})

    def test_sampling(self):
        r = self.c.build_request(TXT)
        self.assertEqual(r["temperature"], 1.0)
        self.assertNotIn("top_k", r)                       # top_k 0 = off, not sent
        self.assertEqual(self.c.build_request([IMG])["temperature"], 0.6)
        self.assertEqual(self.c.build_request([IMG], temperature=0.1)["temperature"], 0.1)   # own value wins

    def test_image_token_cap(self):
        from harness.tools.docs import image_tokens
        old = self.s.llm.image_max_tokens
        try:
            self.s.llm.image_max_tokens = 0
            self.assertEqual(image_tokens(1980, 2800), 5415)
            self.s.llm.image_max_tokens = 3328
            self.assertEqual(image_tokens(1980, 2800), 3328)
            self.assertEqual(image_tokens(1024, 1024), 1024)
        finally:
            self.s.llm.image_max_tokens = old

    def test_qwen_unchanged(self):
        self.s.llm.template, self.s.llm.top_k, self.s.llm.vision_temperature = "qwen", 20, None
        r = self.c.build_request(TXT, reasoning_effort="low")
        self.assertEqual(r["chat_template_kwargs"], {"reasoning_effort": "low", "preserve_thinking": True})
        self.assertEqual(r["top_k"], 20)


if __name__ == "__main__":
    unittest.main()
