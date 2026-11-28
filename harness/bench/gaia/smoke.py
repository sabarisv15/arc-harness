"""Cheap-bug check before the GAIA pilot (owner rule: grep smoke trajectories for tool errors and setup problems, not
just rewards). 1) the settings the run depends on; 2) one live harness turn per tool, Web on, through the real API;
3) every trajectory grepped for tool errors / blocked / missing deps.
usage: python smoke.py HARNESS_DATA_DIR [port]"""
import http.client, json, re, sys, time, uuid
from pathlib import Path

sys.path.insert(0, str(Path.home() / "arcnave" / "harness"))
from harness.config import settings  # noqa: E402

HD = Path(sys.argv[1]); PORT = int(sys.argv[2]) if len(sys.argv) > 2 else 8900
s = settings()
print("== settings")
checks = {
    "llm.model": s.llm.model, "llm.base_url": s.llm.base_url, "sandbox.backend": s.sandbox.backend,
    "sandbox.network": s.sandbox.network, "sandbox.web_domains": s.sandbox.web_domains,
    "offline_mode": getattr(s, "offline_mode", None), "web.fetch_enabled": s.web.fetch_enabled,
    "web.search_url": s.web.search_url, "browser.python": s.browser.python,
    "browser.allowed_domains": s.browser.allowed_domains, "budget.max_total_tokens": s.budget.max_total_tokens,
}
for k, v in checks.items():
    print(f"  {k}: {v}")
bad = []
if s.sandbox.backend != "bwrap": bad.append("sandbox not bwrap")
if not s.sandbox.network: bad.append("sandbox.network off: Web on would do nothing")
if getattr(s, "offline_mode", False): bad.append("offline_mode on")
if not s.web.fetch_enabled: bad.append("web_fetch off")
if not s.web.search_url: bad.append("no web_search")
if not Path(s.browser.python).exists(): bad.append("browser python missing")
print("  settings problems:", bad or "none")

PROBES = {
    "search": "Use web_search to find who won the 2022 FIFA World Cup final, then answer in one line.",
    "fetch": "Use web_fetch to read https://en.wikipedia.org/wiki/Python_(programming_language) and tell me the year "
             "Python first appeared.",
    "bash_net": "In bash, run: curl -sI https://pypi.org | head -1   and tell me the status line.",
    "python_libs": "In bash, run python3 -c \"import pandas, openpyxl, docx, pptx, matplotlib, PIL; print('libs ok')\" "
                   "and report the output.",
    "check_page": "Write /work/p.html with a heading 'Hello GAIA' and open it with check_page; tell me what you see.",
    "xlsx": "Make /work/t.xlsx with a column of 1..5 using python, then read it back and give the sum.",
    "audio": "In bash, run: ffmpeg -version | head -1   and report it.",
}


def ask(name, text):
    sid = "smoke_" + name + "_" + uuid.uuid4().hex[:4]
    body = {"model": "arcnave", "stream": True, "session_id": sid, "workspace": sid, "effort": "standard", "web": True,
            "memory": False, "messages": [{"role": "user", "content": text}]}
    c = http.client.HTTPConnection("127.0.0.1", PORT, timeout=600)
    c.request("POST", "/v1/chat/completions", body=json.dumps(body).encode(),
              headers={"Content-Type": "application/json", "Authorization": "Bearer gaia", "X-User": "owner"})
    r = c.getresponse(); out = []; buf = b""
    while True:
        ch = r.read1(65536)
        if not ch: break
        buf += ch
        while b"\n" in buf:
            line, buf = buf.split(b"\n", 1); x = line.strip()
            if x.startswith(b"data:") and x[5:].strip() != b"[DONE]":
                try: ev = json.loads(x[5:])
                except Exception: continue
                for cc in ev.get("choices") or []:
                    if (cc.get("delta") or {}).get("content"): out.append(cc["delta"]["content"])
    return sid, r.status, "".join(out)


ERR = re.compile(r"(error|denied|blocked|refused|not found|no module|timed out|timeout|traceback|unavailable|"
                 r"no httpx|cannot|failed)", re.I)
print("\n== live probes (Web on)")
for name, text in PROBES.items():
    t0 = time.time(); sid, st, ans = ask(name, text)
    tr = HD / "trajectories" / f"{sid}.jsonl"
    tools, errs = [], []
    if tr.exists():
        for l in tr.read_text(encoding="utf-8").splitlines():
            e = json.loads(l)
            if e.get("kind") == "tool":
                nm = e.get("name") or e.get("tool"); tools.append(nm)
                res = str(e.get("result") or e.get("content") or "")
                if e.get("blocked") or (e.get("exit") not in (None, 0)) or ERR.search(res[:400]):
                    errs.append(f"{nm}: exit={e.get('exit')} blocked={e.get('blocked')} :: {res[:160]!r}")
    print(f"- {name}: {round(time.time()-t0)}s status {st} tools {tools}\n    answer: {ans.strip()[-160:]!r}")
    for x in errs: print("    !!", x)
