"""Fixes from the 2026-11-03 TB / WorkBuddy / JobBench diagnosis (docs/21-benchmark-diagnosis.md in the arcnave repo):
the budget note shows only what stops the run, a foreground bash wait never outlasts the time limit, a budget stop
leaves one write/edit step, a reply that announces a tool action without a call is asked again (CC1-21-5), and httpx is
a declared dependency of web_fetch."""
import asyncio
import pathlib
import time
import unittest

from harness import prompts
from harness.config import settings
from harness.hooks import Hooks, HookState
from harness.orchestrator import ANNOUNCE_RETRY_MAX, announces_action

ROOT = pathlib.Path(__file__).resolve().parent.parent


class TestBudgetNoteBasis(unittest.TestCase):
    def test_soft_note_ignores_tokens(self):
        b = settings().budget
        st = HookState("standard")
        st.soft = True
        st.tokens = int(b.max_total_tokens * 0.6)          # tokens at 60 %, steps and time near 0
        notes = [Hooks(st).before_step() for _ in range(3)]
        self.assertFalse(any(n is not None and n.name == "budget_note" for n in notes))

    def test_soft_note_names_only_steps_and_time(self):
        st = HookState("standard")
        st.soft = True
        st.steps = int(st.max_steps * 0.55)
        iv = Hooks(st).before_step()
        self.assertEqual(iv.name, "budget_note")
        self.assertIn("(steps / time,", iv.note)
        self.assertNotIn("tokens", iv.note)

    def test_hard_mode_note_keeps_tokens(self):
        st = HookState("standard")
        st.steps = int(st.max_steps * 0.55)
        iv = Hooks(st).before_step()
        self.assertIn("steps / time / tokens", iv.note)


class TestAnnounce(unittest.TestCase):
    def test_announcements_from_the_logs(self):
        for t in ("Now let me run the complete numerical analysis.",          # JB mech-eng-tech t1 r2
                  "Patching the last engine fixes and saving a summary file",  # JB bookkeeping t2 r1
                  "Now generating the compliance audit CSV.",                  # JB web_admin t1 r3
                  "Next, I'll write the summary sheet:"):
            self.assertTrue(announces_action(t), t)

    def test_final_answers_are_not_announcements(self):
        for t in ("Done. Saved report.xlsx. Let me know if you want changes.",
                  "Testing complete: all 12 tests passed.",
                  "Hi! How can I help?",
                  "The answer is 42. I will be happy to explain more.",
                  "Results:\n- total 5\n- rows 7"):
            self.assertFalse(announces_action(t), t)

    def test_cap_matches_claude_code(self):
        self.assertEqual(ANNOUNCE_RETRY_MAX, 2)


class TestOpenTodos(unittest.TestCase):
    """BUILD-36-30: open task-list items at a text-only end get one note naming them, unless a blocker is stated."""
    todos = [{"content": "Write summary sheet", "status": "completed"},
             {"content": "Build audit CSV", "status": "in_progress"},
             {"content": "Write memo", "status": "pending"}]

    def test_open_items_are_named(self):
        from harness.orchestrator import open_todo_note
        n = open_todo_note(self.todos, "The summary sheet is ready in output/summary.xlsx.")
        self.assertIn("Build audit CSV; Write memo", n)
        self.assertNotIn("Write summary sheet", n)

    def test_blocker_or_question_passes(self):
        from harness.orchestrator import open_todo_note
        self.assertIsNone(open_todo_note(self.todos, "I cannot build the CSV: the ledger file is missing."))
        self.assertIsNone(open_todo_note(self.todos, "Which currency should the memo use?"))

    def test_finished_list_passes(self):
        from harness.orchestrator import open_todo_note, OPEN_TODO_MAX
        done = [dict(t, status="completed") for t in self.todos]
        self.assertIsNone(open_todo_note(done, "All done."))
        self.assertEqual(OPEN_TODO_MAX, 2)


class TestPersistenceLine(unittest.TestCase):
    def test_system_prompt_says_not_to_stop_early(self):
        """BUILD-34-38: in a harness that clears context, tell the model not to stop early over context or budget."""
        self.assertIn("do not wrap up early out of concern for context or budget", prompts.SYSTEM
                      if hasattr(prompts, "SYSTEM") else open(prompts.__file__, encoding="utf-8").read())


class TestBashWaitCap(unittest.TestCase):
    def test_foreground_timeout_stops_at_the_deadline(self):
        from harness.tools import shell

        class SB:
            supports_background = False
            seen = None

            def run(self, cmd, timeout_s):
                SB.seen = timeout_s
                from types import SimpleNamespace
                return SimpleNamespace(stdout="", stderr="", exit_code=0, timed_out=False, duration_s=0.0)

        class Ctx:
            sandbox = SB()
            extra = {"wall_deadline": time.time() + 30}

        fn = getattr(shell.bash, "__wrapped__", None) or getattr(shell.bash, "fn", None) or shell.bash
        asyncio.run(fn(Ctx(), cmd="sleep 500", timeout_s=600))
        self.assertLessEqual(SB.seen, 30)


class TestBudgetStopNote(unittest.TestCase):
    def test_stop_note_offers_one_save(self):
        self.assertIn("Only write and edit remain", prompts.BUDGET_STOP_NOTE)
        self.assertIn("Do not describe steps you still plan to take", prompts.BUDGET_STOP_NOTE)


class TestHttpxDeclared(unittest.TestCase):
    def test_dependency_lists_name_httpx(self):
        self.assertIn("httpx", (ROOT / "pyproject.toml").read_text(encoding="utf-8"))
        self.assertIn("httpx", (ROOT / "requirements.txt").read_text(encoding="utf-8"))
        # 2026-11-07: the installer and the image install requirements.txt (which names httpx) instead of a second list
        self.assertIn("requirements.txt", (ROOT / "install.sh").read_text(encoding="utf-8"))
        self.assertIn("requirements.txt", (ROOT / "Dockerfile").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
