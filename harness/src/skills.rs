//! Skill registry (port of harness/skills.py): skills/<name>/SKILL.md with YAML frontmatter (name, description,
//! paths, metadata.arcnave-depends) + body; the catalog goes into the system prompt, the body loads on demand.
//!
//! Change from Python (SK1): a skill whose `name` is not a plain folder-style name (letters, digits, '-', '_', '.')
//! is left out. Python used the name as a folder under the copy root, so `name: ../x` would have copied the skill
//! outside it (the skills folder is the harness's own, so this was a robustness gap, not an open hole).

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PATHS_FILE: &str = ".arcnave-paths";
const SKIP: [&str; 2] = [PATHS_FILE, "__pycache__"];

#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub depends: Vec<String>,
    pub scripts: Vec<String>,
    pub references: Vec<String>,
    pub paths: Vec<String>,
}

fn fm_split(text: &str) -> Option<(&str, usize)> {
    // ^---\s*\n(.*?)\n---\s*\n  (re.S)
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"(?s)\A---\s*\n(.*?)\n---\s*\n").unwrap());
    r.captures(text).map(|c| (c.get(1).unwrap().as_str(), c.get(0).unwrap().end()))
}

/// Path.read_text(encoding="utf-8-sig"): BOM dropped and universal newlines (\r\n and \r become \n).
pub fn read_text(p: &Path) -> String {
    let t = std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let t = t.strip_prefix('\u{feff}').unwrap_or(&t);
    t.replace("\r\n", "\n").replace('\r', "\n")
}

impl Skill {
    pub fn body(&self) -> String {
        let text = read_text(&self.path.join("SKILL.md"));
        match fm_split(&text) {
            Some((_, end)) => text[end..].to_string(),
            None => text,
        }
    }
}

/// A `paths` glob as a regex: `**/` any folders (or none), `*` and `?` stay inside one folder; anchored both ends.
pub fn glob_re(pattern: &str) -> regex::Regex {
    let c: Vec<char> = pattern.chars().collect();
    let mut out = String::from("^");
    let mut i = 0;
    while i < c.len() {
        if c[i..].starts_with(&['*', '*', '/']) {
            out.push_str("(?:.*/)?");
            i += 3;
        } else if c[i..].starts_with(&['*', '*']) {
            out.push_str(".*");
            i += 2;
        } else if c[i] == '*' {
            out.push_str("[^/]*");
            i += 1;
        } else if c[i] == '?' {
            out.push_str("[^/]");
            i += 1;
        } else {
            out.push_str(&regex::escape(&c[i].to_string()));
            i += 1;
        }
    }
    out.push_str(r"\z");
    regex::RegexBuilder::new(&out).dot_matches_new_line(true).build().unwrap()
}

fn py_str_value(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Null => "None".into(),
        serde_yaml::Value::Bool(b) => if *b { "True".into() } else { "False".into() },
        serde_yaml::Value::Number(n) => n.to_string(),
        serde_yaml::Value::String(s) => s.clone(),
        other => serde_yaml::to_string(other).unwrap_or_default().trim().to_string(),
    }
}

/// A frontmatter value as one line (a YAML list becomes "a, b").
fn flat(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::Sequence(s) => s.iter().map(|x| py_str_value(x).trim().to_string()).filter(|x| !x.is_empty())
            .collect::<Vec<_>>().join(", "),
        serde_yaml::Value::Null => String::new(),
        other => py_str_value(other).split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

/// The frontmatter as flat strings; `metadata:` keys as "metadata.<key>". YAML first, then the line parser.
pub fn parse_frontmatter(text: &str) -> BTreeMap<String, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut fm = BTreeMap::new();
    let Some((block, _)) = fm_split(text) else { return fm };
    if let Ok(serde_yaml::Value::Mapping(m)) = serde_yaml::from_str::<serde_yaml::Value>(block) {
        for (k, v) in m {
            let k = py_str_value(&k);
            if let serde_yaml::Value::Mapping(inner) = &v {
                fm.insert(k.clone(), String::new());
                for (k2, v2) in inner {
                    fm.insert(format!("{k}.{}", py_str_value(k2)), flat(v2));
                }
            } else {
                fm.insert(k, flat(&v));
            }
        }
        return fm;
    }
    let mut parent = String::new();
    for line in block.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim().trim_matches('"').trim_matches('\'');
        if (line.starts_with(' ') || line.starts_with('\t')) && !parent.is_empty() {
            fm.insert(format!("{parent}.{}", k.trim()), v.to_string());
            continue;
        }
        parent = if v.is_empty() { k.trim().to_string() } else { String::new() };
        fm.insert(k.trim().to_string(), v.to_string());
    }
    fm
}

