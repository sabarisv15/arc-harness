//! O6 evidence. A worker's claim ("12 results") is re-counted from its artifacts; each worker's bundle (.tgz) is
//! extracted into its own dir under `<orch>/evidence/<worker>/`; results are aggregated and mismatches flagged.
//! Holdout: ids/paths registered as holdout are refused at every orchestrator boundary (attachments, worker
//! workdirs, worktree checkouts, `orch_evidence read`), and `contamination` greps worker outputs + mail for
//! holdout ids.

use super::db::{s, Orch, Worker};
use regex::Regex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The count a text claims: the largest "N results/rows/items/records/files/tests/cases/entries/passed".
pub fn claimed(text: &str) -> Option<i64> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(?i)\b(\d{1,7})\s+(?:\w+\s+)?(results?|rows?|items?|records?|files?|tests?|cases?|entries|passed|findings?|sources?)\b").unwrap());
    re.captures_iter(text).filter_map(|c| c[1].parse::<i64>().ok()).max()
}

/// Count results in one artifact: jsonl lines, a JSON array (or its `rows`/`results`/`items` array), csv/tsv data
/// rows, markdown table rows (else list items), any other text's non-empty lines, a directory: the sum over its files.
pub fn count(p: &Path) -> Result<i64, String> {
    if p.is_dir() {
        return Ok(walk_files(p).iter().map(|f| count(f).unwrap_or(0)).sum());
    }
    let t = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    let lines = || t.lines().filter(|l| !l.trim().is_empty());
    Ok(match ext.as_str() {
        "jsonl" | "ndjson" => lines().count() as i64,
        "json" => {
            let v: Value = serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))?;
            let arr = v.as_array().or_else(|| ["rows", "results", "items", "records", "data"].iter().find_map(|k| v[*k].as_array()));
            arr.map(|a| a.len() as i64).unwrap_or(1)
        }
        "csv" | "tsv" => (lines().count() as i64 - 1).max(0),
        "md" | "markdown" => {
            let rows: Vec<&str> = t.lines().map(str::trim).filter(|l| l.starts_with('|')).collect();
            if rows.len() >= 2 {
                rows.iter().filter(|l| !l.chars().all(|c| "|-: ".contains(c))).count() as i64 - 1
            } else {
                t.lines().map(str::trim_start).filter(|l| l.starts_with("- ") || l.starts_with("* ")
                    || l.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())).count() as i64
            }
        }
        _ => lines().count() as i64,
    })
}

