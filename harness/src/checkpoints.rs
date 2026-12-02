//! File checkpoints for a chat (Claude Code "Checkpointing", docs fetched 2026-11-25, CC-20261125/checkpointing.md).
//!
//! Every user message that starts a turn makes a checkpoint: the state of the files before that message
//! (checkpointing.md:13, 19). Only files the file tools change are tracked: before the first `write` / `edit` /
//! `NotebookEdit` of a path in a turn, its original bytes (or "absent") are saved. From then on the path stays tracked,
//! and every later checkpoint snapshots it again, so changes bash made to it after an edit are rewound too
//! (checkpointing.md:74-78); a file only bash touched is never tracked (checkpointing.md:76). Restoring to turn N puts
//! every tracked path back as it was at checkpoint N and deletes files that did not exist then; symlinks and
//! hard-linked files are skipped with a warning (checkpointing.md:97-99). The 100 most recent checkpoints are kept;
//! discarding one deletes snapshots no remaining checkpoint references, except each file's first snapshot
//! (checkpointing.md:20). A session's snapshots are swept about 30 days after it last saved one (checkpointing.md:22).
//!
//! On disk: `<data>/checkpoints/<session>/index.json` (the checkpoints, with the conversation's session, so a resumed
//! session can still rewind: checkpointing.md:21) and `blobs/<sha1>` (file contents, stored once per content).
//! Written from the docs; no code was copied.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Source: checkpointing.md:20 - "keeps file snapshots for the 100 most recent checkpoints in a session"
pub const MAX_CHECKPOINTS: usize = 100;
// Source: checkpointing.md:22 - "by default about 30 days after the session last saved one" (cleanupPeriodDays)
pub const RETENTION_DAYS: u64 = 30;

/// One checkpoint: the files as they were before user message `turn`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Checkpoint {
    pub turn: i64,
    /// the user's message as typed (the UI refills its input with it: checkpointing.md:43)
    pub prompt: String,
    pub created: f64,
    /// tracked path -> sha1 of its bytes at this checkpoint, or None when the file did not exist
    pub files: BTreeMap<String, Option<String>>,
    /// tracked paths whose bytes differed at the end of this turn (checkpointing.md:78: counted whatever changed them)
    #[serde(default)]
    pub changed: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    next_turn: i64,
    checkpoints: Vec<Checkpoint>,
    /// each path's first snapshot, kept when old checkpoints are discarded (checkpointing.md:20)
    firsts: BTreeMap<String, Option<String>>,
}

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    idx: Mutex<Index>,
}

fn now_s() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn sha1_hex(b: &[u8]) -> String {
    sha1_smol::Sha1::from(b).digest().to_string()
}

/// Per-file size cap for checkpoint snapshots (32 MiB) to prevent OOM on large binaries.
pub const MAX_SNAPSHOT_BYTES: u64 = 32 * 1024 * 1024;

/// Bytes of a regular file (never following symlinks, bounded by MAX_SNAPSHOT_BYTES), None otherwise.
fn read_file(p: &Path) -> Option<Vec<u8>> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if !m.file_type().is_symlink() && m.is_file() && m.len() <= MAX_SNAPSHOT_BYTES => std::fs::read(p).ok(),
        _ => None,
    }
}

/// Why a restore must leave this path alone (checkpointing.md:97-99: symlinked and hard-linked paths are skipped).
fn link_reason(p: &Path) -> Option<&'static str> {
    let m = std::fs::symlink_metadata(p).ok()?;
    if m.file_type().is_symlink() {
        return Some("symlink");
    }
    (m.is_file() && link_count(p) > 1).then_some("hard link")
}

#[cfg(unix)]
fn link_count(p: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).map(|m| m.nlink()).unwrap_or(1)
}

