//! Python string behaviour the harness's texts depend on: str.splitlines, str.isspace / strip, repr() of a string,
//! and difflib's SequenceMatcher.ratio / get_close_matches (the tools' outputs are compared with the Python harness's).

use std::collections::HashMap;
use unicode_general_category::{get_general_category, GeneralCategory as G};

/// str.isspace (Unicode White_Space plus the information separators \x1c-\x1f).
pub fn isspace(c: char) -> bool {
    c.is_whitespace() || matches!(c as u32, 0x1C..=0x1F)
}

pub fn strip(s: &str) -> &str {
    s.trim_matches(isspace)
}

pub fn rstrip(s: &str) -> &str {
    s.trim_end_matches(isspace)
}

/// str.splitlines(): \n, \r\n, \r, \v, \f, \x1c-\x1e, \x85,  ,   end a line; no empty last item.
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let b = s.as_bytes();
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        let br = matches!(c, '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}');
        if br {
            out.push(&s[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' && b.get(end) == Some(&b'\n') {
                it.next();
                end += 1;
            }
            start = end;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn printable(c: char) -> bool {
    if c == ' ' {
        return true;
    }
    !matches!(get_general_category(c), G::Control | G::Format | G::Surrogate | G::PrivateUse | G::Unassigned
        | G::LineSeparator | G::ParagraphSeparator | G::SpaceSeparator)
}

/// repr() of a Python str.
pub fn repr(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::from(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if printable(c) => out.push(c),
            c if (c as u32) < 0x100 => out.push_str(&format!("\\x{:02x}", c as u32)),
            c if (c as u32) < 0x10000 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push_str(&format!("\\U{:08x}", c as u32)),
        }
    }
    out.push(q);
    out
}

/// difflib.SequenceMatcher(None, a, b) (autojunk on), for ratio().
pub struct SequenceMatcher {
    a: Vec<char>,
    b: Vec<char>,
    b2j: HashMap<char, Vec<usize>>,
}

impl SequenceMatcher {
    pub fn new(a: &str, b: &str) -> Self {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let mut b2j: HashMap<char, Vec<usize>> = HashMap::new();
        for (j, c) in b.iter().enumerate() {
            b2j.entry(*c).or_default().push(j);
        }
        let n = b.len();
        if n >= 200 {
            let ntest = n / 100 + 1;
            b2j.retain(|_, idx| idx.len() <= ntest);
        }
        Self { a, b, b2j }
    }

    fn longest(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> (usize, usize, usize) {
        let (mut bi, mut bj, mut bs) = (alo, blo, 0usize);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for i in alo..ahi {
            let mut new: HashMap<usize, usize> = HashMap::new();
            if let Some(js) = self.b2j.get(&self.a[i]) {
                for &j in js {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = j.checked_sub(1).and_then(|p| j2len.get(&p)).copied().unwrap_or(0) + 1;
                    new.insert(j, k);
                    if k > bs {
                        bi = i + 1 - k;
                        bj = j + 1 - k;
                        bs = k;
                    }
                }
            }
            j2len = new;
        }
        // no isjunk: popular elements are not junk, so the match extends over them
        while bi > alo && bj > blo && self.a[bi - 1] == self.b[bj - 1] {
            bi -= 1;
            bj -= 1;
            bs += 1;
        }
        while bi + bs < ahi && bj + bs < bhi && self.a[bi + bs] == self.b[bj + bs] {
            bs += 1;
        }
        (bi, bj, bs)
    }

    pub fn matches(&self) -> usize {
        let mut q = vec![(0, self.a.len(), 0, self.b.len())];
        let mut total = 0;
        while let Some((alo, ahi, blo, bhi)) = q.pop() {
            let (i, j, k) = self.longest(alo, ahi, blo, bhi);
            if k > 0 {
                total += k;
                if alo < i && blo < j {
                    q.push((alo, i, blo, j));
                }
                if i + k < ahi && j + k < bhi {
                    q.push((i + k, ahi, j + k, bhi));
                }
            }
        }
        total
    }

    pub fn ratio(&self) -> f64 {
        let t = self.a.len() + self.b.len();
        if t == 0 { 1.0 } else { 2.0 * self.matches() as f64 / t as f64 }
    }

    fn quick_ratio(&self) -> f64 {
        let mut avail: HashMap<char, i64> = HashMap::new();
        for c in &self.b {
            *avail.entry(*c).or_default() += 1;
        }
        let mut m = 0;
        for c in &self.a {
            let e = avail.entry(*c).or_default();
            if *e > 0 {
                m += 1;
            }
            *e -= 1;
        }
        let t = self.a.len() + self.b.len();
        if t == 0 { 1.0 } else { 2.0 * m as f64 / t as f64 }
    }

    fn real_quick_ratio(&self) -> f64 {
        let t = self.a.len() + self.b.len();
        if t == 0 { 1.0 } else { 2.0 * self.a.len().min(self.b.len()) as f64 / t as f64 }
    }
}

/// difflib.get_close_matches(word, possibilities, n, cutoff): best first, ties by the larger string.
pub fn get_close_matches(word: &str, possibilities: &[String], n: usize, cutoff: f64) -> Vec<String> {
    let mut res: Vec<(f64, String)> = vec![];
    for x in possibilities {
        let s = SequenceMatcher::new(x, word);
        if s.real_quick_ratio() >= cutoff && s.quick_ratio() >= cutoff {
            let r = s.ratio();
            if r >= cutoff {
                res.push((r, x.clone()));
            }
        }
    }
    res.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then_with(|| b.1.cmp(&a.1)));
    res.into_iter().take(n).map(|(_, x)| x).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitlines_like_python() {
        assert_eq!(splitlines("a\nb\r\nc\rd\x0ce\u{2028}f\n"), vec!["a", "b", "c", "d", "e", "f"]);
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("\n\n"), vec!["", ""]);
        assert_eq!(splitlines("x"), vec!["x"]);
    }

    #[test]
    fn repr_like_python() {
        assert_eq!(repr("(unclosed"), "'(unclosed'");
        assert_eq!(repr("it's"), "\"it's\"");
        assert_eq!(repr("a\nb\\"), "'a\\nb\\\\'");
        assert_eq!(repr("தமிழ்"), "'தமிழ்'");
        assert_eq!(repr("\u{200b}"), "'\\u200b'");
    }

    #[test]
    fn difflib_matches_python() {
        let g: serde_json::Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2b.json")).unwrap();
        for c in g["ratios"].as_array().unwrap() {
            let r = SequenceMatcher::new(c["a"].as_str().unwrap(), c["b"].as_str().unwrap()).ratio();
            assert!((r - c["r"].as_f64().unwrap()).abs() < 1e-12, "{c}");
        }
        for c in g["close"].as_array().unwrap() {
            let names: Vec<String> = c["names"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            let got = get_close_matches(c["word"].as_str().unwrap(), &names, 3, 0.85);
            assert_eq!(serde_json::json!(got), c["out"], "{c}");
        }
    }
}
