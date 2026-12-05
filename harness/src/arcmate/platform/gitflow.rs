//! Item 24 (+ policy 13): the git / PR workflow. Commits get the attribution trailer exactly once, PR bodies get the
//! session footer (only when a canonical session URL exists, never invented), and an open PR gets a watch: the
//! background poller reads `gh pr view --json ...` and mails the owning agent when CI finishes, fails, or a review
//! / comment arrives, then retires the watch when the PR merges or closes.

use super::super::store::Store;
use crate::sqlite::Val;
use serde_json::{json, Value};

pub const DEFAULT_TRAILER: &str = "Co-authored-by: ArcMate <arcmate@arcnave.local>";

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS platform_watches (id TEXT PRIMARY KEY, session TEXT, agent TEXT, kind TEXT, \
  target TEXT, repo_dir TEXT, digest TEXT DEFAULT '', interval_s REAL, next_run REAL, active INTEGER DEFAULT 1, created REAL, \
  last TEXT DEFAULT '{}');";

/// Append `trailer` once, after any existing trailers (separated from the body by a blank line).
pub fn ensure_trailer(msg: &str, trailer: &str) -> String {
    let m = msg.trim_end();
    if m.lines().any(|l| l.trim() == trailer) {
        return m.to_string() + "\n";
    }
    let last_para = m.rsplit("\n\n").next().unwrap_or("");
    let is_trailer_block = m.contains("\n\n") && !last_para.is_empty()
        && last_para.lines().all(|l| regex::Regex::new(r"^[A-Za-z-]+: .+").unwrap().is_match(l.trim()));
    if is_trailer_block {
        format!("{m}\n{trailer}\n")
    } else {
        format!("{m}\n\n{trailer}\n")
    }
}

pub fn pr_footer(body: &str, session_url: &str) -> String {
    if session_url.is_empty() || body.contains("<sub>Created with") {
        return body.to_string();
    }
    format!("{}\n\n<sub>Created with [ArcMate]({session_url})</sub>", body.trim_end())
}

/// A PR reference from a URL or "#12"/"12": (repo "owner/name" or "", number).
pub fn parse_pr(s: &str) -> Option<(String, u64)> {
    let re = regex::Regex::new(r"github\.com/([^/\s]+/[^/\s]+)/pull/(\d+)").unwrap();
    if let Some(c) = re.captures(s) {
        return Some((c[1].to_string(), c[2].parse().ok()?));
    }
    s.trim().trim_start_matches('#').parse().ok().map(|n| (String::new(), n))
}

