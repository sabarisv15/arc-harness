"""GAIA on the Arcnave harness, through its real HTTP API (as the desktop app and the T20 driver do): one fresh session
and workspace per question, Web on, effort standard, the question's file copied into the workspace. Results are
written after every task (a crash or a stopped VM keeps what is done).

usage: python gaia_run.py --data DIR --out DIR [--n 10] [--conc 8] [--pilot] [--port 8900]
Prompt: GAIA paper's answer-format instruction (Mialon et al. 2023, "GAIA: a benchmark for General AI Assistants",
system prompt for the baselines), in our words; the scorer reads the text after "FINAL ANSWER:".
"""
import argparse, concurrent.futures as cf, hashlib, http.client, json, os, re, shutil, sys, threading, time, uuid
from pathlib import Path

import pandas as pd

FORMAT = ("Answer the question below. Think it through, use your tools as needed, and end your reply with one line in "
          "this form:\nFINAL ANSWER: [your answer]\nThe answer must be a number, or as few words as possible, or a "
          "comma-separated list of numbers and/or strings. For a number, write no thousands separators and no units "
          "such as $ or % unless the question asks for them. For a string, write no articles and no abbreviations "
          "(for example of cities), and write digits as digits unless the question asks otherwise. For a list, apply "
          "these rules to each element.")
LOCK = threading.Lock()

# Reformulation step, as HF's GAIA agent does it (smolagents examples/open_deep_research scripts/reformulator.py,
# prepare_response, Apache-2.0; itself adapted from AutoGen's GAIA run): after the agent's run, one more model call
# gets the original task and the team's transcript and returns only "FINAL ANSWER: ..." under GAIA's rules, matching
# the question's own requirements (ordering, units, rounding, decimals); "Unable to determine" when none was found.
# Written here from that method, not copied. Both answers are kept; the report scores both.
REFORM_SYS = ("Earlier you were asked the following:\n\n{task}\n\nYour team then worked on this task. Below is the "
              "transcript of that work: the tool results it gathered and its final reply.")
REFORM_ASK = ("Read the transcript above and give the final answer to the original task:\n\n{task}\n\nWrite exactly "
              "one line: FINAL ANSWER: [YOUR FINAL ANSWER]\nYOUR FINAL ANSWER should be a number OR as few words as "
              "possible OR a comma-separated list of numbers and/or strings. For a number, use digits, with no comma "
              "separators and no units such as $ or % unless the task asks for them. For a string, use no articles and "
              "no abbreviations (for example of cities), and no final punctuation. For a list, apply these rules to "
              "each element. Follow every formatting requirement the task states (ordering, units, rounding, number of "
              "decimal places, which part of a name). If the transcript gives no answer, write: FINAL ANSWER: Unable "
              "to determine")
KEY = Path.home().joinpath(".arcnave/qwencloud_api_key")
API = "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1/chat/completions"


def transcript(hdata, sid, reply, cap=60000):
    """The tool results the agent saw (the trajectory, latest first kept within the cap) and its final reply."""
    p = Path(hdata) / "trajectories" / f"{sid}.jsonl"
    obs = []
    if p.exists():
        for l in p.read_text(encoding="utf-8").splitlines():
            e = json.loads(l)
            if e.get("kind") == "tool":
                obs.append(f"[{e.get('name')}] {json.dumps(e.get('args'), ensure_ascii=False)[:300]}\n"
                           f"{str(e.get('result'))[:1500]}")
    out, used = [], len(reply)
    for o in reversed(obs):
        if used + len(o) > cap:
            break
        out.insert(0, o); used += len(o)
    return "\n\n".join(out + ["[final reply]\n" + reply])


def reformulate(task, sid, reply, a):
    import httpx
    msgs = [{"role": "system", "content": REFORM_SYS.format(task=task)},
            {"role": "user", "content": transcript(a.hdata, sid, reply)},
            {"role": "user", "content": REFORM_ASK.format(task=task)}]
    try:
        r = httpx.post(API, headers={"Authorization": "Bearer " + KEY.read_text().strip()}, timeout=300,
                       json={"model": a.model, "messages": msgs, "max_tokens": 4000})
        txt = r.json()["choices"][0]["message"].get("content") or ""
        return txt.split("FINAL ANSWER:")[-1].strip().strip("*").strip() if "FINAL ANSWER:" in txt else "", r.json().get("usage")
    except Exception as e:
        return "", {"error": f"{type(e).__name__}: {e}"[:200]}


