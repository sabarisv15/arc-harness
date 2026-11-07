"""2026-11-04 T7 fixes (bugs reproduced from the T7 Gemini/Haiku trajectories).
2026-11-07: rewritten as unittest cases (the bare pytest functions were never collected by the unittest runner)."""
import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness.llm import VLLMClient
from harness.orchestrator import open_todo_note
from harness.tools import docs, fs


class T7Fixes(unittest.TestCase):
    def test_read_pages_accepts_bracketed_string(self):
        # t7haikut55f79: read(pages="[1, 2, 3, 4]") -> "invalid literal for int() with base 10: '[1'"
        self.assertEqual(fs._parse_pages("[1, 2, 3, 4]"), [1, 2, 3, 4])
        self.assertEqual(fs._parse_pages("[27-29]"), [27, 28, 29])
        self.assertEqual(fs._parse_pages([1, 3]), [1, 3])

    def test_view_pages_accepts_bracketed_string(self):
        self.assertEqual(docs._parse_pages("[3, 5]"), [3, 5])
        self.assertEqual(docs._parse_pages("1-3, 8"), [1, 2, 3, 8])

    def test_open_todo_note_asks_not_to_repeat_the_report(self):
        note = open_todo_note([{"content": "Build xlsx", "status": "pending"}], "Here is the full report.")
        self.assertIn("Build xlsx", note)
        self.assertIn("do not repeat", note)

    def test_context_window_reads_max_input_tokens(self):
        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def do_GET(self):
                body = json.dumps({"data": [{"id": "claude-x", "max_input_tokens": 1000000}]}).encode()
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        srv = HTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            c = VLLMClient(base_url=f"http://127.0.0.1:{srv.server_port}/v1", model="claude-x", api_key="x")
            self.assertEqual(c.context_window(), 1000000)
        finally:
            srv.shutdown()


if __name__ == "__main__":
    unittest.main()
