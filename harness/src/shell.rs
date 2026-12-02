//! Shell command parsing used by the approval rules and the sandbox (port of orchestrator._segments and
//! orchestrator._strip_heredocs, which use Python's shlex in POSIX mode with punctuation_chars=";&|<>").
//!
//! The tokenizer is a line-by-line port of CPython's shlex.read_token for exactly that configuration
//! (posix=True, whitespace_split=True, commenters="", whitespace=" \t"), checked against Python's own output
//! (tests/fixtures/python_golden_phase2.json).

const PUNCT: &str = ";&|<>";
const WS: &str = " \t";

#[derive(Debug, PartialEq)]
pub struct ParseError(pub &'static str);

/// Python shlex.shlex(cmd, posix=True, punctuation_chars=";&|<>") with commenters="", whitespace=" \t",
/// whitespace_split=True, as a list.
pub fn shlex_tokens(cmd: &str) -> Result<Vec<String>, ParseError> {
    let chars: Vec<char> = cmd.chars().collect();
    let mut i = 0usize;
    let mut pushback: Vec<char> = vec![];
    let mut state: Option<char> = Some(' '); // None = EOF reached; 'a' word, 'c' punctuation run, quote, escape
    let mut out = vec![];
    let is = |set: &str, c: char| set.contains(c);
    loop {
        // read_token
        let mut quoted = false;
        let mut escapedstate = ' ';
        let mut token = String::new();
        loop {
            let next: Option<char> = if let Some(c) = pushback.pop() {
                Some(c)
            } else if i < chars.len() {
                i += 1;
                Some(chars[i - 1])
            } else {
                None
            };
            match state {
                None => {
                    token.clear();
                    break;
                }
                Some(' ') => match next {
                    None => {
                        state = None;
                        break;
                    }
                    Some(c) if is(WS, c) => {
                        if !token.is_empty() || quoted {
                            break;
                        }
                    }
                    Some('\\') => {
                        escapedstate = 'a';
                        state = Some('\\');
                    }
                    Some(c) if is(PUNCT, c) => {
                        token.push(c);
                        state = Some('c');
                    }
                    Some(c) if c == '\'' || c == '"' => state = Some(c),
                    Some(c) => {
                        token.push(c);
                        state = Some('a');
                    }
                },
                Some(q) if q == '\'' || q == '"' => {
                    quoted = true;
                    let Some(c) = next else { return Err(ParseError("No closing quotation")) };
                    if c == q {
                        state = Some('a');
                    } else if c == '\\' && q == '"' {
                        escapedstate = q;
                        state = Some('\\');
                    } else {
                        token.push(c);
                    }
                }
                Some('\\') => {
                    let Some(c) = next else { return Err(ParseError("No escaped character")) };
                    if (escapedstate == '\'' || escapedstate == '"') && c != '\\' && c != escapedstate {
                        token.push('\\');
                    }
                    token.push(c);
                    state = Some(escapedstate);
                }
                Some(st) => {
                    // 'a' or 'c'
                    match next {
                        None => {
                            state = None;
                            break;
                        }
                        Some(c) if is(WS, c) => {
                            state = Some(' ');
                            if !token.is_empty() || quoted {
                                break;
                            }
                        }
                        Some(c) if st == 'c' => {
                            if is(PUNCT, c) {
                                token.push(c);
                            } else {
                                pushback.push(c); // not whitespace: handled above
                                state = Some(' ');
                                break;
                            }
                        }
                        Some(c) if c == '\'' || c == '"' => state = Some(c),
                        Some('\\') => {
                            escapedstate = 'a';
                            state = Some('\\');
                        }
                        Some(c) if !is(PUNCT, c) => token.push(c),
                        Some(c) => {
                            pushback.push(c);
                            state = Some(' ');
                            if !token.is_empty() || quoted {
                                break;
                            }
                        }
                    }
                }
            }
        }
        if token.is_empty() && !quoted {
            return Ok(out); // EOF (posix: result None)
        }
        out.push(token);
    }
}

pub const RO_OPS: [&str; 6] = [";", "&&", "||", "|", "&", "\n"];

/// Strip POSIX backslash-newline (`\\\n` / `\\\r\n`) line continuations outside single quotes so `r\\\nm` is joined
/// before splitting on newlines, matching POSIX sh/bash tokenization (P3-02).
fn strip_line_continuations(cmd: &str) -> String {
    let cs: Vec<char> = cmd.chars().collect();
    let n = cs.len();
    let mut out = String::with_capacity(cmd.len());
    let mut q = '\0';
    let mut i = 0;
    while i < n {
        let ch = cs[i];
        if q == '\'' {
            out.push(ch);
            if ch == '\'' {
                q = '\0';
            }
            i += 1;
            continue;
        }
        if ch == '\\' {
            if i + 1 < n && cs[i + 1] == '\n' {
                i += 2;
                continue;
            }
            if i + 2 < n && cs[i + 1] == '\r' && cs[i + 2] == '\n' {
                i += 3;
                continue;
            }
            out.push(ch);
            if i + 1 < n {
                out.push(cs[i + 1]);
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if q == '"' {
            out.push(ch);
            if ch == '"' {
                q = '\0';
            }
            i += 1;
            continue;
        }
        if ch == '\'' || ch == '"' {
            q = ch;
        }
        out.push(ch);
        i += 1;
    }
    out
}

/// Subcommands as word lists, quotes respected; None when the command cannot be parsed. A newline ends a command
/// like ";" (it was glued into the neighbouring word before).
pub fn segments(cmd: &str) -> Option<Vec<Vec<String>>> {
    let prepared = strip_line_continuations(cmd).replace('\r', "").replace('\n', " ; ");
    let toks = shlex_tokens(&prepared).ok()?;
    let mut segs: Vec<Vec<String>> = vec![vec![]];
    for t in toks {
        if RO_OPS.contains(&t.as_str()) || t.trim().is_empty() {
            segs.push(vec![]);
        } else {
            segs.last_mut().unwrap().push(t);
        }
    }
    Some(segs.into_iter().filter(|s| !s.is_empty()).collect())
}

fn heredoc_re() -> &'static regex::Regex {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r#"^<<(-?)[ \t]*(?:'([^'\n]+)'|"([^"\n]+)"|(\\?)([A-Za-z0-9_.-]+))"#).unwrap())
}

/// The command with each here-document taken out (`python3 << 'EOF' ... EOF` -> `python3`). None when a body with an
/// unquoted delimiter expands `$(` or a backtick, when a delimiter is never closed, or when `<<` cannot be read.
pub fn strip_heredocs(raw: &str) -> Option<String> {
    if !raw.contains("<<") {
        return Some(raw.to_string());
    }
    let c: Vec<char> = raw.chars().collect();
    let n = c.len();
    let starts = |i: usize, s: &str| -> bool {
        let s: Vec<char> = s.chars().collect();
        i + s.len() <= n && c[i..i + s.len()] == s[..]
    };
    let find_nl = |from: usize| -> Option<usize> { (from..n).find(|&k| c[k] == '\n') };
    let mut out = String::new();
    let mut q = '\0';
    let mut i = 0usize;
    let mut pending: Vec<(String, bool, bool)> = vec![];
    while i < n {
        let mut ch = c[i];
        if q == '\'' {
            if ch == '\'' {
                q = '\0';
            }
        } else if q == '"' {
            if ch == '\\' {
                out.push(ch);
                i += 1;
                if i < n {
                    ch = c[i];
                } else {
                    break;
                }
            } else if ch == '"' {
                q = '\0';
            }
        } else if ch == '\\' {
            out.push(ch);
            i += 1;
            if i < n {
                ch = c[i];
            } else {
                break;
            }
        } else if ch == '\'' || ch == '"' {
            q = ch;
        } else if starts(i, "<<") && !starts(i, "<<<") {
            let rest: String = c[i..].iter().collect();
            let m = heredoc_re().captures(&rest)?;
            let delim = m.get(2).or(m.get(3)).or(m.get(5)).map(|g| g.as_str().to_string()).unwrap_or_default();
            let quoted = m.get(5).is_none() || !m.get(4).map(|g| g.as_str()).unwrap_or("").is_empty();
            pending.push((delim, quoted, m.get(1).map(|g| g.as_str()) == Some("-")));
            i += m.get(0).unwrap().as_str().chars().count();
            continue;
        } else if ch == '\n' && !pending.is_empty() {
            out.push(ch);
            i += 1;
            for (delim, quoted, tabs) in &pending {
                loop {
                    if i >= n {
                        return None; // no closing delimiter
                    }
                    let j = find_nl(i);
                    let line: String = match j { Some(j) => c[i..j].iter().collect(), None => c[i..].iter().collect() };
                    i = match j { Some(j) => j + 1, None => n };
                    let cmp = if *tabs { line.trim_start_matches('\t') } else { line.as_str() };
                    if cmp.trim_end_matches('\r') == delim {
                        break;
                    }
                    if !*quoted && (line.contains("$(") || line.contains('`')) {
                        return None;
                    }
                }
            }
            pending.clear();
            continue;
        }
        out.push(ch);
        i += 1;
    }
    if pending.is_empty() { Some(out) } else { None }
}

/// `VAR=value` words in front of a program.
pub fn is_assignment(w: &str) -> bool {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| regex::Regex::new(r"^\w+=").unwrap()).is_match(w)
}

/// Programs a subcommand runs: its program after `VAR=value` prefixes and process wrappers, plus the program that
/// `find -exec` / `xargs` start. Claude Code: every subcommand is checked by the program it runs (CC2-17-58); the
/// wrappers timeout, time, nice, nohup, stdbuf and the builtins command / builtin are stripped (CC2-19-42); bare
/// xargs is stripped (CC2-19-44; here xargs with options too, since a delete check may only ask more, never less).
pub fn programs(words: &[String]) -> Vec<String> {
    let mut out = vec![];
    let mut w: Vec<&str> = words.iter().map(String::as_str).filter(|x| !x.is_empty()).collect();
    loop {
        while w.first().map(|x| is_assignment(x)).unwrap_or(false) {
            w.remove(0);
        }
        let Some(first) = w.first().copied() else { break };
        let base = first.replace('\\', "/").rsplit('/').next().unwrap_or("").to_lowercase();
        let skip_opts = |w: &mut Vec<&str>, with_value: &[&str]| {
            w.remove(0);
            while let Some(x) = w.first().copied() {
                if x == "--" {
                    w.remove(0);
                    break;
                }
                if !x.starts_with('-') || x == "-" {
                    break;
                }
                w.remove(0);
                if with_value.contains(&x) && !w.is_empty() {
                    w.remove(0);
                }
            }
        };
        match base.as_str() {
            "nohup" | "time" | "command" | "builtin" | "exec" | "env" | "sudo" | "doas" => {
                if base == "command" && w.get(1).map(|x| *x == "-v" || *x == "-V").unwrap_or(false) {
                    out.push(base);
                    break;
                }
                skip_opts(&mut w, &["-u", "-g", "-C", "-S", "-p"]);
            }
            "nice" => skip_opts(&mut w, &["-n"]),
            "stdbuf" => skip_opts(&mut w, &["-i", "-o", "-e"]),
            "timeout" => {
                skip_opts(&mut w, &["-s", "-k", "--signal", "--kill-after"]);
                if !w.is_empty() {
                    w.remove(0); // the duration
                }
            }
            "xargs" => skip_opts(&mut w, &["-a", "-d", "-E", "-e", "-I", "-i", "-L", "-l", "-n", "-P", "-s",
                                           "--arg-file", "--delimiter", "--max-args", "--max-procs"]),
            _ => {
                out.push(base.clone());
                if base == "find" {
                    for (k, x) in w.iter().enumerate() {
                        if matches!(*x, "-exec" | "-execdir" | "-ok" | "-okdir") {
                            let rest: Vec<String> = w[k + 1..].iter().take_while(|y| **y != ";" && **y != "+")
                                .map(|y| y.to_string()).collect();
                            out.extend(programs(&rest));
                        }
                    }
                }
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn golden() -> Value {
        serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2.json")).unwrap()
    }

    #[test]
    fn segments_match_python() {
        for c in golden()["segments"].as_array().unwrap() {
            let got = serde_json::to_value(segments(c["cmd"].as_str().unwrap())).unwrap();
            assert_eq!(got, c["expected"], "{:?}", c["cmd"]);
        }
    }

    #[test]
    fn heredocs_match_python() {
        for c in golden()["heredocs"].as_array().unwrap() {
            let got = serde_json::to_value(strip_heredocs(c["cmd"].as_str().unwrap())).unwrap();
            assert_eq!(got, c["expected"], "{:?}", c["cmd"]);
        }
    }

    #[test]
    fn programs_see_through_wrappers() {
        let p = |s: &str| programs(&segments(s).unwrap()[0]);
        assert_eq!(p("FOO=1 timeout 30 nice -n 5 rm -f x"), vec!["rm"]);
        assert_eq!(p("xargs -0 rm -f"), vec!["rm"]);
        assert_eq!(p("find . -name '*.log' -exec rm {} +"), vec!["find", "rm"]);
        assert_eq!(p("/usr/bin/rm x"), vec!["rm"]);
        assert_eq!(p("command -v rm"), vec!["command"]);
        assert_eq!(p("sudo -u bob unlink f"), vec!["unlink"]);
    }

    #[test]
    fn line_continuation_joins_tokens_p3_02() {
        assert_eq!(segments("r\\\nm -rf /"), Some(vec![vec!["rm".into(), "-rf".into(), "/".into()]]));
        assert_eq!(segments("r\\\r\nm -rf /"), Some(vec![vec!["rm".into(), "-rf".into(), "/".into()]]));
        // Inside single quotes backslash-newline is NOT stripped as a continuation
        let sq = segments("echo 'a\\\nb'").unwrap();
        assert_eq!(sq.len(), 1);
        assert_eq!(sq[0][0], "echo");
        assert!(sq[0][1].contains('\\'));
    }
}
