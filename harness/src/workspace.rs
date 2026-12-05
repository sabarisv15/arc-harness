//! Port of harness/workspace.py: per-user workspaces versioned with git (one checkpoint commit per user message), the
//! user's own folder without git (desktop), and the note that lists the workspace files with every message.
//!
//! Host-side git runs in a folder the sandbox can write. Fixes over Python (BUGS.md WS1, WS3):
//! every git call names the repository (`--git-dir`, `--work-tree`) and refuses implicit bare repositories, and the
//! repository is checked before each call: `.git` must be a plain folder without `commondir`, and its config may hold
//! only the keys `git init` and the harness write. Claude Code's protected paths (CC2-22-63: `.git/hooks`, `.git/config`
//! and the files that make the folder a bare repository) and its skipped repo-local filter drivers (CC2-07-55) are the
//! source; `safe.bareRepository=explicit` is git's own option for the bare-repository case.

use crate::checkpoints::Store;
use crate::pystr::{repr, strip};
use crate::sandbox::run_program_sync;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

pub const GIT_SAFE: [&str; 6] =
    ["-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false", "-c", "safe.bareRepository=explicit"];

/// The repository config keys a harness workspace may have (git init on Windows and Linux, plus user.name/email).
const CONFIG_KEYS: [&str; 9] = ["core.repositoryformatversion", "core.filemode", "core.bare", "core.logallrefupdates",
                                "core.symlinks", "core.ignorecase", "core.precomposeunicode", "user.email", "user.name"];

struct Out {
    text: String,
    ok: bool,
}

fn git_run(root: &Path, args: &[&str]) -> Out {
    let gd = root.join(".git");
    let mut argv: Vec<String> = vec!["git".into()];
    argv.extend(GIT_SAFE.iter().map(|s| s.to_string()));
    argv.push(format!("--git-dir={}", gd.display()));
    argv.push(format!("--work-tree={}", root.display()));
    argv.extend(args.iter().map(|s| s.to_string()));
    match run_program_sync(argv, Some(root.display().to_string()), Duration::from_secs(60)) {
        Ok(r) if r.timed_out => Out { text: "git error: timed out after 60 s".into(), ok: false },
        Ok(r) => Out { text: strip(&(r.stdout + &r.stderr)).to_string(), ok: r.exit_code == 0 },
        Err(e) => Out { text: format!("git error: {e}"), ok: false },
    }
}

/// None when the repository is the plain one the harness made; else why git must not run in it.
pub fn repo_problem(root: &Path) -> Option<String> {
    let gd = root.join(".git");
    match std::fs::symlink_metadata(&gd) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return Some(".git is not a plain folder (a link or a gitfile)".into()),
        Err(_) => return Some("there is no .git folder".into()),
    }
    if std::fs::symlink_metadata(gd.join("commondir")).is_ok() {
        return Some(".git/commondir exists (it would make git read another repository's config)".into());
    }
    let r = git_run(root, &["config", "--local", "--list", "--name-only"]);
    if !r.ok {
        return Some(format!("the repository config cannot be read: {}", r.text.chars().take(200).collect::<String>()));
    }
    let bad: Vec<&str> = r.text.lines().map(strip).filter(|k| !k.is_empty())
        .filter(|k| !CONFIG_KEYS.contains(&k.to_lowercase().as_str())).collect();
    if !bad.is_empty() {
        return Some(format!("the repository config has keys the harness never writes: {}", bad.join(", ")));
    }
    None
}

/// Python's _git: stdout + stderr, stripped; "git error: ..." when git cannot run or the repository was tampered with.
pub fn git(root: &Path, args: &[&str]) -> String {
    if let Some(p) = repo_problem(root) {
        return format!("git error: not run in {}: {p}", root.display());
    }
    git_run(root, args).text
}

fn git_ok(root: &Path, args: &[&str]) -> Option<String> {
    repo_problem(root).is_none().then(|| git_run(root, args)).filter(|r| r.ok).map(|r| r.text)
}

