//! Item 77: workspace snapshots / checkpoints and rollback of file changes. Unlike the harness's per-turn
//! checkpoints (checkpoints.rs: only files the edit tools touched), a snapshot captures the whole workspace tree,
//! so changes made by bash, builds or scripts can be rolled back too (the "workspace snapshot" model of cloud dev
//! environments and `git stash -u`). Content-addressed: `<home>/snapshots/<ws>/objects/<sha1>` holds each distinct
//! file once; `snaps/<id>.json` maps relative path -> [sha1, mode, size]. Restore writes back changed and deleted
//! files and removes files created after the snapshot; it first takes an automatic `pre-restore` snapshot, so a
//! rollback can itself be undone. Skipped: .git, target, node_modules, __pycache__, .venv, .renders, .screens,
//! files over 50 MB.

use super::{b, out, s, Cx, Spec};
use super::super::ext::Args;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", "__pycache__", ".venv", ".renders", ".screens", ".arcmate-snapshots"];
const MAX_FILE: u64 = 50 << 20;
const MAX_TOTAL: u64 = 2 << 30;
pub const KEEP: usize = 50;

pub type Manifest = BTreeMap<String, (String, u32, u64)>;

pub fn store_dir(home: &Path, ws: &Path) -> PathBuf {
    let mut h = sha1_smol::Sha1::new();
    h.update(ws.display().to_string().as_bytes());
    home.join("snapshots").join(&h.digest().to_string()[..12])
}

fn mode_of(m: &std::fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.permissions().mode() & 0o777
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        0o644
    }
}

#[allow(clippy::only_used_in_recursion)]
fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !SKIP_DIRS.contains(&n.as_str()) {
                walk(root, &e.path(), out);
            }
        } else if ft.is_file() {
            out.push(e.path());
        }
    }
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// The workspace as it is now (hashing every file).
pub fn scan(ws: &Path) -> Result<(Manifest, Vec<String>), String> {
    let mut files = vec![];
    walk(ws, ws, &mut files);
    let mut m = Manifest::new();
    let mut skipped = vec![];
    let mut total = 0u64;
    for f in files {
        let Ok(md) = std::fs::metadata(&f) else { continue };
        if md.len() > MAX_FILE || total + md.len() > MAX_TOTAL {
            skipped.push(rel(ws, &f));
            continue;
        }
        let data = std::fs::read(&f).map_err(|e| e.to_string())?;
        total += data.len() as u64;
        let mut h = sha1_smol::Sha1::new();
        h.update(&data);
        m.insert(rel(ws, &f), (h.digest().to_string(), mode_of(&md), md.len()));
    }
    Ok((m, skipped))
}

pub fn create(home: &Path, ws: &Path, label: &str) -> Result<Value, String> {
    let sd = store_dir(home, ws);
    let objs = sd.join("objects");
    std::fs::create_dir_all(&objs).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(sd.join("snaps")).map_err(|e| e.to_string())?;
    let (m, skipped) = scan(ws)?;
    let mut new_bytes = 0u64;
    for (r, (sha, _, size)) in &m {
        let o = objs.join(sha);
        if !o.exists() {
            std::fs::copy(ws.join(r), &o).map_err(|e| e.to_string())?;
            new_bytes += size;
        }
    }
    let n = list(home, ws).len();
    let id = format!("s{}-{}", super::now_s(), &super::rand_token()[..4]);
    let snap = json!({"id": id, "label": label, "created": super::now_s(), "workspace": ws.display().to_string(), "files": m, "skipped": skipped});
    std::fs::write(sd.join("snaps").join(format!("{id}.json")), serde_json::to_vec(&snap).unwrap()).map_err(|e| e.to_string())?;
    prune(home, ws);
    Ok(json!({"id": id, "label": label, "files": m.len(), "new_bytes": new_bytes, "skipped": skipped.len(), "snapshots": n + 1}))
}

pub fn load(home: &Path, ws: &Path, id: &str) -> Result<(Value, Manifest), String> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("bad id".into());
    }
    let p = store_dir(home, ws).join("snaps").join(format!("{id}.json"));
    let v: Value = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(format!("no snapshot {id}"))?;
    let m: Manifest = serde_json::from_value(v["files"].clone()).map_err(|e| e.to_string())?;
    Ok((v, m))
}

pub fn list(home: &Path, ws: &Path) -> Vec<Value> {
    let mut v: Vec<Value> = std::fs::read_dir(store_dir(home, ws).join("snaps")).map(|rd| rd.flatten()
        .filter_map(|e| std::fs::read(e.path()).ok()).filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|s| json!({"id": s["id"], "label": s["label"], "created": s["created"], "files": s["files"].as_object().map(|o| o.len())})).collect())
        .unwrap_or_default();
    v.sort_by_key(|x| x["created"].as_u64().unwrap_or(0));
    v
}

