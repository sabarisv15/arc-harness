//! Item 31: projects / orgs scoping with priority.
//!
//! Layers, lowest to highest priority: builtin < org < user < project. A setting (key -> value) resolves to the
//! highest layer that sets it, EXCEPT keys an org marks `locked`, which nothing below can override (admin policy).
//! Free-text instructions of every layer are kept, ordered by priority, with the winner noted.
//! Memory isolation: a project sees its own `project:<id>` memories, its org's `org:<id>` memories and global ones,
//! never another project's; search ranks project > org > global.

use super::{read_json, relevance, safe, write_json, Intel};
use crate::arcmate::store::Store;
use serde_json::{json, Map, Value};

pub const LAYERS: [&str; 4] = ["builtin", "org", "user", "project"];

fn layer_path(i: &Intel, layer: &str) -> Option<std::path::PathBuf> {
    match layer {
        "org" => i.id.org.as_ref().map(|o| i.root.join("orgs").join(safe(o)).join("scope.json")),
        "user" => Some(i.root.join("users").join(safe(&i.id.user)).join("scope.json")),
        "project" => i.id.project.as_ref().map(|p| i.root.join("projects").join(safe(p)).join("scope.json")),
        _ => Some(i.root.join("builtin_scope.json")),
    }
}

pub fn layer(i: &Intel, layer: &str) -> Value {
    layer_path(i, layer).and_then(|p| read_json(&p)).unwrap_or_else(|| json!({"settings": {}, "locked": [], "instructions": ""}))
}