/// One lock per workspace folder: two git commands in one repository at the same time fail on .git/index.lock.
fn lock_for(p: &Path) -> Arc<Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let mut m = LOCKS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    m.entry(p.to_path_buf()).or_default().clone()
}

fn py_alnum_or_mark(c: char) -> bool {
    use unicode_general_category::{get_general_category as gc, GeneralCategory as G};
    matches!(gc(c), G::UppercaseLetter | G::LowercaseLetter | G::TitlecaseLetter | G::ModifierLetter | G::OtherLetter
        | G::DecimalNumber | G::LetterNumber | G::OtherNumber | G::NonspacingMark | G::SpacingMark | G::EnclosingMark)
}

/// One path component from a user or workspace name. As Python: other characters become "_", at most 64 characters,
/// only dots become "x", a leading dot becomes "_". Fix (WS2, M1): letters keep their combining marks (Tamil vowel
/// signs), and a name that had to be changed, or has capitals (Windows folders ignore case), gets "_" + 8 hex of its
/// SHA-1, so two different names never share a folder. Names that need no change ("owner", "t_00455bd46b") are as
/// before, so existing folders are found.
fn is_windows_device(s: &str) -> bool {
    let stem = s.split('.').next().unwrap_or(s).to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    )
}

pub fn safe_name(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if py_alnum_or_mark(c) || "-_.".contains(c) { c } else { '_' }).take(64).collect();
    // WS-01: strip trailing dots/spaces (invalid on Windows)
    let trimmed = out.trim_end_matches(['.', ' ']).to_string();
    out = trimmed;
    if out.trim_matches('.').is_empty() {
        out = "x".into();
    } else if out.starts_with('.') {
        out = format!("_{}", &out[1..]);
    }
    let reserved = is_windows_device(&out);
    if reserved || out != s || s.chars().any(|c| c.to_lowercase().ne(std::iter::once(c))) {
        out = format!("{out}_{}", &sha1_smol::Sha1::from(s).digest().to_string()[..8]);
    }
    out
}

pub struct Workspace {
    pub path: PathBuf,
    lock: Arc<Mutex<()>>,
}

impl Workspace {
    pub fn new(base: &Path, user: &str, name: &str) -> Result<Self, String> {
        let root = base.join(safe_name(user)).join(safe_name(name));
        let outside = || format!("workspace {}/{} is outside the workspaces folder", repr(user), repr(name));
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        // the folder must lie inside the workspaces folder whatever the names were (2026-11-10: user ".." gave the
        // parent of the data folder); checked after mkdir so a linked folder is caught too
        let (rb, rr) = (base.canonicalize().map_err(|e| e.to_string())?, root.canonicalize().map_err(|e| e.to_string())?);
        if rr == rb || !rr.starts_with(&rb) {
            return Err(outside());
        }
        let ws = Self { lock: lock_for(&rr), path: root };
        {
            let _g = ws.guard();
            if std::fs::symlink_metadata(ws.path.join(".git")).is_err() {
                git_run(&ws.path, &["init", "-q"]);
                git_run(&ws.path, &["config", "user.email", "agent@arcnave.local"]);
                git_run(&ws.path, &["config", "user.name", "arcnave-agent"]);
                let _ = std::fs::write(ws.path.join(".gitignore"), ".skills/\n*.pyc\n__pycache__/\n.cache/\n");
                git(&ws.path, &["add", "-A"]);
                git(&ws.path, &["commit", "-qm", "init", "--allow-empty"]);
            }
        }
        Ok(ws)
    }

