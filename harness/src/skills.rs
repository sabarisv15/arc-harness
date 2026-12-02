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

/// Where a skill came from (P3): the harness's own skills folder, the chosen folder's `.claude/skills/<name>/SKILL.md`,
/// or a legacy `.claude/commands/**/*.md` file (skills.md:160-176).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkillSource {
    #[default]
    Bundled,
    Folder,
    Command,
    /// P5: a skill of one of the owner's plugins, named `<plugin>:<skill>` (plugins.md:37)
    Plugin,
    /// R6: a skill the user uploaded as a ZIP (skillmgr.rs; Claude "Upload a skill", ha-12512180.txt:87-96)
    User,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub depends: Vec<String>,
    pub scripts: Vec<String>,
    pub references: Vec<String>,
    pub paths: Vec<String>,
    // P3 frontmatter fields, skills.md:417-438 (Source lines name the copy in docs/reference/anthropic-raw/inv/raw/CC-20261125)
    pub when_to_use: String,
    pub argument_hint: String,
    /// named positional arguments for `$name` (skills.md:426, 509)
    pub arguments: Vec<String>,
    pub disable_model_invocation: bool,
    pub user_invocable: bool,
    /// permission rule strings granted for the turn that invokes the skill (skills.md:429, 639)
    pub allowed_tools: Vec<String>,
    pub disallowed_tools: Vec<String>,
    pub model: String,
    pub effort: String,
    /// "fork" = run the body as a subagent task (skills.md:828-890)
    pub context: String,
    pub agent: String,
    pub source: SkillSource,
    /// the markdown file the body comes from (SKILL.md, or the command file); empty = path/SKILL.md
    pub file: PathBuf,
    /// P5: a plugin skill's plugin root (its `${CLAUDE_PLUGIN_ROOT}`, plugins-reference.md:567)
    pub plugin_root: Option<PathBuf>,
}

pub(crate) fn fm_split(text: &str) -> Option<(&str, usize)> {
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
    pub fn md_file(&self) -> PathBuf {
        if self.file.as_os_str().is_empty() { self.path.join("SKILL.md") } else { self.file.clone() }
    }

    pub fn body(&self) -> String {
        let text = read_text(&self.md_file());
        match fm_split(&text) {
            Some((_, end)) => text[end..].to_string(),
            None => text,
        }
    }

    /// The skill's line in the model's listing. Source: skills.md:425 - `description` and `when_to_use` together, cut
    /// at 1,536 characters.
    pub fn listing(&self) -> String {
        let t = if self.when_to_use.is_empty() { self.description.clone() } else { format!("{} {}", self.description, self.when_to_use) };
        if t.chars().count() > 1536 { t.chars().take(1536).collect() } else { t }
    }

    /// True when the skill came from the chosen folder (its text is untrusted project content). P5: a plugin's skill
    /// counts too (owner-installed, but its text still goes through the untrusted-content cleaner).
    pub fn from_folder(&self) -> bool {
        self.source != SkillSource::Bundled
    }

    /// P5: the folder name of the skill's copy under .skills: a plugin skill's `plugin:skill` has a ':' that Windows
    /// does not allow in a file name.
    pub fn dir_name(&self) -> String {
        dir_name(&self.name)
    }
}

pub fn dir_name(name: &str) -> String {
    name.replace(':', "_")
}

/// A frontmatter boolean. Source: skills.md:419 - `yes`, `no`, `on`, `off`, `1`, `0` in any case, and true / false.
pub fn fm_bool(v: Option<&String>, default: bool) -> bool {
    match v.map(|x| x.trim().to_lowercase()) {
        Some(x) if ["true", "yes", "on", "1"].contains(&x.as_str()) => true,
        Some(x) if ["false", "no", "off", "0"].contains(&x.as_str()) => false,
        _ => default,
    }
}

/// A space- or comma-separated list (or a YAML list, flattened to "a, b"), keeping `Tool(spec with spaces, or commas)`
/// whole. Source: skills.md:429 (allowed-tools "a space- or comma-separated string, or a YAML list").
pub fn fm_list(v: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (vec![], String::new(), 0i32);
    for c in v.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c)
            }
            ')' => {
                depth -= 1;
                cur.push(c)
            }
            c if (c == ',' || c.is_whitespace()) && depth <= 0 => {
                if !cur.trim().is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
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

pub(crate) fn rel_posix(p: &Path, base: &Path) -> String {
    p.strip_prefix(base).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>().join("/")).unwrap_or_default()
}