/// Set one key (or the instructions text when key == "instructions") on a layer. `locked` only applies to org.
pub fn set(i: &Intel, layer_name: &str, key: &str, value: Value, locked: bool) -> Result<Value, String> {
    let p = layer_path(i, layer_name).ok_or_else(|| format!("no {layer_name} in the current identity"))?;
    if layer_name == "org" {
        if let Some(org) = &i.id.org {
            let s = super::admin::load(i, org);
            if !s.admins.is_empty() && !s.admins.contains(&i.id.user) {
                return Err(format!("only org admins can change org scope ({})", s.admins.join(", ")));
            }
        }
    }
    if layer_name != "org" && i.id.org.is_some() {
        let o = layer(i, "org");
        if o["locked"].as_array().map(|a| a.iter().any(|k| k.as_str() == Some(key))).unwrap_or(false) {
            return Err(format!("'{key}' is locked by the org admin"));
        }
    }
    let mut v = layer(i, layer_name);
    if key == "instructions" {
        v["instructions"] = json!(value.as_str().unwrap_or(""));
    } else if value.is_null() {
        v["settings"].as_object_mut().map(|m| m.remove(key));
    } else {
        v["settings"][key] = value;
    }
    if layer_name == "org" {
        let mut l: Vec<String> = v["locked"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        l.retain(|k| k != key);
        if locked {
            l.push(key.to_string());
        }
        v["locked"] = json!(l);
    }
    write_json(&p, &v)?;
    Ok(v)
}

/// Effective settings with provenance: {key: {value, from, overridden: [layers]}} plus ordered instructions.
pub fn resolve(i: &Intel) -> Value {
    let layers: Vec<(&str, Value)> = LAYERS.iter().map(|l| (*l, layer(i, l))).collect();
    let org_locked: Vec<String> = layers.iter().find(|(n, _)| *n == "org").and_then(|(_, v)| v["locked"].as_array().cloned())
        .unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect();
    let mut eff: Map<String, Value> = Map::new();
    for (name, v) in &layers {
        for (k, val) in v["settings"].as_object().into_iter().flatten() {
            let locked_here = org_locked.contains(k) && *name != "org" && *name != "builtin";
            let prev = eff.get(k).cloned();
            if locked_here {
                if let Some(mut p) = prev {
                    if let Some(a) = p["blocked"].as_array_mut() { a.push(json!(name)) }
                    if p["blocked"].is_null() {
                        p["blocked"] = json!([name]);
                    }
                    eff.insert(k.clone(), p);
                }
                continue;
            }
            let mut over: Vec<Value> = prev.as_ref().and_then(|p| p["overridden"].as_array().cloned()).unwrap_or_default();
            if let Some(p) = &prev {
                over.push(p["from"].clone());
            }
            eff.insert(k.clone(), json!({"value": val, "from": name, "overridden": over, "locked": org_locked.contains(k)}));
        }
    }
    let instr: Vec<Value> = layers.iter().rev().filter(|(_, v)| !v["instructions"].as_str().unwrap_or("").trim().is_empty())
        .map(|(n, v)| json!({"layer": n, "text": v["instructions"]})).collect();
    json!({"identity": {"user": i.id.user, "project": i.id.project, "org": i.id.org}, "settings": eff, "instructions": instr,
           "priority": "project > user > org > builtin; org-locked keys cannot be overridden"})
}

/// Compact context block for the system prompt (empty when nothing is configured).
pub fn context_block(i: &Intel) -> String {
    let r = resolve(i);
    let mut out = String::new();
    for (k, v) in r["settings"].as_object().into_iter().flatten() {
        out += &format!("{k}={} ({}{})\n", v["value"], v["from"].as_str().unwrap_or(""), if v["locked"] == true { ", org-locked" } else { "" });
    }
    for it in r["instructions"].as_array().into_iter().flatten() {
        out += &format!("[{}] {}\n", it["layer"].as_str().unwrap_or(""), super::clip(it["text"].as_str().unwrap_or(""), 600));
    }
    if out.is_empty() {
        return String::new();
    }
    format!("<scope priority=\"project>user>org; org-locked wins\">\n{out}</scope>")
}

/// Scopes visible to the identity with their rank weight.
pub fn visible_scopes(i: &Intel) -> Vec<(String, f64)> {
    let mut v = vec![];
    if let Some(p) = &i.id.project {
        v.push((format!("project:{p}"), 1.0));
    }
    if let Some(o) = &i.id.org {
        v.push((format!("org:{o}"), 0.8));
    }
    v.push(("global".into(), 0.6));
    v.push(("user".into(), 0.6));
    v
}

/// Scoped memory search over the core memory table: isolation + priority-weighted relevance.
pub fn search_memories(i: &Intel, st: &Store, query: &str, limit: usize) -> Vec<Value> {
    let vis = visible_scopes(i);
    let mut hits: Vec<(f64, Value)> = st.memories(&[], 500).into_iter().filter_map(|m| {
        let scope = m["scope"].as_str().unwrap_or("global").to_string();
        let w = vis.iter().find(|(s, _)| *s == scope).map(|(_, w)| *w)?;
        let rel = relevance(query, &format!("{} {} {}", m["title"].as_str().unwrap_or(""), m["body"].as_str().unwrap_or(""), m["tags"].as_str().unwrap_or("")));
        (rel > 0.0).then(|| (rel * w + if m["pinned"] == true { 0.05 } else { 0.0 }, m))
    }).collect();
    hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    hits.into_iter().take(limit.max(1)).map(|(s, m)| json!({"ref": format!("mem:{}", m["id"]), "scope": m["scope"], "title": m["title"],
        "body": super::clip(m["body"].as_str().unwrap_or(""), 300), "score": (s * 100.0).round() / 100.0})).collect()
}

/// Projects known to the area (scope files) and to the core session table.
pub fn projects(i: &Intel, st: &Store) -> Vec<Value> {
    let mut names: Vec<String> = std::fs::read_dir(i.root.join("projects")).map(|rd| rd.flatten().filter_map(|e| e.file_name().to_str().map(String::from)).collect()).unwrap_or_default();
    for r in st.q("SELECT DISTINCT project FROM sessions WHERE project<>''", &[]).unwrap_or_default() {
        if let Some(p) = crate::arcmate::store::val_json(&r[0]).as_str() {
            if !names.iter().any(|n| n == p) {
                names.push(p.to_string());
            }
        }
    }
    names.sort();
    names.into_iter().map(|p| {
        let n = st.q("SELECT COUNT(*) FROM sessions WHERE project=?", &[p.clone().into()]).ok()
            .and_then(|r| r.first().map(|r| crate::arcmate::store::val_json(&r[0]))).unwrap_or(json!(0));
        json!({"project": p, "sessions": n})
    }).collect()
}
