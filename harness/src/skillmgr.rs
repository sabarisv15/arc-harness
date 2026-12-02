//! R6 (2026-11-28): skills management as in the Claude apps' Customize > Skills (Claude Help Center
//! docs/reference/anthropic-raw/inv/raw/APP/ha-12512180.txt): turn a skill on or off (:11, 87: "Disabled skills won't
//! be available to Claude"), upload a custom skill as a ZIP of one skill folder with its SKILL.md (:22-30), delete an
//! uploaded skill (:89-96; built-in ones cannot be deleted), and read a skill's files (:82-86 the skill details).
//!
//! Where: `<data_dir>/skills_user/<name>/` (uploaded skills) and `<data_dir>/skills_state.json` {"disabled": [...]}.
//! Upload checks (OWASP File Upload cheat sheet, the same source as zipxml.rs SA-I1): at most MAX_ZIP bytes, at most
//! MAX_FILES files, no absolute path, drive letter, `..` or backslash trick in a name, no symbolic link, exactly one
//! skill folder (or SKILL.md at the top), a total unpacked size cap, and the files land in a temporary folder first
//! and are moved into place only when every check passed.

use crate::config::Settings;
use crate::zipxml::Zip;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Claude's upload limit for chat files (ha-8241126.txt:32) used for skill ZIPs too.
pub const MAX_ZIP: usize = 30 * 1024 * 1024;
pub const MAX_FILES: usize = 200;
pub const MAX_UNPACKED: u64 = 100 * 1024 * 1024;
/// GET /skills/{name}/file returns text files up to this size
pub const MAX_FILE_TEXT: u64 = 1024 * 1024;

pub fn user_dir(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("skills_user")
}

fn state_file(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("skills_state.json")
}

/// The skill names the user switched off.
pub fn disabled(s: &Settings) -> Vec<String> {
    std::fs::read_to_string(state_file(s)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("disabled").and_then(Value::as_array).cloned()).unwrap_or_default()
        .into_iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

pub fn set_enabled(s: &Settings, name: &str, enabled: bool) -> Result<(), String> {
    let mut d = disabled(s);
    d.retain(|x| x != name);
    if !enabled {
        d.push(name.to_string());
    }
    let p = state_file(s);
    std::fs::create_dir_all(&s.paths.data_dir).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&json!({"disabled": d})).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// Windows reserved device stems (case-insensitive) that must not be used as skill names or archive parts.
fn is_win_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let u = stem.to_ascii_uppercase();
    matches!(
        u.as_str(),
        "CON" | "PRN" | "AUX" | "NUL"
            | "COM1" | "COM2" | "COM3" | "COM4" | "COM5" | "COM6" | "COM7" | "COM8" | "COM9"
            | "LPT1" | "LPT2" | "LPT3" | "LPT4" | "LPT5" | "LPT6" | "LPT7" | "LPT8" | "LPT9"
    )
}

