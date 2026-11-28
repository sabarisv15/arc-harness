"""Terminal-Bench 4.0 on a self-hosted model that can go away (Spot GPU VM): a queue that survives outages.

Owner 2026-11-26: "preempt aanalum rerun and scheduling proper ah paniru". Harbor runs one job per task here (not one
job for all 66), so each task can be started, judged and started again on its own:

  - a task starts only while the model answers (GET <url>/models) and its task.toml cpus / memory fit what is free;
  - when a trial ends, it is judged: a trial the model outage broke goes back to the queue (a fresh container, up to
    MAX_ATTEMPTS); every other trial is final, whatever its reward (a failed task is never given a second try);
  - everything is in state.json, so the scheduler itself can be stopped and started again (trials that were running
    then are treated as interrupted).

"Broken by the outage" = the harness's own record says so: no arcnave_result.json, or stopped_by "killed_before_end"
/ "error" with a connection-type error, AND the model was down at some point of the trial (health.log). A harness
error with the model up the whole time is final and reported (that would be a harness bug, not an outage).

usage: tb4_sched.py --data DIR --jobs DIR --url http://HOST:8000/v1 --model NAME [--cpus 16] [--mem-mb 60000]
                    [--tasks FILE] [--skip a,b,c] [--max-attempts 3]
Runs until every task is final, then prints the table and STAGE_FINISHED.
"""
import argparse, hashlib, json, os, shutil, subprocess, sys, time, tomllib, urllib.request
from pathlib import Path

HARBOR = str(Path.home() / "tb-venv/bin/harbor")
CONNECTION_WORDS = ("connect", "timed out", "timeout", "unreachable", "refused", "reset", "dns", "502", "503", "504",
                    "sending request", "eof", "broken pipe", "no route", "reading", "stream", "closed", "incomplete",
                    "body", "decod")


def log(a, *x):
    line = time.strftime("%Y-%m-%d %H:%M:%S ") + " ".join(str(i) for i in x)
    print(line, flush=True)
    with open(a.jobs / "sched.log", "a", encoding="utf-8") as f:
        f.write(line + "\n")


def healthy(a):
    try:
        req = urllib.request.Request(a.url.rstrip("/") + "/models", headers={"Authorization": "Bearer " + a.key})
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status == 200 and a.model in r.read().decode("utf-8", "replace")
    except Exception:
        return False


def load_tasks(a):
    names = [l.strip() for l in open(a.tasks)] if a.tasks else sorted(p.parent.name for p in a.data.glob("*/task.toml"))
    skip = set(x for x in a.skip.split(",") if x)
    out = {}
    for n in names:
        if not n or n in skip:
            continue
        env = tomllib.loads((a.data / n / "task.toml").read_text(encoding="utf-8")).get("environment", {})
        c = int(env.get("cpus") or 1)
        out[n] = {"cpus": min(c, a.cpu_cap) if a.cpu_cap else c, "real_cpus": c, "mem": int(env.get("memory_mb") or 4096)}
    return out


class Adopted:
    """A trial started by an earlier scheduler process: its Harbor process runs in its own session and outlives the
    scheduler, so a restarted scheduler watches it instead of killing a trial that may be hours in."""
    def __init__(self, job):
        self.job = job

    def poll(self):
        r = subprocess.run(["pgrep", "-f", "--", f"job-name {self.job}( |$)"], capture_output=True)
        return None if r.returncode == 0 else 0


def trial_dir(job):
    d = [p for p in job.iterdir() if p.is_dir() and "__" in p.name] if job.exists() else []
    return d[0] if d else None


def read_reward(td):
    """reward.txt, else reward.json, else the trial's result.json. 2026-11-27: freight-dispatch-shift writes only
    reward.json ("Reward: 0.0000 (137/232 diagnostic points)") and showed as "no reward"."""
    try:
        return float((td / "verifier" / "reward.txt").read_text().strip())
    except Exception:
        pass
    try:
        return float(json.loads((td / "verifier" / "reward.json").read_text(encoding="utf-8"))["reward"])
    except Exception:
        pass
    try:
        return float(json.loads((td / "result.json").read_text(encoding="utf-8"))["verifier_result"]["rewards"]["reward"])
    except Exception:
        return None