# GH1-20-217 harness-integrity gate: a sha256 over the harness binary, its config and the scripts that shape a run is
# written at run start; a resumed run on different files is refused until the owner re-approves (--reapprove). The
# approval is the owner's flag on the command line, never something the run decides for itself.
RUN_SCRIPTS = ("gaia_run.py", "gaia_stop_hook.py", "make_cloud_config.py")


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def integrity(run_dir, paths, resuming, reapprove):
    here = Path(__file__).resolve().parent
    files = {str(Path(p).expanduser()): None for p in paths if p}
    files.update({str(here / s): None for s in RUN_SCRIPTS if (here / s).exists()})
    for p in files:
        files[p] = sha256(p) if Path(p).is_file() else "missing"
    rec_p = Path(run_dir) / "integrity.json"
    if resuming and rec_p.exists():
        old = json.loads(rec_p.read_text(encoding="utf-8")).get("files", {})
        diff = sorted(p for p in set(old) | set(files) if old.get(p) != files.get(p))
        if diff and not reapprove:
            sys.exit("integrity: the harness or bench files changed since this run started; results would mix two "
                     "setups. Changed: " + ", ".join(diff) + "\nStart a new --out, or rerun with --reapprove (owner only).")
        if diff:
            print("integrity: re-approved by the owner, changed:", ", ".join(diff), flush=True)
    rec = {"written": time.strftime("%Y-%m-%d %H:%M:%S"), "files": files, "reapproved": bool(resuming and reapprove)}
    rec_p.write_text(json.dumps(rec, indent=1), encoding="utf-8")
    return files


def usage_of(hdata, sid):
    """GH1-20-284: model and usage per case from the harness's own record of the same run (its trajectory; the stream
    carries neither). None when the trajectory is not there."""
    p = Path(hdata) / "trajectories" / f"{sid}.jsonl"
    if not p.exists():
        return None
    u = {"llm_calls": 0, "prompt_tokens": 0, "completion_tokens": 0, "cached_tokens": 0, "models": [], "served_models": []}
    for l in p.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            e = json.loads(l)
        except ValueError:
            continue
        if e.get("kind") == "llm":
            u["llm_calls"] += 1
            for k in ("prompt_tokens", "completion_tokens", "cached_tokens"):
                u[k] += e.get(k) or 0
            for k, kk in (("model", "models"), ("served_model", "served_models")):
                if e.get(k) and e[k] not in u[kk]:
                    u[kk].append(e[k])
    return u


def pick(df, n, pilot):
    df = df.sort_values("task_id").reset_index(drop=True)
    if not pilot:
        return df.head(n) if n else df
    # pilot: a spread of levels and of file / no-file questions, fixed (sorted ids, first of each group)
    want = {(1, False): 2, (1, True): 2, (2, False): 2, (2, True): 2, (3, False): 1, (3, True): 1}
    rows = []
    for (lvl, has), k in want.items():
        sub = df[(df["Level"].astype(int) == lvl) & ((df["file_name"].fillna("") != "") == has)]
        rows += list(sub.head(k).index)
    return df.loc[rows[:n]]


