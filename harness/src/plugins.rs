//! P5 (2026-11-25): the owner's plugin folders, `<data_dir>/plugins/<plugin>/`. Written from the Claude Code docs
//! copies docs/reference/anthropic-raw/inv/raw/CC-20261125/plugins.md and plugins-reference.md (`plugins.md:NN`,
//! `plugins-reference.md:NN` = lines there); no code was copied.
//!
//! A plugin is a folder of components with an optional manifest `.claude-plugin/plugin.json`; without one the name is
//! the folder's (plugins-reference.md:30, 120-124). Its `name` namespaces everything (plugins-reference.md:140):
//! skills run as `<plugin>:<skill>` (plugins.md:37), agents are `<plugin>:<agent>`, MCP servers are
//! `plugin:<plugin>:<server>` with tools `mcp__plugin_<plugin>_<server>__<tool>` (mcp.md:825-833). Components at the
//! plugin root: `skills/<n>/SKILL.md`, `agents/*.md`, `hooks/hooks.json` (with its top-level "hooks" wrapper,
//! plugins-reference.md:261), `.mcp.json`. Manifest component keys: `skills` adds to the default folder, `agents`
//! replaces it, `hooks` and `mcpServers` merge (plugins-reference.md:409-414); every path starts with `./` and stays
//! inside the plugin root (plugins-reference.md:392-403).
//!
//! The owner installs these folders, so they are trusted (no approval prompt), but their text still goes through the
//! untrusted-content cleaner (skills and agents load as non-bundled content; their skills' !`cmd` lines follow
//! `skill_shell_execution`, which runs only bundled skills' commands by default).
//!
//! Skipped in v1: marketplaces and install / update, `userConfig` and `${user_config.*}`, `defaultEnabled`,
//! `dependencies`, `commands/` and the `commands` key, LSP servers, output styles, themes, monitors, workflows, mods,
//! MCP bundles (.mcpb / .dxt) and remote MCP servers, CLAUDE_PLUGIN_ROOT in a hook's process environment (it is
//! substituted in the hook's command and args, plugins-reference.md:563).

use crate::config::Settings;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// One loaded plugin.
#[derive(Debug, Clone, Default)]
pub struct Plugin {
    pub name: String,
    pub root: PathBuf,
    /// `${CLAUDE_PLUGIN_DATA}`: `<data_dir>/plugin-data/<id>` (plugins-reference.md:556)
    pub data: PathBuf,
    /// folders to scan for skills (each a folder of `<name>/SKILL.md` folders, or one folder with SKILL.md)
    pub skill_dirs: Vec<PathBuf>,
    pub agent_files: Vec<PathBuf>,
    /// hook config (event -> matcher groups) with the plugin's path variables substituted
    pub hooks: BTreeMap<String, Vec<Value>>,
    /// MCP server entries by the plugin's own server key (a later one replaces an earlier, plugins-reference.md:304)
    pub mcp: Vec<(String, Value)>,
    pub warnings: Vec<String>,
}

/// One MCP server of a plugin, for mcp.rs.
#[derive(Debug, Clone)]
pub struct PluginServer {
    pub plugin: String,
    pub server: String,
    pub entry: Value,
    pub root: PathBuf,
    pub data: PathBuf,
}

pub fn plugins_dir(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("plugins")
}

/// Source: plugins-reference.md:556 - `<id>` with every character other than a letter, digit, `_` or `-` as `-`.
pub fn data_dir_for(data_root: &Path, name: &str) -> PathBuf {
    data_root.join(name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' }).collect::<String>())
}

fn valid_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

fn read_json(p: &Path) -> Result<Value, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let t = String::from_utf8_lossy(&b);
    serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: not valid JSON ({e})", p.display()))
}

