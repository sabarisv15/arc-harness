//! OS-level sandbox for tool execution (port of harness/sandbox.py). Fail-closed: if the sandbox self-test fails,
//! commands are refused.
//!
//! Backends: bwrap (bubblewrap namespaces, read-only system, private /work, never the host network), unshare,
//! unsafe (dev only, needs ARCNAVE_ALLOW_UNSAFE_SANDBOX=1) and native (the Windows desktop app: Git Bash in the
//! user's folder with approvals, or bash inside WSL2 under Anthropic's sandbox runtime `srt` when
//! sandbox.native_isolation is "wsl" and its probe passed).
//!
//! Not ported yet: the bwrap backend's allowlist network proxy (netproxy.py). A bwrap command that would need it
//! (Web on, or sandbox.proxy_domains set) is refused with a clear error instead of running without it.
//!
//! Changes from Python:
//!  - S1 a failed self-test is a state, not a string test: Python refused commands only when the failure text did not
//!    end in "ok" (a failure message that happened to end in "ok" would have let commands through).
//!  - S2 path containment is checked per path component, case-insensitively on Windows (pathlib's Windows rule);
//!    Rust's Path::starts_with is case-sensitive, which would have refused D:\Folder vs d:\folder.

use crate::config::Settings;
use crate::shell;
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, PartialEq)]
pub struct ExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub duration_s: f64,
    pub timed_out: bool,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SandboxUnavailable(pub String);

/// The last passing native self-test in this process: (when, WSL isolated, isolation reason). See native_self_test.
static NATIVE_SELF_TEST: Mutex<Option<(Instant, bool, String)>> = Mutex::new(None);

impl std::fmt::Display for SandboxUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for SandboxUnavailable {}

#[derive(Debug, Clone, PartialEq)]
pub struct PathDenied(pub String);

impl std::fmt::Display for PathDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Head + tail of an over-long output (Python `_truncate`: the tail is the longer half for an odd limit).
pub fn truncate(s: &str, limit: usize) -> (String, bool) {
    let n = s.chars().count();
    if n <= limit {
        return (s.to_string(), false);
    }
    let head: String = s.chars().take(limit / 2).collect();
    let tail_len = limit - limit / 2;
    let tail: String = s.chars().skip(n - tail_len).collect();
    (format!("{head}\n...[truncated {} chars]...\n{tail}", n - limit), true)
}

/// Path.resolve(): symlinks resolved when the path exists, else made absolute with `..` folded; no `\\?\` prefix.
pub fn resolve(p: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(p) {
        return strip_verbatim(c);
    }
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    // an existing prefix may hide a symlink: resolve the longest existing ancestor
    let mut base = out.clone();
    let mut rest = vec![];
    while !base.exists() {
        match (base.file_name().map(|f| f.to_os_string()), base.parent().map(|p| p.to_path_buf())) {
            (Some(f), Some(parent)) => {
                rest.push(f);
                base = parent;
            }
            _ => return out,
        }
    }
    let mut r = std::fs::canonicalize(&base).map(strip_verbatim).unwrap_or(base);
    for f in rest.into_iter().rev() {
        r.push(f);
    }
    r
}

fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    p
}

fn norm_component(c: Component) -> String {
    let s = c.as_os_str().to_string_lossy().into_owned();
    if cfg!(windows) { s.to_lowercase().replace('/', "\\") } else { s }
}

/// pathlib's is_relative_to, per component (case-insensitive on Windows).
/// Paths in the work folder that sandboxed commands may not write, when they exist. Fix SA-P1 (security audit
/// 2026-11-25): only .git/hooks and .git/config were protected. Claude Code sandboxing, "Protected paths": in the
/// working directory, shell startup files (.bashrc, .zshrc), .gitconfig, .vscode and .idea, `hooks` and `config` in
/// .git, the .claude settings and .mcp.json, and the top-level `HEAD`, `objects`, `refs`, `config` that would make the
/// folder a bare git repository. As in Claude Code on Linux and WSL2, a path that does not exist yet is not held.
/// CC2-23-17, W005-12: `.claude/commands` is held too.
pub const PROTECTED_REL: [&str; 22] = [".git/hooks", ".git/config", ".bashrc", ".bash_profile", ".profile", ".zshrc",
    ".zprofile", ".gitconfig", ".gitmodules", ".vscode", ".idea", ".claude/settings.json", ".claude/settings.local.json",
    ".claude/hooks", ".claude/skills", ".claude/agents", ".claude/commands", ".mcp.json", "HEAD", "objects", "refs", "config"];

/// Static protected paths for `srt` denyWrite rules (SEC-5): denies protected paths even before they exist so a
/// sandboxed command cannot create `.claude/skills/`, `.mcp.json`, `.vscode/`, or a `.git` file mid-session.
pub fn protected_static(workdir: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = PROTECTED_REL.iter().copied().filter(|rel| {
        if *rel == "config" {
            // A project's existing `config/` directory stays writable.
            !std::fs::symlink_metadata(Path::new(workdir).join(rel)).is_ok_and(|md| md.is_dir())
        } else {
            true
        }
    }).collect();
    if !std::fs::symlink_metadata(Path::new(workdir).join(".git")).is_ok_and(|md| md.is_dir()) {
        out.push(".git");
    }
    out
}

/// True if `p` or any of its existing ancestor components is a symlink.
fn has_symlink_component(p: &Path) -> bool {
    let mut cur = PathBuf::new();
    for c in p.components() {
        cur.push(c.as_os_str());
        if let Ok(md) = std::fs::symlink_metadata(&cur) {
            if md.file_type().is_symlink() {
                return true;
            }
        }
    }
    false
}

/// SEC-2: Validate a linked git worktree's `.git` `gitdir:` file on the host BEFORE session start.
/// Returns the canonicalized main `.git` directory only when `.git` is a regular file (not a symlink), the target
/// contains `/.git/worktrees/`, has no symlink components, is a real directory, and holds valid git metadata
/// (`HEAD` file + `objects/` and `refs/` directories, none symlinks).
pub fn validate_worktree_gitdir(workdir: &str) -> Option<PathBuf> {
    let dotgit = Path::new(workdir).join(".git");
    let md = std::fs::symlink_metadata(&dotgit).ok()?;
    if md.file_type().is_symlink() || !md.is_file() {
        return None;
    }
    let t = std::fs::read_to_string(&dotgit).ok()?;
    let gd = t.trim().strip_prefix("gitdir:")?.trim().replace('\\', "/");
    let i = gd.find("/.git/worktrees/")?;
    let main_str = &gd[..i + 5];
    let host_main = if cfg!(windows) && main_str.starts_with("/mnt/") {
        let rest = &main_str[5..];
        let mut chars = rest.chars();
        let drv = chars.next()?;
        if !drv.is_ascii_alphabetic() || chars.next() != Some('/') {
            return None;
        }
        PathBuf::from(format!("{}:/{}", drv.to_ascii_uppercase(), chars.as_str()))
    } else if main_str.starts_with('/') || (main_str.len() >= 2 && main_str.as_bytes()[1] == b':') {
        PathBuf::from(main_str)
    } else {
        Path::new(workdir).join(main_str)
    };
    if has_symlink_component(&host_main) {
        return None;
    }
    let main_md = std::fs::symlink_metadata(&host_main).ok()?;
    if main_md.file_type().is_symlink() || !main_md.is_dir() {
        return None;
    }
    let canon = strip_verbatim(std::fs::canonicalize(&host_main).ok()?);
    let head_ok = std::fs::symlink_metadata(canon.join("HEAD")).is_ok_and(|m| !m.file_type().is_symlink() && m.is_file());
    let obj_ok = std::fs::symlink_metadata(canon.join("objects")).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir());
    let refs_ok = std::fs::symlink_metadata(canon.join("refs")).is_ok_and(|m| !m.file_type().is_symlink() && m.is_dir());
    if !head_ok || !obj_ok || !refs_ok {
        return None;
    }
    Some(canon)
}

/// The PROTECTED_REL entries present in `workdir` (a link counts). A top-level `config` counts only as a file, as in
/// Claude Code ("A file named config is denied even with no HEAD"); a project's config/ folder stays writable.
pub fn protected_existing(workdir: &str) -> Vec<&'static str> {
    PROTECTED_REL.iter().copied().filter(|rel| match std::fs::symlink_metadata(Path::new(workdir).join(rel)) {
        Ok(md) => *rel != "config" || !md.is_dir(),
        Err(_) => false,
    }).collect()
}

/// The unsafe backend runs only with ARCNAVE_ALLOW_UNSAFE_SANDBOX=1. A pure function so the test checks it without
/// changing the process environment: removing the variable in one test failed the orchestrator and API tests running
/// alongside (std::env::set_var / remove_var docs: not safe while other threads read the environment).
/// ARCNAVE_PASS_ENV ("A,B,C"): the named variables that are set (through `get`) and whose name is a plain
/// identifier, as (name, value). ARCNAVE_* names are never passed: they hold the harness's own settings and key.
pub fn pass_env(names: &str, get: impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    names.split(',').map(str::trim)
        .filter(|k| !k.is_empty() && !k.starts_with("ARCNAVE_") && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .filter_map(|k| get(k).map(|v| (k.to_string(), v)))
        .collect()
}

/// Detect pre-installed, non-secret shared runtime cache directories (Playwright browser binaries and
/// Node global/user module paths) so commands whose `HOME` is redirected to an isolated workspace
/// (`/work` or per-task folder) still find pre-installed browsers and Node packages without re-downloading.
pub fn detect_host_tool_caches(
    get: impl Fn(&str) -> Option<String>,
    dir_exists: impl Fn(&Path) -> bool,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let host_home = get("HOME").or_else(|| get("USERPROFILE")).unwrap_or_default();

    // 1. PLAYWRIGHT_BROWSERS_PATH: explicit env -> shared /opt/arcnave/ms-playwright -> host ~/.cache/ms-playwright
    let mut pw_candidates: Vec<String> = Vec::new();
    if let Some(p) = get("PLAYWRIGHT_BROWSERS_PATH").filter(|s| !s.trim().is_empty()) {
        pw_candidates.push(p);
    }
    pw_candidates.push("/opt/arcnave/ms-playwright".into());
    if !host_home.is_empty() {
        pw_candidates.push(Path::new(&host_home).join(".cache/ms-playwright").to_string_lossy().into_owned());
    }
    if let Some(found) = pw_candidates.into_iter().find(|p| dir_exists(Path::new(p))) {
        out.push(("PLAYWRIGHT_BROWSERS_PATH".into(), found));
    }

    // 2. NODE_PATH: merge existing dirs from host NODE_PATH, /usr/local/lib/node_modules, and host ~/node_modules
    let sep = if cfg!(windows) { ';' } else { ':' };
    let mut node_dirs: Vec<String> = Vec::new();
    if let Some(np) = get("NODE_PATH") {
        for part in np.split(sep).map(str::trim).filter(|s| !s.is_empty()) {
            if dir_exists(Path::new(part)) && !node_dirs.iter().any(|x| x == part) {
                node_dirs.push(part.to_string());
            }
        }
    }
    for cand in [
        Some("/usr/local/lib/node_modules".to_string()),
        (!host_home.is_empty()).then(|| Path::new(&host_home).join("node_modules").to_string_lossy().into_owned()),
    ].into_iter().flatten() {
        if dir_exists(Path::new(&cand)) && !node_dirs.iter().any(|x| x == &cand) {
            node_dirs.push(cand);
        }
    }
    if !node_dirs.is_empty() {
        out.push(("NODE_PATH".into(), node_dirs.join(&sep.to_string())));
    }
    out
}

const EMBEDDED_PAGE_PROBE_JS: &str = include_str!("../tools/page_probe.js");

/// Return a per-user private directory for materializing embedded helper scripts (CWE-377).
/// Never writes directly into shared world-writable `/tmp/arcnave_page_probe.js`.
pub(crate) fn private_probe_dir() -> PathBuf {
    #[cfg(unix)]
    {
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("arcnave");
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(home).join(".cache").join("arcnave");
        }
        let uid = unsafe { libc::geteuid() };
        std::env::temp_dir().join(format!("arcnave-probe-{uid}"))
    }
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local).join("Arcnave").join("cache");
        }
        std::env::temp_dir().join("arcnave-probe")
    }
}

/// Safely materialize `EMBEDDED_PAGE_PROBE_JS` inside a caller-chosen private directory.
/// On Unix, verifies the directory is not a symlink, is owned by the current user, and enforces `0o700`
/// permissions; rejects a symlinked target file and writes atomically via a unique sibling temp file.
pub(crate) fn materialize_page_probe_in_dir(dir: &Path) -> Option<PathBuf> {
    materialize_script_in_dir(dir, "page_probe", EMBEDDED_PAGE_PROBE_JS)
}

/// The same private-dir checks and atomic write for any embedded script (`<stem>.js`); web_browser's driver uses it.
pub(crate) fn materialize_script_in_dir(dir: &Path, stem: &str, content: &str) -> Option<PathBuf> {
    if let Ok(md) = std::fs::symlink_metadata(dir) {
        if md.file_type().is_symlink() || !md.is_dir() {
            return None;
        }
    } else if std::fs::create_dir_all(dir).is_err() {
        return None;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let md = std::fs::symlink_metadata(dir).ok()?;
        if md.file_type().is_symlink() || !md.is_dir() {
            return None;
        }
        let uid = unsafe { libc::geteuid() };
        if md.uid() != uid {
            return None;
        }
        if (md.mode() & 0o077) != 0 && std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).is_err() {
            return None;
        }
        let md2 = std::fs::symlink_metadata(dir).ok()?;
        if md2.file_type().is_symlink() || !md2.is_dir() || md2.uid() != uid || (md2.mode() & 0o022) != 0 {
            return None;
        }
    }

    let target = dir.join(format!("{stem}.js"));
    if let Ok(md) = std::fs::symlink_metadata(&target) {
        if md.file_type().is_symlink() || !md.is_file() {
            return None;
        }
        if std::fs::read_to_string(&target).map(|s| s == content).unwrap_or(false) {
            return Some(target);
        }
    }

    let tmp_name = format!("{stem}.{}.{}.tmp", std::process::id(), uuid::Uuid::new_v4().simple());
    let tmp = dir.join(tmp_name);
    {
        use std::io::Write;
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).ok()?;
        if f.write_all(content.as_bytes()).is_err() || f.sync_all().is_err() {
            let _ = std::fs::remove_file(&tmp);
            return None;
        }
    }
    if std::fs::rename(&tmp, &target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    Some(target)
}

/// Locate or materialize the universal headless browser verifier script (`page_probe.js`).
/// Prefers the repository/install copy under `<root>/tools/page_probe.js` and falls back to an
/// atomic copy in a private per-user `0700` cache directory so standalone binaries work safely.
pub fn ensure_page_probe_js() -> Option<PathBuf> {
    let mut cands = Vec::new();
    let root = crate::config::install_root();
    cands.push(root.join("tools").join("page_probe.js"));
    cands.push(root.join("harness").join("tools").join("page_probe.js"));
    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().take(5) {
            cands.push(anc.join("tools").join("page_probe.js"));
            cands.push(anc.join("harness").join("tools").join("page_probe.js"));
        }
    }
    if let Some(found) = cands.into_iter().find(|p| {
        std::fs::symlink_metadata(p).is_ok_and(|md| !md.file_type().is_symlink() && md.is_file())
    }) {
        return Some(found);
    }
    materialize_page_probe_in_dir(&private_probe_dir())
}