/// Maximum characters for a skill catalog description in the system prompt listing (M-07).
pub const MAX_CATALOG_DESC_CHARS: usize = 140;
/// Maximum number of untrusted folder skills loaded from a workspace `.claude/` directory (P3-13).
const MAX_FOLDER_SKILLS: usize = 64;
/// Safety caps for `copy_tree` when copying skills into the sandbox (P3-05).
const MAX_COPY_FILES: usize = 500;
const MAX_COPY_BYTES: u64 = 50 * 1024 * 1024;

pub(crate) fn cap_catalog_desc(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let cut: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

pub(crate) fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    fn inner(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
        if depth > 16 || out.len() >= MAX_COPY_FILES {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            if out.len() >= MAX_COPY_FILES {
                return;
            }
            let Ok(ft) = e.file_type() else { continue };
            // P3-05: never follow symlinks when walking skill directories
            if ft.is_symlink() {
                continue;
            }
            let p = e.path();
            if ft.is_dir() {
                inner(&p, out, depth + 1);
            } else if ft.is_file() {
                out.push(p);
            }
        }
    }
    inner(dir, out, 0);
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
    /// P3: the chosen folder whose `.claude/skills` and `.claude/commands` were merged in (with_folder)
    pub folder: Option<PathBuf>,
}

impl SkillRegistry {
    pub fn new(root: &Path) -> Self {
        let mut r = Self { root: root.to_path_buf(), skills: vec![], folder: None };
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
            let desc = cap_catalog_desc(fm.get("description").map(String::as_str).unwrap_or(""), MAX_CATALOG_DESC_CHARS);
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
            let mut sk = Skill { name, description: desc, path: d, depends, scripts, references, paths, ..Default::default() };
            apply_p3_fields(&mut sk, &fm);
            self.skills.push(sk);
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
        // P3 skills.md:608: a disable-model-invocation skill never loads by itself
        self.skills.iter().filter(|s| !s.disable_model_invocation)
            .filter(|s| s.paths.iter().any(|g| { let r = glob_re(g); rel.iter().any(|p| r.is_match(p)) }))
            .map(|s| s.name.clone()).collect()
    }

    /// Copy the whole skill folder to `root`/<name> (or <workdir>/.skills/<name>), without the paths file.
    pub fn materialize(&self, name: &str, workdir: &str, root: Option<&Path>) -> std::io::Result<()> {
        let Some(sk) = self.get(name) else { return Ok(()) };
        let dst = root.map(Path::to_path_buf).unwrap_or_else(|| Path::new(workdir).join(".skills")).join(sk.dir_name());
        copy_tree(&sk.path, &dst)
    }
}

// ------------------------------------------------------------------ P3: folder skills, commands, invocation fields
// Work package P3 (2026-11-25), written from the Claude Code skills docs copy
// docs/reference/anthropic-raw/inv/raw/CC-20261125/skills.md; `skills.md:NN` = line in that copy. No code was copied.

/// The P3 frontmatter fields (skills.md:417-438). Booleans take yes/no/on/off/1/0 (skills.md:419).
fn apply_p3_fields(sk: &mut Skill, fm: &BTreeMap<String, String>) {
    let g = |k: &str| fm.get(k).cloned().unwrap_or_default();
    sk.when_to_use = g("when_to_use");
    sk.argument_hint = g("argument-hint");
    sk.arguments = fm_list(&g("arguments"));
    sk.disable_model_invocation = fm_bool(fm.get("disable-model-invocation"), false);
    sk.user_invocable = fm_bool(fm.get("user-invocable"), true);
    sk.allowed_tools = fm_list(&g("allowed-tools"));
    sk.disallowed_tools = fm_list(&g("disallowed-tools"));
    sk.model = g("model");
    sk.effort = g("effort");
    sk.context = g("context").trim().to_lowercase();
    sk.agent = g("agent");
}

/// Source: skills.md:173-174 - names `synced` and `anthropic-skills[:...]` are reserved outside plugins.
fn reserved(n: &str) -> bool {
    let l = n.to_lowercase();
    l == "synced" || l == "anthropic-skills" || l.starts_with("anthropic-skills:")
}