    pub fn for_user(settings: &crate::config::Settings, user: &str, name: &str) -> Result<Self, String> {
        Self::new(Path::new(&settings.paths.workspaces_dir), user, name)
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn commit_locked(&self, message: &str) -> String {
        git(&self.path, &["add", "-A"]);
        let m: String = message.chars().take(200).collect();
        git(&self.path, &["commit", "-qm", &m])
    }

    pub fn commit(&self, message: &str) -> String {
        let _g = self.guard();
        self.commit_locked(message)
    }

    pub fn log(&self, n: usize) -> String {
        git(&self.path, &["log", &format!("-{n}"), "--oneline"])
    }

    pub fn diff_stat(&self) -> String {
        git(&self.path, &["diff", "--stat", "HEAD~1", "HEAD"])
    }

    /// Make the files exactly as they were at `rf` (files made since are removed; ignored folders stay). The current
    /// state is committed first, so a restore can itself be undone. A ref that looks like an option is refused.
    pub fn restore(&self, rf: &str) -> String {
        if rf.starts_with('-') || rf.is_empty() {
            return format!("git error: bad ref {}", repr(rf));
        }
        let _g = self.guard();
        let short: String = rf.chars().take(12).collect();
        self.commit_locked(&format!("before restore to {short}"));
        git(&self.path, &["read-tree", "-u", "--reset", rf])
    }

    /// (sha, subject) of the commits whose message names this session, newest first. Python read the newest 5000
    /// commits of any session (WS3: an older session's checkpoints fell out of reach); git's own --grep filters all.
    fn subjects(&self, session_id: &str) -> Vec<(String, String)> {
        let g = format!("--grep={session_id}");
        git_ok(&self.path, &["log", "--format=%H %s", "-F", &g]).unwrap_or_default().lines()
            .filter_map(|l| l.split_once(' ').map(|(a, b)| (a.to_string(), b.to_string()))).collect()
    }

    /// 1-based number of the next user message of this session (follows a rewind).
    pub fn next_turn(&self, session_id: &str) -> i64 {
        let rx = Regex::new(&format!(r"^(checkpoint|rewind) {} (?:to )?turn (\d+):", regex::escape(session_id))).unwrap();
        for (_, subj) in self.subjects(session_id) {
            if let Some(m) = rx.captures(&subj) {
                let n: i64 = m[2].parse().unwrap_or(0);
                return n + if &m[1] == "checkpoint" { 1 } else { 0 };
            }
        }
        1
    }

    /// Commit the files as they are before user message N of this session (an empty commit when nothing changed, so
    /// every message has one). Returns N.
    pub fn checkpoint(&self, session_id: &str) -> i64 {
        let _g = self.guard();
        let n = self.next_turn(session_id);
        git(&self.path, &["add", "-A"]);
        git(&self.path, &["commit", "-qm", &format!("checkpoint {session_id} turn {n}: before user message {n}"), "--allow-empty"]);
        n
    }

    pub fn checkpoint_ref(&self, session_id: &str, turn: i64) -> Option<String> {
        let head = format!("checkpoint {session_id} turn {turn}:");
        self.subjects(session_id).into_iter().find(|(_, s)| s.starts_with(&head)).map(|(sha, _)| sha)
    }

    pub fn rewind_files(&self, session_id: &str, turn: i64) -> Value {
        let Some(rf) = self.checkpoint_ref(session_id, turn) else {
            return json!({"ok": false, "error": format!("no checkpoint before user message {turn} of session {session_id}")});
        };
        let out = self.restore(&rf);
        let low = out.to_lowercase();
        let ok = !["fatal", "error", "git error"].iter().any(|p| low.starts_with(p));
        json!({"ok": ok, "ref": rf, "git": out})
    }

    /// Turn numbers that have a checkpoint commit in this session.
    pub fn turns(&self, session_id: &str) -> Vec<i64> {
        let rx = Regex::new(&format!(r"^checkpoint {} turn (\d+):", regex::escape(session_id))).unwrap();
        let mut v: Vec<i64> = self.subjects(session_id).iter().filter_map(|(_, s)| rx.captures(s).and_then(|m| m[1].parse().ok())).collect();
        v.sort();
        v.dedup();
        v
    }

    /// Whether the files differ from checkpoint `turn` (committed since, or changed in the working tree).
    pub fn changed_since(&self, session_id: &str, turn: i64) -> bool {
        let Some(rf) = self.checkpoint_ref(session_id, turn) else { return false };
        let _g = self.guard();
        let diff = git_ok(&self.path, &["diff", "--name-only", &rf, "HEAD"]).unwrap_or_default();
        let dirty = git_ok(&self.path, &["status", "--porcelain"]).unwrap_or_default();
        !diff.trim().is_empty() || !dirty.trim().is_empty()
    }

    /// Record the rewind, so the next message of this session is number `turn` again.
    pub fn mark_rewind(&self, session_id: &str, turn: i64) {
        let _g = self.guard();
        git(&self.path, &["add", "-A"]);
        git(&self.path, &["commit", "-qm", &format!("rewind {session_id} to turn {turn}: as before user message {turn}"),
                          "--allow-empty"]);
    }
}

/// ARCNAVE-DESKTOP: the user's own folder. No git repository is made in it (a per-message checkpoint would copy the
/// whole folder); P4 (2026-11-25): its checkpoints are the file snapshots of checkpoints.rs, which keep only the files
/// the file tools change (Claude Code checkpointing.md:13-22, 74-99), under `<data>/checkpoints/<session>/`.
pub struct FolderWorkspace {
    pub path: PathBuf,
    /// `<data>/checkpoints`; None = no checkpoints (the old behaviour)
    ckpt_base: Option<PathBuf>,
}

impl FolderWorkspace {
    pub fn new(folder: &str) -> Self {
        let p = PathBuf::from(folder);
        Self { path: crate::sandbox::resolve(&p), ckpt_base: None }
    }
    pub fn with_checkpoints(mut self, data_dir: &Path) -> Self {
        self.ckpt_base = Some(data_dir.join("checkpoints"));
        self
    }
    pub fn store(&self, s: &str) -> Option<Arc<Store>> {
        self.ckpt_base.as_ref().map(|b| Store::open(b, s))
    }
    pub fn commit(&self, _m: &str) -> String {
        String::new()
    }
    pub fn checkpoint(&self, s: &str, prompt: &str) -> i64 {
        self.store(s).map(|st| st.begin_turn(prompt)).unwrap_or(0)
    }
    pub fn rewind_files(&self, s: &str, t: i64) -> Value {
        match self.store(s) {
            Some(st) => st.restore(t, &self.path),
            None => json!({"ok": false, "error": "files in the user's own folder have no checkpoints"}),
        }
    }
    pub fn mark_rewind(&self, s: &str, t: i64) {
        if let Some(st) = self.store(s) {
            st.mark_rewind(t);
        }
    }
}

/// Either kind, as the API hands it to a run.
///
/// P4 choice (2026-11-25): a git workspace keeps its git checkpoints for the files (a commit per message restores the
/// whole tree, bash-only changes too, which is what checkpointing.md:76 and 103-105 send people to version control
/// for); the snapshot store then only keeps each message's prompt (for the rewind menu and refilling the input,
/// checkpointing.md:43). A folder chat has no version control, so the snapshot store tracks its files.
pub enum AnyWorkspace {
    Git(Workspace),
    Folder(FolderWorkspace),
}

impl AnyWorkspace {
    pub fn path(&self) -> &Path {
        match self {
            Self::Git(w) => &w.path,
            Self::Folder(f) => &f.path,
        }
    }
    /// The snapshot store of this chat (prompts for both kinds; files for folder chats).
    pub fn store(&self, s: &str) -> Option<Arc<Store>> {
        match self {
            Self::Git(w) => Some(Store::open(&w.path.join(".git").join("arcnave-checkpoints"), s)),
            Self::Folder(f) => f.store(s),
        }
    }
    /// The store a file tool reports writes to: only folder chats (git workspaces restore through git).
    pub fn tool_store(&self, s: &str) -> Option<Arc<Store>> {
        match self {
            Self::Git(_) => None,
            Self::Folder(f) => f.store(s),
        }
    }
    pub fn checkpoint(&self, s: &str) -> i64 {
        self.checkpoint_prompt(s, "")
    }
    /// Checkpoint before user message N (returned), remembering the message as typed.
    pub fn checkpoint_prompt(&self, s: &str, prompt: &str) -> i64 {
        match self {
            Self::Git(w) => {
                let n = w.checkpoint(s);
                if let Some(st) = self.store(s) {
                    st.mark_rewind(n);
                    st.begin_turn(prompt);
                }
                n
            }
            Self::Folder(f) => f.checkpoint(s, prompt),
        }
    }
    /// The turn ended (finished, failed or stopped): note what it changed (checkpointing.md:78).
    pub fn end_turn(&self, s: &str) {
        if let Some(st) = self.tool_store(s) {
            st.end_turn();
        }
    }
    pub fn rewind_files(&self, s: &str, t: i64) -> Value {
        match self {
            Self::Git(w) => w.rewind_files(s, t),
            Self::Folder(f) => f.rewind_files(s, t),
        }
    }
    pub fn mark_rewind(&self, s: &str, t: i64) {
        match self {
            Self::Git(w) => w.mark_rewind(s, t),
            Self::Folder(f) => f.mark_rewind(s, t),
        }
        if let (Self::Git(_), Some(st)) = (self, self.store(s)) {
            st.mark_rewind(t);
        }
    }
    /// The message as typed before user message `t`, when it was recorded.
    pub fn prompt_of(&self, s: &str, t: i64) -> Option<String> {
        self.store(s).and_then(|st| st.prompt_of(t)).filter(|p| !p.is_empty())
    }
    /// Whether restoring the code to checkpoint `t` would change a file (checkpointing.md:41).
    pub fn has_code_changes(&self, s: &str, t: i64) -> bool {
        match self {
            Self::Git(w) => w.changed_since(s, t),
            Self::Folder(f) => f.store(s).is_some_and(|st| !st.pending_changes(t).is_empty()),
        }
    }
    /// The rewind menu: one row per checkpoint, oldest first (checkpointing.md:32-41).
    pub fn checkpoints(&self, s: &str) -> Vec<Value> {
        match self {
            Self::Folder(f) => f.store(s).map(|st| st.list()).unwrap_or_default(),
            Self::Git(w) => {
                let rows = self.store(s).map(|st| st.list()).unwrap_or_default();
                let mut turns: Vec<i64> = w.turns(s);
                for r in &rows {
                    if let Some(t) = r["turn"].as_i64() {
                        if !turns.contains(&t) {
                            turns.push(t);
                        }
                    }
                }
                turns.sort();
                // checkpoints from before a conversation rewind, at or after the next message's number, are stale
                let next = w.next_turn(s);
                turns.into_iter().filter(|t| *t < next && w.checkpoint_ref(s, *t).is_some()).map(|t| {
                    let row = rows.iter().find(|r| r["turn"].as_i64() == Some(t));
                    json!({"turn": t, "prompt": row.map(|r| r["prompt"].clone()).unwrap_or(json!("")),
                           "created": row.map(|r| r["created"].clone()).unwrap_or(Value::Null),
                           "has_code_changes": w.changed_since(s, t)})
                }).collect()
            }
        }
    }
}

pub const FILES_NOTE_MAX: usize = 30;

/// Python's str() of a JSON value inside an f-string.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Number(n) if n.is_f64() => crate::llm::py_dumps(v),
        Value::Number(n) => n.to_string(),
        other => crate::llm::py_dumps(other),
    }
}

