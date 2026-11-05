"""2026-10-30: a 180-question paper was answered in one step with ~36-85 thinking tokens a question, no subagents
(t_0545cf3cc3: 108/179), against 154/179 when the sections went to subagents. Anthropic's multi-agent rules (ENG1-07-17
scale to complexity, ENG1-07-22 parallel subagents) and prompt chaining (ENG1-01-12/13) are now in the prompt, the
run_subagent description and the neet-solver skill.
Run: python -m unittest tests.test_fix_scale_to_task"""
import unittest
from pathlib import Path

from tests import test_harness  # noqa: F401  (sets the test environment)
from harness import prompts
from harness.tools import default_registry
import harness.subagents  # noqa: F401  (registers run_subagent)

ROOT = Path(__file__).resolve().parents[1]


class TestScaleToTask(unittest.TestCase):
    def test_system_prompt_splits_many_part_tasks(self):
        self.assertIn("Scale the work to the task", prompts.SYSTEM)
        self.assertIn("give each part to run_subagent (2 to 4 parts, called in the same turn", prompts.SYSTEM)
        self.assertIn("(answer every\n   question of an exam paper", prompts.SYSTEM)          # the 180-question paper
        # 2026-11-01 (E-waste register, 38 scans): a question about one document is one part (ENG1-07-17: a simple
        # fact = 1 agent); 3 of 7 runs had split the pages across subagents that copied every row (11+ min)
        self.assertIn("however many\n   pages it has, is one part", prompts.SYSTEM)
        self.assertIn("Never answer many parts at once from pages you read earlier", prompts.SYSTEM)

    def test_parallel_rule_names_subagents(self):
        self.assertIn("run_subagent calls made together run at the same time", prompts.PARALLEL_TOOLS_RULE)

    def test_subagent_description_scales_instead_of_discouraging(self):
        d = default_registry.get("run_subagent").description
        self.assertIn("one subagent per part, all called in the same turn", d)
        self.assertNotIn("costs many model calls", d)
        self.assertNotIn("ENG1", d)                                  # rule ids stay in code comments

    def test_neet_skill_has_the_section_workflow(self):
        s = (ROOT / "skills" / "neet-solver" / "SKILL.md").read_text(encoding="utf-8")
        self.assertIn("## A whole paper or many questions", s)
        self.assertIn("do not read answer keys or other answer files", s)
        self.assertIn("every question number appears exactly\n  once", s)
        self.assertIn("whole paper with options", s.split("---")[1])          # in the trigger description


if __name__ == "__main__":
    unittest.main()
