"""2026-11-02 junction / Q.8 chats on Qwen3.8-Flash-Next: bash sent as {"command": ...} (Anthropic bash tool name) and
edit without path were put to the user for approval, then failed on their arguments.
Run: python -m unittest -v tests.test_fix_args_before_approval"""
import unittest

from harness.tools.base import check_args


class TestArgAliases(unittest.TestCase):
    def test_command_is_cmd(self):
        schema = {"type": "object", "properties": {"cmd": {"type": "string"}}, "required": ["cmd"]}
        out, err = check_args("bash", schema, {"command": "ls"})
        self.assertIsNone(err)
        self.assertEqual(out, {"cmd": "ls"})

    def test_cmd_wins_over_command(self):
        schema = {"type": "object", "properties": {"cmd": {"type": "string"}}, "required": ["cmd"]}
        out, err = check_args("bash", schema, {"cmd": "pwd", "command": "ls"})
        self.assertIsNone(err)
        self.assertEqual(out["cmd"], "pwd")

    def test_edit_claude_names(self):
        schema = {"type": "object", "properties": {"path": {"type": "string"}, "old": {"type": "string"},
                                                   "new": {"type": "string"}}, "required": ["path", "old", "new"]}
        out, err = check_args("edit", schema, {"file_path": "a.txt", "old_string": "x", "new_string": "y"})
        self.assertIsNone(err)
        self.assertEqual(out, {"path": "a.txt", "old": "x", "new": "y"})


class TestPrecheck(unittest.TestCase):
    def setUp(self):
        from harness.tools import default_registry   # importing harness.tools registers the built-in tools
        self.reg = default_registry

    def test_missing_path_is_an_error_before_approval(self):
        _, err = self.reg.precheck("edit", {"old": "a", "new": "b"})
        self.assertIn("missing required parameter 'path'", err or "")

    def test_command_alias_passes(self):
        out, err = self.reg.precheck("bash", {"command": "ls"})
        self.assertIsNone(err)
        self.assertEqual(out.get("cmd"), "ls")


if __name__ == "__main__":
    unittest.main()