def run_one(row, a):
    tid = row["task_id"]
    sid = "gaia_" + tid[:8] + "_" + uuid.uuid4().hex[:6]
    ws = Path(a.hdata) / "workspaces" / "owner" / sid
    ws.mkdir(parents=True, exist_ok=True)
    q = row["Question"]
    fn = (row.get("file_name") or "").strip()
    if fn:
        shutil.copy(Path(a.data) / fn, ws / fn)
        q += f"\n\nThe file for this question is attached at /work/{fn}."
    # arc_model (Rust harness, 2026-11-25 picker): the picker row this run is about, named in every request, so a
    # question can never run quietly on the config's default row (an unknown id is an error)
    body = {"model": "arcnave", "arc_model": a.model, "stream": True, "session_id": sid, "workspace": sid, "effort": "standard",
            "web": True, "memory": False,                      # GAIA tasks are independent: no memory in or out
            "messages": [{"role": "user", "content": FORMAT + "\n\nQuestion: " + q}]}
    t0 = time.time()
    out, status, err = [], None, ""
    try:
        c = http.client.HTTPConnection("127.0.0.1", a.port, timeout=a.task_timeout)
        c.request("POST", "/v1/chat/completions", body=json.dumps(body).encode(),
                  headers={"Content-Type": "application/json", "Authorization": f"Bearer {a.token}", "X-User": "owner"})
        r = c.getresponse(); status = r.status
        buf = b""
        while True:
            ch = r.read1(65536)
            if not ch:
                break
            buf += ch
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                s = line.strip()
                if s.startswith(b"data:") and s[5:].strip() != b"[DONE]":
                    try:
                        ev = json.loads(s[5:])
                    except Exception:
                        continue
                    for x in ev.get("choices") or []:
                        if (x.get("delta") or {}).get("content"):
                            out.append(x["delta"]["content"])
    except Exception as e:
        err = f"{type(e).__name__}: {e}"[:300]
    text = "".join(out)
    m = re.findall(r"FINAL ANSWER:\s*(.+)", text)
    rec = {"task_id": tid, "level": int(row["Level"]), "file": fn, "session": sid, "status": status, "error": err,
           "wall_s": round(time.time() - t0), "final": (m[-1].strip().strip("*").strip() if m else ""),
           "truth": row["Final answer"], "answer_tail": text[-600:],
           # GH1-20-284: model, harness version and usage per row, from the same run (harness version = the sha of
           # the binary given with --harness-bin; the harness reports no version of its own)
           "model": a.model, "harness_version": a.harness_version, "usage": usage_of(a.hdata, sid)}
    if a.reformulate:
        rec["reformulated"], rec["reform_usage"] = reformulate(row["Question"], sid, text, a)
    with LOCK:
        with open(Path(a.out) / "results.jsonl", "a", encoding="utf-8") as f:
            f.write(json.dumps(rec, ensure_ascii=False) + "\n")
        print(time.strftime("%H:%M:%S"), tid[:8], "L%d" % rec["level"], rec["wall_s"], "s", repr(rec["final"][:60]),
              "| truth", repr(str(rec["truth"])[:40]), err, flush=True)
    # run 2 (2026-11-13): 16 tasks at once filled the 48 GB disk with workspaces (videos, models, pip packages) and the
    # test split died after 31 of 301. The trajectory holds what scoring needs; the workspace goes once the task is done.
    if a.clean_workspaces:
        shutil.rmtree(ws, ignore_errors=True)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True); ap.add_argument("--out", required=True)
    ap.add_argument("--hdata", required=True, help="the harness's ARCNAVE_DATA_DIR")
    ap.add_argument("--n", type=int, default=10); ap.add_argument("--conc", type=int, default=8)
    ap.add_argument("--pilot", action="store_true"); ap.add_argument("--port", type=int, default=8900)
    ap.add_argument("--token", default=os.environ.get("ARCNAVE_API_TOKEN", "gaia"))
    ap.add_argument("--task-timeout", type=int, default=3600)
    ap.add_argument("--clean-workspaces", action="store_true", help="delete each task's workspace when it is done")
    ap.add_argument("--model", default="qwen3.8-flash", help="the reformulation call's model (the agent's model)")
    ap.add_argument("--ids", default="", help="comma-separated task-id prefixes: run only these questions")
    ap.add_argument("--reformulate", action="store_true", help="add the reformulation step after each task")
    ap.add_argument("--reformulate-only", metavar="RESULTS",
                    help="apply the reformulation step to an earlier run's results.jsonl (no agent runs)")
    ap.add_argument("--harness-bin", default="", help="the arc-harness binary serving --port (hashed, GH1-20-217)")
    ap.add_argument("--config", default="", help="the harness config it runs with (hashed, GH1-20-217)")
    ap.add_argument("--reapprove", action="store_true",
                    help="owner only: resume although the harness / config / bench scripts changed since the run began")
    a = ap.parse_args()
    a.harness_version = None
    if a.reformulate_only:
        df = pd.read_parquet(Path(a.data) / "metadata.parquet").set_index("task_id")
        rows = [json.loads(l) for l in Path(a.reformulate_only).read_text(encoding="utf-8").splitlines() if l.strip()]
        def go(rec):
            tp = Path(a.hdata) / "trajectories" / f"{rec['session']}.jsonl"
            reply = ""
            if tp.exists():
                for l in tp.read_text(encoding="utf-8").splitlines():
                    e = json.loads(l)
                    if e.get("kind") == "final":
                        reply = e.get("text") or ""
            rec["reformulated"], rec["reform_usage"] = reformulate(df.loc[rec["task_id"], "Question"], rec["session"], reply, a)
            return rec
        Path(a.out).mkdir(parents=True, exist_ok=True)
        with cf.ThreadPoolExecutor(a.conc) as ex:
            done_rows = list(ex.map(go, rows))
        (Path(a.out) / "results.jsonl").write_text("".join(json.dumps(r, ensure_ascii=False) + chr(10) for r in done_rows),
                                                   encoding="utf-8")
        print("REFORMULATED", len(done_rows), flush=True)
        return
    Path(a.out).mkdir(parents=True, exist_ok=True)
    done = set()
    rp = Path(a.out) / "results.jsonl"
    if rp.exists():                                     # resume: skip finished questions
        done = set()
        for l in rp.read_text(encoding="utf-8").splitlines():
            try:
                done.add(json.loads(l)["task_id"])
            except (ValueError, KeyError):
                pass                         # a line cut short when the disk filled: that task runs again
    files = integrity(a.out, [a.harness_bin, a.config], rp.exists(), a.reapprove)   # GH1-20-217
    if a.harness_bin and files.get(str(Path(a.harness_bin).expanduser()), "missing") != "missing":
        a.harness_version = "sha256:" + files[str(Path(a.harness_bin).expanduser())][:16]
    df = pd.read_parquet(Path(a.data) / "metadata.parquet")
    if a.ids:                                           # a re-run of named questions (task-id prefixes)
        want = tuple(x.strip() for x in a.ids.split(",") if x.strip())
        df = df[df["task_id"].str.startswith(want)]
    todo = [r for _, r in pick(df, a.n, a.pilot).iterrows() if r["task_id"] not in done]
    print(f"{len(todo)} to run ({len(done)} already done), {a.conc} at once", flush=True)
    t0 = time.time()
    with cf.ThreadPoolExecutor(a.conc) as ex:
        list(ex.map(lambda r: run_one(r, a), todo))
    print(f"ALL_DONE {round(time.time() - t0)} s", flush=True)


if __name__ == "__main__":
    main()