fn rel_posix(p: &Path, base: &Path) -> String {
    p.strip_prefix(base).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>().join("/")).unwrap_or_default()
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk_files(&p, out),
            Ok(_) if p.is_file() => out.push(p),
            _ => {}
        }
    }
}

/// The files of a skill folder other than SKILL.md, relative with '/'; past `limit`, one `folder/ (N files)` entry
/// per top-level folder.
pub fn resource_list(skill_dir: &Path, limit: usize) -> Vec<String> {
    let mut all = vec![];
    walk_files(skill_dir, &mut all);
    let mut files: Vec<String> = all.iter().filter(|p| p.file_name().map(|n| n != "SKILL.md").unwrap_or(false))
        .map(|p| rel_posix(p, skill_dir)).filter(|r| !r.split('/').any(|part| SKIP.contains(&part))).collect();
    files.sort();
    if files.len() <= limit {
        return files;
    }
    let mut order: Vec<String> = vec![];
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for f in &files {
        let top = match f.split_once('/') { Some((t, _)) => format!("{t}/"), None => f.clone() };
        if !count.contains_key(&top) {
            order.push(top.clone());
        }
        *count.entry(top).or_default() += 1;
    }
    order.into_iter().map(|k| if k.ends_with('/') { format!("{k} ({} files)", count[&k]) } else { k }).collect()
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn safe_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && n.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
}

#[derive(Debug, Clone, Default)]
pub struct SkillRegistry {
    pub root: PathBuf,
    skills: Vec<Skill>,
}

impl SkillRegistry {
    pub fn new(root: &Path) -> Self {
        let mut r = Self { root: root.to_path_buf(), skills: vec![] };
        r.reload();
        r
    }

    pub fn reload(&mut self) {
        self.skills.clear();
        let Ok(rd) = std::fs::read_dir(&self.root) else { return };
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        // Python sorts Paths; on Windows path order ignores case
        dirs.sort_by_key(|d| { let s = d.to_string_lossy().into_owned(); if cfg!(windows) { s.to_lowercase() } else { s } });
        for d in dirs {
            let f = d.join("SKILL.md");
            if !d.is_dir() || !f.exists() {
                continue;
            }
            let fm = parse_frontmatter(&read_text(&f));
            let dname = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let name = fm.get("name").filter(|n| !n.is_empty()).cloned().unwrap_or(dname);
            if !safe_name(&name) {
                continue; // SK1
            }
            let desc = fm.get("description").cloned().unwrap_or_default();
            let raw = fm.get("metadata.arcnave-depends").filter(|v| !v.is_empty()).or_else(|| fm.get("depends"))
                .cloned().unwrap_or_default();
            let depends: Vec<String> = raw.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            let scripts = if d.join("scripts").exists() { names_in(&d.join("scripts")) } else { vec![] };
            let references = if d.join("references").exists() { names_in(&d.join("references")) } else { vec![] };
            let mut raw_paths = fm.get("paths").cloned().unwrap_or_default();
            if raw_paths.is_empty() && d.join(PATHS_FILE).exists() {
                raw_paths = read_text(&d.join(PATHS_FILE)).trim().to_string();
            }
            let paths: Vec<String> = raw_paths.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            if let Some(pos) = self.skills.iter().position(|s| s.name == name) {
                self.skills.remove(pos); // a later folder with the same name replaces the earlier (Python dict)
            }
            self.skills.push(Skill { name, description: desc, path: d, depends, scripts, references, paths });
        }
        let names: Vec<String> = self.names();
        self.skills.retain(|s| s.depends.iter().all(|x| names.contains(x)));
    }

