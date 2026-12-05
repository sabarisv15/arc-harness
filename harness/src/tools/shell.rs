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
}

impl Job {
    fn poll(&mut self) -> Option<i32> {
        match self.proc.child.try_wait() {
            Ok(Some(st)) => Some(st.code().unwrap_or(-1)),
            _ => None,
        }
    }
}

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
}

impl BackgroundJobs {
    pub fn new(s: &Settings, session_id: &str) -> Self {
        Self { jobs: BTreeMap::new(), dir: Path::new(&s.paths.data_dir).join("spill").join(session_id).join("jobs"), n: 0,
               out_cap: OUTPUT_MAX_BYTES,
               poll_max_s: s.fixes.background_poll_max_s as f64,
               keep: s.fixes.keep_services && s.sandbox.backend == "unsafe" }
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
                self.jobs.insert(jid.clone(), Job { id: jid.clone(), cmd: cmd.into(), proc, out_path: out, started: now(),
                                                    offset: 0, killed: false });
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
            Some(rc) => (format!("{pre}[job {jid} exit {rc}{} after {el:.0}s]", if j.killed { " (killed)" } else { "" }), false),
        }
    }

    /// LOG-01-120, SDK-30-292: jobs that have ended, as (id, command, exit code, output file), for the "job ended" notice.
    pub fn ended(&mut self) -> Vec<(String, String, i32, String)> {
        self.jobs.values_mut().filter_map(|j| j.poll().map(|rc| (j.id.clone(), j.cmd.clone(), rc, j.out_path.display().to_string())))
            .collect()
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
        let mut stopped = vec![];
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

    pub fn kill(&mut self, jid: &str) -> String {
        let known = self.known();
        let Some(j) = self.jobs.get_mut(jid) else { return format!("[error] unknown job id {jid}. Known: {known}") };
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

const BASE_DESC: &str = "Run a shell command in the sandbox (workdir /work, Python 3) and get stdout, stderr and the exit code. Use it to run python scripts that read, compute and write files, and to run skill scripts; one script that does many steps is better than many small commands. Each call starts a new shell in /work: cd and export do not carry over to the next call, so chain steps with && in one call or use absolute paths. The default timeout is 120 s (max 600 s); a command still running at its timeout is moved to the background (not stopped) and the result gives its job id and output file. For a command that runs long (a server, a long build or training run) set run_in_background=true; then bash(poll='<job id>') shows its new output and bash(kill='<job id>') stops it. Jobs are stopped when this task ends. Long output is cut to its start and end, and the full text is saved to a /spill file you can read. There is no internet unless the message says Web is on. To look at files use read, grep or glob, and to change part of a file use edit, rather than cat, find or sed.";
const NET_SENTENCE: &str = "There is no internet unless the message says Web is on. ";
const JOBS_END: &str = "Jobs are stopped when this task ends. ";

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
    let mut desc = None;
    let mut params = None;
    if fx.background_exec {
        let mut p = base_params();
        p["properties"]["background"] = json!({"type": "boolean", "description": "same as run_in_background"});
        params = Some(p);
    }
    if sb.backend == "unsafe" && (fx.container_env_line || fx.keep_services) {
        let mut d = BASE_DESC.to_string();
        if fx.container_env_line {
            d = d.replace(NET_SENTENCE, if sb.network { "This container has internet: pip install, apt-get install and downloads work. " }
                                        else { "This container has no internet. " });
        }
        if keeps_jobs(s) {
            d = d.replace(JOBS_END, "Jobs keep running after this task ends, so a server the task needs stays up. ");
        }
        // When running outside a /work container mount, do not tell the model bash starts in /work.
        if !std::path::Path::new("/work").exists() {
            d = d.replace("Run a shell command in the sandbox (workdir /work, Python 3)",
                          "Run a shell command in the workspace folder (Python 3)")
                 .replace("Each call starts a new shell in /work:",
                          "Each call starts a new shell in the workspace folder (bash has no /work; use relative paths):");
            let mut p = params.clone().unwrap_or_else(base_params);
            p["properties"]["cmd"] = json!({"type": "string", "description": "the command, run with bash in the workspace folder (use relative paths, not /work)"});
            params = Some(p);
        }
        desc = Some(d);
    }
    if sb.backend == "native" {
        desc = Some(BASE_DESC.replace("Run a shell command in the sandbox (workdir /work, Python 3)",
                                      "Run a command with Git Bash in the user's folder on their Windows computer (python is their Windows Python)")
            .replace("Each call starts a new shell in /work:",
                     "Each call starts a new shell in the user's folder (bash has no /work; use paths relative to the folder, or the scratch folder's Git Bash path):"));
        let mut p = params.clone().unwrap_or_else(base_params);
        p["properties"]["cmd"] = json!({"type": "string", "description": "the command, run with Git Bash in the user's folder (no /work)"});
        params = Some(p);
    }
    if fx.budget_context_fixes {
        // the sentence follows what the harness does with the fixes on (A22 + the failure excerpt below)
        let d = desc.unwrap_or_else(|| BASE_DESC.to_string());
        desc = Some(d.replace(LONG_OUT_SENTENCE, LONG_OUT_SENTENCE_BCF));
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
/// A22 hid it). When the omitted middle contains the first compiler/test diagnostic block (Rust `error[`, TS/JS `FAIL `,
/// Python `Traceback`, `AssertionError`, `panicked at`), keep a 3-part excerpt (head + first middle error + tail) so
/// root-cause diagnostics are not lost between build logs and summary footers. `text` ends with `[exit N ...]`.
pub fn failure_excerpt(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    if c.len() <= FAIL_INLINE_CHARS {
        return text.to_string();
    }
    let half = FAIL_INLINE_CHARS / 2;
    let head_end = half;
    let tail_start = c.len() - half;
    let middle_str: String = c[head_end..tail_start].iter().collect();
    let head_str: String = c[..head_end].iter().collect();
    const MARKERS: [&str; 6] = ["error[", "\nerror:", "\nFAIL ", "AssertionError", "Traceback (most recent", "panicked at"];
    let head_has_diag = MARKERS.iter().any(|m| head_str.contains(m));
    if !head_has_diag {
        if let Some(byte_pos) = MARKERS.iter().filter_map(|m| middle_str.find(m)).min() {
            // Walk back to start of line containing the first diagnostic marker
            let line_start_b = middle_str[..byte_pos].rfind('\n').map(|p| p + 1).unwrap_or(0);
            let mid_char_off = middle_str[..line_start_b].chars().count();
            let diag_start = head_end + mid_char_off;
            let h_keep = FAIL_INLINE_CHARS / 4;          // 2,500 chars
            let m_keep = (FAIL_INLINE_CHARS * 35) / 100; // 3,500 chars
            let t_keep = FAIL_INLINE_CHARS - h_keep - m_keep; // 4,000 chars
            let diag_end = (diag_start + m_keep).min(c.len().saturating_sub(t_keep));
            if diag_end > diag_start + 40 {
                let h: String = c[..h_keep].iter().collect();
                let m: String = c[diag_start..diag_end].iter().collect();
                let t: String = c[c.len() - t_keep..].iter().collect();
                let omitted = c.len().saturating_sub(h_keep + (diag_end - diag_start) + t_keep);
                return format!(
                    "{h}\n...\n[output cut: {} characters; showing first {h_keep}, first diagnostic ({} chars), and last {t_keep}, {omitted} omitted.]\n...\n{m}\n...\n{t}",
                    c.len(), diag_end - diag_start
                );
            }
        }
    }
    let head: String = c[..half].iter().collect();
    let tail: String = c[c.len() - half..].iter().collect();
    format!("{head}\n...\n[output cut: {} characters; showing the first {half} and the last {half}, {} omitted. Re-run with a \
             narrower command or redirect the output to a file to see the middle.]\n...\n{tail}", c.len(), c.len() - 2 * half)
}

fn cd_re() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"(^|[;&|\s(])(cd|pushd|popd|chdir)\b").unwrap())
}