/// Detect pre-installed headless browser / Playwright runtime capabilities so `<environment>`
/// gives the model accurate local verification tooling paths instead of guessing or running
/// `pip install playwright` / downloading browsers unnecessarily.
pub fn detect_runtime_capabilities_with_probe(
    get: impl Fn(&str) -> Option<String>,
    file_exists: impl Fn(&Path) -> bool,
    dir_exists: impl Fn(&Path) -> bool,
    probe_js: Option<&Path>,
) -> Option<String> {
    let caches = detect_host_tool_caches(&get, &dir_exists);
    let pw_browsers = caches
        .iter()
        .find(|(k, _)| k == "PLAYWRIGHT_BROWSERS_PATH")
        .map(|(_, v)| v.as_str());
    let sep = if cfg!(windows) { ';' } else { ':' };
    let node_pw_mod = caches
        .iter()
        .find(|(k, _)| k == "NODE_PATH")
        .and_then(|(_, v)| {
            v.split(sep).find_map(|dir| {
                let d = Path::new(dir.trim());
                if file_exists(&d.join("playwright/index.js")) {
                    Some("playwright")
                } else if file_exists(&d.join("playwright-core/index.js")) {
                    Some("playwright-core")
                } else {
                    None
                }
            })
        });

    let chrome_candidates = [
        "/opt/pplx-chromium/chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome",
        "/usr/bin/google-chrome-stable",
    ];
    let chrome_path = chrome_candidates
        .iter()
        .copied()
        .find(|p| file_exists(Path::new(p)));

    let probe = probe_js
        .filter(|p| file_exists(p))
        .map(|p| p.to_string_lossy().into_owned());

    match (node_pw_mod, chrome_path, pw_browsers, probe) {
        (Some(_), Some(chrome), _, Some(probe_path)) => Some(format!(
            "- Pre-installed fast headless web/Canvas/WebGL verifier (~6-15s): run `node {probe_path} <file.html> --out shot.png [--wait 2000] [--offline] [--eval \"<js>\"] [--click \"Label:alt.png\"]` (pre-checks inline JS syntax in <50ms, uses pre-installed Node.js Playwright + Chromium at `{chrome}` with WebGL SwiftShader flags, serves locally on port 0, captures `page_errors`, `console_errors`, `console_warnings`, `console_logs`, `blank_viewport` luma check, optional `--eval` result, and repeatable `--click \"Label:out.png\"` shots to inspect immediately with `read`). For interactive UIs, also exercise primary controls/states via `--click` or `--eval`, and delete any temporary probe screenshots before finishing. Do not write custom Playwright `.js`/`.mjs` scripts, do not `pip install playwright`, and do not start background `http.server`."
        )),
        (Some(_), None, Some(_), Some(probe_path)) => Some(format!(
            "- Pre-installed fast headless web/Canvas/WebGL verifier (~6-15s): run `node {probe_path} <file.html> --out shot.png [--wait 2000] [--offline] [--eval \"<js>\"] [--click \"Label:alt.png\"]` (pre-checks inline JS syntax in <50ms, uses pre-installed Node.js Playwright, serves locally on port 0, captures `page_errors`, `console_errors`, `console_warnings`, `console_logs`, `blank_viewport` luma check, optional `--eval` result, and repeatable `--click \"Label:out.png\"` shots to inspect immediately with `read`). For interactive UIs, also exercise primary controls/states via `--click` or `--eval`, and delete any temporary probe screenshots before finishing. Do not write custom Playwright `.js`/`.mjs` scripts, do not `pip install playwright`, and do not start background `http.server`."
        )),
        (Some(pw_mod), Some(chrome), _, None) => Some(format!(
            "- Pre-installed browser verification runtime: Node.js Playwright (`require('{pw_mod}')` via NODE_PATH) with Chromium at `{chrome}` (for WebGL/Canvas pass `--no-sandbox --use-gl=angle --use-angle=swiftshader --enable-webgl --ignore-gpu-blocklist`). Do not `pip install playwright` or download browsers; use `file://` or an ephemeral in-process `http.createServer` with `process.exit(0)` instead of background `http.server`."
        )),
        (Some(pw_mod), None, Some(_), None) => Some(format!(
            "- Pre-installed browser verification runtime: Node.js Playwright (`require('{pw_mod}')` via NODE_PATH, `PLAYWRIGHT_BROWSERS_PATH` pre-configured). Do not `pip install playwright` or download browsers; use `file://` or an ephemeral in-process `http.createServer` with `process.exit(0)` instead of background `http.server`."
        )),
        (None, Some(chrome), _, _) => Some(format!(
            "- Pre-installed headless Chromium binary at `{chrome}`. Do not download browsers; pass `--no-sandbox` when launching headless checks."
        )),
        _ => None,
    }
}

pub fn detect_runtime_capabilities(
    get: impl Fn(&str) -> Option<String>,
    file_exists: impl Fn(&Path) -> bool,
    dir_exists: impl Fn(&Path) -> bool,
) -> Option<String> {
    detect_runtime_capabilities_with_probe(get, file_exists, dir_exists, None)
}

/// Detect pre-installed browser verification runtime on the host filesystem.
pub fn host_runtime_capabilities() -> Option<String> {
    let probe = ensure_page_probe_js();
    detect_runtime_capabilities_with_probe(
        |k| std::env::var(k).ok(),
        |p| p.is_file(),
        |p| p.is_dir(),
        probe.as_deref(),
    )
}

/// Detect public system TLS CA bundle environment variables (`SSL_CERT_FILE`, `SSL_CERT_DIR`,
/// `REQUESTS_CA_BUNDLE`, `CURL_CA_BUNDLE`, `NODE_EXTRA_CA_CERTS`) so networked commands (curl,
/// python requests, Node.js, pip) work cleanly behind corporate/sandbox TLS certificates without
/// exposing any private host files or secrets.
pub fn detect_system_ca_env(
    get: impl Fn(&str) -> Option<String>,
    exists: impl Fn(&Path) -> bool,
) -> Vec<(String, String)> {
    const KEYS: &[&str] = &[
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "REQUESTS_CA_BUNDLE",
        "CURL_CA_BUNDLE",
        "NODE_EXTRA_CA_CERTS",
    ];
    const ALLOWED_PREFIXES: &[&str] = &[
        "/etc/ssl",
        "/etc/pki",
        "/etc/ca-certificates",
        "/usr/share/ca-certificates",
        "/usr/local/share/ca-certificates",
    ];
    let mut out = Vec::new();
    for &k in KEYS {
        if let Some(v) = get(k) {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                continue;
            }
            let p = Path::new(trimmed);
            if ALLOWED_PREFIXES.iter().any(|root| p.starts_with(root)) && exists(p) {
                out.push((k.to_string(), trimmed.to_string()));
            }
        }
    }
    out
}

/// Detect the host user's NSS certificate trust database (`$HOME/.pki/nssdb`) when it contains the
/// public trust store files (`cert9.db` and `pkcs11.txt`). Chromium/Firefox/NSS on Linux ignore
/// `SSL_CERT_FILE` and read `$HOME/.pki/nssdb` instead, so sandboxed commands whose `HOME` is
/// redirected fail TLS verification behind corporate/proxy/local CAs unless this public trust store
/// is staged into the sandbox home.
pub fn detect_host_public_nssdb(
    get_home: impl Fn(&str) -> Option<String>,
    file_exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let host_home = get_home("HOME")?;
    let trimmed = host_home.trim();
    if trimmed.is_empty() {
        return None;
    }
    let dir = Path::new(trimmed).join(".pki").join("nssdb");
    if file_exists(&dir.join("cert9.db")) && file_exists(&dir.join("pkcs11.txt")) {
        Some(dir)
    } else {
        None
    }
}

/// Stage ONLY the public NSS CA trust files (`cert9.db`, `pkcs11.txt`) into a writable target
/// directory so Chromium/NSS (`NSS_InitReadWrite`) can trust host-installed CAs without ever
/// exposing private client keys (`key4.db`) or mutating the host `~/.pki/nssdb`.
pub fn stage_public_nssdb(host_nssdb: &Path, target_dir: &Path) -> bool {
    if std::fs::create_dir_all(target_dir).is_err() {
        return false;
    }
    let mut ok = true;
    for name in ["cert9.db", "pkcs11.txt"] {
        let src = host_nssdb.join(name);
        let dst = target_dir.join(name);
        let need_copy = match (std::fs::metadata(&src), std::fs::metadata(&dst)) {
            (Ok(sm), Ok(dm)) => sm.len() != dm.len() || sm.modified().ok() != dm.modified().ok(),
            (Ok(_), Err(_)) => true,
            _ => {
                ok = false;
                false
            }
        };
        if need_copy && std::fs::copy(&src, &dst).is_err() {
            ok = false;
        }
    }
    ok && target_dir.join("cert9.db").is_file() && target_dir.join("pkcs11.txt").is_file()
}

/// Extract read-only bind mounts required by `PLAYWRIGHT_BROWSERS_PATH` and `NODE_PATH` in `env`
/// that are not already covered by standard read-only mounts (`/usr`, `/usr/local`, `/opt`, `ro_binds`).
pub fn shared_cache_ro_binds(env: &[(String, String)], existing_ro_binds: &[String]) -> Vec<String> {
    let sep = if cfg!(windows) { ';' } else { ':' };
    let mut binds: Vec<String> = Vec::new();
    let covered = |p: &str, already: &[String]| -> bool {
        let path = Path::new(p);
        ["/usr", "/usr/local", "/opt"].iter().any(|root| path.starts_with(root))
            || existing_ro_binds.iter().any(|root| path.starts_with(root))
            || already.iter().any(|root| root == p)
    };
    for (k, v) in env {
        if k == "PLAYWRIGHT_BROWSERS_PATH" {
            let p = v.trim();
            if !p.is_empty() && Path::new(p).is_dir() && !covered(p, &binds) {
                binds.push(p.to_string());
            }
        } else if k == "NODE_PATH" {
            for part in v.split(sep).map(str::trim).filter(|s| !s.is_empty()) {
                if Path::new(part).is_dir() && !covered(part, &binds) {
                    binds.push(part.to_string());
                }
            }
        }
    }
    // Also expose the built-in read-only page_probe.js directory inside bwrap sandboxes.
    if let Some(probe) = ensure_page_probe_js() {
        if let Some(parent) = probe.parent().and_then(|p| p.to_str()) {
            if Path::new(parent).is_dir() && !covered(parent, &binds) {
                binds.push(parent.to_string());
            }
        }
    }
    binds
}

/// W005-35, CC2-24-208: the subprocess scrub for programs the harness starts outside the sandbox (stdio MCP servers,
/// command hooks): the harness's own ARCNAVE_* and BRIDGE_* variables (its settings, sign-in token and model key) and
/// the sandbox.credentials `deny` variables (`deny`) are removed from the child's environment, as for a sandboxed
/// command (native_env / wsl_prepare filter the same prefixes).
pub fn scrub_child_env(c: &mut Command, deny: &[String]) {
    for (k, _) in std::env::vars_os() {
        let u = k.to_string_lossy().to_uppercase();
        if u.starts_with("ARCNAVE_") || u.starts_with("BRIDGE_") {
            c.env_remove(&k);
        }
    }
    for d in deny.iter().map(|d| d.trim()).filter(|d| !d.is_empty()) {
        c.env_remove(d);
    }
}

/// CC2-17-81 / CC2-17-84: how a sandbox.credentials entry is enforced. `deny` stays deny; `mask` (its proxy
/// substitution is not ported) fails toward protection and is enforced as `deny`; an unknown mode is stripped.
pub fn credential_mode(mode: &str) -> Option<&'static str> {
    match mode.trim() {
        "deny" | "mask" => Some("deny"),
        _ => None,
    }
}

/// CC2-17-84: an envVars `name` starts with a letter or underscore and holds only letters, digits and underscores;
/// any other name is stripped (CC2-17-81).
pub fn credential_name_ok(name: &str) -> bool {
    let n = name.trim();
    n.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// CC2-17-81: the warning for one sandbox.credentials entry that is not enforced as written, or None.
/// `env` = an envVars entry (its name is checked too).
pub fn credential_entry_warning(e: &crate::config::CredentialEntry, env: bool) -> Option<String> {
    let what = if env { format!("envVars {:?}", e.name) } else { format!("files {:?}", e.path) };
    if env && !credential_name_ok(&e.name) {
        return Some(format!("config: sandbox.credentials {what} is not a valid variable name (a letter or _ first, then \
                             letters, digits or _); the entry is ignored (CC2-17-84)"));
    }
    match (e.mode.trim(), credential_mode(&e.mode)) {
        ("mask", _) => Some(format!("config: sandbox.credentials {what} has mode \"mask\", which is not supported here; it is \
                                     enforced as \"deny\" instead (CC2-17-81)")),
        (m, None) => Some(format!("config: sandbox.credentials {what} has the unknown mode {m:?}; the entry is ignored (CC2-17-81)")),
        _ => None,
    }
}

/// Every sandbox.credentials warning (CC2-17-81), for the config loader.
pub fn credential_warnings(s: &Settings) -> Vec<String> {
    let c = &s.sandbox.credentials;
    c.files.iter().filter_map(|e| credential_entry_warning(e, false))
        .chain(c.env_vars.iter().filter_map(|e| credential_entry_warning(e, true))).collect()
}

/// The sandbox.credentials variable names enforced as `deny` (sandboxing.md:407; `mask` too, CC2-17-81; invalid
/// names dropped, CC2-17-84).
pub fn credential_deny_env(s: &Settings) -> Vec<String> {
    s.sandbox.credentials.env_vars.iter()
        .filter(|e| credential_mode(&e.mode).is_some() && !e.name.trim().is_empty() && credential_name_ok(&e.name))
        .map(|e| e.name.trim().to_string()).collect()
}

/// W017-49: commands run by the shell tools get this variable, so CLIs can tell they run inside an agent.
pub const AGENT_ENV: (&str, &str) = ("AI_AGENT", "arcnave");
/// SDK-29-26 (`--pids-limit`, fork bombs), TOOLS-16-22: the process cap of a sandboxed command, as bwrap's RLIMIT_NPROC
/// default; WSL's prlimit gets the same number.
pub const NPROC_LIMIT: u64 = 4096;

pub fn unsafe_flag_ok(v: Option<&str>) -> bool {
    v == Some("1")
}

pub fn is_within(child: &Path, root: &Path) -> bool {
    let c: Vec<String> = child.components().map(norm_component).collect();
    let r: Vec<String> = root.components().map(norm_component).collect();
    c.len() >= r.len() && c[..r.len()] == r[..]
}

/// D:\a b -> /d/a b (Git Bash form).
pub fn to_bash(p: &str) -> String {
    let s = p.replace('\\', "/");
    let ch: Vec<char> = s.chars().collect();
    if ch.len() >= 2 && ch[1] == ':' {
        return format!("/{}{}", ch[0].to_lowercase(), ch[2..].iter().collect::<String>());
    }
    s
}

/// /d/x -> D:/x and /mnt/d/x -> D:/x on Windows; other paths unchanged.
pub fn from_bash(p: &str) -> String {
    from_bash_os(p, cfg!(windows))
}

pub fn from_bash_os(p: &str, windows: bool) -> String {
    let mut s = p.to_string();
    if !windows {
        return s;
    }
    let c: Vec<char> = s.chars().collect();
    if c.len() >= 6 && s.starts_with("/mnt/") && c[5].is_ascii_alphabetic() && (c.len() == 6 || c[6] == '/') {
        s = s[4..].to_string();
    }
    let c: Vec<char> = s.chars().collect();
    if c.len() >= 2 && c[0] == '/' && c[1].is_alphabetic() && (c.len() == 2 || c[2] == '/') {
        let rest: String = c.iter().skip(3).collect();
        return format!("{}:/{rest}", c[1].to_uppercase());
    }
    s
}

/// D:\a b -> /mnt/d/a b (the WSL2 automount); None for a path with no drive letter.
pub fn wsl_path(p: &str) -> Option<String> {
    let s = resolve(Path::new(p)).to_string_lossy().replace('\\', "/");
    let c: Vec<char> = s.chars().collect();
    if c.len() >= 2 && c[1] == ':' && c[0].is_alphabetic() {
        return Some(format!("/mnt/{}{}", c[0].to_lowercase(), c[2..].iter().collect::<String>()));
    }
    None
}

/// POSIX sh single-quoting (Python shlex.quote).
pub fn sh_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".into();
    }
    if s.chars().all(|c| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c)) {
        return s.to_string();
    }
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// Git for Windows' bash.exe (ARCNAVE_GIT_BASH, else next to git.exe); never System32's bash.exe (WSL).
pub fn git_bash() -> String {
    if let Ok(e) = std::env::var("ARCNAVE_GIT_BASH") {
        if !e.is_empty() && Path::new(&e).is_file() {
            return e;
        }
    }
    let mut cands = vec![];
    if let Some(git) = which("git") {
        let g = resolve(&git);
        if let Some(p2) = g.parent().and_then(|p| p.parent()) {
            cands.push(p2.join("bin").join("bash.exe"));
            if let Some(p3) = p2.parent() {
                cands.push(p3.join("bin").join("bash.exe"));
            }
        }
    }
    cands.push(PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()))
        .join("Git").join("bin").join("bash.exe"));
    cands.push(PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Programs").join("Git")
        .join("bin").join("bash.exe"));
    cands.into_iter().find(|c| c.is_file()).map(|c| c.to_string_lossy().into_owned()).unwrap_or_default()
}

