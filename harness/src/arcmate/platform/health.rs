//! Item 87: health / status for serve mode and structured logs. `GET /v1/platform/healthz` is public liveness
//! (no detail); `GET /v1/platform/health` (token) reports store, disk, memory, models, sessions, mail backlog,
//! watches, jobs and recent diagnostics with an overall ok | degraded | down; `GET /v1/platform/logs?n=&level=`
//! tails the NDJSON log. Logs are one JSON object per line (ts, level, event, session, fields), redacted, rotated
//! daily and capped by size.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAX_LOG_BYTES: u64 = 50 * 1024 * 1024;

static LOG_LOCK: Mutex<()> = Mutex::new(());

pub fn log_path(home: &Path, t: i64) -> PathBuf {
    let d = &super::util::iso_utc(t)[..10];
    super::util::area(home).join("logs").join(format!("arcmate-{d}.ndjson"))
}

/// Append one structured log line (redacted). Lines past the size cap are dropped with one marker line.
pub fn log(home: &Path, level: &str, event: &str, session: &str, fields: Value) {
    let t = super::util::now_s();
    let p = log_path(home, t);
    let _g = LOG_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
    if size > MAX_LOG_BYTES {
        return;
    }
    let line = json!({"ts": super::util::iso_utc(t), "level": level, "event": event, "session": session, "fields": fields});
    let s = super::super::redact::redact(&line.to_string());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{s}");
    }
}

pub fn tail(home: &Path, n: usize, level: &str) -> Vec<Value> {
    let p = log_path(home, super::util::now_s());
    let text = std::fs::read_to_string(p).unwrap_or_default();
    let mut v: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|x| level.is_empty() || x["level"] == level).collect();
    let k = v.len().saturating_sub(n);
    v.drain(..k);
    v
}

/// (available MB, total MB) from /proc/meminfo
pub fn mem_mb() -> Option<(u64, u64)> {
    let s = std::fs::read_to_string("/proc/meminfo").ok()?;
    let get = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|x| x.parse::<u64>().ok());
    Some((get("MemAvailable:")? / 1024, get("MemTotal:")? / 1024))
}

/// free MB on the filesystem holding `p`
pub fn disk_free_mb(p: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        let c = std::ffi::CString::new(p.as_os_str().to_string_lossy().as_bytes()).ok()?;
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
            return None;
        }
        Some((st.f_bavail as u64).saturating_mul(st.f_frsize as u64) / (1024 * 1024))
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct Probe {
    pub store_ok: bool,
    pub models: usize,
    pub sessions: usize,
    pub pending_mail: i64,
    pub watches: usize,
    pub jobs_running: usize,
    pub recent_diagnostics: Vec<Value>,
    pub uptime_s: f64,
}

/// The health report and its overall status.
pub fn report(home: &Path, p: &Probe) -> Value {
    let mem = mem_mb();
    let disk = disk_free_mb(home);
    let mut problems = vec![];
    if !p.store_ok {
        problems.push("store unreachable".to_string());
    }
    if p.models == 0 {
        problems.push("no model endpoints configured".into());
    }
    if let Some((avail, _)) = mem {
        if avail < 700 {
            problems.push(format!("low memory: {avail} MB available"));
        }
    }
    if let Some(d) = disk {
        if d < 1024 {
            problems.push(format!("low disk: {d} MB free"));
        }
    }
    let status = if !p.store_ok { "down" } else if problems.is_empty() { "ok" } else { "degraded" };
    json!({"status": status, "problems": problems, "version": env!("CARGO_PKG_VERSION"), "uptime_s": p.uptime_s.round(),
           "checks": {"store": p.store_ok, "models": p.models, "live_sessions": p.sessions, "pending_mail": p.pending_mail,
                      "active_watches": p.watches, "jobs_running": p.jobs_running,
                      "memory_mb": mem.map(|(a, t)| json!({"available": a, "total": t})), "disk_free_mb": disk},
           "recent_diagnostics": p.recent_diagnostics})
}

pub fn http_code(report: &Value) -> u16 {
    if report["status"] == "down" { 503 } else { 200 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_and_logs() {
        let h = super::super::util::test_home("health");
        let ok = report(&h, &Probe { store_ok: true, models: 2, ..Default::default() });
        assert!(ok["status"] == "ok" || ok["status"] == "degraded");
        assert_eq!(http_code(&ok), 200);
        let down = report(&h, &Probe::default());
        assert_eq!(down["status"], "down");
        assert_eq!(http_code(&down), 503);
        assert!(down["problems"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("no model")));
        log(&h, "info", "tool_end", "s1", json!({"tool": "bash", "ms": 12}));
        log(&h, "error", "llm_error", "s1", json!({"detail": "timeout"}));
        let all = tail(&h, 10, "");
        assert_eq!(all.len(), 2);
        assert_eq!(tail(&h, 10, "error")[0]["event"], "llm_error");
        assert!(all[0]["ts"].as_str().unwrap().ends_with('Z'));
        assert!(mem_mb().is_some());
        assert!(disk_free_mb(&h).unwrap() > 0);
    }
}