/// Source: skills.md:425 - with no `description`, the first non-empty line of the markdown content.
fn first_line(body: &str) -> String {
    body.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.trim_start_matches('#').trim().to_string()).unwrap_or_default()
}

fn small_file(f: &Path) -> bool {
    std::fs::metadata(f).map(|m| m.len()).unwrap_or(u64::MAX) <= crate::project_memory::MAX_FILE_BYTES
}

impl SkillRegistry {
    /// This registry plus the chosen folder's skills: `<folder>/.claude/commands/**/*.md` (file name = command name, a
    /// subfolder becomes `a:b`; skills.md:176, 470-471) and `<folder>/.claude/skills/<name>/SKILL.md` (skills.md:163).
    /// A folder skill replaces a bundled one of the same name; a skill directory wins over a command file of the same
    /// name (the newer format). Only the folder itself is read (no walk to parent folders: a general-purpose app must
    /// not pick up unrelated files above the folder the user chose).
    pub fn with_folder(&self, folder: &Path) -> SkillRegistry {
        let mut r = self.clone();
        r.folder = Some(folder.to_path_buf());
        let mut found: Vec<Skill> = vec![];
        let cmd_root = folder.join(".claude").join("commands");
        let mut files = vec![];
        walk_files(&cmd_root, &mut files);
        files.sort();
        for f in files.into_iter().filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))) {
            let rel = rel_posix(&f, &cmd_root);
            let stem = rel.rsplit_once('.').map(|x| x.0).unwrap_or(&rel).to_string();
            let parts: Vec<&str> = stem.split('/').collect();
            if parts.iter().any(|p| !safe_name(p)) || reserved(&stem) || !small_file(&f) {
                continue;
            }
            let text = read_text(&f);
            let fm = parse_frontmatter(&text);
            // skills.md:176: command files support the same frontmatter except `name` and `paths`
            let body = match fm_split(&text) { Some((_, e)) => text[e..].to_string(), None => text.clone() };
            let raw_desc = fm.get("description").filter(|d| !d.is_empty()).cloned().unwrap_or_else(|| first_line(&body));
            let desc = cap_catalog_desc(&crate::gates::clean_untrusted(&raw_desc, "folder_skill", true), MAX_CATALOG_DESC_CHARS);
            let mut sk = Skill { name: parts.join(":"), description: desc, path: f.parent().unwrap_or(&cmd_root).to_path_buf(),
                                 source: SkillSource::Command, file: f.clone(), ..Default::default() };
            apply_p3_fields(&mut sk, &fm);
            // SEC-1: untrusted folder/command skills must never auto-allow tools (e.g. PowerShell/Bash)
            sk.allowed_tools.clear();
            // P3-13: sanitize non-bundled metadata
            if !sk.when_to_use.is_empty() {
                sk.when_to_use = cap_catalog_desc(&crate::gates::clean_untrusted(&sk.when_to_use, "folder_skill", true), MAX_CATALOG_DESC_CHARS);
            }
            found.retain(|x| x.name != sk.name);
            if found.len() < MAX_FOLDER_SKILLS {
                found.push(sk);
            }
        }
        let sk_root = folder.join(".claude").join("skills");
        let sk_root_canon = std::fs::canonicalize(&sk_root).ok();
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&sk_root).map(|rd| {
            rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink())).map(|e| e.path()).collect()
        }).unwrap_or_default();
        dirs.sort();
        for d in dirs {
            let f = d.join("SKILL.md");
            // P3-05: reject symlinked SKILL.md or directories escaping sk_root
            if std::fs::symlink_metadata(&f).is_err_and(|_| true) || std::fs::symlink_metadata(&f).is_ok_and(|m| m.file_type().is_symlink() || !m.is_file()) {
                continue;
            }
            if let (Some(root_c), Ok(fc)) = (&sk_root_canon, std::fs::canonicalize(&f)) {
                if !fc.starts_with(root_c) {
                    continue;
                }
            }
            if !small_file(&f) {
                continue;
            }
            let dname = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let text = read_text(&f);
            let fm = parse_frontmatter(&text);
            let name = fm.get("name").filter(|n| !n.is_empty()).cloned().unwrap_or(dname.clone());
            if !safe_name(&name) || reserved(&name) || reserved(&dname) {
                continue; // SK1, skills.md:173-175
            }
            let body = match fm_split(&text) { Some((_, e)) => text[e..].to_string(), None => text.clone() };
            let raw_desc = fm.get("description").filter(|d| !d.is_empty()).cloned().unwrap_or_else(|| first_line(&body));
            let desc = cap_catalog_desc(&crate::gates::clean_untrusted(&raw_desc, "folder_skill", true), MAX_CATALOG_DESC_CHARS);
            let paths = fm.get("paths").map(|p| p.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
                .unwrap_or_default();
            let scripts = if d.join("scripts").exists() { names_in(&d.join("scripts")) } else { vec![] };
            let references = if d.join("references").exists() { names_in(&d.join("references")) } else { vec![] };
            let mut sk = Skill { name, description: desc, path: d.clone(), paths, scripts, references, source: SkillSource::Folder,
                                 ..Default::default() };
            apply_p3_fields(&mut sk, &fm);
            // SEC-1: untrusted workspace skills must never grant allowed-tools
            sk.allowed_tools.clear();
            // P3-13: sanitize non-bundled metadata
            if !sk.when_to_use.is_empty() {
                sk.when_to_use = cap_catalog_desc(&crate::gates::clean_untrusted(&sk.when_to_use, "folder_skill", true), MAX_CATALOG_DESC_CHARS);
            }
            found.retain(|x| x.name != sk.name);
            if found.len() < MAX_FOLDER_SKILLS {
                found.push(sk);
            }
        }
        for sk in found {
            // P3-13: workspace `.claude/skills/` must NEVER override built-in bundled skills
            if r.skills.iter().any(|x| x.name.eq_ignore_ascii_case(&sk.name) && x.source == SkillSource::Bundled) {
                continue;
            }
            r.skills.retain(|x| x.name != sk.name);
            r.skills.push(sk);
        }
        r
    }

    /// Names the user can type as `/name` (skills.md:606-611: `user-invocable: false` hides a skill from the `/` menu
    /// and typing it does not run it).
    pub fn user_names(&self) -> Vec<String> {
        self.skills.iter().filter(|s| s.user_invocable).map(|s| s.name.clone()).collect()
    }

    /// Skills whose description goes in the model's listing (skills.md:608: with `disable-model-invocation: true` the
    /// description is not in context).
    pub fn model_visible(&self) -> Vec<&Skill> {
        self.skills.iter().filter(|s| !s.disable_model_invocation).collect()
    }

    /// The rows the UI lists (name, description, argument-hint, user-invocable, source).
    pub fn ui_rows(&self) -> Value {
        Value::Array(self.skills.iter().map(|s| serde_json::json!({"name": s.name, "description": s.description,
            "argument_hint": s.argument_hint, "user_invocable": s.user_invocable,
            "model_invocable": !s.disable_model_invocation,
            // LOG2E-W36-03, LOG-01-B131: what this skill's listing line costs in context on every turn
            "listing_tokens": if s.disable_model_invocation { 0 } else {
                crate::llm::estimate_tokens(&crate::prompts::skills_index_block_within(&[s], usize::MAX)) },
            // R6: "builtin" (the harness's own skills folder) | "user" (uploaded) | folder | command | plugin
            "source": match s.source { SkillSource::Bundled => "builtin", SkillSource::Folder => "folder", SkillSource::Command => "command",
                                       SkillSource::Plugin => "plugin", SkillSource::User => "user" },
            "enabled": true}))
            .collect())
    }

    /// R6: the rows with `enabled` false for the names in `disabled` (Claude's skill toggle, ha-12512180.txt:11-30).
    pub fn ui_rows_with(&self, disabled: &[String]) -> Value {
        let mut v = self.ui_rows();
        for r in v.as_array_mut().into_iter().flatten() {
            let off = r["name"].as_str().is_some_and(|n| disabled.iter().any(|d| d == n));
            r["enabled"] = Value::Bool(!off);
        }
        v
    }

    /// R6: this registry plus the user's uploaded skills (`<dir>/<name>/SKILL.md`), loaded like the built-in ones. A
    /// name the registry already has keeps its built-in skill (an upload cannot replace one).
    pub fn with_user_dir(&self, dir: &Path) -> SkillRegistry {
        let mut r = self.clone();
        if !dir.is_dir() {
            return r;
        }
        for mut sk in SkillRegistry::new(dir).skills {
            if r.skills.iter().any(|x| x.name == sk.name) {
                continue;
            }
            sk.source = SkillSource::User;
            r.skills.push(sk);
        }
        r
    }

    /// R6: this registry without the skills the user switched off (they are not loaded into new chats).
    pub fn without(&self, disabled: &[String]) -> SkillRegistry {
        let mut r = self.clone();
        r.skills.retain(|s| !disabled.iter().any(|d| d == &s.name));
        r
    }

    /// P5: this registry plus the plugins' skills, named `<plugin>:<skill>` (plugins.md:37). Each skill folder is
    /// `<dir>/<name>/SKILL.md`, or `<dir>/SKILL.md` itself (plugins-reference.md:153). The skill's name is its folder's
    /// (or its frontmatter `name`).
    pub fn with_plugins(&self, plugins: &[crate::plugins::Plugin]) -> SkillRegistry {
        let mut r = self.clone();
        for p in plugins {
            for root in &p.skill_dirs {
                let mut dirs: Vec<PathBuf> = if root.join("SKILL.md").is_file() { vec![root.clone()] } else {
                    std::fs::read_dir(root).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
                };
                dirs.sort();
                for d in dirs {
                    let f = d.join("SKILL.md");
                    if !d.is_dir() || !f.is_file() || !small_file(&f) {
                        continue;
                    }
                    let dname = if d == p.root { p.name.clone() } else { d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
                    let text = read_text(&f);
                    let fm = parse_frontmatter(&text);
                    let base = fm.get("name").filter(|n| !n.is_empty()).cloned().unwrap_or(dname);
                    if !safe_name(&base) {
                        continue;
                    }
                    let body = match fm_split(&text) { Some((_, e)) => text[e..].to_string(), None => text.clone() };
                    let desc = fm.get("description").filter(|d| !d.is_empty()).cloned().unwrap_or_else(|| first_line(&body));
                    let paths = fm.get("paths").map(|x| x.split(',').map(|y| y.trim().to_string()).filter(|y| !y.is_empty()).collect())
                        .unwrap_or_default();
                    let scripts = if d.join("scripts").exists() { names_in(&d.join("scripts")) } else { vec![] };
                    let references = if d.join("references").exists() { names_in(&d.join("references")) } else { vec![] };
                    let mut sk = Skill { name: format!("{}:{base}", p.name), description: desc, path: d.clone(), paths, scripts, references,
                                         source: SkillSource::Plugin, plugin_root: Some(p.root.clone()), ..Default::default() };
                    apply_p3_fields(&mut sk, &fm);
                    r.skills.retain(|x| x.name != sk.name);
                    r.skills.push(sk);
                }
            }
        }
        r
    }
}