/// A skill name an upload may use: letters, digits, '-', '_', '.', at most 64, not starting/ending with '.', not a Windows device name.
pub fn name_ok(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && !n.starts_with('.')
        && !n.ends_with('.')
        && !is_win_reserved(n)
        && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// One part of an archive path that is safe to write (no `..`, no drive, no device trick).
fn part_ok(p: &str) -> bool {
    !p.is_empty()
        && p != "."
        && p != ".."
        && !p.contains(':')
        && !p.contains('\\')
        && !p.chars().any(|c| c.is_control())
        && !p.ends_with(' ')
        && !p.ends_with('.')
        && !is_win_reserved(p)
}

#[derive(Debug, PartialEq)]
pub struct InstallError(pub u16, pub String);

/// Check and unpack an uploaded skill ZIP into the user skills folder. `taken` = names of skills that are not the
/// user's own (built-in, plugin): an upload may not use one. Returns the skill's name.
pub fn install_zip(s: &Settings, bytes: &[u8], taken: &[String]) -> Result<String, InstallError> {
    let bad = |m: String| InstallError(400, m);
    if bytes.len() > MAX_ZIP {
        return Err(InstallError(413, format!("the ZIP is larger than {} MB", MAX_ZIP >> 20)));
    }
    let z = Zip::from_bytes(bytes.to_vec()).map_err(|e| bad(format!("not a ZIP file: {e}")))?;
    let mut files: Vec<(String, Vec<String>)> = vec![];
    let mut total = 0u64;
    for name in z.namelist() {
        if name.starts_with("__MACOSX/") || name.ends_with('/') {
            if name.ends_with('/') && name.split('/').filter(|p| !p.is_empty()).any(|p| !part_ok(p)) {
                return Err(bad(format!("unsafe folder name in the ZIP: {name}")));
            }
            continue;
        }
        if name.starts_with('/') || name.contains('\\') {
            return Err(bad(format!("unsafe path in the ZIP: {name}")));
        }
        let parts: Vec<String> = name.split('/').map(String::from).collect();
        if parts.iter().any(|p| !part_ok(p)) {
            return Err(bad(format!("unsafe path in the ZIP: {name}")));
        }
        if z.is_symlink(&name) {
            return Err(bad(format!("the ZIP holds a symbolic link ({name}); skills may contain only plain files")));
        }
        total = total.saturating_add(z.size_of(&name).unwrap_or(0));
        if total > MAX_UNPACKED {
            return Err(InstallError(413, format!("the ZIP unpacks to more than {} MB", MAX_UNPACKED >> 20)));
        }
        if parts.last().is_some_and(|f| f == ".DS_Store") {
            continue;
        }
        files.push((name, parts));
        if files.len() > MAX_FILES {
            return Err(bad(format!("the ZIP has more than {MAX_FILES} files")));
        }
    }
    if files.is_empty() {
        return Err(bad("the ZIP is empty".into()));
    }
    // one skill folder: SKILL.md at the top, or every file under one folder that has SKILL.md
    let top_skill = files.iter().any(|(_, p)| p.len() == 1 && p[0] == "SKILL.md");
    let prefix: Option<String> = if top_skill { None } else {
        let first = files[0].1[0].clone();
        if files.iter().any(|(_, p)| p.len() < 2 || p[0] != first) {
            return Err(bad("the ZIP must hold one skill folder (with its SKILL.md inside), not several files or folders".into()));
        }
        if !files.iter().any(|(_, p)| p.len() == 2 && p[1] == "SKILL.md") {
            return Err(bad(format!("{first}/SKILL.md is missing")));
        }
        Some(first)
    };
    let skill_md_name = match &prefix { Some(p) => format!("{p}/SKILL.md"), None => "SKILL.md".to_string() };
    let md = z.read(&skill_md_name).map_err(|e| bad(format!("SKILL.md could not be read: {e}")))?;
    let fm = crate::skills::parse_frontmatter(&String::from_utf8_lossy(&md));
    let name = fm.get("name").filter(|n| !n.is_empty()).cloned().or(prefix.clone()).unwrap_or_default();
    if !name_ok(&name) {
        return Err(bad(format!("skill name {name:?} is not allowed (letters, digits, '-', '_', '.', at most 64)")));
    }
    if fm.get("description").is_none_or(|d| d.trim().is_empty()) {
        return Err(bad("SKILL.md needs a description in its frontmatter (Claude uses it to decide when to load the skill)".into()));
    }
    if taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        return Err(InstallError(409, format!("a built-in skill is already called {name}; rename the skill in its SKILL.md")));
    }
    let root = user_dir(s);
    std::fs::create_dir_all(&root).map_err(|e| InstallError(500, e.to_string()))?;
    let tmp = root.join(format!(".tmp-{}", uuid::Uuid::new_v4().simple()));
    let write = || -> Result<(), InstallError> {
        // P3-16: enforce MAX_UNPACKED against actual inflated bytes, not spoofable central-directory sizes
        let mut actual_total: u64 = 0;
        for (zname, parts) in &files {
            let rel: Vec<&String> = if prefix.is_some() { parts[1..].iter().collect() } else { parts.iter().collect() };
            let mut dst = tmp.clone();
            for p in rel {
                dst.push(p);
            }
            if !dst.starts_with(&tmp) {
                return Err(bad(format!("unsafe path in the ZIP: {zname}")));
            }
            if let Some(d) = dst.parent() {
                std::fs::create_dir_all(d).map_err(|e| bad(e.to_string()))?;
            }
            let data = z.read(zname).map_err(bad)?;
            actual_total = actual_total.saturating_add(data.len() as u64);
            if actual_total > MAX_UNPACKED {
                return Err(InstallError(413, format!("the ZIP unpacks to more than {} MB", MAX_UNPACKED >> 20)));
            }
            std::fs::write(&dst, data).map_err(|e| bad(e.to_string()))?;
        }
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let dst = root.join(&name);
    if dst.exists() {
        // re-uploading replaces the user's own skill of that name (ha-12512180.txt:96 "add the skill again")
        let _ = std::fs::remove_dir_all(&dst);
    }
    std::fs::rename(&tmp, &dst).map_err(|e| {
        let _ = std::fs::remove_dir_all(&tmp);
        InstallError(500, e.to_string())
    })?;
    Ok(name)
}

/// Remove an uploaded skill's folder (only from the user skills folder).
pub fn delete(s: &Settings, dir: &Path) -> Result<(), String> {
    let root = crate::sandbox::resolve(&user_dir(s));
    let d = crate::sandbox::resolve(dir);
    if d == root || !d.starts_with(&root) {
        return Err("not an uploaded skill".into());
    }
    std::fs::remove_dir_all(&d).map_err(|e| e.to_string())
}

/// The files of a skill folder: relative path ('/' separators) and size, at most 500; symlinks are not followed.
pub fn files(dir: &Path) -> Vec<Value> {
    fn walk(base: &Path, d: &Path, out: &mut Vec<Value>) {
        let mut ents: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        ents.sort_by_key(|e| e.file_name());
        for e in ents {
            if out.len() >= 500 {
                return;
            }
            let Ok(ft) = e.file_type() else { continue };
            let p = e.path();
            if ft.is_symlink() || e.file_name() == "__pycache__" {
                continue;
            }
            if ft.is_dir() {
                walk(base, &p, out);
            } else if ft.is_file() {
                let rel = p.strip_prefix(base).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                out.push(json!({"path": rel, "size": e.metadata().map(|m| m.len()).unwrap_or(0)}));
            }
        }
    }
    let mut out = vec![];
    walk(dir, dir, &mut out);
    out
}

/// One text file of a skill folder (path relative to it, no `..`, no symlink, at most MAX_FILE_TEXT, not binary).
pub fn file_text(dir: &Path, rel: &str) -> Result<String, (u16, String)> {
    let rel = rel.trim().trim_start_matches('/');
    let parts: Vec<&str> = rel.split(['/', '\\']).collect();
    if rel.is_empty() || parts.iter().any(|p| !part_ok(p)) {
        return Err((400, format!("not a file of this skill: {rel}")));
    }
    let p = parts.iter().fold(dir.to_path_buf(), |acc, x| acc.join(x));
    let meta = std::fs::symlink_metadata(&p).map_err(|_| (404, format!("no such file: {rel}")))?;
    if !meta.is_file() {
        return Err((400, format!("not a file of this skill: {rel}")));
    }
    let (root, real) = (crate::sandbox::resolve(dir), crate::sandbox::resolve(&p));
    if !real.starts_with(&root) {
        return Err((400, format!("not a file of this skill: {rel}")));
    }
    if meta.len() > MAX_FILE_TEXT {
        return Err((413, format!("{rel} is larger than {} KB", MAX_FILE_TEXT >> 10)));
    }
    let b = std::fs::read(&p).map_err(|e| (500, e.to_string()))?;
    if b.contains(&0) {
        return Err((415, format!("{rel} is not a text file")));
    }
    Ok(String::from_utf8_lossy(&b).into_owned())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// A stored (method 0) ZIP with the given (name, data, unix mode) entries.
    pub fn zip_of(entries: &[(&str, &[u8], u32)]) -> Vec<u8> {
        let mut out = vec![];
        let mut cd = vec![];
        for (name, data, mode) in entries {
            let off = out.len() as u32;
            let crc = crc32(data);
            let mut h = vec![];
            h.write_all(&0x04034b50u32.to_le_bytes()).unwrap();
            h.write_all(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
            h.write_all(&crc.to_le_bytes()).unwrap();
            h.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
            h.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
            h.write_all(&(name.len() as u16).to_le_bytes()).unwrap();
            h.write_all(&0u16.to_le_bytes()).unwrap();
            h.write_all(name.as_bytes()).unwrap();
            out.extend(h);
            out.extend_from_slice(data);
            let mut c = vec![];
            c.write_all(&0x02014b50u32.to_le_bytes()).unwrap();
            c.write_all(&[20, 3, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
            c.write_all(&crc.to_le_bytes()).unwrap();
            c.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
            c.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
            c.write_all(&(name.len() as u16).to_le_bytes()).unwrap();
            c.write_all(&[0, 0, 0, 0, 0, 0, 0, 0]).unwrap();
            c.write_all(&(mode << 16).to_le_bytes()).unwrap();
            c.write_all(&off.to_le_bytes()).unwrap();
            c.write_all(name.as_bytes()).unwrap();
            cd.extend(c);
        }
        let cd_off = out.len() as u32;
        out.extend(&cd);
        out.write_all(&0x06054b50u32.to_le_bytes()).unwrap();
        out.write_all(&[0, 0, 0, 0]).unwrap();
        out.write_all(&(entries.len() as u16).to_le_bytes()).unwrap();
        out.write_all(&(entries.len() as u16).to_le_bytes()).unwrap();
        out.write_all(&(cd.len() as u32).to_le_bytes()).unwrap();
        out.write_all(&cd_off.to_le_bytes()).unwrap();
        out.write_all(&[0, 0]).unwrap();
        out
    }

    fn crc32(d: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for b in d {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            }
        }
        !c
    }

    fn settings(tag: &str) -> (Settings, PathBuf) {
        let d = std::env::temp_dir().join(format!("arc-skillmgr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut s = Settings::default();
        s.paths.data_dir = d.display().to_string();
        (s, d)
    }

    const MD: &[u8] = b"---\nname: my-skill\ndescription: does a thing\n---\nBody.";

    #[test]
    fn install_checks_and_unpacks_one_folder() {
        let (s, d) = settings("inst");
        let z = zip_of(&[("my-skill/SKILL.md", MD, 0o100644), ("my-skill/scripts/a.py", b"print(1)", 0o100644)]);
        assert_eq!(install_zip(&s, &z, &[]), Ok("my-skill".into()));
        let dir = user_dir(&s).join("my-skill");
        assert!(dir.join("scripts/a.py").is_file());
        let f = files(&dir);
        assert_eq!(f.len(), 2, "{f:?}");
        assert_eq!(file_text(&dir, "scripts/a.py").unwrap(), "print(1)");
        assert!(file_text(&dir, "../x").is_err());
        // the registry loads it as a user skill; switching it off leaves it out
        let reg = crate::skills::SkillRegistry::new(&d.join("none")).with_user_dir(&user_dir(&s));
        assert!(reg.get("my-skill").is_some_and(|k| k.source == crate::skills::SkillSource::User));
        set_enabled(&s, "my-skill", false).unwrap();
        assert_eq!(disabled(&s), vec!["my-skill".to_string()]);
        assert!(reg.without(&disabled(&s)).get("my-skill").is_none());
        let rows = reg.ui_rows_with(&disabled(&s));
        assert_eq!((rows[0]["source"].clone(), rows[0]["enabled"].clone()), (json!("user"), json!(false)));
        set_enabled(&s, "my-skill", true).unwrap();
        assert!(disabled(&s).is_empty());
        // a built-in name is refused; delete removes only user folders
        assert_eq!(install_zip(&s, &z, &["my-skill".into()]).unwrap_err().0, 409);
        assert!(delete(&s, &d).is_err());
        delete(&s, &dir).unwrap();
        assert!(!dir.exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn install_refuses_traversal_symlinks_and_loose_files() {
        let (s, d) = settings("bad");
        for z in [zip_of(&[("../evil/SKILL.md", MD, 0o100644)]),
                  zip_of(&[("my-skill/SKILL.md", MD, 0o100644), ("my-skill/link", b"/etc/passwd", 0o120777)]),
                  zip_of(&[("a/SKILL.md", MD, 0o100644), ("b/x.txt", b"x", 0o100644)]),
                  zip_of(&[("my-skill/readme.txt", b"x", 0o100644)]),
                  zip_of(&[("C:x/SKILL.md", MD, 0o100644)]),
                  zip_of(&[("my-skill/SKILL.md", b"---\nname: ok\n---\nno description", 0o100644)])] {
            let e = install_zip(&s, &z, &[]).unwrap_err();
            assert_eq!(e.0, 400, "{e:?}");
        }
        let many: Vec<(String, Vec<u8>)> = (0..=MAX_FILES).map(|i| (format!("my-skill/f{i}.txt"), b"x".to_vec())).collect();
        let mut ents: Vec<(&str, &[u8], u32)> = vec![("my-skill/SKILL.md", MD, 0o100644)];
        ents.extend(many.iter().map(|(n, b)| (n.as_str(), b.as_slice(), 0o100644)));
        assert_eq!(install_zip(&s, &zip_of(&ents), &[]).unwrap_err().0, 400);
        assert!(!user_dir(&s).join("evil").exists() && !d.join("evil").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}
