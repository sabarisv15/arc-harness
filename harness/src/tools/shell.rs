//! bash tool and background jobs (port of harness/tools/shell.py and fixes.BackgroundJobs).
//!
//! Each call runs in its own process starting in the folder; run_in_background starts a job (id + output file),
//! poll=<id> shows its new output, kill=<id> stops it; a foreground command still running at its timeout is moved to
//! the background instead of being stopped, unless it starts with `sleep`. Job output files live in
//! /spill/<session>/jobs/. Jobs hold their process tree in a Windows Job Object (fix S3), so kill and the run-end
//! kill_all reach every program a command started.

use super::{arg_i64, arg_str, arg_true, Tool, ToolContext, ToolFuture};
use crate::config::Settings;
use crate::sandbox::{ExecResult, JobChild, Sandbox};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

pub struct Job {
    pub id: String,
    pub cmd: String,
    pub proc: JobChild,
    pub out_path: PathBuf,
    pub started: f64,
    pub offset: u64,
    pub killed: bool,
    /// when the harness first saw the job ended (its run time for the exit note)
    pub ended_at: Option<f64>,
    /// the model already saw the job's end (a poll that returned its exit, or its own kill): no exit note
    pub exit_seen: bool,
}

impl Job {
    fn new(id: &str, cmd: &str, proc: JobChild, out_path: PathBuf, started: f64) -> Self {
        Self { id: id.into(), cmd: cmd.into(), proc, out_path, started, offset: 0, killed: false, ended_at: None,
               exit_seen: false }
    }

    fn poll(&mut self) -> Option<i32> {
        match self.proc.child.try_wait() {
            Ok(Some(st)) => {
                if self.ended_at.is_none() {
                    self.ended_at = Some(now());
                }
                Some(st.code().unwrap_or(-1))
            }
            _ => None,
        }
    }
}

/// A background job that has ended, for the exit note (fixes.cwd_job_progress_notes).
#[derive(Debug, Clone)]
pub struct EndedJob {
    pub id: String,
    pub cmd: String,
    pub exit_code: i32,
    pub killed: bool,
    pub run_s: f64,
    /// the output file as the model names it (/spill/...), and the host path
    pub out_file: String,
    pub out_path: PathBuf,
    /// a separate stderr file (a foreground command moved to the background), when it has text
    pub err_path: Option<PathBuf>,
    pub err_file: Option<String>,
    pub exit_seen: bool,
}

/// fixes.background_wake (Claude Code desktop harness, 2026-11-29 audit: a background command keeps running after the
/// turn ends): the longest a main-chat background job (or background subagent) may run, 2 hours; past it, it is stopped
/// and its end is reported like any other exit. Our own limit (the source states none); it bounds what a forgotten
/// server costs.
pub const WAKE_MAX_LIFE_S: f64 = 2.0 * 3600.0;

/// CC1-13-12 / CC1-15-41 / LOG-01-105: a command whose output file passes 5 GB is stopped with a note.
pub const OUTPUT_MAX_BYTES: u64 = 5 * 1024 * 1024 * 1024;
/// LOG-02a-063: the line a stopped command's output file ends with.
pub const KILLED_LINE: &str = "\n[killed]\n";

fn append(p: &Path, text: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(p) {
        let _ = f.write_all(text.as_bytes());
    }
}