/// shutil.which: the first match on PATH (with PATHEXT on Windows).
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into()).split(';').map(|e| e.to_string()).collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&path) {
        for e in &exts {
            let p = dir.join(format!("{name}{e}"));
            if p.is_file() {
                return Some(p);
            }
        }
        if cfg!(windows) {
            let p = dir.join(name);
            if p.is_file() && Path::new(name).extension().is_some() {
                return Some(p);
            }
        }
    }
    None
}

/// Remove command folders (and old files) older than max_age (the WSL command files).
pub fn prune(folder: &Path, max_age: Duration) {
    let Ok(rd) = std::fs::read_dir(folder) else { return };
    let cut = SystemTime::now() - max_age;
    for e in rd.flatten() {
        let p = e.path();
        if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
            if m < cut {
                let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            }
        }
    }
}

const WIN_PROGRAMS: [&str; 10] = ["powershell", "pwsh", "cmd", "start", "explorer", "winget", "choco", "clip", "where", "wsl"];
const WIN_EXT: [&str; 5] = [".exe", ".bat", ".cmd", ".ps1", ".com"];
/// The WSL sandbox's swc native-addon cache (SWC_NATIVE_BINDING_CACHE): on the distro's own disk, parents root-owned
/// 755, the folder owned by the distro user (created once with `install -d -o arcnave -m 700`). swc verifies what it
/// loads from it, so it is shared by all chats like Claude Code's ~/.cache.
pub const WSL_SWC_CACHE: &str = "/opt/arcnave/cache/swc";
/// P1 2026-11-25: what the settings add to the WSL `srt` settings. Claude Code merges sandbox.filesystem, `Edit` allow
/// rules, `Read` / `Edit` deny rules, credentials.files `deny` entries and `WebFetch(domain:...)` rules into the sandbox
/// (sandboxing.md:686-700, 407; permissions.md:568-575). Paths are WSL paths (/mnt/<drive>/...).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SrtExtra {
    pub allow_read: Vec<String>,
    pub allow_write: Vec<String>,
    pub deny_read: Vec<String>,
    pub deny_write: Vec<String>,
    pub allowed_domains: Vec<String>,
    pub denied_domains: Vec<String>,
    /// credentials.env_vars `deny`: unset before each sandboxed command (sandboxing.md:407)
    pub unset_env: Vec<String>,
}

/// A Git Bash form or Windows path as the distro sees it: `/c/x` and `C:\x` -> `/mnt/c/x`; other absolute paths as they are.
fn wsl_form(p: &str) -> String {
    let s = p.replace('\\', "/");
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
        return format!("/mnt/{}{}", s[..1].to_lowercase(), &s[2..]);
    }
    if b.len() >= 2 && b[0] == b'/' && b[1].is_ascii_alphabetic() && (b.len() == 2 || b[2] == b'/') {
        return format!("/mnt/{}{}", s[1..2].to_lowercase(), &s[2..]);
    }
    s
}

/// A sandbox.filesystem / credentials path (settings-reference.md:1472-1482): `/` and `//` absolute, `~/` the home
/// folder, `./` or no prefix the working folder; a trailing slash is dropped.
fn sandbox_setting_path(p: &str, workdir_bash: &str, home_bash: &str) -> Option<String> {
    let s = p.trim().replace('\\', "/");
    if s.is_empty() {
        return None;
    }
    let abs = if let Some(r) = s.strip_prefix("//") {
        format!("/{r}")
    } else if s == "~" || s.starts_with("~/") {
        format!("{home_bash}{}", &s[1..])
    } else if s.starts_with('/') || (s.len() >= 2 && s.as_bytes()[1] == b':') {
        s
    } else {
        format!("{workdir_bash}/{}", s.trim_start_matches("./"))
    };
    let t = abs.trim_end_matches('/');
    Some(wsl_form(if t.is_empty() { "/" } else { t }))
}

/// Linux / WSL2 srt honours only a trailing `/**` in write lists (settings-reference.md:1491): such a pattern becomes
/// its folder, any other wildcard pattern is left out (it would cover nothing).
fn write_list_path(p: String) -> Option<String> {
    let p = p.strip_suffix("/**").map(str::to_string).unwrap_or(p);
    (!p.contains(['*', '?'])).then_some(p)
}

pub fn srt_extra(s: &Settings, workdir: &str, home: &str, network: bool) -> SrtExtra {
    use crate::permrules::{rule_path, Kind, PathCtx, Rules};
    let (wd, hm) = (to_bash(workdir), to_bash(home));
    let fs = &s.sandbox.filesystem;
    let conv = |l: &[String]| l.iter().filter_map(|p| sandbox_setting_path(p, &wd, &hm)).collect::<Vec<_>>();
    let mut x = SrtExtra {
        allow_read: conv(&fs.allow_read),
        allow_write: conv(&fs.allow_write).into_iter().filter_map(write_list_path).collect(),
        deny_read: conv(&fs.deny_read),
        deny_write: conv(&fs.deny_write).into_iter().filter_map(write_list_path).collect(),
        denied_domains: s.sandbox.denied_domains.clone(),
        ..Default::default()
    };
    // additional working directories: sandboxed commands may read and write there (sandboxing.md:266)
    for d in &s.permissions.additional_directories {
        if let Some(w) = sandbox_setting_path(&to_bash(d), &wd, &hm) {
            x.allow_read.push(w.clone());
            // W005-12, CC2-23-17: the protected paths of an added directory stay write-denied, as in the launch folder
            x.deny_write.extend(protected_existing(d).iter().map(|rel| format!("{w}/{rel}")));
            x.allow_write.push(w);
        }
    }
    for c in &s.sandbox.credentials.files {
        if credential_mode(&c.mode).is_some() { // CC2-17-81: mask enforced as deny
            x.deny_read.extend(sandbox_setting_path(&c.path, &wd, &hm));
        }
    }
    x.unset_env.extend(credential_deny_env(s));
    let p = &s.permissions;
    let base = if p.config_dir.is_empty() { String::new() } else { to_bash(&p.config_dir) };
    let rules = Rules::from_lists(&p.allow, &p.ask, &p.deny, &base);
    let ctx = PathCtx { cwd: wd.clone(), home: hm.clone(), ci: false };
    let rp = |r: &crate::permrules::Rule, k: Kind| r.spec.as_deref().and_then(|sp| rule_path(sp, k, &r.base, &ctx)).map(|q| wsl_form(&q));
    for r in &rules.allow {
        if r.tool == "Edit" {
            x.allow_write.extend(rp(r, Kind::Allow).and_then(write_list_path));
        }
        if r.tool == "WebFetch" && network {
            if let Some(d) = r.spec.as_deref().and_then(|sp| sp.strip_prefix("domain:")) {
                x.allowed_domains.push(d.trim().to_lowercase());
            }
        }
    }
    for r in &rules.deny {
        match r.tool.as_str() {
            "Read" => x.deny_read.extend(rp(r, Kind::Deny)),
            "Edit" => x.deny_write.extend(rp(r, Kind::Deny).and_then(write_list_path)),
            "WebFetch" => x.denied_domains.extend(r.spec.as_deref().and_then(|sp| sp.strip_prefix("domain:")).map(|d| d.trim().to_lowercase())),
            _ => {}
        }
    }
    x
}

/// sandbox.wsl_private_tmp: run before `srt`, outside its sandbox. $1 = the chat's name, the rest = the srt command.
/// The chat's folder under the distro user's home (hidden from the command: srt denies reading /home) is mounted over
/// /tmp for this command only, so /tmp is writable, keeps its files for the whole chat and is not shared with other
/// chats or with the distro's own /tmp. Folders not used for a week are removed. "-" (a command outside a chat, such
/// as the self-test) gets an empty /tmp in memory that goes away with the command.
pub const WSL_TMP_WRAP: &str = "#!/bin/sh\n\
k=\"$1\"; shift\n\
if [ \"$k\" = \"-\" ]; then exec /usr/bin/bwrap --dev-bind / / --tmpfs /tmp -- \"$@\"; fi\n\
r=\"${HOME:-/var/tmp}/.cache/arcnave-tmp\"\n\
d=\"$r/$k\"\n\
mkdir -p -m 700 \"$d\" || exit 1\n\
find \"$r\" -mindepth 1 -maxdepth 1 -type d -mtime +7 ! -name \"$k\" -exec rm -rf {} + 2>/dev/null\n\
exec /usr/bin/bwrap --dev-bind / / --bind \"$d\" /tmp -- \"$@\"\n";

const LO_PROGRAMS: [&str; 6] = ["soffice", "libreoffice", "soffice.bin", "lowriter", "localc", "loimpress"];
const LO_SCRIPTS: [&str; 4] = ["scripts/office/soffice.py", "scripts/recalc.py", "scripts/thumbnail.py",
                               "scripts/accept_changes.py"];

fn parsed_segments(cmd: &str) -> Option<Vec<Vec<String>>> {
    let raw = shell::strip_heredocs(cmd);
    shell::segments(raw.as_deref().unwrap_or(cmd))
}

fn drive_path_start(w: &str) -> bool {
    let c: Vec<char> = w.chars().collect();
    c.len() >= 3 && c[0].is_ascii_alphabetic() && c[1] == ':' && c[2] == '/'
}

/// A Windows path argument (C:\x, C:/x, C:x), not a one-letter URL scheme (C://).
fn drive_arg(w: &str) -> bool {
    let c: Vec<char> = w.chars().collect();
    c.len() >= 2 && c[0].is_ascii_alphabetic() && c[1] == ':' && !(c.len() >= 4 && c[2] == '/' && c[3] == '/')
}

pub struct Sandbox {
    settings: Arc<Settings>,
    pub workdir: String,
    pub backend: String,
    pub network: bool,
    pub timeout_s: u64,
    pub memory_mb: i64,
    pub cpu_seconds: i64,
    pub max_file_mb: i64,
    pub max_output: usize,
    pub ro_binds: Vec<String>,
    pub ok: bool,
    pub tested: bool,
    pub reason: String,
    pub scratch: Option<PathBuf>,
    pub isolation: String,
    pub isolated: bool,
    pub isolation_reason: String,
    /// hosts web_fetch may read in this chat (shared with the orchestrator)
    pub web_hosts: Arc<Mutex<BTreeSet<String>>>,
    /// SEC-2: validated main `.git` directory of a linked worktree, snapshotted once before session start.
    initial_git_common: Option<PathBuf>,
    /// Per-sandbox isolated HOME directory outside `workdir` so CLI tools (`npm`, `pip`, `git`, Chromium/NSS,
    /// `fontconfig`, etc.) never write dotfiles (`.npm/`, `.cache/`, `.config/`, `.pki/`, `.gitconfig`) into
    /// the user's project workspace.
    isolated_home: PathBuf,
    /// Host folder mounted on /tmp in the bwrap backend: one per chat, so a file saved to /tmp in one command is
    /// still there in the next (Claude Code's Bash tool keeps /tmp for the whole session; the WSL backend does the
    /// same with WSL_TMP_WRAP). Bug from terminal-task logs (a C build task, 2026-12-04): `mkdir -p /tmp/w && cat >
    /// /tmp/w/ref.c` in one call, then `cd /tmp/w` failed with "No such file or directory" in the next because each
    /// call got a fresh tmpfs. Subagents and folder switches carry it over (`share_tmp_from`).
    pub private_tmp: PathBuf,
    /// The chat whose saved outputs (/spill/<chat>/, data_dir/spill) bash sees read-only in the bwrap backend. Bug
    /// from benchmark logs (AssistantBench dev f880, build C, 2026-12-05): a capped bash output said "Full output
    /// saved to /spill/<chat>/001-bash.txt", then `wc`/`grep` on that path in bash failed with "No such file or
    /// directory" because only read/grep mapped /spill. Claude Code saves a large tool output to a file the Bash tool
    /// can read too. Same per-chat limit as the file tools (tools/mod.rs own_spill).
    pub spill_session: Option<String>,
}

/// argv, cwd, env (None = inherit), and a cleanup folder.
#[derive(Debug)]
pub struct Prepared {
    pub argv: Vec<String>,
    pub cwd: Option<String>,
    pub env: Option<Vec<(String, String)>>,
    pub cleanup: Option<PathBuf>,
}

