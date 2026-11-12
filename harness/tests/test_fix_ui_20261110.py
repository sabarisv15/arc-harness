"""2026-11-10 UI round: the bridge joins a finished run's token deltas before sending a chat (audit 2026-11-07 U25)."""
import unittest

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from tests.test_fix_service_20261110 import BRIDGE


@unittest.skipUnless(BRIDGE is not None, "the bridge (bridge/harness_bridge.py with its safety package) is not here")
class CoalesceDeltas(unittest.TestCase):
    def test_joins_consecutive_deltas_and_keeps_order(self):
        ev = [
            {"event": "run.started", "seq": 1, "ts": 10.0},
            {"event": "thinking.delta", "seq": 2, "ts": 11.0, "text": "a"},
            {"event": "thinking.delta", "seq": 3, "ts": 12.0, "text": "b"},
            {"event": "thinking.delta", "seq": 4, "ts": 15.0, "text": "c"},
            {"event": "answer.delta", "seq": 5, "ts": 16.0, "text": "Hel"},
            {"event": "answer.delta", "seq": 6, "ts": 17.0, "text": "lo"},
            {"event": "answer.retract", "seq": 7, "ts": 17.5, "text": "lo"},
            {"event": "answer.delta", "seq": 8, "ts": 18.0, "text": "!"},
            {"event": "run.completed", "seq": 9, "ts": 19.0},
        ]
        out = BRIDGE.coalesce_deltas(ev)
        self.assertEqual([e["event"] for e in out],
                         ["run.started", "thinking.delta", "answer.delta", "answer.retract", "answer.delta", "run.completed"])
        think = out[1]
        self.assertEqual((think["text"], think["ts0"], think["ts"], think["seq"]), ("abc", 11.0, 15.0, 4))
        self.assertEqual(out[2]["text"], "Hello")
        self.assertEqual(out[4], ev[7])                      # a single delta is passed through unchanged
        self.assertEqual(ev[1]["text"], "a")                 # the stored events are not modified
        self.assertNotIn("ts0", ev[1])

    def test_no_deltas_is_unchanged(self):
        ev = [{"event": "run.started", "seq": 1}, {"event": "run.completed", "seq": 2}]
        self.assertEqual(BRIDGE.coalesce_deltas(ev), ev)


if __name__ == "__main__":
    unittest.main()
