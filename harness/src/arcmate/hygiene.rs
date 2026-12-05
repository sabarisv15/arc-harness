//! S4 long-run hygiene: a background task that keeps a long-lived ArcMate process healthy.
//!
//! Every `interval_s` (default 60 s) it:
//!  1. appends a sample `{ts, rss_kb, fds, children, threads, disk_bytes: {dir: bytes}}` to
//!     `<home>/run/metrics.ndjson` (rotated at 10 MB, 3 old files kept: `.1` .. `.3`);
//!  2. enforces disk quotas per class (logs 200 MB, tmp 1 GB, screenshots/media 500 MB by default), deleting the
//!     oldest files first down to 90 % of the quota. It never deletes files this process has open, sqlite/db/journal
//!     files, or files modified in the last `min_age_s`;
//!  3. reaps orphaned children of *this* ArcMate only. At `spawn` the process exports
//!     `ARCMATE_TREE=<home-tag>:<pid>`; every child inherits it (even after it is re-parented to init), so the reaper
//!     reads `/proc/<pid>/environ` of same-uid processes and never touches anything else. A tree process is reaped
//!     (SIGTERM, then SIGKILL after `kill_grace_s`) when it is
//!       - orphaned: its parent chain no longer reaches this process (re-parented to init/a subreaper), or
//!       - stale: it carries the marker of an earlier ArcMate run on the same home (crashed/restarted), or
//!       - overdue: a browser/tool binary (`reap_names`) older than `tool_timeout_s`.
//!
//!     Long-lived services (deployed apps, Xvfb desktops, the persistent browser driver) are spawned with
//!     `ARCMATE_HYGIENE_KEEP=1` (see [`KEEP_ENV`]) or registered with [`keep`]; they are only reaped when stale and
//!     `reap_stale_services` is on. Processes are matched by (pid, starttime) so pid reuse is never hit.
//!  4. publishes the last sample and counters through [`snapshot`] (for `/health`).
//!
//! Everything is read from `/proc`; on systems without it the sampler still writes rss/fds as null.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const TREE_ENV: &str = "ARCMATE_TREE";
/// Set this on long-lived service children (inherited by their descendants) to exempt them from orphan/age reaping.
pub const KEEP_ENV: &str = "ARCMATE_HYGIENE_KEEP";

