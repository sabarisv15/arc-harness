//! The orchestrator's text checks (announced-but-missing tool calls, open task-list items, attached-PDF notices, the
//! model service's error kinds) and the approval card details.

use crate::pytext::{py, pyfmt};
use regex::Regex;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::path::Path;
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
    if verb.is_match(lastsent).unwrap_or(false) || announces_need(lastsent) {
        return true;
    }
    let endc = t.chars().last().unwrap_or(' ');
    let open_end = t.ends_with("...") || t.ends_with('…') || t.ends_with(':') || !".!?)".contains(endc);
    sentences.len() == 1 && t.chars().count() <= 200 && open_end && gerund.is_match(lastsent) && !done.is_match(t)
}

/// Orphan tool-call or reasoning tags (`</invoke>`, `</function_calls>`, `</tool_call>`, `</parameter>`, `</think>`,
/// ...) at the end of a text-only reply: the model meant to call a tool and wrote the markup's tail as text instead.
/// Returns the reply without them, or None when there are none. Only the trailing run is touched, so an answer that
/// quotes XML keeps it. Bug from benchmark logs: WebVoyager dev Google Search--19 (2026-12-05) ended its run on
/// "Now let me view the latest commit details.\n</invoke>"; the orphan tag also hid that sentence from
/// announces_action, and the user saw the tag.
pub fn strip_trailing_tool_markup(text: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(
        r"(?is)(?:\s*</?(?:invoke|function_calls|function|tool_call|tool_use|tool_result|parameter|think|thinking)\b[^<>]{0,200}>)+\s*$").unwrap());
    let m = r.find(text)?;
    Some(text[..m.start()].trim_end().to_string())
}

