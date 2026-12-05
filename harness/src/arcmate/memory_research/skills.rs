//! Item 34: skill authoring + lint + repair.
//! Author: writes `<scope dir>/<name>/SKILL.md` (+ optional extra files) with validated frontmatter, keeping the
//! previous version in `.history/`. Scopes match the core registry order: user `<home>/skills`, project
//! `<home>/projects/<p>/skills`, org `<home>/org/skills`.
//! Lint: frontmatter present/parseable, name = kebab-case = folder, description length and a "when to use" cue,
//! body present, relative file references exist, no pasted secrets, size bounds.
//! Repair: fixes everything lint can fix mechanically (adds/normalizes frontmatter, derives a description from the
//! body, quotes YAML-hostile values, unlinks dead references, strips CRLF/trailing spaces), backing up first.

use super::{now_s, Intel};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn scope_dir(i: &Intel, home: &Path, scope: &str) -> Result<PathBuf, String> {
    match scope {
        "" | "user" => Ok(home.join("skills")),
        "project" => i.id.project.as_ref().map(|p| home.join("projects").join(super::safe(p)).join("skills")).ok_or_else(|| "no current project".into()),
        "org" => Ok(home.join("org").join("skills")),
        other => Err(format!("unknown scope '{other}' (user|project|org)")),
    }
}

pub fn kebab(s: &str) -> String {
    let mut out: String = s.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    out.trim_matches('-').chars().take(64).collect()
}

/// (frontmatter map, body). None when there is no frontmatter block.
pub fn split(text: &str) -> (Option<serde_yaml::Mapping>, String, bool) {
    let t = text.replace("\r\n", "\n");
    if let Some(rest) = t.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            let fm = &rest[..end];
            let body = rest[end + 4..].trim_start_matches(['-']).trim_start_matches('\n').to_string();
            return match serde_yaml::from_str::<serde_yaml::Value>(fm) {
                Ok(serde_yaml::Value::Mapping(m)) => (Some(m), body, true),
                _ => (None, body, false),
            };
        }
    }
    (None, t, true)
}

fn fm_str(m: &serde_yaml::Mapping, k: &str) -> String {
    m.get(serde_yaml::Value::String(k.into())).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn refs(body: &str) -> Vec<String> {
    let link = regex::Regex::new(r"\]\(([^)\s#]+)\)").unwrap();
    let tick = regex::Regex::new(r"`((?:scripts|references|assets|templates|examples)/[^`\s]+)`").unwrap();
    let mut v: Vec<String> = link.captures_iter(body).map(|c| c[1].to_string()).filter(|p| !p.contains("://") && !p.starts_with("mailto:")).collect();
    v.extend(tick.captures_iter(body).map(|c| c[1].to_string()));
    v.sort();
    v.dedup();
    v
}

const SECRET: &str = r#"(?i)(sk-[a-z0-9]{20,}|ghp_[a-z0-9]{30,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----|(api[_-]?key|token|password)\s*[:=]\s*['"]?[A-Za-z0-9_\-]{16,})"#;

/// Lint one skill folder. Returns {ok, errors[], warnings[], fixable[]}.
pub fn lint(dir: &Path) -> Value {
    let mut errors: Vec<String> = vec![];
    let mut warns: Vec<String> = vec![];
    let mut fixable: Vec<&str> = vec![];
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
    let Ok(text) = std::fs::read_to_string(dir.join("SKILL.md")) else {
        return json!({"ok": false, "errors": ["SKILL.md missing"], "warnings": [], "fixable": []});
    };
    if text.contains("\r\n") || text.lines().any(|l| l.ends_with(' ') || l.ends_with('\t')) {
        fixable.push("whitespace");
    }
    let (fm, body, parsed) = split(&text);
    if !parsed {
        errors.push("frontmatter is not valid YAML mapping".into());
        fixable.push("frontmatter");
    }
    match &fm {
        None => {
            errors.push("no frontmatter (--- name/description ---)".into());
            fixable.push("frontmatter");
        }
        Some(m) => {
            let name = fm_str(m, "name");
            let desc = fm_str(m, "description");
            if name.is_empty() {
                errors.push("frontmatter.name missing".into());
                fixable.push("name");
            } else if name != kebab(&name) {
                errors.push(format!("name '{name}' is not kebab-case"));
                fixable.push("name");
            } else if !folder.is_empty() && name != folder {
                warns.push(format!("name '{name}' differs from folder '{folder}'"));
                fixable.push("name");
            }
            if desc.trim().is_empty() {
                errors.push("frontmatter.description missing".into());
                fixable.push("description");
            } else {
                if desc.len() < 40 {
                    warns.push("description is short; say what it does AND when to load it".into());
                }
                if desc.len() > 1024 {
                    errors.push("description over 1024 chars".into());
                    fixable.push("description");
                }
                let l = desc.to_lowercase();
                if !["use when", "load when", "when ", "use for", "use this", "for "].iter().any(|k| l.contains(k)) {
                    warns.push("description has no trigger cue ('Use when ...')".into());
                }
            }
        }
    }
    if body.trim().len() < 30 {
        errors.push("body is empty or too short".into());
    }
    let lines = body.lines().count();
    if lines > 500 {
        warns.push(format!("body is {lines} lines; move detail into references/ files"));
    }
    let dead: Vec<String> = refs(&body).into_iter().filter(|r| !dir.join(r).exists()).collect();
    if !dead.is_empty() {
        errors.push(format!("dead file references: {}", dead.join(", ")));
        fixable.push("dead_refs");
    }
    if regex::Regex::new(SECRET).unwrap().is_match(&text) {
        errors.push("looks like a secret is pasted in SKILL.md; use a credential handle instead".into());
    }
    fixable.sort();
    fixable.dedup();
    json!({"ok": errors.is_empty(), "skill": folder, "errors": errors, "warnings": warns, "fixable": fixable})
}

fn derive_description(name: &str, body: &str) -> String {
    let para = body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("```") && !l.starts_with('-'))
        .take(2).collect::<Vec<_>>().join(" ");
    let p = super::clip(&para, 300);
    if p.is_empty() { format!("Use when working on {}.", name.replace('-', " ")) } else { format!("{p} Use when the task involves {}.", name.replace('-', " ")) }
}

