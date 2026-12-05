//! O1 spawn_agent. A worker gets `<home>/workers/<name>` (local dir, a git worktree, or a container-stub spec run
//! locally), a port from the file-locked registry, resource limits (setrlimit on process workers, a cgroup v2 group
//! when the host lets us create one, else the recorded ulimit stub `.orch/limits.sh`), and credentials by handle
//! only (`ORCH_CRED_HANDLES`; a value that looks like a raw secret is refused).
//!
//! Launchers: `Runtime` = an ArcMate helper agent (the existing agent loop; its isolated workspace is linked to the
//! worker dir), `Process` = a command (scripts, other harness instances, fake providers in tests), `Prepare` = set
//! up only. Rerun / reassign reuse the stored spec and add the worker's done-list as "skip these".

use super::db::{Orch, Worker};
use super::ports::Ports;
use crate::arcmate::runtime::{Runtime, SpawnOpts};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Isolation {
    #[default]
    Local,
    Worktree,
    ContainerStub,
}

impl Isolation {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_lowercase().replace('_', "-").as_str() {
            "" | "local" => Ok(Self::Local),
            "worktree" | "git-worktree" => Ok(Self::Worktree),
            "container" | "container-stub" => Ok(Self::ContainerStub),
            o => Err(format!("isolation {o:?}: use local, worktree or container-stub")),
        }
    }
    pub fn name(&self) -> &'static str {
        match self { Self::Local => "local", Self::Worktree => "worktree", Self::ContainerStub => "container-stub" }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Limits {
    /// address space, MB (0 = unset)
    pub mem_mb: u64,
    /// CPU seconds (0 = unset)
    pub cpu_s: u64,
    /// open files (0 = unset)
    pub nofile: u64,
    /// max processes in the worker's cgroup (0 = unset; only with cgroups: RLIMIT_NPROC is per user)
    pub pids: u64,
}

impl Limits {
    pub fn from_json(v: &Value) -> Self {
        let n = |k: &str| v[k].as_u64().or_else(|| v[k].as_f64().map(|x| x as u64)).unwrap_or(0);
        Self { mem_mb: n("mem_mb"), cpu_s: n("cpu_s"), nofile: n("nofile"), pids: n("pids") }
    }
    pub fn json(&self) -> Value {
        json!({"mem_mb": self.mem_mb, "cpu_s": self.cpu_s, "nofile": self.nofile, "pids": self.pids})
    }
    /// The ulimit stub (for shells the worker starts itself).
    pub fn ulimit_sh(&self) -> String {
        let mut s = String::from("# resource limits for this worker (source it: . .orch/limits.sh)\n");
        if self.mem_mb > 0 {
            s += &format!("ulimit -v {}\n", self.mem_mb * 1024);
        }
        if self.cpu_s > 0 {
            s += &format!("ulimit -t {}\n", self.cpu_s);
        }
        if self.nofile > 0 {
            s += &format!("ulimit -n {}\n", self.nofile);
        }
        s
    }
}

#[derive(Debug, Clone, Default)]
pub enum Launch {
    /// an ArcMate helper agent in `session` under `parent`
    Runtime { session: String, parent: String },
    /// a process: argv; runs in the workdir with ORCH_* env
    Process { cmd: Vec<String> },
    #[default]
    Prepare,
}

#[derive(Debug, Clone, Default)]
pub struct Spec {
    pub name: String,
    pub display: String,
    pub brief: String,
    pub isolation: Isolation,
    /// model endpoint id from config (runtime launcher); passed as ORCH_MODEL to processes
    pub model: String,
    pub effort: String,
    pub deadline: String,
    pub budget_usd: Option<f64>,
    /// (label, time) pairs; time as in `parse_time`
    pub checkpoints: Vec<(String, String)>,
    pub creds: Vec<String>,
    pub limits: Limits,
    /// source repo for worktree isolation
    pub repo: String,
    pub launch: Launch,
    pub stall_s: f64,
    pub attachments: Vec<String>,
    pub utc_offset_min: i64,
}