/// A manifest component path. Source: plugins-reference.md:392-403 - relative to the plugin root and starting with
/// `./` (`skills` also takes "."); it must resolve inside the root and exist.
pub fn comp_path(root: &Path, raw: &str, key: &str, dot_ok: bool) -> Result<PathBuf, String> {
    let r = raw.trim();
    let rel = if dot_ok && (r == "." || r == "./") {
        ""
    } else if let Some(x) = r.strip_prefix("./") {
        x
    } else {
        return Err(format!("{key} path {raw:?} must start with ./"));
    };
    if rel.split(['/', '\\']).any(|p| p == "..") || Path::new(rel).is_absolute() || rel.contains(':') {
        return Err(format!("{key} path escapes plugin directory: {raw}"));
    }
    let p = root.join(rel);
    if !p.exists() {
        return Err(format!("{key} path not found: {raw}"));
    }
    // a link inside the plugin that points outside it escapes too
    match (std::fs::canonicalize(&p), std::fs::canonicalize(root)) {
        (Ok(a), Ok(b)) if a.starts_with(&b) => Ok(p),
        _ => Err(format!("{key} path escapes plugin directory: {raw}")),
    }
}

/// A manifest value that is one path or a list of them (strings only).
fn path_list(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    }
}

/// `${CLAUDE_PLUGIN_ROOT}` and `${CLAUDE_PLUGIN_DATA}` in a text (plugins-reference.md:549-573).
pub fn expand_root(t: &str, root: &Path, data: &Path) -> String {
    t.replace("${CLAUDE_PLUGIN_ROOT}", &root.display().to_string()).replace("${CLAUDE_PLUGIN_DATA}", &data.display().to_string())
}

/// Hook handlers get the plugin's path variables in `command` and `args` (plugins-reference.md:563).
fn expand_hooks(map: &mut BTreeMap<String, Vec<Value>>, root: &Path, data: &Path) {
    for groups in map.values_mut() {
        for g in groups.iter_mut() {
            for h in g.get_mut("hooks").and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(Value::String(c)) = h.get_mut("command") {
                    *c = expand_root(c, root, data);
                }
                for a in h.get_mut("args").and_then(Value::as_array_mut).into_iter().flatten() {
                    if let Value::String(x) = a {
                        *x = expand_root(x, root, data);
                    }
                }
            }
        }
    }
}

fn merge_hooks(into: &mut BTreeMap<String, Vec<Value>>, events: &Value, src: &str, warnings: &mut Vec<String>) {
    let Some(m) = events.as_object() else {
        warnings.push(format!("{src}: hooks must be an object of events"));
        return;
    };
    for (ev, groups) in m {
        match groups.as_array() {
            Some(a) => into.entry(ev.clone()).or_default().extend(a.iter().cloned()),
            None => warnings.push(format!("{src}: hooks.{ev} must be a list")),
        }
    }
}

/// A hooks file: the event map inside a top-level "hooks" key; a file without the wrapper fails to load
/// (plugins-reference.md:261).
fn hooks_file(p: &Path, into: &mut BTreeMap<String, Vec<Value>>, warnings: &mut Vec<String>) {
    match read_json(p) {
        Ok(v) => match v.get("hooks") {
            Some(ev) => merge_hooks(into, ev, &p.display().to_string(), warnings),
            None => warnings.push(format!("{}: a hooks file needs the top-level \"hooks\" key; not loaded", p.display())),
        },
        Err(e) => warnings.push(e),
    }
}

fn mcp_add(into: &mut Vec<(String, Value)>, entries: Vec<(String, Value)>) {
    for (k, v) in entries {
        into.retain(|(n, _)| n != &k);
        into.push((k, v));
    }
}

/// Check that a default path inside `dir` is not a symlink and resolves within `dir` (P3-15).
fn safe_default_path(dir: &Path, rel: &str, expect_dir: bool) -> Option<PathBuf> {
    let p = comp_path(dir, rel, rel, expect_dir).ok()?;
    if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    Some(p)
}

