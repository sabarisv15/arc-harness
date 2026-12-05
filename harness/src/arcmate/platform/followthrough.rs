//! Item 66: proactive follow-through. When authorized work leaves something that needs a later check, a watch is
//! created automatically, without the model having to remember: a PR the agent opened (gh / git_pr output) gets a
//! CI + review watch; a site it deployed gets a delayed health check. Detection reads tool results from the event
//! bus; the poller (mod.rs `start`) mails the agent only when there is news.

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub enum Follow {
    /// watch a PR (url)
    Pr(String),
    /// check a URL answers after a delay (url)
    Url(String),
}

/// What follow-up a finished tool call needs. Only creations count: a PR URL printed alone on a line (gh pr create)
/// or next to "created"/"opened", and a deploy result URL; URLs merely mentioned in search results do not.
pub fn detect(tool: &str, result: &str) -> Vec<Follow> {
    let mut out = vec![];
    let lower = result.to_lowercase();
    let creating = matches!(tool, "bash" | "git_pr" | "use_tool" | "exec" | "pr_create");
    if creating && !result.starts_with("[dry-run]") {
        for u in super::gitflow::pr_urls(result) {
            let alone = result.lines().any(|l| l.trim() == u);
            let said = ["created", "opened", "draft pull request", "pull request #"].iter().any(|w| lower.contains(w));
            if alone || said {
                out.push(Follow::Pr(u));
            }
        }
    }
    if (tool == "site_deploy" && lower.contains("\"url\"")) || matches!(tool, "site_deploy" | "deploy_website" | "use_tool") && (lower.contains("deployed") || lower.contains("published") || lower.contains("live at")) {
        let re = regex::Regex::new(r#"https?://[^\s)"'\]]+"#).unwrap();
        if let Some(m) = re.find(result) {
            out.push(Follow::Url(m.as_str().trim_end_matches(['.', ',']).to_string()));
        }
    }
    out.dedup();
    out
}

/// Commit hashes a raw `git commit` printed ("[main 4d8814b] msg", "[master (root-commit) 1a2b3c4] msg").
pub fn commit_shas(tool: &str, result: &str) -> Vec<String> {
    if !matches!(tool, "bash" | "exec" | "use_tool") {
        return vec![];
    }
    let re = regex::Regex::new(r"(?m)^\[[^\]\s]+(?: \(root-commit\))? ([0-9a-f]{7,40})\] ").unwrap();
    re.captures_iter(result).map(|c| c[1].to_string()).collect()
}

/// Pending one-shot nudges per agent key (session+path), filled from the event bus and drained by `nudges`.
fn pending() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<(String, String)>>> {
    static P: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Vec<(String, String)>>>> = std::sync::OnceLock::new();
    P.get_or_init(Default::default)
}
pub fn push_nudge(agent_key: &str, key: String, text: String) {
    pending().lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(agent_key.to_string()).or_default().push((key, text));
}
pub fn take_nudges(agent_key: &str) -> Vec<(String, String)> {
    pending().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(agent_key).unwrap_or_default()
}

/// Repos to look a commit up in: the workdir and its direct children that are git repos.
pub fn find_commit_message(workdir: &str, sha: &str) -> Option<String> {
    let mut dirs = vec![std::path::PathBuf::from(workdir)];
    if let Ok(rd) = std::fs::read_dir(workdir) {
        dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.join(".git").exists()));
    }
    dirs.iter().find_map(|d| {
        let o = std::process::Command::new("git").arg("-C").arg(d).args(["log", "-1", "--format=%B", sha]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
    })
}

/// A nudge when a commit lacks the required trailer.
pub fn trailer_nudge(sha: &str, msg: &str, trailer: &str) -> Option<String> {
    (!msg.lines().any(|l| l.trim() == trailer)).then(|| format!(
        "Commit {sha} is missing the required trailer. Amend it now: git commit --amend --no-edit --trailer \"{trailer}\" (or use git_commit next time)."))
}

/// From a `tool_end` bus event: (sid, tool, result)
pub fn from_event(ev: &Value) -> Option<(String, String, String)> {
    if ev["type"].as_str()? != "tool_end" {
        return None;
    }
    Some((ev["session"].as_str()?.to_string(), ev["name"].as_str().unwrap_or("").to_string(), ev["result"].as_str().unwrap_or("").to_string()))
}

/// One URL health check: (ok, summary)
pub async fn check_url(url: &str) -> (bool, String) {
    let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(20)).build();
    let Ok(c) = c else { return (false, "no http client".into()) };
    match c.get(url).send().await {
        Ok(r) => {
            let code = r.status().as_u16();
            let body = r.text().await.unwrap_or_default();
            let blank = body.trim().is_empty();
            ((200..400).contains(&code) && !blank, format!("{url} answered HTTP {code}{}", if blank { " with an empty body" } else { "" }))
        }
        Err(e) => (false, format!("{url} did not answer: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn detects_creations_only() {
        let gh = "Creating draft pull request for feat into main in o/r\n\nhttps://github.com/o/r/pull/12\n";
        assert_eq!(detect("bash", gh), vec![Follow::Pr("https://github.com/o/r/pull/12".into())]);
        assert!(detect("web_search", gh).is_empty());
        assert!(detect("bash", "see https://github.com/o/r/pull/3 for context").is_empty());
        assert!(detect("git_pr", "[dry-run] would open https://github.com/o/r/pull/1\nhttps://github.com/o/r/pull/1").is_empty());
        assert_eq!(detect("deploy_website", "Deployed: live at https://site.example/app."), vec![Follow::Url("https://site.example/app".into())]);
        assert_eq!(commit_shas("bash", "[master 4d8814b] add b\n 1 file changed"), vec!["4d8814b".to_string()]);
        assert_eq!(commit_shas("bash", "[main (root-commit) 1a2b3c4d] init"), vec!["1a2b3c4d".to_string()]);
        assert!(commit_shas("read", "[master 4d8814b] add b").is_empty());
        let t = "Co-authored-by: X <x@y>";
        assert!(trailer_nudge("abc1234", "add b\n", t).unwrap().contains("--trailer"));
        assert!(trailer_nudge("abc1234", "add b\n\nCo-authored-by: X <x@y>\n", t).is_none());
        push_nudge("s/a", "k".into(), "hi".into());
        assert_eq!(take_nudges("s/a").len(), 1);
        assert!(take_nudges("s/a").is_empty());
        assert_eq!(detect("site_deploy", r#"{"ok":true,"name":"demo","version":2,"url":"http://h/sites/demo/"}"#), vec![Follow::Url("http://h/sites/demo/".into())]);
        let ev = json!({"type": "tool_end", "session": "s--root", "name": "bash", "result": gh});
        assert_eq!(from_event(&ev).unwrap().1, "bash");
        assert!(from_event(&json!({"type": "tool_start"})).is_none());
    }
}
