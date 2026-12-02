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
/// fixes.memory_tool. Source: Claude Code auto memory (docs/reference/anthropic-raw/inv/raw/CC-20261125/memory.md:550):
/// "the first 200 lines or 25KB of MEMORY.md, whichever comes first, load at session start".
pub const INDEX_LINES: usize = 200;
pub const INDEX_BYTES: usize = 25_000;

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

    /// R10: a project's own memory folder, apart from the account memory (Claude projects: "Each project has its own
    /// memory", ha-9519177.txt:54; ha-14116274.txt:25). It lives beside the account memory folder, in
    /// `<memory_dir>_projects/<user>/<project id>`, so the account's memory tool (/memories) never reaches it.
    pub fn for_project(settings: &Settings, user: &str, project: &str) -> Result<Self, String> {
        if !project_id_ok(project) {
            return Err(format!("not a project id: {}", repr(project)));
        }
        let base = PathBuf::from(format!("{}_projects", settings.paths.memory_dir.trim_end_matches(['/', '\\'])));
        let root = base.join(safe_name(user)).join(project);
        std::fs::create_dir_all(root.join("sessions")).map_err(|e| e.to_string())?;
        let (rb, rr) = (base.canonicalize().map_err(|e| e.to_string())?, root.canonicalize().map_err(|e| e.to_string())?);
        if rr == rb || !rr.starts_with(&rb) {
            return Err(format!("project memory of user {} is outside the memory folder", repr(user)));
        }
        let file = root.join("MEMORY.md");
        if !file.exists() {
            std::fs::write(&file, "# Memory\n").map_err(|e| e.to_string())?;
        }
        Ok(Self { user: user.into(), root, file, pii: settings.gates.pii_enabled, scan: settings.gates.injection_scan_enabled })
    }

    /// R10 "Reset memory" (ha-11817273.txt:43: permanently deletes the memories): every memory file of this folder is
    /// removed and an empty index is written. The user's Settings instructions (INSTRUCTIONS.md) are not memory and
    /// stay. Returns how many files were removed.
    pub fn reset(&self) -> Result<usize, String> {
        let mut n = 0;
        for e in std::fs::read_dir(&self.root).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if name == "INSTRUCTIONS.md" {
                continue;
            }
            let ft = e.file_type().map_err(|e| e.to_string())?;
            if ft.is_dir() && !ft.is_symlink() {
                n += walk_count(&p);
                std::fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
            } else {
                std::fs::remove_file(&p).map_err(|e| e.to_string())?;
                n += 1;
            }
        }
        std::fs::create_dir_all(self.root.join("sessions")).map_err(|e| e.to_string())?;
        std::fs::write(&self.file, "# Memory\n").map_err(|e| e.to_string())?;
        Ok(n)
    }

    /// R10: one topic file of this memory folder in full (Claude: "Select any topic to read it", ha-11817273.txt:94).
    /// Only a plain .md file directly in the folder or one level below; no path outside it.
    pub fn topic(&self, file: &str) -> Result<String, String> {
        let f = file.trim().trim_start_matches("/memories/").trim_start_matches('/');
        let parts: Vec<&str> = f.split(['/', '\\']).collect();
        if f.is_empty() || parts.len() > 2 || parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains(':'))
            || !f.to_lowercase().ends_with(".md") {
            return Err(format!("not a memory topic file: {}", repr(file)));
        }
        let p = self.root.join(parts.join(std::path::MAIN_SEPARATOR_STR));
        let meta = std::fs::symlink_metadata(&p).map_err(|_| format!("no such memory topic: {f}"))?;
        if !meta.is_file() {
            return Err(format!("not a memory topic file: {}", repr(file)));
        }
        let (rr, pp) = (self.root.canonicalize().map_err(|e| e.to_string())?, p.canonicalize().map_err(|e| e.to_string())?);
        if !pp.starts_with(&rr) {
            return Err(format!("not a memory topic file: {}", repr(file)));
        }
        Ok(read(&p))
    }

    pub fn inject_text(&self) -> String {
        let t = newest_within(&read(&self.file), MAX_INJECT);
        // MEMORY.md reloads at every session start, so a planted line would too: scan it like other untrusted text
        clean_untrusted(&t, "MEMORY.md", self.scan)
    }

    /// fixes.memory_tool: the index the chat starts with (see index_from).
    pub fn index_text(&self) -> String {
        index_from(&self.root, self.scan)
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
    /// RDT-23: unique temp filename per write prevents concurrent writers clobbering each other's temp file.
    fn write(&self, text: &str) {
        let tmp = self.file.with_file_name(format!("MEMORY.md.{}.tmp", uuid::Uuid::new_v4().simple()));
        if std::fs::write(&tmp, text).is_ok()
            && std::fs::rename(&tmp, &self.file).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
    }

    pub fn note_session(&self, session_id: &str, task: &str, fin: &str) {
        let now = crate::trajectory::now_s() as i64;
        // RDT-07: sanitize session_id so path traversal cannot write outside sessions/
        let sid = crate::workspace::safe_name(session_id);
        let p = self.root.join("sessions").join(format!("{now}_{sid}.md"));
        let task: String = task.chars().take(400).collect();
        let fin: String = fin.chars().take(600).collect();
        let text = format!("# session {sid}\ntask: {task}\nresult: {fin}\n");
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
        // RDT-07: redact PII and neutralize untrusted markup before persisting to MEMORY.md
        let redacted = scan_pii(&one, self.pii).redacted;
        let cleaned = clean_untrusted(&redacted, "MEMORY.md", self.scan);
        let one: String = splitlines(strip(&cleaned)).join(" ").chars().take(300).collect();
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
        // RDT-17: bound existing memory sent to LLM so consolidation output stays within the 4,000-char ceiling
        let cur_prompt = newest_within(&cur, 3500);
        let msgs = vec![json!({"role": "system", "content": py("memory.CONSOLIDATE_SYSTEM")}),
                        json!({"role": "user", "content": format!("EXISTING MEMORY.md:\n{cur_prompt}\n\nNEW SESSION NOTES:\n{text}")})];
        let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(1200), ..Default::default() };
        let Ok(r) = llm.chat(&msgs, &o).await else { return read(&self.file) };
        let raw_new = strip(&r.content).to_string();
        if !raw_new.is_empty() {
            // RDT-17: truncate oversized output cleanly instead of discarding and re-processing `used` forever
            let bounded = if clen(&raw_new) >= 4000 { newest_within(&raw_new, 3900) } else { raw_new };
            // RDT-07: scrub PII and untrusted markup from consolidated memory before writing
            let scrubbed = scan_pii(&bounded, self.pii).redacted;
            let new = clean_untrusted(&scrubbed, "MEMORY.md", self.scan);
            let archive = dir.join("archive");
            let _ = std::fs::create_dir_all(&archive);
            // MA-11-03, MA-11-17, GH2-08-29: the memory before this consolidation is kept, so a bad merge can be undone
            if self.file.exists() {
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let _ = std::fs::copy(&self.file, archive.join(format!("MEMORY-{stamp}.md")));
            }
            // the model call took a while: a fact remembered or forgotten meanwhile is in the file now, not in `cur`
            self.write(&merge_changes(&cur, &read(&self.file), &new));
            for n in used {
                if let Some(name) = n.file_name() {
                    let _ = std::fs::rename(&n, archive.join(name));
                }
            }
        }
        read(&self.file)
    }
}