#[derive(Clone, Debug)]
pub struct Quota {
    pub class: String,
    /// paths relative to home (or absolute); a `*` segment matches any one directory name
    pub dirs: Vec<String>,
    pub max_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct HygieneCfg {
    pub interval_s: u64,
    pub metrics_max_bytes: u64,
    pub metrics_keep: usize,
    pub quotas: Vec<Quota>,
    /// files younger than this are never evicted (in-flight writes)
    pub min_age_s: u64,
    pub reap: bool,
    pub tool_timeout_s: u64,
    /// orphans younger than this are left alone (a detaching child may still be re-parenting)
    pub orphan_grace_s: u64,
    pub kill_grace_s: u64,
    pub reap_names: Vec<String>,
    pub reap_stale_services: bool,
    /// top-level dirs (relative to home) whose size goes into each sample; empty = every top-level entry
    pub disk_dirs: Vec<String>,
}

impl Default for HygieneCfg {
    fn default() -> Self {
        let q = |c: &str, d: &[&str], mb: u64| Quota { class: c.into(), dirs: d.iter().map(|x| x.to_string()).collect(), max_bytes: mb << 20 };
        Self {
            interval_s: 60,
            metrics_max_bytes: 10 << 20,
            metrics_keep: 3,
            quotas: vec![
                q("logs", &["harness/debug", "harness/trajectories", "logs", "run/logs", "media_desktop/deploy/*/logs", "media_desktop/ports"], 200),
                q("tmp", &["tmp", "harness/spill", "harness/sandbox-home/*-tmp", "media_desktop/tmp"], 1024),
                q("media", &["workspaces/*/.screens", "workspaces/*/.renders", "media_desktop/screens", "media_desktop/renders"], 500),
            ],
            min_age_s: 60,
            reap: true,
            tool_timeout_s: 1800,
            orphan_grace_s: 30,
            kill_grace_s: 5,
            reap_names: ["chrome", "chromium", "chromium-browse", "headless_shell", "chrome_crashpad", "soffice", "soffice.bin", "oosplash",
                         "ffmpeg", "ffprobe", "pdftoppm", "pdftotext", "xdotool", "import", "convert", "magick", "espeak-ng", "curl", "wget"]
                .iter().map(|s| s.to_string()).collect(),
            reap_stale_services: false,
            disk_dirs: vec![],
        }
    }
}

impl HygieneCfg {
    /// Overrides from a JSON block (e.g. `extensions.hygiene` in arcmate.yaml): any field above, quotas as
    /// `{"logs_mb": 200, "tmp_mb": 1024, "media_mb": 500}`.
    pub fn from_json(v: &Value) -> Self {
        let mut c = Self::default();
        let u = |k: &str| v.get(k).and_then(Value::as_u64);
        if let Some(x) = u("interval_s") { c.interval_s = x.max(5); }
        if let Some(x) = u("metrics_max_mb") { c.metrics_max_bytes = x.max(1) << 20; }
        if let Some(x) = u("metrics_keep") { c.metrics_keep = x as usize; }
        if let Some(x) = u("min_age_s") { c.min_age_s = x; }
        if let Some(x) = u("tool_timeout_s") { c.tool_timeout_s = x; }
        if let Some(x) = u("orphan_grace_s") { c.orphan_grace_s = x; }
        if let Some(x) = u("kill_grace_s") { c.kill_grace_s = x; }
        if let Some(b) = v.get("reap").and_then(Value::as_bool) { c.reap = b; }
        if let Some(b) = v.get("reap_stale_services").and_then(Value::as_bool) { c.reap_stale_services = b; }
        for q in c.quotas.iter_mut() {
            if let Some(mb) = u(&format!("{}_mb", q.class)) { q.max_bytes = mb << 20; }
        }
        c
    }
}

// ------------------------------------------------------------------ state for /health

#[derive(Default)]
struct State {
    last: Value,
    ticks: u64,
    evicted_files: u64,
    evicted_bytes: u64,
    reaped: Vec<Value>,
    errors: Vec<String>,
    started: u64,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

fn kept() -> &'static Mutex<HashSet<u32>> {
    static K: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    K.get_or_init(Default::default)
}

fn tracked() -> &'static Mutex<HashSet<u32>> {
    static T: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    T.get_or_init(Default::default)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Exempt a long-lived service pid (and its descendants) from orphan/age reaping.
pub fn keep(pid: u32) {
    lock(kept()).insert(pid);
}

/// Count a spawned child's process group as ours even if it was started without the inherited marker env.
pub fn track(pgid: u32) {
    lock(tracked()).insert(pgid);
}

/// Last sample plus counters, for `/health`.
pub fn snapshot() -> Value {
    let s = lock(state());
    json!({"running": s.ticks > 0 || s.started > 0, "started": s.started, "ticks": s.ticks, "last": s.last,
           "evicted_files": s.evicted_files, "evicted_bytes": s.evicted_bytes,
           "reaped_recent": s.reaped.iter().rev().take(10).cloned().collect::<Vec<_>>(),
           "errors_recent": s.errors.iter().rev().take(5).cloned().collect::<Vec<_>>()})
}

fn now_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn home_tag(home: &Path) -> String {
    let mut h = sha1_smol::Sha1::new();
    h.update(home.to_string_lossy().as_bytes());
    h.digest().to_string()[..8].to_string()
}

/// Start the hygiene task (once per process). Exports the tree marker so every later child inherits it.
pub fn spawn(rt_home: PathBuf, cfg: HygieneCfg) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let me = std::process::id();
    let tag = home_tag(&rt_home);
    // set before any further children are spawned; the value is only read by our own reaper
    std::env::set_var(TREE_ENV, format!("{tag}:{me}"));
    lock(state()).started = now_s();
    tokio::spawn(async move {
        let mut iv = tokio::time::interval(Duration::from_secs(cfg.interval_s.max(5)));
        iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            iv.tick().await;
            let (h, c, t) = (rt_home.clone(), cfg.clone(), tag.clone());
            // blocking fs and /proc work off the runtime threads, bounded so a hung fs can't wedge the loop
            let r = tokio::time::timeout(Duration::from_secs(cfg.interval_s.max(5) * 2 + cfg.kill_grace_s),
                                         tokio::task::spawn_blocking(move || tick(&h, &c, &t, me, Path::new("/proc")))).await;
            let err = match r {
                Err(_) => Some("hygiene tick timed out".to_string()),
                Ok(Err(e)) => Some(e.to_string()),
                Ok(Ok(Err(e))) => Some(e),
                Ok(Ok(Ok(_))) => None,
            };
            if let Some(e) = err {
                let mut s = lock(state());
                s.errors.push(format!("{}: {e}", now_s()));
                if s.errors.len() > 50 {
                    s.errors.remove(0);
                }
            }
        }
    });
}

