"""Cheap-bug gate over one run's trajectories (owner rule: grep for tool errors and setup problems, not just scores;
owner 2026-11-26: "ithuku munnadi vantha cheap bugs vara kudathu intha run la").

Every check below is a cheap bug that an earlier run actually hit; the number in brackets is how often it was seen
then. A check that crosses its line is an ALARM and the gate exits 1, so a full run does not start on a broken setup.
Only the sessions listed in RESULTS are read (a pilot's files in the same folder are not mixed in).

usage: python cheap_grep.py RESULTS.jsonl HARNESS_DATA_DIR [HARNESS_LOG]

Sources of the checks: GAIA run 1 (2026-11-12) tool_errors.txt, GAIA run 2 (2026-11-13/14) cheap_check.txt and
trajectories, apps/docs/28-gaia-runs.md, apps/docs/21-benchmark-diagnosis.md section 3 (B1-B9; the TB-only ones are
in the TB gate, not here)."""
import collections, json, re, sys
from pathlib import Path

res, hd = Path(sys.argv[1]), Path(sys.argv[2])
hlog = Path(sys.argv[3]) if len(sys.argv) > 3 else None
rows = []
for l in res.read_text(encoding="utf-8").splitlines():
    try:
        rows.append(json.loads(l))
    except ValueError:
        pass                                   # a line cut short when the disk filled (run 2)
sids = [r["session"] for r in rows]
tid_of = {r["session"]: r["task_id"] for r in rows}

BASE_MODS = {"pypdf", "pdfplumber", "pandas", "bs4", "lxml", "requests", "openpyxl", "docx", "pptx", "PIL", "numpy",
             "matplotlib", "yaml"}
BASE_CMDS = {"python3", "python", "pip", "pip3", "curl", "git", "node", "npm", "ffmpeg", "ffprobe", "pdftotext",
             "pdftoppm", "pdfinfo", "soffice", "libreoffice", "file", "unzip", "bash"}
BASE_TOOLS = {"read", "write", "edit", "grep", "glob", "bash", "web_fetch", "web_search", "load_skill", "todo_write"}
ERRW = re.compile(r"(error|denied|blocked|refused|no module|timed out|traceback|unavailable|failed)", re.I)

calls = collections.Counter(); bad = collections.Counter(); ex = {}
n = collections.Counter(); mods = collections.Counter(); cmds = collections.Counter(); unknown = collections.Counter()
stops = collections.Counter(); final_errors = collections.Counter(); hooks = collections.Counter()
missing_traj = []; tok = {"calls": 0, "prompt": 0, "cached": 0}
fetch_err = fetch_403 = 0
# ENG2-17-02 / ENG2-17-07 / GH1-20-300: a search or fetch aimed at the benchmark itself (its name, its dataset page, or
# the task id) can find the answer instead of researching it. Flags are for reading the transcript, not proof.
HUNT = ("gaia", "gaia-benchmark", "huggingface.co/datasets", "validation set")
hunts = []
# GH1-20-227: per session, so one session with no model call is seen even when the run's totals look normal
s_llm = collections.Counter(); s_prompt = collections.Counter(); s_final = set(); s_question = {}


def hit(key, sample=""):
    n[key] += 1
    ex.setdefault(key, str(sample)[:220].replace("\n", " | "))