fn file_len(p: &Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

pub struct BackgroundJobs {
    pub jobs: BTreeMap<String, Job>,
    pub dir: PathBuf,
    pub n: u32,
    /// output byte cap per job (OUTPUT_MAX_BYTES; tests set a small one)
    pub out_cap: u64,
    poll_max_s: f64,
    keep: bool,
    /// fixes.cwd_job_progress_notes, main chat: (the folder it was recorded in, the directory relative to it) where
    /// the last successful foreground command ended; None = the folder itself
    pub cwd: Option<(String, String)>,
    /// fixes.background_wake, main chat: jobs outlive the turn (the orchestrator does not stop them at its end)
    pub wake: bool,
    /// the longest a job may run before it is stopped (WAKE_MAX_LIFE_S with `wake`); 0 = no limit
    pub max_life_s: f64,
}

impl BackgroundJobs {
    pub fn new(s: &Settings, session_id: &str) -> Self {
        Self { jobs: BTreeMap::new(), dir: Path::new(&s.paths.data_dir).join("spill").join(session_id).join("jobs"), n: 0,
               out_cap: OUTPUT_MAX_BYTES,
               poll_max_s: s.fixes.background_poll_max_s as f64,
               keep: s.fixes.keep_services && s.sandbox.backend == "unsafe", cwd: None, wake: false, max_life_s: 0.0 }
    }

    fn known(&self) -> String {
        if self.jobs.is_empty() { "none".into() } else { self.jobs.keys().cloned().collect::<Vec<_>>().join(", ") }
    }

    pub fn start(&mut self, sandbox: &Sandbox, cmd: &str) -> String {
        if !sandbox.supports_background() {
            return format!("[error] background commands are not available on the '{}' sandbox backend (each command runs as \
                            its own process). Run it in the foreground with timeout_s, or split the work.", sandbox.backend);
        }
        self.n += 1;
        let jid = format!("job{}", self.n);
        let _ = std::fs::create_dir_all(&self.dir);
        let out = self.dir.join(format!("{jid}.out"));
        match sandbox.popen(cmd, &out, None) {
            Ok(proc) => {
                let pid = proc.child.id();
                self.jobs.insert(jid.clone(), Job::new(&jid, cmd, proc, out, now()));
                // parity p17 (2026-11-28): the model started a server here and spent three calls finding that another
                // command could not reach it. Claude Code's sandboxing docs ("A command fails to reach a server on
                // localhost"): on Linux and WSL2 a sandboxed command's localhost is private to that command, and it
                // can reach servers it started itself.
                let private_lo = if sandbox.backend == "native" && sandbox.isolated && sandbox.isolation == "wsl" {
                    " Its localhost is private to this job: another bash command cannot reach a server it starts, so to \
                     test a server, start it and the client in one command."
                } else { "" };
                format!("started background job {jid} (pid {pid}). Poll it with bash(poll='{jid}', wait_s=...) and stop it \
                         with bash(kill='{jid}'). {}{private_lo}", if self.keep { "It keeps running after this task ends." }
                                                    else if self.wake { WAKE_START_LINE }
                                                    else { "It is stopped automatically when this task ends." })
            }
            Err(e) => {
                self.n -= 1;
                format!("[error] {e}")
            }
        }
    }

    fn new_output(j: &mut Job) -> String {
        let Ok(mut f) = std::fs::File::open(&j.out_path) else { return String::new() };
        if f.seek(SeekFrom::Start(j.offset)).is_err() {
            return String::new();
        }
        let mut data = vec![];
        let _ = f.read_to_end(&mut data);
        j.offset += data.len() as u64;
        String::from_utf8_lossy(&data).into_owned()
    }

    /// Wait up to wait_s (capped by the poll window and the run's time limit) for the job to end or print.
    pub async fn poll(&mut self, jid: &str, wait_s: f64, hard_deadline: Option<f64>) -> (String, bool) {
        self.enforce_cap();
        let known = self.known();
        let cap = self.poll_max_s;
        let Some(j) = self.jobs.get_mut(jid) else { return (format!("[error] unknown job id {jid}. Known: {known}"), false) };
        let mut wait = wait_s.max(0.0).min(cap);
        if let Some(d) = hard_deadline {
            wait = wait.min(d - now()).max(0.0);
        }
        let t_end = now() + wait;
        let mut out = Self::new_output(j);
        while j.poll().is_none() && out.is_empty() && now() < t_end {
            tokio::time::sleep(Duration::from_millis(200)).await;
            out = Self::new_output(j);
        }
        if j.poll().is_some() {
            out += &Self::new_output(j);
        }
        let rc = j.poll();
        let el = now() - j.started;
        let head = crate::pystr::rstrip(&out).to_string();
        let pre = if head.is_empty() { String::new() } else { format!("{head}\n") };
        match rc {
            None => (format!("{pre}[job {jid} running, {el:.0}s elapsed]"), true),
            Some(rc) => {
                j.exit_seen = true;
                (format!("{pre}[job {jid} exit {rc}{} after {el:.0}s]", if j.killed { " (killed)" } else { "" }), false)
            }
        }
    }

    /// LOG-01-120, SDK-30-292: jobs that have ended, as (id, command, exit code, output file), for the "job ended" notice.
    pub fn ended(&mut self) -> Vec<(String, String, i32, String)> {
        self.jobs.values_mut().filter_map(|j| j.poll().map(|rc| (j.id.clone(), j.cmd.clone(), rc, j.out_path.display().to_string())))
            .collect()
    }

    /// fixes.cwd_job_progress_notes: the ended jobs with what their exit note needs (run time, output files).
    pub fn ended_info(&mut self, s: &Settings) -> Vec<EndedJob> {
        self.jobs.values_mut().filter_map(|j| {
            let rc = j.poll()?;
            let err = j.out_path.with_extension("err");
            Some(EndedJob { id: j.id.clone(), cmd: j.cmd.clone(), exit_code: rc, killed: j.killed,
                            run_s: (j.ended_at.unwrap_or_else(now) - j.started).max(0.0),
                            out_file: spill_name(s, &j.out_path), out_path: j.out_path.clone(),
                            err_file: (file_len(&err) > 0).then(|| spill_name(s, &err)),
                            err_path: (file_len(&err) > 0).then_some(err), exit_seen: j.exit_seen })
        }).collect()
    }

    /// A job's output since the last look and its exit code once it has ended (Monitor); None for an unknown id.
    pub fn drain(&mut self, jid: &str) -> Option<(String, Option<i32>)> {
        self.enforce_cap();
        let j = self.jobs.get_mut(jid)?;
        let mut out = Self::new_output(j);
        let rc = j.poll();
        if rc.is_some() {
            out += &Self::new_output(j);
        }
        Some((crate::gates::redact_tokens(&out).0, rc)) // TOOLS-16-24: Monitor lines too
    }

    /// CC1-13-12 / CC1-15-41 / LOG-01-105: every running job whose output (stdout file plus a separate stderr file)
    /// has passed out_cap is stopped, and a note goes to its stderr (or its combined output file). Checked whenever a
    /// job is looked at (poll, drain, a foreground wait, each bash call). Returns the ids stopped.
    pub fn enforce_cap(&mut self) -> Vec<String> {
        let cap = self.out_cap;
        let mut stopped = self.enforce_lifetime();
        for j in self.jobs.values_mut() {
            let err = j.out_path.with_extension("err");
            if j.killed || file_len(&j.out_path) + file_len(&err) <= cap || j.poll().is_some() {
                continue;
            }
            j.killed = true;
            j.proc.kill();
            let note = format!("\n[output passed the {} limit, so the command was stopped]\n", cap_text(cap));
            append(if err.is_file() { &err } else { &j.out_path }, &note);
            append(&j.out_path, KILLED_LINE); // LOG-02a-063
            stopped.push(j.id.clone());
        }
        stopped
    }

    /// fixes.background_wake: a running job older than max_life_s is stopped, with a line in its output file saying
    /// why; its exit note follows as for any other end. Checked with the output cap and by the chat's idle watcher.
    pub fn enforce_lifetime(&mut self) -> Vec<String> {
        let life = self.max_life_s;
        let mut stopped = vec![];
        if life <= 0.0 {
            return stopped;
        }
        let t = now();
        for j in self.jobs.values_mut() {
            if j.killed || t - j.started < life || j.poll().is_some() {
                continue;
            }
            j.killed = true;
            j.proc.kill();
            append(&j.out_path, &format!("
[stopped: background jobs run for at most {:.0} hours]
", life / 3600.0));
            append(&j.out_path, KILLED_LINE);
            stopped.push(j.id.clone());
        }
        stopped
    }

    /// fixes.background_wake: the user stopped the chat (or it was deleted): every running job is stopped and no job
    /// end, earlier or now, is reported later. Returns how many were running.
    pub fn kill_all_silent(&mut self) -> usize {
        let n = self.kill_all();
        for j in self.jobs.values_mut() {
            j.exit_seen = true;
        }
        n
    }

    pub fn kill(&mut self, jid: &str) -> String {
        let known = self.known();
        let Some(j) = self.jobs.get_mut(jid) else { return format!("[error] unknown job id {jid}. Known: {known}") };
        j.exit_seen = true; // the result tells the model how the job ended
        if let Some(rc) = j.poll() {
            return format!("[job {jid} already ended with exit {rc}]");
        }
        j.killed = true;
        j.proc.kill();
        append(&j.out_path, KILLED_LINE); // LOG-02a-063
        format!("[job {jid} killed]")
    }

    /// Run end: every running job is stopped (0 orphans). Returns how many were running.
    pub fn kill_all(&mut self) -> usize {
        let mut n = 0;
        for j in self.jobs.values_mut() {
            if j.poll().is_none() {
                j.killed = true;
                j.proc.kill();
                append(&j.out_path, KILLED_LINE); // LOG-02a-063
                n += 1;
            }
        }
        n
    }

    pub fn orphans(&mut self) -> usize {
        self.jobs.values_mut().map(|j| j.poll().is_none()).filter(|running| *running).count()
    }
}

const BASE_DESC: &str = "Run a shell command in the sandbox (workdir /work, Python 3) and get stdout, stderr and the exit code. Use it to run python scripts that read, compute and write files, and to run skill scripts; one script that does many steps is better than many small commands. Each call starts a new shell in /work, or in the directory where the last successful command ended after a cd, while that is inside /work; a command that fails or ends outside /work sends the next call back to /work, and in a subagent every call starts in /work. Variables you export and shell functions do not carry over, so chain steps that need them with && in one call. The default timeout is 120 s (max 600 s); a command still running at its timeout is moved to the background (not stopped) and the result gives its job id and output file. For a command that runs long (a server, a long build or training run) set run_in_background=true; when it exits you get a note between your steps with its exit code, run time and last lines (also for a command moved to the background at its timeout), so do not poll it in a loop or sleep waiting for it. bash(poll='<job id>') shows its new output before then and bash(kill='<job id>') stops it. Jobs are stopped when this task ends. Long output is cut to its start and end, and the full text is saved to a /spill file you can read. There is no internet unless the message says Web is on. To look at files use read, grep or glob, and to change part of a file use edit, rather than cat, find or sed. The user does not see this output, so put what matters from it in your reply. To wait for something (a server to start, a file to appear), use one command with an until-loop that ends when the condition is true, not repeated sleep calls.";
const NET_SENTENCE: &str = "There is no internet unless the message says Web is on. ";
const JOBS_END: &str = "Jobs are stopped when this task ends. ";
/// fixes.background_wake. Claude Code desktop harness, 2026-11-29 audit: a background command keeps running after the
/// model's turn ends, and its exit starts a new turn with a note saying which job finished.
const JOBS_END_WAKE: &str = "In the main chat a job keeps running after your turn ends (at most 2 hours, then it is stopped); if it exits after your turn has ended, a new turn starts for you with its note, so you can end your turn instead of waiting for it. A subagent's jobs stop when the subagent ends. ";
const WAKE_START_LINE: &str = "It keeps running after this turn ends (at most 2 hours); when it exits you get a note, in a new turn if this one has ended.";

/// fixes.cwd_job_progress_notes off: the earlier sentences on the working directory and on background jobs.
const CWD_SENTENCE_OLD: &str = "Each call starts a new shell in /work: cd and export do not carry over to the next call, so chain steps with && in one call or use absolute paths. ";
/// Claude Code desktop harness, 2026-11-29 audit: in the main conversation a successful cd carries over to the next
/// call while it stays inside the folder; a failure or a directory outside it starts the next call in the folder again;
/// subagents and the shell's variables and functions do not carry over.
const CWD_SENTENCE: &str = "Each call starts a new shell in /work, or in the directory where the last successful command ended after a cd, while that is inside /work; a command that fails or ends outside /work sends the next call back to /work, and in a subagent every call starts in /work. Variables you export and shell functions do not carry over, so chain steps that need them with && in one call. ";
const CWD_SENTENCE_NATIVE: &str = "Each call starts a new shell in the user's folder (bash has no /work; use paths relative to the folder, or the scratch folder's Git Bash path), or in the directory where the last successful command ended after a cd, while that is inside the folder; a command that fails or ends outside the folder sends the next call back to the folder, and in a subagent every call starts in the folder. Variables you export and shell functions do not carry over, so chain steps that need them with && in one call. ";
const NATIVE_CWD_OLD: &str = "Each call starts a new shell in /work:";
const NATIVE_CWD_OLD_TO: &str = "Each call starts a new shell in the user's folder (bash has no /work; use paths relative to the folder, or the scratch folder's Git Bash path):";
const BG_SENTENCE_OLD: &str = "For a command that runs long (a server, a long build or training run) set run_in_background=true; then bash(poll='<job id>') shows its new output and bash(kill='<job id>') stops it. ";
/// Claude Code desktop harness, 2026-11-29 audit: a background command notifies the model when it exits, so it does not
/// poll or sleep for it.
const BG_SENTENCE: &str = "For a command that runs long (a server, a long build or training run) set run_in_background=true; when it exits you get a note between your steps with its exit code, run time and last lines (also for a command moved to the background at its timeout), so do not poll it in a loop or sleep waiting for it. bash(poll='<job id>') shows its new output before then and bash(kill='<job id>') stops it. ";

fn base_params() -> Value {
    json!({"type": "object", "properties": {
        "cmd": {"type": "string", "description": "the shell command, run with bash in /work"},
        "timeout_s": {"type": "integer", "description": "seconds to wait for the command (max 600); a command still running then is moved to the background", "default": 120},
        "run_in_background": {"type": "boolean", "description": "start cmd as a background job and return its job id at once (servers, long builds or runs)", "default": false},
        "poll": {"type": "string", "description": "job id: return the job's new output (waits up to wait_s for output or exit)"},
        "kill": {"type": "string", "description": "job id: stop that background job"},
        "wait_s": {"type": "integer", "default": 10, "description": "poll wait in seconds (max 300)"}},
        "required": []})
}

fn keeps_jobs(s: &Settings) -> bool {
    s.fixes.keep_services && s.sandbox.backend == "unsafe"
}

fn schema(s: &Settings, _: Option<&crate::skills::SkillRegistry>) -> Option<(Option<String>, Option<Value>)> {
    let (fx, sb) = (&s.fixes, &s.sandbox);
    let on = fx.cwd_job_progress_notes;
    // BASE_DESC states the flag-on behaviour; with the flag off the earlier sentences come back
    let base = if on { BASE_DESC.to_string() }
               else { BASE_DESC.replace(CWD_SENTENCE, CWD_SENTENCE_OLD).replace(BG_SENTENCE, BG_SENTENCE_OLD) };
    let mut desc = (!on).then(|| base.clone());
    let mut params = None;
    if fx.background_exec {
        let mut p = base_params();
        p["properties"]["background"] = json!({"type": "boolean", "description": "same as run_in_background"});
        params = Some(p);
    }
    if sb.backend == "unsafe" && (fx.container_env_line || fx.keep_services) {
        let mut d = base.clone();
        if fx.container_env_line {
            d = d.replace(NET_SENTENCE, if sb.network { "This container has internet: pip install, apt-get install and downloads work. " }
                                        else { "This container has no internet. " });
        }
        if keeps_jobs(s) {
            d = d.replace(JOBS_END, "Jobs keep running after this task ends, so a server the task needs stays up. ");
        }
        desc = Some(d);
    }
    if sb.backend == "native" {
        desc = Some(base.replace("Run a shell command in the sandbox (workdir /work, Python 3)",
                                 "Run a command with Git Bash in the user's folder on their Windows computer (python is their Windows Python)")
            .replace(NATIVE_CWD_OLD, NATIVE_CWD_OLD_TO).replace(CWD_SENTENCE, CWD_SENTENCE_NATIVE));
        let mut p = params.clone().unwrap_or_else(base_params);
        p["properties"]["cmd"] = json!({"type": "string", "description": "the command, run with Git Bash in the user's folder (no /work)"});
        params = Some(p);
    }
    if fx.budget_context_fixes {
        // the sentence follows what the harness does with the fixes on (A22 + the failure excerpt below)
        let d = desc.unwrap_or_else(|| base.clone());
        desc = Some(d.replace(LONG_OUT_SENTENCE, LONG_OUT_SENTENCE_BCF));
    }
    if fx.background_wake && !keeps_jobs(s) {
        let d = desc.unwrap_or_else(|| base.clone());
        desc = Some(d.replace(JOBS_END, JOBS_END_WAKE));
    }
    if desc.is_none() && params.is_none() { None } else { Some((desc, params)) }
}

const LONG_OUT_SENTENCE: &str = "Long output is cut to its start and end, and the full text is saved to a /spill file you can read. ";
const LONG_OUT_SENTENCE_BCF: &str = "Long output of a command that succeeded shows its first 2,000 characters and the full text is \
    saved to a /spill file you can read; long output of a command that failed shows its start and its end. ";

/// Claude Code tools reference, "Bash tool behavior > Output limits" (2026-11-22 copy): a failure reaches the model
/// "inline up to roughly 10,000 characters; past that, a head-and-tail excerpt of that size ... with no file path".
pub const FAIL_INLINE_CHARS: usize = 10_000;

/// The head-and-tail excerpt of a failed command's result (the error is usually at the end; the first-2,000 preview of
/// A22 hid it). `text` ends with the "[exit N ...]" line, which the tail keeps.
pub fn failure_excerpt(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    if c.len() <= FAIL_INLINE_CHARS {
        return text.to_string();
    }
    let half = FAIL_INLINE_CHARS / 2;
    let head: String = c[..half].iter().collect();
    let tail: String = c[c.len() - half..].iter().collect();
    format!("{head}\n...\n[output cut: {} characters; showing the first {half} and the last {half}, {} omitted. Re-run with a \
             narrower command or redirect the output to a file to see the middle.]\n...\n{tail}", c.len(), c.len() - 2 * half)
}

fn cd_re() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"(^|[;&|\s(])(cd|pushd|popd|chdir)\b").unwrap())
}

