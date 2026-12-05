//! Item 33: plugins = bundles of skills + connectors (MCP servers in `.mcp.json`) + agents, in the harness's
//! plugin folder format (`.claude-plugin/plugin.json`, `skills/<n>/SKILL.md`, `.mcp.json`), with a local
//! marketplace: `<home>/marketplace/` (plus `extensions.memory_research.marketplaces: [dirs]`), each a folder of
//! plugin folders and an optional `marketplace.json` catalog. Install validates the bundle with the harness
//! loader, enforces the org plugin allowlist, copies it into `<home>/plugins/<name>` (which the core skill
//! registry and MCP loader already read) and records version + content hash; update/uninstall/pack are supported.

use super::{now_s, read_json, write_json, Intel};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Market {
    pub dirs: Vec<PathBuf>,
    pub installed: PathBuf,
    pub data: PathBuf,
}

impl Market {
    pub fn new(home: &Path, extra: &[PathBuf]) -> Market {
        let mut dirs = vec![home.join("marketplace")];
        dirs.extend(extra.iter().cloned());
        Market { dirs, installed: home.join("plugins"), data: home.join("plugin-data") }
    }
    fn record_path(&self) -> PathBuf {
        self.installed.join(".installed.json")
    }
}

fn manifest(dir: &Path) -> Value {
    // the core loader's manifest location, then a root plugin.json (common in hand-made bundles)
    read_json(&dir.join(".claude-plugin").join("plugin.json")).or_else(|| read_json(&dir.join("plugin.json"))).unwrap_or_else(|| json!({}))
}

fn skills_of(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir.join("skills")).map(|rd| rd.flatten().filter(|e| e.path().join("SKILL.md").exists())
        .filter_map(|e| e.file_name().to_str().map(String::from)).collect()).unwrap_or_default()
}

fn connectors_of(dir: &Path) -> Vec<String> {
    read_json(&dir.join(".mcp.json")).and_then(|v| v.get("mcpServers").or(Some(&v)).and_then(|m| m.as_object()).map(|m| m.keys().cloned().collect()))
        .unwrap_or_default()
}

/// Content hash of a plugin folder (sorted relative paths + bytes), for update detection.
pub fn digest(dir: &Path) -> String {
    let mut files = vec![];
    walk(dir, dir, &mut files);
    files.sort();
    let mut h = sha1_smol::Sha1::new();
    for f in files {
        h.update(f.as_bytes());
        if let Ok(b) = std::fs::read(dir.join(&f)) {
            h.update(&b);
        }
    }
    h.digest().to_string()[..12].to_string()
}

fn walk(root: &Path, d: &Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            return Err(format!("{}: symlinks are not allowed in plugins", e.path().display()));
        }
        let t = dst.join(e.file_name());
        if ft.is_dir() { copy_dir(&e.path(), &t)?; } else { std::fs::copy(e.path(), &t).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

/// Catalog entries of every marketplace dir: {name, version, description, tags, skills, connectors, source}.
pub fn catalog(m: &Market) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for d in &m.dirs {
        let cat = read_json(&d.join("marketplace.json"));
        let listed: Vec<(String, Value)> = cat.as_ref().and_then(|c| c["plugins"].as_array().cloned()).unwrap_or_default().into_iter()
            .filter_map(|p| Some((p["source"].as_str().or(p["name"].as_str())?.trim_start_matches("./").to_string(), p))).collect();
        let mut folders: Vec<PathBuf> = std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        folders.sort();
        for f in folders {
            let folder = f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let mf = manifest(&f);
            let extra = listed.iter().find(|(s, _)| *s == folder).map(|(_, v)| v.clone()).unwrap_or(json!({}));
            let name = mf["name"].as_str().or(extra["name"].as_str()).unwrap_or(&folder).to_string();
            if out.iter().any(|o| o["name"] == json!(name)) {
                continue;
            }
            out.push(json!({"name": name, "version": mf["version"].as_str().or(extra["version"].as_str()).unwrap_or("0.0.0"),
                            "description": mf["description"].as_str().or(extra["description"].as_str()).unwrap_or(""),
                            "tags": extra["tags"].clone(), "skills": skills_of(&f), "connectors": connectors_of(&f),
                            "source": f.display().to_string()}));
        }
    }
    out
}

pub fn search(m: &Market, q: &str) -> Vec<Value> {
    let mut v: Vec<(f64, Value)> = catalog(m).into_iter().map(|p| (if q.trim().is_empty() { 1.0 } else { super::relevance(q, &p.to_string()) }, p))
        .filter(|(s, _)| *s > 0.3).collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    v.into_iter().map(|(_, p)| p).collect()
}

