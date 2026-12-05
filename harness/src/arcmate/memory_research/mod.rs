//! ArcMate area `memory_research`: memory and intelligence (inventory items 30-39, 84-86, 89).
//!
//! | item | module      | what                                                                      |
//! |------|-------------|---------------------------------------------------------------------------|
//! | 30   | memory      | learned-user-context consolidation job (cited, versioned profile)         |
//! | 31   | scope       | project/org/user scoping with priority + org-locked keys, scoped recall   |
//! | 32   | teammates   | teammate directory, discovery, validated handoff briefs, tracking         |
//! | 33   | plugins     | skills+connectors bundles, local marketplace, install/update/pack         |
//! | 34   | skills      | skill authoring, lint, mechanical repair, audit                           |
//! | 35   | council     | model council (seats, critique round, judge), schema extraction, classify |
//! | 36   | research    | wide (entities x fields, cited cells) and deep (cited synthesis) research |
//! | 37   | widgets     | data -> SVG/HTML chart widgets, sanitizer                                 |
//! | 38,85| usage       | ledger + caps (user/project/org, day/month) + analytics + spend alerts    |
//! | 39   | diag        | self-diagnostics: detectors, health, clustered report                     |
//! | 84   | trace       | full tool I/O trace search/read (own trace + harness trajectories)        |
//! | 86   | admin       | org settings: allowed models, required caps, default skills, plugins      |
//! | 89   | feedback    | thumbs/corrections -> memory + diagnostics                                |
//!
//! State is local files under `<home>/memory_research/` plus the core store (memories, wiki, usage, diagnostics).
//! No model names in code: models are chosen by capability flags (`model::Caps`).

pub mod admin;
pub mod council;
pub mod diag;
pub mod feedback;
pub mod memory;
pub mod model;
pub mod plugins;
pub mod research;
pub mod scope;
pub mod skills;
pub mod teammates;
pub mod tools;
pub mod trace;
pub mod usage;
pub mod widgets;

#[cfg(test)]
mod e2e;
#[cfg(test)]
mod tests;

pub use tools::extension;

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Who the current turn acts for. Priority when scopes conflict: project > org > user > builtin for instructions
/// and skills (closest scope wins), org admin policy always constrains (see scope.rs / admin.rs).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Identity {
    pub user: String,
    pub project: Option<String>,
    pub org: Option<String>,
    pub session: String,
}

/// Handle on the ArcMate intelligence state directory.
#[derive(Debug, Clone)]
pub struct Intel {
    pub root: PathBuf,
    pub id: Identity,
}

static FILE_LOCK: Mutex<()> = Mutex::new(());

impl Intel {
    pub fn open(root: impl Into<PathBuf>, id: Identity) -> Self {
        let root = root.into();
        let _ = std::fs::create_dir_all(&root);
        Intel { root, id }
    }
    pub fn user_dir(&self) -> PathBuf {
        self.root.join("users").join(safe(&self.id.user))
    }
    pub fn project_dir(&self) -> Option<PathBuf> {
        self.id.project.as_ref().map(|p| self.root.join("projects").join(safe(p)))
    }
    pub fn org_dir(&self) -> Option<PathBuf> {
        self.id.org.as_ref().map(|o| self.root.join("orgs").join(safe(o)))
    }
    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
    pub fn with_session(mut self, s: &str) -> Self {
        self.id.session = s.to_string();
        self
    }
}

/// File-system safe component (no traversal).
pub fn safe(s: &str) -> String {
    let out: String = s.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).take(64).collect();
    let out = out.trim_matches('.').to_string();
    if out.is_empty() { "x".into() } else { out }
}

pub fn now_s() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// UTC date "YYYY-MM-DD" and month "YYYY-MM" for a unix time.
pub fn ymd(secs: f64) -> String {
    let days = (secs / 86400.0).floor() as i64;
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", &uuid::Uuid::new_v4().simple().to_string()[..10])
}

pub fn append_jsonl(path: &Path, v: &Value) -> Result<(), String> {
    let _g = FILE_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| e.to_string())?;
    let mut line = serde_json::to_string(v).map_err(|e| e.to_string())?;
    line.push('\n');
    f.write_all(line.as_bytes()).map_err(|e| e.to_string())
}

pub fn read_jsonl(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path).map(|t| t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()).unwrap_or_default()
}

pub fn write_jsonl(path: &Path, rows: &[Value]) -> Result<(), String> {
    let mut s = String::new();
    for r in rows {
        s.push_str(&serde_json::to_string(r).map_err(|e| e.to_string())?);
        s.push('\n');
    }
    write_atomic(path, s.as_bytes())
}

pub fn read_json(path: &Path) -> Option<Value> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok())
}

pub fn write_json(path: &Path, v: &Value) -> Result<(), String> {
    write_atomic(path, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?.as_bytes())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let _g = FILE_LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Lowercase alphanumeric tokens (unicode-aware), stop words removed.
pub fn tokens(s: &str) -> Vec<String> {
    const STOP: &[&str] = &["the", "a", "an", "of", "to", "and", "or", "in", "on", "is", "are", "for", "with", "my", "me",
                            "i", "it", "be", "that", "this", "what", "was", "at", "by", "as", "do", "does"];
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !STOP.contains(w))
        .map(String::from).collect()
}

/// Term-overlap relevance in [0,1] with light prefix matching ("pref" ~ "preference").
pub fn relevance(query: &str, text: &str) -> f64 {
    let q = tokens(query);
    if q.is_empty() {
        return 0.0;
    }
    let t = tokens(text);
    let mut hit = 0.0;
    for w in &q {
        if t.iter().any(|x| x == w) {
            hit += 1.0;
        } else if w.len() >= 4 && t.iter().any(|x| x.starts_with(w.as_str()) || (x.len() >= 4 && w.starts_with(x.as_str()))) {
            hit += 0.6;
        }
    }
    hit / q.len() as f64
}

/// Short one-line preview of a string.
pub fn clip(s: &str, n: usize) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= n { one } else { format!("{}…", one.chars().take(n).collect::<String>()) }
}

pub fn arg_str(a: &Value, k: &str) -> String {
    a.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

pub fn arg_opt(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).map(String::from)
}

pub fn ok_json(v: Value) -> Result<String, String> {
    Ok(serde_json::to_string(&v).unwrap_or_else(|_| "{}".into()))
}

/// The area's handle for a session of the running ArcMate: user = `extensions.memory_research.user` or the
/// profile's user name (else "owner"), org = `extensions.memory_research.org`, project = the session's project.
pub fn intel_for(r: &crate::arcmate::runtime::Runtime, session: &str) -> Intel {
    let c = r.cfg.ext_config("memory_research");
    let user = c["user"].as_str().filter(|s| !s.is_empty()).map(String::from)
        .or_else(|| Some(r.cfg.profile.user_name.clone()).filter(|s| !s.is_empty())).unwrap_or_else(|| "owner".into());
    let org = c["org"].as_str().filter(|s| !s.is_empty()).map(String::from);
    let project = r.store.session(session).and_then(|s| s["project"].as_str().map(String::from)).filter(|p| !p.is_empty());
    Intel::open(r.cfg.home().join("memory_research"), Identity { user, project, org, session: session.to_string() })
}

pub fn items() -> Value {
    json!([30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 84, 85, 86, 89])
}