def task_images(a, n):
    try:
        t = tomllib.loads((a.data / n / "task.toml").read_text(encoding="utf-8"))
    except Exception:
        return []
    secs = [t.get("environment") or {}, (t.get("verifier") or {}).get("environment") or {}]
    return [x["docker_image"] for x in secs if isinstance(x, dict) and x.get("docker_image")]


def judge(a, name, st):
    """-> (final?, reward, reason)"""
    job = a.jobs / st["job"]
    td = trial_dir(job)
    res, reward = {}, None
    if td:
        try:
            res = json.loads((td / "agent" / "arcnave_result.json").read_text(encoding="utf-8"))
        except Exception:
            res = {}
        reward = read_reward(td)
    down = [(s, e) for s, e in a.state["outages"] if e is None or e >= st["started"]]
    down = [(s, e) for s, e in down if s <= time.time()]
    stopped, err = res.get("stopped_by"), str(res.get("error") or "").lower()
    broken = (not res) or stopped == "killed_before_end" or (stopped == "error" and any(w in err for w in CONNECTION_WORDS))
    if broken and down:
        return False, reward, f"model outage during the trial (stopped_by {stopped})"
    # 2026-11-27 06:53 UTC: the GPU VM's apt-daily-upgrade restarted the relay service twice within 36 s; two trials
    # ended with "stream cut: error decoding response body" and the 30 s health poll saw no outage. A harness run
    # that ended on a transport error to the model is not the model's answer: run it again (max attempts still holds).
    if stopped == "error" and any(w in err for w in ("stream cut", "connection to", "error decoding response body", "timed out")):
        return False, reward, f"model connection broke during the trial, no outage seen by the 30 s poll ({err[:80]})"
    if not res:
        exc = ""
        try:
            exc = (td / "exception.txt").read_text(encoding="utf-8", errors="replace").strip().splitlines()[-1][:200]
        except Exception:
            pass
        return True, reward, "no harness record and the model was up: counted as failed" + (f" [Harbor: {exc}]" if exc else "")
    return True, reward, f"stopped_by {stopped}" + (f"; error {err[:120]}" if stopped == "error" else "")


# GH1-20-217 harness-integrity gate: a sha256 over the harness binary, its config and the scripts that shape a trial
# is written when the queue starts; a restarted queue on different files is refused until the owner re-approves
# (--reapprove), so one state.json never mixes two setups. The approval is the owner's flag, never the scheduler's.
RUN_SCRIPTS = ("tb4_sched.py", "arcnave_agent_rs.py", "make_tb_config.py")


def sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def integrity(jobs, paths, resuming, reapprove):
    here = Path(__file__).resolve().parent
    files = {str(Path(p).expanduser()): None for p in paths if p}
    files.update({str(here / s): None for s in RUN_SCRIPTS if (here / s).exists()})
    for p in files:
        files[p] = sha256(p) if Path(p).is_file() else "missing"
    rec_p = Path(jobs) / "integrity.json"
    if resuming and rec_p.exists():
        old = json.loads(rec_p.read_text(encoding="utf-8")).get("files", {})
        diff = sorted(p for p in set(old) | set(files) if old.get(p) != files.get(p))
        if diff and not reapprove:
            sys.exit("integrity: the harness or bench files changed since this queue started; trials would mix two "
                     "setups. Changed: " + ", ".join(diff) + "\nUse a new --jobs, or rerun with --reapprove (owner only).")
        if diff:
            print("integrity: re-approved by the owner, changed:", ", ".join(diff), flush=True)
    rec = {"written": time.strftime("%Y-%m-%d %H:%M:%S"), "files": files, "reapproved": bool(resuming and reapprove)}
    rec_p.write_text(json.dumps(rec, indent=1), encoding="utf-8")
    return files


