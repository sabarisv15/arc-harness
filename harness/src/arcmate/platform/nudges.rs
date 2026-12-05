//! Item 56: runtime nudges, short reminders queued before an agent's next turn about work it might drop: unfinished
//! plan steps, helper agents still running or idle with results it has not acted on, mail waiting for it,
//! background jobs that stalled or finished unread. Each nudge fires once per distinct state (deduped by key).

use super::super::store::Store;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Default, Clone)]
pub struct NudgeState {
    pub plan: Vec<(String, String)>,
    /// (path, status, seconds since update) of this agent's direct children
    pub children: Vec<(String, String, f64)>,
    /// (from, priority) of mail still waiting for this agent
    pub pending_mail: Vec<(String, String)>,
    /// (job id, command, quiet seconds)
    pub stalled_jobs: Vec<(String, String, u64)>,
    pub unread_jobs: Vec<String>,
}

pub const CHILD_SLOW_S: f64 = 600.0;
pub const JOB_QUIET_S: u64 = 300;

pub fn compute(s: &NudgeState) -> Vec<(String, String)> {
    let mut out = vec![];
    let open: Vec<&(String, String)> = s.plan.iter().filter(|(_, st)| st != "completed").collect();
    if !open.is_empty() && !s.plan.is_empty() {
        let inprog = s.plan.iter().filter(|(_, st)| st == "in_progress").count();
        let list = open.iter().take(4).map(|(step, st)| format!("{step} ({st})")).collect::<Vec<_>>().join("; ");
        let mut msg = format!("[reminder] {} of {} plan steps are not completed: {list}. Finish them or update the plan before your final answer.",
                              open.len(), s.plan.len());
        if inprog != 1 {
            msg += &format!(" Exactly one step should be in_progress (now {inprog}).");
        }
        out.push((format!("plan:{}", open.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join("|")), msg));
    }
    for (p, st, age) in &s.children {
        if st == "running" && *age >= CHILD_SLOW_S {
            out.push((format!("slow:{p}:{}", (*age / CHILD_SLOW_S) as i64),
                      format!("[reminder] helper {p} has been running {:.0} min without reporting. Check on it (message_agent) or wait_agents; do not busy-wait.", age / 60.0)));
        }
    }
    let high = s.pending_mail.iter().filter(|m| m.1 == "high").count();
    if high > 0 {
        let from: Vec<&str> = s.pending_mail.iter().filter(|m| m.1 == "high").map(|m| m.0.as_str()).collect();
        out.push((format!("mail:{}", from.join(",")), format!("[reminder] {high} high-priority mail waiting from {}. Read and act on it.", from.join(", "))));
    }
    for (id, cmd, q) in &s.stalled_jobs {
        out.push((format!("job:{id}:{}", q / JOB_QUIET_S), format!("[reminder] background job {id} (`{}`) printed nothing for {} min. It may be waiting \
                  for input (send it with job_io) or stuck (job_io chars=\\x03 to interrupt).", super::util::preview(cmd, 60), q / 60)));
    }
    if !s.unread_jobs.is_empty() {
        out.push((format!("done:{}", s.unread_jobs.join(",")),
                  format!("[reminder] background job(s) {} finished; read their output with job_io before reporting.", s.unread_jobs.join(", "))));
    }
    out
}

fn seen() -> &'static Mutex<HashMap<String, std::collections::HashSet<String>>> {
    static S: OnceLock<Mutex<HashMap<String, std::collections::HashSet<String>>>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// New nudges for `agent_key`, each state reported once.
pub fn fresh(agent_key: &str, all: Vec<(String, String)>) -> Vec<String> {
    let mut g = seen().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let set = g.entry(agent_key.to_string()).or_default();
    all.into_iter().filter(|(k, _)| set.insert(k.clone())).map(|x| x.1).collect()
}

/// Build the state from the store and the job table.
pub fn state(st: &Store, session: &str, path: &str, now: f64) -> NudgeState {
    let plan = st.plan(session, path).and_then(|p| p["plan"].as_array().cloned()).unwrap_or_default().iter()
        .map(|x| (x["step"].as_str().unwrap_or("").to_string(), x["status"].as_str().unwrap_or("pending").to_string())).collect();
    let children = st.agents(session).iter().filter(|a| a["parent"] == Value::from(path))
        .map(|a| (a["path"].as_str().unwrap_or("").to_string(), a["status"].as_str().unwrap_or("").to_string(),
                  now - a["updated"].as_f64().unwrap_or(now))).collect();
    let pending_mail = st.pending_mail(session, path).iter()
        .map(|m| (m["from"].as_str().unwrap_or("").to_string(), m["priority"].as_str().unwrap_or("").to_string())).collect();
    let owner = format!("{session}{path}");
    NudgeState { plan, children, pending_mail, stalled_jobs: super::jobs::stalled(&owner, JOB_QUIET_S), unread_jobs: super::jobs::unread_finished(&owner) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nudges_fire_once() {
        let s = NudgeState {
            plan: vec![("research".into(), "completed".into()), ("write report".into(), "pending".into()), ("send".into(), "pending".into())],
            children: vec![("/root/a".into(), "running".into(), 700.0), ("/root/b".into(), "idle".into(), 9.0)],
            pending_mail: vec![("/root/a".into(), "high".into()), ("/root/b".into(), "low".into())],
            stalled_jobs: vec![("job1".into(), "npm install".into(), 400)],
            unread_jobs: vec!["job2".into()],
        };
        let n = compute(&s);
        assert_eq!(n.len(), 5, "{n:?}");
        assert!(n[0].1.contains("2 of 3 plan steps") && n[0].1.contains("now 0"));
        assert!(n[1].1.contains("/root/a"));
        let f1 = fresh("s/root", n.clone());
        assert_eq!(f1.len(), 5);
        assert!(fresh("s/root", n).is_empty(), "same state does not nag twice");
        assert!(compute(&NudgeState::default()).is_empty());
    }

    #[test]
    fn state_from_store() {
        let st = Store::open(&super::super::util::test_home("nudge")).unwrap();
        st.set_plan("s", "/root", &json!([{"step": "a", "status": "in_progress"}]), "");
        st.put_agent("s", "/root/w", "/root", "x", "task", "running", "m", "e", "/tmp");
        st.add_mail("s", "/root", "/root/w", "high", "message", "done");
        let ns = state(&st, "s", "/root", super::super::super::store::now() + 1000.0);
        assert_eq!(ns.plan.len(), 1);
        assert_eq!(ns.children[0].1, "running");
        assert_eq!(ns.pending_mail[0].1, "high");
        assert_eq!(compute(&ns).len(), 3);
    }
}
