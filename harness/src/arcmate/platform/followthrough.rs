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
        assert_eq!(detect("site_deploy", r#"{"ok":true,"name":"demo","version":2,"url":"http://h/sites/demo/"}"#), vec![Follow::Url("http://h/sites/demo/".into())]);
        let ev = json!({"type": "tool_end", "session": "s--root", "name": "bash", "result": gh});
        assert_eq!(from_event(&ev).unwrap().1, "bash");
        assert!(from_event(&json!({"type": "tool_start"})).is_none());
    }
}
