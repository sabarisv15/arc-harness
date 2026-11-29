//! The harness's own debug log (audit H1, 2026-11-29): one plain-text file of timestamped lines under the data folder,
//! `<data_dir>/debug/harness.log`, as Claude Code keeps a plain-text debug log per session
//! (`~/.claude/debug/<session-id>.txt`: Claude Code docs checkpointing.md:101, hooks-guide.md:1069, commands.md:78 in
//! docs/reference/anthropic-raw/inv/raw/CC-20261125). Each line is "<UTC ISO time> <LEVEL> <message>". Past MAX_BYTES
//! the file is renamed to harness.log.1 (one previous file kept, the older one replaced), the same rotation
//! llm::log_request uses for llm_requests.jsonl, so the log cannot grow without bound. Writing never fails a caller:
//! a log that cannot be written is skipped. Std only (no logging crate).

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Size past which the log is rotated to `.1`.
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;

/// One message is cut to this many characters so a single huge error cannot fill the file.
const MAX_LINE_CHARS: usize = 4000;

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Log to `<data_dir>/debug/harness.log` from now on (an empty data_dir leaves logging off).
pub fn init(data_dir: &str) {
    if data_dir.is_empty() {
        return;
    }
    let p = std::path::Path::new(data_dir).join("debug").join("harness.log");
    *FILE.lock().unwrap_or_else(PoisonError::into_inner) = Some(p);
}

/// The log file in use, if logging is on.
pub fn path() -> Option<PathBuf> {
    FILE.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// "2026-11-29T08:57:01.123Z" for now.
fn now_iso() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let s = crate::memory::iso_utc(d.as_secs() as i64);
    format!("{}.{:03}Z", s.trim_end_matches('Z'), d.subsec_millis())
}

/// One line: newlines in the message are kept on the same line as " | " so each entry stays one line.
pub fn format_line(level: &str, msg: &str) -> String {
    let mut m: String = msg.chars().take(MAX_LINE_CHARS).collect();
    if msg.chars().count() > MAX_LINE_CHARS {
        m.push_str(" ...[cut]");
    }
    let m = m.replace("\r\n", " | ").replace(['\n', '\r'], " | ");
    format!("{} {level:<5} {m}\n", now_iso())
}

/// Append one line; the lock is held while writing so lines from two threads do not interleave.
pub fn write(level: &str, msg: &str) {
    let g = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(p) = g.as_ref() else { return };
    let _ = append_rotating(p, &format_line(level, msg), MAX_BYTES);
}

/// Append `line` to `p`; a file already past `max` bytes is first renamed to `<p>.1` (replacing an older `.1`).
pub fn append_rotating(p: &std::path::Path, line: &str, max: u64) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    if std::fs::metadata(p).map(|m| m.len() > max).unwrap_or(false) {
        let mut old = p.as_os_str().to_owned();
        old.push(".1");
        let _ = std::fs::rename(p, PathBuf::from(old));
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(p)?;
    f.write_all(line.as_bytes())
}

pub fn info(msg: &str) {
    write("INFO", msg);
}

pub fn warn(msg: &str) {
    write("WARN", msg);
}

pub fn error(msg: &str) {
    write("ERROR", msg);
}

/// The text of a panic payload: `panic!` with a literal carries a `&str`, with format arguments a `String` (Rust std
/// docs, std::panic::PanicHookInfo::payload).
pub fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "(panic without a message)".to_string()
    }
}

/// Audit H2: log every panic (message, file:line, thread) to this log, then run the previous hook so the default
/// message still goes to stderr. Rust std docs, std::panic::set_hook / take_hook: "the default hook ... prints a
/// message to standard error"; a custom hook replaces it, so the old one is taken and called from the new one.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())).unwrap_or_default();
        let th = std::thread::current();
        let name = th.name().unwrap_or("<unnamed>");
        error(&format!("panic in thread '{name}' at {at}: {}", panic_text(info.payload())));
        prev(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_has_utc_time_level_and_one_line_message() {
        let l = format_line("ERROR", "a\nb\r\nc");
        assert!(l.ends_with("ERROR a | b | c\n"), "{l}");
        // 2026-11-29T08:57:01.123Z
        let t = l.split(' ').next().unwrap();
        assert_eq!(t.len(), 24, "{t}");
        assert!(t.ends_with('Z') && t.as_bytes()[10] == b'T' && t.as_bytes()[19] == b'.', "{t}");
    }

    #[test]
    fn long_message_is_cut() {
        let l = format_line("INFO", &"x".repeat(MAX_LINE_CHARS + 50));
        assert!(l.contains("...[cut]") && l.len() < MAX_LINE_CHARS + 100);
    }

    #[test]
    fn rotation_keeps_one_previous_file() {
        let d = std::env::temp_dir().join(format!("arc_applog_{}", uuid::Uuid::new_v4().simple()));
        let p = d.join("debug").join("harness.log");
        for i in 0..30 {
            append_rotating(&p, &format!("line {i:02} {}\n", "x".repeat(20)), 100).unwrap();
        }
        let cur = std::fs::read_to_string(&p).unwrap();
        let prev = std::fs::read_to_string(d.join("debug").join("harness.log.1")).unwrap();
        assert!(cur.len() <= 100 + 40 && prev.len() <= 100 + 40, "{} {}", cur.len(), prev.len());
        assert!(cur.contains("line 29"));
        assert_eq!(std::fs::read_dir(d.join("debug")).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn panic_payload_text() {
        let a: Box<dyn std::any::Any + Send> = Box::new("lit");
        let b: Box<dyn std::any::Any + Send> = Box::new(String::from("fmt 1"));
        let c: Box<dyn std::any::Any + Send> = Box::new(7u8);
        assert_eq!(panic_text(&*a), "lit");
        assert_eq!(panic_text(&*b), "fmt 1");
        assert_eq!(panic_text(&*c), "(panic without a message)");
    }
}