/// File names in the command, for the run receipt only.
fn track(ctx: &ToolContext, cmd: &str) {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r#"(?:>|>>|-o\s+|open\(['"])\s*(/work/[^\s'")]+|[\w./-]+\.(?:md|csv|xlsx|docx|pptx|pdf|png|json|txt|py))"#).unwrap());
    let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for c in r.captures_iter(cmd) {
        if let Some(m) = c.get(1) {
            st.files_touched.insert(m.as_str().to_string());
        }
    }
}

fn spill_name(s: &Settings, p: &Path) -> String {
    let root = super::spill_root(s);
    let rp = crate::sandbox::resolve(p);
    if crate::sandbox::is_within(&rp, &root) {
        let rel: Vec<String> = rp.components().skip(root.components().count()).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
        return format!("/spill/{}", rel.join("/"));
    }
    p.to_string_lossy().into_owned()
}

fn cap_text(cap: u64) -> String {
    if cap >= 1 << 30 { format!("{} GB", cap >> 30) } else { format!("{cap} bytes") }
}

/// A finished command's output file, head + tail when over limit bytes. CC1-15-41 / LOG-01-105: only the head and the
/// tail are read (seek), not the whole file. LOG-02a-066: neither cut falls inside a UTF-8 character; the head backs
/// off to the start of a character and the tail starts at one.
pub fn read_capped(p: &Path, limit: usize) -> String {
    let Ok(mut f) = std::fs::File::open(p) else { return String::new() };
    let total = f.metadata().map(|m| m.len()).unwrap_or(0) as usize;
    if total <= limit {
        let mut data = vec![];
        let _ = f.read_to_end(&mut data);
        return String::from_utf8_lossy(&data).into_owned();
    }
    let half = limit / 2;
    let mut head = vec![0u8; half];
    let _ = f.read_exact(&mut head);
    let mut tail = vec![0u8; half];
    if f.seek(SeekFrom::Start((total - half) as u64)).is_ok() {
        let _ = f.read_exact(&mut tail);
    }
    let cont = |b: u8| b & 0xC0 == 0x80;
    // head: a character the cut split is dropped whole
    let mut h = head.len();
    let mut i = h;
    while i > 0 && h - i < 3 && cont(head[i - 1]) {
        i -= 1;
    }
    if i > 0 {
        let lead = head[i - 1];
        let need = if lead >= 0xF0 { 4 } else if lead >= 0xE0 { 3 } else if lead >= 0xC0 { 2 } else { 1 };
        if h - (i - 1) < need {
            h = i - 1;
        }
    }
    // tail: skip continuation bytes at its start
    let t = tail.iter().take(4).take_while(|b| cont(**b)).count();
    let (head, tail) = (&head[..h], &tail[t..]);
    format!("{}\n...[truncated {} chars]...\n{}", String::from_utf8_lossy(head), total - head.len() - tail.len(),
            String::from_utf8_lossy(tail))
}

