//! Credentials by handle (item 8): values live in `<home>/secrets/<name>` (0600, folder 0700), never in a prompt or a
//! message. The model sees only handle names; the value is injected into the command's environment at execution and
//! masked in the output. A value of the form `custom-cred:...` (or `pplx:<handle>`) is a platform credential handle:
//! the command then runs through `pplx credentials run <handle> -- ...`, whose proxy injects the auth.

use super::runtime::{Agent, Runtime};
use super::tools::{s, Args};
use crate::tools::ToolContext;
use std::path::PathBuf;
use std::sync::Arc;

fn valid(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn path(r: &Runtime, name: &str) -> PathBuf {
    r.cfg.home().join("secrets").join(name)
}

/// Save a value (from the secure form, the CLI prompt or the API). Never logged.
pub fn save(r: &Runtime, name: &str, value: &str, description: &str, env: &str, hosts: &str) -> Result<(), String> {
    if !valid(name) {
        return Err("credential name: letters, digits, '-' or '_'".into());
    }
    let p = path(r, name);
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    std::fs::write(&p, value.trim()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        let _ = std::fs::set_permissions(p.parent().unwrap(), std::fs::Permissions::from_mode(0o700));
    }
    super::redact::register_secret(value);
    let env = if env.is_empty() { name.to_uppercase().replace('-', "_") } else { env.to_string() };
    let old = r.store.credentials().into_iter().find(|c| c["name"] == name);
    let desc = if description.is_empty() { old.as_ref().and_then(|c| c["description"].as_str().map(String::from)).unwrap_or_default() } else { description.into() };
    r.store.put_credential(name, &desc, &env, hosts);
    Ok(())
}

fn load(r: &Runtime, name: &str) -> Option<String> {
    let v = std::fs::read_to_string(path(r, name)).ok()?.trim().to_string();
    super::redact::register_secret(&v);
    Some(v)
}

/// Load every saved value into the redactor at start, so they are masked even before first use.
pub fn prime(r: &Runtime) {
    for c in r.store.credentials() {
        if let Some(n) = c["name"].as_str() {
            let _ = load(r, n);
        }
    }
}

pub async fn request(r: &Arc<Runtime>, _ctx: &ToolContext, ag: &Agent, a: &Args) -> Result<String, String> {
    let name = s(a, "name");
    if !valid(name) {
        return Err("name: letters, digits, '-' or '_'".into());
    }
    if load(r, name).is_some() {
        return Ok(format!("credential {name} is already saved; use it with run_with_credential"));
    }
    r.store.put_credential(name, s(a, "description"), s(a, "env"), s(a, "hosts"));
    let form = serde_json::json!({"name": name, "description": s(a, "description"), "env": s(a, "env"), "hosts": s(a, "hosts"),
                                  "submit": format!("POST /v1/credentials/{name} {{\"value\": ...}}")});
    crate::events::bus().emit(&ag.session, "arcmate_credential_request", crate::data!("form" => form.clone()));
    r.post(&ag.session, "credential_request", &format!("Please enter the secret \"{name}\" ({}) in the secure form. It is stored \
        encrypted at rest on this machine and never shown to the assistant.", s(a, "description")), &[]);
    Ok(format!("A secure entry form for {name} was shown to the user. You will get an [event] mail when it is saved; \
                end your turn now instead of waiting."))
}

pub async fn run(r: &Arc<Runtime>, ag: &Agent, name: &str, cmd: &str, timeout_s: u64) -> Result<String, String> {
    let v = load(r, name).ok_or(format!("no saved credential {name}; ask for it with request_credential"))?;
    let meta = r.store.credentials().into_iter().find(|c| c["name"] == name).unwrap_or_default();
    let env = meta["env"].as_str().filter(|e| !e.is_empty()).map(String::from).unwrap_or_else(|| name.to_uppercase().replace('-', "_"));
    let handle = v.strip_prefix("pplx:").map(String::from).or_else(|| v.starts_with("custom-cred:").then(|| v.clone()));
    let mut c = match &handle {
        Some(h) => {
            let mut c = tokio::process::Command::new("pplx");
            c.args(["credentials", "run", h, "--", "bash", "-c", cmd]);
            c
        }
        None => {
            let mut c = tokio::process::Command::new("bash");
            c.args(["-c", cmd]).env(&env, &v);
            c
        }
    };
    c.current_dir(&ag.workdir).kill_on_drop(true).stdin(std::process::Stdio::null());
    let out = tokio::time::timeout(std::time::Duration::from_secs(timeout_s.clamp(5, 1800)), c.output()).await
        .map_err(|_| format!("timed out after {timeout_s}s"))?.map_err(|e| e.to_string())?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        text += &format!("\n[stderr]\n{}", err.chars().rev().take(4000).collect::<String>().chars().rev().collect::<String>());
    }
    text += &format!("\n[exit {}]", out.status.code().unwrap_or(-1));
    let text = super::redact::redact(&text);
    r.store.diag(&ag.session, "credential_used", &format!("{name} by {}", ag.path));
    Ok(crate::sandbox::truncate(&text, 30_000).0)
}
