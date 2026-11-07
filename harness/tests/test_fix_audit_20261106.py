"""Fixes from the 2026-11-06 audit against the Claude 5.x docs (docs/audit-2026-11-06/00-summary.md in the arcnave repo).
Run: python -m unittest -v tests.test_fix_audit_20261106"""
import asyncio
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.config import settings
from harness.context import Context
from harness.approvals import ApprovalGate
from harness.orchestrator import read_only_command, command_keys
from harness.tools.web import check_url
from harness.hooks import benign_exit1


class KeepPriorThinking(unittest.TestCase):
    """Claude 5.x keeps every prior turn's thinking (thinking docs); the history is append-only."""

    def _ctx(self):
        c = Context("sys")
        c.add_user("q1")
        c.add_assistant("", [{"id": "a", "type": "function", "function": {"name": "read", "arguments": "{}"}}], "think 1")
        c.add_tool_result("a", "read", "r")
        c.add_assistant("answer 1", None, "think 2")
        return c

    def test_new_message_keeps_old_thinking(self):
        with mock.patch.object(settings().fixes, "keep_loop_thinking", True), \
             mock.patch.object(settings().fixes, "keep_prior_thinking", True):
            c = self._ctx()
            before = [dict(m) for m in c.messages]
            c.add_user("q2")
            self.assertEqual(c.messages[:len(before)], before)        # nothing earlier changed
            self.assertEqual(c.messages[1]["reasoning_content"], "think 1")

    def test_old_behaviour_still_available(self):
        with mock.patch.object(settings().fixes, "keep_loop_thinking", True), \
             mock.patch.object(settings().fixes, "keep_prior_thinking", False):
            c = self._ctx()
            c.add_user("q2")
            self.assertNotIn("reasoning_content", c.messages[1])


class ReadOnlyCommands(unittest.TestCase):
    """Claude Code permissions docs: read-only set, write-capable flags, cd inside, UNC paths, unparseable commands."""
    roots = ["/d/work/chat1", "/c/Temp/arcnave/t1/scratchpad"]

    def test_cases(self):
        # 2026-11-07 (audit F01): a path outside the roots is asked, so the glossary read now lives inside the folder
        cases = [("ls -la", True), ("grep -i -E \"induc|flux|coil\" /d/work/chat1/glossary.csv", True),
                 ("grep -i -E \"induc|flux|coil\" /d/x/glossary.csv", False),
                 ("grep -E 'a|b' f.csv | head -5", True), ("cat a.txt 2>/dev/null", True),
                 ("find . -name '*.py' 2>&1 | wc -l", True), ("ls > out.txt", False), ("cat < /c/secret", False),
                 ("uniq a.txt b.txt", False), ("uniq a.txt", True), ("sort -o out.txt in.txt", False),
                 ("sort -n in.txt", True), ("tree -o out.txt", False), ("date -s 2020-01-01", False),
                 ("date +%F", True), ("cd /c/Users && cat .ssh/id_rsa", False), ("cd sub && ls", True),
                 ("cd ../.. && ls", False), ("cd /d/work/chat1/sub && ls", True), ("cat //server/share/x", False),
                 ("echo 'unbalanced", False), ("rm -rf x", False), ("echo $(whoami)", False), ("x" * 10001, False),
                 ("find . -delete", False)]
        for cmd, want in cases:
            self.assertEqual(read_only_command(cmd, self.roots), want, cmd[:60])

    def test_always_keys_per_subcommand(self):
        self.assertEqual(command_keys("npm run test && git commit -m 'x'"), ["bash:npm run", "bash:git commit"])
        self.assertEqual(command_keys("FOO=1 pip install numpy"), ["bash:pip install"])
        self.assertEqual(command_keys("python a.py | tee log"), ["bash:python", "bash:tee"])


class AlwaysIsPerCommand(unittest.TestCase):
    def test_always_saves_each_key_only(self):
        g = ApprovalGate(mode="interactive", timeout_s=5)

        async def go():
            task = asyncio.create_task(g.confirm("s1", "Run npm", always_key=["bash:npm run"]))
            await asyncio.sleep(0.05)
            rid = next(iter(g._pending))
            g.resolve(rid, "always")
            return await task
        self.assertTrue(asyncio.run(go()))
        self.assertTrue(g.always_allowed("s1", "bash:npm run"))
        self.assertFalse(g.always_allowed("s1", "bash:pip install"))
        self.assertFalse(g.always_allowed("s1", "bash"))

    def test_no_time_limit_by_default(self):
        self.assertIsNone(ApprovalGate(mode="interactive").timeout_s)


