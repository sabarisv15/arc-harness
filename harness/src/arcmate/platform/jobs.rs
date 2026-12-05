//! Item 42: interactive background jobs. A job runs `bash -c <cmd>` in its own process group with piped stdin;
//! `job_io` writes characters to its stdin (prompts, REPLs, y/n questions) and returns the output produced since the
//! last poll, waiting up to `yield_ms` for new output or exit. Jobs outlive the tool call; stalled jobs feed the
//! runtime nudges (item 56).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const OUT_CAP: usize = 1 << 20;

pub struct Job {
    pub id: String,
    pub owner: String,
    pub cmd: String,
    pub started: Instant,
    pub out: Mutex<String>,
    /// byte offset already returned to the model
    pub read_to: Mutex<usize>,
    pub last_output: Mutex<Instant>,
    pub exit: Mutex<Option<i32>>,
    pub stdin: tokio::sync::Mutex<Option<tokio::process::ChildStdin>>,
    pub pid: Option<u32>,
    /// running under a pseudo-terminal (control bytes go to the tty)
    pub pty: bool,
    pub notify: tokio::sync::Notify,
}

fn table() -> &'static Mutex<BTreeMap<String, Arc<Job>>> {
    static T: OnceLock<Mutex<BTreeMap<String, Arc<Job>>>> = OnceLock::new();
    T.get_or_init(Default::default)
}

pub fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn push_out(j: &Job, s: &str) {
    let mut o = lock(&j.out);
    o.push_str(s);
    if o.len() > OUT_CAP {
        let cut = o.len() - OUT_CAP;
        let mut c = cut;
        while !o.is_char_boundary(c) {
            c += 1;
        }
        o.drain(..c);
        let mut r = lock(&j.read_to);
        *r = r.saturating_sub(c);
    }
    *lock(&j.last_output) = Instant::now();
    j.notify.notify_waiters();
}

pub fn start(owner: &str, cmd: &str, workdir: &str, env: &[(String, String)]) -> Result<Arc<Job>, String> {
    // a pseudo-terminal (util-linux `script`) so programs prompt and flush as they would for a person
    let pty = std::env::var("ARCMATE_JOB_PTY").map(|v| v != "0").unwrap_or(true) && std::path::Path::new("/usr/bin/script").exists();
    let mut c = if pty {
        let mut c = tokio::process::Command::new("/usr/bin/script");
        c.args(["-qefc", cmd, "/dev/null"]);
        c
    } else {
        let mut c = tokio::process::Command::new("bash");
        c.arg("-c").arg(cmd);
        c
    };
    c.current_dir(workdir).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped()).kill_on_drop(false);
    for (k, v) in env {
        c.env(k, v);
    }
    #[cfg(unix)]
    c.process_group(0);
    let mut child = c.spawn().map_err(|e| format!("[error] could not start: {e}"))?;
    let id = format!("job{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    let job = Arc::new(Job { id: id.clone(), owner: owner.into(), cmd: cmd.into(), started: Instant::now(), out: Mutex::new(String::new()),
                             read_to: Mutex::new(0), last_output: Mutex::new(Instant::now()), exit: Mutex::new(None),
                             stdin: tokio::sync::Mutex::new(child.stdin.take()), pid: child.id(), pty, notify: tokio::sync::Notify::new() });
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
                   child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)].into_iter().flatten() {
        let j = job.clone();
        tokio::spawn(async move {
            let mut s = stream;
            let mut buf = vec![0u8; 8192];
            while let Ok(n) = s.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                push_out(&j, &String::from_utf8_lossy(&buf[..n]).replace("\r\n", "\n"));
            }
        });
    }
    let j = job.clone();
    tokio::spawn(async move {
        let st = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(-1);
        tokio::time::sleep(Duration::from_millis(50)).await; // let readers drain
        *lock(&j.exit) = Some(st);
        j.notify.notify_waiters();
    });
    lock(table()).insert(id, job.clone());
    Ok(job)
}

/// A job by id, only if `owner` started it (empty owner = any).
pub fn get_owned(owner: &str, id: &str) -> Option<Arc<Job>> {
    get(id).filter(|j| owner.is_empty() || j.owner == owner)
}

pub fn get(id: &str) -> Option<Arc<Job>> {
    lock(table()).get(id).cloned()
}

/// Typed input as a person would send it: a line gets Enter unless it already ends with one, is a control key, or
/// `enter` is false.
pub fn with_enter(chars: &str, enter: bool) -> String {
    let ctl = chars.contains("\\x03") || chars.contains("\\x04") || chars.contains('\x03') || chars.contains('\x04');
    if chars.is_empty() || !enter || ctl || chars.ends_with('\n') || chars.ends_with("\\n") {
        chars.to_string()
    } else {
        format!("{chars}\n")
    }
}

pub fn running_count() -> usize {
    lock(table()).values().filter(|j| lock(&j.exit).is_none()).count()
}

pub fn list(owner: &str) -> Vec<Arc<Job>> {
    lock(table()).values().filter(|j| owner.is_empty() || j.owner == owner).cloned().collect()
}

