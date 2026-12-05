//! O1 port registry: `<home>/orch/ports.json`, edited under an exclusive `flock` on `ports.lock` so separate
//! processes (several harnesses, worker scripts) never hand out the same port. Entries whose pid is dead are reclaimed.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const RANGE: (u16, u16) = (48100, 48899);

/// A held exclusive file lock (released on drop).
pub struct FileLock {
    #[allow(dead_code)]
    f: std::fs::File,
}

pub fn flock(path: &Path) -> Result<FileLock, String> {
    let f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(format!("flock {}: {}", path.display(), std::io::Error::last_os_error()));
        }
    }
    Ok(FileLock { f })
}

pub struct Ports {
    file: PathBuf,
    lockf: PathBuf,
    range: (u16, u16),
}

impl Ports {
    pub fn new(orch_dir: &Path) -> Self {
        Self { file: orch_dir.join("ports.json"), lockf: orch_dir.join("ports.lock"), range: RANGE }
    }
    pub fn with_range(mut self, lo: u16, hi: u16) -> Self {
        self.range = (lo, hi);
        self
    }

    fn load(&self) -> Map<String, Value> {
        std::fs::read_to_string(&self.file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned()).unwrap_or_default()
    }
    fn save(&self, m: &Map<String, Value>) -> Result<(), String> {
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(m).unwrap_or_default()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.file).map_err(|e| e.to_string())
    }

    /// A free port for `owner` (the same one again if it already holds one). `pid` 0 = not started yet.
    pub fn allocate(&self, owner: &str, pid: i64) -> Result<u16, String> {
        let _g = flock(&self.lockf)?;
        let mut m = self.load();
        if let Some((p, _)) = m.iter().find(|(_, v)| v["owner"] == owner) {
            return p.parse().map_err(|_| "bad registry".to_string());
        }
        for port in self.range.0..=self.range.1 {
            if m.contains_key(&port.to_string()) {
                continue;
            }
            if std::net::TcpListener::bind(("127.0.0.1", port)).is_err() {
                continue;
            }
            m.insert(port.to_string(), json!({"owner": owner, "pid": pid, "ts": super::now()}));
            self.save(&m)?;
            return Ok(port);
        }
        Err(format!("no free port in {}-{}", self.range.0, self.range.1))
    }

    pub fn set_pid(&self, owner: &str, pid: i64) -> Result<(), String> {
        let _g = flock(&self.lockf)?;
        let mut m = self.load();
        for v in m.values_mut() {
            if v["owner"] == owner {
                v["pid"] = json!(pid);
            }
        }
        self.save(&m)
    }

    pub fn release(&self, owner: &str) -> Result<usize, String> {
        let _g = flock(&self.lockf)?;
        let mut m = self.load();
        let n = m.len();
        m.retain(|_, v| v["owner"] != owner);
        let d = n - m.len();
        self.save(&m)?;
        Ok(d)
    }

    /// Drop entries whose process is gone (pid set and dead). Returns (port, owner) of what was reclaimed.
    pub fn reclaim_dead(&self) -> Result<Vec<(u16, String)>, String> {
        let _g = flock(&self.lockf)?;
        let mut m = self.load();
        let mut out = vec![];
        m.retain(|p, v| {
            let pid = v["pid"].as_i64().unwrap_or(0);
            let dead = pid > 0 && !super::pid_alive(pid);
            if dead {
                out.push((p.parse().unwrap_or(0), v["owner"].as_str().unwrap_or("").to_string()));
            }
            !dead
        });
        if !out.is_empty() {
            self.save(&m)?;
        }
        Ok(out)
    }

    pub fn list(&self) -> Value {
        Value::Object(self.load())
    }
}

/// O4 lock files: `<orch>/locks/<name>.lock` = {"owner", "pid", "expires"}. Created with O_EXCL.
pub fn lock_acquire(orch_dir: &Path, name: &str, owner: &str, pid: i64, ttl_s: f64) -> Result<bool, String> {
    let p = orch_dir.join("locks").join(format!("{}.lock", name.replace(['/', '\\'], "_")));
    let body = json!({"owner": owner, "pid": pid, "expires": super::now() + ttl_s}).to_string();
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
        Ok(mut f) => {
            use std::io::Write;
            f.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// Leaked locks: past their TTL and held by a dead pid. They are removed; returns (lock, owner).
pub fn reclaim_locks(orch_dir: &Path) -> Vec<(String, String)> {
    let mut out = vec![];
    let t = super::now();
    for e in std::fs::read_dir(orch_dir.join("locks")).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("lock") {
            continue;
        }
        let v: Value = std::fs::read_to_string(&p).ok().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or(json!({}));
        let expired = v["expires"].as_f64().unwrap_or(0.0) < t;
        let pid = v["pid"].as_i64().unwrap_or(0);
        if expired && !super::pid_alive(pid) && std::fs::remove_file(&p).is_ok() {
            out.push((p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string(), v["owner"].as_str().unwrap_or("").to_string()));
        }
    }
    out
}
