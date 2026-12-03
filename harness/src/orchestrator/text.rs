//! The orchestrator's text checks (announced-but-missing tool calls, open task-list items, attached-PDF notices, the
//! model service's error kinds) and the approval card details.

use crate::pytext::{py, pyfmt};
use regex::Regex;
use serde_json::{Map, Value};
use std::sync::OnceLock;

pub const STALL_NOTE: &str = "[Harness note] Your reasoning is repeating itself. Commit to the best-supported answer now.";
pub const STALL_REASK_NOTE: &str = "[Harness note] Answer directly now. Thinking is disabled for this turn.";

/// BUILD-36-30: a text-only end of turn with open items on the task list and no blocker stated gets a note naming them.
pub fn open_todo_note(todos: &[Value], final_text: &str) -> Option<String> {
    static B: OnceLock<Regex> = OnceLock::new();
    let blocker = B.get_or_init(|| Regex::new(r"(?i)\?\s*$|\b(?:blocked|cannot|can't|can not|unable|need you|needs you|waiting for|requires? your)\b").unwrap());
    let open: Vec<String> = todos.iter()
        .filter(|t| matches!(t.get("status").and_then(Value::as_str), Some("pending") | Some("in_progress")))
        .map(|t| match t.get("content") { Some(Value::String(s)) => s.clone(), Some(v) => v.to_string(), None => String::new() })
        .collect();
    if open.is_empty() || blocker.is_match(final_text) {
        return None;
    }
    let items = open.iter().take(8).cloned().collect::<Vec<_>>().join("; ") + if open.len() > 8 { " ..." } else { "" };
    Some(pyfmt(py("orchestrator.OPEN_TODO_NOTE"), &[("items", items.into())]))
}

fn strip_set(s: &str) -> &str {
    s.trim_matches(|c: char| " .:…*_`\"'".contains(c))
}

/// A final reply whose last sentence announces a tool action instead of reporting a result (CC1-21-5).
pub fn announces_action(text: &str) -> bool {
    static R: OnceLock<(fancy_regex::Regex, fancy_regex::Regex, Regex, Regex)> = OnceLock::new();
    let (split, verb, gerund, done) = R.get_or_init(|| (
        fancy_regex::Regex::new(r"(?<=[.!?:…])\s+|\n+").unwrap(),
        fancy_regex::Regex::new(py("orchestrator._ANNOUNCE_VERB.re")).unwrap(),
        Regex::new(py("orchestrator._ANNOUNCE_GERUND.re")).unwrap(),
        Regex::new(py("orchestrator._DONE_WORDS.re")).unwrap()));
    let t = crate::pystr::strip(text);
    if t.is_empty() || t.chars().count() > 1500 {
        return false;
    }
    let mut parts = vec![];
    let mut last = 0;
    for m in split.find_iter(t).flatten() {
        parts.push(&t[last..m.start()]);
        last = m.end();
    }
    parts.push(&t[last..]);
    let sentences: Vec<&str> = parts.into_iter().map(strip_set).filter(|s| !s.is_empty()).collect();
    let Some(lastsent) = sentences.last() else { return false };
    if verb.is_match(lastsent).unwrap_or(false) {
        return true;
    }
    let endc = t.chars().last().unwrap_or(' ');
    let open_end = t.ends_with("...") || t.ends_with('…') || t.ends_with(':') || !".!?)".contains(endc);
    sentences.len() == 1 && t.chars().count() <= 200 && open_end && gerund.is_match(lastsent) && !done.is_match(t)
}

