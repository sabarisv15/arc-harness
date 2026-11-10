"""2026-11-10 (t_b81d2fd2d6, GATE EC 2025 Q.8 "q8 answer"): one MCQ took 87 steps, 60 bash runs and 61 approval
cards. Three fixes:
  1. SolveCap: once neet-solver is loaded in the main chat, bash runs are capped at budget.max_solve_runs (the
     skill's own rule: one compute call, at most 2 fix rounds; guardrail per ENG1-07-24 / ENG1-07-17).
  2. The attachment line no longer says "0 figures" for pages read from the text layer only (BUILD-25-04, -07).
  3. command_keys: heredoc bodies are not parsed as shell words, and a quoted ">" or "<" is not a redirect
     (Claude Code rules match heredoc forms, LOG-01-D003), so the "always" button is offered.
Run: python -m unittest tests.test_fix_solve_20261110"""
import unittest

from tests import test_harness  # noqa: F401  (sets the test environment)
from harness import prompts
from harness.hooks import Hooks, HookState
from harness.ingest import Ingestor
from harness.orchestrator import _strip_heredocs, command_keys


def _solver_loaded(h: Hooks) -> None:
    h.after_tool("load_skill", {"name": "neet-solver"}, "<skill_content name=\"neet-solver\">...")


class TestSolveCap(unittest.TestCase):
    def test_cap_after_three_runs(self):
        h = Hooks(HookState("standard"))
        h.on_user_message("q8 answer", had_prior_answer=False)
        _solver_loaded(h)
        ivs = [h.before_tool("bash") for _ in range(4)]
        self.assertEqual(ivs[:3], [None, None, None])
        self.assertEqual((ivs[3].name, ivs[3].control), ("solve_cap", "finalize"))
        self.assertIn("3 commands", ivs[3].note)

    def test_other_tools_do_not_count(self):
        h = Hooks(HookState("standard"))
        _solver_loaded(h)
        for t in ("write", "view_pages", "read", "grep", "web_fetch"):
            for _ in range(5):
                self.assertIsNone(h.before_tool(t))
        self.assertEqual(h.s.solve_runs, 0)

    def test_not_active_without_the_skill(self):
        h = Hooks(HookState("standard"))
        h.after_tool("load_skill", {"name": "chart"}, "<skill_content name=\"chart\">...")
        self.assertEqual([h.before_tool("bash") for _ in range(8)], [None] * 8)

    def test_failed_skill_load_does_not_arm(self):
        h = Hooks(HookState("standard"))
        h.after_tool("load_skill", {"name": "neet-solver"}, "[error] no such skill")
        self.assertFalse(h.s.solve_active)

    def test_subagent_is_not_capped(self):
        # a whole-paper section solves many questions in one subagent
        h = Hooks(HookState("standard"))
        h.s.root = False
        _solver_loaded(h)
        self.assertEqual([h.before_tool("bash") for _ in range(8)], [None] * 8)

    def test_next_message_resets(self):
        h = Hooks(HookState("standard"))
        _solver_loaded(h)
        for _ in range(3):
            h.before_tool("bash")
        h.on_user_message("now make a chart of my marks", had_prior_answer=True)
        self.assertFalse(h.s.solve_active)
        self.assertEqual([h.before_tool("bash") for _ in range(6)], [None] * 6)

    def test_dispute_keeps_its_own_cap(self):
        h = Hooks(HookState("standard"))
        h.on_user_message("that's wrong, the answer is 3", had_prior_answer=True)
        _solver_loaded(h)
        ivs = [h.before_tool("bash") for _ in range(3)]
        self.assertEqual((ivs[0], ivs[1], ivs[2].name), (None, None, "verify_cap"))

    def test_note_states_the_count_only(self):
        n = prompts.SOLVE_CAP_NOTE.format(n=3)
        self.assertIn("Finalize now", n)
        self.assertIn("remaining doubt", n)
        self.assertNotIn("consistent", n)


class TestFigureLine(unittest.TestCase):
    def _m(self, route, figures=0):
        return {"file": "EC2025.pdf", "hash": "h1", "pages": len(route), "chars": 100, "route": route,
                "figures": figures, "source": "EC2025.pdf"}

    def test_text_layer_pages_say_not_checked(self):
        s = Ingestor(llm=None).manifest_summary(self._m(["text"] * 3))
        self.assertNotIn("0 figures", s)
        self.assertIn("figures not checked", s)
        self.assertIn("look at its page with view_pages before solving", s)

    def test_all_transcribed_keeps_the_count(self):
        s = Ingestor(llm=None).manifest_summary(self._m(["vlm", "vlm"], figures=2))
        self.assertIn("2 figures.", s)
        self.assertNotIn("not checked", s)

    def test_mixed_names_both(self):
        s = Ingestor(llm=None).manifest_summary(self._m(["text", "vlm"], figures=1))
        self.assertIn("1 figures on the 1 image-transcribed pages; figures on the other pages not checked", s)


class TestAlwaysKeys(unittest.TestCase):
    def test_quoted_arrow_is_not_a_redirect(self):
        self.assertEqual(command_keys("python3 -c \"print('-> out', 1 < 2)\""), ["bash:python3"])
        self.assertEqual(command_keys('python3 -c "print(1<<2)"'), ["bash:python3"])

    def test_real_redirects_stay_keyless(self):
        for cmd in ("echo hi > out.txt", "echo hi >out.txt", "python3 < in.txt",
                    "python3 -c \"print('-> a')\" > f", "python3 <<< 'print(1)'"):
            self.assertEqual(command_keys(cmd), [], cmd)
        self.assertEqual(command_keys("python3 x.py 2>/dev/null"), ["bash:python3"])
        self.assertEqual(command_keys("python3 x.py 2>&1"), ["bash:python3"])

    def test_quoted_heredoc_gets_a_key(self):
        self.assertEqual(command_keys("python3 << 'PYEOF'\nx = {1: 2}\nif a < b > c: print(x)\nPYEOF"),
                         ["bash:python3"])
        self.assertEqual(command_keys("python3 <<-'E'\n\tprint(1)\n\tE"), ["bash:python3"])
        self.assertEqual(command_keys("cd \"/c/x\" && python3 - <<'EOF'\nprint(1)\nEOF"), ["bash:cd", "bash:python3"])

    def test_heredoc_does_not_hide_later_commands(self):
        self.assertEqual(command_keys("python3 << 'A'\nprint(1)\nA\nrm -rf /"), ["bash:python3", "bash:rm"])

    def test_unquoted_heredoc_substitution_stays_keyless(self):
        self.assertEqual(command_keys("cat << EOF\n$(rm -rf x)\nEOF"), [])
        self.assertEqual(command_keys("cat << EOF\n`rm -rf x`\nEOF"), [])
        self.assertEqual(command_keys("cat << 'EOF'\n$(rm -rf x)\nEOF"), ["bash:cat"])

    def test_unclosed_heredoc_and_shells_stay_keyless(self):
        self.assertIsNone(_strip_heredocs("python3 << EOF\nprint(1)\n"))
        self.assertEqual(command_keys("python3 << EOF\nprint(1)\n"), [])
        self.assertEqual(command_keys("bash << EOF\necho\nEOF"), [])


if __name__ == "__main__":
    unittest.main()