class WebFetchCredentialUrls(unittest.TestCase):
    def test_secret_params_refused(self):
        for u in ("https://x.com/a?api_key=abcd1234efgh", "https://s3.example.com/f?X-Amz-Signature=abcdef123456",
                  "https://a.com/p?token=abcdefgh12"):
            self.assertIn("carry a credential", check_url(u)[1], u)

    def test_normal_urls_pass(self):
        for u in ("https://en.wikipedia.org/wiki/Photosynthesis", "https://site.com/search?q=leaf&page=2",
                  "https://youtube.com/watch?v=dQw4w9WgXcQ"):
            self.assertEqual(check_url(u)[1], "", u)


class SmallDocRules(unittest.TestCase):
    def test_egrep_fgrep_exit1_benign(self):
        self.assertTrue(benign_exit1("egrep x f"))
        self.assertTrue(benign_exit1("fgrep x f"))

    def test_office_without_pictures_has_no_pdf_copy(self):
        from harness.ingest import _office_pdf_copy
        d = Path(tempfile.mkdtemp())
        with zipfile.ZipFile(d / "t.docx", "w") as z:
            z.writestr("word/document.xml", "<w:document/>")
        self.assertIsNone(_office_pdf_copy(d / "t.docx", d))

    def test_bash_description_native(self):
        from harness.tools import shell
        with mock.patch.object(settings().sandbox, "backend", "native"):
            o = shell._schema()
        self.assertNotIn("workdir /work", o["description"])
        self.assertIn("Git Bash", o["description"])
        self.assertIn("no /work", o["parameters"]["properties"]["cmd"]["description"])


class WebOffNative(unittest.TestCase):
    """Audit item 3 (2026-11-07): Web off on the desktop refuses network commands (Claude Code deny-rule style)."""

    def _run(self, cmd, network=False, backend="native"):
        from types import SimpleNamespace
        from harness.orchestrator import Orchestrator
        from harness.llm import ToolCall
        fake = SimpleNamespace(sandbox=SimpleNamespace(backend=backend, network=network))
        return Orchestrator._native_no_web(fake, ToolCall(id="1", name="bash", arguments={"cmd": cmd}))

    def test_refused_when_off(self):
        for cmd in ("curl -s https://x.com", "pip install numpy", "python -m pip install pandas", "npm i left-pad",
                    "git clone https://github.com/a/b", "sh -c 'wget http://x'", "/usr/bin/curl x", "uv add httpx",
                    "powershell Invoke-WebRequest http://x"):
            self.assertIn("Web is off", self._run(cmd) or "", cmd)

    def test_allowed(self):
        for cmd in ("ls -la", "python a.py", "pip list", "git status", "git commit -m 'curly braces'", "npm run build",
                    "grep -r curling notes.txt", "cat sync.log"):
            self.assertIsNone(self._run(cmd), cmd)
        self.assertIsNone(self._run("curl x", network=True))
        self.assertIsNone(self._run("curl x", backend="bwrap"))


class PromptScopes(unittest.TestCase):
    def test_student_safety_inserted_once(self):
        from types import SimpleNamespace
        from harness import prompts
        fx = SimpleNamespace(prompt_student_safety=True, prompt_visual_explain=True)
        s = prompts.with_round_lines(prompts.SYSTEM, fx, 4000)
        self.assertEqual(s.count("<student_safety>"), 1)
        self.assertLess(s.index("</safety>"), s.index("<student_safety>"))
        self.assertEqual(prompts.with_round_lines(s, fx, 4000), s)
        self.assertIn("Treat the user as a minor", prompts.STUDENT_SAFETY)   # Claude: age-appropriate with minors
        for n in ("14416", "1098", "112"):                      # the bridge's checked helplines
            self.assertIn(n, prompts.STUDENT_SAFETY)
        off = prompts.with_round_lines(prompts.SYSTEM, SimpleNamespace(), 4000)
        self.assertNotIn("<student_safety>", off)

    def test_picture_rule_scoped(self):
        from harness import prompts
        self.assertIn("get the direct answer without a picture", prompts.VISUAL_EXPLAIN)
        self.assertNotIn("Technical and study questions (how / why / what is", prompts.VISUAL_EXPLAIN)


if __name__ == "__main__":
    unittest.main()