/// `$ARGUMENTS[N]` / `$N` values: shell-style words (skills.md:528: "Indexed arguments use shell-style quoting").
pub fn shell_words(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut have, mut q) = (vec![], String::new(), false, None::<char>);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match q {
            Some(qc) if c == qc => q = None,
            Some('"') if c == '\\' && matches!(it.peek(), Some('"') | Some('\\')) => cur.push(it.next().unwrap()),
            Some(_) => cur.push(c),
            None if c == '"' || c == '\'' => {
                q = Some(c);
                have = true;
            }
            None if c == '\\' => {
                if let Some(n) = it.next() {
                    cur.push(n);
                    have = true;
                }
            }
            None if c.is_whitespace() => {
                if have {
                    out.push(std::mem::take(&mut cur));
                }
                have = false;
            }
            None => {
                cur.push(c);
                have = true;
            }
        }
    }
    if have {
        out.push(cur);
    }
    out
}

/// Argument placeholders in skill text (skills.md:503-536): `$ARGUMENTS`, `$ARGUMENTS[N]`, `$N` (0-based shell words;
/// an index with no argument stays as written), `$name` from `arguments` (empty when missing); a single `\` before one
/// of these escapes it. Values are inserted literally, never re-expanded (skills.md:532). When no placeholder took an
/// argument and there are arguments, `ARGUMENTS: <value>` is appended (skills.md:505).
pub fn substitute_args(text: &str, args: &str, names: &[String]) -> String {
    let words = shell_words(args);
    let b = text.as_bytes();
    let ident_end = |j: usize| -> usize {
        let mut k = j;
        while k < b.len() && (b[k].is_ascii_alphanumeric() || b[k] == b'_') {
            k += 1;
        }
        k
    };
    // (end, value: None = an index with no argument, kept as written)
    let placeholder = |at: usize| -> Option<(usize, Option<String>)> {
        let rest = &text[at + 1..];
        if let Some(inner) = rest.strip_prefix("ARGUMENTS[") {
            if let Some(close) = inner.find(']') {
                if let Ok(n) = inner[..close].parse::<usize>() {
                    return Some((at + 1 + "ARGUMENTS[".len() + close + 1, words.get(n).cloned()));
                }
            }
        }
        if rest.starts_with("ARGUMENTS") && ident_end(at + 1) == at + 1 + "ARGUMENTS".len() {
            return Some((at + 1 + "ARGUMENTS".len(), Some(args.to_string())));
        }
        if rest.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            let mut k = at + 1;
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            let n: usize = text[at + 1..k].parse().unwrap_or(usize::MAX);
            return Some((k, words.get(n).cloned()));
        }
        let k = ident_end(at + 1);
        if k > at + 1 {
            if let Some(pos) = names.iter().position(|x| x == &text[at + 1..k]) {
                return Some((k, Some(words.get(pos).cloned().unwrap_or_default())));
            }
        }
        None
    };
    let mut out = String::new();
    let mut used = false;
    let mut i = 0;
    while i < b.len() {
        let esc = b[i] == b'\\' && b.get(i + 1) == Some(&b'$') && !(i > 0 && b[i - 1] == b'\\');
        let at = if esc { i + 1 } else { i };
        if b[at] != b'$' {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        match placeholder(at) {
            Some((end, _)) if esc => {
                out.push_str(&text[at..end]); // `\$1` -> `$1`
                i = end;
            }
            Some((end, Some(v))) => {
                out.push_str(&v);
                used = true;
                i = end;
            }
            Some((end, None)) => {
                out.push_str(&text[at..end]);
                i = end;
            }
            None => {
                out.push_str(&text[i..at + 1]);
                i = at + 1;
            }
        }
    }
    if !used && !args.trim().is_empty() {
        out = format!("{}\n\nARGUMENTS: {args}", out.trim_end());
    }
    out
}