/// Detect explicit outbound network invocations in shell commands so `web = false` ("Stay offline")
/// is enforced even on `unsafe` / `native` sandbox backends that lack an OS network namespace.
pub fn offline_network_reason(cmd: &str) -> Option<&'static str> {
    static CLI_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static SCRIPT_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static GIT_NET_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let cli = CLI_RE.get_or_init(|| {
        regex::RegexBuilder::new(
            r"(^|[;&|(\s`])(curl|wget|ssh|scp|sftp|nc|ncat|netcat|telnet|ftp|rsync|invoke-webrequest|invoke-restmethod)\b"
        )
        .case_insensitive(true)
        .build()
        .unwrap()
    });
    if cli.is_match(cmd) {
        return Some("network CLI command");
    }
    let script = SCRIPT_RE.get_or_init(|| {
        regex::RegexBuilder::new(
            r"(urllib\.request|urllib3|http\.client|requests\.(get|post|put|delete|head|patch|request|Session)|httpx\.(get|post|put|delete|Client|AsyncClient)|aiohttp\.ClientSession|socket\.create_connection|urlopen\s*\(|fetch\s*\(\s*['\x22]https?://)"
        )
        .case_insensitive(true)
        .build()
        .unwrap()
    });
    if script.is_match(cmd) {
        return Some("outbound HTTP/socket call");
    }
    let git_net = GIT_NET_RE.get_or_init(|| {
        regex::RegexBuilder::new(r"\bgit\s+(clone|fetch|pull|push|ls-remote)\b")
            .case_insensitive(true)
            .build()
            .unwrap()
    });
    if git_net.is_match(cmd) {
        return Some("remote git network command");
    }
    None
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