impl Sandbox {
    pub fn new(settings: Arc<Settings>, workdir: &str, backend: Option<&str>, network: Option<bool>) -> Self {
        let cfg = &settings.sandbox;
        let _ = std::fs::create_dir_all(workdir);
        let wd = resolve(Path::new(workdir)).to_string_lossy().into_owned();
        let initial_git_common = validate_worktree_gitdir(&wd);
        let backend = backend.map(String::from).unwrap_or_else(|| cfg.backend.clone());
        let isolation = if backend == "native" { cfg.native_isolation.clone() } else { String::new() };
        let home_root = {
            let candidate = Path::new(&settings.paths.data_dir).join("sandbox-home");
            if settings.paths.data_dir.trim().is_empty() || is_within(&resolve(&candidate), Path::new(&wd)) {
                #[cfg(unix)]
                let tag = format!("arcnave-sandbox-home-{}", unsafe { libc::geteuid() });
                #[cfg(not(unix))]
                let tag = "arcnave-sandbox-home".to_string();
                std::env::temp_dir().join(tag)
            } else {
                candidate
            }
        };
        prune(&home_root, Duration::from_secs(86400));
        let id = uuid::Uuid::new_v4().simple().to_string();
        let isolated_home = home_root.join(&id);
        let private_tmp = home_root.join(format!("{id}-tmp"));
        Self {
            workdir: wd,
            network: network.unwrap_or(cfg.network),
            timeout_s: cfg.timeout_s.max(1) as u64,
            memory_mb: cfg.memory_mb,
            cpu_seconds: cfg.cpu_seconds,
            max_file_mb: cfg.max_file_mb,
            max_output: cfg.max_output_chars.max(0) as usize,
            ro_binds: cfg.ro_binds.iter().filter(|p| Path::new(p).exists()).cloned().collect(),
            ok: false,
            tested: false,
            reason: String::new(),
            scratch: None,
            isolation,
            isolated: false,
            isolation_reason: String::new(),
            web_hosts: Arc::new(Mutex::new(BTreeSet::new())),
            initial_git_common,
            isolated_home,
            private_tmp,
            spill_session: None,
            backend,
            settings,
        }
    }

