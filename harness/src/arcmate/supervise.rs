//! Stability S1: `arcmate supervise` keeps `arcmate serve` alive.
//!
//! The supervisor starts `<this exe> arcmate serve <args>` as a child and watches it three ways: the child exiting,
//! `GET /health` failing several times in a row, and the serve heartbeat file (`<home>/run/serve.heartbeat`, written
//! by serve every 5 s) going stale (a hung runtime still answers TCP but stops beating). On any of these it kills the
//! child's process group and restarts it with exponential backoff plus jitter (1 s doubling to 60 s; the backoff resets
//! after 10 minutes of healthy running). Its own state goes to `<home>/run/supervisor.json` (atomic rename) so an
//! outer watchdog (systemd user unit / Windows Task Scheduler, see `arcmate/deploy/`) can see restarts and the
//! child's pid. SIGTERM/SIGINT stop the child cleanly and exit 0.

use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const HEARTBEAT_S: u64 = 5;
const STALE_S: f64 = 45.0;
const HEALTH_FAILS: u32 = 4;
const STABLE_RESET_S: u64 = 600;

pub fn run_dir(home: &Path) -> PathBuf {
    let d = home.join("run");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// Write `data` to `path` atomically (temp file in the same folder, fsync, rename).
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// Serve side: beat every HEARTBEAT_S seconds while the runtime's async loop is alive.
pub fn spawn_heartbeat(home: PathBuf, port: u16) {
    tokio::spawn(async move {
        let path = run_dir(&home).join("serve.heartbeat");
        let started = super::store::now();
        loop {
            let b = json!({"pid": std::process::id(), "port": port, "ts": super::store::now(), "started": started});
            let _ = write_atomic(&path, b.to_string().as_bytes());
            tokio::time::sleep(Duration::from_secs(HEARTBEAT_S)).await;
        }
    });
}

fn heartbeat_age(path: &Path) -> Option<f64> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    Some(super::store::now() - v["ts"].as_f64()?)
}

fn health_ok(port: u16) -> bool {
    use std::io::{Read, Write};
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(3)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    if s.write_all(format!("GET /health HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes()).is_err() {
        return false;
    }
    let mut buf = vec![0u8; 512];
    let n = s.read(&mut buf).unwrap_or(0);
    let head = String::from_utf8_lossy(&buf[..n]);
    head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
}

/// Backoff for restart number `n` (0-based): 1 s doubling to 60 s, plus up to 25% jitter.
pub fn backoff(n: u32) -> Duration {
    let base = (1u64 << n.min(6)).min(60) as f64;
    let jitter = (super::store::now().fract() * 0.25) * base;
    Duration::from_secs_f64(base + jitter)
}

#[cfg(unix)]
fn kill_group(child: &mut std::process::Child) {
    let pid = child.id() as i32;
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
    for _ in 0..50 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
    let _ = child.wait();
}

#[cfg(not(unix))]
fn kill_group(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(unix)]
extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// `arcmate supervise [serve flags]`. Blocks; returns the exit code.
pub fn main(serve_args: &[String], home: &Path, port: u16) -> i32 {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGTERM, on_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_signal as *const () as libc::sighandler_t);
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("supervise: {e}");
            return 1;
        }
    };
    let rd = run_dir(home);
    let hb = rd.join("serve.heartbeat");
    let state_path = rd.join("supervisor.json");
    let mut restarts: u32 = 0;
    let mut streak: u32 = 0;
    let mut last_reason = String::new();
    loop {
        let _ = std::fs::remove_file(&hb);
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("arcmate").arg("serve").args(serve_args);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("supervise: spawn failed: {e}");
                std::thread::sleep(backoff(streak));
                streak += 1;
                continue;
            }
        };
        let started = Instant::now();
        eprintln!("supervise: serve pid {} (restart #{restarts}{})", child.id(),
                  if last_reason.is_empty() { String::new() } else { format!(", after: {last_reason}") });
        let mut fails = 0u32;
        let reason;
        loop {
            let st = json!({"supervisor_pid": std::process::id(), "child_pid": child.id(), "restarts": restarts,
                            "last_reason": last_reason, "ts": super::store::now(), "port": port,
                            "child_up_s": started.elapsed().as_secs()});
            let _ = write_atomic(&state_path, st.to_string().as_bytes());
            if STOP.load(std::sync::atomic::Ordering::SeqCst) {
                kill_group(&mut child);
                eprintln!("supervise: stopped");
                return 0;
            }
            if let Ok(Some(s)) = child.try_wait() {
                reason = format!("exited ({s})");
                break;
            }
            let up = started.elapsed().as_secs();
            if up > 20 {
                if health_ok(port) { fails = 0 } else { fails += 1 }
                if fails >= HEALTH_FAILS {
                    reason = format!("health failed {fails}x");
                    break;
                }
                if let Some(age) = heartbeat_age(&hb) {
                    if age > STALE_S {
                        reason = format!("heartbeat stale {age:.0}s");
                        break;
                    }
                } else if up > 60 {
                    reason = "no heartbeat".into();
                    break;
                }
            }
            if up > STABLE_RESET_S {
                streak = 0;
            }
            for _ in 0..10 {
                if STOP.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
        kill_group(&mut child);
        restarts += 1;
        last_reason = reason;
        let wait = backoff(streak);
        streak += 1;
        eprintln!("supervise: serve down ({last_reason}); restarting in {:.1}s", wait.as_secs_f64());
        crate::applog::info(&format!("arcmate supervise: restart #{restarts} after {last_reason}"));
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        assert!(backoff(0).as_secs_f64() >= 1.0 && backoff(0).as_secs_f64() <= 1.25);
        assert!(backoff(3).as_secs_f64() >= 8.0);
        assert!(backoff(20).as_secs_f64() <= 75.0);
    }

    #[test]
    fn atomic_write_replaces() {
        let d = std::env::temp_dir().join(format!("am-sup-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("x.json");
        write_atomic(&p, b"1").unwrap();
        write_atomic(&p, b"2").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "2");
        assert!(heartbeat_age(&p).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