/// Load one plugin folder.
pub fn load_dir(dir: &Path, data_root: &Path) -> Result<Plugin, String> {
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mf = dir.join(".claude-plugin").join("plugin.json");
    let manifest = if mf.exists() {
        let safe_mf = comp_path(dir, "./.claude-plugin/plugin.json", "manifest", false)?;
        if std::fs::symlink_metadata(&safe_mf).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!("{}: manifest must not be a symlink", mf.display()));
        }
        read_json(&safe_mf)?
    } else {
        Value::Null
    };
    if !manifest.is_null() && !manifest.is_object() {
        return Err(format!("{}: the manifest must be an object", mf.display()));
    }
    let name = manifest.get("name").and_then(Value::as_str).map(String::from).unwrap_or(folder);
    if !valid_name(&name) {
        return Err(format!("plugin {name:?} in {}: the name may hold letters, digits, '-', '_' and '.' only", dir.display()));
    }
    let data = data_dir_for(data_root, &name);
    let mut p = Plugin { name: name.clone(), root: dir.to_path_buf(), data: data.clone(), ..Default::default() };
    let src = |k: &str| format!("plugin {name}: {k}");
    // skills: the default folder plus the manifest's (plugins-reference.md:153, 410-413)
    if let Some(sd) = safe_default_path(dir, "./skills", true) {
        p.skill_dirs.push(sd);
    }
    for raw in manifest.get("skills").map(path_list).unwrap_or_default() {
        match comp_path(dir, &raw, "skills", true) {
            Ok(x) if !p.skill_dirs.contains(&x) => p.skill_dirs.push(x),
            Ok(_) => {}
            Err(e) => p.warnings.push(src(&e)),
        }
    }
    // agents: the manifest's files replace the default folder (plugins-reference.md:154, 409)
    match manifest.get("agents") {
        Some(v) => {
            for raw in path_list(v) {
                match comp_path(dir, &raw, "agents", false) {
                    Ok(x) if x.is_file() && x.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) => p.agent_files.push(x),
                    Ok(_) => p.warnings.push(src(&format!("agents path {raw} is not a .md file (directories are not accepted)"))),
                    Err(e) => p.warnings.push(src(&e)),
                }
            }
        }
        None => {
            if let Some(adir) = safe_default_path(dir, "./agents", true) {
                let root_c = std::fs::canonicalize(dir).ok();
                let mut files: Vec<PathBuf> = std::fs::read_dir(&adir).map(|rd| {
                    rd.flatten()
                        .filter(|e| e.file_type().is_ok_and(|t| t.is_file() && !t.is_symlink()))
                        .map(|e| e.path())
                        .filter(|f| {
                            f.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
                                && root_c.as_ref().is_none_or(|rc| std::fs::canonicalize(f).is_ok_and(|fc| fc.starts_with(rc)))
                        })
                        .collect()
                }).unwrap_or_default();
                files.sort();
                p.agent_files = files;
            }
        }
    }
    // hooks: hooks/hooks.json first, then what the manifest declares (plugins-reference.md:259-263, 414)
    let mut hooks = BTreeMap::new();
    if let Some(hf) = safe_default_path(dir, "./hooks/hooks.json", false) {
        hooks_file(&hf, &mut hooks, &mut p.warnings);
    }
    let decl = match manifest.get("hooks") {
        Some(Value::Array(a)) => a.clone(),
        Some(v) => vec![v.clone()],
        None => vec![],
    };
    for d in decl {
        match d {
            Value::String(raw) => match comp_path(dir, &raw, "hooks", false) {
                Ok(f) if std::fs::canonicalize(&f).ok() != std::fs::canonicalize(dir.join("hooks").join("hooks.json")).ok() => {
                    hooks_file(&f, &mut hooks, &mut p.warnings)
                }
                Ok(_) => {} // the default file, already loaded
                Err(e) => p.warnings.push(src(&e)),
            },
            // an inline object is the event map itself, with no wrapper (plugins-reference.md:261)
            Value::Object(_) => merge_hooks(&mut hooks, &d, &src("manifest hooks"), &mut p.warnings),
            _ => p.warnings.push(src("hooks entries must be paths or objects")),
        }
    }
    expand_hooks(&mut hooks, dir, &data);
    p.hooks = hooks;
    // MCP servers: .mcp.json first, then the manifest's, a later name replacing an earlier (plugins-reference.md:304)
    if let Some(mp) = safe_default_path(dir, "./.mcp.json", false) {
        match read_json(&mp) {
            Ok(v) => mcp_add(&mut p.mcp, crate::mcp::server_map(&v, true)),
            Err(e) => p.warnings.push(e),
        }
    }
    let decl = match manifest.get("mcpServers") {
        Some(Value::Array(a)) => a.clone(),
        Some(v) => vec![v.clone()],
        None => vec![],
    };
    for d in decl {
        match d {
            Value::String(raw) if raw.ends_with(".mcpb") || raw.ends_with(".dxt") || raw.starts_with("https://") => {
                p.warnings.push(src(&format!("MCP bundle {raw} skipped (bundles are not supported here)")));
            }
            Value::String(raw) => match comp_path(dir, &raw, "mcpServers", false).and_then(|f| read_json(&f)) {
                Ok(v) => mcp_add(&mut p.mcp, crate::mcp::server_map(&v, true)),
                Err(e) => p.warnings.push(src(&e)),
            },
            Value::Object(m) => mcp_add(&mut p.mcp, m.into_iter().collect()),
            _ => p.warnings.push(src("mcpServers entries must be paths or objects")),
        }
    }
    if manifest.get("commands").is_some() || dir.join("commands").is_dir() {
        p.warnings.push(src("commands are not loaded here (put them in skills/)"));
    }
    Ok(p)
}