    pub fn get(&self, name: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.name == name)
    }

    pub fn names(&self) -> Vec<String> {
        self.skills.iter().map(|s| s.name.clone()).collect()
    }

    pub fn all(&self) -> &[Skill] {
        &self.skills
    }

    /// Skills whose `paths` globs match any of these /work-relative paths.
    pub fn for_paths(&self, rel: &[String]) -> Vec<String> {
        self.skills.iter().filter(|s| s.paths.iter().any(|g| { let r = glob_re(g); rel.iter().any(|p| r.is_match(p)) }))
            .map(|s| s.name.clone()).collect()
    }

    /// Copy the whole skill folder to `root`/<name> (or <workdir>/.skills/<name>), without the paths file.
    pub fn materialize(&self, name: &str, workdir: &str, root: Option<&Path>) -> std::io::Result<()> {
        let Some(sk) = self.get(name) else { return Ok(()) };
        let dst = root.map(Path::to_path_buf).unwrap_or_else(|| Path::new(workdir).join(".skills")).join(name);
        copy_tree(&sk.path, &dst)
    }
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)?.flatten() {
        let n = e.file_name();
        if SKIP.contains(&n.to_string_lossy().as_ref()) {
            continue;
        }
        let (s, d) = (e.path(), dst.join(&n));
        if e.file_type()?.is_dir() {
            copy_tree(&s, &d)?;
        } else {
            std::fs::copy(&s, &d)?;
        }
    }
    Ok(())
}

pub fn skill_names_json(r: Option<&SkillRegistry>) -> Value {
    Value::Array(r.map(|r| r.names()).unwrap_or_default().into_iter().map(Value::String).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn golden() -> Value {
        serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2b.json")).unwrap()
    }

    #[test]
    fn registry_matches_python_on_the_real_skills() {
        let root = Path::new(r"D:\arcnave\harness\skills");
        if !root.exists() {
            return;
        }
        let g = golden();
        let r = SkillRegistry::new(root);
        let want = g["skills"].as_array().unwrap();
        assert_eq!(r.all().len(), want.len());
        for (s, w) in r.all().iter().zip(want) {
            assert_eq!(s.name, w["name"].as_str().unwrap());
            assert_eq!(s.description, w["description"].as_str().unwrap(), "{}", s.name);
            assert_eq!(json!(s.depends), w["depends"]);
            assert_eq!(json!(s.paths), w["paths"], "{}", s.name);
            assert_eq!(json!(s.scripts), w["scripts"]);
            assert_eq!(json!(s.references), w["references"]);
            assert_eq!(json!(resource_list(&s.path, 40)), w["resources"], "{}", s.name);
        }
        for c in g["for_paths"].as_array().unwrap() {
            let p: Vec<String> = c["paths"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            assert_eq!(json!(r.for_paths(&p)), c["out"], "{p:?}");
        }
    }

    #[test]
    fn glob_regex_behaviour() {
        let r = glob_re("**/*.py");
        assert!(r.is_match("a.py") && r.is_match("x/y/a.py") && !r.is_match("a.pyc"));
        assert!(glob_re("docs/*/pages/*.md").is_match("docs/a1/pages/001.md"));
        assert!(!glob_re("*.md").is_match("x/a.md"));
        assert!(glob_re("a?c").is_match("abc") && !glob_re("a?c").is_match("a/c"));
    }

    #[test]
    fn frontmatter_yaml_and_fallback() {
        let fm = parse_frontmatter("---\nname: pdf\ndescription: >\n  Read and\n  make PDFs\npaths:\n  - '**/*.pdf'\n  - x.md\nmetadata:\n  arcnave-depends: a, b\n---\nbody");
        assert_eq!(fm["description"], "Read and make PDFs");
        assert_eq!(fm["paths"], "**/*.pdf, x.md");
        assert_eq!(fm["metadata.arcnave-depends"], "a, b");
        let bad = parse_frontmatter("---\nname: x\ndescription: a: b: [\n---\n");
        assert_eq!(bad["name"], "x");
    }
}
