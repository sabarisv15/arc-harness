//! Conflict control and machine health (items 64, 65).
//!
//! - Leases: named resources (`port:8080`, `file:report.md`, `build`) held by one agent with a TTL; `lease` tool.
//! - Build lock: heavy commands (cargo/npm/make/pip builds) run one at a time across all agents.
//! - Kill guard: `kill` / `pkill` / `killall` in bash need the user's confirmation ("never kill what you didn't
//!   start"); an agent stops its own background jobs with the harness's TaskStop.
//! - Watchdog: RAM / disk sampled every few seconds. Below `min_free_mb`, new helpers and heavy commands wait;
//!   below `critical_free_mb`, the most recently started busy helper is interrupted (OOM policy) and its parent told.
//!
//! The bash wrapper replaces the registry's `bash` entry and calls the harness's own bash afterwards (same
//! sandbox, same output caps), so nothing in the harness changes.

use super::runtime::Runtime;
use crate::sqlite::Val;
use crate::tools::{RunFn, ToolContext, ToolFuture};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, OnceLock};

static ORIG_BASH: OnceLock<RunFn> = OnceLock::new();
static BUILD_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static FREE_MB: AtomicI64 = AtomicI64::new(-1);
static DISK_MB: AtomicI64 = AtomicI64::new(-1);

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS leases (resource TEXT PRIMARY KEY, session TEXT, owner TEXT, note TEXT, \
    expires REAL);";

pub fn free_mb() -> i64 {
    FREE_MB.load(Ordering::Relaxed)
}
pub fn disk_mb() -> i64 {
    DISK_MB.load(Ordering::Relaxed)
}

pub fn low_ram(r: &Runtime) -> bool {
    let f = free_mb();
    f >= 0 && f < r.cfg.guard.min_free_mb
}

pub fn status(r: &Runtime) -> Value {
    json!({"free_ram_mb": free_mb(), "free_disk_mb": disk_mb(), "min_free_mb": r.cfg.guard.min_free_mb,
           "critical_free_mb": r.cfg.guard.critical_free_mb, "low_ram": low_ram(r)})
}

fn mem_available_mb() -> i64 {
    std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| {
        t.lines().find(|l| l.starts_with("MemAvailable:"))
            .and_then(|l| l.split_whitespace().nth(1)).and_then(|k| k.parse::<i64>().ok())
    }).map(|k| k / 1024).unwrap_or(-1)
}

#[cfg(unix)]
fn disk_free_mb(p: &std::path::Path) -> i64 {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) else { return -1 };
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return -1;
    }
    (st.f_bavail as i64).saturating_mul(st.f_frsize as i64) / (1024 * 1024)
}
#[cfg(not(unix))]
fn disk_free_mb(_p: &std::path::Path) -> i64 {
    -1
}

/// Install the bash wrapper into the registry and start the watchdog.
pub fn install(reg: &mut crate::tools::ToolRegistry) {
    if let Some(t) = reg.get("bash").cloned() {
        let _ = ORIG_BASH.set(t.run);
        let mut w = t;
        w.run = guarded_bash;
        reg.register(w);
    }
}

pub fn start(r: Arc<Runtime>) {
    let _ = r.store.exec_batch(SCHEMA);
    FREE_MB.store(mem_available_mb(), Ordering::Relaxed);
    DISK_MB.store(disk_free_mb(&r.cfg.home()), Ordering::Relaxed);
    tokio::spawn(async move {
        let mut warned = false;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let f = mem_available_mb();
            FREE_MB.store(f, Ordering::Relaxed);
            DISK_MB.store(disk_free_mb(&r.cfg.home()), Ordering::Relaxed);
            if f >= 0 && f < r.cfg.guard.critical_free_mb {
                oom_policy(&r, f);
            }
            let low = f >= 0 && f < r.cfg.guard.min_free_mb;
            if low && !warned {
                r.store.diag("", "low_ram", &format!("{f} MB free (min {})", r.cfg.guard.min_free_mb));
            }
            warned = low;
        }
    });
}

/// Critical RAM: interrupt the newest busy helper (never a root agent) and tell its parent.
fn oom_policy(r: &Arc<Runtime>, free: i64) {
    let mut busy: Vec<_> = r.all_agents().into_iter().filter(|a| !a.is_root() && a.busy.load(Ordering::SeqCst)).collect();
    busy.sort_by(|a, b| a.created.partial_cmp(&b.created).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(a) = busy.pop() {
        let _ = r.interrupt(&a.session, &a.path, false);
        r.store.diag(&a.session, "oom_interrupt", &format!("{} interrupted at {free} MB free", a.path));
        let _ = r.deliver(&a.session, &a.parent, "system", "high", "system",
                          &format!("{} was interrupted because the machine is low on memory ({free} MB free). Retry it later \
                                    or with a lighter approach.", a.path));
    }
}

fn heavy(cmd: &str) -> bool {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(?x)\b(cargo\s+(build|test|run|clippy|check)|npm\s+(install|ci|run\s+build)|pnpm\s+install|
        yarn(\s+install)?\s*$|make\b|pip3?\s+install|go\s+build|mvn\b|gradle\b|docker\s+build)").unwrap()).is_match(cmd)
}

/// `kill` / `pkill` / `killall` aimed at something other than the shell's own jobs (%N, $!).
pub fn kills_foreign(cmd: &str) -> bool {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"(^|[;&|`(\s])(pkill|killall|kill)\s+([^;&|\n]*)").unwrap());
    re.captures_iter(cmd).any(|c| {
        let tool = &c[2];
        let rest = c[3].trim();
        tool != "kill" || !rest.split_whitespace().filter(|w| !w.starts_with('-')).all(|w| w.starts_with('%') || w == "$!" || w == "\"$!\"")
    })
}