    /// Host path of the isolated per-session HOME directory (always outside `self.workdir`).
    /// Creates the directory with private permissions (0700 on Unix) and, when networking is enabled,
    /// stages host public NSS CA trust files (`cert9.db`, `pkcs11.txt`, never `key4.db`) under
    /// `<home>/.pki/nssdb` so Chromium/NSS trusts host/proxy CAs without polluting the workspace.
    pub fn ensure_isolated_home(&self) -> PathBuf {
        let home = self.scratch.as_ref().map(|s| s.join("home")).unwrap_or_else(|| self.isolated_home.clone());
        let _ = std::fs::create_dir_all(&home);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700));
        }
        let _ = std::fs::create_dir_all(home.join(".config"));
        let _ = std::fs::create_dir_all(home.join(".cache").join("npm"));
        if self.network {
            if let Some(host_nss) = detect_host_public_nssdb(|k| std::env::var(k).ok(), |p| p.is_file()) {
                let target = home.join(".pki").join("nssdb");
                if !target.join("cert9.db").is_file() {
                    let _ = stage_public_nssdb(&host_nss, &target);
                }
            }
        }
        home
    }

    /// The chat's private /tmp folder on the host (created 0700 on first use); see `private_tmp`.
    pub fn ensure_private_tmp(&self) -> PathBuf {
        let d = self.private_tmp.clone();
        let _ = std::fs::create_dir_all(&d);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
        }
        d
    }

    /// A subagent or a new folder of the same chat keeps the chat's /tmp.
    pub fn share_tmp_from(&mut self, other: &Sandbox) {
        self.private_tmp = other.private_tmp.clone();
    }

    fn fail(&mut self, reason: impl Into<String>) -> bool {
        self.ok = false;
        self.tested = true;
        self.reason = reason.into();
        false
    }

    fn pass(&mut self, reason: impl Into<String>) -> bool {
        self.ok = true;
        self.tested = true;
        self.reason = reason.into();
        true
    }

    // ------------------------------------------------------------ self test
    /// (see `unsafe_flag_ok`)
    pub async fn self_test(&mut self) -> bool {
        if self.backend == "unsafe" {
            if !unsafe_flag_ok(std::env::var("ARCNAVE_ALLOW_UNSAFE_SANDBOX").ok().as_deref()) {
                return self.fail("unsafe backend requires ARCNAVE_ALLOW_UNSAFE_SANDBOX=1");
            }
            return self.pass("UNSAFE backend (dev only)");
        }
        if self.backend == "native" {
            return self.native_self_test().await;
        }
        if self.backend == "bwrap" && which("bwrap").is_none() {
            if !self.settings.sandbox.fail_closed && which("unshare").is_some() {
                self.backend = "unshare".into();
                return self.pass("fallback to unshare");
            }
            return self.fail("bwrap not installed (apt install bubblewrap)");
        }
        if self.backend == "unshare" && which("unshare").is_none() {
            return self.fail("unshare not available");
        }
        let r = match self.run("echo CANARY_OK; python3 -c 'print(1+1)'", Some(20), &[]).await {
            Ok(r) => r,
            Err(e) => return self.fail(format!("self-test exec failed: {e}")),
        };
        if !r.stdout.contains("CANARY_OK") || !r.stdout.contains('2') {
            return self.fail(format!("self-test output unexpected: {} {}", first(&r.stdout, 200), first(&r.stderr, 200)));
        }
        let probe = self.run("python3 -c \"import socket;s=socket.socket();s.settimeout(2);\ntry:\n  s.connect(('1.1.1.1',53));print('NET_OPEN')\nexcept Exception as e:\n  print('NET_CLOSED')\"", Some(15), &[]).await;
        if !probe.map(|p| p.stdout.contains("NET_CLOSED")).unwrap_or(false) {
            return self.fail("network reachable inside sandbox");
        }
        if self.backend == "bwrap" {
            let p = self.run("touch /usr/arcnave_probe 2>&1 && echo WRITE_OK || echo WRITE_DENIED", Some(10), &[]).await;
            if !p.map(|p| p.stdout.contains("WRITE_DENIED")).unwrap_or(false) {
                return self.fail("system dirs writable inside sandbox");
            }
        }
        let b = self.backend.clone();
        self.pass(format!("{b} ok"))
    }

    async fn native_self_test(&mut self) -> bool {
        if !cfg!(windows) {
            return self.fail("native backend is for the Windows desktop app only");
        }
        if git_bash().is_empty() {
            return self.fail("Git Bash not found (install Git for Windows, or set ARCNAVE_GIT_BASH)");
        }
        // 2026-11-18 (measured on the desktop app: a new chat waited ~5 s before its first model call; the Git Bash
        // canary and the WSL probe ran for every chat). Claude Code's sandbox runtime checks its sandbox once per
        // process (SandboxManager.initialize at start-up), not per session: a passing result is reused for 10 min;
        // the per-folder check (drive letter) still runs every time, and a failure is always tested again.
        let iso_wanted = self.isolation == "wsl";
        let cached = NATIVE_SELF_TEST.lock().ok().and_then(|g| g.clone());
        if let Some((when, iso, why)) = cached {
            if when.elapsed() < Duration::from_secs(600) && (!iso_wanted || iso) {
                self.pass("native ok (checked earlier in this process)");
                if iso_wanted {
                    if wsl_path(&self.workdir).is_none() {
                        self.isolated = false;
                        self.isolation_reason = format!("folder is not on a drive letter: {}", self.workdir);
                        eprintln!("[sandbox] WSL sandbox unavailable for {}: {}", self.workdir, self.isolation_reason);
                        if self.settings.sandbox.wsl_fail_if_unavailable {
                            let why = self.isolation_reason.clone();
                            return self.fail(format!("WSL sandbox unavailable: {why}"));
                        }
                    } else {
                        self.isolated = iso;
                        self.isolation_reason = why;
                    }
                }
                return true;
            }
        }
        // during the test itself commands may run
        self.ok = true;
        self.tested = false;
        let isolation = std::mem::take(&mut self.isolation); // the canary runs in Git Bash, not in WSL
        let r = self.run("echo CANARY_OK; python -c 'print(1+1)'", Some(30), &[]).await;
        self.isolation = isolation;
        match r {
            Ok(r) if r.stdout.contains("CANARY_OK") && r.stdout.contains('2') => {}
            Ok(r) => {
                return self.fail(format!("self-test output unexpected: {} {}", first(&r.stdout, 200), first(&r.stderr, 200)))
            }
            Err(e) => return self.fail(format!("self-test exec failed: {e}")),
        }
        self.pass("native ok");
        if self.isolation == "wsl" {
            self.wsl_self_test().await;
            if !self.isolated {
                // wsl.exe writes its own errors in UTF-16LE: drop the NULs so the reason reads as text
                self.isolation_reason = self.isolation_reason.replace('\0', "");
                // 2026-11-18 (chat t_7300d9352b: the probe failed, bash silently ran on Windows and the model
                // pip-installed bpy there; the reason was never written anywhere). Log it (harness.log), and with
                // sandbox.wsl_fail_if_unavailable stop instead of falling back, as Claude Code's
                // sandbox.failIfUnavailable does (CC2 sandboxing: "exit at startup instead" of running unsandboxed).
                eprintln!("[sandbox] WSL sandbox unavailable for {}: {}", self.workdir, self.isolation_reason);
                if self.settings.sandbox.wsl_fail_if_unavailable {
                    let why = self.isolation_reason.clone();
                    return self.fail(format!("WSL sandbox unavailable: {why}"));
                }
            }
        }
        if !iso_wanted || self.isolated {
            if let Ok(mut g) = NATIVE_SELF_TEST.lock() {
                *g = Some((Instant::now(), self.isolated, self.isolation_reason.clone()));
            }
        }
        true
    }

    /// Probe the WSL2 sandbox once: canary, Linux system read-only, no network with Web off, no Windows drives, not
    /// root, no Windows interop, Unix sockets blocked, no new user namespace. Any failure leaves isolated false.
    pub async fn wsl_self_test(&mut self) -> bool {
        self.isolated = false;
        self.isolation_reason.clear();
        if !cfg!(windows) || which("wsl.exe").is_none() {
            self.isolation_reason = "wsl.exe not found".into();
            return false;
        }
        if wsl_path(&self.workdir).is_none() {
            self.isolation_reason = format!("folder is not on a drive letter: {}", self.workdir);
            return false;
        }
        let probe = "echo CANARY_OK; python3 -c 'print(1+1)'\n\
            touch /usr/arcnave_probe 2>/dev/null && echo USR_WRITABLE || echo USR_DENIED\n\
            [ -e /mnt/c/Windows ] && echo MNT_VISIBLE || echo MNT_HIDDEN\n\
            [ \"$(id -u)\" = 0 ] && echo IS_ROOT || echo NOT_ROOT\n\
            [ -e /proc/sys/fs/binfmt_misc/WSLInterop ] && echo INTEROP_ON || echo INTEROP_OFF\n\
            python3 -c \"import socket;s=socket.socket();s.settimeout(2)\ntry:\n  s.connect(('1.1.1.1',53));print('NET_OPEN')\nexcept Exception: print('NET_CLOSED')\"\n\
            python3 -c \"import socket\ntry:\n  socket.socket(socket.AF_UNIX); print('UNIX_OPEN')\nexcept Exception: print('UNIX_BLOCKED')\"\n\
            unshare -U true 2>/dev/null && echo USERNS_OPEN || echo USERNS_BLOCKED\n";
        self.isolated = true;
        let prep = match self.wsl_prepare(probe, &[], Some(false)) {
            Ok(p) => p,
            Err(e) => {
                self.isolated = false;
                self.isolation_reason = format!("WSL sandbox probe failed: {e}");
                return false;
            }
        };
        let res = run_argv(&prep, Duration::from_secs(60)).await;
        if let Some(d) = &prep.cleanup {
            let _ = std::fs::remove_dir_all(d);
        }
        let (out, err) = match res {
            Ok(r) => (r.stdout, r.stderr),
            Err(e) => {
                self.isolated = false;
                self.isolation_reason = format!("WSL sandbox probe failed: {e}");
                return false;
            }
        };
        let want = ["CANARY_OK", "USR_DENIED", "MNT_HIDDEN", "NOT_ROOT", "INTEROP_OFF", "NET_CLOSED", "UNIX_BLOCKED",
                    "USERNS_BLOCKED"];
        let missing: Vec<&str> = want.iter().copied().filter(|w| !out.contains(w)).collect();
        if !missing.is_empty() || !format!("\n{}", out.replace('\r', "")).contains("\n2") {
            self.isolated = false;
            let m = if missing.is_empty() { vec!["python3"] } else { missing };
            self.isolation_reason = format!("WSL sandbox probe: missing {m:?}: {} {}", last(&out, 300), last(&err, 300));
            return false;
        }
        self.isolation_reason = "wsl ok".into();
        true
    }

    /// True when this bash command will run inside the WSL2 sandbox (no approval needed, CC2-17-57). A Windows
    /// program in any subcommand, or a Windows path argument, keeps it outside.
    pub fn runs_isolated(&self, cmd: &str) -> bool {
        if !(self.backend == "native" && self.isolated && self.isolation == "wsl") {
            return false;
        }
        runs_isolated_words(cmd)
    }

    /// True when the chat's folder is one of the harness's own git workspaces (paths.workspaces_dir: a checkpoint
    /// commit per user message), not a folder the user opened.
    pub fn in_workspaces(&self) -> bool {
        let base = &self.settings.paths.workspaces_dir;
        !base.is_empty() && is_within(&resolve(Path::new(&self.workdir)), &resolve(Path::new(base)))
    }

    pub fn runs_libreoffice(cmd: &str) -> bool {
        for words in parsed_segments(cmd).unwrap_or_default() {
            let w: Vec<&String> = words.iter().filter(|w| !shell::is_assignment(w)).collect();
            let Some(first) = w.first() else { continue };
            if LO_PROGRAMS.contains(&first.rsplit('/').next().unwrap_or("")) {
                return true;
            }
            if w[1..].iter().any(|x| { let x = x.replace('\\', "/"); LO_SCRIPTS.iter().any(|s| x.ends_with(s)) }) {
                return true;
            }
        }
        false
    }

    pub fn skills_root(&self) -> PathBuf {
        if self.backend == "native" {
            let key = sha1_smol::Sha1::from(self.workdir.to_lowercase().as_bytes()).digest().to_string();
            return Path::new(&self.settings.paths.data_dir).join("skillcopies").join(&key[..12]);
        }
        Path::new(&self.workdir).join(".skills")
    }

    pub fn bash_path(&self, p: Option<&str>) -> String {
        to_bash(p.unwrap_or(&self.workdir))
    }

    /// The name of this chat's private /tmp folder in the distro: the chat's scratch folder is
    /// <temp>/arcnave/<session id>/scratchpad, so its parent's name; "-" (a throwaway /tmp) when there is no scratch
    /// folder or its name is not plain letters, digits, _ and -.
    fn tmp_key(&self) -> String {
        let ok = |s: &str| !s.is_empty() && s != "-" && s.len() <= 80 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        self.scratch.as_ref().and_then(|s| s.parent()).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string())
            .filter(|n| ok(n)).unwrap_or_else(|| "-".to_string())
    }

    /// (argv, env) running cmd inside the WSL2 distro under `srt` (bubblewrap, seccomp Unix-socket filter, allow-only
    /// proxy). Reads deny-then-allow, writes only to the folder, the scratch folder and /var/tmp; .git/hooks and
    /// .git/config denied; domains: none with Web off, sandbox.wsl_web_domains + this chat's web_fetch hosts with Web on.
    /// sandbox.wsl_private_tmp: /tmp is writable too and is the chat's own folder (WSL_TMP_WRAP), as /tmp is private
    /// and writable in the bwrap backend and in Claude Code's sandbox (CC2-24-163); srt alone leaves /tmp read-only
    /// (chat t_befcdb109e, 2026-11-17: `cat > /tmp/fed.py` failed with "Read-only file system").
    pub fn wsl_prepare(&self, cmd: &str, env: &[(String, String)], network: Option<bool>) -> Result<Prepared, String> {
        let cfg = &self.settings.sandbox;
        let root = Path::new(&self.settings.paths.data_dir).join("wslcmd");
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        prune(&root, Duration::from_secs(86400));
        let d = root.join(uuid::Uuid::new_v4().simple().to_string());
        std::fs::create_dir(&d).map_err(|e| e.to_string())?;
        // The private mount is writable. The command staging directory is read-only inside WSL.
        let tmp = if cfg.wsl_private_tmp {
            "/tmp".to_string()
        } else {
            let tmp_host = match &self.scratch { Some(s) => s.join(".tmp"), None => d.join("tmp") };
            std::fs::create_dir_all(&tmp_host).map_err(|e| e.to_string())?;
            wsl_path(&tmp_host.to_string_lossy()).ok_or("temporary directory is not on a drive letter")?
        };
        let lin: Vec<(&str, String)> = vec![
            ("PATH", "/opt/arcnave/bin:/opt/arcnave/venv/bin:/usr/local/bin:/usr/bin:/bin".into()), ("HOME", tmp.clone()),
            ("LANG", "C.UTF-8".into()), ("TMPDIR", tmp.clone()), ("MPLCONFIGDIR", format!("{tmp}/mpl")),
            ("PYTHONUTF8", "1".into()), ("PYTHONIOENCODING", "utf-8".into()), ("PYTHONDONTWRITEBYTECODE", "1".into()),
            ("SAL_USE_VCLPLUGIN", "svp".into()), ("NODE_PATH", "/usr/local/lib/node_modules".into()),
            ("MATPLOTLIBRC", "/opt/arcnave/matplotlibrc".into()),
            // 2026-11-18 owner "proven fix panu claude mari" (web-artifacts-builder bundle failed twice):
            // pnpm 12 strictDepBuilds defaults to true, so skipped dependency build scripts abort the install
            // (ERR_PNPM_IGNORED_BUILDS). pnpm docs settings/build.md "strictDepBuilds"; false = scripts still not run,
            // only no error (pnpm <= 10 behaviour the skill was written for).
            ("pnpm_config_strict_dep_builds", "false".into()),
            // @swc/core 1.16 refuses a cache root whose ancestors another user can replace; every writable folder here
            // is on /mnt (DrvFS) -> ERR_SWC_NATIVE_CACHE. swc docs/native-addon-carriers.md: SWC_NATIVE_BINDING_CACHE =
            // "Absolute directory: use this cache root". Root-owned parents, arcnave-owned dir; write-allowed below.
            ("SWC_NATIVE_BINDING_CACHE", WSL_SWC_CACHE.into()),
            // 2026-11-22 owner "webapp-testing skill add panu" + "Yes, install pannu": Playwright looks for its browsers
            // under ~/.cache/ms-playwright and HOME here is the per-chat tmp folder. Playwright docs "Browsers >
            // Managing browser binaries": PLAYWRIGHT_BROWSERS_PATH names a shared folder (installed there as root,
            // read-only for the command).
            ("PLAYWRIGHT_BROWSERS_PATH", "/opt/arcnave/ms-playwright".into()),
            (AGENT_ENV.0, AGENT_ENV.1.into())]; // W017-49
        let var_ok = regex::Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").unwrap();
        // {**env, **lin}: lin wins, env order first
        let mut merged: Vec<(String, String)> = vec![];
        for (k, v) in env.iter().map(|(k, v)| (k.clone(), v.clone())).chain(lin.iter().map(|(k, v)| (k.to_string(), v.clone()))) {
            if let Some(slot) = merged.iter_mut().find(|(a, _)| *a == k) {
                slot.1 = v;
            } else {
                merged.push((k, v));
            }
        }
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
        let extra = srt_extra(&self.settings, &self.workdir, &home, network.unwrap_or(self.network));
        let unset = |k: &str| extra.unset_env.iter().any(|u| u == k);
        let mut script = String::new();
        for (k, v) in &merged {
            if var_ok.is_match(k) && !v.contains('\0') && !unset(k) {
                script.push_str(&format!("export {k}={}\n", sh_quote(v)));
            }
        }
        for k in extra.unset_env.iter().filter(|k| var_ok.is_match(k)) {
            script.push_str(&format!("unset {k}\n")); // sandboxing.md:407 credentials.env_vars deny
        }
        let wsl_workdir = wsl_path(&self.workdir).ok_or("folder is not on a drive letter")?;
        script.push_str(&format!("cd {} || exit 1\n{cmd}\n", sh_quote(&wsl_workdir)));
        std::fs::write(d.join("cmd.sh"), script.as_bytes()).map_err(|e| e.to_string())?;
        let folder = wsl_path(&self.workdir).ok_or("folder is not on a drive letter")?;
        let dw = wsl_path(&d.to_string_lossy()).unwrap_or_default();
        let mut reads = vec![folder.clone(), dw.clone()];
        // WSL_SWC_CACHE: one tool cache outside the folder, as Claude Code's sandbox.filesystem.allowWrite grants
        // ("If subprocess commands like kubectl, terraform, or npm need to write outside those directories", CC2 sandboxing)
        let mut writes = vec![folder.clone(), "/var/tmp".to_string(), WSL_SWC_CACHE.to_string()];
        if cfg.wsl_private_tmp {
            writes.push("/tmp".to_string());
            std::fs::write(d.join("tmpwrap.sh"), WSL_TMP_WRAP.as_bytes()).map_err(|e| e.to_string())?;
        }
        if !cfg.wsl_private_tmp && self.scratch.is_none() {
            writes.push(tmp.clone());
        }
        if let Some(sc) = self.scratch.as_ref().and_then(|s| wsl_path(&s.to_string_lossy())) {
            reads.push(sc.clone());
            writes.push(sc);
        }
        let sk = self.skills_root();
        if sk.exists() {
            if let Some(w) = wsl_path(&sk.to_string_lossy()) {
                reads.push(w);
            }
        }
        // SEC-5: Static deny rules for all protected paths even before they exist (plus `.git` if not a dir).
        let mut deny_w: Vec<String> = protected_static(&self.workdir).iter().map(|rel| format!("{folder}/{rel}")).collect();
        // SEC-2: Only mount the main `.git` directory if it was already a valid, symlink-free worktree link
        // BEFORE session start (`initial_git_common`). Never trust a `.git` file created/modified mid-session.
        if let Some(ref main_host) = self.initial_git_common {
            if let Some(w) = wsl_path(&main_host.to_string_lossy()) {
                reads.push(w.clone());
                writes.push(w.clone());
                deny_w.push(format!("{w}/hooks"));
                deny_w.push(format!("{w}/config"));
            }
        }
        let net = network.unwrap_or(self.network);
        let mut domains: Vec<String> = vec![];
        if net {
            // WebFetch(domain:...) allow rules join the allowlist only while Web is on (CLAUDE.md "Stay offline")
            for h in cfg.wsl_web_domains.iter().cloned().chain(self.web_hosts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).iter().cloned())
                .chain(extra.allowed_domains.iter().cloned()) {
                if !domains.contains(&h) {
                    domains.push(h);
                }
            }
        }
        reads.extend(extra.allow_read.iter().cloned());
        writes.extend(extra.allow_write.iter().cloned());
        deny_w.extend(extra.deny_write.iter().cloned());
        let mut deny_r: Vec<String> = vec!["/mnt".into(), "/home".into(), "/root".into()];
        deny_r.extend(extra.deny_read.iter().cloned());
        let mut conf = serde_json::json!({
            "network": {"allowedDomains": domains, "deniedDomains": extra.denied_domains},
            "filesystem": {"denyRead": deny_r, "allowRead": reads, "allowWrite": writes,
                           "denyWrite": deny_w}});
        if Self::runs_libreoffice(cmd) {
            // LibreOffice binds and connects to its own pipe: only that filter is lifted for this command
            conf["network"]["allowAllUnixSockets"] = serde_json::json!(true);
        }
        std::fs::write(d.join("settings.json"), conf.to_string()).map_err(|e| e.to_string())?;
        let mut argv: Vec<String> = vec!["wsl.exe".into(), "-d".into(), cfg.wsl_distro.clone(), "--cd".into(), folder, "--exec".into()];
        if cfg.wsl_private_tmp {
            argv.extend(["/bin/sh".to_string(), format!("{dw}/tmpwrap.sh"), self.tmp_key()]);
        }
        // 2026-11-18 owner "remove --as": no RLIMIT_AS here. It caps virtual address space, not RAM, so threaded tools
        // (pnpm: "spawn the cold link thread: Resource temporarily unavailable", glibc "failed to register TLS
        // destructor: out of memory") abort far below real use. Claude Code sets no per-command memory rlimit; its
        // cap is an opt-in session-wide memory cgroup (CLAUDE_CODE_TOOL_MEMORY_LIMIT, tools-reference "Memory limit
        // on Linux and WSL", CC1-15-54). Not ported yet (no systemd in the distro); the WSL VM's memory is the bound.
        // 2026-11-18 owner "Yes, fix and restart": no RLIMIT_CPU either. It sums every thread's CPU time, so a
        // 16-thread Cycles render reached 300 CPU-s in ~60 s wall and was SIGKILLed with no reason given (chat
        // t_37e498d50b, exit 137; reproduced: `prlimit --cpu=8` + threaded ffmpeg killed in ~1 s). Claude Code bounds a
        // command by wall-clock timeout only, chosen per call, with a named stop notice (tools-reference "Timeout and
        // output limits", "Time limit for background commands"); this harness's timeout_s / background jobs do that.
        argv.extend([
            "/usr/local/bin/srt".into(), "--settings".into(), wsl_path(&d.join("settings.json").to_string_lossy()).unwrap_or_default(),
            "--".into(), "/usr/bin/prlimit".into(),
            format!("--fsize={}", self.max_file_mb * 1024 * 1024),
            format!("--nproc={NPROC_LIMIT}"), // SDK-29-26, TOOLS-16-22: as bwrap's NPROC
            "/bin/bash".into(), format!("{dw}/cmd.sh")]);
        let penv: Vec<(String, String)> = std::env::vars()
            .filter(|(k, _)| { let u = k.to_uppercase(); !(u.starts_with("ARCNAVE_") || u.starts_with("BRIDGE_") || u.starts_with("WSLENV")) })
            .filter(|(k, _)| !unset(k))
            .collect();
        Ok(Prepared { argv, cwd: None, env: Some(penv), cleanup: Some(d) })
    }

    /// The user's own environment minus the harness's variables (Claude Code's commands inherit it).
    pub fn native_env(&self, extra: &[(String, String)]) -> Vec<(String, String)> {
        // SEC-21: Also strip sandbox.credentials `deny` (and `mask`) environment variables from native subprocesses.
        let cred_deny: Vec<String> = credential_deny_env(&self.settings);
        let mut env: Vec<(String, String)> = std::env::vars().filter(|(k, _)| {
            let u = k.to_uppercase();
            let denied_cred = cred_deny.iter().any(|d| d.eq_ignore_ascii_case(k));
            !(denied_cred || u.starts_with("ARCNAVE_") || u.starts_with("BRIDGE_") || u.starts_with("MSYS") || u.starts_with("ORIGINAL_PATH"))
        }).collect();
        let mut set = |k: &str, v: String| {
            if let Some(s) = env.iter_mut().find(|(a, _)| a.eq_ignore_ascii_case(k)) {
                s.1 = v;
            } else {
                env.push((k.to_string(), v));
            }
        };
        for (k, v) in extra {
            set(k, v.clone());
        }
        for (k, v) in [("PYTHONUTF8", "1"), ("PYTHONIOENCODING", "utf-8"), ("PYTHONDONTWRITEBYTECODE", "1"),
                       ("MPLBACKEND", "Agg"), ("CHERE_INVOKING", "1")] {
            set(k, v.to_string());
        }
        let shim = self.shim_dir();
        let sep = if cfg!(windows) { ";" } else { ":" };
        set("PATH", format!("{}{sep}{}", shim.to_string_lossy(), std::env::var("PATH").unwrap_or_default()));
        if let Some(lo) = lo_program(&self.settings) {
            set("LIBREOFFICE_PROGRAM", lo.to_string_lossy().into_owned());
        }
        env
    }

    fn shim_dir(&self) -> PathBuf {
        let d = Path::new(&self.settings.paths.data_dir).join("shim");
        let f = d.join("python3");
        if !f.exists() {
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(&f, "#!/bin/sh\nexec python \"$@\"\n");
        }
        let lo = lo_program(&self.settings);
        for name in ["soffice", "libreoffice"] {
            let s = d.join(name);
            match &lo {
                Some(lo) if !s.exists() => {
                    let exe = to_bash(&lo.join("soffice.exe").to_string_lossy());
                    let _ = std::fs::write(&s, format!("#!/bin/sh\nexec \"{exe}\" \"$@\"\n"));
                }
                None if s.exists() => {
                    let _ = std::fs::remove_file(&s);
                }
                _ => {}
            }
        }
        d
    }

    fn shell(&self) -> String {
        if self.settings.fixes.bash_shell && !cfg!(windows) && Path::new("/bin/bash").exists() {
            "/bin/bash".into()
        } else {
            "/bin/sh".into()
        }
    }

    fn proxy_needed(&self) -> bool {
        let c = &self.settings.sandbox;
        self.backend == "bwrap" && !(if self.network { &c.web_domains } else { &c.proxy_domains }).is_empty()
    }

    /// Start the allowlist proxy this command needs (bwrap with Web on or proxy_domains); call before prepare / popen.
    pub async fn ensure_network(&self) {
        if self.proxy_needed() {
            let _ = crate::netproxy::ensure(&self.settings, self.network).await;
        }
    }

    pub fn bwrap_argv(&self, cmd: &str, env: &[(String, String)]) -> Vec<String> {
        self.bwrap_argv_px(cmd, env, None)
    }

    fn bwrap_argv_px(&self, cmd: &str, env: &[(String, String)], px: Option<&Path>) -> Vec<String> {
        let mut a: Vec<String> = ["bwrap", "--clearenv", "--die-with-parent", "--new-session", "--unshare-user",
            "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--proc", "/proc", "--dev", "/dev"].iter()
            .map(|s| s.to_string()).collect();
        // the chat's own /tmp, kept between commands (see `private_tmp`)
        a.extend(["--bind".into(), self.ensure_private_tmp().to_string_lossy().into_owned(), "/tmp".into()]);
        if let Some(sid) = &self.spill_session {
            let host = Path::new(&self.settings.paths.data_dir).join("spill").join(sid);
            if std::fs::create_dir_all(&host).is_ok() {
                a.extend(["--ro-bind".into(), host.to_string_lossy().into_owned(), format!("/spill/{sid}")]);
            }
        }
        a.push("--bind".into());
        a.push(self.workdir.clone());
        a.push("/work".into());
        for rel in protected_existing(&self.workdir) {
            let p = Path::new(&self.workdir).join(rel);
            if p.exists() {
                a.extend(["--ro-bind".into(), p.to_string_lossy().into_owned(), format!("/work/{rel}")]);
            }
        }
        a.extend(["--chdir".into(), "/work".into(), "--unshare-net".into()]);
        if let Some(f) = px {
            // the allowlist proxy's socket folder (netproxy)
            a.extend(["--ro-bind".into(), f.to_string_lossy().into_owned(), crate::netproxy::SANDBOX_DIR.into()]);
        }
        for p in &self.ro_binds {
            a.extend(["--ro-bind".into(), p.clone(), p.clone()]);
        }
        for p in ["/usr/local", "/opt", "/etc/ld.so.cache", "/etc/ld.so.conf", "/etc/ld.so.conf.d", "/etc/fonts",
                  "/etc/resolv.conf", "/etc/hosts", "/etc/passwd", "/etc/group"] {
            if Path::new(p).exists() && !self.ro_binds.iter().any(|b| b == p) {
                a.extend(["--ro-bind".into(), p.into(), p.into()]);
            }
        }
        // Expose only the specific pre-installed shared browser / Node module caches named in env
        // (never the whole host $HOME) as read-only binds so sandboxed commands reuse existing
        // Playwright browsers and global node_modules instead of re-downloading them into /work.
        for cache_dir in shared_cache_ro_binds(env, &self.ro_binds) {
            a.extend(["--ro-bind".into(), cache_dir.clone(), cache_dir]);
        }
        // Expose the universal headless verifier script (`page_probe.js`) read-only inside bwrap
        // when it lives outside already-mounted system trees so full-sandbox verification works.
        if let Some(probe_path) = ensure_page_probe_js() {
            let covered = ["/usr", "/usr/local", "/opt"].iter().any(|r| probe_path.starts_with(r))
                || self.ro_binds.iter().any(|r| probe_path.starts_with(r))
                || probe_path.starts_with(&self.workdir);
            if !covered {
                let s = probe_path.to_string_lossy().into_owned();
                a.extend(["--ro-bind".into(), s.clone(), s]);
            }
        }
        // Bind the per-session isolated HOME directory outside /work (under /tmp/arcnave-home after
        // --tmpfs /tmp) so CLI tools (`npm`, `pip`, `git`, Chromium/NSS, `fontconfig`) write caches,
        // configs, and `.pki/nssdb` there instead of polluting the user's project workspace.
        let iso_home = self.ensure_isolated_home();
        a.extend(["--bind".into(), iso_home.to_string_lossy().into_owned(), "/tmp/arcnave-home".into()]);
        for (k, v) in env {
            a.extend(["--setenv".into(), k.clone(), v.clone()]);
        }
        a.extend(["--".into(), self.shell(), "-lc".into(), cmd.into()]);
        a
    }

    /// (argv, cwd, env) for one command on this backend; run() and popen() share it.
    pub fn prepare(&self, cmd: &str, extra_env: &[(String, String)]) -> Result<Prepared, SandboxUnavailable> {
        if self.backend != "unsafe" && !self.ok && self.tested {
            return Err(SandboxUnavailable(self.reason.clone()));
        }
        if self.backend != "unsafe" && !self.ok && !self.tested && !self.reason.is_empty() {
            return Err(SandboxUnavailable(self.reason.clone()));
        }
        let path = if self.settings.fixes.env_probe { "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" }
                   else { "/usr/local/bin:/usr/bin:/bin" };
        // Benchmark lane (the harness runs inside a task container, backend "unsafe" + fixes.container_env_line): the
        // container's own PATH, as its image set it, with the sbin folders. Bug from logs, TB smoke 2026-11-26
        // (configure-git-webserver): commands ran with PATH=/usr/local/bin:/usr/bin:/bin, so nginx and useradd were
        // "not found" until the model exported /usr/sbin itself, and anything an image puts on PATH (conda, cargo, go)
        // was hidden. Claude Code's Bash tool runs with the environment of the shell it was started from.
        let own_path = if self.backend == "unsafe" && self.settings.fixes.container_env_line {
            std::env::var("PATH").ok().filter(|p| !p.trim().is_empty()).map(|p| {
                let mut parts: Vec<String> = p.split(':').filter(|x| !x.is_empty()).map(String::from).collect();
                for extra in ["/usr/local/sbin", "/usr/local/bin", "/usr/sbin", "/usr/bin", "/sbin", "/bin"] {
                    if !parts.iter().any(|x| x == extra) {
                        parts.push(extra.to_string());
                    }
                }
                parts.join(":")
            })
        } else {
            None
        };
        let path = own_path.as_deref().unwrap_or(path);
        let mut base: Vec<(String, String)> = [("PATH", path), ("HOME", "/work"), ("LANG", "C.UTF-8"),
            ("PYTHONDONTWRITEBYTECODE", "1"), ("MPLBACKEND", "Agg"), ("TMPDIR", "/tmp"), ("MPLCONFIGDIR", "/tmp"),
            ("OPENBLAS_NUM_THREADS", "1"), ("OMP_NUM_THREADS", "1"), AGENT_ENV /* W017-49 */].iter()
            .map(|(k, v)| (k.to_string(), v.to_string())).collect();
        for (k, v) in detect_host_tool_caches(|k| std::env::var(k).ok(), |p| p.is_dir()) {
            if !base.iter().any(|(a, _)| a == &k) {
                base.push((k, v));
            }
        }
        if self.network {
            for (k, v) in detect_system_ca_env(|k| std::env::var(k).ok(), |p| p.exists()) {
                if !base.iter().any(|(a, _)| a == &k) {
                    base.push((k, v));
                }
            }
        }
        for (k, v) in extra_env {
            if let Some(s) = base.iter_mut().find(|(a, _)| a == k) {
                s.1 = v.clone();
            } else {
                base.push((k.clone(), v.clone()));
            }
        }
        // Benchmark lane only (backend "unsafe" + fixes.container_env_line): variables the container was started with
        // and that ARCNAVE_PASS_ENV names reach the commands. Bug from logs, Harness-Bench smoke 2026-11-26: the
        // controller starts every harness container with GIT_CONFIG_GLOBAL (git safe.directory) and a HOME outside
        // the task folder; the commands got neither, so git ended with exit 128 until the model exported its own
        // config, and HOME = the task folder put .gitconfig into the workspace the benchmark compares. Harness-Bench
        // gives a harness that filters the environment the same list (tools/harness_runtime.py, nanobot
        // "allowedEnvKeys"); Claude Code's Bash tool runs with the environment of the shell it was started from.
        let passed = if self.backend == "unsafe" && self.settings.fixes.container_env_line {
            pass_env(&std::env::var("ARCNAVE_PASS_ENV").unwrap_or_default(), |k| std::env::var(k).ok())
        } else {
            vec![]
        };
        let home_passed = passed.iter().any(|(k, _)| k == "HOME");
        for (k, v) in passed {
            match base.iter_mut().find(|(a, _)| *a == k) {
                Some(s) => s.1 = v,
                None => base.push((k, v)),
            }
        }
        let skip = |keys: &[&str]| -> Vec<(String, String)> {
            base.iter().filter(|(k, _)| !keys.contains(&k.as_str())).cloned().collect()
        };
        fn set_env(env: &mut Vec<(String, String)>, k: &str, v: &str, only_missing: bool) {
            match env.iter_mut().find(|(a, _)| a == k) {
                Some(s) if !only_missing => s.1 = v.to_string(),
                Some(_) => {}
                None => env.push((k.to_string(), v.to_string())),
            }
        }
        fn apply_isolated_home_env(env: &mut Vec<(String, String)>, home: &str) {
            set_env(env, "HOME", home, false);
            set_env(env, "XDG_CONFIG_HOME", &format!("{home}/.config"), true);
            set_env(env, "XDG_CACHE_HOME", &format!("{home}/.cache"), true);
            set_env(env, "npm_config_cache", &format!("{home}/.cache/npm"), true);
        }
        match self.backend.as_str() {
            "bwrap" => {
                let mut env = base.clone();
                if !home_passed {
                    apply_isolated_home_env(&mut env, "/tmp/arcnave-home");
                }
                if !self.proxy_needed() {
                    return Ok(Prepared { argv: self.bwrap_argv(cmd, &env), cwd: None, env: None, cleanup: None });
                }
                let Some(folder) = crate::netproxy::running(self.network) else {
                    return Err(SandboxUnavailable("the sandbox network proxy is not running (it needs Unix sockets: \
                                                   Linux with the bwrap backend)".into()));
                };
                let url = format!("http://127.0.0.1:{}", crate::netproxy::PORT);
                for k in ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"] {
                    set_env(&mut env, k, &url, false);
                }
                set_env(&mut env, "NO_PROXY", "localhost,127.0.0.1", false);
                set_env(&mut env, "no_proxy", "localhost,127.0.0.1", false);
                // PEP 668: /usr is read-only here, pip installs into the user site under isolated HOME
                set_env(&mut env, "PIP_BREAK_SYSTEM_PACKAGES", "1", true);
                set_env(&mut env, "PIP_USER", "1", true);
                let path = env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.clone()).unwrap_or_default();
                let bin_dir = if home_passed { "/work/.local/bin" } else { "/tmp/arcnave-home/.local/bin" };
                set_env(&mut env, "PATH", &format!("{bin_dir}:{path}"), false);
                // /tmp persists between commands, so clear the previous command's ready mark before starting this one's forwarder
                let full = format!("rm -f {r}\npython3 {d}/fwd.py >/dev/null 2>&1 &\nfor i in $(seq 40); do [ -e {r} ] && break; sleep 0.05; done\n{cmd}",
                                   d = crate::netproxy::SANDBOX_DIR, r = crate::netproxy::READY);
                Ok(Prepared { argv: self.bwrap_argv_px(&full, &env, Some(&folder)), cwd: None, env: None, cleanup: None })
            }
            "native" if self.runs_isolated(cmd) => {
                let mut p = self.wsl_prepare(cmd, &skip(&["PATH", "HOME", "TMPDIR", "MPLCONFIGDIR"]), None)
                    .map_err(SandboxUnavailable)?;
                p.cleanup = None; // the command file stays until prune (a background job reads it later)
                Ok(p)
            }
            "native" => Ok(Prepared {
                argv: vec![if cfg!(windows) { git_bash() } else { self.shell() }, "-lc".into(), cmd.into()],
                cwd: Some(self.workdir.clone()),
                env: Some(self.native_env(&skip(&["PATH", "HOME", "LANG", "TMPDIR", "MPLCONFIGDIR"]))),
                cleanup: None,
            }),
            "unshare" => {
                let mut env = base;
                if !home_passed {
                    let iso = self.ensure_isolated_home();
                    apply_isolated_home_env(&mut env, &iso.to_string_lossy());
                }
                Ok(Prepared {
                    argv: vec!["unshare".into(), "-rn".into(), "--".into(), self.shell(), "-lc".into(),
                               format!("cd {} && {cmd}", sh_quote(&self.workdir))],
                    cwd: None,
                    env: Some(env),
                    cleanup: None,
                })
            }
            _ => {
                let sh = if cfg!(windows) { which("sh").map(|p| p.to_string_lossy().into_owned()).unwrap_or("/bin/sh".into()) }
                         else { self.shell() };
                let mut env = base;
                if !home_passed {
                    let iso = self.ensure_isolated_home();
                    apply_isolated_home_env(&mut env, &iso.to_string_lossy());
                }
                Ok(Prepared { argv: vec![sh, "-lc".into(), cmd.into()], cwd: Some(self.workdir.clone()), env: Some(env),
                              cleanup: None })
            }
        }
    }

    pub async fn run(&self, cmd: &str, timeout_s: Option<u64>, env: &[(String, String)]) -> Result<ExecResult, SandboxUnavailable> {
        self.ensure_network().await;
        let p = self.prepare(cmd, env)?;
        let t = timeout_s.unwrap_or(self.timeout_s);
        let limits = Limits { memory_mb: self.memory_mb, cpu_seconds: self.cpu_seconds, max_file_mb: self.max_file_mb };
        // audit H9: only max_output characters of stdout (a quarter of that of stderr) are kept in memory while the
        // pipes are drained; the result is the same head + "[truncated N chars]" + tail as before (see Capture)
        let keep = Some((self.max_output, self.max_output / 4));
        let mut r = run_argv_limited(&p, Duration::from_secs(t), Some(limits), keep).await
            .map_err(|e| SandboxUnavailable(format!("could not start the command: {e}")))?;
        if r.timed_out {
            r.stderr.push_str(&format!("\n[timeout after {t}s]"));
        }
        Ok(r)
    }

    pub fn supports_background(&self) -> bool {
        self.ok && ["bwrap", "unshare", "unsafe", "native"].contains(&self.backend.as_str())
    }

    /// Start cmd as a job with stdout in out_path and stderr in err_path (or merged), both outside /work.
    pub fn popen(&self, cmd: &str, out_path: &Path, err_path: Option<&Path>) -> Result<JobChild, SandboxUnavailable> {
        if !self.supports_background() {
            let why = if self.reason.is_empty() { "self-test not run" } else { &self.reason };
            return Err(SandboxUnavailable(format!("background commands are not available on the {} backend \
                                                   (sandbox not ready: {why})", self.backend)));
        }
        let p = self.prepare(cmd, &[])?;
        if let Some(d) = out_path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let io = |e: std::io::Error| SandboxUnavailable(format!("could not start the command: {e}"));
        let f = std::fs::File::create(out_path).map_err(io)?;
        let g = match err_path { Some(e) => Stdio::from(std::fs::File::create(e).map_err(io)?),
                                 None => Stdio::from(f.try_clone().map_err(io)?) };
        let limits = Limits { memory_mb: self.memory_mb, cpu_seconds: self.cpu_seconds, max_file_mb: self.max_file_mb };
        let mut c = command(&p, Some(limits));
        c.stdout(Stdio::from(f)).stderr(g).stdin(Stdio::null());
        let child = c.spawn().map_err(io)?;
        let job = Job::new().filter(|j| j.assign(&child));
        Ok(JobChild { child, job, argv: p.argv })
    }

    /// Map a path the model sees (/work/..., /spill/...) to the host path; escapes are refused.
    pub fn host_path(&self, sandbox_path: &str) -> Result<PathBuf, PathDenied> {
        let p = sandbox_path;
        if p == "/spill" || p.starts_with("/spill/") {
            let root = resolve(&Path::new(&self.settings.paths.data_dir).join("spill"));
            let hp = resolve(&root.join(p["/spill".len()..].trim_start_matches('/')));
            if !is_within(&hp, &root) {
                return Err(PathDenied(format!("path escapes spill dir: {sandbox_path}")));
            }
            return Ok(hp);
        }
        if self.backend == "native" {
            return self.native_host_path(p);
        }
        // Bug from logs (an office editing task, arc/qwen): bash wrote scratch files under /tmp, then
        // write(path="/tmp/fix_tables.py") failed with "path outside workspace" and the model rewrote the script
        // through a heredoc (one wasted ~45 s step). Claude Code's Read/Write/Edit reach /tmp like bash does; with the
        // per-chat /tmp bind (bwrap) the file tools map /tmp/... to the same private host dir.
        if self.backend == "bwrap" && (p == "/tmp" || p.starts_with("/tmp/")) {
            let root = resolve(&self.ensure_private_tmp());
            let hp = resolve(&root.join(p["/tmp".len()..].trim_start_matches('/')));
            if !is_within(&hp, &root) {
                return Err(PathDenied(format!("path escapes /tmp: {sandbox_path}")));
            }
            return Ok(hp);
        }
        let rel = if p == "/work" || p.starts_with("/work/") {
            p["/work".len()..].trim_start_matches('/').to_string()
        } else if p.starts_with('/') {
            if self.backend == "unsafe" && self.settings.fixes.container_paths {
                return Ok(resolve(Path::new(p)));
            }
            return Err(PathDenied(format!("path outside workspace: {sandbox_path}")));
        } else {
            p.to_string()
        };
        let root = PathBuf::from(&self.workdir);
        let hp = resolve(&root.join(rel));
        if !is_within(&hp, &root) {
            return Err(PathDenied(format!("path escapes workspace: {sandbox_path}")));
        }
        Ok(hp)
    }

    /// True when the path a write/edit names is itself a link (also a dangling one). Fix SA-L1 (security audit
    /// 2026-11-25): resolve() cannot follow a dangling link, so `/work/l -> ../../outside` passed the folder check and
    /// std::fs::write then created the target outside the folder. Claude Code permissions, symlinks: "If the path
    /// Claude asks to edit or write is itself a symlink, the Edit and Write tools refuse".
    /// RS-04: Fold `..` lexically and check `symlink_metadata` on every ancestor component under the root so
    /// `/work/nonexistent/../evil` (dangling symlink) or `/work/link_dir/file` cannot bypass the check.
    pub fn requested_is_link(&self, p: &str) -> bool {
        let rest = |prefix: &str| p[prefix.len()..].trim_start_matches('/').to_string();
        let (base, raw) = if p == "/work/.skills" || p.starts_with("/work/.skills/") {
            let b = self.skills_root();
            (b.clone(), b.join(rest("/work/.skills")))
        } else if let (Some(sc), true) = (&self.scratch, p == "/work/scratchpad" || p.starts_with("/work/scratchpad/")) {
            (sc.clone(), sc.join(rest("/work/scratchpad")))
        } else if let (Some(sc), true) = (&self.scratch, p == "/work/rows" || p.starts_with("/work/rows/")) {
            (sc.clone(), sc.join(rest("/work/")))
        } else if p == "/work" || p.starts_with("/work/") {
            let b = PathBuf::from(&self.workdir);
            (b.clone(), b.join(rest("/work")))
        } else {
            let b = PathBuf::from(&self.workdir);
            let h = PathBuf::from(if self.backend == "native" { from_bash(p) } else { p.to_string() });
            let joined = if h.is_absolute() { h } else { b.join(h) };
            (b, joined)
        };
        // Lexical normalization folding `.` and `..` without following symlinks.
        let mut norm = PathBuf::new();
        for c in raw.components() {
            match c {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => { norm.pop(); }
                other => norm.push(other.as_os_str()),
            }
        }
        // Check every component after `base` (or the full path if outside `base`) for symlinks.
        let check_from = if let Ok(rel) = norm.strip_prefix(&base) {
            let mut cur = base;
            for c in rel.components() {
                cur.push(c.as_os_str());
                if std::fs::symlink_metadata(&cur).is_ok_and(|md| md.file_type().is_symlink()) {
                    return true;
                }
            }
            return false;
        } else {
            norm
        };
        has_symlink_component(&check_from)
    }

    fn native_host_path(&self, p: &str) -> Result<PathBuf, PathDenied> {
        let root = PathBuf::from(&self.workdir);
        let sk = resolve(&self.skills_root());
        let under = |base: &Path, prefix: &str, what: &str| -> Result<PathBuf, PathDenied> {
            let hp = resolve(&base.join(p[prefix.len()..].trim_start_matches('/')));
            if !is_within(&hp, base) {
                return Err(PathDenied(format!("path escapes the {what} folder: {p}")));
            }
            Ok(hp)
        };
        if p == "/work/.skills" || p.starts_with("/work/.skills/") {
            return under(&sk, "/work/.skills", "skills");
        }
        if let Some(sc) = &self.scratch {
            let sc = resolve(sc);
            if p == "/work/rows" || p.starts_with("/work/rows/") {
                let hp = resolve(&sc.join(&p["/work/".len()..]));
                if !is_within(&hp, &sc) {
                    return Err(PathDenied(format!("path escapes the scratch folder: {p}")));
                }
                return Ok(hp);
            }
            if p == "/work/scratchpad" || p.starts_with("/work/scratchpad/") {
                return under(&sc, "/work/scratchpad", "scratch");
            }
        }
        let hp = if p == "/work" || p.starts_with("/work/") {
            resolve(&root.join(p["/work".len()..].trim_start_matches('/')))
        } else {
            let h = PathBuf::from(from_bash(p));
            resolve(&if h.is_absolute() { h } else { root.join(h) })
        };
        if is_within(&hp, &sk) {
            return Ok(hp);
        }
        if let Some(sc) = &self.scratch {
            if is_within(&hp, &resolve(sc)) {
                return Ok(hp);
            }
        }
        if !is_within(&hp, &root) {
            return Err(PathDenied(format!("path outside the chat's folder ({}): {p}", self.workdir)));
        }
        Ok(hp)
    }
}