/// Every enabled plugin under `<data_dir>/plugins`, sorted by folder; warnings for the ones that did not load.
pub fn load(s: &Settings) -> (Vec<Plugin>, Vec<String>) {
    if !s.plugins_enabled {
        return (vec![], vec![]);
    }
    let root = plugins_dir(s);
    let data_root = Path::new(&s.paths.data_dir).join("plugin-data");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.sort();
    let (mut out, mut warnings): (Vec<Plugin>, Vec<String>) = (vec![], vec![]);
    let off = user_disabled(s); // R8: switched off from the app (POST /plugins/{name}/enabled)
    for d in dirs {
        match load_dir(&d, &data_root) {
            Ok(p) if s.disabled_plugins.iter().any(|x| x == &p.name) || off.iter().any(|x| x == &p.name) => {}
            Ok(p) if out.iter().any(|x| x.name == p.name) => warnings.push(format!("plugin {} in {} skipped: the name is taken", p.name, d.display())),
            Ok(p) => out.push(p),
            Err(e) => warnings.push(e),
        }
    }
    (out, warnings)
}

// ------------------------------------------------------------------ R8: the app's plugin list and switch
// Claude apps: plugins are listed with what they add and can be turned on or off (ha-16761823.txt:34; Claude Code
// plugins.md "enable / disable" and plugins-reference.md:153-160 for the parts a plugin brings).

fn state_file(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("plugins_state.json")
}