// ------------------------------------------------------------------ working directory (fixes.cwd_job_progress_notes)
// Claude Code desktop harness, 2026-11-29 audit: in the main conversation, when a command changes directory with cd and
// succeeds, the next bash call starts there, as long as it is inside the folder; a command that fails or ends outside
// starts the next call back in the folder root. Variables and functions do not carry over; subagents start in the root.
// The end directory is read from a marker line the wrapped command writes to stderr at exit (an EXIT trap), which is
// taken out before the model sees the output. The directory is kept relative to the folder, so the same value works
// whichever shell the command runs in (Git Bash, the WSL sandbox, bwrap's /work).

/// The marker that starts the line the EXIT trap writes: RS "arc-cwd" US <start dir> US <end dir>.
const CWD_MARK: &str = "\u{1e}arc-cwd\u{1f}";

/// The command as run: `rel` = the directory to start in (relative to the folder); `record` adds the EXIT trap that
/// reports where it ended.
pub fn cwd_wrap(cmd: &str, rel: Option<&str>, record: bool) -> String {
    let mut w = String::new();
    if record {
        w.push_str("__arc_root=$PWD\n");
    }
    if let Some(r) = rel.filter(|r| !r.is_empty()) {
        let q = crate::sandbox::sh_quote(r);
        let gone = crate::sandbox::sh_quote(&format!("[cwd reset: {r} is not there any more; this command runs in the folder root]"));
        w.push_str(&format!("cd -- {q} 2>/dev/null || printf '%s\\n' {gone} >&2\n"));
    }
    if record {
        w.push_str("trap 'printf \"\\n\\036arc-cwd\\037%s\\037%s\\n\" \"$__arc_root\" \"$PWD\" >&2' EXIT\n");
    }
    w.push_str(cmd);
    w
}