/// The WSL decision without a Sandbox (pure on the command text).
pub fn runs_isolated_words(cmd: &str) -> bool {
    let Some(segs) = parsed_segments(cmd).filter(|s| !s.is_empty()) else { return true };
    for words in segs {
        let w: Vec<&String> = words.iter().filter(|w| !shell::is_assignment(w)).collect();
        let Some(first) = w.first() else { continue };
        let prog = first.replace('\\', "/");
        let base = prog.rsplit('/').next().unwrap_or("").to_lowercase();
        if WIN_PROGRAMS.contains(&base.as_str()) || WIN_EXT.iter().any(|e| base.ends_with(e)) || drive_path_start(&prog) {
            return false;
        }
        if w[1..].iter().any(|x| drive_arg(x)) {
            return false;
        }
    }
    true
}

fn first(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn last(s: &str, n: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    c[c.len().saturating_sub(n)..].iter().collect()
}

/// <repo>\tools\libreoffice\program when LibreOffice was extracted there (Windows only).
pub fn lo_program(settings: &Settings) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let _ = settings;
    let harness = crate::config::install_root();
    let p = harness.parent()?.join("tools").join("libreoffice").join("program");
    if p.join("soffice.exe").is_file() { Some(p) } else { None }
}

#[derive(Clone, Copy)]
#[cfg_attr(windows, allow(dead_code))] // rlimits apply on Linux only
struct Limits {
    #[allow(dead_code)] // kept for config/struct parity; RLIMIT_AS is intentionally not applied (breaks V8/Chromium/JVM/Go)
    memory_mb: i64,
    #[allow(dead_code)] // kept for config/struct parity; RLIMIT_CPU sums thread CPU time and kills multi-threaded tools
    cpu_seconds: i64,
    max_file_mb: i64,
}