fn prune(home: &Path, ws: &Path) {
    let l = list(home, ws);
    if l.len() <= KEEP {
        return;
    }
    let sd = store_dir(home, ws);
    for x in &l[..l.len() - KEEP] {
        let _ = std::fs::remove_file(sd.join("snaps").join(format!("{}.json", x["id"].as_str().unwrap_or(""))));
    }
    // drop objects no snapshot references
    let mut live = std::collections::HashSet::new();
    for x in list(home, ws) {
        if let Ok((_, m)) = load(home, ws, x["id"].as_str().unwrap_or("")) {
            live.extend(m.into_values().map(|v| v.0));
        }
    }
    if let Ok(rd) = std::fs::read_dir(sd.join("objects")) {
        for e in rd.flatten() {
            if !live.contains(&e.file_name().to_string_lossy().to_string()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// added / modified / deleted relative to snapshot `id` (what a restore would undo).
pub fn diff(home: &Path, ws: &Path, id: &str) -> Result<Value, String> {
    let (_, old) = load(home, ws, id)?;
    let (now, _) = scan(ws)?;
    let added: Vec<&String> = now.keys().filter(|k| !old.contains_key(*k)).collect();
    let deleted: Vec<&String> = old.keys().filter(|k| !now.contains_key(*k)).collect();
    let modified: Vec<&String> = now.iter().filter(|(k, v)| old.get(*k).map(|o| o.0 != v.0).unwrap_or(false)).map(|(k, _)| k).collect();
    Ok(json!({"id": id, "added": added, "modified": modified, "deleted": deleted}))
}

pub fn restore(home: &Path, ws: &Path, id: &str, only: &[String]) -> Result<Value, String> {
    let (_, old) = load(home, ws, id)?;
    let pre = create(home, ws, &format!("pre-restore {id}"))?;
    let (now, _) = scan(ws)?;
    let objs = store_dir(home, ws).join("objects");
    let pick = |k: &str| only.is_empty() || only.iter().any(|o| k == o || k.starts_with(&format!("{}/", o.trim_end_matches('/'))));
    let (mut written, mut removed) = (0, 0);
    for (k, (sha, mode, _)) in &old {
        if !pick(k) || now.get(k).map(|n| &n.0 == sha).unwrap_or(false) {
            continue;
        }
        let dst = ws.join(k);
        if let Some(d) = dst.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::copy(objs.join(sha), &dst).map_err(|e| format!("{k}: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(*mode));
        }
        #[cfg(not(unix))]
        let _ = mode;
        written += 1;
    }
    for k in now.keys() {
        if pick(k) && !old.contains_key(k) {
            let _ = std::fs::remove_file(ws.join(k));
            removed += 1;
        }
    }
    Ok(json!({"ok": true, "restored": id, "written": written, "removed": removed, "undo": pre["id"]}))
}

pub async fn run(cx: Cx, a: Args) -> Result<String, String> {
    let ws = match a.get("dir").and_then(Value::as_str) { Some(d) if !d.is_empty() => cx.path(d), _ => cx.workdir.clone() };
    let (home, id) = (cx.home.clone(), s(&a, "id"));
    let only: Vec<String> = a.get("paths").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let action = s(&a, "action");
    if action == "restore" && !b(&a, "dry_run") {
        let d = { let (h, w, i) = (home.clone(), ws.clone(), id.clone()); tokio::task::spawn_blocking(move || diff(&h, &w, &i)).await.map_err(|e| e.to_string())?? };
        let summary = format!("roll back {} to snapshot {id}: {} added files removed, {} modified and {} deleted files restored",
                              ws.display(), d["added"].as_array().map(|x| x.len()).unwrap_or(0), d["modified"].as_array().map(|x| x.len()).unwrap_or(0),
                              d["deleted"].as_array().map(|x| x.len()).unwrap_or(0));
        if !cx.confirm("workspace_restore", &summary).await {
            return Ok("[denied] the user did not approve the rollback".into());
        }
    }
    let r = tokio::task::spawn_blocking(move || -> Result<Value, String> {
        match action.as_str() {
            "create" | "" => create(&home, &ws, &s(&a, "label")),
            "list" => Ok(json!({"snapshots": list(&home, &ws)})),
            "diff" => diff(&home, &ws, &id),
            "restore" if b(&a, "dry_run") => diff(&home, &ws, &id),
            "restore" => restore(&home, &ws, &id, &only),
            "delete" => {
                let p = store_dir(&home, &ws).join("snaps").join(format!("{id}.json"));
                Ok(json!({"ok": std::fs::remove_file(p).is_ok()}))
            }
            o => Err(format!("unknown action {o}")),
        }
    }).await.map_err(|e| e.to_string())??;
    Ok(out(r))
}

pub fn spec() -> Spec {
    ("workspace_snapshot", "files", "Snapshot the whole workspace (incl. bash/build changes) and roll back: create label, list, diff id, restore id [paths] [dry_run], delete id. \
      Restore asks the user and makes an undo snapshot first.",
     json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["create", "list", "diff", "restore", "delete"]},
        "id": {"type": "string"}, "label": {"type": "string"}, "paths": {"type": "array", "items": {"type": "string"}},
        "dry_run": {"type": "boolean"}, "dir": {"type": "string"}}, "required": ["action"]}),
     |c, a| Box::pin(run(c, a)), false)
}
