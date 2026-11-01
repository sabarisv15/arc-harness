"""2026-10-30 (t_1997dc474b): one dispute ("but answer is 3") kept the re-check cap on for the rest of the chat, so
later bash calls forced "Finalize now", and the cap note claimed "all consistent" without reading the checks.
Run: python -m unittest tests.test_fix_pushback_reset"""
import unittest

from tests import test_harness  # noqa: F401  (sets the test environment)
from harness import prompts
from harness.hooks import Hooks, HookState


class TestPushbackReset(unittest.TestCase):
    def test_next_message_ends_the_dispute(self):
        h = Hooks(HookState("standard"))
        self.assertIsNotNone(h.on_user_message("but answer is 3", had_prior_answer=True))
        self.assertIsNone(h.before_tool("bash"))                        # one re-check counted
        self.assertIsNone(h.on_user_message("solve from 1 to 180", had_prior_answer=True))
        self.assertFalse(h.s.pushback_active)
        self.assertEqual([h.before_tool("bash") for _ in range(6)], [None] * 6)   # ordinary work is not capped

    def test_a_new_dispute_starts_its_own_count(self):
        h = Hooks(HookState("standard"))
        h.on_user_message("that's wrong, the answer is 3", had_prior_answer=True)
        h.before_tool("bash"); h.before_tool("bash")
        h.on_user_message("wrong again, the answer is 1", had_prior_answer=True)
        ivs = [h.before_tool("bash") for _ in range(3)]
        self.assertEqual((ivs[0], ivs[1], ivs[2].name), (None, None, "verify_cap"))

    def test_cap_note_does_not_claim_consistency(self):
        self.assertNotIn("consistent", prompts.VERIFY_CAP_NOTE.replace("disagree", ""))
        self.assertIn("If a check failed or two checks disagree, say so", prompts.VERIFY_CAP_NOTE)
        self.assertIn("Finalize now", prompts.VERIFY_CAP_NOTE)       # the mock server and the hook key on this


if __name__ == "__main__":
    unittest.main()
