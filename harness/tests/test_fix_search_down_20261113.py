"""2026-11-13 GAIA run fixes (bugs reproduced from the run's trajectories and on the VM):
- web_search: 438 of 451 searches came back empty because every SearXNG engine was rate-limited or blocked, and the
  tool said "No results. Try other words", so the model reworded 20+ times. When SearXNG names unresponsive engines,
  the tool now says the search service is down and what to do instead (Anthropic, Writing tools for agents,
  ENG2-01-30: error responses state a specific, actionable fix). A real empty result keeps the old wording.
- check_page given a web address answered "not found ... (this folder does not exist)"; it now says it opens /work
  .html files and that web_fetch reads a web page (same source).
Run: python -m unittest tests.test_fix_search_down_20261113"""
import asyncio
import unittest
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.config import settings
from harness.tools import browser, search
from harness.tools.base import ToolContext


def _ctx():
    c = ToolContext(sandbox=None, workdir="/work", session_id="t_test")
    c.extra.update({"web": True})
    return c


class SearchDown(unittest.TestCase):
    def setUp(self):
        self.cfg = settings().web
        self.old = self.cfg.search_url
        self.cfg.search_url = "http://127.0.0.1:8888"
        self.p = mock.patch.object(search, "_ensure_backend", lambda base: "")
        self.p.start()

    def tearDown(self):
        self.p.stop()
        self.cfg.search_url = self.old

    def run_(self, data):
        with mock.patch.object(search, "_search", lambda base, q: data):
            return asyncio.run(search.web_search(_ctx(), query="Mercedes Sosa studio albums"))

    def test_engines_down_says_so_and_what_to_do(self):
        out = self.run_({"results": [], "unresponsive_engines": [["brave", "Suspended: too many requests"],
                                                                 ["duckduckgo", "CAPTCHA"],
                                                                 ["google cse", "Suspended: too many requests"]]})
        self.assertTrue(out.startswith("[web_search unavailable]"))
        self.assertIn("brave: Suspended: too many requests", out)
        self.assertIn("web_fetch", out)
        self.assertNotIn("Try other words", out)

    def test_real_empty_result_keeps_the_old_note(self):
        out = self.run_({"results": [], "unresponsive_engines": []})
        self.assertIn("0 result(s)", out)
        self.assertIn("Try other words", out)

    def test_results_with_some_engines_down_are_shown(self):
        out = self.run_({"results": [{"title": "Mercedes Sosa discography", "url": "https://en.wikipedia.org/wiki/x"}],
                         "unresponsive_engines": [["brave", "too many requests"]]})
        self.assertIn("1 result(s)", out)
        self.assertNotIn("unavailable", out)

    def test_odd_unresponsive_shape_does_not_break(self):
        out = self.run_({"results": [], "unresponsive_engines": ["brave", None, ["x"]]})
        self.assertIn("0 result(s)", out)


class CheckPageUrl(unittest.TestCase):
    def test_web_address_gets_an_actionable_error(self):
        out = asyncio.run(browser.check_page(_ctx(), path="https://www.orionmindproject.com/"))
        self.assertIn("web_fetch", out)
        self.assertIn("/work", out)
        self.assertNotIn("this folder does not exist", out)


class BwrapShellAndPip(unittest.TestCase):
    """2026-11-13 GAIA run on bwrap: 172 dash syntax errors on bash syntax; pip blocked by PEP 668."""

    def _sb(self):
        from harness.sandbox import Sandbox
        import tempfile
        sb = Sandbox(tempfile.mkdtemp(), backend="unsafe")
        sb.backend = "bwrap"
        return sb

    def test_bwrap_runs_bash_when_on(self):
        sb = self._sb()
        with mock.patch.object(type(sb), "_shell", lambda self: "/bin/bash"):
            argv = sb._bwrap_cmd("echo hi", {})
        self.assertEqual(argv[-3:], ["/bin/bash", "-lc", "echo hi"])

    def test_bwrap_keeps_sh_when_off(self):
        sb = self._sb()
        with mock.patch.object(settings().fixes, "bash_shell", False):
            self.assertEqual(sb._bwrap_cmd("echo hi", {})[-3], "/bin/sh")

    def test_pip_allowed_with_network(self):
        sb = self._sb()
        sb.ok, sb.reason = True, "ok"
        with mock.patch.object(type(sb), "proxy", new_callable=mock.PropertyMock, return_value=mock.Mock()), \
                mock.patch.object(sb, "_bwrap_cmd", lambda cmd, env: env):
            env = sb._prepare("pip install x")[0]
        self.assertEqual(env.get("PIP_BREAK_SYSTEM_PACKAGES"), "1")
        self.assertEqual(env.get("PIP_USER"), "1")
        self.assertTrue(env["PATH"].startswith("/work/.local/bin:"))


if __name__ == "__main__":
    unittest.main()
