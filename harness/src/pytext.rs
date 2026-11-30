//! The Python harness's prompt and note strings, word for word (exported by tools/gen_prompts.py into
//! src/py_prompts.json), so the Rust port sends the model exactly the texts the working harness sends.

use std::collections::HashMap;
use std::sync::OnceLock;

fn all() -> &'static HashMap<String, String> {
    static M: OnceLock<HashMap<String, String>> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(include_str!("py_prompts.json")).expect("py_prompts.json"))
}

/// The tools Claude Code has no counterpart for (fixes.claude_tools_only drops them from what the model is offered).
/// Claude reads PDF pages and images with Read itself (our read does the same with scan_route: image), tests pages
/// with Playwright through the webapp-testing skill, and asks for approval through its permission system.
pub const ARCNAVE_ONLY_TOOLS: [&str; 7] = ["view_pages", "transcribe_pages", "check_page", "make_picture", "render_animation",
    "wide_research", "confirm_action"];

/// With fixes.claude_tools_only: harness texts (system prompt, upload notices, harness notes, tool descriptions) with the
/// removed tools' names reworded to what is still there. `read(path, pages=[N])` shows a PDF page or an image.
pub fn cto_text(s: &str) -> String {
    cto_text_for(s, false)
}

/// fixes.page_check (2026-11-29, owner: "rendum pani"): check_page is offered again beside Claude Code's set, for a
/// page the chat wrote, so harness texts keep its name. Six test scenes written without a look had faults one look
/// shows (a tree trunk in front of the subject three times, a subject too small, pages too dark to read), and chat
/// t_588986c114 spent 96 tool calls on its own Playwright in bash. Source: the artifact page contract (look at most
/// once where a preview tool is offered, fix once, no loops; code.claude.com/docs/en/artifacts, CC v2.1.328) and the
/// frontend-design skill ("taking screenshots to review if your environment supports it").
pub fn page_check_on(s: &crate::config::Settings) -> bool {
    s.fixes.claude_tools_only && s.fixes.page_check && !s.browser.python.is_empty()
}

/// What replaces the system prompt's check_page sentence when the tool is offered: the same page rules the reworded
/// sentence carries when it is not, with the one look. It does not say "no browser is installed in the sandbox" (the
/// webapp-testing skill installs one) and stays conditional, since a chat's switches can still hide the tool.
const PAGE_CHECK_RULE: &str = "in the app and in check_page even with Web off. A web page you write runs in the app's \
    page panel, not in the sandbox, and check_page opens it in a real headless Chromium outside the sandbox. Load the \
    page-design skill before writing a page. After you write a page, when check_page is in your tools, look at the \
    page with check_page at most once, make one pass of fixes for what it shows, and stop. Do not test that page in \
    bash: the sandbox cannot load the CDNs the panel loads, and a check there shows false errors. Do not say the page \
    works unless you saw it run, and do not describe the page: the user sees it in the panel.";

/// check_page's own description asks for a look after every change; with the one-look rule it says the same as the
/// rule (review 2026-11-29: the two texts in one request would send the model back after its fix pass).
const CHECK_DESC_OLD: &str = "Use it after you write or change a web page, and before you say the page works;";
const CHECK_DESC_ONCE: &str = "Use it once after you write a web page, then make one pass of fixes for what it shows \
    and do not look again unless the user reports something visibly broken;";