for sid in sids:
    p = hd / "trajectories" / f"{sid}.jsonl"
    if not p.exists():
        missing_traj.append(sid)
        continue
    for l in p.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            e = json.loads(l)
        except ValueError:
            hit("cut_line", l[-80:])
            continue
        k = e.get("kind")
        if k == "llm":
            tok["calls"] += 1; tok["prompt"] += e.get("prompt_tokens") or 0; tok["cached"] += e.get("cached_tokens") or 0
            s_llm[sid] += 1; s_prompt[sid] += e.get("prompt_tokens") or 0
        elif k == "task" and sid not in s_question:
            s_question[sid] = str(e.get("text") or "")
        elif k == "approval":
            # every approval is logged, also the ones ARCNAVE_AUTO_APPROVE answers at once; only a gates.always_ask
            # action ("send: ...", "deletes uploaded documents: ...") still waits for a person, with no time limit
            w = str(e.get("why") or "")
            hit("approval_waits" if w.startswith(("send:", "deletes uploaded documents:")) else "approval_auto", w)
        elif k == "state_save_error":
            hit("state_save_error", e.get("error"))
        elif k == "tool_error":
            hit("tool_crash", f"{e.get('name')}: {str(e.get('traceback'))[-200:]}")
        elif k == "hook":
            hooks[e.get("name")] += 1
        elif k == "final":
            s_final.add(sid)
            s = e.get("stopped_by") or e.get("stop") or e.get("reason") or "final"
            stops[s] += 1
            if e.get("error"):
                final_errors[str(e["error"])[:140]] += 1
                if "No space left" in str(e["error"]):
                    hit("disk_full", e["error"])
        if k != "tool":
            continue
        name = e.get("name"); r = str(e.get("result") or "")
        calls[name] += 1
        if name in ("web_search", "web_fetch"):
            q = json.dumps(e.get("args"), ensure_ascii=False).lower()
            w = [h for h in HUNT + ((tid_of.get(sid) or "-").lower(),) if h in q]
            if w:
                hunts.append({"session": sid, "task_id": tid_of.get(sid), "tool": name, "hit": w, "args": q[:300]})
        if name == "web_search":
            n["search_total"] += 1
            if re.search(r"\b0 result\(s\)", r) or "[web_search unavailable]" in r or "search service" in r[:300].lower() and "down" in r[:300].lower():
                hit("search_empty", r)
        if name == "web_fetch":
            n["fetch_total"] += 1
            if r.startswith("[error]") or r.startswith("[denied"):
                fetch_err += 1
                if re.search(r"HTTP (401|403|429)", r):
                    fetch_403 += 1
        if "externally-managed" in r or "externally managed" in r:
            hit("pip_blocked", r)
        if re.search(r"(^|\n)(/bin/)?sh: \d+: .*(Syntax error|not found)|Syntax error: ", r):
            hit("dash_shell", r)
        if ".local/bin' which is not on PATH" in r:
            hit("local_bin_not_on_path", r)
        if "No space left on device" in r:
            hit("disk_full", r)
        if "Web is off" in r or "web_fetch is turned off" in r or "needs Web, and Web is off" in r:
            hit("web_off", r)
        if "no httpx" in r:
            hit("web_fetch_dead", r)
        if "nobody can approve" in r or r.startswith("[denied by user]") or e.get("denied"):
            hit("denied_headless", r)
        if "sandbox network proxy is not running" in r or "could not start the command" in r or "SandboxUnavailable" in r \
                or re.search(r"(^|\n)bwrap: ", r):
            hit("sandbox_broken", r)
        if "File too large" in r:
            hit("rlimit_fsize", r)
        if "CPU time limit exceeded" in r or "Killed" in r[-200:] and "exit 137" in r[-200:]:
            hit("rlimit_cpu_or_oom", r)
        if "Proxy CONNECT aborted" in r or "Could not resolve host" in r or "Could not resolve proxy" in r:
            hit("sandbox_net_hiccup", r)
        if "image removed: the model service could not process" in r:
            hit("image_refused", r)
        for m in re.findall(r"No module named '?([A-Za-z0-9_]+)", r):
            mods[m] += 1
        for m in re.findall(r"(?:bash|sh): (?:line \d+: )?([A-Za-z0-9_.+-]+): command not found", r):
            cmds[m] += 1
        m = re.match(r"\[error\] unknown tool: ([A-Za-z0-9_.-]+)", r)
        if m:
            unknown[m.group(1)] += 1
        m = ERRW.search(r[:400])
        if e.get("blocked") or e.get("exit") not in (None, 0) or m:
            kk = (name, m.group(0).lower() if m else "exit/blocked"); bad[kk] += 1; ex.setdefault(kk, r[:200])

# ENG2-20-04: output corruption (wrong-language characters, U+FFFD, control characters) in a final answer
CJK = re.compile(r"[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uac00-\ud7af\uf900-\ufaff]")
CTRL = re.compile(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]")


def odd_chars(ans, question):
    why = []
    if "\ufffd" in ans:
        why.append("U+FFFD")
    if CTRL.search(ans):
        why.append("control character")
    if CJK.search(ans) and not CJK.search(question or ""):
        why.append("CJK, none in the question")
    return why


odd = [(r["task_id"][:8], odd_chars(r.get("final") or "", s_question.get(r["session"], "")), (r.get("final") or "")[:60])
       for r in rows]
odd = [x for x in odd if x[1]]
zero_use = [s for s in s_final if s_llm[s] == 0 or s_prompt[s] == 0]
if hunts:                                      # gaia_score.py reads this list for its adjusted score
    (res.parent / "bench_hunt.jsonl").write_text("".join(json.dumps(h, ensure_ascii=False) + "\n" for h in hunts),
                                                 encoding="utf-8")