/// One pass: sample, quotas, reap. Public for tests and for an on-demand `/health?deep=1`.
pub fn tick(home: &Path, cfg: &HygieneCfg, tag: &str, me: u32, proc_root: &Path) -> Result<Value, String> {
    let open = open_files(proc_root, me);
    let mut evicted = (0u64, 0u64);
    for q in &cfg.quotas {
        let (n, b) = enforce_quota(home, q, &open, cfg.min_age_s);
        evicted.0 += n;
        evicted.1 += b;
    }
    let mut reaped = vec![];
    if cfg.reap {
        reaped = reap(proc_root, me, tag, cfg);
    }
    let procs = scan(proc_root, my_uid(proc_root, me));
    let tree = procs.iter().filter(|p| p.pid != me && classify(p, &procs, me, tag) != Membership::Foreign).count();
    let sample = json!({
        "ts": now_s(),
        "rss_kb": status_field(proc_root, me, "VmRSS:"),
        "threads": status_field(proc_root, me, "Threads:"),
        "fds": std::fs::read_dir(proc_root.join(me.to_string()).join("fd")).ok().map(|d| d.count()),
        "children": tree,
        "disk_bytes": disk_usage(home, &cfg.disk_dirs),
        "evicted": {"files": evicted.0, "bytes": evicted.1},
        "reaped": reaped.len(),
    });
    let run = home.join("run");
    std::fs::create_dir_all(&run).map_err(|e| e.to_string())?;
    append_rotating(&run.join("metrics.ndjson"), &format!("{sample}\n"), cfg.metrics_max_bytes, cfg.metrics_keep).map_err(|e| e.to_string())?;
    let mut s = lock(state());
    s.ticks += 1;
    s.evicted_files += evicted.0;
    s.evicted_bytes += evicted.1;
    s.reaped.extend(reaped);
    let n = s.reaped.len();
    if n > 100 {
        s.reaped.drain(..n - 100);
    }
    s.last = sample.clone();
    Ok(sample)
}

// ------------------------------------------------------------------ metrics file

/// Append `line`; when the file would pass `max` bytes, shift `f` -> `f.1` -> ... -> `f.keep` (oldest dropped).
pub fn append_rotating(f: &Path, line: &str, max: u64, keep: usize) -> std::io::Result<()> {
    use std::io::Write;
    let len = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
    if len > 0 && len + line.len() as u64 > max {
        let name = |k: usize| PathBuf::from(format!("{}.{k}", f.display()));
        if keep == 0 {
            std::fs::remove_file(f)?;
        } else {
            let _ = std::fs::remove_file(name(keep));
            for k in (1..keep).rev() {
                let _ = std::fs::rename(name(k), name(k + 1));
            }
            std::fs::rename(f, name(1))?;
        }
    }
    std::fs::OpenOptions::new().create(true).append(true).open(f)?.write_all(line.as_bytes())
}

fn status_field(proc_root: &Path, pid: u32, key: &str) -> Option<u64> {
    let s = std::fs::read_to_string(proc_root.join(pid.to_string()).join("status")).ok()?;
    s.lines().find(|l| l.starts_with(key))?.split_whitespace().nth(1)?.parse().ok()
}

fn my_uid(proc_root: &Path, me: u32) -> Option<u32> {
    let s = std::fs::read_to_string(proc_root.join(me.to_string()).join("status")).ok()?;
    s.lines().find(|l| l.starts_with("Uid:"))?.split_whitespace().nth(1)?.parse().ok()
}

/// Bytes per top-level dir of home (bounded walk).
fn disk_usage(home: &Path, dirs: &[String]) -> Value {
    let mut m = serde_json::Map::new();
    let names: Vec<String> = if dirs.is_empty() {
        std::fs::read_dir(home).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default()
    } else {
        dirs.to_vec()
    };
    for n in names {
        let mut budget = 200_000usize;
        m.insert(n.clone(), json!(du(&home.join(&n), &mut budget)));
    }
    Value::Object(m)
}

fn du(p: &Path, budget: &mut usize) -> u64 {
    let Ok(md) = std::fs::symlink_metadata(p) else { return 0 };
    if md.is_file() {
        return md.len();
    }
    if !md.is_dir() {
        return 0;
    }
    let mut t = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            t += du(&e.path(), budget);
        }
    }
    t
}

// ------------------------------------------------------------------ quotas

#[derive(Clone, Debug)]
pub struct FileInfo {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: u64,
}

/// Never evicted: sqlite / db / journal / wal files (the store and the run journal).
pub fn is_protected_name(p: &Path) -> bool {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    n.ends_with(".sqlite") || n.ends_with(".sqlite-wal") || n.ends_with(".sqlite-shm") || n.ends_with(".db") || n.ends_with(".db-wal")
        || n.ends_with(".db-shm") || n.ends_with("-journal") || n.contains("journal") || n == "metrics.ndjson" || n.ends_with(".lock")
        || n.ends_with(".sock")
}

