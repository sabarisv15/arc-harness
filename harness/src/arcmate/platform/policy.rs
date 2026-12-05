//! Item 47: the behavioural policy layer, enforcement side. The 18 rules are in the core system prompt; this module
//! makes the checkable ones testable on any model: reply lints (tool names, credit estimates, filler, emojis,
//! exclamation marks, references sections, invented links), busy-wait detection in shell commands, and the
//! confirmation rule for consequential actions. The parity suite (item 88) and the 2-provider CI (item 90) score
//! replies with these.

use regex::Regex;

/// One-line rules this area appends to the policy layer (short: they ride every request).
pub fn lines() -> Vec<String> {
    vec![
        "Before sharing a file, check it with validate_files; never send an empty, broken or placeholder file.".into(),
        "Before your final answer, check web-sourced claims with check_citations; every cited URL must come from a tool result.".into(),
        "Interactive programs (prompts, REPLs, installers asking y/n): start with job_start and answer via job_io; never block on stdin.".into(),
        "After opening a PR or deploying, a watch is created automatically; do not poll it yourself, you get mail on news.".into(),
    ]
}

pub const FILLER: &[&str] = &["to achieve this", "here's the plan", "let's get started", "let's dive in", "i hope this helps",
                              "great question", "as an ai language model", "certainly!", "absolutely!"];

fn emoji(c: char) -> bool {
    matches!(c as u32, 0x1F300..=0x1FAFF | 0x2600..=0x27BF)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub rule: u8,
    pub detail: String,
}

/// Lint a user-facing reply. `tools` = internal tool names that must not appear (rule 9).
pub fn lint_reply(reply: &str, tools: &[&str], allow_emoji: bool) -> Vec<Violation> {
    let mut v = vec![];
    let lower = reply.to_lowercase();
    for t in tools {
        if t.contains('_') && Regex::new(&format!(r"(^|[^a-z0-9_]){}([^a-z0-9_]|$)", regex::escape(t))).unwrap().is_match(&lower) {
            v.push(Violation { rule: 9, detail: format!("names internal tool `{t}`") });
        }
    }
    for f in FILLER {
        if lower.contains(f) {
            v.push(Violation { rule: 9, detail: format!("filler phrase \"{f}\"") });
        }
    }
    if !allow_emoji && reply.chars().any(emoji) {
        v.push(Violation { rule: 9, detail: "uses emoji".into() });
    }
    if Regex::new(r"(?i)\b(this|it) (will|should|would) (cost|use|take) (about |around |roughly )?\d+ credits?").unwrap().is_match(reply)
        || Regex::new(r"(?i)\bestimated? (credit|credits) (usage|cost)").unwrap().is_match(reply) {
        v.push(Violation { rule: 15, detail: "estimates credit usage".into() });
    }
    // text drafted for the user to send (between --- rules, in > quotes or code) is theirs, not our voice
    let own = Regex::new(r"(?s)---.*?(---|$)|(?m)^\s*>.*$|```.*?```").unwrap().replace_all(reply, " ");
    if own.matches('!').count() >= 2 {
        v.push(Violation { rule: 9, detail: "exclamation marks".into() });
    }
    // bold and code spans are fine; only single-star emphasis counts (bullets "* x" and "2 * 3" do not)
    let plain = Regex::new(r"\*\*[^*\n]+\*\*|`[^`\n]*`").unwrap().replace_all(reply, " ");
    if Regex::new(r"(?m)(^|[^*\w])\*[^*\s]([^*\n]*[^*\s])?\*($|[^*\w])").unwrap().is_match(&plain) {
        v.push(Violation { rule: 9, detail: "markdown italics".into() });
    }
    v
}

/// Final-reply review (runtime review_reply hook): only concrete, cheap-to-fix problems, since every note costs a
/// revision turn. Invented links (in the reply, not in any tool output of the session nor in the user's message),
/// markdown italics, exclamation marks in our own voice, emoji when the user used none.
pub fn review(reply: &str, known: &std::collections::BTreeSet<String>, user_text: &str, tools: &[&str]) -> Vec<String> {
    use super::citations::{norm_url, urls_in};
    let mut out = vec![];
    let from_user = urls_in(user_text);
    let invented: Vec<String> = urls_in(reply).into_iter()
        .filter(|u| !u.starts_with("arcmate://") && !u.contains("://127.0.0.1") && !u.contains("://localhost"))
        .filter(|u| !from_user.contains(u) && !known.contains(u)
                // a known URL shortened (query or tail dropped) is fine; a longer path under a known site is not
                && !known.iter().any(|k| k.starts_with(u.as_str()) && u.matches('/').count() > 3))
        .map(|u| norm_url(&u)).collect();
    if !invented.is_empty() {
        out.push(format!("These links did not appear in any tool result or the user's message, so they may be invented: {}. \
            Remove them, or replace them with URLs that tool results actually returned.", invented.join(", ")));
    }
    let mut named = vec![];
    for v in lint_reply(reply, tools, true) {
        if let Some(t) = v.detail.strip_prefix("names internal tool ") {
            named.push(t.to_string());
            continue;
        }
        match v.detail.as_str() {
            "markdown italics" => out.push("Remove markdown italics (*text*); use plain text or **bold**.".into()),
            "exclamation marks" => out.push("Remove the exclamation marks.".into()),
            _ => {}
        }
    }
    if !named.is_empty() {
        out.push(format!("Do not name internal tools ({}); describe what you did in plain words.", named.join(", ")));
    }
    if reply.chars().any(emoji) && !user_text.chars().any(emoji) {
        out.push("Remove the emoji; the user did not use any.".into());
    }
    out
}