fn guarded_bash<'a>(ctx: &'a ToolContext, args: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(async move {
        let cmd = args.get("cmd").or_else(|| args.get("command")).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let r = super::runtime::rt().cloned();
        if let Some(r) = &r {
            if kills_foreign(&cmd) {
                let ok = r.gate.confirm(&ctx.session_id, "kill processes",
                    &format!("The agent wants to run: {}", cmd.chars().take(300).collect::<String>()), true, None).await;
                if !ok {
                    return Ok("[blocked] killing processes needs the user's approval and was not approved. Never kill what \
                               you did not start; stop your own background jobs with TaskStop.".to_string());
                }
            }
        }
        let orig = *ORIG_BASH.get().ok_or("bash is not installed")?;
        if heavy(&cmd) {
            if let Some(r) = &r {
                let mut waited = 0;
                while low_ram(r) && waited < 120 {
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    waited += 2;
                }
                if low_ram(r) {
                    return Ok(format!("[deferred] the machine is low on memory ({} MB free); this build was not started. \
                                       Try again shortly or use fewer jobs (e.g. cargo -j 1).", free_mb()));
                }
            }
            let _g = BUILD_LOCK.lock().await;
            return orig(ctx, args).await;
        }
        orig(ctx, args).await
    })
}

// ------------------------------------------------------------------ leases

pub fn lease(r: &Runtime, session: &str, owner: &str, action: &str, resource: &str, ttl_s: f64, note: &str) -> Result<String, String> {
    let t = super::store::now();
    let _ = r.store.x("DELETE FROM leases WHERE expires < ?", &[Val::Real(t)]);
    match action {
        "list" => {
            let rows = r.store.q("SELECT resource, session, owner, note, expires FROM leases ORDER BY resource", &[])?;
            Ok(json!(rows.iter().map(|x| json!({"resource": super::store::val_json(&x[0]), "owner": super::store::val_json(&x[2]),
                "session": super::store::val_json(&x[1]), "note": super::store::val_json(&x[3]),
                "expires_in_s": x[4].as_f64().map(|e| (e - t).round())})).collect::<Vec<_>>()).to_string())
        }
        "acquire" => {
            if resource.is_empty() {
                return Err("resource is required (e.g. port:8080, file:out.md, build)".into());
            }
            let cur = r.store.q("SELECT session, owner, note FROM leases WHERE resource=?", &[resource.into()])?;
            if let Some(c) = cur.first() {
                let (cs, co) = (c[0].as_str().unwrap_or(""), c[1].as_str().unwrap_or(""));
                if !(cs == session && co == owner) {
                    return Ok(format!("[busy] {resource} is held by {co} ({}). Pick another resource or wait.", c[2].as_str().unwrap_or("")));
                }
            }
            r.store.x("INSERT OR REPLACE INTO leases (resource, session, owner, note, expires) VALUES (?,?,?,?,?)",
                      &[resource.into(), session.into(), owner.into(), note.into(), Val::Real(t + ttl_s.clamp(10.0, 86400.0))])?;
            Ok(format!("leased {resource} for {}s", ttl_s.clamp(10.0, 86400.0) as i64))
        }
        "release" => {
            let n = r.store.x("DELETE FROM leases WHERE resource=? AND session=? AND owner=?", &[resource.into(), session.into(), owner.into()])?;
            Ok(if n > 0 { format!("released {resource}") } else { format!("you do not hold {resource}") })
        }
        _ => Err("action must be acquire, release or list".into()),
    }
}

/// Run a command to completion with a hard timeout; the child is killed when the timeout hits (kill_on_drop).
pub async fn output_timeout(cmd: &mut tokio::process::Command, secs: u64) -> std::io::Result<std::process::Output> {
    cmd.kill_on_drop(true);
    match tokio::time::timeout(std::time::Duration::from_secs(secs), cmd.output()).await {
        Ok(r) => r,
        Err(_) => Err(std::io::Error::new(std::io::ErrorKind::TimedOut, format!("timed out after {secs}s"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kill_guard_and_heavy() {
        assert!(kills_foreign("pkill -f server"));
        assert!(kills_foreign("sleep 1; kill 1234"));
        assert!(kills_foreign("killall node"));
        assert!(!kills_foreign("kill %1"));
        assert!(!kills_foreign("kill -9 $!"));
        assert!(!kills_foreign("echo skill issue"));
        assert!(heavy("cd x && cargo build -j 2"));
        assert!(heavy("npm install"));
        assert!(!heavy("ls -la"));
        assert!(mem_available_mb() > 0);
    }
}