pub fn installed(m: &Market) -> Vec<Value> {
    let rec = read_json(&m.record_path()).unwrap_or_else(|| json!({}));
    let mut v = vec![];
    for e in std::fs::read_dir(&m.installed).into_iter().flatten().flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let r = rec.get(&name).cloned().unwrap_or(json!({}));
        v.push(json!({"name": name, "version": manifest(&p)["version"].as_str().unwrap_or(r["version"].as_str().unwrap_or("?")),
                      "skills": skills_of(&p), "connectors": connectors_of(&p), "source": r["source"], "digest": r["digest"],
                      "modified_locally": r["digest"].as_str().map(|d| d != digest(&p)).unwrap_or(false)}));
    }
    v
}

fn ver(v: &str) -> Vec<u64> {
    v.split(['.', '-']).map(|x| x.parse().unwrap_or(0)).collect()
}

/// Install (or update with `upgrade`) a plugin from the marketplace by name.
pub fn install(i: &Intel, m: &Market, name: &str, upgrade: bool) -> Result<Value, String> {
    if !super::admin::plugin_allowed(i, name) {
        return Err(format!("plugin '{name}' is not on the org plugin allowlist"));
    }
    let entry = catalog(m).into_iter().find(|p| p["name"] == json!(name)).ok_or_else(|| format!("no plugin '{name}' in the marketplace"))?;
    let src = PathBuf::from(entry["source"].as_str().unwrap_or(""));
    // the harness loader is the validator: manifest shape, names, path containment, symlinked manifest
    let loaded = crate::plugins::load_dir(&src, &m.data)?;
    let dst = m.installed.join(super::safe(&loaded.name));
    let mut rec = read_json(&m.record_path()).unwrap_or_else(|| json!({}));
    if dst.exists() {
        if !upgrade {
            return Err(format!("plugin '{name}' is already installed (use action=update)"));
        }
        let have = rec[&loaded.name]["version"].as_str().unwrap_or("0").to_string();
        let new = entry["version"].as_str().unwrap_or("0").to_string();
        if ver(&new) < ver(&have) {
            return Err(format!("marketplace version {new} is older than installed {have}"));
        }
        let backup = m.installed.join(format!(".{}.bak", super::safe(&loaded.name)));
        let _ = std::fs::remove_dir_all(&backup);
        std::fs::rename(&dst, &backup).map_err(|e| e.to_string())?;
    }
    if let Err(e) = copy_dir(&src, &dst) {
        let _ = std::fs::remove_dir_all(&dst);
        return Err(e);
    }
    let dg = digest(&dst);
    rec[&loaded.name] = json!({"version": entry["version"], "source": entry["source"], "digest": dg, "installed": now_s(), "by": i.id.user});
    write_json(&m.record_path(), &rec)?;
    Ok(json!({"installed": loaded.name, "version": entry["version"], "skills": skills_of(&dst), "connectors": connectors_of(&dst),
              "warnings": loaded.warnings, "note": "skills and connectors are active from the next turn"}))
}

pub fn uninstall(m: &Market, name: &str) -> Result<Value, String> {
    let dst = m.installed.join(super::safe(name));
    if !dst.is_dir() {
        return Err(format!("plugin '{name}' is not installed"));
    }
    std::fs::remove_dir_all(&dst).map_err(|e| e.to_string())?;
    let mut rec = read_json(&m.record_path()).unwrap_or_else(|| json!({}));
    rec.as_object_mut().map(|o| o.remove(name));
    write_json(&m.record_path(), &rec)?;
    Ok(json!({"uninstalled": name}))
}

/// Bundle existing skill folders + connector entries into a new marketplace plugin.
pub fn pack(m: &Market, name: &str, description: &str, version: &str, skill_dirs: &[PathBuf], connectors: &Value) -> Result<Value, String> {
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) || name.is_empty() {
        return Err("plugin name: letters, digits, '-', '_', '.' only".into());
    }
    let root = m.dirs[0].join(name);
    if root.exists() {
        return Err(format!("marketplace already has '{name}'"));
    }
    for s in skill_dirs {
        if !s.join("SKILL.md").exists() {
            return Err(format!("{}: not a skill folder (no SKILL.md)", s.display()));
        }
        copy_dir(s, &root.join("skills").join(s.file_name().ok_or("bad skill path")?))?;
    }
    write_json(&root.join(".claude-plugin").join("plugin.json"),
               &json!({"name": name, "version": if version.is_empty() { "0.1.0" } else { version }, "description": description}))?;
    if connectors.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
        write_json(&root.join(".mcp.json"), &json!({"mcpServers": connectors}))?;
    }
    crate::plugins::load_dir(&root, &m.data).map_err(|e| {
        let _ = std::fs::remove_dir_all(&root);
        e
    })?;
    Ok(json!({"packed": name, "path": root.display().to_string(), "skills": skills_of(&root), "connectors": connectors_of(&root)}))
}