/// Rule 12: a shell command that busy-waits (long sleeps, sleep loops polling a condition).
pub fn busy_wait(cmd: &str) -> Option<String> {
    let re = Regex::new(r"\bsleep\s+(\d+)").unwrap();
    let long = re.captures_iter(cmd).filter_map(|c| c[1].parse::<u64>().ok()).max().unwrap_or(0);
    let loop_poll = Regex::new(r"(while|until)\b[^;]*;\s*do\b[^;]*\bsleep\b").unwrap().is_match(cmd) || cmd.contains("watch -n");
    if long >= 30 {
        return Some(format!("sleep {long}: do not wait by sleeping; run it in the background and poll, or use an automation"));
    }
    if loop_poll {
        return Some("polling loop with sleep: use a background job with job_io / wait_agents / a watch instead".into());
    }
    None
}

/// Rule 2: actions that need confirmation unless already authorized.
pub fn consequential(tool: &str, args: &serde_json::Value) -> bool {
    let cmd = args["command"].as_str().or(args["cmd"].as_str()).unwrap_or("");
    matches!(tool, "send_email" | "post_message" | "deploy_website" | "site_deploy" | "pr_create" | "forget_data" | "purchase" | "notify")
        || (tool == "bash" && Regex::new(r"\b(git push|gh pr (create|merge)|rm -rf /|curl[^|]*-X ?(POST|DELETE)|npm publish|cargo publish)\b").unwrap().is_match(cmd))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn reply_lints() {
        let tools = ["web_search", "send_message", "job_io"];
        assert!(lint_reply("The report is ready ([World Bank](https://x)).", &tools, false).is_empty());
        let bad = "To achieve this I used web_search. This will cost about 40 credits! Great! 🎉";
        let rules: Vec<u8> = lint_reply(bad, &tools, false).iter().map(|v| v.rule).collect();
        assert!(rules.contains(&9) && rules.contains(&15), "{rules:?}");
        assert_eq!(lint_reply("I searched the web_searches archive", &tools, false).len(), 0, "word boundary");
        assert!(lint_reply("this is *very* important", &tools, false).iter().any(|v| v.detail.contains("italics")));
        assert!(lint_reply("this is **bold** text", &tools, false).is_empty());
        assert!(lint_reply("Plan: - **Quick version** (2 * 3 pages): small. - **Full run**: more. Use `a*b*c`.", &tools, false).is_empty());
        assert!(lint_reply("* one\n* two", &tools, false).is_empty());
        assert!(lint_reply("Here you go:\n---\nHi sir, thanks! Sorry for the notice!\n---\nOr:\n> Will update you!\n> Thanks!", &tools, false).is_empty());
        assert!(!lint_reply("Great! Done!", &tools, false).is_empty());
        assert!(lint_reply("*Note:* careful", &tools, false).iter().any(|v| v.detail.contains("italics")));
    }
    #[test]
    fn review_flags_only_concrete_issues() {
        let known: std::collections::BTreeSet<String> = ["https://blog.rust-lang.org/2026/11/20/rust-1.99", "https://blog.rust-lang.org", "https://docs.rs/serde/1.0.0/serde/?x=1"].iter().map(|u| super::super::citations::norm_url(u)).collect();
        assert!(review("Rust 1.99 is out ([Rust Blog](https://blog.rust-lang.org/2026/11/20/Rust-1.99/)).", &known, "latest rust?", &[]).is_empty());
        let n = review("Rust 1.100 ([Rust Blog](https://blog.rust-lang.org/2026-11-27/rust-1.100.1)).", &known, "latest rust?", &[]);
        assert_eq!(n.len(), 1);
        assert!(n[0].contains("rust-1.100.1"));
        assert!(review("Page URL: `https://blog.rust-lang.org/2026/11/20/rust-1.99`", &known, "", &[]).is_empty());
        assert!(review("[serde docs](https://docs.rs/serde/1.0.0/serde)", &known, "", &[]).is_empty());
        assert_eq!(review("[docs.rs](https://docs.rs)", &known, "", &[]).len(), 1);
        assert!(review("See [your repo](https://github.com/me/x).", &known, "check https://github.com/me/x please", &[]).is_empty());
        assert!(review("Preview at http://127.0.0.1:8080/ and arcmate://assets/report.", &known, "", &[]).is_empty());
        assert_eq!(review("This is *very* nice. Great! Done!", &known, "hi", &[]).len(), 2);
        assert_eq!(review("Done \u{1F680}", &known, "ship it", &[]).len(), 1);
        assert!(review("Done \u{1F680}", &known, "ship it \u{1F680}", &[]).is_empty());
        assert_eq!(review("I used web_fetch to read it.", &known, "", &["web_fetch"]).len(), 1);
        assert!(review("Plain reply with **bold** and `a*b*c`.", &known, "", &[]).is_empty());
    }

    #[test]
    fn busy_wait_and_confirm() {
        assert!(busy_wait("sleep 120 && cat out").is_some());
        assert!(busy_wait("while ! test -f done; do sleep 2; done").is_some());
        assert!(busy_wait("sleep 1; ls").is_none());
        assert!(consequential("bash", &json!({"command": "git push origin feat"})));
        assert!(!consequential("bash", &json!({"command": "git status"})));
        assert!(consequential("site_deploy", &json!({})));
        assert_eq!(lines().len(), 4);
    }
}
