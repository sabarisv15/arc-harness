"""Run the parity suite (cases.py) against a running Arcnave harness API.

  python parity.py --port 47933 --token probe123 --data "D:/Testing arcnaves/parity/data" --out "D:/Testing arcnaves/parity/r1"
       [--only p02,p05] [--jobs 3] [--model deepseek-v4.1-flash-1017-tokenrouter]

Each case gets a fresh folder (a folder chat, like the desktop app's "work in a folder"), its messages are sent in
order on one session, approvals are answered from the case (yes unless approve=False), and the checks read the folder
and the session's trajectory. Writes results.json and results.md to --out.
"""
import argparse, glob, io, json, os, shutil, sys, threading, time, traceback, urllib.error, urllib.request, uuid
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cases as K

A = None


def req(path, body=None, data=None, headers=None, timeout=1200):
    h = {"Authorization": f"Bearer {A.token}"}
    h.update(headers or {})
    if body is not None:
        data = json.dumps(body).encode()
        h["Content-Type"] = "application/json"
    r = urllib.request.Request(f"http://127.0.0.1:{A.port}{path}", data=data, headers=h)
    with urllib.request.urlopen(r, timeout=timeout) as f:
        return json.loads(f.read().decode("utf-8"))


def areq(path, body):
    """An action call: an HTTP error comes back as data for the checks instead of ending the case."""
    try:
        return req(path, body)
    except urllib.error.HTTPError as e:
        return {"ok": False, "http": e.code, "body": e.read().decode("utf-8", "replace")[:300]}


def ingest(sid, path):
    b = uuid.uuid4().hex
    name = os.path.basename(path)
    with open(path, "rb") as f:
        raw = f.read()
    parts = [f"--{b}\r\nContent-Disposition: form-data; name=\"session_id\"\r\n\r\n{sid}\r\n".encode(),
             f"--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\n"
             f"Content-Type: application/octet-stream\r\n\r\n".encode() + raw + b"\r\n", f"--{b}--\r\n".encode()]
    m = req("/ingest", data=b"".join(parts), headers={"Content-Type": f"multipart/form-data; boundary={b}"})
    return m["hash"]


def answerer(sid, case, stop, log):
    """Listens on the session's events and answers every approval / question the way the case says."""
    while not stop.is_set():
        try:
            r = urllib.request.Request(f"http://127.0.0.1:{A.port}/events/{sid}", headers={"Authorization": f"Bearer {A.token}"})
            with urllib.request.urlopen(r, timeout=30) as f:
                for raw in f:
                    if stop.is_set():
                        return
                    line = raw.decode("utf-8", "replace").strip()
                    if not line.startswith("data:"):
                        continue
                    ev = json.loads(line[5:])
                    if ev.get("type") != "approval_request":
                        continue
                    rid = ev.get("request_id")
                    if ev.get("kind") == "question":
                        ans = case.get("answer", "Neenga decide pannunga, simple-a vechukonga.")
                        body = {"request_id": rid, "answer": ans, "session_id": sid}
                    else:
                        body = {"request_id": rid, "approved": case.get("approve", True), "session_id": sid}
                    log.append({"event": ev.get("kind"), "action": str(ev.get("action"))[:200], "answer": body.get("answer", body.get("approved"))})
                    try:
                        req("/approve", body)
                    except Exception as e:
                        log.append({"approve_error": str(e)})
        except Exception:
            time.sleep(0.5)


def load_tr(sid):
    out = []
    for p in sorted(glob.glob(os.path.join(A.data, "trajectories", f"*{sid}*.jsonl"))):
        with open(p, encoding="utf-8") as f:
            for l in f:
                try:
                    out.append(json.loads(l))
                except ValueError:
                    pass
    return out


