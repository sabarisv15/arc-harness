//! Port of harness/memory.py: per-user Markdown memory.
//!   memory/<user>/MEMORY.md       durable facts (<= 2000 chars injected per session)
//!   memory/<user>/sessions/*.md   one short note per session
//!   consolidate()                 merges session notes into MEMORY.md (model call, thinking off)
//! User claims carry "(user claim)" and are never promoted to facts automatically.

use crate::config::Settings;
use crate::gates::{clean_untrusted, scan_pii};
use crate::llm::{LlmClient, RequestOpts};
use crate::pystr::{repr, splitlines, strip};
use crate::pytext::py;
use crate::workspace::safe_name;
use serde_json::json;
use std::path::{Path, PathBuf};

pub const MAX_INJECT: usize = 2000;
/// the user's Settings instructions (INSTRUCTIONS.md), whole up to this size
pub const MAX_INSTRUCTIONS: usize = 2000;
pub const CONSOLIDATE_NOTES: usize = 40;
pub const CONSOLIDATE_CHARS: usize = 30000;

pub struct Memory {
    pub user: String,
    pub root: PathBuf,
    pub file: PathBuf,
    pii: bool,
    scan: bool,
}

fn read(p: &Path) -> String {
    // Python read_text: universal newlines
    std::fs::read_to_string(p).unwrap_or_default().replace("\r\n", "\n").replace('\r', "\n")
}

fn clen(s: &str) -> usize {
    s.chars().count()
}

impl Memory {
    /// Fix (M1): the folder name comes from workspace::safe_name, so different user names never share MEMORY.md
    /// (Python mapped every non-ASCII character to "_": "தமிழ்" and "அம்மா" were both "_____").
    pub fn new(settings: &Settings, user: &str) -> Result<Self, String> {
        let base = PathBuf::from(&settings.paths.memory_dir);
        let root = base.join(safe_name(user));
        std::fs::create_dir_all(root.join("sessions")).map_err(|e| e.to_string())?;
        let (rb, rr) = (base.canonicalize().map_err(|e| e.to_string())?, root.canonicalize().map_err(|e| e.to_string())?);
        if rr == rb || !rr.starts_with(&rb) {
            return Err(format!("memory folder of user {} is outside the memory folder", repr(user)));
        }
        let file = root.join("MEMORY.md");
        if !file.exists() {
            std::fs::write(&file, "# Memory\n").map_err(|e| e.to_string())?;
        }
        Ok(Self { user: user.into(), root, file, pii: settings.gates.pii_enabled,
                  scan: settings.gates.injection_scan_enabled })
    }

    pub fn inject_text(&self) -> String {
        let t = newest_within(&read(&self.file), MAX_INJECT);
        // MEMORY.md reloads at every session start, so a planted line would too: scan it like other untrusted text
        clean_untrusted(&t, "MEMORY.md", self.scan)
    }

    /// 2026-11-15: the user's own standing instructions, written from the app's Settings into INSTRUCTIONS.md. Kept
    /// apart from MEMORY.md: the memory switch and consolidation never touch it.
    pub fn instructions_text(&self) -> String {
        let f = self.root.join("INSTRUCTIONS.md");
        let Ok(b) = std::fs::read(&f) else { return String::new() };
        let t = String::from_utf8_lossy(&b).replace("\r\n", "\n").replace('\r', "\n");
        let t: String = strip(&t).chars().take(MAX_INSTRUCTIONS).collect();
        if t.is_empty() { t } else { clean_untrusted(&t, "INSTRUCTIONS.md", self.scan) }
    }

    /// Temp file, then rename: a crash in the middle never leaves a half-written MEMORY.md.
    fn write(&self, text: &str) {
        let tmp = self.file.with_file_name("MEMORY.md.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &self.file);
        }
    }

    pub fn note_session(&self, session_id: &str, task: &str, fin: &str) {
        let now = crate::trajectory::now_s() as i64;
        let p = self.root.join("sessions").join(format!("{now}_{session_id}.md"));
        let task: String = task.chars().take(400).collect();
        let fin: String = fin.chars().take(600).collect();
        let text = format!("# session {session_id}\ntask: {task}\nresult: {fin}\n");
        let _ = std::fs::write(p, scan_pii(&text, self.pii).redacted); // notes feed MEMORY.md: no IDs, phones or keys
    }

    /// One "- fact" line. Fixes (M3): every line break becomes a space (Python replaced only "\n", and read_text then
    /// split a "\r" into a second line without the "(user claim)" tag), and an empty fact adds nothing (Python
    /// appended "- "). Returns whether a line was added.
    pub fn remember(&self, fact: &str, user_claim: bool) -> bool {
        let one: String = splitlines(strip(fact)).join(" ").chars().take(300).collect();
        if strip(&one).is_empty() {
            return false;
        }
        let line = format!("- {one}{}\n", if user_claim { " (user claim)" } else { "" });
        use std::io::Write;
        std::fs::OpenOptions::new().create(true).append(true).open(&self.file)
            .and_then(|mut f| f.write_all(line.as_bytes())).is_ok()
    }