/// Write `chars` (escape sequences \n, \x03 (Ctrl-C), \x04 (EOF) honored) and collect new output.
pub async fn io(job: &Job, chars: &str, yield_ms: u64) -> String {
    if !chars.is_empty() {
        let data = chars.replace("\\n", "\n").replace("\\x03", "\x03").replace("\\x04", "\x04");
        if data.contains('\x03') && !job.pty {
            interrupt(job);
        }
        if data.contains('\x03') && job.pty {
            // the byte reaches the tty's foreground job; if the program has not set up the terminal yet, signal it directly
            let mut g = job.stdin.lock().await;
            if let Some(si) = g.as_mut() {
                let _ = si.write_all(b"\x03").await;
                let _ = si.flush().await;
            }
            drop(g);
            tokio::time::sleep(Duration::from_millis(400)).await;
            if lock(&job.exit).is_none() {
                if let Some(p) = job.pid {
                    let _ = tokio::process::Command::new("pkill").args(["-INT", "-P", &p.to_string()]).status().await;
                }
            }
        }
        let data = if job.pty { data.replace('\x03', "") } else { data };
        let mut g = job.stdin.lock().await;
        if data.contains('\x04') && !job.pty {
            *g = None; // close stdin = EOF
        } else if let Some(si) = g.as_mut() {
            let _ = si.write_all(data.as_bytes()).await;
            let _ = si.flush().await;
        }
    }
    let deadline = Instant::now() + Duration::from_millis(yield_ms.clamp(50, 30_000));
    loop {
        let has_new = lock(&job.out).len() > *lock(&job.read_to);
        let done = lock(&job.exit).is_some();
        if done || (has_new && Instant::now() + Duration::from_millis(0) >= deadline) {
            break;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        // after first output, linger briefly for the rest of the burst
        let wait = if has_new { left.min(Duration::from_millis(300)) } else { left };
        if tokio::time::timeout(wait, job.notify.notified()).await.is_err() && has_new {
            break;
        }
    }
    let out = lock(&job.out);
    let mut r = lock(&job.read_to);
    let new = out[(*r).min(out.len())..].to_string();
    *r = out.len();
    let status = match *lock(&job.exit) { Some(c) => format!("[exited {c}]"), None => "[running]".into() };
    let new = if new.len() > 16_000 { format!("{}\n…[{} bytes cut]…\n{}", &new[..new.char_indices().nth(6000).map(|x| x.0).unwrap_or(0)],
                                              new.len() - 12_000, &new[new.char_indices().rev().nth(6000).map(|x| x.0).unwrap_or(0)..]) } else { new };
    format!("{status} {}\n{new}", job.id)
}

pub fn interrupt(job: &Job) {
    #[cfg(unix)]
    if let Some(p) = job.pid {
        unsafe { libc::kill(-(p as i32), libc::SIGINT) };
    }
}

pub fn kill(job: &Job) {
    #[cfg(unix)]
    if let Some(p) = job.pid {
        unsafe { libc::kill(-(p as i32), libc::SIGKILL) };
    }
}

/// Running jobs with no output for `quiet_s` seconds (for nudges).
pub fn stalled(owner: &str, quiet_s: u64) -> Vec<(String, String, u64)> {
    list(owner).into_iter().filter(|j| lock(&j.exit).is_none())
        .filter_map(|j| { let q = lock(&j.last_output).elapsed().as_secs(); (q >= quiet_s).then(|| (j.id.clone(), j.cmd.clone(), q)) })
        .collect()
}

/// Jobs that finished but whose output was never read.
pub fn unread_finished(owner: &str) -> Vec<String> {
    list(owner).into_iter().filter(|j| lock(&j.exit).is_some() && lock(&j.out).len() > *lock(&j.read_to)).map(|j| j.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn interactive_prompt_roundtrip() {
        let j = start("t", "read -p 'name? ' n; echo \"hi $n\"; read -p 'again? ' m; echo \"bye $m\"", "/tmp", &[]).unwrap();
        let first = io(&j, "", 2000).await;
        assert!(first.contains("name?"), "{first}");
        assert!(first.starts_with("[running]"));
        let second = io(&j, "arc\\n", 2000).await;
        assert!(second.contains("hi arc") && second.contains("again?"), "{second}");
        let third = io(&j, "mate\n", 3000).await;
        assert!(third.contains("bye mate"), "{third}");
        let fin = io(&j, "", 2000).await;
        assert!(fin.starts_with("[exited 0]"), "{fin}");
    }

    #[test]
    fn enter_added_like_a_person() {
        assert_eq!(with_enter("y", true), "y\n");
        assert_eq!(with_enter("y\\n", true), "y\\n");
        assert_eq!(with_enter("y", false), "y");
        assert_eq!(with_enter("\\x03", true), "\\x03");
        assert_eq!(with_enter("", true), "");
    }

    #[tokio::test]
    async fn ctrl_c_stops_foreground() {
        let j = start("t2", "echo start; sleep 30; echo never", "/tmp", &[]).unwrap();
        assert!(io(&j, "", 1500).await.contains("start"));
        let out = io(&j, "\\x03", 3000).await;
        assert!(!out.contains("never"), "{out}");
        assert!(lock(&j.exit).is_some(), "{out}");
    }

    #[tokio::test]
    async fn eof_ctrl_c_and_stall() {
        let j = start("t2", "cat", "/tmp", &[]).unwrap();
        let o = io(&j, "abc\n", 1000).await;
        assert!(o.contains("abc"));
        let o = io(&j, "\\x04", 2000).await;
        assert!(o.starts_with("[exited 0]"), "{o}");
        let s = start("t3", "sleep 30", "/tmp", &[]).unwrap();
        assert_eq!(stalled("t3", 0).len(), 1);
        let o = io(&s, "\\x03", 2000).await;
        assert!(o.starts_with("[exited"), "{o}");
        assert!(stalled("t3", 0).is_empty());
    }
}
