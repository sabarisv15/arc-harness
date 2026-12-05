#!/usr/bin/env python3
"""S6b accelerated soak: run ArcMate under `arcmate supervise` for HOURS with a scripted user, automations and
tool-heavy turns, sampling RSS, open fds, child processes and disk every minute. Writes <out>/metrics.csv,
<out>/summary.json (per-metric slope over the steady half of the run) and <out>/soak.png when matplotlib exists.

  python3 soak.py --hours 4 --turn-every 180 --port 47973 --home /tmp/am-soak --out /tmp/am-soak-out

Model-agnostic: it uses whatever default model the config names (ARCMATE_MODEL overrides)."""
import argparse, json, os, random, subprocess, sys, time, urllib.request

PROMPTS = [
    "Write a Python script primes.py that prints the first 200 primes, run it, and tell me the last one.",
    "Create notes/soak-{n}.md with three bullet points about log rotation, then show me its word count.",
    "Save to memory: my soak checkpoint number is {n}. Then search memory for 'soak checkpoint' and tell me what you find.",
    "Make a CSV data/sales-{n}.csv with 20 rows of random dates and amounts, then compute the total with Python.",
    "List the files in your workspace, delete any file older than 30 minutes under tmp/, and say how many you removed.",
    "Run `ps -o pid,rss,comm` and `df -h .` and summarise them in two lines.",
    "What did I ask you to do two messages ago? Answer in one sentence.",
    "Plot y = sin(x) for x in 0..10 to charts/sin-{n}.png with matplotlib if available (else write the points to a CSV).",
    "Spawn a helper to count the lines in every .md file in notes/ and report the total back to you, then tell me.",
    "Give me a one-paragraph status of everything you've done in this session so far.",
]