fn yaml_scalar(s: &str) -> String {
    let s = s.replace('\n', " ");
    if s.contains(": ") || s.starts_with(['"', '\'', '[', '{', '&', '*', '!', '|', '>', '%', '@', '`']) || s.contains(" #") {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        s
    }
}

pub fn compose(name: &str, description: &str, extra: &serde_yaml::Mapping, body: &str) -> String {
    let mut fm = format!("---\nname: {}\ndescription: {}\n", name, yaml_scalar(description));
    for (k, v) in extra {
        let k = k.as_str().unwrap_or("");
        if k == "name" || k == "description" || k.is_empty() {
            continue;
        }
        if let Ok(y) = serde_yaml::to_string(&serde_yaml::Value::Mapping(std::iter::once((serde_yaml::Value::String(k.into()), v.clone())).collect())) {
            fm.push_str(&y);
        }
    }
    let body: String = body.lines().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n");
    format!("{fm}---\n\n{}\n", body.trim())
}

fn backup(dir: &Path) {
    let p = dir.join("SKILL.md");
    if p.exists() {
        let h = dir.join(".history");
        let _ = std::fs::create_dir_all(&h);
        let _ = std::fs::copy(&p, h.join(format!("SKILL.{}.md", now_s() as i64)));
    }
}

/// Mechanical repair. Returns {repaired: [what], lint: <after>}.
pub fn repair(dir: &Path) -> Result<Value, String> {
    let p = dir.join("SKILL.md");
    let text = std::fs::read_to_string(&p).map_err(|_| "SKILL.md missing".to_string())?;
    let folder = dir.file_name().and_then(|n| n.to_str()).unwrap_or("skill").to_string();
    let (fm, mut body, _) = split(&text);
    let mut done: Vec<String> = vec![];
    let fm = fm.unwrap_or_else(|| {
        done.push("added frontmatter".into());
        serde_yaml::Mapping::new()
    });
    let mut name = fm_str(&fm, "name");
    let k = kebab(if name.is_empty() { &folder } else { &name });
    let target = kebab(&folder);
    if name != target {
        done.push(format!("name '{name}' -> '{target}'"));
        name = target;
    }
    let _ = k;
    let mut desc = fm_str(&fm, "description").replace('\n', " ").trim().to_string();
    if desc.is_empty() {
        desc = derive_description(&name, &body);
        done.push("derived description from body".into());
    }
    if desc.len() > 1024 {
        desc = desc.chars().take(1000).collect::<String>() + "…";
        done.push("shortened description".into());
    }
    for r in refs(&body) {
        if !dir.join(&r).exists() {
            let re = regex::Regex::new(&format!(r"\[([^\]]*)\]\({}\)", regex::escape(&r))).unwrap();
            body = re.replace_all(&body, "$1 (missing file)").to_string();
            body = body.replace(&format!("`{r}`"), &format!("`{r}` (missing file)"));
            done.push(format!("unlinked dead reference {r}"));
        }
    }
    let out = compose(&name, &desc, &fm, &body);
    if out != text {
        if done.is_empty() {
            done.push("normalized whitespace/frontmatter".into());
        }
        backup(dir);
        std::fs::write(&p, &out).map_err(|e| e.to_string())?;
    }
    Ok(json!({"repaired": done, "lint": lint(dir)}))
}

/// Create or update a skill; validates via lint and reports remaining problems.
pub fn author(dir_root: &Path, name: &str, description: &str, body: &str, files: &Value) -> Result<Value, String> {
    let n = kebab(name);
    if n.is_empty() {
        return Err("skill name is empty".into());
    }
    if body.trim().len() < 30 {
        return Err("body too short: give the skill real instructions".into());
    }
    let dir = dir_root.join(&n);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let existed = dir.join("SKILL.md").exists();
    backup(&dir);
    std::fs::write(dir.join("SKILL.md"), compose(&n, description, &serde_yaml::Mapping::new(), body)).map_err(|e| e.to_string())?;
    for (rel, content) in files.as_object().into_iter().flatten() {
        let rp = Path::new(rel);
        if rp.is_absolute() || rel.contains("..") {
            return Err(format!("file path {rel} must be relative inside the skill"));
        }
        let fp = dir.join(rp);
        if let Some(pd) = fp.parent() {
            std::fs::create_dir_all(pd).map_err(|e| e.to_string())?;
        }
        std::fs::write(&fp, content.as_str().unwrap_or("")).map_err(|e| e.to_string())?;
    }
    Ok(json!({"skill": n, "path": dir.display().to_string(), "updated": existed, "lint": lint(&dir)}))
}

/// Every skill folder under the given roots with its lint status.
pub fn audit(roots: &[PathBuf]) -> Vec<Value> {
    let mut v = vec![];
    for r in roots {
        for e in std::fs::read_dir(r).into_iter().flatten().flatten() {
            if e.path().join("SKILL.md").exists() {
                let l = lint(&e.path());
                v.push(json!({"skill": l["skill"], "root": r.display().to_string(), "ok": l["ok"],
                              "errors": l["errors"].as_array().map(|a| a.len()).unwrap_or(0), "warnings": l["warnings"].as_array().map(|a| a.len()).unwrap_or(0)}));
            }
        }
    }
    v
}
