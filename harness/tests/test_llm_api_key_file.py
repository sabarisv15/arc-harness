"""llm.api_key_file / ARCNAVE_LLM_API_KEY (2026-11-12): the model key for the VM's HTTPS link (Caddy checks a Bearer
key) stays out of config.desktop.yaml, which is in git (Claude Code apiKeyHelper / SDK env-key practice)."""
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from harness.config import load_settings


class ApiKeyFileTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = Path(self.tmp.name)
        self.env = mock.patch.dict(os.environ, {"ARCNAVE_DATA_DIR": str(self.d / "data")})
        self.env.start()
        os.environ.pop("ARCNAVE_LLM_API_KEY", None)
        os.environ.pop("ARCNAVE_CONFIG", None)

    def tearDown(self):
        self.env.stop()
        self.tmp.cleanup()

    def cfg(self, text: str) -> str:
        p = self.d / "c.yaml"
        p.write_text(text, encoding="utf-8")
        return str(p)

    def test_key_read_from_file_and_stripped(self):
        kf = self.d / "key"
        kf.write_text("arc-secret\r\n", encoding="utf-8")
        s = load_settings(self.cfg(f"llm:\n  api_key_file: {kf.as_posix()}\n"))
        self.assertEqual(s.llm.api_key, "arc-secret")

    def test_missing_key_file_is_an_error(self):
        with self.assertRaises(FileNotFoundError):
            load_settings(self.cfg(f"llm:\n  api_key_file: {(self.d / 'nope').as_posix()}\n"))

    def test_env_key_wins_over_file(self):
        kf = self.d / "key"
        kf.write_text("from-file", encoding="utf-8")
        with mock.patch.dict(os.environ, {"ARCNAVE_LLM_API_KEY": "from-env"}):
            s = load_settings(self.cfg(f"llm:\n  api_key_file: {kf.as_posix()}\n"))
        self.assertEqual(s.llm.api_key, "from-env")

    def test_no_file_keeps_default(self):
        s = load_settings(self.cfg("llm:\n  model: x\n"))
        self.assertEqual(s.llm.api_key, "EMPTY")


if __name__ == "__main__":
    unittest.main()