def http(method, url, body=None, timeout=30):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(url, data=data, method=method, headers={"content-type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read() or b"null")


def tree(pid):
    """pid plus all descendants (from /proc)."""
    kids = {}
    for d in os.listdir("/proc"):
        if d.isdigit():
            try:
                st = open(f"/proc/{d}/stat").read()
                ppid = int(st[st.rfind(")") + 2:].split()[1])
                kids.setdefault(ppid, []).append(int(d))
            except Exception:
                pass
    out, todo = [], [pid]
    while todo:
        p = todo.pop()
        out.append(p)
        todo.extend(kids.get(p, []))
    return out


def rss_kb(pid):
    try:
        for line in open(f"/proc/{pid}/status"):
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except Exception:
        pass
    return 0


def fds(pid):
    try:
        return len(os.listdir(f"/proc/{pid}/fd"))
    except Exception:
        return 0


def du(path):
    tot = 0
    for root, _, files in os.walk(path):
        for f in files:
            try:
                tot += os.lstat(os.path.join(root, f)).st_size
            except Exception:
                pass
    return tot


def slope(xs, ys):
    n = len(xs)
    if n < 3:
        return 0.0
    mx, my = sum(xs) / n, sum(ys) / n
    den = sum((x - mx) ** 2 for x in xs) or 1.0
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / den


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--hours", type=float, default=4.0)
    ap.add_argument("--turn-every", type=float, default=180.0, help="seconds between scripted user messages")
    ap.add_argument("--port", type=int, default=47973)
    ap.add_argument("--home", default="/tmp/am-soak")
    ap.add_argument("--out", default="/tmp/am-soak-out")
    ap.add_argument("--bin", default="/tmp/am-bin")
    ap.add_argument("--config", default="arcmate/arcmate.yaml")
    ap.add_argument("--fresh", action="store_true")
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    if a.fresh:
        subprocess.run(["rm", "-rf", a.home])
    env = dict(os.environ, ARCMATE_HOME=a.home, ARCMATE_PORT=str(a.port))
    log = open(os.path.join(a.out, "supervise.log"), "a")
    sup = subprocess.Popen([a.bin, "arcmate", "supervise", "--config", a.config], env=env, stdout=log, stderr=log,
                           start_new_session=True)
    base = f"http://127.0.0.1:{a.port}"
    for _ in range(60):
        try:
            http("GET", base + "/health", timeout=3)
            break
        except Exception:
            time.sleep(1)
    sess = "soak"
    http("POST", base + "/v1/sessions", {"id": sess})
    http("POST", base + f"/v1/sessions/{sess}/messages", {"text":
         "Set up two automations in this conversation: (1) a cron every 10 minutes that appends the current time to "
         "soak/ticks.txt; (2) a cron every 30 minutes that tells me in one line how many lines soak/ticks.txt has. "
         "Then reply 'ready'."})
    csv = open(os.path.join(a.out, "metrics.csv"), "a")
    if csv.tell() == 0:
        csv.write("t_min,serve_pid,rss_kb,fds,children,home_bytes,tree_rss_kb,restarts,turns_sent,replies\n")
    t0 = time.time()
    end = t0 + a.hours * 3600
    next_turn, next_sample, n = t0 + 60, t0, 0
    rnd = random.Random(7)
    errors = 0
    try:
        while time.time() < end:
            now = time.time()
            if now >= next_sample:
                try:
                    st = json.load(open(os.path.join(a.home, "run", "supervisor.json")))
                    sp, restarts = st["child_pid"], st["restarts"]
                except Exception:
                    sp, restarts = 0, -1
                t = tree(sp) if sp else []
                try:
                    msgs = http("GET", base + f"/v1/sessions/{sess}/messages", timeout=20)
                    replies = sum(1 for m in msgs if m["role"] != "user")
                except Exception:
                    replies, errors = -1, errors + 1
                csv.write(f"{(now - t0) / 60:.1f},{sp},{rss_kb(sp)},{fds(sp)},{max(0, len(t) - 1)},{du(a.home)},"
                          f"{sum(rss_kb(p) for p in t)},{restarts},{n},{replies}\n")
                csv.flush()
                next_sample += 60
            if now >= next_turn:
                n += 1
                try:
                    http("POST", base + f"/v1/sessions/{sess}/messages", {"text": rnd.choice(PROMPTS).format(n=n)})
                except Exception:
                    errors += 1
                next_turn += a.turn_every
            time.sleep(1)
    finally:
        os.killpg(sup.pid, 15)
        try:
            sup.wait(30)
        except Exception:
            os.killpg(sup.pid, 9)
    rows = [l.strip().split(",") for l in open(os.path.join(a.out, "metrics.csv")).readlines()[1:]]
    rows = [r for r in rows if len(r) == 10]
    xs = [float(r[0]) / 60 for r in rows]  # hours
    half = len(rows) // 2
    summ = {"samples": len(rows), "hours": a.hours, "turns_sent": n, "http_errors": errors}
    for i, k in [(2, "rss_kb"), (3, "fds"), (4, "children"), (5, "home_bytes"), (6, "tree_rss_kb")]:
        ys = [float(r[i]) for r in rows]
        summ[k] = {"first": ys[0] if ys else 0, "last": ys[-1] if ys else 0, "max": max(ys) if ys else 0,
                   "slope_per_h_all": slope(xs, ys), "slope_per_h_2nd_half": slope(xs[half:], ys[half:])}
    summ["restarts"] = rows[-1][7] if rows else None
    json.dump(summ, open(os.path.join(a.out, "summary.json"), "w"), indent=1)
    print(json.dumps(summ, indent=1))
    try:
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        fig, ax = plt.subplots(4, 1, figsize=(9, 10), sharex=True)
        for axi, (i, lab) in zip(ax, [(2, "serve RSS (MB)"), (3, "open fds"), (4, "child processes"), (5, "home disk (MB)")]):
            ys = [float(r[i]) / (1024 if i == 2 else (1 << 20) if i == 5 else 1) for r in rows]
            axi.plot(xs, ys)
            axi.set_ylabel(lab)
            axi.grid(alpha=.3)
        ax[-1].set_xlabel("hours")
        fig.suptitle("ArcMate soak")
        fig.tight_layout()
        fig.savefig(os.path.join(a.out, "soak.png"), dpi=90)
    except Exception as e:
        print("no plot:", e, file=sys.stderr)


if __name__ == "__main__":
    main()