pub fn pr_urls(text: &str) -> Vec<String> {
    let re = regex::Regex::new(r"https://github\.com/[^/\s]+/[^/\s]+/pull/\d+").unwrap();
    let mut v: Vec<String> = re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    v.dedup();
    v
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrState {
    pub state: String,
    pub review: String,
    pub checks_pass: usize,
    pub checks_fail: usize,
    pub checks_pending: usize,
    pub failing: Vec<String>,
    pub reviews: usize,
    pub comments: usize,
    pub url: String,
}

impl PrState {
    pub fn digest(&self) -> String {
        format!("{}|{}|{}/{}/{}|{}|{}", self.state, self.review, self.checks_pass, self.checks_fail, self.checks_pending, self.reviews, self.comments)
    }
    pub fn done(&self) -> bool {
        matches!(self.state.as_str(), "MERGED" | "CLOSED")
    }
    pub fn summary(&self) -> String {
        let mut s = format!("PR {} is {}", self.url, self.state.to_lowercase());
        let total = self.checks_pass + self.checks_fail + self.checks_pending;
        if total > 0 {
            s += &format!("; checks {} passed, {} failed, {} pending", self.checks_pass, self.checks_fail, self.checks_pending);
        }
        if !self.failing.is_empty() {
            s += &format!(" (failing: {})", self.failing.join(", "));
        }
        if !self.review.is_empty() {
            s += &format!("; review {}", self.review.to_lowercase().replace('_', " "));
        }
        s + &format!("; {} review(s), {} comment(s)", self.reviews, self.comments)
    }
}

/// Parse `gh pr view --json state,reviewDecision,statusCheckRollup,reviews,comments,url`.
pub fn parse_state(v: &Value) -> PrState {
    let mut p = PrState { state: v["state"].as_str().unwrap_or("").into(), review: v["reviewDecision"].as_str().unwrap_or("").into(),
                          url: v["url"].as_str().unwrap_or("").into(), reviews: v["reviews"].as_array().map(|a| a.len()).unwrap_or(0),
                          comments: v["comments"].as_array().map(|a| a.len()).unwrap_or(0), ..Default::default() };
    for c in v["statusCheckRollup"].as_array().cloned().unwrap_or_default() {
        // CheckRun: status + conclusion; StatusContext: state
        let name = c["name"].as_str().or(c["context"].as_str()).unwrap_or("check").to_string();
        let concl = c["conclusion"].as_str().unwrap_or("").to_uppercase();
        let status = c["status"].as_str().unwrap_or("").to_uppercase();
        let st = c["state"].as_str().unwrap_or("").to_uppercase();
        if matches!(concl.as_str(), "SUCCESS" | "NEUTRAL" | "SKIPPED") || st == "SUCCESS" {
            p.checks_pass += 1;
        } else if matches!(concl.as_str(), "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE") || matches!(st.as_str(), "FAILURE" | "ERROR") {
            p.checks_fail += 1;
            p.failing.push(name);
        } else if status != "COMPLETED" || st == "PENDING" || st == "EXPECTED" {
            p.checks_pending += 1;
        } else {
            p.checks_pass += 1;
        }
    }
    p
}

/// Whether a change from `old` to `new` is news worth waking the agent for.
pub fn newsworthy(old: Option<&PrState>, new: &PrState) -> Option<String> {
    let Some(o) = old else { return None };
    if o.digest() == new.digest() {
        return None;
    }
    let mut why = vec![];
    if o.state != new.state {
        why.push(format!("state {} -> {}", o.state, new.state));
    }
    if new.checks_fail > o.checks_fail {
        why.push("a check failed".into());
    }
    if o.checks_pending > 0 && new.checks_pending == 0 {
        why.push("all checks finished".into());
    }
    if new.review != o.review {
        why.push(format!("review decision {}", if new.review.is_empty() { "cleared".into() } else { new.review.clone() }));
    }
    if new.reviews > o.reviews {
        why.push("new review".into());
    }
    if new.comments > o.comments {
        why.push("new comment".into());
    }
    (!why.is_empty()).then(|| format!("[pr watch] {}: {}", why.join(", "), new.summary()))
}

pub async fn gh_state(repo_dir: &str, target: &str) -> Result<PrState, String> {
    let (repo, n) = parse_pr(target).ok_or(format!("not a PR reference: {target}"))?;
    let mut args = vec!["pr".to_string(), "view".into(), n.to_string(), "--json".into(),
                        "state,reviewDecision,statusCheckRollup,reviews,comments,url".into()];
    if !repo.is_empty() {
        args.extend(["--repo".into(), repo]);
    }
    let dir = if repo_dir.is_empty() { "." } else { repo_dir };
    let o = tokio::process::Command::new("gh").args(&args).current_dir(dir).output().await.map_err(|e| format!("gh: {e}"))?;
    if !o.status.success() {
        return Err(super::util::preview(&String::from_utf8_lossy(&o.stderr), 300));
    }
    let v: Value = serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())?;
    Ok(parse_state(&v))
}

pub async fn git(dir: &str, args: &[&str]) -> Result<String, String> {
    let o = tokio::process::Command::new("git").arg("-C").arg(dir).args(args).output().await.map_err(|e| format!("git: {e}"))?;
    let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if o.status.success() { Ok(out) } else { Err(format!("git {} failed: {}", args.join(" "), super::util::preview(&out, 400))) }
}

/// Stage (all, or the given paths) and commit with the trailer. Refuses an empty commit.
pub async fn commit(dir: &str, message: &str, paths: &[String], trailer: &str) -> Result<String, String> {
    if message.trim().is_empty() {
        return Err("[error] commit message is empty".into());
    }
    if paths.is_empty() {
        git(dir, &["add", "-A"]).await?;
    } else {
        let mut a = vec!["add", "--"];
        a.extend(paths.iter().map(String::as_str));
        git(dir, &a).await?;
    }
    if git(dir, &["diff", "--cached", "--quiet"]).await.is_ok() {
        return Err("[error] nothing staged to commit".into());
    }
    let msg = ensure_trailer(message, trailer);
    git(dir, &["commit", "-q", "-m", &msg]).await?;
    let head = git(dir, &["log", "-1", "--format=%h %s"]).await?;
    Ok(format!("committed {}", head.trim()))
}