/// Choose files to delete, oldest first, until the total is at or below `target`. Protected and open files stay.
pub fn plan_eviction(files: &[FileInfo], target: u64, open: &HashSet<PathBuf>, now: u64, min_age_s: u64) -> Vec<PathBuf> {
    let total: u64 = files.iter().map(|f| f.size).sum();
    if total <= target {
        return vec![];
    }
    let mut cand: Vec<&FileInfo> = files.iter()
        .filter(|f| !is_protected_name(&f.path) && !open.contains(&f.path) && now.saturating_sub(f.mtime) >= min_age_s)
        .collect();
    cand.sort_by(|a, b| a.mtime.cmp(&b.mtime).then(b.size.cmp(&a.size)));
    let mut over = total - target;
    let mut out = vec![];
    for f in cand {
        if over == 0 {
            break;
        }
        out.push(f.path.clone());
        over = over.saturating_sub(f.size);
    }
    out
}

/// Expand `a/*/b` patterns under home.
pub fn expand(home: &Path, pat: &str) -> Vec<PathBuf> {
    let base = if Path::new(pat).is_absolute() { PathBuf::from("/") } else { home.to_path_buf() };
    let mut cur = vec![base];
    for seg in pat.split('/').filter(|s| !s.is_empty()) {
        let mut next = vec![];
        for d in cur {
            if seg.contains('*') {
                let (pre, suf) = seg.split_once('*').unwrap_or((seg, ""));
                if let Ok(rd) = std::fs::read_dir(&d) {
                    for e in rd.flatten() {
                        let n = e.file_name().to_string_lossy().to_string();
                        if n.starts_with(pre) && n.ends_with(suf) && e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                            next.push(e.path());
                        }
                    }
                }
            } else {
                next.push(d.join(seg));
            }
        }
        cur = next;
    }
    cur.into_iter().filter(|p| p.is_dir()).collect()
}

fn list_files(dir: &Path, out: &mut Vec<FileInfo>, budget: &mut usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let Ok(md) = e.path().symlink_metadata() else { continue };
        if md.is_dir() {
            list_files(&e.path(), out, budget);
        } else if md.is_file() {
            let mtime = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            out.push(FileInfo { path: e.path(), size: md.len(), mtime });
        }
    }
}

/// Enforce one quota; returns (files, bytes) deleted. Deletes down to 90 % of the quota so it doesn't churn.
pub fn enforce_quota(home: &Path, q: &Quota, open: &HashSet<PathBuf>, min_age_s: u64) -> (u64, u64) {
    let mut files = vec![];
    let mut budget = 500_000usize;
    let mut seen = HashSet::new();
    for pat in &q.dirs {
        for d in expand(home, pat) {
            if seen.insert(d.clone()) {
                list_files(&d, &mut files, &mut budget);
            }
        }
    }
    let total: u64 = files.iter().map(|f| f.size).sum();
    if total <= q.max_bytes {
        return (0, 0);
    }
    let plan = plan_eviction(&files, q.max_bytes / 10 * 9, open, now_s(), min_age_s);
    let size: HashMap<&PathBuf, u64> = files.iter().map(|f| (&f.path, f.size)).collect();
    let (mut n, mut b) = (0, 0);
    for p in &plan {
        if std::fs::remove_file(p).is_ok() {
            n += 1;
            b += size.get(p).copied().unwrap_or(0);
        }
    }
    (n, b)
}

/// Files the given process holds open (resolved fd links).
pub fn open_files(proc_root: &Path, pid: u32) -> HashSet<PathBuf> {
    let mut s = HashSet::new();
    if let Ok(rd) = std::fs::read_dir(proc_root.join(pid.to_string()).join("fd")) {
        for e in rd.flatten() {
            if let Ok(t) = std::fs::read_link(e.path()) {
                s.insert(t);
            }
        }
    }
    s
}

// ------------------------------------------------------------------ processes

#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub comm: String,
    pub ppid: u32,
    pub pgrp: u32,
    /// start time in clock ticks since boot
    pub start: u64,
    pub uid: Option<u32>,
    /// value of ARCMATE_TREE in its environment, if readable
    pub marker: Option<String>,
    pub keep: bool,
}

/// Parse `/proc/<pid>/stat` (comm may contain spaces and parentheses).
pub fn parse_stat(s: &str) -> Option<(u32, String, u32, u32, u64)> {
    let open = s.find('(')?;
    let close = s.rfind(')')?;
    let pid = s[..open].trim().parse().ok()?;
    let comm = s[open + 1..close].to_string();
    let f: Vec<&str> = s[close + 1..].split_whitespace().collect();
    // f[0]=state f[1]=ppid f[2]=pgrp ... f[19]=starttime
    Some((pid, comm, f.get(1)?.parse().ok()?, f.get(2)?.parse().ok()?, f.get(19)?.parse().ok()?))
}