/// Windows: GetFileInformationByHandle's nNumberOfLinks (Microsoft Learn, BY_HANDLE_FILE_INFORMATION). Declared here
/// because the windows-sys features the harness builds with do not include Win32_Storage_FileSystem (no Cargo change).
#[cfg(windows)]
fn link_count(p: &Path) -> u64 {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ByHandleFileInformation {
        dwFileAttributes: u32,
        ftCreationTime: [u32; 2],
        ftLastAccessTime: [u32; 2],
        ftLastWriteTime: [u32; 2],
        dwVolumeSerialNumber: u32,
        nFileSizeHigh: u32,
        nFileSizeLow: u32,
        nNumberOfLinks: u32,
        nFileIndexHigh: u32,
        nFileIndexLow: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(h: *mut core::ffi::c_void, info: *mut ByHandleFileInformation) -> i32;
    }
    let Ok(f) = std::fs::File::open(p) else { return 1 };
    let mut info = std::mem::MaybeUninit::<ByHandleFileInformation>::zeroed();
    // SAFETY: the handle is open for the call; the struct is the documented layout and is only read on success
    let ok = unsafe { GetFileInformationByHandle(f.as_raw_handle() as *mut _, info.as_mut_ptr()) };
    if ok == 0 {
        return 1;
    }
    unsafe { info.assume_init() }.nNumberOfLinks as u64
}

#[cfg(not(any(unix, windows)))]
fn link_count(_p: &Path) -> u64 {
    1
}

/// One Store per session folder in this process, so the tools and the API share it.
fn registry() -> &'static Mutex<HashMap<PathBuf, Arc<Store>>> {
    static R: OnceLock<Mutex<HashMap<PathBuf, Arc<Store>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Evict any cached Store for `session` from the process-wide registry (CK-02).
pub fn evict_session(session: &str) {
    let safe = crate::workspace::safe_name(session);
    let mut r = registry().lock().unwrap_or_else(|e| e.into_inner());
    r.retain(|dir, _| dir.file_name().and_then(|n| n.to_str()) != Some(safe.as_str()));
}

/// Source: checkpointing.md:22 - sessions whose snapshots were last saved more than `days` ago are deleted.
pub fn sweep(base: &Path, days: u64, keep: Option<&Path>) -> usize {
    let cut = SystemTime::now().checked_sub(Duration::from_secs(days * 86_400)).unwrap_or(UNIX_EPOCH);
    let mut n = 0;
    for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let d = e.path();
        if Some(d.as_path()) == keep || !d.is_dir() {
            continue;
        }
        let stamp = std::fs::metadata(d.join("index.json")).or_else(|_| std::fs::metadata(&d)).and_then(|m| m.modified());
        if stamp.is_ok_and(|t| t < cut) && std::fs::remove_dir_all(&d).is_ok() {
            n += 1;
            registry().lock().unwrap_or_else(|e| e.into_inner()).remove(&d);
        }
    }
    n
}

