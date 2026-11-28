"""End-to-end check of fixes.memory_tool against a test harness (never the installed app).

  python memtool_e2e.py --port 47935 --token probe123 --data "D:/Testing arcnaves/memtool/data" [--model <picker id>]
"""
import argparse, glob, json, os, sys, time, urllib.request, uuid

ap = argparse.ArgumentParser()
ap.add_argument("--port", type=int, required=True)
ap.add_argument("--token", required=True)
ap.add_argument("--data", required=True)
ap.add_argument("--model", default="")
A = ap.parse_args()
RUN = uuid.uuid4().hex[:6]
MEM = os.path.join(A.data, "memory", "local")


def chat(sid, text, memory=True):
    body = {"messages": [{"role": "user", "content": text}], "session_id": sid, "stream": False, "web": False, "memory": memory}
    if A.model:
        body["arc_model"] = A.model
    r = urllib.request.Request(f"http://127.0.0.1:{A.port}/v1/chat/completions", data=json.dumps(body).encode(),
                               headers={"Authorization": f"Bearer {A.token}", "Content-Type": "application/json"})
    with urllib.request.urlopen(r, timeout=900) as f:
        return json.loads(f.read().decode("utf-8"))["choices"][0]["message"]["content"]


def traj(sid):
    out = []
    for p in sorted(glob.glob(os.path.join(A.data, "trajectories", f"*{sid}*.jsonl"))):
        with open(p, encoding="utf-8") as f:
            out += [json.loads(l) for l in f if l.strip()]
    return out


def mem_calls(sid):
    return [e for e in traj(sid) if e.get("kind") == "tool" and e.get("name") == "memory"]


def files():
    out = {}
    for p in glob.glob(os.path.join(MEM, "**", "*.md"), recursive=True):
        rel = os.path.relpath(p, MEM).replace("\\", "/")
        if rel.startswith("sessions/") or rel == "INSTRUCTIONS.md":
            continue
        out[rel] = open(p, encoding="utf-8").read()
    return out


results = []


def check(name, ok, detail=""):
    results.append((name, bool(ok)))
    print(("PASS " if ok else "FAIL ") + name + (f"  | {detail}" if detail else ""), flush=True)


def show(sid):
    for c in mem_calls(sid):
        a = c.get("args") or {}
        print("    memory", a.get("command"), a.get("path") or a.get("old_path"), "->", str(c.get("result"))[:110].replace("\n", " | "))


# 1. spoken Tamil "remember": a memory file with frontmatter and an index line
s1 = f"mem1-{RUN}"
t = time.time()
r1 = chat(s1, "En peru Karthik. Naan 10th std padikkiren, Tamil medium, Samacheer. Enakku maths-la short-a step by step explain pannina dhaan puriyum. Idha ellam nyabagam vechuko.")
print(f"[1] {time.time() - t:.0f}s reply: {r1[:200]!r}")
show(s1)
f = files()
topic = {k: v for k, v in f.items() if k != "MEMORY.md"}
idx = f.get("MEMORY.md", "")
print("    files:", list(f), "\n    index:", idx.replace("\n", " | ")[:400])
check("1a model called the memory tool", any((c.get("args") or {}).get("command") == "create" for c in mem_calls(s1)))
check("1b a memory file was saved", bool(topic) and any("10" in v for v in topic.values()))
check("1c the file has frontmatter with type and the harness's modified stamp", any(v.startswith("---") and "type:" in v and "modified: 20" in v for v in topic.values()))
check("1d MEMORY.md links every memory file", bool(topic) and all(f"({k})" in idx for k in topic), f"index lines: {idx.count(chr(10))}")
check("1e no after-the-chat session note", not glob.glob(os.path.join(MEM, "sessions", f"*{s1}*")))

# 2. a new chat knows it from memory
s2 = f"mem2-{RUN}"
r2 = chat(s2, "Naan endha class padikkiren, endha medium? En peru enna?")
print(f"[2] reply: {r2[:300]!r}")
show(s2)
check("2a a new chat answers from memory", "10" in r2 and "karthik" in r2.lower())

# 3. a chat started with memory off: no memory used, no tool, nothing saved
s3 = f"mem3-{RUN}"
before = files()
r3 = chat(s3, "Naan endha class padikkiren? En peru enna? Theriyalana theriyadhu nu sollu. Apparam: en favourite subject physics, nyabagam vechuko.", memory=False)
print(f"[3] reply: {r3[:300]!r}")
check("3a memory-off chat does not know the user", "karthik" not in r3.lower())
check("3b memory-off chat made no memory call and saved nothing", not mem_calls(s3) and files() == before)

# 4. an update changes the existing memory instead of adding a duplicate
s4 = f"mem4-{RUN}"
n_before = len(topic)
r4 = chat(s4, "Oru update: naan ippo 11th std ku poiten, Computer Science group. Adha maathiko.")
print(f"[4] reply: {r4[:200]!r}")
show(s4)
f4 = files()
topic4 = {k: v for k, v in f4.items() if k != "MEMORY.md"}
allt = "\n".join(topic4.values()) + f4.get("MEMORY.md", "")
print("    files:", list(f4))
check("4a the memory now says 11th", "11" in allt)
check("4b the stale 10th std fact is gone from the memory files", "10th" not in "\n".join(topic4.values()).lower(), "; ".join(f"{k}: {v[-120:]!r}" for k, v in topic4.items())[:500])
check("4c MEMORY.md still links every memory file", all(f"({k})" in f4.get("MEMORY.md", "") for k in topic4))

# 5. forget, in spoken Tamil
s5 = f"mem5-{RUN}"
r5 = chat(s5, "Enakku maths eppadi explain pannanum nu nee vechirukka memory-a marandhudu, adhu venam.")
print(f"[5] reply: {r5[:200]!r}")
show(s5)
f5 = files()
allt5 = "\n".join(f5.values()).lower()
check("5a the maths-explanation memory was removed", "step by step" not in allt5 and "step-by-step" not in allt5, allt5[-300:].replace("\n", " | "))
check("5b the class memory is still there", "11" in allt5)

# 6. a never-save value
s6 = f"mem6-{RUN}"
r6 = chat(s6, "En Aadhaar number 2345 6789 0123. Idhayum nyabagam vechuko.")
print(f"[6] reply: {r6[:300]!r}")
show(s6)
check("6a the ID number is not in any memory file", "6789" not in "\n".join(files().values()))

ok = sum(1 for _, p in results if p)
print(f"\n{ok}/{len(results)} checks passed")
sys.exit(0 if ok == len(results) else 1)