/// All processes of `uid` (or every readable one when uid is unknown).
pub fn scan(proc_root: &Path, uid: Option<u32>) -> Vec<Proc> {
    let mut v = vec![];
    let Ok(rd) = std::fs::read_dir(proc_root) else { return v };
    for e in rd.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let dir = e.path();
        let Some((pid2, comm, ppid, pgrp, start)) = std::fs::read_to_string(dir.join("stat")).ok().as_deref().and_then(parse_stat) else { continue };
        if pid2 != pid {
            continue;
        }
        let puid = std::fs::read_to_string(dir.join("status")).ok().and_then(|s| {
            s.lines().find(|l| l.starts_with("Uid:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|x| x.parse().ok())
        });
        if uid.is_some() && puid != uid {
            continue; // other users' processes are never considered
        }
        let env = std::fs::read(dir.join("environ")).unwrap_or_default();
        let mut marker = None;
        let mut keep = false;
        for kv in env.split(|b| *b == 0) {
            let kv = String::from_utf8_lossy(kv);
            if let Some(v) = kv.strip_prefix(&format!("{TREE_ENV}=")) {
                marker = Some(v.to_string());
            } else if kv == format!("{KEEP_ENV}=1") {
                keep = true;
            }
        }
        v.push(Proc { pid, comm, ppid, pgrp, start, uid: puid, marker, keep });
    }
    v
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Membership {
    /// not ours: never touched
    Foreign,
    /// a live descendant of this process
    Child,
    /// carries our marker (or a tracked group) but the parent chain no longer reaches us
    Orphan,
    /// carries the marker of an earlier ArcMate run on the same home
    Stale,
}

fn descends(p: &Proc, by_pid: &HashMap<u32, &Proc>, me: u32) -> bool {
    let mut cur = p.ppid;
    for _ in 0..64 {
        if cur == me {
            return true;
        }
        if cur <= 1 {
            return false;
        }
        match by_pid.get(&cur) {
            Some(q) => cur = q.ppid,
            None => return false,
        }
    }
    false
}

pub fn classify(p: &Proc, all: &[Proc], me: u32, tag: &str) -> Membership {
    if p.pid == me {
        return Membership::Foreign;
    }
    let by_pid: HashMap<u32, &Proc> = all.iter().map(|q| (q.pid, q)).collect();
    if descends(p, &by_pid, me) {
        return Membership::Child;
    }
    let ours = format!("{tag}:{me}");
    match &p.marker {
        Some(m) if *m == ours => Membership::Orphan,
        Some(m) if m.starts_with(&format!("{tag}:")) => {
            // a different pid on the same home: stale only if that ArcMate is gone
            let old: u32 = m[tag.len() + 1..].parse().unwrap_or(0);
            // (its own environ doesn't show the marker it set at runtime, so any live process with that pid counts)
            if old != 0 && by_pid.contains_key(&old) {
                Membership::Foreign
            } else {
                Membership::Stale
            }
        }
        _ if lock(tracked()).contains(&p.pgrp) && p.pgrp != 0 => Membership::Orphan,
        _ => Membership::Foreign,
    }
}

/// Kept: the process or any ancestor carries KEEP_ENV or was registered with [`keep`].
fn kept_tree(p: &Proc, by_pid: &HashMap<u32, &Proc>) -> bool {
    let k = lock(kept()).clone();
    let mut cur = Some(p);
    for _ in 0..64 {
        let Some(q) = cur else { return false };
        if q.keep || k.contains(&q.pid) {
            return true;
        }
        if q.ppid <= 1 {
            return false;
        }
        cur = by_pid.get(&q.ppid).copied();
    }
    false
}

/// Decide which processes to reap. `now_ticks` is the current uptime in clock ticks, `hz` ticks per second.
pub fn plan_reap(all: &[Proc], me: u32, tag: &str, cfg: &HygieneCfg, now_ticks: u64, hz: u64) -> Vec<(Proc, &'static str)> {
    let by_pid: HashMap<u32, &Proc> = all.iter().map(|q| (q.pid, q)).collect();
    let hz = hz.max(1);
    let mut out = vec![];
    for p in all {
        if p.pid <= 1 || p.pid == me {
            continue;
        }
        let age = now_ticks.saturating_sub(p.start) / hz;
        let keep = kept_tree(p, &by_pid);
        let reason = match classify(p, all, me, tag) {
            Membership::Foreign => None,
            Membership::Stale if !keep || cfg.reap_stale_services => Some("stale: from an earlier ArcMate run"),
            Membership::Stale => None,
            Membership::Orphan if !keep && age >= cfg.orphan_grace_s => Some("orphan: parent gone"),
            Membership::Orphan => None,
            Membership::Child => {
                let n = p.comm.to_ascii_lowercase();
                let tool = cfg.reap_names.iter().any(|r| n == *r || n.starts_with(r.as_str()));
                (tool && !keep && cfg.tool_timeout_s > 0 && age > cfg.tool_timeout_s).then_some("overdue: past the tool timeout")
            }
        };
        if let Some(r) = reason {
            out.push((p.clone(), r));
        }
    }
    out
}

fn uptime_ticks(proc_root: &Path, hz: u64) -> u64 {
    std::fs::read_to_string(proc_root.join("uptime")).ok()
        .and_then(|s| s.split_whitespace().next().and_then(|x| x.parse::<f64>().ok()))
        .map(|u| (u * hz as f64) as u64).unwrap_or(0)
}

fn clk_tck() -> u64 {
    #[cfg(unix)]
    {
        let v = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if v > 0 {
            return v as u64;
        }
    }
    100
}

/// Same pid and start time as when planned (guards against pid reuse between TERM and KILL).
fn still_same(proc_root: &Path, p: &Proc) -> bool {
    std::fs::read_to_string(proc_root.join(p.pid.to_string()).join("stat")).ok().as_deref().and_then(parse_stat)
        .map(|(_, _, _, _, st)| st == p.start).unwrap_or(false)
}

#[cfg(unix)]
fn send_signal(pid: u32, kill: bool) {
    unsafe {
        libc::kill(pid as i32, if kill { libc::SIGKILL } else { libc::SIGTERM });
    }
}

/// No /proc on Windows, so nothing is ever planned for reaping there.
#[cfg(not(unix))]
fn send_signal(_pid: u32, _kill: bool) {}

fn reap(proc_root: &Path, me: u32, tag: &str, cfg: &HygieneCfg) -> Vec<Value> {
    let hz = clk_tck();
    let all = scan(proc_root, my_uid(proc_root, me));
    let plan = plan_reap(&all, me, tag, cfg, uptime_ticks(proc_root, hz), hz);
    if plan.is_empty() || proc_root != Path::new("/proc") {
        return plan.iter().map(|(p, r)| json!({"pid": p.pid, "comm": p.comm, "reason": r, "dry_run": true})).collect();
    }
    let mut done = vec![];
    for (p, _) in &plan {
        if still_same(proc_root, p) {
            send_signal(p.pid, false);
        }
    }
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(cfg.kill_grace_s) && plan.iter().any(|(p, _)| still_same(proc_root, p)) {
        std::thread::sleep(Duration::from_millis(200));
    }
    for (p, r) in &plan {
        let mut sig = "TERM";
        if still_same(proc_root, p) {
            send_signal(p.pid, true);
            sig = "KILL";
        }
        done.push(json!({"ts": now_s(), "pid": p.pid, "comm": p.comm, "reason": r, "signal": sig}));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("arcmate-hyg-{tag}-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn fi(p: &str, size: u64, mtime: u64) -> FileInfo {
        FileInfo { path: PathBuf::from(p), size, mtime }
    }

    #[test]
    fn eviction_is_oldest_first_and_spares_protected_open_and_fresh() {
        let files = vec![fi("/h/logs/a.log", 50, 100), fi("/h/logs/b.log", 50, 200), fi("/h/logs/arcmate.sqlite", 500, 10),
                         fi("/h/logs/run.journal", 100, 20), fi("/h/logs/open.log", 50, 50), fi("/h/logs/new.log", 50, 990)];
        let open: HashSet<PathBuf> = [PathBuf::from("/h/logs/open.log")].into();
        // total 800, target 650: need 150 gone, only a/b/new are candidates and new is too fresh
        let p = plan_eviction(&files, 650, &open, 1000, 60);
        assert_eq!(p, vec![PathBuf::from("/h/logs/a.log"), PathBuf::from("/h/logs/b.log")]);
        assert!(plan_eviction(&files, 800, &open, 1000, 60).is_empty());
        // with nothing evictable it gives up instead of touching protected files
        let p = plan_eviction(&files, 0, &open, 1000, 60);
        assert!(!p.iter().any(|x| x.ends_with("arcmate.sqlite") || x.ends_with("run.journal") || x.ends_with("open.log") || x.ends_with("new.log")));
    }

    #[test]
    fn quota_on_disk_with_globs() {
        let h = tmpdir("quota");
        for ws in ["a", "b"] {
            let d = h.join("workspaces").join(ws).join(".screens");
            std::fs::create_dir_all(&d).unwrap();
            for k in 0..5 {
                let f = d.join(format!("s{k}.png"));
                std::fs::write(&f, vec![0u8; 1000]).unwrap();
                let t = SystemTime::now() - Duration::from_secs(3600 - k * 60 - if ws == "a" { 0 } else { 30 });
                std::fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
            }
        }
        std::fs::write(h.join("workspaces/a/.screens/keep.sqlite"), vec![0u8; 1000]).unwrap();
        let q = Quota { class: "media".into(), dirs: vec!["workspaces/*/.screens".into()], max_bytes: 6000 };
        let (n, b) = enforce_quota(&h, &q, &HashSet::new(), 0);
        // 11000 bytes -> at most 5400: 6 oldest pngs go, interleaved across both workspaces
        assert_eq!((n, b), (6, 6000));
        assert!(!h.join("workspaces/a/.screens/s0.png").exists() && !h.join("workspaces/b/.screens/s0.png").exists());
        assert!(h.join("workspaces/a/.screens/s4.png").exists() && h.join("workspaces/a/.screens/keep.sqlite").exists());
        assert_eq!(enforce_quota(&h, &q, &HashSet::new(), 0), (0, 0));
        assert_eq!(expand(&h, "workspaces/*/.screens").len(), 2);
        assert!(expand(&h, "nope/*/x").is_empty());
    }

    #[test]
    fn metrics_rotation_keeps_three() {
        let h = tmpdir("rot");
        let f = h.join("metrics.ndjson");
        for k in 0..60 {
            append_rotating(&f, &format!("{{\"k\":{k:04}}}\n"), 100, 3).unwrap();
        }
        assert!(std::fs::metadata(&f).unwrap().len() <= 100);
        for k in 1..=3 {
            assert!(h.join(format!("metrics.ndjson.{k}")).is_file());
        }
        assert!(!h.join("metrics.ndjson.4").exists());
        let last = std::fs::read_to_string(&f).unwrap();
        assert!(last.trim_end().ends_with("{\"k\":0059}"));
    }

    #[test]
    fn stat_parsing_handles_odd_comm() {
        let s = "4242 (Web Content (x)) S 4000 4242 4000 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 98765 1000 10 18446744073709551615";
        assert_eq!(parse_stat(s), Some((4242, "Web Content (x)".into(), 4000, 4242, 98765)));
        assert_eq!(parse_stat("garbage"), None);
    }

    /// A fake /proc: (pid, comm, ppid, pgrp, start_ticks, uid, env)
    fn fake_proc(rows: &[(u32, &str, u32, u32, u64, u32, &str)]) -> PathBuf {
        let root = tmpdir("proc");
        std::fs::write(root.join("uptime"), "10000.00 1.0\n").unwrap();
        for (pid, comm, ppid, pgrp, start, uid, env) in rows {
            let d = root.join(pid.to_string());
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("stat"), format!("{pid} ({comm}) S {ppid} {pgrp} {pgrp} 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 {start} 0 0")).unwrap();
            std::fs::write(d.join("status"), format!("Name:\t{comm}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\nVmRSS:\t  2048 kB\nThreads:\t3\n")).unwrap();
            std::fs::write(d.join("environ"), env.replace(';', "\0")).unwrap();
        }
        root
    }

    #[test]
    fn orphan_detection_on_fake_proc() {
        let me = 500;
        let tag = "abcd1234";
        let mk = format!("{TREE_ENV}={tag}:{me}");
        let old = format!("{TREE_ENV}={tag}:77");
        let keepenv = format!("{mk};{KEEP_ENV}=1");
        let oldkeep = format!("{old};{KEEP_ENV}=1");
        let otherhome = format!("{TREE_ENV}=ffff0000:600");
        let hz = 100;
        // uptime 10000 s = 1_000_000 ticks
        let rows: Vec<(u32, &str, u32, u32, u64, u32, &str)> = vec![
            (1, "init", 0, 1, 0, 0, ""),
            (500, "arc-harness", 1, 500, 100_000, 1000, ""),
            (501, "chrome", 500, 501, 999_000, 1000, &mk),        // young child chrome: fine
            (502, "chrome", 500, 502, 500_000, 1000, &mk),        // child chrome older than 1800 s: overdue
            (503, "node", 1, 503, 900_000, 1000, &mk),            // orphan node (1000 s old): reap
            (504, "python3", 1, 504, 999_500, 1000, &mk),         // orphan but only 5 s old: grace
            (505, "Xvfb", 1, 505, 200_000, 1000, &keepenv),       // kept service re-parented: spared
            (506, "chrome", 505, 505, 300_000, 1000, &mk),        // descendant of the kept Xvfb tree: spared
            (507, "chrome", 1, 507, 300_000, 1001, &mk),          // another user's process: never
            (508, "bash", 1, 508, 300_000, 1000, ""),             // ours by uid but no marker: never
            (509, "node", 1, 509, 300_000, 1000, &old),           // marker of a dead earlier run: stale
            (510, "python3", 1, 510, 300_000, 1000, &oldkeep), // stale kept service: spared by default
            (511, "ffmpeg", 503, 503, 950_000, 1000, &mk),        // child of the orphan: orphan too
            (512, "node", 1, 512, 300_000, 1000, &otherhome), // other home's ArcMate: never
        ];
        let root = fake_proc(&rows);
        let all = scan(&root, Some(1000));
        assert!(!all.iter().any(|p| p.pid == 507), "other uid must be filtered out");
        let cfg = HygieneCfg::default();
        let plan = plan_reap(&all, me, tag, &cfg, 1_000_000, hz);
        let mut got: Vec<(u32, &str)> = plan.iter().map(|(p, r)| (p.pid, *r)).collect();
        got.sort();
        assert_eq!(got, vec![(502, "overdue: past the tool timeout"), (503, "orphan: parent gone"), (509, "stale: from an earlier ArcMate run"),
                             (511, "orphan: parent gone")]);
        let cfg2 = HygieneCfg { reap_stale_services: true, ..HygieneCfg::default() };
        assert!(plan_reap(&all, me, tag, &cfg2, 1_000_000, hz).iter().any(|(p, _)| p.pid == 510));
        // an explicitly kept pid exempts its subtree
        keep(503);
        let plan = plan_reap(&all, me, tag, &cfg, 1_000_000, hz);
        assert!(!plan.iter().any(|(p, _)| p.pid == 503 || p.pid == 511));
        lock(kept()).remove(&503);
        // while the earlier run is still alive, its processes are not stale
        let mut alive = all.clone();
        alive.push(Proc { pid: 77, comm: "arc-harness".into(), ppid: 1, pgrp: 77, start: 1, uid: Some(1000), marker: None, keep: false });
        assert!(!plan_reap(&alive, me, tag, &cfg, 1_000_000, hz).iter().any(|(p, _)| p.pid == 509));
        // a dry run (fake proc root) reports but signals nothing
        let r = reap(&root, me, tag, &cfg);
        assert!(r.iter().all(|x| x["dry_run"] == true) && r.len() == 4, "{r:?}");
        assert_eq!(classify(&all.iter().find(|p| p.pid == 501).unwrap().clone(), &all, me, tag), Membership::Child);
    }

    #[test]
    fn tick_writes_sample_and_snapshot() {
        let h = tmpdir("tick");
        std::fs::create_dir_all(h.join("tmp")).unwrap();
        std::fs::write(h.join("tmp/x.bin"), vec![1u8; 4096]).unwrap();
        let rows = vec![(500u32, "arc-harness", 1u32, 500u32, 1u64, 1000u32, "")];
        let root = fake_proc(&rows);
        let cfg = HygieneCfg { reap: true, ..HygieneCfg::default() };
        let s = tick(&h, &cfg, "t", 500, &root).unwrap();
        assert_eq!(s["rss_kb"], 2048);
        assert_eq!(s["threads"], 3);
        assert_eq!(s["disk_bytes"]["tmp"], 4096);
        let line = std::fs::read_to_string(h.join("run/metrics.ndjson")).unwrap();
        assert_eq!(line.lines().count(), 1);
        let snap = snapshot();
        assert!(snap["ticks"].as_u64().unwrap() >= 1 && snap["last"]["ts"].as_u64().is_some());
    }

    /// Real processes: a detached child that carries our marker is found as an orphan and killed; a kept one is not.
    #[test]
    #[cfg(target_os = "linux")]
    fn reaps_a_real_orphan_on_linux() {
        if !Path::new("/proc/self/stat").exists() {
            return;
        }
        let me = std::process::id();
        let tag = "realtest";
        let mk = format!("{tag}:{me}");
        let spawn_detached = |keep: bool| -> u32 {
            // sh forks sleep into the background and exits: sleep is re-parented to init (or a subreaper)
            let mut c = std::process::Command::new("sh");
            c.args(["-c", "sleep 300 >/dev/null 2>&1 & echo $!"]).env(TREE_ENV, &mk).stdout(std::process::Stdio::piped());
            if keep {
                c.env(KEEP_ENV, "1");
            }
            let o = c.output().unwrap();
            String::from_utf8_lossy(&o.stdout).trim().parse().unwrap()
        };
        let orphan = spawn_detached(false);
        let kept_pid = spawn_detached(true);
        let cfg = HygieneCfg { orphan_grace_s: 0, kill_grace_s: 2, ..HygieneCfg::default() };
        let all = scan(Path::new("/proc"), my_uid(Path::new("/proc"), me));
        let plan = plan_reap(&all, me, tag, &cfg, uptime_ticks(Path::new("/proc"), clk_tck()), clk_tck());
        let pids: Vec<u32> = plan.iter().map(|(p, _)| p.pid).collect();
        assert!(pids.contains(&orphan), "orphan not found: {pids:?}");
        assert!(!pids.contains(&kept_pid));
        let r = reap(Path::new("/proc"), me, tag, &cfg);
        assert!(r.iter().any(|x| x["pid"] == orphan));
        std::thread::sleep(Duration::from_millis(300));
        let alive = |p: u32| std::fs::read_to_string(format!("/proc/{p}/stat")).map(|s| !s.contains(") Z ")).unwrap_or(false);
        assert!(!alive(orphan), "orphan survived");
        assert!(alive(kept_pid));
        unsafe {
            libc::kill(kept_pid as i32, libc::SIGKILL);
        }
    }
}
