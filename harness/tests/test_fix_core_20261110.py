"""Core fixes of 2026-11-10: native permission checks, the agent loop, model I/O, context and config.
Run: python -m unittest -v tests.test_fix_core_20261110"""
import asyncio
import unittest

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.context import Context
from harness.orchestrator import read_only_command, command_keys


def run(coro):
    return asyncio.new_event_loop().run_until_complete(coro)


ROOTS = ["/d/proj", "/c/Users/me/AppData/scratch"]


class ReadOnlyCommand(unittest.TestCase):
    def test_second_command_on_a_new_line_is_asked(self):
        for cmd in ["ls a\npython evil.py", "ls x\nrm -rf important", "echo ok\r\nrm x", "ls . #\nrm -rf important"]:
            self.assertFalse(read_only_command(cmd, ROOTS), cmd)

    def test_hash_inside_a_word_is_not_a_comment(self):
        self.assertFalse(read_only_command("echo a#b; rm -rf important", ROOTS))
        self.assertTrue(read_only_command("echo a#b", ROOTS))

    def test_unknown_operators_are_asked(self):
        for cmd in ["ls |& rm -rf important", "ls &| rm x", "ls ;; rm x"]:
            self.assertFalse(read_only_command(cmd, ROOTS), cmd)

    def test_shell_expansion_is_asked(self):
        for cmd in ["cat $HOME/.ssh/id_rsa", "cat ${USERPROFILE}/.ssh/id_rsa", "grep -r password $APPDATA",
                    'cat "$HOME/x"', "cat {/c/Users/me/.ssh/id_rsa,}", "cat {~,}/.ssh/id_rsa", "cat {.,.}./secret.txt",
                    "cat $'\\x2fc\\x2fUsers\\x2fme\\x2f.ssh\\x2fid_rsa'", "cd $HOME && cat .ssh/id_rsa"]:
            self.assertFalse(read_only_command(cmd, ROOTS), cmd)

    def test_bare_cd_is_asked(self):
        for cmd in ["cd; cat .ssh/id_rsa", "cd && find . -name '*.pem'"]:
            self.assertFalse(read_only_command(cmd, ROOTS), cmd)

    def test_paths_inside_options_are_checked(self):
        for cmd in ["grep -f/c/Users/me/.ssh/id_rsa -v x.txt", "date --file=/c/Users/me/.ssh/id_rsa",
                    "sort --files0-from=list.txt", "wc --files0-from=list.txt", "ls --hide=x ../../other"]:
            self.assertFalse(read_only_command(cmd, ROOTS), cmd)

    def test_abbreviated_and_clustered_flags_are_asked(self):
        for cmd in ["sort -S1k --compress-prog=sh cmds.txt", "sort --ou=notes.md data.txt", "file -Cm magic",
                    "tree -ofile", "sort -no out.txt in.txt", "less -Ologfile in.txt", "rg --pre cat x ."]:
            self.assertFalse(read_only_command(cmd, ROOTS), cmd)

    def test_ordinary_reads_still_run_unasked(self):
        for cmd in ["ls -la", "grep -n 'foo$' notes.txt", "cat a.txt | head -5", "ls\nwc -l a.txt",
                    "grep -c '{x}' a.txt", "find . -name '*.py' 2>/dev/null", "grep -rn --include='*.py' TODO .",
                    "grep -l --files-with-matches foo .", "sort -k2 -t, data.csv | uniq -c", "head -n 20 /d/proj/a.txt",
                    "cd sub && ls", "wc -l *.csv", "du -sh .", "date +%s", "tail -n5 log.txt 2>&1"]:
            self.assertTrue(read_only_command(cmd, ROOTS), cmd)