/// A credential handle (never a value).
pub fn check_handle(h: &str) -> Result<(), String> {
    let t = h.trim();
    let looks_secret = ["sk-", "sk_", "ghp_", "gho_", "github_pat_", "xox", "AKIA", "AIza", "eyJ"].iter().any(|p| t.starts_with(p))
        || (t.len() >= 32 && !t.contains(':') && t.chars().filter(|c| c.is_ascii_digit()).count() >= 6);
    if looks_secret {
        return Err("credentials are passed by handle only (e.g. custom-cred:<id>@host or a saved credential name); this looks \
                    like a raw secret and was refused".into());
    }
    if t.is_empty() || t.len() > 200 || !t.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:@/".contains(c)) {
        return Err(format!("bad credential handle {t:?}"));
    }
    Ok(())
}

fn git(args: &[&str]) -> Result<String, String> {
    let o = std::process::Command::new("git").args(args).output().map_err(|e| format!("git: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim()))
    }
}

fn prepare_dir(o: &Orch, spec: &Spec, workdir: &Path) -> Result<Value, String> {
    let mut info = json!({});
    match spec.isolation {
        Isolation::Local | Isolation::ContainerStub => std::fs::create_dir_all(workdir).map_err(|e| e.to_string())?,
        Isolation::Worktree => {
            if spec.repo.is_empty() {
                return Err("worktree isolation needs `repo` (a git checkout to branch the worktree from)".into());
            }
            let repo = Path::new(&spec.repo).canonicalize().map_err(|e| format!("repo {}: {e}", spec.repo))?;
            if super::evidence::is_holdout(o, &repo) && super::evidence::holdouts(o).iter().any(|(_, p)| Path::new(p) == repo) {
                return Err("the repo itself is a holdout path".into());
            }
            if !workdir.join(".git").exists() {
                if workdir.exists() && std::fs::read_dir(workdir).map(|mut d| d.next().is_some()).unwrap_or(false) {
                    return Err(format!("{} exists and is not a worktree", workdir.display()));
                }
                let _ = std::fs::remove_dir(workdir);
                git(&["-C", &repo.display().to_string(), "worktree", "add", "--detach", &workdir.display().to_string(), "HEAD"])?;
            }
            // holdout paths inside the repo are removed from the worker's checkout
            let mut removed = vec![];
            for (_, hp) in super::evidence::holdouts(o) {
                if let Ok(rel) = Path::new(&hp).strip_prefix(&repo) {
                    let p = workdir.join(rel);
                    if p.exists() {
                        let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
                        removed.push(rel.display().to_string());
                    }
                }
            }
            info["worktree_of"] = json!(repo.display().to_string());
            info["holdout_removed"] = json!(removed);
        }
    }
    let od = workdir.join(".orch");
    for d in ["inbox", "outbox"] {
        std::fs::create_dir_all(od.join(d)).map_err(|e| e.to_string())?;
    }
    if !od.join("done.txt").exists() {
        std::fs::write(od.join("done.txt"), "").map_err(|e| e.to_string())?;
    }
    std::fs::write(od.join("limits.sh"), spec.limits.ulimit_sh()).map_err(|e| e.to_string())?;
    if spec.isolation == Isolation::ContainerStub {
        let c = json!({"image": "arcmate-worker:local", "workdir": "/work", "mounts": [{"host": workdir.display().to_string(), "container": "/work", "rw": true}],
                       "excluded_mounts": super::evidence::holdouts(o).into_iter().map(|(_, p)| p).filter(|p| !p.is_empty()).collect::<Vec<_>>(),
                       "limits": spec.limits.json(), "network": "default",
                       "note": "container runtime not wired on this host: the worker runs locally with the same dir, port and limits"});
        std::fs::write(od.join("container.json"), serde_json::to_string_pretty(&c).unwrap_or_default()).map_err(|e| e.to_string())?;
        info["container"] = json!("stub: spec in .orch/container.json, ran locally");
    }
    Ok(info)
}

/// The header every worker brief starts with.
pub fn header(w: &Worker, creds: &[String], skip: &[String], off: i64) -> String {
    // an agent's shell may see its workspace under another path (a sandbox mount): tell it to use relative paths
    let wd = if w.launch["kind"] == "runtime" { "your workspace = the current directory (use relative paths like out/x.jsonl; \
                                                the orchestrator recounts results there)".to_string() } else { w.workdir.clone() };
    let mut h = format!("[worker {} · attempt {}] Workdir: {wd} · Port: {}", w.name, w.attempt, w.port);
    if w.deadline > 0.0 {
        h += &format!(" · Deadline: {} (UTC{:+}min)", super::fmt_time(w.deadline, off), off);
    }
    if w.budget_usd > 0.0 {
        h += &format!(" · Budget: ${:.2}", w.budget_usd);
    }
    h += "\nReport with orch_report: kind=checkpoint label=<name> at each checkpoint, kind=done items=[...] as items finish \
          (also listed in .orch/done.txt), kind=final with the result count when finished.";
    if !creds.is_empty() {
        h += &format!("\nCredentials (handles only, use them through the credential runner): {}", creds.join(", "));
    }
    if !skip.is_empty() {
        h += &format!("\nAlready done by an earlier attempt (skip these): {}", skip.join(", "));
    }
    h
}

#[cfg(target_os = "linux")]
fn try_cgroup(name: &str, l: &Limits, pid: u32) -> Option<String> {
    if l.mem_mb == 0 && l.pids == 0 {
        return None;
    }
    let base = Path::new("/sys/fs/cgroup");
    if !base.join("cgroup.controllers").exists() {
        return None;
    }
    let g = base.join(format!("arcmate-{name}"));
    std::fs::create_dir_all(&g).ok()?;
    if l.mem_mb > 0 {
        std::fs::write(g.join("memory.max"), (l.mem_mb * 1024 * 1024).to_string()).ok()?;
    }
    if l.pids > 0 {
        let _ = std::fs::write(g.join("pids.max"), l.pids.to_string());
    }
    std::fs::write(g.join("cgroup.procs"), pid.to_string()).ok()?;
    Some(g.display().to_string())
}
#[cfg(not(target_os = "linux"))]
fn try_cgroup(_name: &str, _l: &Limits, _pid: u32) -> Option<String> {
    None
}

fn start_process(o: &Orch, w: &Worker, cmd: &[String], env: &[(String, String)], l: &Limits) -> Result<(i64, Value), String> {
    let (prog, args) = cmd.split_first().ok_or("command is empty")?;
    let log = std::fs::OpenOptions::new().create(true).append(true).open(w.orch_dir().join("log.txt")).map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new(prog);
    c.args(args).current_dir(&w.workdir).stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log);
    for (k, v) in env {
        c.env(k, v);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let l2 = l.clone();
        unsafe {
            c.pre_exec(move || {
                let set = |res, v: u64| {
                    if v > 0 {
                        let r = libc::rlimit { rlim_cur: v as libc::rlim_t, rlim_max: v as libc::rlim_t };
                        libc::setrlimit(res, &r);
                    }
                };
                set(libc::RLIMIT_AS, l2.mem_mb * 1024 * 1024);
                set(libc::RLIMIT_CPU, l2.cpu_s);
                set(libc::RLIMIT_NOFILE, l2.nofile);
                // own process group, so interrupt/kill reaches the worker's children
                libc::setpgid(0, 0);
                Ok(())
            });
        }
    }
    let child = c.spawn().map_err(|e| format!("start {prog}: {e}"))?;
    let pid = child.id();
    let cg = try_cgroup(&w.name, l, pid);
    o.children.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(w.name.clone(), child);
    Ok((pid as i64, json!({"rlimits": l.json(), "cgroup": cg})))
}