/// Path order as Python sorts Paths on this OS (Windows compares case-folded).
fn sorted_dir(d: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(d).into_iter().flatten().flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect();
    v.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()).then_with(|| a.0.cmp(&b.0)));
    v
}

/// Settings.workspace_files: the exact /work paths, sent with every user message so the model copies names instead
/// of retyping them. Hidden folders and page text are left out; "" when /work is empty. Fixes over Python: a
/// manifest.json that is not an object no longer breaks every following message (WS4), and hidden folders are not
/// walked at all (Python walked .git/objects and then dropped them).
pub fn files_note(workdir: &Path) -> String {
    files_note_excluding(workdir, None)
}

/// Same as `files_note`, while also skipping an internal runtime directory (e.g. `paths.data_dir`) if it sits inside
/// the workspace so trajectories, debug logs, and harness runtime files are never surfaced to the model.
pub fn files_note_excluding(workdir: &Path, exclude_dir: Option<&Path>) -> String {
    // Bug from benchmark logs (efficiency audit, 2026-12-04): the default layout puts every workspace UNDER the data
    // dir (<data_dir>/workspaces/<user>/<ws>), so every file started with the excluded path and the note was always
    // empty; the model then spent a glob turn to find files the user had named. Only a data dir that sits inside the
    // workspace is skipped.
    let wd = std::fs::canonicalize(workdir).unwrap_or_else(|_| workdir.to_path_buf());
    let excl = exclude_dir.and_then(|p| std::fs::canonicalize(p).ok().or_else(|| Some(p.to_path_buf())))
        .filter(|e| e.starts_with(&wd) && *e != wd);
    let mut docs = vec![];
    for (dname, d) in sorted_dir(&workdir.join("docs")) {
        let man = d.join("manifest.json");
        if !d.is_dir() || !man.is_file() {
            continue;
        }
        let m = std::fs::read_to_string(&man).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .filter(Value::is_object).unwrap_or_else(|| json!({}));
        let pages = m.get("pages").map(py_str).unwrap_or_else(|| "?".into());
        for (fname, f) in sorted_dir(&d) {
            if f.is_file() && fname != "manifest.json" && fname != "full.md" {
                docs.push(format!("- /work/docs/{dname}/{fname} ({pages} pages; page text: /work/docs/{dname}/pages/NNN.md)"));
            }
        }
    }
    let mut made: Vec<(std::time::SystemTime, String)> = vec![];
    fn walk(dir: &Path, excl: Option<&Path>, rel: &mut Vec<String>, out: &mut Vec<(std::time::SystemTime, String)>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "__pycache__" || (rel.is_empty() && name == "docs") {
                continue;
            }
            if let Some(ex) = excl {
                let p = std::fs::canonicalize(e.path()).unwrap_or_else(|_| e.path());
                if p == ex || p.starts_with(ex) {
                    continue;
                }
            }
            let Ok(ft) = e.file_type() else { continue };
            rel.push(name);
            if ft.is_dir() {
                if rel.len() < 3 {
                    walk(&e.path(), excl, rel, out);
                }
            } else if let Ok(md) = std::fs::metadata(e.path()) {
                if md.is_file() {
                    let kb = std::cmp::max(1, md.len() / 1024);
                    out.push((md.modified().unwrap_or(std::time::UNIX_EPOCH), format!("- /work/{} ({kb} KB)", rel.join("/"))));
                }
            }
            rel.pop();
        }
    }
    walk(workdir, excl.as_deref(), &mut vec![], &mut made);
    made.sort_by(|a, b| b.cmp(a));
    if docs.is_empty() && made.is_empty() {
        return String::new();
    }
    let mut out = vec!["[Workspace files: exact paths; copy them, do not retype names]".to_string()];
    if !docs.is_empty() {
        out.push("Documents:".into());
        out.extend(docs);
    }
    if !made.is_empty() {
        out.push("Files in /work, newest first:".into());
        let n = made.len();
        out.extend(made.into_iter().take(FILES_NOTE_MAX).map(|(_, l)| l));
        if n > FILES_NOTE_MAX {
            out.push(format!("- ... {} more (use glob)", n - FILES_NOTE_MAX));
        }
        out.push(crate::pytext::py("workspace.REUSE_RULE").to_string());
    }
    out.join("\n")
}

#[cfg(test)]
mod tests;