/// Bug from logs (an office editing task, arc/qwen 2026-12-04, run d0b6f9): the turn ended after 83 s, nothing
/// written, with the reply "... Now I need to map which rows end each page in the rendered output." (score 0). The
/// announce check (CC1-21-5) knew "let me / I'll / I'm going to" but not "I need to / I have to": the same promise of a
/// next step with no tool call. Rust-only wording (the Python pattern in py_prompts.json is left as it is).
fn announces_need(sentence: &str) -> bool {
    static R: OnceLock<fancy_regex::Regex> = OnceLock::new();
    R.get_or_init(|| fancy_regex::Regex::new(
        r"(?i)^(?:(?:now|next|then|first|so)[,\s]+)?(?:i|we)\s+(?:still\s+|now\s+|first\s+)?(?:need|have)\s+to\s+(?!know\b|be\b|ask\b|confirm\b|clarify\b|check with\b)\w+",
    ).unwrap()).is_match(sentence).unwrap_or(false)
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

/// Universal bounded workspace snapshot (max depth 4, max 4,000 entries) taken at run start so
/// pre-final hygiene checks only inspect newly created files and never disturb existing project files.
pub fn snapshot_workspace_files(workdir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    walk_workspace_shallow(workdir, workdir, 0, &mut out);
    out
}

fn walk_workspace_shallow(root: &Path, dir: &Path, depth: usize, out: &mut BTreeSet<String>) {
    const MAX_DEPTH: usize = 4;
    const MAX_FILES: usize = 4000;
    const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", "dist", "build", ".venv", "venv"];
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        if out.len() >= MAX_FILES {
            break;
        }
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        if ft.is_dir() {
            if SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            if matches!(name.as_str(), ".npm" | ".cache" | "__pycache__") {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.insert(format!("{}/", rel.to_string_lossy().replace('\\', "/")));
                }
                continue;
            }
            walk_workspace_shallow(root, &path, depth + 1, out);
        } else if ft.is_file() || ft.is_symlink() {
            if let Ok(rel) = path.strip_prefix(root) {
                out.insert(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

const DOC_EXTS: &[&str] = &[".docx", ".doc", ".docm", ".xlsx", ".xlsm", ".xls", ".pptx", ".ppt", ".pdf", ".odt", ".ods", ".odp"];
const COPY_TOKENS: &[&str] = &["orig", "original", "backup", "bak", "pristine", "copy", "tmp", "temp", "stage", "staging", "scratch", "probe", "debug", "old"];

/// A document file whose name marks it as a copy, not a deliverable: hidden (`.x.docx`), private-looking
/// (`_test.docx`), or with a backup/copy token in the stem (`report_orig.docx`, `out-stage.xlsx`).
fn is_document_copy_name(fname: &str, stem: &str) -> bool {
    if !DOC_EXTS.iter().any(|e| fname.ends_with(e)) || fname.starts_with("~$") {
        return false;
    }
    if fname.starts_with('.') || fname.starts_with('_') {
        return true;
    }
    let base = fname.rsplit_once('.').map(|(b, _)| b).unwrap_or(stem);
    base.split(|c: char| !c.is_ascii_alphanumeric()).any(|t| COPY_TOKENS.contains(&t))
}

fn is_stray_artifact_path(rel: &str, task_text_lc: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let fname = lower.rsplit('/').next().unwrap_or(&lower);
    let stem = fname.split('.').next().unwrap_or(fname);
    // Never flag a filename or path explicitly mentioned in the user's request.
    if (!fname.is_empty() && task_text_lc.contains(fname)) || (!rel.is_empty() && task_text_lc.contains(&lower)) {
        return false;
    }
    // Cache / bytecode directories created inside the workspace
    if matches!(lower.as_str(), ".npm/" | ".cache/" | "__pycache__/")
        || lower.starts_with(".npm/")
        || lower.starts_with(".cache/")
        || lower.contains("/__pycache__/")
        || lower.starts_with("__pycache__/")
    {
        return true;
    }
    // Obvious temp / backup / bytecode extensions anywhere
    if [".tmp", ".temp", ".bak", ".orig", ".swp", ".swo", ".pyc", ".pyo"]
        .iter()
        .any(|ext| fname.ends_with(ext))
    {
        return true;
    }
    // Unrequested package lockfiles generated during local installs when none existed initially
    if matches!(fname, "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml")
        && !task_text_lc.contains("lockfile")
        && !task_text_lc.contains("lock file")
    {
        return true;
    }
    // Probe / temporary verification screenshots left at workspace root or named as probes
    if fname.ends_with(".png") || fname.ends_with(".jpg") || fname.ends_with(".jpeg") {
        let is_root = !lower.contains('/');
        let probe_name = matches!(fname, "shot.png" | "alt.png" | "shot2.png" | "page.png" | "screenshot.png")
            || fname.starts_with("_probe")
            || fname.starts_with("probe_")
            || fname.starts_with("tmp_")
            || fname.starts_with("temp_")
            || fname.starts_with("debug_")
            || fname.starts_with("shot_");
        if probe_name && (is_root || fname.starts_with("_probe") || fname.starts_with("tmp_")) {
            return true;
        }
    }
    // Backup, pristine or test copies of a document left beside the deliverable: a reader of the folder (or a
    // tool that opens the first .docx it finds) can take the copy for the result. Bug reproduced from logs:
    // `.git_backup.docx` and `.orig_head.pptx` sorted ahead of the edited file and were taken as the result.
    if is_document_copy_name(fname, stem) {
        return true;
    }
    // One-off scratch/helper scripts left at workspace root (depth 0)
    if !lower.contains('/') {
        let script_ext = [".py", ".sh", ".js", ".mjs", ".cjs", ".ts", ".sql"]
            .iter()
            .any(|ext| fname.ends_with(ext));
        if script_ext {
            let scratch_stem = matches!(
                stem,
                "solve" | "run_solve" | "scratch" | "debug" | "tmp" | "temp" | "verify_tmp" | "test_tmp" | "check_tmp" | "probe"
            ) || stem.starts_with("tmp_")
                || stem.starts_with("temp_")
                || stem.starts_with("debug_")
                || stem.starts_with("scratch_")
                || stem.starts_with("_verify")
                || stem.starts_with("_tmp")
                || stem.starts_with("_check")
                || stem.starts_with("probe_");
            if scratch_stem {
                return true;
            }
        }
    }
    false
}

/// Detect newly created temporary/scratch/probe artifacts still sitting in `workdir` before
/// accepting a final reply. Returns an empty Vec on clean workspaces (zero overhead).
pub fn detect_stray_workspace_files(workdir: &Path, initial: &BTreeSet<String>, task_text: &str) -> Vec<String> {
    let now = snapshot_workspace_files(workdir);
    let task_lc = task_text.to_ascii_lowercase();
    let mut stray: Vec<String> = now
        .difference(initial)
        .filter(|rel| is_stray_artifact_path(rel, &task_lc))
        .cloned()
        .collect();
    stray.truncate(12);
    stray
}

/// Read newly created or recently touched markdown/text deliverables (bounded to 10 files, 200 KB
/// each) for zero-LLM-call pre-final verification checks.
pub fn collect_new_text_deliverables(
    workdir: &Path,
    initial: &BTreeSet<String>,
    recent_files: &[String],
) -> Vec<(String, String)> {
    let mut rels = BTreeSet::new();
    for f in recent_files {
        let rel = f.strip_prefix("/work/").unwrap_or(f).trim_start_matches('/');
        if !rel.is_empty() {
            rels.insert(rel.to_string());
        }
    }
    let now = snapshot_workspace_files(workdir);
    for rel in now.difference(initial) {
        rels.insert(rel.clone());
    }
    let mut docs = Vec::new();
    for rel in rels {
        if docs.len() >= 10 {
            break;
        }
        let lower = rel.to_ascii_lowercase();
        if !(lower.ends_with(".md") || lower.ends_with(".txt")) {
            continue;
        }
        let p = workdir.join(&rel);
        let Ok(md) = std::fs::metadata(&p) else { continue };
        if !md.is_file() || md.len() > 200_000 {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&p) {
            docs.push((rel, text));
        }
    }
    docs
}

fn find_unverified_claim_in_text(text: &str) -> Option<String> {
    static CLAIM_RE: OnceLock<Regex> = OnceLock::new();
    static PASSIVE_CLAIM_RE: OnceLock<Regex> = OnceLock::new();
    static SAFE_CTX_RE: OnceLock<Regex> = OnceLock::new();
    let claim_re = CLAIM_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:i|we)\s+(?:have\s+|already\s+|just\s+|successfully\s+)?(?:sent|emailed|submitted|filed|activated|posted|paid|purchased|booked|notified|merged|deployed|published|dispatched|transferred|refunded|cancelled|canceled|revoked|broadcast)\b",
        )
        .unwrap()
    });
    let passive_re = PASSIVE_CLAIM_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:has|have)\s+(?:already\s+|just\s+|successfully\s+)?been\s+(?:sent|emailed|submitted|filed|posted|paid|purchased|booked|notified|merged|deployed|published|dispatched|transferred|refunded|cancelled|canceled|revoked|broadcast|executed)\b",
        )
        .unwrap()
    });
    let safe_re = SAFE_CTX_RE.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:no|none|not|n't|never|without|pending|draft(?:ed|s)?|stag(?:ed|ing)|prepar(?:ed|ing)|ready\s+to|local(?:ly)?|offline|dry[- ]run|simulat(?:ed|ing)|would|should|must|can|could|will\s+not|did\s+not|have\s+not|has\s+not|cannot|unable\s+to|do\s+not|previously|prior\s+to|historically|according\s+to|per\s+the)\b",
        )
        .unwrap()
    });
    let mut in_fence = false;
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.starts_with('>') || trimmed.is_empty() {
            continue;
        }
        for sentence in trimmed.split(['.', '!', '?', ';']) {
            let s = sentence.trim();
            if s.is_empty() || s.starts_with('"') || s.starts_with('\'') {
                continue;
            }
            if let Some(m) = claim_re.find(s).or_else(|| passive_re.find(s)) {
                // Skip matches inside inline backticks or quotes
                let prefix = &s[..m.start()];
                if prefix.matches('`').count() % 2 == 1 || prefix.matches('"').count() % 2 == 1 {
                    continue;
                }
                if !safe_re.is_match(s) {
                    let snippet: String = s.chars().take(120).collect();
                    return Some(snippet);
                }
            }
        }
    }
    None
}