/// cto_text, keeping check_page's name where the tool is offered (page_check_on).
pub fn cto_text_for(s: &str, keep_check_page: bool) -> String {
    if !ARCNAVE_ONLY_TOOLS.iter().any(|t| s.contains(t)) && !s.contains("todo_write") {
        return s.to_string();
    }
    static RULES: OnceLock<Vec<(regex::Regex, &'static str)>> = OnceLock::new();
    let rules = RULES.get_or_init(|| {
        let r = |p: &str| regex::Regex::new(p).unwrap();
        vec![
            // the system prompt's places
            (r(r"in\s+the\s+app\s+and\s+in\s+check_page\s+even\s+with\s+Web\s+off\.\s+No\s+browser\s+is\s+installed\s+inside\s+the\s+sandbox;\s+when\s+check_page\s+is\s+in\s+your\s+tools,\s+it\s+opens\s+a\s+/work\s+page\s+in\s+a\s+real\s+headless\s+Chromium\s+outside\s+the\s+sandbox,\s+so\s+test\s+web\s+pages\s+with\s+check_page,\s+not\s+by\s+looking\s+for\s+a\s+browser\s+in\s+bash\."),
             // 2026-11-29: was "load the webapp-testing skill and run a Playwright script in bash"; chat t_184efc2ca9 did
             // that for a three.js page and spent 4 steps on CORS errors (the sandbox cannot reach the CDN the panel
             // loads). Claude's artifact page contract: look at most once where a preview tool is offered, fix once,
             // no loops; never claim a page works without seeing it (code.claude.com/docs/en/artifacts, CC v2.1.328).
             "in the app's page panel even with Web off. A web page you write runs in that panel, not in the sandbox, so do not test it in bash: the sandbox cannot load the CDNs the panel loads, and a check there shows false errors. Load the page-design skill before writing a page; if the page throws in the panel, the error comes with the user's next message. Do not say the page works unless you saw it run, and do not describe the page: the user sees it in the panel."),
            // parity p13 (2026-11-28): the model asked with ask_user, then the permission prompt asked again. Claude Code
            // asks once, through the tool permission prompt, and an approval already in the user's request is consent.
            (r(r"needs\s+confirm_action\s+first;"), "needs the user's yes first. A user message that asks for that exact \
             action is their yes: make the call, and the application shows its own permission prompt; do not ask again \
             with ask_user. Ask with ask_user, and wait, only when the action goes beyond what they asked;"),
            // Web notes and the environment line
            (r(r", and check_page pages can load only files from /work, so a page that loads scripts or fonts from a CDN shows blocked requests there"), ""),
            (r(r", and check_page pages can load any site"), ""),
            (r(r", and for a web page that loads scripts or fonts from a CDN, let check_page load them: its browser can open any site"), ""),
            (r(r"\s+When check_page is in your tools, it opens a page from the folder in a real headless Chromium\."), ""),
            // view_pages -> read with pages
            (r(r"view_pages\(path=([^)]*)\) or read\(path=[^)]*\)"), "read(path=$1)"),
            (r(r"view_pages\(path="), "read(path="),
            (r(r"view_pages or read\("), "read("),
            (r(r"with read or view_pages; use view_pages only to zoom into a region of (it|a page)"), "with read; for small print crop the region with python in bash and read the crop"),
            (r(r"with view_pages or read; use view_pages only to zoom into a region of (it|a page)"), "with read; for small print crop the region with python in bash and read the crop"),
            (r(r"view a smaller part of it with view_pages \(region and zoom\)"), "crop a smaller part of it with python in bash and read the crop"),
            (r(r"after view_pages \(or read of an image\)"), "after read of a PDF page or an image"),
            (r(r"view that region again cropped or zoomed"), "crop that region with python in bash and read the crop"),
            (r(r"\(read, grep, glob, view_pages \.\.\.\)"), "(read, grep, glob ...)"),
            (r(r"read, grep, glob and view_pages"), "read, grep and glob"),
            (r(r"\(for view_pages\)"), "(for read with pages=[N])"),
            (r(r"with\s+view_pages"), "as an image with read(path, pages=[N])"),
            (r(r"view_pages"), "read(path, pages=[N])"),
            (r(r"the OCR text of transcribe_pages"), "the page text"),
            (r(r"transcribe_pages could not read"), "The page text could not give"),
            (r(r"check_page"), "a Playwright script (webapp-testing skill)"),
            // todo_write -> the Task tools (Claude Code gives the four Task tools where a task list is offered)
            (r(r"your first tool call is todo_write with the steps \(at most 5, the first\s+in_progress\)"),
             "your first tool calls are TaskCreate, one per step (at most 5), then TaskUpdate to set the first in_progress"),
            (r(r"make your first tool call todo_write with these steps \(the first one in_progress\), and update it"),
             "make your first tool calls TaskCreate with these steps, one per step (then TaskUpdate to set the first one in_progress), and update them"),
            (r(r"mark it done with todo_write"), "mark it completed with TaskUpdate"),
            (r(r"update the list with todo_write now"), "update it with TaskUpdate now"),
            (r(r"create the list with todo_write now"), "create the tasks with TaskCreate now (one call per step)"),
            (r(r"todo_write"), "TaskCreate / TaskUpdate"),
        ]
    });
    let mut out = s.to_string();
    for (i, (re, to)) in rules.iter().enumerate() {
        // the rules whose pattern names check_page reword it away; with the tool offered they do not run, and the
        // first one (the system prompt's sentence) keeps the sentence and adds the page rules after it
        let names_check = re.as_str().contains("check_page");
        if keep_check_page && names_check && i != 0 {
            continue;
        }
        if re.is_match(&out) {
            let to = if keep_check_page && names_check { PAGE_CHECK_RULE } else { *to };
            out = re.replace_all(&out, to).into_owned();
        }
    }
    if keep_check_page && out.contains(CHECK_DESC_OLD) {
        out = out.replace(CHECK_DESC_OLD, CHECK_DESC_ONCE);
    }
    out
}

/// "module.NAME", e.g. "prompts.PICTURE_SYSTEM". Panics on a name that was not exported (a programming error).
pub fn py(name: &str) -> &'static str {
    all().get(name).map(|s| s.as_str()).unwrap_or_else(|| panic!("no Python string {name} in py_prompts.json"))
}

