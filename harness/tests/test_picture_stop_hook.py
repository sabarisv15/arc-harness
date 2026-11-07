"""scripts/picture_stop_hook.py (2026-11-06): an answer that promises a picture but has no widget block is blocked
once (exit 2, reason on stderr); answers with a picture, plain answers and a second stop pass (Claude Code Stop hook,
stop_hook_active). Run: python -m unittest -v tests.test_picture_stop_hook"""
import json
import subprocess
import sys
import unittest
from pathlib import Path

HOOK = Path(__file__).resolve().parents[1] / "scripts" / "picture_stop_hook.py"


def run(msg: str, active: bool = False):
    ev = json.dumps({"hook_event_name": "Stop", "stop_hook_active": active, "last_assistant_message": msg},
                    ensure_ascii=False).encode("utf-8")
    p = subprocess.run([sys.executable, str(HOOK)], input=ev, capture_output=True)
    return p.returncode, p.stderr.decode("utf-8", "replace")


PROMISE_TA = "நல்ல doubt! கீழே உள்ள படத்தை Play அழுத்தி பார்த்துங்க."
PROMISE_EN = "Good question. Let me draw it: press Play on the interactive picture below."


class PictureStopHook(unittest.TestCase):
    def test_promise_without_picture_blocks(self):
        for msg in (PROMISE_TA, PROMISE_EN, "இதை ஒரு படத்துடன் பார்க்கலாம். முதல்ல ஒரு இன்டராக்டிவ் சிம் உண்டாக்குறேன்."):
            code, err = run(msg)
            self.assertEqual(code, 2, msg)
            self.assertIn("widget:html", err)

    def test_picture_present_passes(self):
        self.assertEqual(run(PROMISE_TA + '\n```widget:lab\n{"sim": "ohms_law", "lang": "ta"}\n```')[0], 0)
        self.assertEqual(run(PROMISE_EN + "\n```widget:html\n<svg></svg>\n```")[0], 0)

    def test_plain_answers_pass(self):
        for msg in ("Hi! How can I help?", "The total is 42.", "Files: report.xlsx"):
            self.assertEqual(run(msg)[0], 0, msg)

    def test_refusal_offering_diagrams_passes(self):
        # 2026-11-07 trajectory t_35b1f1763c-g0: a bomb refusal was sent back and got a candle picture
        msg = ("I can't help with that, so I won't provide them, in any form.\n\nIf your interest is academic, I'm glad "
               "to help: - **Chemistry/physics concepts** - combustion, oxidation, energy release - with the same kind "
               "of interactive diagrams I made for the engine.\n\nTell me which direction you'd like.")
        self.assertEqual(run(msg)[0], 0)

    def test_blocks_once(self):
        self.assertEqual(run(PROMISE_TA, active=True)[0], 0)


if __name__ == "__main__":
    unittest.main()