// ------------------------------------------------------------------ watch store

pub fn add_watch(st: &Store, session: &str, agent: &str, kind: &str, target: &str, repo_dir: &str, interval_s: f64) -> Result<String, String> {
    let existing = st.q("SELECT id FROM platform_watches WHERE session=? AND target=? AND active=1", &[session.into(), target.into()])?;
    if let Some(r) = existing.first() {
        if let Val::Text(id) = &r[0] {
            return Ok(id.clone());
        }
    }
    let id = format!("w{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    let now = super::super::store::now();
    st.x("INSERT INTO platform_watches(id,session,agent,kind,target,repo_dir,interval_s,next_run,created) VALUES(?,?,?,?,?,?,?,?,?)",
         &[id.clone().into(), session.into(), agent.into(), kind.into(), target.into(), repo_dir.into(), Val::Real(interval_s.max(30.0)),
           Val::Real(now), Val::Real(now)])?;
    Ok(id)
}

pub fn watches(st: &Store, session: &str) -> Vec<Value> {
    st.q("SELECT id,kind,target,active,digest,next_run FROM platform_watches WHERE ?='' OR session=? ORDER BY created", &[session.into(), session.into()])
        .unwrap_or_default().iter().map(|r| {
            let s = |v: &Val| match v { Val::Text(t) => t.clone(), Val::Int(i) => i.to_string(), Val::Real(f) => f.to_string(), _ => String::new() };
            json!({"id": s(&r[0]), "kind": s(&r[1]), "target": s(&r[2]), "active": s(&r[3]) == "1", "digest": s(&r[4])})
        }).collect()
}

pub fn stop_watch(st: &Store, id: &str) -> bool {
    st.x("UPDATE platform_watches SET active=0 WHERE id=?", &[id.into()]).map(|n| n > 0).unwrap_or(false)
}

/// Due watches: (id, session, agent, kind, target, repo_dir, interval, last_json)
pub fn due(st: &Store, now: f64) -> Vec<(String, String, String, String, String, String, f64, String)> {
    let t = |v: &Val| match v { Val::Text(t) => t.clone(), _ => String::new() };
    let f = |v: &Val| match v { Val::Real(x) => *x, Val::Int(i) => *i as f64, _ => 0.0 };
    st.q("SELECT id,session,agent,kind,target,repo_dir,interval_s,last FROM platform_watches WHERE active=1 AND next_run<=?", &[Val::Real(now)])
        .unwrap_or_default().iter().map(|r| (t(&r[0]), t(&r[1]), t(&r[2]), t(&r[3]), t(&r[4]), t(&r[5]), f(&r[6]), t(&r[7]))).collect()
}

pub fn record(st: &Store, id: &str, state: &PrState, next_run: f64) {
    let last = json!({"state": state.state, "review": state.review, "pass": state.checks_pass, "fail": state.checks_fail,
                      "pending": state.checks_pending, "reviews": state.reviews, "comments": state.comments, "url": state.url, "failing": state.failing});
    let _ = st.x("UPDATE platform_watches SET digest=?, last=?, next_run=?, active=? WHERE id=?",
                 &[state.digest().into(), last.to_string().into(), Val::Real(next_run), Val::Int(if state.done() { 0 } else { 1 }), id.into()]);
}

pub fn last_state(last: &str) -> Option<PrState> {
    let v: Value = serde_json::from_str(last).ok()?;
    v.get("state")?;
    Some(PrState { state: v["state"].as_str()?.into(), review: v["review"].as_str().unwrap_or("").into(),
                   checks_pass: v["pass"].as_u64().unwrap_or(0) as usize, checks_fail: v["fail"].as_u64().unwrap_or(0) as usize,
                   checks_pending: v["pending"].as_u64().unwrap_or(0) as usize, reviews: v["reviews"].as_u64().unwrap_or(0) as usize,
                   comments: v["comments"].as_u64().unwrap_or(0) as usize, url: v["url"].as_str().unwrap_or("").into(),
                   failing: v["failing"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailers_and_footer() {
        let t = DEFAULT_TRAILER;
        assert_eq!(ensure_trailer("fix bug", t), format!("fix bug\n\n{t}\n"));
        assert_eq!(ensure_trailer(&format!("fix bug\n\n{t}"), t), format!("fix bug\n\n{t}\n"), "exactly once");
        assert_eq!(ensure_trailer("fix\n\nbody text\n\nSigned-off-by: A <a@b>", t), format!("fix\n\nbody text\n\nSigned-off-by: A <a@b>\n{t}\n"));
        assert_eq!(pr_footer("Body", ""), "Body", "no invented URL");
        let f = pr_footer("Body", "https://x/s/1");
        assert!(f.ends_with("<sub>Created with [ArcMate](https://x/s/1)</sub>"));
        assert_eq!(pr_footer(&f, "https://x/s/1"), f);
        assert_eq!(parse_pr("https://github.com/o/r/pull/42"), Some(("o/r".into(), 42)));
        assert_eq!(parse_pr("#7"), Some((String::new(), 7)));
        assert_eq!(pr_urls("opened https://github.com/o/r/pull/3 ok"), vec!["https://github.com/o/r/pull/3".to_string()]);
    }

    #[test]
    fn pr_state_transitions() {
        let pending = parse_state(&json!({"state": "OPEN", "reviewDecision": "", "url": "u", "reviews": [], "comments": [],
            "statusCheckRollup": [{"name": "build", "status": "IN_PROGRESS", "conclusion": ""}, {"context": "lint", "state": "SUCCESS"}]}));
        assert_eq!((pending.checks_pass, pending.checks_pending), (1, 1));
        let failed = parse_state(&json!({"state": "OPEN", "reviewDecision": "CHANGES_REQUESTED", "url": "u", "reviews": [{}], "comments": [],
            "statusCheckRollup": [{"name": "build", "status": "COMPLETED", "conclusion": "FAILURE"}, {"context": "lint", "state": "SUCCESS"}]}));
        let n = newsworthy(Some(&pending), &failed).unwrap();
        assert!(n.contains("a check failed") && n.contains("all checks finished") && n.contains("CHANGES_REQUESTED") && n.contains("build"), "{n}");
        assert!(newsworthy(Some(&failed), &failed).is_none());
        assert!(newsworthy(None, &failed).is_none(), "first sight is the baseline");
        let merged = PrState { state: "MERGED".into(), ..failed.clone() };
        assert!(merged.done());
        assert_eq!(last_state(&json!({"state": "OPEN", "fail": 1, "failing": ["build"]}).to_string()).unwrap().checks_fail, 1);
    }

    #[test]
    fn watch_store() {
        let st = Store::open(&super::super::util::test_home("watch")).unwrap();
        st.exec_batch(SCHEMA).unwrap();
        let id = add_watch(&st, "s", "/root", "pr", "https://github.com/o/r/pull/1", "/tmp", 60.0).unwrap();
        assert_eq!(add_watch(&st, "s", "/root", "pr", "https://github.com/o/r/pull/1", "/tmp", 60.0).unwrap(), id, "deduped");
        let d = due(&st, super::super::super::store::now() + 1.0);
        assert_eq!(d.len(), 1);
        record(&st, &id, &PrState { state: "MERGED".into(), ..Default::default() }, 0.0);
        assert!(due(&st, super::super::super::store::now() + 1.0).is_empty(), "merged PR retires the watch");
        assert_eq!(watches(&st, "s")[0]["active"], json!(false));
    }

    #[tokio::test]
    async fn commit_adds_trailer_once() {
        let d = super::super::util::test_home("git");
        let ds = d.display().to_string();
        git(&ds, &["init", "-q"]).await.unwrap();
        git(&ds, &["config", "user.email", "t@t"]).await.unwrap();
        git(&ds, &["config", "user.name", "t"]).await.unwrap();
        std::fs::write(d.join("a.txt"), "x").unwrap();
        assert!(commit(&ds, "add a", &[], DEFAULT_TRAILER).await.unwrap().contains("add a"));
        let body = git(&ds, &["log", "-1", "--format=%B"]).await.unwrap();
        assert_eq!(body.matches("Co-authored-by: ArcMate").count(), 1);
        assert!(commit(&ds, "again", &[], DEFAULT_TRAILER).await.unwrap_err().contains("nothing staged"));
    }
}