/// (lines, bytes) of an index text, the two figures its read limit is measured in.
/// R10: a project id from body memory_scope "project:<id>": [A-Za-z0-9_-]{1,40}.
pub fn project_id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn walk_count(p: &Path) -> usize {
    std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| {
        let ft = e.file_type().ok();
        if ft.is_some_and(|f| f.is_dir() && !f.is_symlink()) { walk_count(&e.path()) } else { 1 }
    }).sum()
}

pub fn index_limits(text: &str) -> (usize, usize) {
    (text.lines().count(), text.len())
}

/// The part of MEMORY.md a chat loads: its first INDEX_LINES lines or INDEX_BYTES bytes, whichever comes first
/// (memory.md:550; what lies past the limit is dropped, memory.md:552), with one line saying so when it was cut.
pub fn index_within(text: &str) -> String {
    let (mut out, mut cut) = (String::new(), false);
    for (i, line) in text.lines().enumerate() {
        if i >= INDEX_LINES || out.len() + line.len() + 1 > INDEX_BYTES {
            cut = true;
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    if cut {
        let (l, b) = index_limits(text);
        out.push_str(&format!("[the rest of this index is not shown: it has {l} lines and {b} bytes, over the limit of {INDEX_LINES} lines \
                               or 25 KB. Rewrite /memories/MEMORY.md shorter: one line per memory, detail in the topic files.]\n"));
    }
    out
}

/// The index of the memory folder `root` as a chat loads it, read from disk now (again after a compaction: Claude
/// Code's context-window.md:65 "Auto memory: re-injected from disk"). Cleaned like other untrusted text: forged
/// harness markup and invisible characters are neutralised before the text reaches the model (Claude Code 2.1.284).
pub fn index_from(root: &Path, scan: bool) -> String {
    let t = index_within(&read(&root.join("MEMORY.md")));
    clean_untrusted(&t, "MEMORY.md", scan)
}

/// Seconds since 1970 as an ISO 8601 UTC time, "2026-11-28T09:30:00Z" (Howard Hinnant's civil_from_days).
pub fn iso_utc(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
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

#[cfg(test)]
mod index_tests {
    use super::*;

    #[test]
    fn index_loads_the_first_200_lines_or_25_kb_and_says_when_it_was_cut() {
        assert_eq!(index_within("# Memory\n- a\n"), "# Memory\n- a\n");
        let long: String = (0..250).map(|i| format!("- line {i}\n")).collect();
        let got = index_within(&long);
        assert!(got.contains("- line 199\n") && !got.contains("- line 200\n"), "{}", &got[got.len() - 300..]);
        assert!(got.contains("it has 250 lines"));
        let wide: String = (0..30).map(|i| format!("- {i} {}\n", "x".repeat(1000))).collect();
        let got = index_within(&wide);
        assert!(got.len() < INDEX_BYTES + 300 && got.contains("- 23 ") && !got.contains("- 25 "), "{}", got.len());
    }

    #[test]
    fn iso_times() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(1_795_858_200), "2026-11-28T09:30:00Z");
        assert_eq!(iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn rdt_07_note_session_sanitizes_session_id() {
        let d = std::env::temp_dir().join(format!("arc-mem-test-{}", uuid::Uuid::new_v4().simple()));
        let mut s = Settings::default();
        s.paths.memory_dir = d.display().to_string();
        let mem = Memory::new(&s, "tester").unwrap();
        mem.note_session("../../escape", "task", "done");
        assert!(!mem.root.join("escape.md").exists());
        let entries: Vec<_> = std::fs::read_dir(mem.root.join("sessions")).unwrap().flatten().collect();
        assert_eq!(entries.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