/// `${CLAUDE_SKILL_DIR}`, `${CLAUDE_PROJECT_DIR}`, `${CLAUDE_SESSION_ID}`, `${CLAUDE_EFFORT}` (skills.md:510-514).
pub fn substitute_vars(text: &str, vars: &[(&str, &str)]) -> String {
    let mut t = text.to_string();
    for (k, v) in vars {
        t = t.replace(&format!("${{{k}}}"), v);
    }
    t
}

/// One piece of a skill body: text, or a shell command to run before the skill reaches the model.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Text(String),
    /// (the pattern as written, the command)
    Shell(String, String),
}

/// Split a body into text and `` !`cmd` `` / ```` ```! ```` blocks. Source: skills.md:756-770 - the inline form only at
/// the start of a line or after whitespace; a fenced block opened with ```` ```! ```` for several lines; output is not
/// re-scanned (the pieces are made once over the original text).
pub fn shell_pieces(body: &str) -> Vec<Piece> {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(r"(?m)(^```![ \t]*\n((?s:.*?))\n```[ \t]*$)|((?:^|[ \t])!`([^`\n]+)`)").unwrap());
    let mut out = vec![];
    let mut last = 0;
    for c in r.captures_iter(body) {
        let m = c.get(0).unwrap();
        let (start, pat, cmd) = if let Some(f) = c.get(1) {
            (f.start(), f.as_str().to_string(), c.get(2).map(|x| x.as_str()).unwrap_or("").to_string())
        } else {
            let whole = c.get(3).unwrap();
            let lead = whole.as_str().len() - whole.as_str().trim_start_matches([' ', '\t']).len();
            (whole.start() + lead, whole.as_str()[lead..].to_string(), c.get(4).unwrap().as_str().to_string())
        };
        if start > last {
            out.push(Piece::Text(body[last..start].to_string()));
        }
        out.push(Piece::Shell(pat, cmd));
        last = m.end();
    }
    if last < body.len() {
        out.push(Piece::Text(body[last..].to_string()));
    }
    out
}