/// Spawn a worker (lints the brief first; a rejected brief creates nothing).
pub fn spawn(o: &Orch, r: Option<&Arc<Runtime>>, spec: &Spec) -> Result<Worker, String> {
    spawn_attempt(o, r, spec, 1, &[])
}

fn spawn_attempt(o: &Orch, r: Option<&Arc<Runtime>>, spec: &Spec, attempt: i64, skip: &[String]) -> Result<Worker, String> {
    if !super::valid_name(&spec.name) {
        return Err(format!("bad worker name {:?}: letters, digits, '-' or '_' (max 64)", spec.name));
    }
    if let Some(w) = o.worker(&spec.name) {
        if attempt == 1 && !w.finished() && w.status != "prepared" {
            return Err(format!("worker {} already exists ({}); message it, or rerun/reassign it", w.name, w.status));
        }
    }
    let t = super::now();
    let lint = super::brief::lint(&spec.brief, &spec.deadline, spec.budget_usd, t, spec.utc_offset_min)?;
    for h in &spec.creds {
        check_handle(h)?;
    }
    let workdir = o.home.join("workers").join(&spec.name);
    if super::evidence::is_holdout(o, &workdir) {
        return Err("the worker dir overlaps a holdout path".into());
    }
    let info = prepare_dir(o, spec, &workdir)?;
    let workdir = workdir.canonicalize().unwrap_or(workdir);
    // attachments are copied in (holdout refused)
    let mut copied = vec![];
    for a in &spec.attachments {
        let p = PathBuf::from(a);
        if super::evidence::is_holdout(o, &p) {
            return Err(format!("attachment {a} is a holdout path"));
        }
        let dst_dir = workdir.join("in");
        std::fs::create_dir_all(&dst_dir).map_err(|e| e.to_string())?;
        let dst = dst_dir.join(p.file_name().ok_or(format!("bad attachment {a}"))?);
        std::fs::copy(&p, &dst).map_err(|e| format!("{a}: {e}"))?;
        copied.push(dst.display().to_string());
    }
    let ports = Ports::new(&o.dir);
    let port = ports.allocate(&spec.name, 0)?;
    let deadline = lint.deadline.unwrap_or(0.0);
    let launch = match &spec.launch {
        Launch::Runtime { session, parent } => json!({"kind": "runtime", "session": session, "parent": parent,
                                                     "path": format!("{}/{}", parent.trim_end_matches('/'), spec.name)}),
        Launch::Process { cmd } => json!({"kind": "process", "cmd": cmd}),
        Launch::Prepare => json!({"kind": "prepare"}),
    };
    let mut meta = json!({"creds": spec.creds, "limits": spec.limits.json(), "repo": spec.repo, "attachments": copied,
                          "warnings": lint.warnings, "budget_tokens": lint.budget_tokens, "utc_offset_min": spec.utc_offset_min,
                          "checkpoints": spec.checkpoints, "deadline_text": spec.deadline});
    if let Value::Object(m) = info {
        for (k, v) in m {
            meta[k] = v;
        }
    }
    let (session, parent) = match &spec.launch {
        Launch::Runtime { session, parent } => (session.clone(), parent.clone()),
        _ => (String::new(), String::new()),
    };
    let display = if spec.display.is_empty() { spec.name.clone() } else { spec.display.clone() };
    let stall = if spec.stall_s > 0.0 { spec.stall_s } else { 900.0 };
    o.tx(&[
        ("INSERT OR REPLACE INTO orch_workers (name, display, session, parent, brief, isolation, model, effort, workdir, port, pid, \
          status, attempt, deadline, budget_usd, stall_s, misses, escalated, last_activity, created, launch, meta) \
          VALUES (?,?,?,?,?,?,?,?,?,?,0,'starting',?,?,?,?,0,0,?,?,?,?)",
         vec![spec.name.as_str().into(), display.as_str().into(), session.as_str().into(), parent.as_str().into(), spec.brief.as_str().into(),
              spec.isolation.name().into(), spec.model.as_str().into(), spec.effort.as_str().into(), workdir.display().to_string().into(),
              (port as i64).into(), attempt.into(), deadline.into(), lint.budget_usd.unwrap_or(0.0).into(), stall.into(), t.into(), t.into(),
              launch.to_string().into(), meta.to_string().into()]),
        ("DELETE FROM orch_checkpoints WHERE worker=?", vec![spec.name.as_str().into()]),
    ])?;
    for (label, at) in &spec.checkpoints {
        let due = super::parse_time(at, t, spec.utc_offset_min).ok_or(format!("checkpoint {label}: bad time {at:?} (HH:MM, +30m, unix)"))?;
        o.x("INSERT OR REPLACE INTO orch_checkpoints (worker, label, due) VALUES (?,?,?)", &[spec.name.as_str().into(), label.as_str().into(), due.into()])?;
    }
    let mut w = o.worker(&spec.name).ok_or("worker row missing")?;
    let head = header(&w, &spec.creds, skip, spec.utc_offset_min);
    let full = format!("{head}\n\n{}", spec.brief);
    std::fs::write(w.orch_dir().join("brief.md"), &full).map_err(|e| e.to_string())?;
    let env: Vec<(String, String)> = vec![
        ("ORCH_NAME".into(), w.name.clone()), ("ORCH_WORKDIR".into(), w.workdir.clone()), ("ORCH_PORT".into(), port.to_string()),
        ("ORCH_ATTEMPT".into(), attempt.to_string()), ("ORCH_MODEL".into(), spec.model.clone()),
        ("ORCH_CRED_HANDLES".into(), spec.creds.join(",")), ("ORCH_DEADLINE".into(), (deadline as i64).to_string()),
        ("ORCH_BUDGET_USD".into(), lint.budget_usd.unwrap_or(0.0).to_string()), ("ORCH_SKIP".into(), skip.join("\n")),
    ];
    std::fs::write(w.orch_dir().join("env.json"), json!(env.iter().cloned().collect::<std::collections::BTreeMap<_, _>>()).to_string())
        .map_err(|e| e.to_string())?;

    let res: Result<(i64, String, Value), String> = match &spec.launch {
        Launch::Prepare => Ok((0, "prepared".into(), json!({}))),
        Launch::Process { cmd } => start_process(o, &w, cmd, &env, &spec.limits).map(|(p, i)| (p, "running".into(), i)),
        Launch::Runtime { session, parent } => {
            let r = r.ok_or("the runtime launcher needs a running ArcMate")?;
            // the runtime puts an isolated helper in <session workdir>/.agents/<name>; point that at the worker dir
            let link = r.session_workdir(session).join(".agents").join(&spec.name);
            if !link.exists() {
                if let Some(p) = link.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                #[cfg(unix)]
                std::os::unix::fs::symlink(&w.workdir, &link).map_err(|e| format!("link workdir: {e}"))?;
            }
            if let Some(a) = r.agent(session, &w.agent_path()) {
                if !a.closed.load(std::sync::atomic::Ordering::SeqCst) {
                    let _ = r.interrupt(session, &a.path, true);
                }
            }
            let mut text = full.clone();
            if !copied.is_empty() {
                text += &format!("\n\nInput files: {}", copied.join(", "));
            }
            let opts = SpawnOpts { model: (!spec.model.is_empty()).then(|| spec.model.clone()), effort: (!spec.effort.is_empty()).then(|| spec.effort.clone()),
                                   isolated: Some(true), name: Some(display.clone()), attachments: vec![] };
            r.spawn(session, parent, &spec.name, &text, opts).map(|_| (std::process::id() as i64, "running".into(),
                json!({"limits": "ulimit stub .orch/limits.sh (in-process agent; the guard watchdog's RAM policy applies)"})))
        }
    };
    match res {
        Ok((pid, status, li)) => {
            let _ = o.x("UPDATE orch_workers SET pid=?, status=? WHERE name=?", &[pid.into(), status.as_str().into(), spec.name.as_str().into()]);
            if pid > 0 && pid != std::process::id() as i64 {
                let _ = ports.set_pid(&spec.name, pid);
            }
            let mut m = w.meta.clone();
            m["launch_info"] = li;
            let _ = o.x("UPDATE orch_workers SET meta=? WHERE name=?", &[m.to_string().into(), spec.name.as_str().into()]);
            o.event(&spec.name, "spawned", &format!("attempt {attempt} {} pid {pid} port {port}", spec.isolation.name()));
            w = o.worker(&spec.name).ok_or("worker row missing")?;
            Ok(w)
        }
        Err(e) => {
            o.set_status(&spec.name, "failed");
            let _ = ports.release(&spec.name);
            o.event(&spec.name, "spawn_failed", &e);
            Err(e)
        }
    }
}

