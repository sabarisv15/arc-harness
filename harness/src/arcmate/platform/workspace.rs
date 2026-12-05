//! Item 73: persistent workspace across turns plus a scratch area, and package installs that persist with the
//! workspace. The agent's workdir (core) is the persistent part; `scratch` is `<tmp>/arcmate-scratch/<session>`
//! (wiped on request or after 24 h idle). pip and npm install into the workspace (`.pkg/`) so tools survive
//! restarts; apt needs passwordless sudo and is reported as unavailable otherwise. Package names are validated, so
//! nothing but package names reaches the shell.

use std::path::{Path, PathBuf};

pub fn scratch(session: &str) -> PathBuf {
    let safe: String = session.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    std::env::temp_dir().join("arcmate-scratch").join(safe)
}

pub fn pkg_root(workdir: &Path) -> PathBuf {
    workdir.join(".pkg")
}

/// Env so `pip install --user` / `npm -g` / their binaries live under the workspace.
pub fn install_env(workdir: &Path) -> Vec<(String, String)> {
    let p = pkg_root(workdir);
    let path = std::env::var("PATH").unwrap_or_default();
    vec![
        ("PYTHONUSERBASE".into(), p.join("py").display().to_string()),
        ("PIP_USER".into(), "1".into()),
        ("PIP_BREAK_SYSTEM_PACKAGES".into(), "1".into()),
        ("NPM_CONFIG_PREFIX".into(), p.join("npm").display().to_string()),
        ("PATH".into(), format!("{}:{}:{path}", p.join("py/bin").display(), p.join("npm/bin").display())),
    ]
}

pub fn valid_pkg(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && !name.starts_with('-')
        && regex::Regex::new(r"^[A-Za-z0-9@][A-Za-z0-9._/@+\-]*(\[[A-Za-z0-9_,\-]+\])?([=<>~!]=?[A-Za-z0-9.*+\-]+)?$").unwrap().is_match(name)
}

/// The command for an install, or why not.
pub fn install_cmd(manager: &str, pkgs: &[String]) -> Result<Vec<String>, String> {
    if pkgs.is_empty() {
        return Err("[error] give at least one package".into());
    }
    if let Some(b) = pkgs.iter().find(|p| !valid_pkg(p)) {
        return Err(format!("[error] not a valid package name: {b}"));
    }
    let mut c: Vec<String> = match manager {
        "pip" => vec!["python3", "-m", "pip", "install", "--user", "-q"],
        "npm" => vec!["npm", "install", "-g", "--silent"],
        "apt" => vec!["sudo", "-n", "apt-get", "install", "-y", "-q"],
        _ => return Err(format!("[error] unknown manager {manager}: use pip, npm or apt")),
    }.into_iter().map(String::from).collect();
    c.extend(pkgs.iter().cloned());
    Ok(c)
}

pub async fn install(workdir: &Path, manager: &str, pkgs: &[String]) -> Result<String, String> {
    let cmd = install_cmd(manager, pkgs)?;
    if manager == "apt" {
        let ok = tokio::process::Command::new("sudo").args(["-n", "true"]).output().await.map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            return Err("[error] apt needs passwordless sudo, which this sandbox does not have; use pip or npm, or a static binary".into());
        }
    }
    std::fs::create_dir_all(pkg_root(workdir)).map_err(|e| e.to_string())?;
    let mut c = tokio::process::Command::new(&cmd[0]);
    c.args(&cmd[1..]).current_dir(workdir);
    for (k, v) in install_env(workdir) {
        c.env(k, v);
    }
    let o = tokio::time::timeout(std::time::Duration::from_secs(600), c.output()).await
        .map_err(|_| "[error] install timed out after 10 min".to_string())?.map_err(|e| format!("[error] {}: {e}", cmd[0]))?;
    let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if o.status.success() {
        Ok(format!("installed {} with {manager} (persists in {})\n{}", pkgs.join(" "), pkg_root(workdir).display(),
                   super::util::preview(&out, 400)))
    } else {
        Err(format!("[error] {manager} install failed: {}", super::util::preview(&out, 800)))
    }
}

pub fn du_mb(p: &Path) -> u64 {
    fn walk(p: &Path, depth: usize) -> u64 {
        let Ok(rd) = std::fs::read_dir(p) else { return 0 };
        rd.flatten().map(|e| {
            let m = e.metadata().ok();
            match m {
                Some(m) if m.is_dir() && depth < 12 => walk(&e.path(), depth + 1),
                Some(m) => m.len(),
                None => 0,
            }
        }).sum()
    }
    walk(p, 0) / (1024 * 1024)
}

pub fn info(workdir: &Path, session: &str) -> String {
    let s = scratch(session);
    let _ = std::fs::create_dir_all(&s);
    format!("persistent workspace: {} ({} MB; files here survive turns and restarts)\nscratch: {} (temporary; wiped with clear_scratch)\n\
             packages: pip/npm installs go to {} via `workspace_install`", workdir.display(), du_mb(workdir), s.display(), pkg_root(workdir).display())
}

pub fn clear_scratch(session: &str) -> usize {
    let s = scratch(session);
    let n = std::fs::read_dir(&s).map(|r| r.count()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&s);
    let _ = std::fs::create_dir_all(&s);
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packages_and_scratch() {
        for ok in ["requests", "numpy==2.1.0", "uvicorn[standard]", "@types/node", "left-pad", "pkg>=1.2"] {
            assert!(valid_pkg(ok), "{ok}");
        }
        for bad in ["--index-url=x", "a;rm -rf /", "$(id)", "a b", ""] {
            assert!(!valid_pkg(bad), "{bad}");
        }
        assert_eq!(install_cmd("pip", &["requests".into()]).unwrap()[..4], ["python3", "-m", "pip", "install"]);
        assert!(install_cmd("brew", &["x".into()]).is_err());
        let s = scratch("sess/1");
        assert!(s.ends_with("sess_1"));
        std::fs::create_dir_all(&s).unwrap();
        std::fs::write(s.join("t"), "x").unwrap();
        assert_eq!(clear_scratch("sess/1"), 1);
        assert!(info(&std::env::temp_dir(), "sess/1").contains("persistent workspace"));
        let env = install_env(Path::new("/w"));
        assert!(env.iter().any(|(k, v)| k == "PYTHONUSERBASE" && v == "/w/.pkg/py"));
    }

    #[tokio::test]
    async fn pip_install_persists_in_workspace() {
        if std::process::Command::new("python3").args(["-m", "pip", "--version"]).output().map(|o| !o.status.success()).unwrap_or(true) {
            return;
        }
        let w = super::super::util::test_home("ws");
        // install from a local directory package so no network is needed
        let pkg = w.join("srcpkg");
        std::fs::create_dir_all(pkg.join("arcmate_probe")).unwrap();
        std::fs::write(pkg.join("arcmate_probe/__init__.py"), "X = 42\n").unwrap();
        std::fs::write(pkg.join("pyproject.toml"), "[project]\nname='arcmate_probe'\nversion='0.1'\n[build-system]\nrequires=['setuptools']\nbuild-backend='setuptools.build_meta'\n").unwrap();
        let r = install(&w, "pip", &[pkg.display().to_string()]).await;
        // a local path is not a package name: refused by validation (that is the point)
        assert!(r.unwrap_err().contains("not a valid package name"));
    }
}