    /// Remove the lines that mention `needle`. Fix (M2): the heading stays, and a needle shorter than 12 characters
    /// removes only a line that is exactly that fact, the rule merge_changes already uses ("the word "pdf" must not
    /// remove every line that mentions a PDF"); Python's forget(" ") emptied the whole file.
    pub fn forget(&self, needle: &str) -> usize {
        let text = read(&self.file);
        let lines = splitlines(&text);
        let f = strip(needle).to_lowercase();
        if f.is_empty() {
            return 0;
        }
        let hit = |l: &str| !l.starts_with('#') && (fact(l) == fact(&f) || (clen(&f) >= 12 && l.to_lowercase().contains(&f)));
        let keep: Vec<&str> = lines.iter().copied().filter(|l| !hit(l)).collect();
        let removed = lines.len() - keep.len();
        if removed > 0 {
            self.write(&(keep.join("\n") + "\n"));
        }
        removed
    }

    pub async fn consolidate(&self, llm: &LlmClient) -> String {
        let dir = self.root.join("sessions");
        let mut notes: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "md")).collect();
        notes.sort();
        if notes.is_empty() {
            return read(&self.file);
        }
        // the newest notes that fit, whole; only these are archived afterwards, the others wait for the next run
        let (mut used, mut parts, mut size) = (vec![], vec![], 0usize);
        let start = notes.len().saturating_sub(CONSOLIDATE_NOTES);
        for n in notes[start..].iter().rev() {
            let t = read(n);
            if !used.is_empty() && size + clen(&t) + 2 > CONSOLIDATE_CHARS {
                break;
            }
            size += clen(&t) + 2;
            used.push(n.clone());
            parts.push(t);
        }
        parts.reverse();
        let text: String = parts.join("\n\n").chars().take(CONSOLIDATE_CHARS).collect();
        let cur = read(&self.file);
        let msgs = vec![json!({"role": "system", "content": py("memory.CONSOLIDATE_SYSTEM")}),
                        json!({"role": "user", "content": format!("EXISTING MEMORY.md:\n{cur}\n\nNEW SESSION NOTES:\n{text}")})];
        let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(1200), ..Default::default() };
        let Ok(r) = llm.chat(&msgs, &o).await else { return read(&self.file) };
        let new = strip(&r.content).to_string();
        if !new.is_empty() && clen(&new) < 4000 {
            // the model call took a while: a fact remembered or forgotten meanwhile is in the file now, not in `cur`
            self.write(&merge_changes(&cur, &read(&self.file), &new));
            let archive = dir.join("archive");
            let _ = std::fs::create_dir_all(&archive);
            for n in used {
                if let Some(name) = n.file_name() {
                    let _ = std::fs::rename(&n, archive.join(name));
                }
            }
        }
        read(&self.file)
    }
}

/// The memory text for a session, at most `limit` characters: a longer file keeps its heading and its newest lines,
/// with one line saying older lines were left out.
pub fn newest_within(text: &str, limit: usize) -> String {
    if clen(text) <= limit {
        return text.to_string();
    }
    let lines = splitlines(text);
    let nh = usize::from(lines.first().is_some_and(|l| l.starts_with('#')));
    let (head, body) = lines.split_at(nh);
    let note = format!("[older lines of this memory file are not shown: the file is longer than {limit} characters]");
    let mut room = limit as i64 - head.iter().map(|l| clen(l) as i64 + 1).sum::<i64>() - clen(&note) as i64 - 1;
    let mut keep: Vec<String> = vec![];
    for l in body.iter().rev() {
        if clen(l) as i64 + 1 > room {
            break;
        }
        keep.push(l.to_string());
        room -= clen(l) as i64 + 1;
    }
    if keep.is_empty() && !body.is_empty() && room > 1 {
        let last: Vec<char> = body[body.len() - 1].chars().collect();
        let n = (room - 1) as usize;
        keep = vec![last[last.len().saturating_sub(n)..].iter().collect()]; // one line longer than the limit: its end
    }
    keep.reverse();
    let mut out: Vec<String> = head.iter().map(|s| s.to_string()).collect();
    out.push(note);
    out.extend(keep);
    out.join("\n") + "\n"
}

fn fact(line: &str) -> String {
    let s = strip(line).trim_start_matches('-');
    let s = strip(s);
    let s = s.strip_suffix("(user claim)").unwrap_or(s);
    strip(s).to_lowercase()
}

/// `new` was written from `before`; `now` is the file as it is. Lines added since `before` are appended to `new`, and
/// lines removed since `before` (forget) are taken out of `new`, also when the rewrite only contains the fact.
pub fn merge_changes(before: &str, now: &str, new: &str) -> String {
    let b: Vec<&str> = splitlines(before).into_iter().filter(|l| !strip(l).is_empty()).collect();
    let n: Vec<&str> = splitlines(now).into_iter().filter(|l| !strip(l).is_empty()).collect();
    let added: Vec<&str> = n.iter().copied().filter(|l| !b.contains(l)).collect();
    let gone: Vec<String> = b.iter().filter(|l| !n.contains(l)).map(|l| fact(l)).filter(|f| !f.is_empty()).collect();
    let mut out: Vec<&str> = splitlines(new).into_iter()
        .filter(|l| !gone.iter().any(|f| fact(l) == *f || (clen(f) >= 12 && l.to_lowercase().contains(f.as_str()))))
        .collect();
    for l in added {
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out.join("\n").trim_end_matches('\n').to_string() + "\n"
}