/// `name`, or with the 2026-11-17 budget / context fixes on its changed text "bcf:<name>" when there is one
/// (the plain names stay word for word Python's, for the parity tests).
pub fn py_fx(name: &str, fixes_on: bool) -> &'static str {
    if fixes_on {
        if let Some(s) = all().get(&format!("bcf:{name}")) {
            return s.as_str();
        }
    }
    py(name)
}

/// A value for `pyfmt`.
#[derive(Debug, Clone)]
pub enum Arg {
    S(String),
    I(i64),
    F(f64),
}

impl From<&str> for Arg {
    fn from(s: &str) -> Self {
        Arg::S(s.into())
    }
}
impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::S(s)
    }
}
impl From<i64> for Arg {
    fn from(n: i64) -> Self {
        Arg::I(n)
    }
}
impl From<usize> for Arg {
    fn from(n: usize) -> Self {
        Arg::I(n as i64)
    }
}
impl From<f64> for Arg {
    fn from(f: f64) -> Self {
        Arg::F(f)
    }
}

fn thousands(digits: &str) -> String {
    let (sign, d) = digits.strip_prefix('-').map(|d| ("-", d)).unwrap_or(("", digits));
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

fn spec(a: &Arg, conv: &str, spec: &str) -> String {
    if conv == "r" {
        return match a {
            Arg::S(s) => crate::pystr::repr(s),
            Arg::I(n) => n.to_string(),
            Arg::F(f) => format!("{f:?}"),
        };
    }
    let prec = spec.split_once('.').and_then(|(_, p)| p.trim_end_matches('f').parse::<usize>().ok());
    match (a, spec) {
        (Arg::S(s), _) => s.clone(),
        (Arg::I(n), ",") => thousands(&n.to_string()),
        (Arg::F(f), ",") => thousands(&format!("{}", f.round() as i64)),
        (Arg::I(n), s) if s.ends_with('d') && s.starts_with('0') => {
            format!("{n:0w$}", w = s[1..s.len() - 1].parse().unwrap_or(0))
        }
        (Arg::I(n), _) if prec.is_some() => format!("{:.p$}", *n as f64, p = prec.unwrap()),
        (Arg::F(f), _) if prec.is_some() => format!("{f:.p$}", p = prec.unwrap()),
        (Arg::I(n), _) => n.to_string(),
        (Arg::F(f), _) => crate::llm::py_dumps(&serde_json::json!(f)),
    }
}

/// Python's str.format with named fields: `{name}`, `{name!r}`, `{name:,}`, `{name:.1f}`, `{name:03d}`, `{{` / `}}`.
/// A field with no value is left as it is.
pub fn pyfmt(template: &str, args: &[(&str, Arg)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut it = template.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            '{' if it.peek().map(|p| p.1) == Some('{') => {
                it.next();
                out.push('{');
            }
            '}' if it.peek().map(|p| p.1) == Some('}') => {
                it.next();
                out.push('}');
            }
            '{' => {
                let Some(end) = template[i + 1..].find('}') else {
                    out.push(c);
                    continue;
                };
                let field = &template[i + 1..i + 1 + end];
                let (name_conv, sp) = field.split_once(':').unwrap_or((field, ""));
                let (name, conv) = name_conv.split_once('!').unwrap_or((name_conv, ""));
                match args.iter().find(|(k, _)| *k == name) {
                    Some((_, a)) => {
                        out.push_str(&spec(a, conv, sp));
                        while it.peek().is_some_and(|p| p.0 <= i + 1 + end) {
                            it.next();
                        }
                    }
                    None => out.push(c),
                }
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pyfmt_like_python() {
        assert_eq!(pyfmt("{n:,} tokens", &[("n", 32000i64.into())]), "32,000 tokens");
        assert_eq!(pyfmt("{w:.1f}s {x!r} {{lit}} {i:03d}", &[("w", 2.25f64.into()), ("x", "a'b".into()), ("i", 7i64.into())]),
                   "2.2s \"a'b\" {lit} 007");
        assert_eq!(pyfmt("{missing} {a}", &[("a", "ok".into())]), "{missing} ok");
        assert_eq!(pyfmt("{n:,}", &[("n", (-1234567i64).into())]), "-1,234,567");
    }

    /// 2026-11-17 (chat t_f4f8ea6a6b: the whole answer stayed in the model's thinking, the reply held only follow-up
    /// questions, and it claimed "all match" for figures it had inferred). With the fixes on the system prompt says
    /// the user cannot see thinking (claude-api skill model-migration "Communicating with the user"; BUILD-36-15) and
    /// that claims of work done are checked against tool results (BUILD-36-22); Python's text stays as it was.
    #[test]
    fn system_prompt_thinking_and_claims_lines_only_with_fixes_on() {
        let (on, off) = (py_fx("prompts.SYSTEM", true), py_fx("prompts.SYSTEM", false));
        let section = |s: &'static str, tag: &str| -> &'static str {
            let (a, b) = (s.find(&format!("<{tag}>")).unwrap(), s.find(&format!("</{tag}>")).unwrap());
            &s[a..b]
        };
        let thinking = "The user cannot see your thinking.";
        let claims = "Before you say that something is done, matches or was checked, find the tool result";
        assert!(section(on, "final_answer").contains(thinking));
        assert!(section(on, "grounding").contains(claims));
        assert!(!off.contains(thinking) && !off.contains(claims));
        assert_eq!(off, py("prompts.SYSTEM"));
    }

    /// fixes.claude_tools_only: no harness text names a removed tool, and the reworded places say what to use instead.
    #[test]
    fn claude_tools_only_texts_name_no_removed_tool() {
        for k in ["prompts.IMAGES_LINE", "prompts.PARALLEL_TOOLS_RULE", "subagents.SUBAGENT_PROMPTS[checker]", "api.WEB_OFF_NOTE",
                  "api.WEB_ON_NOTE", "api.WEB_ON_NOTE_WSL", "prompts.PYTHON_LINE_WSL", "fixes.SCAN_CLAIM_NOTE", "fixes.SCAN_UNSEEN_NOTE",
                  "orchestrator.IMAGE_REFUSED_FMT"] {
            let t = cto_text(py(k));
            for n in ARCNAVE_ONLY_TOOLS {
                assert!(!t.contains(n), "{k} still names {n}: {t}");
            }
        }
        let sys = cto_text(py_fx("prompts.SYSTEM", true));
        for n in ARCNAVE_ONLY_TOOLS {
            assert!(!sys.contains(n), "the system prompt still names {n}");
        }
        assert!(sys.contains("so do not test it in bash") && sys.contains("Load the page-design skill before writing a page"));
        // the rewritten main-chat prompt (fixes.system_rewrite) gets the same line
        let rw = cto_text(crate::prompts_rw::SYSTEM);
        assert!(rw.contains("so do not test it in bash") && !rw.contains("check_page"), "prompts_rw still sends pages to bash");
        assert!(sys.contains("is their yes: make the call") && sys.contains("do not ask again with ask_user"));
        assert!(sys.contains("as an image with read(path, pages=[N]) instead of guessing"));
        // an upload notice: one way to look at a page, not the same call twice
        let n = cto_text("Look at them as images with view_pages(path=/work/docs/ab/x.pdf, pages=[N]) or read(path=/work/docs/ab/x.pdf, pages=[N]); you see");
        assert_eq!(n, "Look at them as images with read(path=/work/docs/ab/x.pdf, pages=[N]); you see");
        // text with none of the names comes back unchanged
        assert_eq!(cto_text("plain text"), "plain text");
        // fixes.page_check: check_page is offered again and keeps its name; the other removed tools stay reworded
        let kept = cto_text_for(crate::prompts_rw::SYSTEM, true);
        assert!(kept.contains("and a 3D page works\n  in the app and in check_page even with Web off. A web page you write runs"), "{kept}");
        assert!(kept.contains("when check_page is in your tools, look at the page with check_page at most once"));
        assert!(!kept.contains("No browser is installed inside the sandbox") && !kept.contains("so do not test it in bash"));
        assert!(!kept.contains("view_pages") && !kept.contains("a Playwright script"), "only check_page is kept");
        assert_eq!(cto_text_for("[check_page] /work/a.html; use view_pages for those", true),
                   "[check_page] /work/a.html; use read(path, pages=[N]) for those");
        // the Web notes keep their check_page clause with the tool offered, and lose it without
        for (k, clause) in [("api.WEB_ON_NOTE", ", and check_page pages can load any site"),
                            ("api.WEB_ON_NOTE_WSL", "let check_page load them: its browser can open any site"),
                            ("api.WEB_OFF_NOTE", "check_page pages can load only files from /work")] {
            assert!(py(k).contains(clause), "{k} lost its check_page clause");
            assert_eq!(cto_text_for(py(k), true), py(k), "{k} must stay as it is with check_page offered");
            assert!(!cto_text_for(py(k), false).contains("check_page"), "{k} still names check_page without it");
        }
        // check_page's description: one look, like the rule (it names view_pages, so it reaches the rules)
        let d = cto_text_for(&format!("{CHECK_DESC_OLD} a page that throws. It does not read PDFs; use view_pages for those."), true);
        assert!(d.starts_with("Use it once after you write a web page") && !d.contains("or change a web page") && !d.contains("view_pages"), "{d}");
        let reg = crate::subagents::registry_with_subagents();
        assert!(reg.get("check_page").unwrap().description.contains(CHECK_DESC_OLD), "check_page's description changed: update CHECK_DESC_OLD");
        let mut pc = crate::config::Settings::default();
        pc.fixes.claude_tools_only = true;
        pc.fixes.page_check = true;
        pc.browser.python = String::new();
        assert!(!page_check_on(&pc) && !crate::api::agent_tools(&pc).iter().any(|t| t == "check_page"), "no browser, no check_page");
        pc.browser.python = "python".into();
        assert!(page_check_on(&pc) && crate::api::agent_tools(&pc).iter().any(|t| t == "check_page"));
        assert!(crate::subagents::registry_with_subagents().get("check_page").is_some());
        pc.fixes.claude_tools_only = false;
        assert!(!page_check_on(&pc), "page_check only matters with claude_tools_only");
        let s = crate::config::Settings::default();
        assert_eq!(crate::api::agent_tools(&s).len(), crate::api::AGENT_TOOLS.len());
        let mut on = crate::config::Settings::default();
        on.fixes.claude_tools_only = true;
        let got = crate::api::agent_tools(&on);
        assert_eq!(got.len(), crate::tools::claude::CLAUDE_AGENT_TOOLS.len());
        for n in ARCNAVE_ONLY_TOOLS.iter().chain(["todo_write"].iter()) {
            assert!(!got.iter().any(|t| t == n), "{n} is still offered");
        }
        for n in ["bash", "read", "TaskCreate", "TaskUpdate", "Monitor", "NotebookEdit", "PowerShell", "ExitPlanMode", "SendMessage", "tool_search"] {
            assert!(got.iter().any(|t| t == n), "{n} is not offered");
        }
        // every offered name is a registered tool, and every deferred one is offered
        let reg = crate::subagents::registry_with_subagents();
        for n in &got {
            assert!(reg.get(n).is_some(), "{n} is not a registered tool");
        }
        for (n, _) in crate::tools::claude::CLAUDE_DEFERRED {
            assert!(got.iter().any(|t| t == n), "deferred {n} is not offered");
        }
        let sys = cto_text(py_fx("prompts.SYSTEM", true));
        assert!(!sys.contains("todo_write") && sys.contains("TaskCreate, one per step (at most 5), then TaskUpdate"));

    }
}