fn command(p: &Prepared, limits: Option<Limits>) -> Command {
    let mut c = Command::new(&p.argv[0]);
    c.args(&p.argv[1..]);
    if let Some(d) = &p.cwd {
        c.current_dir(d);
    }
    if let Some(env) = &p.env {
        c.env_clear();
        c.envs(env.iter().map(|(k, v)| (k, v)));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = limits;
        c.creation_flags(0x0000_0200 | 0x0800_0000); // CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        if let Some(l) = limits {
            // Read env before fork so pre_exec only calls async-signal-safe libc functions.
            let nproc = std::env::var("ARCNAVE_SANDBOX_NPROC")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(NPROC_LIMIT);
            let fsize = (l.max_file_mb.max(1) as u64).saturating_mul(1024 * 1024);
            unsafe {
                c.pre_exec(move || {
                    let set = |r, v: u64| {
                        let lim = libc::rlimit { rlim_cur: v as libc::rlim_t, rlim_max: v as libc::rlim_t };
                        libc::setrlimit(r, &lim);
                    };
                    // Parity with WSL branch (lines 1072-1086): do not set RLIMIT_AS or RLIMIT_CPU.
                    // RLIMIT_AS caps virtual address space (not RSS), causing Chromium/V8/PartitionAlloc
                    // (SIGTRAP exit 133), JVM, Go, and threaded tools to abort far below real memory use.
                    // RLIMIT_CPU sums across all threads and kills multi-threaded builds/rendering early;
                    // wall-clock timeouts and process-group termination bound execution time instead.
                    set(libc::RLIMIT_FSIZE, fsize);
                    set(libc::RLIMIT_NPROC, nproc);
                    libc::setsid();
                    Ok(())
                });
            }
        }
    }
    c
}

/// A Windows Job Object holding a command and every process it starts (Microsoft: "TerminateJobObject terminates all
/// processes currently associated with the job"; Cargo puts its children in a job for the same reason). Fix S3: the
/// Python harness killed a timed-out command with `taskkill /T`, which does not reach the programs Git Bash starts:
/// `sleep 30` with a 2 s timeout came back after 30.5 s (reproduced 2026-11-15). Elsewhere this is a no-op (the
/// command is a process-group leader and the group is killed).
pub struct Job {
    #[cfg(windows)]
    h: windows_sys::Win32::Foundation::HANDLE,
}

unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    pub fn new() -> Option<Self> {
        #[cfg(windows)]
        {
            let h = unsafe { windows_sys::Win32::System::JobObjects::CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if h.is_null() { None } else { Some(Self { h }) }
        }
        #[cfg(not(windows))]
        {
            Some(Self {})
        }
    }

    /// Put a just-started child in the job (its later children follow it in).
    pub fn assign(&self, child: &std::process::Child) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            unsafe { windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(self.h, child.as_raw_handle() as _) != 0 }
        }
        #[cfg(not(windows))]
        {
            let _ = child;
            true
        }
    }

    pub fn terminate(&self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::JobObjects::TerminateJobObject(self.h, 1);
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // closing the handle leaves the processes running (no KILL_ON_JOB_CLOSE): a job ends only when killed
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.h);
        }
    }
}

/// A background command and the job that holds its process tree.
pub struct JobChild {
    pub child: std::process::Child,
    pub job: Option<Job>,
    pub argv: Vec<String>,
}

impl JobChild {
    pub fn kill(&mut self) {
        kill_tree(&mut self.child, &self.argv, self.job.as_ref());
    }
}