/// Rebuild a worker's spec from its row.
pub fn spec_of(w: &Worker) -> Spec {
    let launch = match w.launch["kind"].as_str() {
        Some("runtime") => Launch::Runtime { session: w.session.clone(), parent: w.parent.clone() },
        Some("process") => Launch::Process { cmd: w.launch["cmd"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() },
        _ => Launch::Prepare,
    };
    let strs = |k: &str| w.meta[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    Spec { name: w.name.clone(), display: w.display.clone(), brief: w.brief.clone(), isolation: Isolation::parse(&w.isolation).unwrap_or_default(),
           model: w.model.clone(), effort: w.effort.clone(),
           deadline: if w.deadline > super::now() { format!("{}", w.deadline as i64) } else { "+30m".into() },
           budget_usd: (w.budget_usd > 0.0).then_some(w.budget_usd), checkpoints: vec![], creds: strs("creds"),
           limits: Limits::from_json(&w.meta["limits"]), repo: w.meta["repo"].as_str().unwrap_or("").into(), launch, stall_s: w.stall_s,
           attachments: vec![], utc_offset_min: w.meta["utc_offset_min"].as_i64().unwrap_or(0) }
}

/// Rerun a dead/stuck worker in place (attempt + 1), or reassign its remaining work to `to` (a new worker that gets
/// the done-list). Done items are passed as "skip these" (brief header + ORCH_SKIP).
pub fn rerun(o: &Orch, r: Option<&Arc<Runtime>>, name: &str, to: Option<&str>) -> Result<Worker, String> {
    let w = o.worker(name).ok_or(format!("no worker {name}"))?;
    stop(o, r, &w, false);
    let done = w.done_list();
    let mut spec = spec_of(&w);
    let attempt = match to {
        Some(n) if n != name => {
            spec.name = n.to_string();
            spec.display = n.to_string();
            let nd = o.home.join("workers").join(n).join(".orch");
            std::fs::create_dir_all(&nd).map_err(|e| e.to_string())?;
            std::fs::write(nd.join("done.txt"), done.join("\n") + if done.is_empty() { "" } else { "\n" }).map_err(|e| e.to_string())?;
            o.set_status(name, "reassigned");
            o.event(name, "reassigned", &format!("to {n}, {} done items skipped", done.len()));
            1
        }
        _ => w.attempt + 1,
    };
    let _ = Ports::new(&o.dir).release(name);
    spawn_attempt(o, r, &spec, attempt, &done)
}

/// Stop a worker: process group SIGTERM (SIGKILL if `kill`), or interrupt + close the runtime agent.
pub fn stop(o: &Orch, r: Option<&Arc<Runtime>>, w: &Worker, kill: bool) {
    match w.launch["kind"].as_str() {
        Some("process") => {
            #[cfg(unix)]
            if w.pid > 0 && super::pid_alive(w.pid) {
                unsafe {
                    libc::kill(-(w.pid as libc::pid_t), if kill { libc::SIGKILL } else { libc::SIGTERM });
                }
            }
            let ch = o.children.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&w.name);
            if let Some(mut c) = ch {
                let _ = c.try_wait();
            }
        }
        Some("runtime") => {
            if let Some(r) = r {
                let _ = r.interrupt(&w.session, &w.agent_path(), true);
            }
        }
        _ => {}
    }
}

/// A worker's process / agent state. Exited process workers are reaped here (exit code kept in the event log).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Liveness {
    Alive,
    /// exited: Some(code) when known (None = killed by a signal, or not our child)
    Exited(Option<i32>),
}

pub fn poll(o: &Orch, r: Option<&Arc<Runtime>>, w: &Worker) -> Liveness {
    match w.launch["kind"].as_str() {
        Some("process") => {
            let mut m = o.children.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(c) = m.get_mut(&w.name) {
                match c.try_wait() {
                    Ok(Some(st)) => {
                        m.remove(&w.name);
                        o.event(&w.name, "exited", &format!("{st}"));
                        return Liveness::Exited(st.code());
                    }
                    Ok(None) => return Liveness::Alive,
                    Err(_) => {}
                }
            }
            if super::pid_alive(w.pid) { Liveness::Alive } else { Liveness::Exited(None) }
        }
        Some("runtime") => {
            let a = r.and_then(|r| r.agent(&w.session, &w.agent_path()));
            match a {
                Some(a) if !a.closed.load(std::sync::atomic::Ordering::SeqCst) => Liveness::Alive,
                // no runtime (CLI/tests): unknown, treat as alive
                None if r.is_none() => Liveness::Alive,
                _ => Liveness::Exited(None),
            }
        }
        _ => Liveness::Alive,
    }
}