class AlwaysKeys(unittest.TestCase):
    def test_no_key_when_the_key_would_cover_more_than_the_card(self):
        for cmd in ["python x.py $(rm -rf y)", "python a.py #\nrm -rf x && (rm y)", "python x |& sh",
                    "git status > f", "git status `rm x`", "git -C /x commit", "bash -c 'rm x'", "(rm -rf x)",
                    "env FOO=1 rm x", "xargs rm < list.txt", "python a.py > out.txt"]:
            self.assertEqual(command_keys(cmd), [], cmd)

    def test_plain_commands_keep_their_keys(self):
        self.assertEqual(command_keys("npm run build"), ["bash:npm run"])
        self.assertEqual(command_keys("git commit -m x && git push"), ["bash:git commit", "bash:git push"])
        self.assertEqual(command_keys("python a.py 2>/dev/null"), ["bash:python"])
        self.assertEqual(command_keys("npm run x\nrm -rf y"), ["bash:npm run", "bash:rm"])


class ContextCompaction(unittest.TestCase):
    def _ctx(self):
        c = Context("sys", "", "")
        c.messages = [
            {"role": "user", "content": "first question"},
            {"role": "assistant", "content": "first answer"},
            {"role": "user", "content": "CURRENT REQUEST"},
        ]
        for i in range(6):
            c.messages.append({"role": "assistant", "content": "", "tool_calls": [
                {"id": f"c{i}", "type": "function", "function": {"name": "bash", "arguments": "{}"}}]})
            c.messages.append({"role": "tool", "tool_call_id": f"c{i}", "name": "bash", "content": "out " * 600})
        return c

    def test_minimal_keeps_every_user_request(self):
        c = self._ctx()
        c.minimal()
        texts = [m["content"] for m in c.messages if m["role"] == "user"]
        self.assertEqual(texts, ["first question", "CURRENT REQUEST"])
        self.assertEqual(c.messages[-1]["role"], "tool")
        self.assertEqual(c.messages[-2]["tool_calls"][0]["id"], c.messages[-1]["tool_call_id"])

    def test_minimal_with_attached_pages_first(self):
        c = self._ctx()
        c.messages.insert(0, {"role": "user", "content": [{"type": "text", "text": "[Attached pages]"}]})
        c.minimal()
        self.assertIn("CURRENT REQUEST", [m["content"] for m in c.messages if isinstance(m["content"], str)])

    def test_hard_drop_never_leaves_a_result_without_its_call(self):
        from harness.config import settings
        b = settings().budget
        old = (b.auto_compact, b.hard_context_limit_tokens, b.mask_observations_after_tokens, b.summarize_after_tokens)
        b.auto_compact, b.hard_context_limit_tokens = False, 200
        b.mask_observations_after_tokens = b.summarize_after_tokens = 10 ** 9
        try:
            c = Context("sys", "", "")
            c.messages = [
                {"role": "user", "content": "task"},
                {"role": "user", "content": "big paste " * 400},
                {"role": "assistant", "content": "", "tool_calls": [
                    {"id": "a", "type": "function", "function": {"name": "read", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "a", "name": "read", "content": "x " * 300},
                {"role": "assistant", "content": "", "tool_calls": [
                    {"id": "b", "type": "function", "function": {"name": "read", "arguments": "{}"}},
                    {"id": "c", "type": "function", "function": {"name": "read", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "b", "name": "read", "content": "y " * 300},
                {"role": "tool", "tool_call_id": "c", "name": "read", "content": "z " * 300},
            ]
            run(c.enforce(None))
            called = set()
            for m in c.messages:
                for tc in m.get("tool_calls") or []:
                    called.add(tc["id"])
                if m["role"] == "tool":
                    self.assertIn(m["tool_call_id"], called, "tool result without its call")
        finally:
            b.auto_compact, b.hard_context_limit_tokens, b.mask_observations_after_tokens, b.summarize_after_tokens = old

    def test_masking_waits_for_a_batch(self):
        c = self._ctx()
        before = [m.get("content") for m in c.messages]
        self.assertEqual(c.mask_old_observations(2, min_gain=10 ** 6), 0)
        self.assertEqual([m.get("content") for m in c.messages], before)
        self.assertGreater(c.mask_old_observations(2, min_gain=10), 0)


if __name__ == "__main__":
    unittest.main()