impl Store {
    /// The store of `session` under `<base>` (normally `<data>/checkpoints`). The first open of a base in this process
    /// sweeps sessions older than the retention period.
    pub fn open(base: &Path, session: &str) -> Arc<Store> {
        let dir = base.join(crate::workspace::safe_name(session));
        static SWEPT: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
        if SWEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).insert(base.to_path_buf()) {
            sweep(base, RETENTION_DAYS, Some(&dir));
        }
        let mut r = registry().lock().unwrap_or_else(|e| e.into_inner());
        r.entry(dir.clone()).or_insert_with(|| {
            let idx = std::fs::read_to_string(dir.join("index.json")).ok()
                .and_then(|t| serde_json::from_str::<Index>(&t).ok()).unwrap_or_default();
            Arc::new(Store { dir, idx: Mutex::new(idx) })
        }).clone()
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Index> {
        self.idx.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, idx: &Index) {
        let _ = std::fs::create_dir_all(&self.dir);
        let tmp = self.dir.join("index.json.tmp");
        if let Ok(t) = serde_json::to_string(idx) {
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, self.dir.join("index.json"));
            }
        }
    }

    /// Save the path's current bytes as a blob; its sha1, or None when the file does not exist.
    fn snapshot(&self, p: &Path) -> Option<String> {
        let b = read_file(p)?;
        let h = sha1_hex(&b);
        let f = self.dir.join("blobs").join(&h);
        if !f.is_file() {
            let _ = std::fs::create_dir_all(self.dir.join("blobs"));
            let tmp = self.dir.join("blobs").join(format!("{h}.tmp"));
            if std::fs::write(&tmp, &b).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
        }
        Some(h)
    }

    fn tracked(idx: &Index) -> BTreeSet<String> {
        idx.firsts.keys().cloned().chain(idx.checkpoints.iter().flat_map(|c| c.files.keys().cloned())).collect()
    }

    /// Delete blobs no checkpoint and no first snapshot references (checkpointing.md:20).
    fn gc(&self, idx: &Index) {
        let keep: HashSet<&String> = idx.firsts.values().flatten()
            .chain(idx.checkpoints.iter().flat_map(|c| c.files.values().flatten())).collect();
        for e in std::fs::read_dir(self.dir.join("blobs")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !keep.contains(&name) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    /// The number the next user message gets (1-based; a rewind of the conversation sets it back).
    pub fn next_turn(&self) -> i64 {
        self.lock().next_turn.max(1)
    }

    /// A user message starts turn N: checkpoint N holds every path tracked so far, as it is now. Checkpoints of turns
    /// at or after N (left from before a conversation rewind) are replaced. Returns N.
    pub fn begin_turn(&self, prompt: &str) -> i64 {
        let tracked = {
            let idx = self.lock();
            Self::tracked(&idx)
        };
        // CK-01: perform file I/O outside self.idx.lock()
        let files: BTreeMap<String, Option<String>> = tracked
            .into_iter()
            .map(|p| {
                let h = self.snapshot(Path::new(&p));
                (p, h)
            })
            .collect();
        let mut idx = self.lock();
        let n = idx.next_turn.max(1);
        idx.checkpoints.retain(|c| c.turn < n);
        // Source: checkpointing.md:74-76 - a path the file tools changed stays tracked; whatever changed it since
        // (bash included) is in this snapshot
        idx.checkpoints.push(Checkpoint { turn: n, prompt: prompt.to_string(), created: now_s(), files, changed: vec![] });
        // Source: checkpointing.md:20 - only the 100 most recent checkpoints keep their snapshots
        while idx.checkpoints.len() > MAX_CHECKPOINTS {
            idx.checkpoints.remove(0);
        }
        idx.next_turn = n + 1;
        self.gc(&idx);
        self.save(&idx);
        n
    }

    /// Before a file tool changes `p` in the current turn: the first time in this turn, save what it is now.
    /// Source: checkpointing.md:17 - "tracks all changes made by its file editing tools"
    pub fn track(&self, p: &Path) {
        let key = p.display().to_string();
        {
            let idx = self.lock();
            let Some(cur) = idx.checkpoints.last() else { return };
            if cur.files.contains_key(&key) {
                return;
            }
        }
        // CK-01: read/hash outside mutex
        let h = self.snapshot(p);
        let mut idx = self.lock();
        let Some(cur) = idx.checkpoints.last() else { return };
        if cur.files.contains_key(&key) {
            return;
        }
        idx.checkpoints.last_mut().unwrap().files.insert(key.clone(), h.clone());
        idx.firsts.entry(key).or_insert(h);
        self.save(&idx);
    }

    /// The turn ended: note which tracked paths now differ from the turn's checkpoint (checkpointing.md:78).
    pub fn end_turn(&self) {
        let files = {
            let idx = self.lock();
            let Some(cur) = idx.checkpoints.last() else { return };
            cur.files.clone()
        };
        let changed: Vec<String> = files
            .iter()
            .filter(|(p, h)| read_file(Path::new(p)).map(|b| sha1_hex(&b)) != **h)
            .map(|(p, _)| p.clone())
            .collect();
        let mut idx = self.lock();
        if let Some(cur) = idx.checkpoints.last_mut() {
            cur.changed = changed;
            self.save(&idx);
        }
    }

    /// A conversation rewind: the next user message is number `turn` again.
    pub fn mark_rewind(&self, turn: i64) {
        let mut idx = self.lock();
        idx.next_turn = turn.max(1);
        self.save(&idx);
    }

    /// What every tracked path was at checkpoint `turn`: its own snapshot, else (a path first tracked later) its
    /// first snapshot. None when that checkpoint is gone.
    fn target(idx: &Index, turn: i64) -> Option<BTreeMap<String, Option<String>>> {
        let c = idx.checkpoints.iter().find(|c| c.turn == turn)?;
        let mut out = c.files.clone();
        // Source: checkpointing.md:20 - each file's first snapshot is kept for this
        for (p, h) in &idx.firsts {
            out.entry(p.clone()).or_insert_with(|| h.clone());
        }
        Some(out)
    }

    /// Paths that a restore to `turn` would change (the disk differs from the checkpoint).
    pub fn pending_changes(&self, turn: i64) -> Vec<String> {
        let t = {
            let idx = self.lock();
            Self::target(&idx, turn)
        };
        let Some(t) = t else { return vec![] };
        t.into_iter().filter(|(p, h)| read_file(Path::new(p)).map(|b| sha1_hex(&b)) != *h).map(|(p, _)| p).collect()
    }

    /// The checkpoints for the rewind menu, oldest first. `has_code_changes`: restoring the code to it would change a
    /// file (checkpointing.md:41: the code restore options appear only then).
    pub fn list(&self) -> Vec<Value> {
        let turns: Vec<(i64, String, f64, usize)> = self.lock().checkpoints.iter()
            .map(|c| (c.turn, c.prompt.clone(), c.created, c.changed.len())).collect();
        turns.into_iter().map(|(turn, prompt, created, n)| {
            let pending = self.pending_changes(turn);
            json!({"turn": turn, "prompt": prompt, "created": created, "files_changed": n,
                   "has_code_changes": !pending.is_empty(), "pending_files": pending})
        }).collect()
    }

    pub fn prompt_of(&self, turn: i64) -> Option<String> {
        self.lock().checkpoints.iter().find(|c| c.turn == turn).map(|c| c.prompt.clone())
    }

    /// Put every tracked path back as it was at checkpoint `turn`. Paths outside `root` are refused, symlinks and
    /// hard links skipped (checkpointing.md:97-99), a missing snapshot reported (checkpointing.md:22).
    pub fn restore(&self, turn: i64, root: &Path) -> Value {
        let idx = self.lock();
        let Some(target) = Self::target(&idx, turn) else {
            return json!({"ok": false, "error": format!("no checkpoint before user message {turn}")});
        };
        drop(idx);
        let root = crate::sandbox::resolve(root);
        let (mut restored, mut deleted, mut skipped, mut missing) = (vec![], vec![], vec![], vec![]);
        // W003-17: writes go first; files to delete wait until every write has worked
        let (mut to_delete, mut write_failed, mut pending) = (vec![], false, 0usize);
        for (p, h) in target {
            let path = PathBuf::from(&p);
            if !crate::sandbox::is_within(&crate::sandbox::resolve(&path), &root) {
                skipped.push(json!({"path": p, "reason": "outside the chat's folder"}));
                continue;
            }
            if let Some(why) = link_reason(&path) {
                skipped.push(json!({"path": p, "reason": why}));
                continue;
            }
            let now = read_file(&path).map(|b| sha1_hex(&b));
            if now == h {
                continue;
            }
            pending += 1;
            match &h {
                None => to_delete.push((p, path)),
                Some(hash) => match std::fs::read(self.dir.join("blobs").join(hash)) {
                    Err(_) => missing.push(p),
                    Ok(b) => {
                        let r = path.parent().map(std::fs::create_dir_all).unwrap_or(Ok(())).and_then(|_| std::fs::write(&path, b));
                        match r {
                            Ok(()) => restored.push(p),
                            Err(e) => {
                                write_failed = true;
                                skipped.push(json!({"path": p, "reason": e.to_string()}));
                            }
                        }
                    }
                },
            }
        }
        // W003-17: after a failed write or a missing snapshot no file is deleted
        let hold = write_failed || !missing.is_empty();
        for (p, path) in to_delete {
            if hold {
                skipped.push(json!({"path": p, "reason": "not deleted: another file of this checkpoint could not be restored"}));
                continue;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => deleted.push(p),
                Err(e) => skipped.push(json!({"path": p, "reason": e.to_string()})),
            }
        }
        // W016-35: a restore that had files to put back and put back none failed
        let none_done = pending > 0 && restored.is_empty() && deleted.is_empty();
        let mut out = json!({"ok": !none_done, "restored": restored, "deleted": deleted, "skipped": skipped});
        if none_done && missing.is_empty() {
            out["error"] = json!("No files were restored");
        }
        if !skipped.is_empty() {
            // Source: checkpointing.md:99 - "Restored the code, but skipped N files"
            out["warning"] = json!(format!("Restored the code, but skipped {} files", skipped.len()));
        }
        if !missing.is_empty() {
            // Source: checkpointing.md:22 - snapshots swept: "No files were restored"
            out["missing"] = json!(missing);
            if restored.is_empty() && deleted.is_empty() {
                out["error"] = json!("No files were restored: the snapshots of this checkpoint are gone");
            }
        }
        out
    }

    #[cfg(test)]
    pub fn checkpoints(&self) -> Vec<Checkpoint> {
        self.lock().checkpoints.clone()
    }
}

#[cfg(test)]
mod tests;