/// Detects when a model emits a raw JSON/XML tool invocation as plain assistant text with `tool_calls: []`
/// (e.g. `{"name": "bash", "arguments": {...}}` or `<tool_call>...</tool_call>`), which would otherwise
/// exit immediately as a `"final"` answer with zero tool execution.
///
/// Only matches when the leaked tool name is in `offered` AND either wrapped in `<tool_call>` / `<function=...>`
/// or placed at the trailing end of the reply (avoiding false positives when prose merely quotes an example).
pub fn leaks_raw_tool_call(text: &str, offered: &std::collections::HashSet<String>) -> Option<String> {
    static RE: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (xml_tag, xml_fn, json_call) = RE.get_or_init(|| (
        Regex::new(r#"(?is)<tool_call>\s*\{[^}]*"(?:name|tool)"\s*:\s*"([a-zA-Z0-9_.-]+)""#).unwrap(),
        Regex::new(r#"(?is)<function=([a-zA-Z0-9_.-]+)>.*</function>"#).unwrap(),
        Regex::new(r#"(?is)\{\s*"(?:name|tool)"\s*:\s*"([a-zA-Z0-9_.-]+)"\s*,\s*"(?:arguments|parameters|input)"\s*:"#).unwrap(),
    ));
    let t = crate::pystr::strip(text);
    if t.is_empty() || offered.is_empty() {
        return None;
    }
    if let Some(cap) = xml_tag.captures(t).or_else(|| xml_fn.captures(t)) {
        let name = cap[1].to_string();
        if offered.contains(&name) {
            return Some(name);
        }
    }
    // Strip an optional trailing closing code fence (` ``` `) so fenced trailing raw JSON is caught too.
    let tail = t.trim_end().trim_end_matches("```").trim_end();
    // Require the match to sit in the trailing payload (ending with `}` or truncated mid-object without trailing prose).
    if let Some(m) = json_call.find_iter(tail).last() {
        let rest = &tail[m.start()..];
        let looks_trailing = rest.trim_end().ends_with('}')
            || rest.trim_end().ends_with('"')
            || rest.trim_end().ends_with(']')
            || !rest.contains("\n\n");
        if looks_trailing {
            if let Some(cap) = json_call.captures(rest) {
                let name = cap[1].to_string();
                if offered.contains(&name) {
                    return Some(name);
                }
            }
        }
    }
    None
}

/// The task with the view_pages advice of each attached PDF's upload notice replaced: its pages are already here.
pub fn attached_task_text(task: &str, attached: &[String]) -> String {
    static R: OnceLock<(Regex, Regex)> = OnceLock::new();
    let (scan, any) = R.get_or_init(|| (Regex::new(&format!("(?s){}", py("orchestrator._SCAN_VIEW_RE.re"))).unwrap(),
                                        Regex::new(py("orchestrator._ANY_VIEW_RE.re")).unwrap()));
    let mut task = task.to_string();
    for path in attached {
        let Some(i) = task.find(path.as_str()) else { continue };
        let start = task[..i].rfind("Document ").unwrap_or(0);
        let end = task[i..].find("Document ").map(|e| e + i).unwrap_or(task.len());
        let seg = scan.replace_all(&task[start..end], |c: &regex::Captures| format!(
            " Pages {} are scans with no usable text layer: their images are attached above, so read them there (view_pages \
             only to zoom into a region).", &c[1])).into_owned();
        let seg = any.replace_all(&seg, " Every page is attached above as an image with its text.").into_owned();
        task = format!("{}{seg}{}", &task[..start], &task[end..]);
    }
    task
}

/// An HTTP 400 that blames an attached image.
pub fn is_image_refusal(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("http 400") && ["multimodal", "image", "unprocessable"].iter().any(|k| e.contains(k))
}

/// An HTTP 400 that says the service ran out of time loading an attached image (Model Studio: "Download multimodal
/// file timed out"): a failure of that request, not of the image.
pub fn is_image_timeout(err: &str) -> bool {
    let e = err.to_lowercase();
    is_image_refusal(err) && e.contains("timed out")
}

pub fn has_image(m: &Value) -> bool {
    m.get("content").and_then(Value::as_array).is_some_and(|c| c.iter()
        .any(|p| matches!(p.get("type").and_then(Value::as_str), Some("image_url") | Some("image"))))
}

/// vLLM's HTTP 400 when prompt + max_tokens > max_model_len.
pub fn is_context_overflow(err: &str) -> bool {
    let e = err.to_lowercase();
    if max_tokens_limit(err).is_some() {
        return false; // W005-18: an output cap the server names is retried with that cap, not compacted
    }
    (e.contains("http 400") && (e.contains("maximum context length") || e.contains("max_model_len") || e.contains("context length")))
        // W003-7: a request-size limit (HTTP 413) and "prompt is too long" are context overflows too
        || e.contains("http 413") || e.contains("prompt is too long") || e.contains("request too large")
}

/// W005-18: when the request's max_tokens is over the model's limit and the error states the largest allowed value,
/// that value (vLLM "(8192 > 131072 - 125000)", OpenAI "supports at most N completion tokens", "must be at most N",
/// Model Studio "Range of max_tokens should be [1, N]").
pub fn max_tokens_limit(err: &str) -> Option<i64> {
    let e = err.to_lowercase();
    if !["max_tokens", "max_completion_tokens", "max_new_tokens"].iter().any(|k| e.contains(k)) {
        return None;
    }
    if let Some(c) = regex::Regex::new(r"\(\s*\d+\s*>\s*(\d+)\s*-\s*(\d+)\s*\)").ok()?.captures(&e) {
        let (w, used): (i64, i64) = (c[1].parse().ok()?, c[2].parse().ok()?);
        return (w > used).then_some(w - used);
    }
    let r = regex::Regex::new(r"(?:supports at most|must be at most|must be less than or equal to|should be \[1,)\s*(\d+)").ok()?;
    r.captures(&e).and_then(|c| c[1].parse::<i64>().ok()).filter(|n| *n > 0)
}

/// The file a run_subagent call writes.
pub fn subagent_out(args: &Map<String, Value>) -> String {
    match args.get("output_file") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => "/work/subagent_result.md".into(),
    }
}

fn s_arg(a: &Map<String, Value>, k: &str) -> String {
    match a.get(k) {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(false)) => String::new(),
        Some(v) => crate::llm::py_dumps(v),
    }
}

/// difflib.SequenceMatcher over lines (autojunk on, no isjunk): matching blocks, opcodes, grouped opcodes.
struct LineMatcher<'a> {
    a: &'a [&'a str],
    b: &'a [&'a str],
    b2j: std::collections::HashMap<&'a str, Vec<usize>>,
}