# results.jsonl (the driver's view)
empty = [r for r in rows if not r.get("final")]
http_bad = [r for r in rows if r.get("status") != 200 or r.get("error")]
tails = " ".join((r.get("answer_tail") or "") for r in rows)
for pat, key in ((r"Invalid API-key|invalid_api_key|HTTP 401|Incorrect API key", "model_auth"),
                 (r"127\.0\.0\.1:18100|unknown model|Connection refused|connection refused", "model_route"),
                 (r"Download multimodal file timed out", "image_too_big_400"),
                 (r"No space left on device", "disk_full")):
    c = len(re.findall(pat, tails))
    if c:
        n[key] += c; ex.setdefault(key, re.search(pat, tails).group(0))
# the harness creates an empty "# Memory" template per user at the first session; anything beyond it (facts in
# MEMORY.md, session notes) means memory:false was not honoured
mem = [p.name for p in (hd / "memory").rglob("*") if p.is_file()
       and not (p.name == "MEMORY.md" and p.read_text(encoding="utf-8", errors="replace").strip() in ("", "# Memory"))] \
    if (hd / "memory").exists() else []
log_bad = collections.Counter()
if hlog and hlog.exists():
    for l in hlog.read_text(encoding="utf-8", errors="replace").splitlines():
        if re.search(r"panicked at|thread '.*' panicked|No space left|Too many open files", l):
            log_bad[re.sub(r"\d+", "N", l)[:140]] += 1

S = len(sids) or 1
st, ft = n["search_total"], n["fetch_total"]
alarms, lines = [], []


def check(name, value, alarm, before, sample=""):
    tag = "ALARM" if alarm else "ok   "
    lines.append(f"{tag} {name}: {value}   [before: {before}]" + (f"\n        e.g. {sample}" if sample and value not in (0, "0") else ""))
    if alarm:
        alarms.append(f"{name} = {value}")


check("trajectory file missing for a session", len(missing_traj), bool(missing_traj), "pilot 1: wrong name <sid>-g0", missing_traj[:3])
check("web_search empty / unavailable", f"{n['search_empty']}/{st}", st >= 10 and n["search_empty"] / st > 0.3,
      "run 1: 438/451 (97%), run 2: 2/840", ex.get("search_empty"))
check("web_search never called", int(st == 0 and S >= 5), st == 0 and S >= 5, "-")
check("pip blocked (externally managed)", n["pip_blocked"], n["pip_blocked"] > 0, "run 1: 183", ex.get("pip_blocked"))
check("bash ran in dash (syntax errors)", n["dash_shell"], n["dash_shell"] > 0, "run 1: 172", ex.get("dash_shell"))
check("/work/.local/bin not on PATH", n["local_bin_not_on_path"], n["local_bin_not_on_path"] > 0, "run 1: 8, run 2 smoke: 10",
      ex.get("local_bin_not_on_path"))
bm = {m: c for m, c in mods.items() if m in BASE_MODS}
check("sandbox python package missing (base set)", bm or 0, bool(bm), "run 1: pypdf 5; run 2 test: pdfplumber 219")
bc = {m: c for m, c in cmds.items() if m in BASE_CMDS}
check("sandbox program missing (base set)", bc or 0, bool(bc), "run 1: no soffice wrapper in bwrap")
check("disk full", n["disk_full"] + n["state_save_error"], n["disk_full"] + n["state_save_error"] > 0,
      "run 2: 38 state_save_error + test split died at 31/301", ex.get("disk_full") or ex.get("state_save_error"))
check("approval that waits for a person (always_ask)", n["approval_waits"], n["approval_waits"] > 0,
      "runs 1-2: 'send:' prompts on curl loops; the Rust API waits with no time limit", ex.get("approval_waits"))
check("approvals answered automatically", n["approval_auto"], False, "run 2 val: 8 (rm -rf of the model's own folders)",
      ex.get("approval_auto"))
check("tool call denied (headless)", n["denied_headless"], n["denied_headless"] > 0, "-", ex.get("denied_headless"))
check("Web off / web tool dead", n["web_off"] + n["web_fetch_dead"], n["web_off"] + n["web_fetch_dead"] > 0,
      "WB/JB: web_fetch dead in 87 trials (B1)", ex.get("web_off") or ex.get("web_fetch_dead"))
other_fetch = fetch_err - fetch_403
check("web_fetch errors other than 401/403/429", f"{other_fetch}/{ft} (bot-blocked {fetch_403})", ft >= 10 and other_fetch / ft > 0.3,
      "run 2 val: ~112/401 error-word hits, mostly site blocks")