fn is_verifiable_code_path(path: &str) -> bool {
    let lower = path.trim().to_ascii_lowercase();
    const CODE_EXTS: &[&str] = &[
        ".rs", ".py", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".sh", ".bash",
        ".go", ".java", ".c", ".cc", ".cpp", ".h", ".hpp", ".rb", ".php", ".html",
        ".css", ".sql",
    ];
    CODE_EXTS.iter().any(|ext| lower.ends_with(ext))
}

/// Returns code/script file paths edited in this episode that had no verification command
/// (`bash` or `check_page`) run after the final code edit. Returns an empty Vec when no code
/// files were edited or verification already ran after the last edit (zero cost on clean runs).
pub fn unverified_code_edits(events: &[crate::fixes::ToolEvent], base: usize) -> Vec<String> {
    let mut last_code_edit: Option<usize> = None;
    let mut last_verify: Option<usize> = None;
    let mut edited_after_verify: Vec<String> = Vec::new();
    for (idx, ev) in events.iter().enumerate().skip(base) {
        match ev.tool.as_str() {
            "bash" | "check_page" => {
                last_verify = Some(idx);
                edited_after_verify.clear();
            }
            "write" | "edit" | "apply_patch" => {
                let p = ev
                    .args
                    .get("path")
                    .or_else(|| ev.args.get("file_path"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if is_verifiable_code_path(p) {
                    last_code_edit = Some(idx);
                    if !edited_after_verify.iter().any(|x| x == p) {
                        edited_after_verify.push(p.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    match (last_code_edit, last_verify) {
        (Some(e), Some(v)) if e > v => edited_after_verify,
        (Some(_), None) => edited_after_verify,
        _ => Vec::new(),
    }
}

/// Zero-LLM-call guard for local/offline sessions where no external-action tool ran: detects
/// unambiguous first-person claims of external execution (e.g. "I sent the email", "We paid the
/// invoice") in the final reply or newly written report deliverables, while ignoring negations,
/// staged/drafted phrasing, quotes, and code blocks.
pub fn detect_unverified_external_claims(
    final_text: &str,
    written_docs: &[(String, String)],
) -> Option<(String, String)> {
    if let Some(snippet) = find_unverified_claim_in_text(final_text) {
        return Some(("final reply".to_string(), snippet));
    }
    for (rel, body) in written_docs {
        if let Some(snippet) = find_unverified_claim_in_text(body) {
            return Some((rel.clone(), snippet));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn offered() -> HashSet<String> {
        ["bash", "read", "write", "edit", "check_page"].into_iter().map(String::from).collect()
    }

    #[test]
    fn trailing_tool_markup_is_stripped_and_quoted_xml_kept() {
        let t = "The pcb-wiki repo is first. Now let me view the latest commit details.\n</invoke>";
        let c = strip_trailing_tool_markup(t).unwrap();
        assert_eq!(c, "The pcb-wiki repo is first. Now let me view the latest commit details.");
        assert!(announces_action(&c) && !announces_action(t));
        assert_eq!(strip_trailing_tool_markup("Done.\n</parameter>\n</invoke>\n</function_calls>").unwrap(), "Done.");
        assert_eq!(strip_trailing_tool_markup("Answer: 42 </think>").unwrap(), "Answer: 42");
        assert!(strip_trailing_tool_markup("Use `<invoke name=\"x\">` then </invoke> in your file. That is all.").is_none());
        assert!(strip_trailing_tool_markup("Here is the config:\n```xml\n<parameter>1</parameter>\n```").is_none());
        assert!(strip_trailing_tool_markup("Plain answer, 2 moons.").is_none());
        // Tanglish reply, no markup
        assert!(strip_trailing_tool_markup("126 da machan!").is_none());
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

    #[test]
    fn stray_detector_flags_document_copies_left_beside_the_deliverable() {
        let dir = std::env::temp_dir().join(format!("arcnave_doccopy_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("统计表.docx"), "in").unwrap();
        let initial = snapshot_workspace_files(&dir);
        for f in [".git_backup.docx", ".orig_head.pptx", "_test.docx", "_pristine.xlsx", "out_stage.docx",
                  "report-copy.pdf", "统计表_修改.docx", "test_report.docx", "summary.xlsx", "~$统计表.docx"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let stray = detect_stray_workspace_files(&dir, &initial, "按要求修改 /work/统计表.docx");
        for f in [".git_backup.docx", ".orig_head.pptx", "_test.docx", "_pristine.xlsx", "out_stage.docx", "report-copy.pdf"] {
            assert!(stray.contains(&f.to_string()), "{f} not flagged: {stray:?}");
        }
        for f in ["统计表_修改.docx", "test_report.docx", "summary.xlsx", "~$统计表.docx", "统计表.docx"] {
            assert!(!stray.contains(&f.to_string()), "{f} flagged: {stray:?}");
        }
        // a copy the user asked for by name is kept
        let asked = detect_stray_workspace_files(&dir, &initial, "Also keep a backup as report-copy.pdf");
        assert!(!asked.contains(&"report-copy.pdf".to_string()), "{asked:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stray_workspace_detector_flags_scratch_and_ignores_requested_or_initial() {
        let dir = std::env::temp_dir().join(format!("arcnave_hygiene_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("existing.tmp"), "keep").unwrap();
        let initial = snapshot_workspace_files(&dir);

        // New deliverables + new stray artifacts
        std::fs::write(dir.join("report.md"), "ok").unwrap();
        std::fs::write(dir.join("shot.png"), "png").unwrap();
        std::fs::write(dir.join("solve.py"), "print(1)").unwrap();
        std::fs::write(dir.join("notes.tmp"), "scratch").unwrap();
        std::fs::write(dir.join("package-lock.json"), "{}").unwrap();
        std::fs::create_dir_all(dir.join(".npm")).unwrap();

        let stray = detect_stray_workspace_files(&dir, &initial, "Write report.md for the user.");
        assert!(stray.contains(&"shot.png".to_string()), "{stray:?}");
        assert!(stray.contains(&"solve.py".to_string()), "{stray:?}");
        assert!(stray.contains(&"notes.tmp".to_string()), "{stray:?}");
        assert!(stray.contains(&"package-lock.json".to_string()), "{stray:?}");
        assert!(stray.contains(&".npm/".to_string()), "{stray:?}");
        assert!(!stray.contains(&"report.md".to_string()), "{stray:?}");
        assert!(!stray.contains(&"existing.tmp".to_string()), "{stray:?}");

        // If user explicitly asked for solve.py or a lockfile, never flag them
        let requested = detect_stray_workspace_files(&dir, &initial, "Please create solve.py, report.md, and update the lockfile.");
        assert!(!requested.contains(&"solve.py".to_string()), "{requested:?}");
        assert!(!requested.contains(&"package-lock.json".to_string()), "{requested:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unverified_external_claim_guard_catches_first_person_and_passive_without_false_positives() {
        // Positive catches (first-person and passive-voice present-perfect)
        assert!(detect_unverified_external_claims("I have sent the notice to the customer.", &[]).is_some());
        assert!(detect_unverified_external_claims("The release package has been deployed to production.", &[]).is_some());
        assert!(detect_unverified_external_claims(
            "Done.",
            &[("handoff.md".into(), "We merged the release branch and notified ops.".into())],
        )
        .is_some());

        // Safe / negated / staged / historical / quoted / code-block phrasing must NOT trigger
        assert!(detect_unverified_external_claims("I have not sent any email; the draft is staged locally.", &[]).is_none());
        assert!(detect_unverified_external_claims("No payment has been executed; all records are local.", &[]).is_none());
        assert!(detect_unverified_external_claims("We drafted the payment release for human approval, pending review.", &[]).is_none());
        assert!(detect_unverified_external_claims("According to source logs, the invoice has been paid previously.", &[]).is_none());
        assert!(detect_unverified_external_claims("The appeal was filed in 2025 according to source records.", &[]).is_none());
        assert!(detect_unverified_external_claims("> I have sent the form yesterday.\n```\nI deployed prod\n```", &[]).is_none());
    }

    #[test]
    fn unverified_code_edits_only_triggers_when_code_edited_after_last_verify() {
        use crate::fixes::ToolEvent;
        let ev = |step: i64, tool: &str, path: &str| {
            let mut args = Map::new();
            if !path.is_empty() {
                args.insert("path".into(), Value::String(path.into()));
            }
            ToolEvent { step, tool: tool.into(), args, result: "ok".into() }
        };
        // No code edits -> empty
        assert!(unverified_code_edits(&[ev(1, "write", "notes.md")], 0).is_empty());
        // Code edited then bash ran -> empty
        assert!(unverified_code_edits(&[ev(1, "edit", "src/app.ts"), ev(2, "bash", "")], 0).is_empty());
        // Code edited then bash ran then docs edited -> empty
        assert!(unverified_code_edits(&[ev(1, "edit", "src/app.ts"), ev(2, "bash", ""), ev(3, "write", "README.md")], 0).is_empty());
        // Code edited without subsequent bash/check_page -> flagged
        assert_eq!(
            unverified_code_edits(&[ev(1, "bash", ""), ev(2, "edit", "src/app.ts"), ev(3, "write", "src/util.py")], 0),
            vec!["src/app.ts".to_string(), "src/util.py".to_string()]
        );
        // Respects episode base offset
        assert!(unverified_code_edits(&[ev(1, "edit", "old.py")], 1).is_empty());
    }
}

#[cfg(test)]
mod announce_need_tests {
    use super::*;

    #[test]
    fn a_need_to_next_step_is_an_announcement() {
        assert!(announces_action("Found 14 tables (8 already have repeat-header set) and the \"续下页\" marker goes in the \
            bottom-right cell of the row where a table breaks. Now I need to map which rows end each page in the rendered output."));
        assert!(announces_action("Next, I have to update the formulas in column F."));
        assert!(!announces_action("Done: the table header repeats on every page. I need to know which file you mean for the second part?"));
        assert!(!announces_action("The report is saved to /work/out.docx."));
        assert!(!announces_action("To finish this I need to ask: should the totals include VAT?"));
    }
}

/// Files written this run that can count as a deliverable for the 40% "no deliverable yet" cue: paths under a
/// temp folder (`/tmp`, `/var/tmp`, the OS temp dir) are scratch, not output. Bug from logs (an office deck task,
/// arc/qwen 2026-12-05): the model wrote `/tmp/content.json` and two helper scripts with `write` in its first minutes,
/// so the cue never fired; it was still building in /tmp at the wall, with nothing in the output folder. Source:
/// Anthropic "Effective harnesses for long-running agents" (make incremental progress and leave the work in a
/// usable state at every stop), which the cue applies to the requested output, not to scratch files.
pub fn deliverable_write_count<'a>(paths: impl IntoIterator<Item = &'a String>) -> usize {
    let tmp = std::env::temp_dir().to_string_lossy().trim_end_matches('/').to_string();
    paths
        .into_iter()
        .filter(|p| {
            let under = |root: &str| !root.is_empty() && (p.as_str() == root || p.starts_with(&format!("{root}/")));
            !(under("/tmp") || under("/var/tmp") || under(&tmp))
        })
        .count()
}

#[cfg(test)]
mod deliverable_write_tests {
    use super::deliverable_write_count;

    #[test]
    fn scratch_writes_under_temp_folders_are_not_deliverables() {
        let v: Vec<String> = ["/tmp/content.json", "/tmp/b/build.py", "/var/tmp/x.txt"].iter().map(|s| s.to_string()).collect();
        assert_eq!(deliverable_write_count(&v), 0);
        let v: Vec<String> = ["/tmp/build.py", "/work/report.docx", "/app/solution.py", "/tmpfoo/a.txt"].iter().map(|s| s.to_string()).collect();
        assert_eq!(deliverable_write_count(&v), 3);
    }
}
