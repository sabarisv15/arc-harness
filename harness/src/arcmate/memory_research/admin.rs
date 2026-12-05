//! Item 86: admin/org settings: allowed models (glob patterns and/or required capability flags), default skills,
//! plugin allowlist, monthly spend cap, admins. Changes are admin-only (first writer bootstraps the admin list) and
//! every change is audited.

use super::model::Caps;
use super::{append_jsonl, now_s, read_json, read_jsonl, write_json, Intel};
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrgSettings {
    pub org: String,
    pub admins: Vec<String>,
    /// empty = every model allowed; entries are globs ("*" wildcard) over model ids
    pub allowed_models: Vec<String>,
    /// capability flags a model must have to be used in this org (e.g. ["json_mode"])
    pub required_caps: Vec<String>,
    pub default_skills: Vec<String>,
    /// None = every plugin allowed; Some(list) = only these plugin names
    pub plugin_allowlist: Option<Vec<String>>,
    pub monthly_usd_cap: Option<f64>,
}

const KEYS: &[&str] = &["admins", "allowed_models", "required_caps", "default_skills", "plugin_allowlist", "monthly_usd_cap"];

fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default()
}

pub fn path(i: &Intel, org: &str) -> std::path::PathBuf {
    i.root.join("orgs").join(super::safe(org)).join("settings.json")
}

pub fn load(i: &Intel, org: &str) -> OrgSettings {
    let v = read_json(&path(i, org)).unwrap_or_else(|| json!({}));
    OrgSettings { org: org.into(), admins: strs(v.get("admins")), allowed_models: strs(v.get("allowed_models")),
                  required_caps: strs(v.get("required_caps")), default_skills: strs(v.get("default_skills")),
                  plugin_allowlist: v.get("plugin_allowlist").filter(|x| x.is_array()).map(|x| strs(Some(x))),
                  monthly_usd_cap: v.get("monthly_usd_cap").and_then(|x| x.as_f64()) }
}

pub fn to_json(s: &OrgSettings) -> Value {
    json!({"org": s.org, "admins": s.admins, "allowed_models": s.allowed_models, "required_caps": s.required_caps,
           "default_skills": s.default_skills, "plugin_allowlist": s.plugin_allowlist, "monthly_usd_cap": s.monthly_usd_cap})
}

pub fn glob(p: &str, s: &str) -> bool {
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p.eq_ignore_ascii_case(s);
    }
    let s = s.to_lowercase();
    let mut pos = 0;
    for (k, part) in parts.iter().enumerate() {
        let part = part.to_lowercase();
        if k == 0 {
            if !s.starts_with(&part) {
                return false;
            }
            pos = part.len();
        } else if k == parts.len() - 1 {
            return s.len() >= pos + part.len() && s[pos..].ends_with(&part);
        } else if let Some(f) = s[pos..].find(&part) {
            pos += f + part.len();
        } else {
            return false;
        }
    }
    true
}

fn has_cap(c: &Caps, f: &str) -> bool {
    match f {
        "json_mode" => c.json_mode,
        "tools" => c.tools,
        "vision" => c.vision,
        "reasoning" => c.reasoning,
        "long_context" => c.long_context,
        _ => false,
    }
}

/// Is this model allowed for the identity's org?
pub fn check_model(i: &Intel, model: &str, caps: &Caps) -> Result<(), String> {
    let Some(org) = &i.id.org else { return Ok(()) };
    let s = load(i, org);
    if !s.allowed_models.is_empty() && !s.allowed_models.iter().any(|p| glob(p, model)) {
        return Err(format!("model '{model}' is not allowed by org '{org}' settings"));
    }
    if let Some(f) = s.required_caps.iter().find(|f| !has_cap(caps, f)) {
        return Err(format!("model '{model}' lacks capability '{f}' required by org '{org}'"));
    }
    Ok(())
}

pub fn plugin_allowed(i: &Intel, plugin: &str) -> bool {
    match &i.id.org {
        None => true,
        Some(org) => load(i, org).plugin_allowlist.map(|l| l.iter().any(|p| glob(p, plugin))).unwrap_or(true),
    }
}

pub fn default_skills(i: &Intel) -> Vec<String> {
    i.id.org.as_ref().map(|o| load(i, o).default_skills).unwrap_or_default()
}

/// Admin-only update of one key (value JSON). The first change in an org with no admins makes the caller admin.
pub fn set(i: &Intel, org: &str, key: &str, value: Value) -> Result<OrgSettings, String> {
    if !KEYS.contains(&key) {
        return Err(format!("unknown setting '{key}'; one of {}", KEYS.join(", ")));
    }
    let p = path(i, org);
    let mut v = read_json(&p).unwrap_or_else(|| json!({}));
    let admins = strs(v.get("admins"));
    if admins.is_empty() {
        v["admins"] = json!([i.id.user]);
    } else if !admins.contains(&i.id.user) {
        return Err(format!("user '{}' is not an admin of org '{org}'", i.id.user));
    }
    match key {
        "monthly_usd_cap" => {
            if !(value.is_null() || value.is_number()) {
                return Err("monthly_usd_cap must be a number or null".into());
            }
        }
        "plugin_allowlist" => {
            if !(value.is_null() || value.is_array()) {
                return Err("plugin_allowlist must be a list or null".into());
            }
        }
        _ => {
            if !value.is_array() {
                return Err(format!("{key} must be a list of strings"));
            }
        }
    }
    let old = v.get(key).cloned().unwrap_or(Value::Null);
    v[key] = value.clone();
    if key == "admins" && strs(Some(&value)).is_empty() {
        return Err("admins cannot be emptied".into());
    }
    write_json(&p, &v)?;
    append_jsonl(&p.with_file_name("audit.jsonl"), &json!({"ts": now_s(), "by": i.id.user, "key": key, "old": old, "new": value}))?;
    Ok(load(i, org))
}

pub fn audit(i: &Intel, org: &str) -> Vec<Value> {
    read_jsonl(&path(i, org).with_file_name("audit.jsonl"))
}