/// The plugins the user switched off in the app (kept apart from the config's `disabled_plugins`).
pub fn user_disabled(s: &Settings) -> Vec<String> {
    std::fs::read_to_string(state_file(s)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("disabled").and_then(Value::as_array).cloned()).unwrap_or_default()
        .into_iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// Every plugin folder with its name, description, version, whether it is on, and what it adds. A folder that does
/// not load is listed with its error.
pub fn listing(s: &Settings) -> Vec<Value> {
    let root = plugins_dir(s);
    let data_root = Path::new(&s.paths.data_dir).join("plugin-data");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    dirs.sort();
    let off = user_disabled(s);
    let mut out = vec![];
    for d in dirs {
        let mf = d.join(".claude-plugin").join("plugin.json");
        let manifest = if mf.is_file() { read_json(&mf).unwrap_or(Value::Null) } else { Value::Null };
        let g = |k: &str| manifest.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match load_dir(&d, &data_root) {
            Ok(p) => {
                let skills: usize = p.skill_dirs.iter().map(|sd| if sd.join("SKILL.md").is_file() { 1 } else {
                    std::fs::read_dir(sd).map(|rd| rd.flatten().filter(|e| e.path().join("SKILL.md").is_file()).count()).unwrap_or(0) }).sum();
                let config_off = s.disabled_plugins.iter().any(|x| x == &p.name);
                out.push(json!({"name": p.name, "description": g("description"), "version": g("version"),
                    "enabled": s.plugins_enabled && !config_off && !off.iter().any(|x| x == &p.name),
                    "locked_off": config_off || !s.plugins_enabled,
                    "adds": {"skills": skills, "agents": p.agent_files.len(), "hooks": p.hooks.keys().collect::<Vec<_>>(),
                             "mcp_servers": p.mcp.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()},
                    "warnings": p.warnings}));
            }
            Err(e) => out.push(json!({"name": d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                                      "description": g("description"), "enabled": false, "error": e})),
        }
    }
    out
}

/// R8: switch a plugin on or off for the app. Skills, agents and MCP servers follow at the next chat; hooks are read
/// when the harness starts, so a hook change needs a restart (the caller says so).
pub fn set_enabled(s: &Settings, name: &str, enabled: bool) -> Result<(), String> {
    if !listing(s).iter().any(|p| p["name"] == json!(name)) {
        return Err(format!("no plugin called {name}"));
    }
    let mut d = user_disabled(s);
    d.retain(|x| x != name);
    if !enabled {
        d.push(name.to_string());
    }
    std::fs::create_dir_all(&s.paths.data_dir).map_err(|e| e.to_string())?;
    let p = state_file(s);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&json!({"disabled": d})).unwrap_or_default()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// The MCP servers of every enabled plugin (mcp.rs reads these at the lowest precedence, mcp.md:921-927).
pub fn mcp_servers(s: &Settings) -> Vec<PluginServer> {
    load(s).0.into_iter().flat_map(|p| {
        let (root, data, name) = (p.root.clone(), p.data.clone(), p.name.clone());
        p.mcp.into_iter().map(move |(server, entry)| PluginServer { plugin: name.clone(), server, entry, root: root.clone(), data: data.clone() })
    }).collect()
}

/// The plugins' hooks merged into the hook config (Claude Code merges plugin hooks with the settings' hooks,
/// permissions.md:661 "hooks in settings files and in a plugin's hooks/hooks.json").
pub fn apply_hooks(s: &mut Settings, plugins: &[Plugin]) {
    for p in plugins {
        for (ev, groups) in &p.hooks {
            s.hooks.entry(ev.clone()).or_default().extend(groups.iter().cloned());
        }
    }
}

/// The settings with the plugins' hooks merged in (the same Arc when no plugin adds a hook).
pub fn with_plugin_hooks(s: Arc<Settings>, plugins: &[Plugin]) -> Arc<Settings> {
    if plugins.iter().all(|p| p.hooks.is_empty()) {
        return s;
    }
    let mut x = (*s).clone();
    apply_hooks(&mut x, plugins);
    Arc::new(x)
}

/// The plugins' agent definitions, named `<plugin>:<agent>`. Source: sub-agents.md:235 - plugin subagents ignore
/// `hooks`, `mcpServers` and `permissionMode`. The text is cleaned as untrusted content.
pub fn agent_defs(s: &Settings) -> (Vec<crate::subagents::AgentDef>, Vec<String>) {
    let (mut out, mut warnings) = (vec![], vec![]);
    for p in load(s).0 {
        for f in &p.agent_files {
            if std::fs::metadata(f).map(|m| m.len()).unwrap_or(u64::MAX) > crate::project_memory::MAX_FILE_BYTES {
                continue;
            }
            let src = format!("plugin {}: {}", p.name, crate::skills::rel_posix(f, &p.root));
            let text = expand_root(&crate::skills::read_text(f), &p.root, &p.data);
            match crate::subagents::parse_def(&text, &src, true, s.gates.injection_scan_enabled) {
                Ok(mut d) => {
                    d.name = format!("{}:{}", p.name, d.name);
                    d.permission_mode = String::new();
                    out.retain(|x: &crate::subagents::AgentDef| x.name != d.name);
                    out.push(d);
                }
                Err(e) => warnings.push(e),
            }
        }
    }
    (out, warnings)
}