/// stderr without the marker line, and the (start, end) directories it reported.
pub fn take_cwd_marker(stderr: &str) -> (String, Option<(String, String)>) {
    let Some(i) = stderr.rfind(CWD_MARK) else { return (stderr.to_string(), None) };
    let rest = &stderr[i + CWD_MARK.len()..];
    let end = rest.find('\n').unwrap_or(rest.len());
    let line = rest[..end].trim_end_matches('\r');
    let after = &rest[(end + 1).min(rest.len())..];
    let before = stderr[..i].strip_suffix('\n').unwrap_or(&stderr[..i]);
    let dirs = line.split_once('\u{1f}').map(|(a, b)| (a.to_string(), b.to_string()));
    (format!("{before}{after}"), dirs)
}

/// Every marker line taken out (an output file's tail for the exit note).
pub fn strip_cwd_markers(text: &str) -> String {
    let mut t = text.to_string();
    while t.contains(CWD_MARK) {
        t = take_cwd_marker(&t).0;
    }
    t
}

/// `pwd` relative to `root` ("" = the root itself), None when it is outside.
pub fn rel_inside(root: &str, pwd: &str) -> Option<String> {
    let r = root.trim_end_matches('/');
    let p = pwd.trim_end_matches('/');
    if p == r {
        return Some(String::new());
    }
    let rest = p.strip_prefix(r)?.strip_prefix('/')?;
    if rest.split('/').any(|c| c == "..") {
        return None;
    }
    Some(rest.to_string())
}