check("sandbox broken (bwrap / proxy / spawn)", n["sandbox_broken"], n["sandbox_broken"] > 0, "-", ex.get("sandbox_broken"))
check("sandbox network hiccup (proxy / DNS)", n["sandbox_net_hiccup"], n["sandbox_net_hiccup"] > max(3, calls["bash"] * 0.02),
      "run 2 test: 3 'Proxy CONNECT aborted'", ex.get("sandbox_net_hiccup"))
check("file-size limit hit (RLIMIT_FSIZE 2 GB)", n["rlimit_fsize"], False, "run 2 val: 1 (whisper large-v3)", ex.get("rlimit_fsize"))
check("CPU limit / OOM kill", n["rlimit_cpu_or_oom"], False, "TB: feal killed at 300 s (B5)", ex.get("rlimit_cpu_or_oom"))
check("image refused by the model service", n["image_refused"] + n["image_too_big_400"], n["image_too_big_400"] > 0,
      "run 2: 872bfbb1 crashed on a 4.7 MB PNG (HTTP 400)", ex.get("image_refused") or ex.get("image_too_big_400"))
check("model key refused", n["model_auth"], n["model_auth"] > 0, "2026-11-25: Token Plan key expired", ex.get("model_auth"))
check("model route wrong (adapter / unknown model)", n["model_route"], n["model_route"] > 0, "new with the 2026-11-25 picker", ex.get("model_route"))
check("tool crashed (harness exception)", n["tool_crash"], n["tool_crash"] > 0, "run 1: 1", ex.get("tool_crash"))
ub = {t: c for t, c in unknown.items() if t in BASE_TOOLS}
check("a base tool is 'unknown' (not offered)", ub or 0, bool(ub), "-")
check("runs ended by an error", dict(final_errors) or 0, bool(final_errors), "run 2: 2 of 536 (disk full, provider filter)")
check("driver errors / non-200", len(http_bad), len(http_bad) > max(0, S // 50), "run 2 test: 1 timeout of 301",
      [(r["task_id"][:8], r.get("status"), r.get("error")) for r in http_bad[:3]])
check("empty final answer", f"{len(empty)}/{S}", len(empty) / S > 0.1, "run 2: 1/164 val, 3/301 test",
      [(r["task_id"][:8], (r.get("answer_tail") or "")[-90:]) for r in empty[:3]])
check("finished session with 0 model calls or 0 prompt tokens (GH1-20-227)", len(zero_use), bool(zero_use),
      "new 2026-11-28: a zero is a runner bug, not a cheap task", [(s, s_llm[s], s_prompt[s]) for s in zero_use[:3]])
check("final answer with U+FFFD / control / unexpected CJK characters (ENG2-20-04)", len(odd), bool(odd), "-", odd[:3])
check("web_search / web_fetch aimed at the benchmark (ENG2-17-07)", f"{len(hunts)} calls in {len({h['session'] for h in hunts})} sessions",
      False, "-", [(h["task_id"][:8], h["tool"], h["hit"]) for h in hunts[:3]])
check("memory written although memory:false", len(mem), bool(mem), "pilot 1: memory crossed tasks", mem[:3])
check("harness log: panic / fd / disk", dict(log_bad) or 0, bool(log_bad), "-")
check("trajectory lines cut short", n["cut_line"], n["cut_line"] > 0, "run 2: lines cut when the disk filled", ex.get("cut_line"))

print(f"sessions {len(sids)}; tool calls {dict(calls.most_common())}")
print(f"final stops {dict(stops)}; hooks {dict(hooks.most_common(12))}   [before, run 2: budget_stop 24 of 536 sessions]")
cr = tok["cached"] / tok["prompt"] if tok["prompt"] else 0
print(f"model calls {tok['calls']}, prompt tokens {tok['prompt']:,}, cached {cr:.0%}   [before, run 2: 94% cached]")
print("\n".join(lines))
print("-- other missing modules (the model installs these itself):", dict(mods.most_common(12)) or 0)
print("-- other missing programs:", dict(cmds.most_common(12)) or 0)
print("-- unknown tool names the model tried:", dict(unknown.most_common(8)) or 0)
print("-- top error-word hits (read them; most are sites refusing bots):")
for k, v in bad.most_common(12):
    print("  ", v, k, repr(ex[k]))
print("ALARM: " + "; ".join(alarms) if alarms else "no alarms")
sys.exit(1 if alarms else 0)