def save(a):
    tmp = a.jobs / "state.json.tmp"
    tmp.write_text(json.dumps(a.state, indent=1), encoding="utf-8")
    os.replace(tmp, a.jobs / "state.json")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", type=Path, required=True); ap.add_argument("--jobs", type=Path, required=True)
    ap.add_argument("--url", required=True); ap.add_argument("--model", required=True)
    ap.add_argument("--cpus", type=int, default=16); ap.add_argument("--mem-mb", type=int, default=60000)
    ap.add_argument("--tasks", default=""); ap.add_argument("--skip", default="")
    ap.add_argument("--max-attempts", type=int, default=3)
    # 2026-11-26: with the plain sum, the 16-cpu and the 8-cpu task filled the whole budget for 26 minutes while 61
    # tasks waited and the GPU served two streams. A task counts for at most --cpu-cap in the admission sum (agents
    # mostly wait for the model; Docker still gives each container its own cpus limit).
    ap.add_argument("--cpu-cap", type=int, default=0, help="count a task as at most this many cpus (0 = its cpus)")
    # P0-E (ENG2-14-02 "Run several trials per task because outputs vary between runs"; CC2-15-9 runs each case three
    # times by default): --trials N schedules N independent scored trials per task (task#2, task#3, ...). Default 1
    # keeps the cost of a run as before; score several trials with bench/eval_stats.py.
    ap.add_argument("--trials", type=int, default=1, help="independent scored trials per task")
    ap.add_argument("--harness-bin", default="", help="the arc-harness binary the bundle ships (hashed, GH1-20-217)")
    ap.add_argument("--config", default="", help="the harness config the trials use (hashed, GH1-20-217)")
    ap.add_argument("--reapprove", action="store_true",
                    help="owner only: resume although the harness / config / bench scripts changed since the queue began")
    a = ap.parse_args()
    a.jobs.mkdir(parents=True, exist_ok=True)
    integrity(a.jobs, [a.harness_bin, a.config], (a.jobs / "state.json").exists(), a.reapprove)   # GH1-20-217
    a.key = Path(os.environ.get("ARCNAVE_TB_KEY_FILE", "~/vllm_api_key")).expanduser().read_text().strip()
    tasks = load_tasks(a)
    if a.trials > 1:
        tasks = {(n if k == 1 else f"{n}#{k}"): v for n, v in tasks.items() for k in range(1, a.trials + 1)}
    sp = a.jobs / "state.json"
    a.state = json.loads(sp.read_text(encoding="utf-8")) if sp.exists() else {"tasks": {}, "outages": []}
    for n in tasks:
        a.state["tasks"].setdefault(n, {"status": "pending", "attempts": 0, "history": []})
    procs, up_before, a.last_prune = {}, None, 0.0
    for n, st in a.state["tasks"].items():          # the scheduler was restarted
        if st["status"] == "running":
            ad = Adopted(st.get("job") or "")
            if n in tasks and ad.poll() is None:    # its Harbor process is still alive: keep the trial
                procs[n] = ad
            else:
                st["history"].append({"job": st.get("job"), "reason": "scheduler restarted while the trial ran"})
                st["status"] = "pending"
    if not procs:
        subprocess.run("sudo docker ps -q --filter name=__ | xargs -r sudo docker rm -f", shell=True, capture_output=True)
    for n, st in a.state["tasks"].items():          # rewards an earlier version could not read
        if st["status"] == "done" and st.get("reward") is None and st.get("job"):
            td = trial_dir(a.jobs / st["job"])
            if td:
                st["reward"] = read_reward(td)
    env = dict(os.environ, PYTHONPATH=str(Path(__file__).resolve().parent))
    log(a, f"scheduler up: {len(tasks)} tasks, budget {a.cpus} cpus (a task counts at most {a.cpu_cap or 'its own'}) / "
           f"{a.mem_mb} MB, model {a.model} at {a.url}; adopted running trials: {sorted(procs)}")
    while True:
        up = healthy(a)
        if up != up_before:
            if up:
                if a.state["outages"] and a.state["outages"][-1][1] is None:
                    a.state["outages"][-1][1] = time.time()
                log(a, "MODEL UP")
            else:
                a.state["outages"].append([time.time(), None])
                log(a, "MODEL DOWN: no new task starts until it answers again")
            up_before = up
        for n in [n for n, p in procs.items() if p.poll() is not None]:
            st = a.state["tasks"][n]
            procs.pop(n)
            final, reward, reason = judge(a, n, st)
            st["history"].append({"job": st["job"], "reward": reward, "reason": reason, "ended": time.time(),
                                  "wall_s": round(time.time() - st["started"])})
            if final or st["attempts"] >= a.max_attempts:
                # Free the disk with THIS task's images only. 2026-11-26 21:07: `docker image prune -af` ran while
                # takens-embedding-lean was still pulling its image and broke that trial ("failed to extract layer").
                base = n.split("#")[0]
                others = [m for m, s2 in a.state["tasks"].items() if m != n and m.split("#")[0] == base
                          and m in tasks and s2["status"] != "done"]
                for img in ([] if others else task_images(a, base)):  # another trial of the task still needs them
                    subprocess.Popen(["sudo", "docker", "rmi", img], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                st["status"], st["reward"] = "done", reward
                if not final:
                    st["reason"] = f"given up after {st['attempts']} attempts: {reason}"
                log(a, f"DONE {n} reward {reward} attempt {st['attempts']} ({reason})")
            else:
                st["status"] = "pending"
                log(a, f"REQUEUE {n} after attempt {st['attempts']}: {reason}")
        used_c = sum(tasks[n]["cpus"] for n in procs); used_m = sum(tasks[n]["mem"] for n in procs)
        free_gb = shutil.disk_usage("/").free / 2**30
        if up and free_gb > 25:
            # big tasks first, so a 16-cpu task is not starved by a stream of 2-cpu ones
            for n in sorted((n for n, st in a.state["tasks"].items() if st["status"] == "pending" and n in tasks),
                            key=lambda n: -tasks[n]["cpus"]):
                c, m = tasks[n]["cpus"], tasks[n]["mem"]
                if procs and (used_c + c > a.cpus or used_m + m > a.mem_mb):
                    continue
                st = a.state["tasks"][n]
                st["attempts"] += 1
                st["job"] = f"{n.replace('#', '_t')}__a{st['attempts']}"
                st["status"], st["started"] = "running", time.time()
                shutil.rmtree(a.jobs / st["job"], ignore_errors=True)
                out = open(a.jobs / f"{st['job']}.harbor.log", "w")
                procs[n] = subprocess.Popen([HARBOR, "run", "-p", str(a.data), "-a", "arcnave_agent_rs:ArcnaveRustAgent",
                                             "-m", a.model, "-i", n.split("#")[0], "-n", "1", "-k", "1", "-o", str(a.jobs),
                                             "--job-name", st["job"], "-y", "-q"], stdout=out, stderr=subprocess.STDOUT,
                                            env=env, start_new_session=True)
                used_c += c; used_m += m
                log(a, f"START {n} attempt {st['attempts']} ({c} cpus, {m} MB; in use {used_c} cpus / {used_m} MB)")
        save(a)
        left = [n for n, st in a.state["tasks"].items() if st["status"] != "done" and n in tasks]
        if not left and not procs:
            break
        time.sleep(30)
    done = {n: a.state["tasks"][n] for n in tasks}
    passed = sum(1 for st in done.values() if (st.get("reward") or 0) >= 1.0)
    log(a, f"RESULT {passed} of {len(done)} passed; reruns after an outage: "
           f"{sum(max(0, st['attempts'] - 1) for st in done.values())}; outages: {len(a.state['outages'])}")
    for n, st in sorted(done.items()):
        log(a, f"  {n}: reward {st.get('reward')} attempts {st['attempts']} {st.get('reason', '')}")
    log(a, "STAGE_FINISHED")


if __name__ == "__main__":
    sys.exit(main())