/// The last `n` lines of a job's output file (its last 16 KB are read), marker lines taken out.
pub fn tail_lines(p: &Path, n: usize) -> String {
    let Ok(mut f) = std::fs::File::open(p) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(16 * 1024);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let mut data = vec![];
    let _ = f.read_to_end(&mut data);
    let text = strip_cwd_markers(&String::from_utf8_lossy(&data));
    let text = crate::pystr::rstrip(&text);
    let lines: Vec<&str> = text.lines().collect();
    let mut from = lines.len().saturating_sub(n);
    if start > 0 && from == 0 && !lines.is_empty() {
        from = 1; // the first line read may be cut
    }
    lines[from..].join("\n")
}

/// Run cmd; still running at timeout_s: it stays a background job. (result or None, job id)
async fn run_or_move(ctx: &ToolContext, cmd: &str, shown: &str, timeout_s: u64) -> Result<(Option<ExecResult>, String), String> {
    let sb = ctx.sandbox.read().await;
    sb.ensure_network().await;
    let mut jobs = ctx.jobs.lock().await;
    jobs.n += 1;
    let jid = format!("job{}", jobs.n);
    let _ = std::fs::create_dir_all(&jobs.dir);
    let (out, err) = (jobs.dir.join(format!("{jid}.out")), jobs.dir.join(format!("{jid}.err")));
    let t0 = now();
    let proc = match sb.popen(cmd, &out, Some(&err)) {
        Ok(p) => p,
        Err(e) => {
            jobs.n -= 1;
            return Err(format!("SandboxUnavailable: {e}"));
        }
    };
    // in the job table from the start, so a Stop during the foreground wait kills it too
    jobs.jobs.insert(jid.clone(), Job::new(&jid, shown, proc, out.clone(), t0));
    drop(jobs);
    let lim = if sb.max_output > 0 { sb.max_output } else { 1_000_000 };
    drop(sb);
    let deadline = std::time::Instant::now() + Duration::from_secs(timeout_s);
    loop {
        let code = {
            let mut jobs = ctx.jobs.lock().await;
            jobs.enforce_cap(); // CC1-15-41
            match jobs.jobs.get_mut(&jid) {
                Some(j) => j.poll(),
                None => Some(-1),
            }
        };
        if let Some(code) = code {
            let r = ExecResult { stdout: read_capped(&out, lim), stderr: read_capped(&err, lim / 4), exit_code: code,
                                 duration_s: now() - t0, timed_out: false, truncated: false };
            let mut jobs = ctx.jobs.lock().await;
            jobs.jobs.remove(&jid);
            jobs.n -= 1; // finished in time: no job was made, the id is free again
            let _ = std::fs::remove_file(&out);
            let _ = std::fs::remove_file(&err);
            return Ok((Some(r), String::new()));
        }
        if std::time::Instant::now() >= deadline {
            return Ok((None, jid));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn run_bash<'a>(ctx: &'a ToolContext, a: Map<String, Value>) -> ToolFuture<'a> {
    Box::pin(bash(ctx, a))
}

async fn bash(ctx: &ToolContext, a: Map<String, Value>) -> Result<String, String> {
    let s = ctx.settings.clone();
    let cmd = arg_str(&a, "cmd").unwrap_or_default();
    let mut bg = arg_true(&a, "run_in_background");
    if arg_true(&a, "background") && s.fixes.background_exec {
        bg = true;
    }
    let poll = arg_str(&a, "poll").unwrap_or_default();
    let kill = arg_str(&a, "kill").unwrap_or_default();
    // CC2-24-146: a command that contains a capped substring runs at most that many times in this chat (substring
    // matching; fan-out through xargs or find -exec is not detected)
    if !cmd.is_empty() && !s.sandbox.script_caps.is_empty() {
        let mut st = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        for (sub, cap) in &s.sandbox.script_caps {
            if !sub.is_empty() && cmd.contains(sub.as_str()) {
                let n = st.script_runs.entry(sub.clone()).or_insert(0);
                if *n >= *cap {
                    return Ok(format!("[error] not run: commands containing {sub:?} may run {cap} time(s) in this chat (sandbox.script_caps), and that is used up."));
                }
                *n += 1;
            }
        }
    }
    ctx.jobs.lock().await.enforce_cap(); // CC1-13-12: background jobs over the output cap are stopped
    // fixes.cwd_job_progress_notes: the working directory carries over in the main chat only (depth 0)
    let carry = s.fixes.cwd_job_progress_notes && ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).depth == 0;
    if bg || !poll.is_empty() || !kill.is_empty() {
        if !kill.is_empty() {
            return Ok(ctx.jobs.lock().await.kill(&kill));
        }
        if !poll.is_empty() {
            let wait = arg_i64(&a, "wait_s").unwrap_or(10) as f64;
            let dl = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline;
            // TOOLS-16-24: a background job's output is redacted like a foreground command's
            return Ok(crate::gates::redact_tokens(&ctx.jobs.lock().await.poll(&poll, wait, dl).await.0).0);
        }
        if cmd.is_empty() {
            return Ok("[error] bash(run_in_background=true) needs cmd".into());
        }
        track(ctx, &cmd);
        let sb = ctx.sandbox.read().await;
        sb.ensure_network().await;
        let mut jobs = ctx.jobs.lock().await;
        // fixes.cwd_job_progress_notes: a background job starts where the next foreground command would
        let start_rel = if carry { jobs.cwd.as_ref().filter(|(w, _)| *w == sb.workdir).map(|(_, r)| r.clone()) } else { None };
        let run_cmd = if start_rel.is_some() { cwd_wrap(&cmd, start_rel.as_deref(), false) } else { cmd.clone() };
        let mut out = jobs.start(&sb, &run_cmd);
        let jid = format!("job{}", jobs.n);
        if let Some(j) = jobs.jobs.get_mut(&jid) {
            j.cmd = cmd.clone(); // notices and the Stop hook name the model's command, not the wrapper
        }
        if let Some(j) = jobs.jobs.get(&jid) {
            if !out.starts_with("[error]") {
                out += &format!(" Output file: {} (stdout and stderr).", spill_name(&s, &j.out_path));
            }
        }
        return Ok(out);
    }
    if cmd.is_empty() {
        return Ok("[error] bash needs cmd".into());
    }
    let mut timeout_s = arg_i64(&a, "timeout_s").filter(|t| *t != 0).unwrap_or(120).clamp(1, 600);
    if let Some(dl) = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline {
        timeout_s = timeout_s.min((dl - now()) as i64).max(1);
    }
    let (supports, wd_now) = {
        let sb = ctx.sandbox.read().await;
        (sb.supports_background(), sb.workdir.clone())
    };
    let start_rel = if carry {
        ctx.jobs.lock().await.cwd.as_ref().filter(|(w, _)| *w == wd_now).map(|(_, r)| r.clone())
    } else {
        None
    };
    let run_cmd = if carry { cwd_wrap(&cmd, start_rel.as_deref(), true) } else { cmd.clone() };
    let mut r = if supports && !cmd.trim_start().starts_with("sleep") {
        let (r, jid) = run_or_move(ctx, &run_cmd, &cmd, timeout_s as u64).await?;
        track(ctx, &cmd);
        match r {
            Some(r) => r,
            None => {
                let jobs = ctx.jobs.lock().await;
                let j = &jobs.jobs[&jid];
                let mut msg = format!("Command did not complete within its {timeout_s}s timeout and was moved to the background \
                                       as job {jid}. Its output is being written to {} (stderr: {}). Use bash(poll='{jid}', \
                                       wait_s=...) for new output or bash(kill='{jid}') to stop it; {}",
                                      spill_name(&s, &j.out_path), spill_name(&s, &j.out_path.with_extension("err")),
                                      if keeps_jobs(&s) { "it keeps running after this task ends." } else { "it is stopped when this task ends." });
                if carry && cd_re().is_match(&cmd) {
                    msg += " Directory changes made by the backgrounded command do not apply to later commands: they start \
                            where this one started.";
                } else if cd_re().is_match(&cmd) {
                    msg += " Shell cwd remains /work; directory changes made by the backgrounded command do not apply to \
                            later commands.";
                }
                return Ok(msg);
            }
        }
    } else {
        let sb = ctx.sandbox.read().await;
        let r = sb.run(&run_cmd, Some(timeout_s as u64), &[]).await.map_err(|e| format!("SandboxUnavailable: {e}"))?;
        drop(sb);
        track(ctx, &cmd);
        r
    };
    let mut cwd_note = String::new();
    if carry {
        let (clean, dirs) = take_cwd_marker(&r.stderr);
        r.stderr = clean;
        let ok = r.exit_code == 0 && !r.timed_out;
        let end = dirs.as_ref().and_then(|(root, pwd)| rel_inside(root, pwd));
        let next = if ok { end.clone().filter(|e| !e.is_empty()) } else { None };
        // say so when the next call will not start where this one ended (unknown: where it started)
        let elsewhere = match (&dirs, end.as_deref()) {
            (_, Some(e)) => !e.is_empty(),
            (Some(_), None) => true,
            (None, None) => start_rel.is_some(),
        };
        if next.is_none() && elsewhere {
            cwd_note = if !ok { "[cwd reset: this command failed, so the next one starts in the folder root]".into() }
                       else if dirs.is_some() { "[cwd reset: this command ended outside the folder, so the next one starts in the folder root]".into() }
                       else { "[cwd reset: the next command starts in the folder root]".into() };
        }
        ctx.jobs.lock().await.cwd = next.map(|n| (wd_now.clone(), n));
    }
    // a relative file path in a command that ran in another directory than the folder is not marked as read
    let view_ok = start_rel.is_none() || super::fs::bash_view_target(&cmd).is_some_and(|(t, _)| t.starts_with('/'));
    if view_ok && r.exit_code == 0 && !crate::pystr::strip(&r.stdout).is_empty() && !r.timed_out {
        super::fs::mark_bash_view(ctx, &cmd, r.truncated, Some(r.stdout.chars().count())).await;
    }
    let mut parts = vec![];
    if !crate::pystr::strip(&r.stdout).is_empty() {
        parts.push(crate::pystr::rstrip(&r.stdout).to_string());
    }
    if !crate::pystr::strip(&r.stderr).is_empty() {
        parts.push(format!("[stderr]\n{}", crate::pystr::rstrip(&r.stderr)));
    }
    parts.push(format!("[exit {}{} in {:.1}s]", r.exit_code, if r.timed_out { " TIMEOUT" } else { "" }, r.duration_s));
    if !cwd_note.is_empty() {
        parts.push(cwd_note);
    }
    let text = parts.join("\n");
    // exit 1 of grep, diff, test and the like is a valid result (same list as the doc's), every other non-zero exit a failure
    let failed = r.exit_code != 0 && !(r.exit_code == 1 && crate::hooks::benign_exit1(&cmd));
    // P0-B untrusted-input-isolation (ENG2-09-03 "a probe scans tool outputs (file reads, web fetches, shell output,
    // external tools) before they enter context"; CC2-20-104): shell output gets the same injection scan as read,
    // web_fetch, web_search and MCP results
    let scan = |t: String| {
        // TOOLS-16-24, LOG2E-W33-04: credential tokens are redacted before the output enters the context
        let t = crate::gates::redact_tokens(&t).0;
        let r = crate::gates::scan_injection(&t, "bash output", ctx.settings.gates.injection_scan_enabled);
        if r.blocked { r.redacted } else { t }
    };
    if failed && ctx.settings.fixes.budget_context_fixes {
        return Ok(scan(failure_excerpt(&text)));
    }
    Ok(scan(text))
}

pub fn tools() -> Vec<Tool> {
    vec![Tool { name: "bash", description: BASE_DESC.into(), parameters: base_params(), run: run_bash, read_only: false,
                schema_fn: Some(schema), available: None }]
}