/// Stop a command and every process it started. A command in the WSL2 sandbox first gets SIGTERM inside the distro so
/// srt can clean up its placeholder files; then the job (Windows) or the process group (POSIX) is killed;
/// `taskkill /T /F` stays as the fallback when no job could be made.
pub fn kill_tree(child: &mut std::process::Child, argv: &[String], job: Option<&Job>) {
    #[cfg(windows)]
    {
        if argv.len() > 4 && argv[0] == "wsl.exe" && argv.iter().any(|a| a == "/usr/local/bin/srt") {
            let tag = argv.iter().find(|a| a.ends_with("/settings.json"))
                .and_then(|a| a.rsplit('/').nth(1)).unwrap_or("").to_string();
            if tag.len() == 32 && tag.chars().all(|c| c.is_ascii_hexdigit()) {
                let _ = Command::new("wsl.exe").args(["-d", &argv[2], "--exec", "pkill", "-TERM", "-f", &tag])
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                let t0 = Instant::now();
                while t0.elapsed() < Duration::from_secs(5) {
                    if let Ok(Some(_)) = child.try_wait() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
        match job {
            Some(j) => j.terminate(),
            None => {
                let _ = Command::new("taskkill").args(["/PID", &child.id().to_string(), "/T", "/F"])
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
            }
        }
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(5) {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
    }
    #[cfg(unix)]
    {
        let _ = (argv, job);
        unsafe {
            libc::killpg(child.id() as i32, libc::SIGKILL);
        }
        let _ = child.kill();
    }
}

/// The WSL probe: its few marker lines are read whole (no output cap).
async fn run_argv(p: &Prepared, timeout: Duration) -> Result<ExecResult, String> {
    run_argv_limited(p, timeout, None, None).await
}

/// Run to the end or the timeout; at the timeout the whole process tree is killed and the output read so far kept
/// (Python _run_nt / _run_posix: killing only the child left grandchildren holding the pipes). Output is UTF-8.
/// `keep`: (stdout, stderr) character limits; None keeps all output (helpers that return JSON, git, the probe).
async fn run_argv_limited(p: &Prepared, timeout: Duration, limits: Option<Limits>, keep: Option<(usize, usize)>)
                          -> Result<ExecResult, String> {
    let mut c = command(p, limits);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let argv = p.argv.clone();
    // parity p32 (2026-11-28): Stop ended the turn but `sleep 300` kept running in WSL until its own end, because the
    // blocking thread outlives the dropped future. Claude Code stops the running command when the user interrupts
    // (Esc); the flag below is set when this future is dropped and the loop then kills the process tree.
    struct CancelOnDrop(Arc<std::sync::atomic::AtomicBool>);
    impl Drop for CancelOnDrop {
        fn drop(&mut self) {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let _guard = CancelOnDrop(flag.clone());
    tokio::task::spawn_blocking(move || run_blocking_c(c, &argv, timeout, Some(flag), keep)).await.map_err(|e| e.to_string())?
}

/// Audit H9 (2026-11-29): a command's output was read whole into memory (a `yes` or a huge log could take all RAM)
/// and only cut afterwards. Claude Code bounds the command output it keeps (bashOutputMaxChars /
/// BASH_MAX_OUTPUT_LENGTH: "Claude receives up to 30,000 characters inline", Claude Code docs settings-reference.md:
/// 2390-2404 in docs/reference/anthropic-raw/inv/raw/CC-20261125); here the bound is sandbox.max_output_chars. The
/// pipe is still read to its end (so the child never blocks on a full pipe), but only the first and the last
/// `4 * limit + 4` bytes are kept (room for `limit` UTF-8 characters on each side) and the characters in between
/// are counted, so the result equals `truncate(full_output, limit)` for UTF-8 output.
#[derive(Default)]
struct Capture {
    head: Vec<u8>,
    tail: std::collections::VecDeque<u8>,
    /// bytes kept on each side; None keeps everything in `head`
    side: Option<usize>,
    /// characters seen (UTF-8 lead bytes)
    chars: usize,
    dropped: bool,
}

impl Capture {
    fn new(limit: Option<usize>) -> Self {
        Capture { side: limit.map(|n| n.saturating_mul(4).saturating_add(4)), ..Default::default() }
    }

    fn push(&mut self, b: &[u8]) {
        self.chars += b.iter().filter(|&&x| x & 0xC0 != 0x80).count();
        let Some(side) = self.side else {
            self.head.extend_from_slice(b);
            return;
        };
        let room = side.saturating_sub(self.head.len()).min(b.len());
        self.head.extend_from_slice(&b[..room]);
        let rest = &b[room..];
        if rest.len() >= side {
            self.dropped |= !self.tail.is_empty() || rest.len() > side;
            self.tail.clear();
            self.tail.extend(&rest[rest.len() - side..]);
        } else {
            let over = (self.tail.len() + rest.len()).saturating_sub(side);
            if over > 0 {
                self.dropped = true;
                self.tail.drain(..over);
            }
            self.tail.extend(rest);
        }
    }

    fn read_from_shared(cap: Arc<std::sync::Mutex<Self>>, mut r: Box<dyn Read + Send>) {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match r.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if let Ok(mut g) = cap.lock() {
                        g.push(&buf[..n]);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    }

    /// The text and whether it was cut: `truncate(text, limit)` when a limit was set, all of it when not.
    fn finish(mut self, limit: Option<usize>) -> (String, bool) {
        let Some(limit) = limit else { return (String::from_utf8_lossy(&self.head).into_owned(), false) };
        if !self.dropped {
            let mut all = std::mem::take(&mut self.head);
            all.extend(self.tail.iter());
            return truncate(&String::from_utf8_lossy(&all), limit);
        }
        let head: String = String::from_utf8_lossy(&self.head).chars().take(limit / 2).collect();
        let tail_len = limit - limit / 2;
        let t = String::from_utf8_lossy(self.tail.make_contiguous()).into_owned();
        let skip = t.chars().count().saturating_sub(tail_len);
        let tail: String = t.chars().skip(skip).collect();
        (format!("{head}\n...[truncated {} chars]...\n{tail}", self.chars.saturating_sub(limit)), true)
    }
}

/// Maximum time to keep draining stdout/stderr pipes after the child process itself has already
/// exited. Bounds detached-grandchild pipe hangs (e.g. a forgotten background server holding FD 1/2
/// open) while still capturing all bytes already flushed by the exited command.
const POST_EXIT_PIPE_DRAIN_MS: u64 = 300;

/// Spawn `c`, read both pipes, and kill the whole tree at the timeout (exit code 124).
fn run_blocking(c: Command, argv: &[String], timeout: Duration) -> Result<ExecResult, String> {
    run_blocking_c(c, argv, timeout, None, None)
}

fn run_blocking_c(mut c: Command, argv: &[String], timeout: Duration, cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
                  keep: Option<(usize, usize)>) -> Result<ExecResult, String> {
    {
        let t0 = Instant::now();
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        let job = Job::new().filter(|j| j.assign(&child));
        let (keep_out, keep_err) = (keep.map(|k| k.0), keep.map(|k| k.1));
        let read_all = |r: Box<dyn Read + Send>, limit: Option<usize>| {
            let cap = Arc::new(std::sync::Mutex::new(Capture::new(limit)));
            let cap_t = cap.clone();
            let h = std::thread::spawn(move || Capture::read_from_shared(cap_t, r));
            (h, cap)
        };
        let (out_t, out_cap) = read_all(Box::new(child.stdout.take().unwrap()), keep_out);
        let (err_t, err_cap) = read_all(Box::new(child.stderr.take().unwrap()), keep_err);
        let mut timed_out = false;
        let code = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st.code().unwrap_or(-1),
                Ok(None) if t0.elapsed() >= timeout => {
                    timed_out = true;
                    kill_tree(&mut child, argv, job.as_ref());
                    let _ = child.wait();
                    break 124;
                }
                Ok(None) if cancel.as_ref().is_some_and(|f| f.load(std::sync::atomic::Ordering::SeqCst)) => {
                    kill_tree(&mut child, argv, job.as_ref());
                    let _ = child.wait();
                    break 130;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(e) => return Err(e.to_string()),
            }
        };
        // A detached grandchild may still hold stdout/stderr open after `child` exits. Wait up to one
        // shared bounded drain window for both reader threads to hit EOF, then snapshot whatever bytes
        // were already captured instead of stalling 10-20s and discarding all output.
        let drain_deadline = Instant::now() + Duration::from_millis(POST_EXIT_PIPE_DRAIN_MS);
        while (!out_t.is_finished() || !err_t.is_finished()) && Instant::now() < drain_deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        if out_t.is_finished() {
            let _ = out_t.join();
        }
        if err_t.is_finished() {
            let _ = err_t.join();
        }
        let take = |cap: Arc<std::sync::Mutex<Capture>>, limit: Option<usize>| {
            let mut g = cap.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            std::mem::take(&mut *g).finish(limit)
        };
        let (out, t1) = take(out_cap, keep_out);
        let (err, t2) = take(err_cap, keep_err);
        Ok(ExecResult { stdout: out, stderr: err, exit_code: code, duration_s: t0.elapsed().as_secs_f64(), timed_out,
                        truncated: t1 || t2 })
    }
}

/// run_program for callers that are not async (host-side git in the workspace).
pub fn run_program_sync(argv: Vec<String>, cwd: Option<String>, timeout: Duration) -> Result<ExecResult, String> {
    let p = Prepared { argv, cwd, env: None, cleanup: None };
    let mut c = command(&p, None);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    run_blocking(c, &p.argv, timeout)
}

/// Run any program outside the sandbox (the browser and manim helpers) with the same tree-kill at the timeout.
pub async fn run_program(argv: Vec<String>, cwd: Option<String>, timeout: Duration) -> Result<ExecResult, String> {
    let p = Prepared { argv, cwd, env: None, cleanup: None };
    run_argv_limited(&p, timeout, None, None).await
}

pub async fn make_sandbox(settings: Arc<Settings>, workdir: &str) -> Result<Sandbox, SandboxUnavailable> {
    let mut sb = Sandbox::new(settings.clone(), workdir, None, None);
    sb.self_test().await;
    if !sb.ok && settings.sandbox.fail_closed {
        return Err(SandboxUnavailable(format!("sandbox self-test failed (fail-closed): {}", sb.reason)));
    }
    Ok(sb)
}

/// R12 (Claude Help Center ha-14479288.txt:40: file and web tools keep working when the VM is down): the sandbox after
/// its self-test, and the reason when the test failed. A failed sandbox stays fail-closed for code: prepare() refuses
/// every command (ok false, tested true), so only path work (host_path) and the harness's own file and web tools run.
pub async fn make_sandbox_or_down(settings: Arc<Settings>, workdir: &str) -> (Sandbox, Option<String>) {
    let mut sb = Sandbox::new(settings.clone(), workdir, None, None);
    sb.self_test().await;
    if !sb.ok {
        if !sb.tested {
            sb.tested = true;
        }
        if sb.reason.is_empty() {
            sb.reason = "sandbox self-test failed".into();
        }
        let why = sb.reason.clone();
        return (sb, Some(why));
    }
    (sb, None)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod audit_tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn protected_static_includes_nonexistent_and_dotgit_sec_5() {
        let dir = std::env::temp_dir().join(format!("arc-sb-sec5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.to_string_lossy().to_string();
        let list = protected_static(&p);
        assert!(list.contains(&".claude/skills"), "must deny .claude/skills before it exists");
        assert!(list.contains(&".mcp.json"), "must deny .mcp.json before it exists");
        assert!(list.contains(&".git"), "must deny creating .git file when .git dir does not exist");
        // If `config/` is an existing directory, it remains writable.
        std::fs::create_dir(dir.join("config")).unwrap();
        let list2 = protected_static(&p);
        assert!(!list2.contains(&"config"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_worktree_gitdir_rejects_fake_and_accepts_valid_sec_2() {
        let dir = std::env::temp_dir().join(format!("arc-sb-sec2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fake_wt = dir.join("wt_fake");
        std::fs::create_dir(&fake_wt).unwrap();
        // Fake target without valid HEAD/objects/refs
        let fake_target = dir.join("victim/.git/worktrees/x");
        std::fs::create_dir_all(&fake_target).unwrap();
        std::fs::write(fake_wt.join(".git"), format!("gitdir: {}\n", fake_target.display())).unwrap();
        assert!(validate_worktree_gitdir(&fake_wt.to_string_lossy()).is_none());

        // Real git metadata
        let real_git = dir.join("repo/.git");
        std::fs::create_dir_all(real_git.join("objects")).unwrap();
        std::fs::create_dir_all(real_git.join("refs")).unwrap();
        std::fs::create_dir_all(real_git.join("worktrees/wt1")).unwrap();
        std::fs::write(real_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let real_wt = dir.join("wt_real");
        std::fs::create_dir(&real_wt).unwrap();
        std::fs::write(real_wt.join(".git"), format!("gitdir: {}\n", real_git.join("worktrees/wt1").display())).unwrap();
        let got = validate_worktree_gitdir(&real_wt.to_string_lossy());
        assert!(got.is_some(), "valid worktree with HEAD/objects/refs must be accepted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn requested_is_link_folds_dotdot_and_ancestors_rs_04() {
        let dir = std::env::temp_dir().join(format!("arc-sb-rs04-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let evil = dir.join("evil");
        std::os::unix::fs::symlink("/nonexistent/outside/target", &evil).unwrap();
        let link_dir = dir.join("ldir");
        std::os::unix::fs::symlink("/tmp", &link_dir).unwrap();

        let sb = Sandbox::new(Arc::new(Settings::default()), &dir.to_string_lossy(), Some("native"), Some(false));
        assert!(sb.requested_is_link("/work/nonexistent/../evil"), "must catch dangling symlink via ..");
        assert!(sb.requested_is_link("/work/ldir/subfile"), "must catch symlink ancestor component");
        assert!(!sb.requested_is_link("/work/plain.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn materialize_page_probe_private_dir_and_rejects_symlinks_cwe377() {
        let base = std::env::temp_dir().join(format!("arc-probe-cwe377-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        // 1. Fresh private directory succeeds and creates non-empty page_probe.js
        let priv_dir = base.join("priv");
        let got = materialize_page_probe_in_dir(&priv_dir).expect("must materialize in clean private dir");
        assert_eq!(got, priv_dir.join("page_probe.js"));
        assert_eq!(std::fs::read_to_string(&got).unwrap(), EMBEDDED_PAGE_PROBE_JS);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dmode = std::fs::symlink_metadata(&priv_dir).unwrap().permissions().mode() & 0o777;
            assert_eq!(dmode & 0o077, 0, "private probe dir must be 0700, got {:o}", dmode);

            // 2. Rejects symlinked target directory
            let real_other = base.join("real_other");
            std::fs::create_dir_all(&real_other).unwrap();
            let sym_dir = base.join("sym_dir");
            std::os::unix::fs::symlink(&real_other, &sym_dir).unwrap();
            assert!(materialize_page_probe_in_dir(&sym_dir).is_none(), "must reject symlinked probe dir");

            // 3. Rejects symlinked target page_probe.js
            let poisoned_dir = base.join("poisoned");
            std::fs::create_dir_all(&poisoned_dir).unwrap();
            std::fs::set_permissions(&poisoned_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            let victim = base.join("victim.txt");
            std::fs::write(&victim, "untouched").unwrap();
            std::os::unix::fs::symlink(&victim, poisoned_dir.join("page_probe.js")).unwrap();
            assert!(materialize_page_probe_in_dir(&poisoned_dir).is_none(), "must reject symlinked page_probe.js");
            assert_eq!(std::fs::read_to_string(&victim).unwrap(), "untouched");
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn full_bwrap_sandbox_enforces_isolation_and_exposes_page_probe() {
        if which("bwrap").is_none() {
            return;
        }
        // Skip only if host kernel forbids unprivileged user namespaces.
        let ns_ok = Command::new("bwrap")
            .args(["--unshare-user", "--ro-bind", "/", "/", "true"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ns_ok {
            return;
        }

        let ws = std::env::temp_dir().join(format!("arc-bwrap-full-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
        let _ = std::fs::remove_dir_all(&ws);
        std::fs::create_dir_all(ws.join(".git/hooks")).unwrap();
        std::fs::write(ws.join(".git/hooks/pre-commit"), "#!/bin/sh\n").unwrap();

        let mut cfg = Settings::default();
        cfg.sandbox.backend = "bwrap".into();
        cfg.sandbox.web_domains.clear();
        cfg.sandbox.proxy_domains.clear();
        let mut sb = Sandbox::new(Arc::new(cfg), &ws.to_string_lossy(), Some("bwrap"), Some(false));
        assert!(sb.self_test().await, "bwrap self_test failed: {}", sb.reason);

        let probe = ensure_page_probe_js().expect("page_probe.js must exist");
        let cmd = format!(
            "touch /work/ok.txt && echo W=OK; \
             (echo x >> /work/.git/hooks/pre-commit 2>/dev/null && echo H=FAIL) || echo H=RO; \
             (test -r {} && echo P=OK) || echo P=MISS",
            sh_quote(&probe.to_string_lossy())
        );
        let res = sb.run(&cmd, Some(20), &[]).await.expect("bwrap run must succeed");
        assert_eq!(res.exit_code, 0, "stderr={}", res.stderr);
        assert!(res.stdout.contains("W=OK"), "stdout={}", res.stdout);
        assert!(res.stdout.contains("H=RO"), "protected hook must stay read-only: stdout={}", res.stdout);
        assert!(res.stdout.contains("P=OK"), "page_probe.js must be readable in bwrap: stdout={}", res.stdout);
        assert!(ws.join("ok.txt").is_file());

        let _ = std::fs::remove_dir_all(&ws);
    }

    /// Terminal-task logs (a C build task, 2026-12-04): a file written to /tmp in one bash call was gone in the next. The bwrap
    /// backend's /tmp is now the chat's folder: it keeps files between commands, is shared with a sandbox that takes it
    /// over (`share_tmp_from`), and is not the host's /tmp.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn bwrap_tmp_persists_between_commands_and_is_private() {
        if which("bwrap").is_none() {
            return;
        }
        let ns_ok = Command::new("bwrap").args(["--unshare-user", "--ro-bind", "/", "/", "true"])
            .stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        if !ns_ok {
            return;
        }
        let ws = std::env::temp_dir().join(format!("arc-bwrap-tmp-{}-{}", std::process::id(), uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&ws).unwrap();
        let mut cfg = Settings::default();
        cfg.sandbox.backend = "bwrap".into();
        cfg.sandbox.web_domains.clear();
        cfg.sandbox.proxy_domains.clear();
        let cfg = Arc::new(cfg);
        let mut sb = Sandbox::new(cfg.clone(), &ws.to_string_lossy(), Some("bwrap"), Some(false));
        assert!(sb.self_test().await, "bwrap self_test failed: {}", sb.reason);
        let marker = format!("m{}", uuid::Uuid::new_v4().simple());
        let r = sb.run(&format!("mkdir -p /tmp/w && echo {marker} > /tmp/w/f.txt"), Some(20), &[]).await.unwrap();
        assert_eq!(r.exit_code, 0, "stderr={}", r.stderr);
        let r = sb.run("cd /tmp/w && cat f.txt", Some(20), &[]).await.unwrap();
        assert_eq!(r.stdout.trim(), marker, "stderr={}", r.stderr);
        assert!(sb.private_tmp.join("w/f.txt").is_file());
        assert!(!Path::new("/tmp/w/f.txt").is_file() || std::fs::read_to_string("/tmp/w/f.txt").unwrap_or_default().trim() != marker);
        let mut other = Sandbox::new(cfg, &ws.to_string_lossy(), Some("bwrap"), Some(false));
        assert!(other.self_test().await);
        other.share_tmp_from(&sb);
        let r = other.run("cat /tmp/w/f.txt", Some(20), &[]).await.unwrap();
        assert_eq!(r.stdout.trim(), marker);
        // the file tools see the same /tmp as bash; escapes are refused
        let hp = sb.host_path("/tmp/w/f.txt").expect("file tools reach the chat's /tmp");
        assert_eq!(std::fs::read_to_string(&hp).unwrap().trim(), marker);
        assert!(sb.host_path("/tmp/../etc/passwd").is_err());
        let _ = std::fs::remove_dir_all(&sb.private_tmp);
        let _ = std::fs::remove_dir_all(&ws);
    }
}