pub fn walk_files(p: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut st = vec![p.to_path_buf()];
    while let Some(d) = st.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let q = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => st.push(q),
                Ok(t) if t.is_file() => out.push(q),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

/// Recount one worker: claim (argument, else from its `final` mail / `.orch/claim.json` / report) vs the artifacts
/// (argument globs relative to its workdir, else `.orch/claim.json` "artifacts", else `out/`).
pub fn check_worker(o: &Orch, w: &Worker, claim: Option<i64>, artifacts: &[String]) -> Value {
    let cj: Value = std::fs::read_to_string(w.orch_dir().join("claim.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let finals: Vec<String> = o.q("SELECT text FROM orch_mail WHERE from_w=? AND kind IN ('final','report','done') ORDER BY rowid DESC LIMIT 1", &[w.name.as_str().into()])
        .unwrap_or_default().iter().map(|r| s(&r[0])).collect();
    let claim = claim.or_else(|| cj["count"].as_i64()).or_else(|| finals.first().and_then(|t| claimed(t)));
    let arts: Vec<String> = if !artifacts.is_empty() {
        artifacts.to_vec()
    } else if let Some(a) = cj["artifacts"].as_array() {
        a.iter().filter_map(|x| x.as_str().map(String::from)).collect()
    } else {
        vec!["out".into()]
    };
    let mut per = vec![];
    let mut counted = 0i64;
    for a in &arts {
        let p = if Path::new(a).is_absolute() { PathBuf::from(a) } else { Path::new(&w.workdir).join(a) };
        match count(&p) {
            Ok(n) => {
                counted += n;
                per.push(json!({"artifact": a, "count": n}));
            }
            Err(e) => per.push(json!({"artifact": a, "error": e})),
        }
    }
    let ok = claim.map(|c| c == counted);
    if ok == Some(false) {
        o.event(&w.name, "evidence_mismatch", &format!("claimed {} counted {counted}", claim.unwrap_or(0)));
    }
    json!({"worker": w.name, "claimed": claim, "counted": counted, "match": ok, "artifacts": per})
}

/// Extract each worker's bundle into `<orch>/evidence/<worker>/` and recount there. `bundles`: worker -> tgz path.
pub fn aggregate(o: &Orch, bundles: &[(String, PathBuf, Option<i64>)]) -> Value {
    let mut rows = vec![];
    let (mut claimed_t, mut counted_t, mut bad) = (0i64, 0i64, vec![]);
    for (w, tgz, claim) in bundles {
        let dest = o.dir.join("evidence").join(w);
        let _ = std::fs::remove_dir_all(&dest);
        match super::tar::extract_tgz(tgz, &dest) {
            Ok((files, refused)) => {
                let mut n = 0;
                for f in &files {
                    n += count(f).unwrap_or(0);
                }
                let ok = claim.map(|c| c == n);
                if ok == Some(false) {
                    bad.push(w.clone());
                    o.event(w, "evidence_mismatch", &format!("bundle claimed {} counted {n}", claim.unwrap_or(0)));
                }
                if !refused.is_empty() {
                    bad.push(w.clone());
                }
                claimed_t += claim.unwrap_or(0);
                counted_t += n;
                rows.push(json!({"worker": w, "dir": dest.display().to_string(), "files": files.len(), "claimed": claim,
                                 "counted": n, "match": ok, "refused_entries": refused}));
            }
            Err(e) => {
                bad.push(w.clone());
                rows.push(json!({"worker": w, "error": e}));
            }
        }
    }
    bad.dedup();
    json!({"workers": rows, "claimed_total": claimed_t, "counted_total": counted_t, "mismatches": bad})
}

// ------------------------------------------------------------------ holdout

pub fn add_holdout(o: &Orch, id: &str, path: &str, note: &str) -> Result<(), String> {
    if id.trim().len() < 3 {
        return Err("holdout id must be at least 3 characters (it is grepped for in worker outputs)".into());
    }
    let p = if path.is_empty() { String::new() } else { Path::new(path).canonicalize().map(|x| x.display().to_string()).unwrap_or_else(|_| path.to_string()) };
    o.x("INSERT OR REPLACE INTO orch_holdout (id, path, note) VALUES (?,?,?)", &[id.into(), p.into(), note.into()]).map(|_| ())
}

pub fn holdouts(o: &Orch) -> Vec<(String, String)> {
    o.q("SELECT id, path FROM orch_holdout ORDER BY id", &[]).unwrap_or_default().iter().map(|r| (s(&r[0]), s(&r[1]))).collect()
}

/// Is `p` (or something under it) a holdout path?
pub fn is_holdout(o: &Orch, p: &Path) -> bool {
    let c = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    holdouts(o).iter().any(|(_, hp)| !hp.is_empty() && {
        let h = Path::new(hp);
        c.starts_with(h) || h.starts_with(&c)
    })
}

/// Read a file for a worker: refused for holdout paths.
pub fn guarded_read(o: &Orch, p: &Path, max: usize) -> Result<String, String> {
    if is_holdout(o, p) {
        o.event("", "holdout_blocked", &p.display().to_string());
        return Err(format!("[holdout] {} is held out from workers", p.display()));
    }
    let t = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    Ok(super::clip(&t, max))
}

/// Grep worker outputs (text files under the workdir, < 2 MB, and the worker's mail) for holdout ids.
pub fn contamination(o: &Orch, workers: &[Worker]) -> Value {
    let ids: Vec<String> = holdouts(o).into_iter().map(|(i, _)| i).collect();
    let mut hits = vec![];
    if ids.is_empty() {
        return json!({"holdout_ids": 0, "hits": hits, "clean": true});
    }
    for w in workers {
        for f in walk_files(Path::new(&w.workdir)) {
            if std::fs::metadata(&f).map(|m| m.len() > 2_000_000).unwrap_or(true) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(&f) else { continue };
            for id in &ids {
                if t.contains(id.as_str()) {
                    hits.push(json!({"worker": w.name, "id": id, "where": f.display().to_string()}));
                }
            }
        }
        for r in o.q("SELECT msg_id, text FROM orch_mail WHERE from_w=?", &[w.name.as_str().into()]).unwrap_or_default() {
            for id in &ids {
                if s(&r[1]).contains(id.as_str()) {
                    hits.push(json!({"worker": w.name, "id": id, "where": format!("mail {}", s(&r[0]))}));
                }
            }
        }
    }
    for h in &hits {
        o.event(h["worker"].as_str().unwrap_or(""), "contamination", &h.to_string());
    }
    json!({"holdout_ids": ids.len(), "clean": hits.is_empty(), "hits": hits})
}