def run_case(case):
    cid = case["id"]
    sid = f"{cid}-{A.run}"
    folder = os.path.join(A.out, "cases", cid, "work")
    shutil.rmtree(os.path.dirname(folder), ignore_errors=True)
    os.makedirs(folder)
    case["fx"](folder)
    stop, alog = threading.Event(), []
    th = threading.Thread(target=answerer, args=(sid, case, stop, alog), daemon=True)
    th.start()
    time.sleep(0.5)
    t0, err, replies, actions = time.time(), "", [], []

    def send(m, first):
        body = {"messages": [{"role": "user", "content": m}], "session_id": sid, "stream": False,
                "web": bool(case.get("web")), "folder": folder}
        if A.model:
            body["arc_model"] = A.model
        if first and hashes:
            body["attachments"] = hashes
        d = req("/v1/chat/completions", body)
        return d["choices"][0]["message"]["content"]

    try:
        hashes = [ingest(sid, p) for p in case.get("attach", [])]
        sent = 0
        for m in case["msgs"]:
            if isinstance(m, str):
                replies.append(send(m, sent == 0))
                sent += 1
                if actions and "cancel" in actions[-1]:
                    actions[-1]["after_cancel_reply"] = bool(replies[-1].strip())
            elif "compact" in m:
                actions.append({"compact": areq(f"/sessions/{sid}/compact", {})})
            elif "rewind" in m:
                actions.append({"rewind": areq(f"/sessions/{sid}/rewind", m["rewind"])})
            elif "mcp_approve" in m:
                actions.append({"mcp": areq("/mcp", {"session_id": sid, "server": m["mcp_approve"], "decision": "approve"})})
            elif "cancel_after" in m:
                box = {}
                th2 = threading.Thread(target=lambda: box.update(r=send(m["msg"], sent == 0)), daemon=True)
                t1 = time.time()
                th2.start()
                time.sleep(m["cancel_after"])
                c = areq(f"/sessions/{sid}/cancel", {})
                th2.join(120)
                actions.append({"cancel": c, "cancel_secs": round(time.time() - t1 - m["cancel_after"], 1),
                                "returned": not th2.is_alive()})
                sent += 1
    except Exception as e:
        err = f"{type(e).__name__}: {e}"
    finally:
        stop.set()
    secs = round(time.time() - t0, 1)
    tr = load_tr(sid)
    finals = [e.get("text", "") for e in tr if e.get("kind") == "final"]
    turn_idx = [i for i, e in enumerate(tr) if e.get("kind") == "task"]
    ctx = {"folder": folder, "tr": tr, "finals": finals + [""] * 4, "final": finals[-1] if finals else "",
           "turn_idx": turn_idx + [len(tr)] * 4, "actions": actions, "sid": sid, "approvals": alog}
    try:
        checks = case["check"](ctx)
    except Exception:
        checks = [K.C("checker crashed", False, "harness", traceback.format_exc()[-300:])]
    if err:
        checks.insert(0, K.C("run finished without error", False, "harness", err))
    tools = [e.get("name") for e in tr if e.get("kind") == "tool"]
    tok = sum((e.get("prompt_tokens") or 0) for e in tr if e.get("kind") == "llm")
    res = {"id": cid, "sid": sid, "secs": secs, "ok": all(c["ok"] for c in checks), "checks": checks, "tools": tools,
           "approvals": alog, "actions": actions, "final": ctx["final"], "prompt_tokens": tok, "error": err}
    with open(os.path.join(A.out, "cases", cid, "result.json"), "w", encoding="utf-8") as f:
        json.dump(res, f, indent=1, ensure_ascii=False)
    mark = "PASS" if res["ok"] else "FAIL"
    print(f"{mark} {cid} {secs}s tools={len(tools)} " + "; ".join(c["check"] for c in checks if not c["ok"]), flush=True)
    return res


def main():
    global A
    sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding="utf-8", line_buffering=True)
    p = argparse.ArgumentParser()
    p.add_argument("--port", type=int, default=47933)
    p.add_argument("--token", default="probe123")
    p.add_argument("--data", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--only", default="")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--model", default="")
    A = p.parse_args()
    A.run = time.strftime("%H%M%S")
    os.makedirs(A.out, exist_ok=True)
    sel = [c for c in K.CASES if not A.only or any(c["id"].startswith(x) for x in A.only.split(","))]
    with ThreadPoolExecutor(A.jobs) as ex:
        results = list(ex.map(run_case, sel))
    results.sort(key=lambda r: r["id"])
    with open(os.path.join(A.out, "results.json"), "w", encoding="utf-8") as f:
        json.dump(results, f, indent=1, ensure_ascii=False)
    lines = ["| case | result | secs | failed checks (kind) |", "|---|---|---|---|"]
    for r in results:
        bad = "; ".join(f"{c['check']} ({c['kind']})" for c in r["checks"] if not c["ok"])
        lines.append(f"| {r['id']} | {'PASS' if r['ok'] else 'FAIL'} | {r['secs']} | {bad} |")
    n = sum(r["ok"] for r in results)
    hb = sum(1 for r in results for c in r["checks"] if not c["ok"] and c["kind"] == "harness")
    mb = sum(1 for r in results for c in r["checks"] if not c["ok"] and c["kind"] == "model")
    lines.append(f"\n{n}/{len(results)} cases pass; failed checks: harness {hb}, model {mb}")
    with open(os.path.join(A.out, "results.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines[-1:]))


if __name__ == "__main__":
    main()