/// Run cmd; still running at timeout_s: it stays a background job. (result or None, job id)
async fn run_or_move(ctx: &ToolContext, cmd: &str, timeout_s: u64) -> Result<(Option<ExecResult>, String), String> {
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
    jobs.jobs.insert(jid.clone(), Job { id: jid.clone(), cmd: cmd.into(), proc, out_path: out.clone(), started: t0, offset: 0,
                                        killed: false });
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

/// The search engine whose result page a shell command fetches, if any (see bash).
pub(crate) fn search_page_host(cmd: &str) -> Option<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r"(?i)(?:https?://|\b)((?:www\.)?google\.[a-z.]{2,6}/search|(?:www\.|cn\.)?bing\.com/(?:search|news/search)|(?:html\.|lite\.)?duckduckgo\.com/(?:html|lite)?/?\?|(?:html|lite)\.duckduckgo\.com|(?:www\.)?mojeek\.com/search|search\.yahoo\.com/search|(?:www\.)?startpage\.com/(?:do/)?search|search\.brave\.com/search|(?:www\.)?ecosia\.org/search|yandex\.[a-z]{2,3}/search)",
        )
        .unwrap()
    });
    if !regex::Regex::new(r"\b(curl|wget|python3?|node|lynx|w3m|links|http)\b").unwrap().is_match(cmd) {
        return None;
    }
    re.captures(cmd).map(|c| c[1].split('/').next().unwrap_or("").to_lowercase())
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
    if !cmd.is_empty() {
        ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).unrun_scripts.retain(|_, name| !cmd.contains(name.as_str()));
    }
    // Enforce "Stay offline" (`web == Some(false)`) on backends without an OS network namespace (`unsafe` / `native`).
    if !cmd.is_empty() {
        let web_off = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).web == Some(false);
        if web_off {
            let backend = ctx.sandbox.read().await.backend.clone();
            if backend == "unsafe" || backend == "native" {
                if let Some(why) = offline_network_reason(&cmd) {
                    return Ok(format!(
                        "[not allowed] bash: Web is off for this message (stay offline), so outbound network access ({why}) \
                         is blocked. Ask the user to turn Web on, or run local offline commands only."
                    ));
                }
            }
        }
    }
    // A search engine's result page fetched from bash (curl/wget/python on google.com/search, bing.com/search,
    // html.duckduckgo.com, ...) is not run: those pages answer scripts with a CAPTCHA or an empty page, and web_search
    // already queries them. Bug from benchmark logs (AssistantBench dev e6bc98 and c7afe0, 2026-12-05): after weak
    // search results, 31 bash calls each went to hand-rolled engine queries until the ~870 s wall limit. Claude
    // Code's documented command blocklist ("blocks risky commands that fetch arbitrary content from the web like curl
    // and wget by default", code.claude.com/docs/en/security), narrowed to result pages so APIs and files still work.
    if !cmd.is_empty() {
        if let Some(host) = search_page_host(&cmd) {
            return Ok(format!(
                "[not run] bash: {host} result pages give scripts a CAPTCHA or an empty page here, and web_search already \
                 queries the search engines. Use web_search with other words (a name, a site's own term, or \
                 allowed_domains for a site that has the data), then web_fetch or web_browser on a result's URL."
            ));
        }
    }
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
        let mut out = jobs.start(&sb, &cmd);
        let jid = format!("job{}", jobs.n);
        if let Some(j) = jobs.jobs.get(&jid) {
            if !out.starts_with("[error]") {
                out += &format!(" Output file: {} (stdout and stderr; virtual /spill path — inspect with read(path=...) or bash(poll='{jid}'), not shell cat/tail, and stop with bash(kill='{jid}')).", spill_name(&s, &j.out_path));
            }
        }
        return Ok(out);
    }
    if cmd.is_empty() {
        return Ok("[error] bash needs cmd".into());
    }
    let mut timeout_s = arg_i64(&a, "timeout_s").filter(|t| *t != 0).unwrap_or(120).clamp(1, 600);
    let mut near_deadline = false;
    if let Some(dl) = ctx.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).wall_deadline {
        let rem = (dl - now()) as i64;
        if rem < 5 {
            near_deadline = true;
        }
        timeout_s = timeout_s.min(rem).max(1);
    }
    let supports = ctx.sandbox.read().await.supports_background();
    let r = if supports && !near_deadline && !cmd.trim_start().starts_with("sleep") {
        let (r, jid) = run_or_move(ctx, &cmd, timeout_s as u64).await?;
        track(ctx, &cmd);
        match r {
            Some(r) => r,
            None => {
                let jobs = ctx.jobs.lock().await;
                let j = &jobs.jobs[&jid];
                let mut msg = format!("Command did not complete within its {timeout_s}s timeout and was moved to the background \
                                       as job {jid}. Output: {} (stderr: {}; virtual /spill paths — inspect with read(path=...) \
                                       or bash(poll='{jid}', wait_s=...), not shell cat/tail, and stop with bash(kill='{jid}') \
                                       instead of pkill; {})",
                                      spill_name(&s, &j.out_path), spill_name(&s, &j.out_path.with_extension("err")),
                                      if keeps_jobs(&s) { "it keeps running after this task ends" } else { "it is stopped when this task ends" });
                if cd_re().is_match(&cmd) {
                    msg += " Shell cwd remains /work; directory changes made by the backgrounded command do not apply to \
                            later commands.";
                }
                return Ok(msg);
            }
        }
    } else {
        let sb = ctx.sandbox.read().await;
        let r = sb.run(&cmd, Some(timeout_s as u64), &[]).await.map_err(|e| format!("SandboxUnavailable: {e}"))?;
        drop(sb);
        track(ctx, &cmd);
        r
    };
    if r.exit_code == 0 && !crate::pystr::strip(&r.stdout).is_empty() && !r.timed_out {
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