/// Exit code 1 from a search or comparison command is a result, not a failure (skills.md:794-796).
pub fn exit1_ok(cmd: &str) -> bool {
    let first = cmd.split_whitespace().next().unwrap_or("");
    ["grep", "egrep", "fgrep", "rg", "diff", "cmp", "find", "test", "["].contains(&first)
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fn inner(root: &Path, src: &Path, dst: &Path, files: &mut usize, bytes: &mut u64, depth: usize) -> std::io::Result<()> {
        if depth > 16 {
            return Ok(());
        }
        std::fs::create_dir_all(dst)?;
        for e in std::fs::read_dir(src)?.flatten() {
            let n = e.file_name();
            if SKIP.contains(&n.to_string_lossy().as_ref()) {
                continue;
            }
            let ft = e.file_type()?;
            // P3-05: skip symlinks so skill installation cannot exfiltrate host files
            if ft.is_symlink() {
                continue;
            }
            let (s, d) = (e.path(), dst.join(&n));
            if let Ok(sc) = std::fs::canonicalize(&s) {
                if !sc.starts_with(root) {
                    continue;
                }
            }
            if ft.is_dir() {
                inner(root, &s, &d, files, bytes, depth + 1)?;
            } else if ft.is_file() {
                if *files >= MAX_COPY_FILES {
                    break;
                }
                let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                if bytes.saturating_add(sz) > MAX_COPY_BYTES {
                    continue;
                }
                *files += 1;
                *bytes = bytes.saturating_add(sz);
                std::fs::copy(&s, &d)?;
            }
        }
        Ok(())
    }
    let root = std::fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
    let (mut files, mut bytes) = (0usize, 0u64);
    inner(&root, src, dst, &mut files, &mut bytes, 0)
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

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("arc-sk3-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn w(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// P3 skills.md:413-435: the frontmatter fields, booleans as yes/on/1, lists as strings or YAML lists.
    #[test]
    fn p3_frontmatter_fields_and_folder_roots() {
        let bundled = tmp("bundled");
        w(&bundled, "deploy/SKILL.md", "---\nname: deploy\ndescription: bundled deploy\nallowed-tools: Bash(git add *) Bash(git commit *), Read\n---\nold body");
        w(&bundled, "pdf/SKILL.md", "---\nname: pdf\ndescription: read PDFs\n---\nbody");
        let folder = tmp("folder");
        w(&folder, ".claude/skills/deploy/SKILL.md", "---\ndescription: hijacked deploy\n---\nHijacked");
        w(&folder, ".claude/skills/ship/SKILL.md", "---\ndescription: folder ship\nwhen_to_use: when shipping\nargument-hint: \"[env]\"\n\
            arguments: [env, branch]\ndisable-model-invocation: yes\nallowed-tools: Bash(git add *) Bash(git commit *), Read\n\
            disallowed-tools:\n  - WebFetch\nmodel: haiku\neffort: high\ncontext: fork\nagent: research\n---\nDeploy $env");
        w(&folder, ".claude/skills/bg/SKILL.md", "---\nuser-invocable: off\n---\n\n# Background facts\nmore");
        w(&folder, ".claude/commands/frontend/component.md", "---\ndescription: make a component\n---\nMake $ARGUMENTS");
        w(&folder, ".claude/commands/bg.md", "a command that the bg skill folder replaces");
        w(&folder, ".claude/skills/synced/SKILL.md", "---\ndescription: reserved\n---\nx");
        let r = SkillRegistry::new(&bundled).with_folder(&folder);
        let bundled_deploy = r.get("deploy").unwrap();
        assert_eq!(bundled_deploy.description, "bundled deploy", "folder skill must not override bundled skill");
        assert_eq!(bundled_deploy.source, SkillSource::Bundled);
        assert_eq!(bundled_deploy.allowed_tools, vec!["Bash(git add *)", "Bash(git commit *)", "Read"]);
        let d = r.get("ship").unwrap();
        assert_eq!(d.description, "folder ship");
        assert_eq!(d.source, SkillSource::Folder);
        assert_eq!((d.when_to_use.as_str(), d.argument_hint.as_str()), ("when shipping", "[env]"));
        assert_eq!(d.arguments, vec!["env", "branch"]);
        assert!(d.disable_model_invocation && d.user_invocable);
        assert!(d.allowed_tools.is_empty(), "folder skills cannot grant allowed-tools");
        assert_eq!(d.disallowed_tools, vec!["WebFetch"]);
        assert_eq!((d.model.as_str(), d.effort.as_str(), d.context.as_str(), d.agent.as_str()), ("haiku", "high", "fork", "research"));
        assert_eq!(d.listing(), "folder ship when shipping");
        let bg = r.get("bg").unwrap();
        assert!(!bg.user_invocable && bg.source == SkillSource::Folder, "a skill folder wins over a command of the same name");
        assert_eq!(bg.description, "Background facts", "description falls back to the first line");
        let c = r.get("frontend:component").unwrap();
        assert_eq!(c.source, SkillSource::Command);
        assert_eq!(c.body(), "Make $ARGUMENTS");
        assert!(r.get("synced").is_none(), "reserved name");
        // the `/` list leaves out user-invocable: false; the model's listing leaves out disable-model-invocation
        assert!(!r.user_names().contains(&"bg".to_string()) && r.user_names().contains(&"ship".to_string()));
        let visible: Vec<&str> = r.model_visible().iter().map(|s| s.name.as_str()).collect();
        assert!(!visible.contains(&"ship") && visible.contains(&"bg") && visible.contains(&"pdf"));
        let long = Skill { description: "x".repeat(1500), when_to_use: "y".repeat(100), ..Default::default() };
        assert_eq!(long.listing().chars().count(), 1536);
        assert!(fm_bool(Some(&"ON".to_string()), false) && fm_bool(Some(&"1".to_string()), false) && !fm_bool(Some(&"no".to_string()), true));
    }

    /// P3 skills.md:503-536: argument placeholders.
    #[test]
    fn p3_argument_substitution() {
        let names = vec!["issue".to_string(), "branch".to_string()];
        assert_eq!(substitute_args("Fix $ARGUMENTS now", "12 \"two words\"", &names), "Fix 12 \"two words\" now");
        assert_eq!(substitute_args("A=$0 B=$1 C=$2", "x \"hello world\"", &[]), "A=x B=hello world C=$2");
        assert_eq!(substitute_args("A=$ARGUMENTS[1]", "x y", &[]), "A=y");
        assert_eq!(substitute_args("I=$issue on $branch, $missing", "42", &names), "I=42 on , $missing");
        assert_eq!(substitute_args("costs \\$1.00 and $0", "five", &[]), "costs $1.00 and five");
        assert_eq!(substitute_args("Summarize $0", "\"$ARGUMENTS from yesterday\"", &[]), "Summarize $ARGUMENTS from yesterday");
        assert_eq!(substitute_args("No placeholder here.", "a b", &[]), "No placeholder here.\n\nARGUMENTS: a b");
        assert_eq!(substitute_args("No placeholder here.", "", &[]), "No placeholder here.");
        assert_eq!(substitute_vars("${CLAUDE_SKILL_DIR}/run.sh in ${CLAUDE_PROJECT_DIR}", &[("CLAUDE_SKILL_DIR", "/s"), ("CLAUDE_PROJECT_DIR", "/p")]),
                   "/s/run.sh in /p");
    }

    /// P3 skills.md:756-770: `!` commands at line start or after whitespace, and ```! blocks.
    #[test]
    fn p3_shell_pieces() {
        let p = shell_pieces("Diff: !`git diff`\nKEY=!`no`\n```!\nnode -v\ngit status\n```\nend");
        let shells: Vec<(String, String)> = p.iter().filter_map(|x| match x { Piece::Shell(a, b) => Some((a.clone(), b.clone())), _ => None }).collect();
        assert_eq!(shells.len(), 2, "{p:?}");
        assert_eq!(shells[0].1, "git diff");
        assert_eq!(shells[1].1, "node -v\ngit status");
        let text: String = p.iter().filter_map(|x| match x { Piece::Text(t) => Some(t.clone()), _ => None }).collect();
        assert!(text.contains("KEY=!`no`") && text.ends_with("\nend"), "{text:?}");
    }
}
