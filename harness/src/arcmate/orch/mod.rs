//! Orchestration (O1-O6): workers with their own workdir / port / limits, a brief linter, a durable mailbox, a
//! supervision loop, a cost ledger with a global cap, and evidence re-checks with holdout isolation.
//!
//! | item | module        | what                                                                                   |
//! |------|---------------|----------------------------------------------------------------------------------------|
//! | O1   | spawn, ports  | `spawn` a worker: `<home>/workers/<name>`, port from a file-locked registry, rlimits / |
//! |      |               | cgroup (or a ulimit stub), credentials by handle; launchers: runtime agent or process  |
//! | O2   | brief         | hard-reject a brief without deadline, budget or deliverable (fixable error text)       |
//! | O3   | mailbox       | SQLite mailbox, msg_id dedup, priority, attachments copied (dirs as .tgz), in-flight   |
//! |      |               | leases so delivery survives a crash; list / interrupt / follow_up / rename             |
//! | O4   | supervise     | checkpoints + deadline per worker, auto-ping, escalate after N misses, stall and lock- |
//! |      |               | leak detection (dead pid past TTL -> reclaim + broadcast), rerun/reassign skip-done   |
//! | O5   | ledger        | per-worker ledger keyed by request id (no double counting), global cap (atomic swap), |
//! |      |               | reconcile against a provider balance (command adapter or stub)                         |
//! | O6   | evidence      | recount claimed results from artifacts, per-worker tgz extract + aggregate, holdout    |
//! |      |               | registry (blocked at orchestrator boundaries) and a contamination grep                 |
//!
//! State lives in `<home>/orch/` (its own SQLite file `orch.sqlite`, the mailbox dir, locks, evidence) so it is
//! usable without a running ArcMate (tests, CLI) and survives restarts. `register()` returns the Extension
//! (tools, schema-free, HTTP routes `/v1/orch/*`, the supervision loop).

pub mod brief;
pub mod db;
pub mod evidence;
pub mod ledger;
pub mod mailbox;
pub mod ports;
pub mod spawn;
pub mod supervise;
pub mod tar;
pub mod tools;

#[cfg(test)]
mod tests;

pub use db::Orch;

/// The orchestration Extension (the lead adds it to `ext::areas()`).
pub fn register() -> Box<dyn super::ext::Extension> {
    Box::new(tools::OrchExt)
}

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

/// Worker names: letters, digits, '-' and '_' (they become directory names and agent path segments).
pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Is a process alive (and not a zombie)?
pub fn pid_alive(pid: i64) -> bool {
    if pid <= 0 {
        return false;
    }
    #[cfg(unix)]
    {
        if unsafe { libc::kill(pid as libc::pid_t, 0) } != 0 {
            return std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
        }
        // a zombie still answers kill(0)
        if let Ok(st) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            if let Some(rest) = st.rsplit(')').next() {
                if rest.trim_start().starts_with('Z') {
                    return false;
                }
            }
        }
        true
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Times: unix seconds, `+90m` / `+2h` / `+30s`, `HH:MM` (today, in `utc_offset_min`; tomorrow if passed) or
/// `YYYY-MM-DDTHH:MM[:SS]` (in `utc_offset_min`).
pub fn parse_time(s: &str, base: f64, utc_offset_min: i64) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(v) = s.parse::<f64>() {
        return (v > 1e9).then_some(v);
    }
    if let Some(r) = s.strip_prefix('+') {
        let (num, unit) = r.split_at(r.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(r.len()));
        let n: f64 = num.parse().ok()?;
        let mul = match unit.trim() { "" | "m" | "min" => 60.0, "s" => 1.0, "h" => 3600.0, "d" => 86400.0, _ => return None };
        return Some(base + n * mul);
    }
    let off = utc_offset_min as f64 * 60.0;
    let re = regex::Regex::new(r"^(?:(\d{4})-(\d{2})-(\d{2})[T ])?(\d{1,2}):(\d{2})(?::(\d{2}))?").ok()?;
    let c = re.captures(s)?;
    let (h, m) = (c[4].parse::<i64>().ok()?, c[5].parse::<i64>().ok()?);
    let sec = c.get(6).and_then(|x| x.as_str().parse::<i64>().ok()).unwrap_or(0);
    if h > 23 || m > 59 {
        return None;
    }
    let tod = (h * 3600 + m * 60 + sec) as f64;
    if let Some(y) = c.get(1) {
        let days = days_from_civil(y.as_str().parse().ok()?, c[2].parse().ok()?, c[3].parse().ok()?);
        return Some(days as f64 * 86400.0 + tod - off);
    }
    let local = base + off;
    let day0 = (local / 86400.0).floor() * 86400.0;
    let mut t = day0 + tod - off;
    if t < base - 60.0 {
        t += 86400.0;
    }
    Some(t)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// `YYYY-MM-DD HH:MM` in the given UTC offset.
pub fn fmt_time(t: f64, utc_offset_min: i64) -> String {
    let l = t as i64 + utc_offset_min * 60;
    let (days, sod) = (l.div_euclid(86400), l.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", sod / 3600, sod % 3600 / 60)
}
