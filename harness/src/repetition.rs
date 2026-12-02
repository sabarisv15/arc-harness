//! Port of harness/repetition.py: Gemini CLI's content-loop detection (loopDetectionService.ts): the same 50-character
//! chunk 10 times close together with at most 5 distinct periods between the occurrences; not inside ``` code, reset
//! on list / table / heading / quote / fence / divider chunks. One detector per model call; it only reports.
//! The patterns are Python's own (py_prompts.json), including upstream's character ranges (BUGS.md R1, kept).

use crate::pytext::py;
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const CONTENT_LOOP_THRESHOLD: usize = 10;
pub const CONTENT_CHUNK_SIZE: usize = 50;
pub const MAX_HISTORY_LENGTH: usize = 5000;

/// A Python pattern from py_prompts.json for Rust's regex (`\Z` is `\z` there).
pub fn py_re(name: &str) -> Regex {
    Regex::new(&py(name).replace(r"\Z", r"\z")).unwrap_or_else(|e| panic!("{name}: {e}"))
}

struct Rx {
    table: Regex,
    bullet: Regex,
    num: Regex,
    heading: Regex,
    quote: Regex,
    divider: Regex,
}

fn rx() -> &'static Rx {
    static R: OnceLock<Rx> = OnceLock::new();
    R.get_or_init(|| Rx { table: py_re("repetition._TABLE.re"), bullet: py_re("repetition._LIST_BULLET.re"),
                          num: py_re("repetition._LIST_NUM.re"), heading: py_re("repetition._HEADING.re"),
                          quote: py_re("repetition._QUOTE.re"), divider: py_re("repetition._DIVIDER.re") })
}

#[derive(Default, Clone)]
pub struct RepetitionDetector {
    history: Vec<char>,
    /// chunk -> start indices in history (Python keys by the chunk's SHA-256 and checks for collisions: the same)
    stats: HashMap<String, Vec<usize>>,
    last_index: usize,
    in_code_block: bool,
    /// RDT-19: count of trailing unmatched backticks (0..=2) carried across streamed chunks so a ` ``` ` fence
    /// split across two chunks (e.g. "``" then "`") is still detected.
    tail_backticks: usize,
    pub hit: String,
}

impl RepetitionDetector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add streamed text; true when a repetition loop is found (stays true afterwards).
    pub fn feed(&mut self, content: &str) -> bool {
        if !self.hit.is_empty() {
            return true;
        }
        if content.is_empty() {
            return false;
        }
        let r = rx();
        let mut fences = 0usize;
        let mut run = self.tail_backticks;
        for ch in content.chars() {
            if ch == '`' {
                run += 1;
                if run == 3 {
                    fences += 1;
                    run = 0;
                }
            } else {
                run = 0;
            }
        }
        self.tail_backticks = run;
        let divider = r.divider.is_match(content);
        if fences > 0 || r.table.is_match(content) || r.bullet.is_match(content) || r.num.is_match(content)
            || r.heading.is_match(content) || r.quote.is_match(content) || divider {
            self.reset();
        }
        let was_in_code = self.in_code_block;
        if fences % 2 == 1 {
            self.in_code_block = !self.in_code_block;
        }
        if was_in_code || self.in_code_block || divider {
            return false;
        }
        self.history.extend(content.chars());
        self.truncate();
        self.analyse()
    }

    fn reset(&mut self) {
        self.history.clear();
        self.stats.clear();
        self.last_index = 0;
    }

    fn truncate(&mut self) {
        if self.history.len() <= MAX_HISTORY_LENGTH {
            return;
        }
        let cut = self.history.len() - MAX_HISTORY_LENGTH;
        self.history.drain(..cut);
        self.last_index = self.last_index.saturating_sub(cut);
        self.stats.retain(|_, idx| {
            *idx = idx.iter().filter(|&&i| i >= cut).map(|i| i - cut).collect();
            !idx.is_empty()
        });
    }

    fn analyse(&mut self) -> bool {
        while self.last_index + CONTENT_CHUNK_SIZE <= self.history.len() {
            let chunk: String = self.history[self.last_index..self.last_index + CONTENT_CHUNK_SIZE].iter().collect();
            if self.is_loop(&chunk) {
                self.hit = chunk;
                return true;
            }
            self.last_index += 1;
        }
        false
    }

    fn is_loop(&mut self, chunk: &str) -> bool {
        let li = self.last_index;
        let Some(idx) = self.stats.get_mut(chunk) else {
            self.stats.insert(chunk.to_string(), vec![li]);
            return false;
        };
        idx.push(li);
        if idx.len() < CONTENT_LOOP_THRESHOLD {
            return false;
        }
        let recent = &idx[idx.len() - CONTENT_LOOP_THRESHOLD..];
        if (recent[CONTENT_LOOP_THRESHOLD - 1] - recent[0]) as f64 / (CONTENT_LOOP_THRESHOLD - 1) as f64 > (CONTENT_CHUNK_SIZE * 5) as f64 {
            return false;
        }
        let periods: std::collections::HashSet<&[char]> = recent.windows(2).map(|w| &self.history[w[0]..w[1]]).collect();
        periods.len() <= CONTENT_LOOP_THRESHOLD / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_chunk_code_fence_toggles_in_code_block_rdt_19() {
        let mut d = RepetitionDetector::new();
        assert!(!d.feed("hello ``"));
        assert!(!d.feed("`python\n"));
        assert!(d.in_code_block, "triple backtick split across chunks must enter code block");
        let rep = "x".repeat(60);
        for _ in 0..20 {
            assert!(!d.feed(&rep), "repeated lines inside code block must not trigger loop");
        }
        assert!(!d.feed("``"));
        assert!(!d.feed("`\n"));
        assert!(!d.in_code_block, "closing fence split across chunks must exit code block");
    }
}
