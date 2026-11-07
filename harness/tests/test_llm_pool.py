"""harness/llm.py connection pool (2026-11-06): requests reuse kept-alive connections (Anthropic SDK / httpx practice),
a pooled connection the server closed is replaced without an error, parallel calls get their own connections, an
aborted stream is never pooled, and /v1/models is asked once per process. Local HTTP/1.1 server, no model needed.
Run: python -m unittest -v tests.test_llm_pool"""
import json
import threading
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from tests import test_harness as th          # noqa: F401  (sets the test environment)
from harness import llm as L

STATE = {"conns": 0, "models": 0, "delay": 0.0}
LOCK = threading.Lock()


class H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"             # keep-alive, like vLLM (uvicorn)

    def setup(self):
        super().setup()
        with LOCK:
            STATE["conns"] += 1

    def log_message(self, *a):
        pass

    def _json(self, obj):
        b = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self):
        with LOCK:
            STATE["models"] += 1
        self._json({"data": [{"id": "m", "max_model_len": 4242}]})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if STATE["delay"]:
            time.sleep(STATE["delay"])
        if not body.get("stream"):
            self._json({"choices": [{"message": {"content": "ok"}, "finish_reason": "stop"}],
                        "usage": {"prompt_tokens": 3, "completion_tokens": 1}})
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()
        n = int(body.get("max_tokens") or 3)
        for i in range(n):
            ev = b"data: " + json.dumps({"choices": [{"delta": {"content": f"t{i}"}}]}).encode() + b"\n\n"
            self.wfile.write(b"%x\r\n%s\r\n" % (len(ev), ev))
            self.wfile.flush()
        end = b"data: " + json.dumps({"choices": [{"delta": {}, "finish_reason": "stop"}]}).encode() + b"\n\ndata: [DONE]\n\n"
        self.wfile.write(b"%x\r\n%s\r\n0\r\n\r\n" % (len(end), end))


class Pool(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        cls.srv.daemon_threads = True
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()
        cls.url = f"http://127.0.0.1:{cls.srv.server_address[1]}/v1"

    @classmethod
    def tearDownClass(cls):
        L._close_pool()
        cls.srv.shutdown()

    def setUp(self):
        L._close_pool()
        L._window_cache.clear()
        STATE.update(conns=0, models=0, delay=0.0)

    def client(self):
        return L.VLLMClient(base_url=self.url, model="m", api_key="k", timeout_s=30)

    def msgs(self):
        return [{"role": "user", "content": "hi"}]

    def test_sequential_calls_reuse_one_connection(self):
        c = self.client()
        for _ in range(3):
            self.assertEqual(c.chat_sync(self.msgs(), max_tokens=300).content, "ok")
        self.assertEqual(STATE["conns"], 1)

    def test_full_stream_is_pooled(self):
        c = self.client()
        for _ in range(2):
            evs = list(c.stream_sync(self.msgs(), max_tokens=300))
            self.assertEqual(evs[-1]["result"].content, "".join(f"t{i}" for i in range(300)))
        self.assertEqual(STATE["conns"], 1)

    def test_aborted_stream_is_not_pooled(self):
        c = self.client()
        stop = {"n": 0}

        def should_stop():
            stop["n"] += 1
            return stop["n"] > 1
        list(c.stream_sync(self.msgs(), should_stop=should_stop, max_tokens=300))
        self.assertEqual(c.chat_sync(self.msgs(), max_tokens=300).content, "ok")
        self.assertEqual(STATE["conns"], 2)          # the half-read connection was closed, not reused

    def test_server_closed_idle_connection_is_replaced(self):
        c = self.client()
        c.chat_sync(self.msgs(), max_tokens=300)
        with L._pool_lock:                            # the peer (IAP tunnel, server restart) drops the idle socket
            for conns in L._pool.values():
                for k in conns:
                    k.sock.shutdown(2)
        self.assertEqual(c.chat_sync(self.msgs(), max_tokens=300).content, "ok")
        self.assertEqual(STATE["conns"], 2)

    def test_parallel_calls_get_own_connections_then_reuse(self):
        STATE["delay"] = 0.3
        c = self.client()
        with ThreadPoolExecutor(5) as ex:
            outs = list(ex.map(lambda _: c.chat_sync(self.msgs(), max_tokens=300).content, range(5)))
        self.assertEqual(outs, ["ok"] * 5)
        self.assertEqual(STATE["conns"], 5)
        with ThreadPoolExecutor(5) as ex:
            list(ex.map(lambda _: c.chat_sync(self.msgs(), max_tokens=300).content, range(5)))
        self.assertEqual(STATE["conns"], 5)          # second round: all five from the pool

    def test_context_window_asked_once_per_process(self):
        for _ in range(3):                            # a new VLLMClient per chat, like api.py
            self.assertEqual(self.client().context_window(), 4242)
        self.assertEqual(STATE["models"], 1)
        self.assertEqual(STATE["conns"], 1)


if __name__ == "__main__":
    unittest.main()