type Op = (char, usize, usize, usize, usize);

impl<'a> LineMatcher<'a> {
    fn new(a: &'a [&'a str], b: &'a [&'a str]) -> Self {
        let mut b2j: std::collections::HashMap<&str, Vec<usize>> = std::collections::HashMap::new();
        for (j, l) in b.iter().enumerate() {
            b2j.entry(*l).or_default().push(j);
        }
        if b.len() >= 200 {
            let ntest = b.len() / 100 + 1;
            b2j.retain(|_, idx| idx.len() <= ntest);
        }
        Self { a, b, b2j }
    }

    fn longest(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> (usize, usize, usize) {
        let (mut bi, mut bj, mut bs) = (alo, blo, 0usize);
        let mut j2len: std::collections::HashMap<usize, usize> = Default::default();
        for i in alo..ahi {
            let mut new: std::collections::HashMap<usize, usize> = Default::default();
            if let Some(js) = self.b2j.get(self.a[i]) {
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

    fn matching_blocks(&self) -> Vec<(usize, usize, usize)> {
        let mut q = vec![(0, self.a.len(), 0, self.b.len())];
        let mut blocks = vec![];
        while let Some((alo, ahi, blo, bhi)) = q.pop() {
            let (i, j, k) = self.longest(alo, ahi, blo, bhi);
            if k > 0 {
                blocks.push((i, j, k));
                if alo < i && blo < j {
                    q.push((alo, i, blo, j));
                }
                if i + k < ahi && j + k < bhi {
                    q.push((i + k, ahi, j + k, bhi));
                }
            }
        }
        blocks.sort();
        let mut out: Vec<(usize, usize, usize)> = vec![];
        let (mut i1, mut j1, mut k1) = (0, 0, 0);
        for (i2, j2, k2) in blocks {
            if i1 + k1 == i2 && j1 + k1 == j2 {
                k1 += k2;
            } else {
                if k1 > 0 {
                    out.push((i1, j1, k1));
                }
                (i1, j1, k1) = (i2, j2, k2);
            }
        }
        if k1 > 0 {
            out.push((i1, j1, k1));
        }
        out.push((self.a.len(), self.b.len(), 0));
        out
    }

    fn opcodes(&self) -> Vec<Op> {
        let (mut i, mut j) = (0, 0);
        let mut out = vec![];
        for (ai, bj, size) in self.matching_blocks() {
            let tag = if i < ai && j < bj { 'r' } else if i < ai { 'd' } else if j < bj { 'i' } else { ' ' };
            if tag != ' ' {
                out.push((tag, i, ai, j, bj));
            }
            (i, j) = (ai + size, bj + size);
            if size > 0 {
                out.push(('e', ai, i, bj, j));
            }
        }
        out
    }

    fn grouped_opcodes(&self, n: usize) -> Vec<Vec<Op>> {
        let mut codes = self.opcodes();
        if codes.is_empty() {
            codes = vec![('e', 0, 1, 0, 1)];
        }
        if codes[0].0 == 'e' {
            let (t, i1, i2, j1, j2) = codes[0];
            codes[0] = (t, i1.max(i2.saturating_sub(n)), i2, j1.max(j2.saturating_sub(n)), j2);
        }
        let last = codes.len() - 1;
        if codes[last].0 == 'e' {
            let (t, i1, i2, j1, j2) = codes[last];
            codes[last] = (t, i1, i2.min(i1 + n), j1, j2.min(j1 + n));
        }
        let nn = n + n;
        let mut groups = vec![];
        let mut group = vec![];
        for (tag, mut i1, i2, mut j1, j2) in codes {
            if tag == 'e' && i2 - i1 > nn {
                group.push((tag, i1, i2.min(i1 + n), j1, j2.min(j1 + n)));
                groups.push(std::mem::take(&mut group));
                i1 = i1.max(i2.saturating_sub(n));
                j1 = j1.max(j2.saturating_sub(n));
            }
            group.push((tag, i1, i2, j1, j2));
        }
        if !group.is_empty() && !(group.len() == 1 && group[0].0 == 'e') {
            groups.push(group);
        }
        groups
    }
}

/// difflib.unified_diff(a, b, fromfile=file, tofile=file, lineterm="", n) for the approval card.
pub fn unified_diff(a: &[&str], b: &[&str], file: &str, n: usize) -> Vec<String> {
    let sm = LineMatcher::new(a, b);
    let groups = sm.grouped_opcodes(n);
    if groups.is_empty() {
        return vec![];
    }
    let mut out = vec![format!("--- {file}"), format!("+++ {file}")];
    let fmt = |start: usize, stop: usize| -> String {
        let beginning = start + 1;
        match stop - start {
            1 => format!("{beginning}"),
            0 => format!("{},0", beginning - 1),
            length => format!("{beginning},{length}"),
        }
    };
    for g in groups {
        let (first, last) = (g[0], g[g.len() - 1]);
        out.push(format!("@@ -{} +{} @@", fmt(first.1, last.2), fmt(first.3, last.4)));
        for (tag, i1, i2, j1, j2) in g {
            if tag == 'e' {
                out.extend(a[i1..i2].iter().map(|l| format!(" {l}")));
                continue;
            }
            if tag == 'r' || tag == 'd' {
                out.extend(a[i1..i2].iter().map(|l| format!("-{l}")));
            }
            if tag == 'r' || tag == 'i' {
                out.extend(b[j1..j2].iter().map(|l| format!("+{l}")));
            }
        }
    }
    out
}

/// What the approval card shows: bash the full command, edit a unified diff, write the new text (4,000 characters).
pub fn approval_details(name: &str, a: &Map<String, Value>) -> String {
    match name {
        "bash" => {
            let c = s_arg(a, "cmd");
            if c.is_empty() { s_arg(a, "command") } else { c }
        }
        "edit" => {
            let (old, new, path) = (s_arg(a, "old"), s_arg(a, "new"), s_arg(a, "path"));
            let (ol, nl) = (crate::pystr::splitlines(&old), crate::pystr::splitlines(&new));
            let mut diff = unified_diff(&ol, &nl, &path, 2).join("\n");
            if !crate::llm::is_falsy(a.get("replace_all")) {
                diff += "\n(every occurrence is replaced)";
            }
            diff.chars().take(8000).collect()
        }
        "write" => {
            let text = s_arg(a, "content");
            let path = match a.get("path") { Some(Value::String(s)) => s.clone(), None | Some(Value::Null) => "None".into(), Some(v) => v.to_string() };
            let n = text.chars().count();
            let body = if n <= 4000 { text } else {
                format!("{}\n... ({} more characters)", text.chars().take(4000).collect::<String>(), n - 4000)
            };
            format!("path: {path}\n{body}")
        }
        _ => crate::llm::py_dumps(&Value::Object(a.clone())).chars().take(4000).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn offered() -> HashSet<String> {
        ["bash", "read", "write", "edit", "check_page"].into_iter().map(String::from).collect()
    }

    #[test]
    fn leaks_raw_tool_call_catches_json_and_xml_without_false_positives() {
        let tools = offered();
        // Exact trailing raw JSON tool-call leak seen in open-weight models
        let leaked = "Let me run a script.\n{\"name\": \"bash\", \"arguments\": {\"cmd\": \"python3 solve.py\"}}";
        assert_eq!(leaks_raw_tool_call(leaked, &tools), Some("bash".to_string()));

        // XML <tool_call> wrapper
        let xml = "<tool_call>{\"name\": \"write\", \"arguments\": {\"path\": \"a.py\"}}</tool_call>";
        assert_eq!(leaks_raw_tool_call(xml, &tools), Some("write".to_string()));

        // Truncated raw JSON tool call at end of message
        let trunc = "{\"name\": \"edit\", \"arguments\": {\"path\": \"main.rs\", \"old\": \"x";
        assert_eq!(leaks_raw_tool_call(trunc, &tools), Some("edit".to_string()));

        // Unregistered tool name must not trigger
        let unknown = "{\"name\": \"not_a_tool\", \"arguments\": {\"x\": 1}}";
        assert_eq!(leaks_raw_tool_call(unknown, &tools), None);

        // Normal answer mentioning JSON mid-reply followed by prose must not trigger
        let prose = "An example payload looks like {\"name\": \"bash\", \"arguments\": {\"cmd\": \"ls\"}}.\n\nEverything passed and the report is ready.";
        assert_eq!(leaks_raw_tool_call(prose, &tools), None);

        // Normal final answer
        assert_eq!(leaks_raw_tool_call("All tests passed (12/12).", &tools), None);
    }

    #[test]
    fn adaptive_effort_classifier_keeps_full_effort_on_code_and_errors() {
        use crate::orchestrator::step_needs_full_effort;
        assert!(!step_needs_full_effort("read", "fn main() {}"));
        assert!(!step_needs_full_effort("glob", "src/main.rs\nsrc/lib.rs"));
        assert!(step_needs_full_effort("read", "[tool error: file not found]"));
        assert!(step_needs_full_effort("write", "wrote 42 bytes"));
        assert!(step_needs_full_effort("edit", "edited 1 line"));
        assert!(step_needs_full_effort("bash", "ok"));
        assert!(step_needs_full_effort("check_page", "{\"ok\": true}"));
        assert!(step_needs_full_effort("grep", "error: invalid regex"));
    }
}

