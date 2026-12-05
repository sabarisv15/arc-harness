//! CLI connectors (item 82): pre-authenticated CLIs (gh, gws ...) as an alternative to MCP. Detection checks the
//! binary on PATH and, when configured, an auth-check command (exit 0 = signed in). The connected ones are listed
//! in the model's context as a compact `<clis>` block so it uses bash instead of a connector tool.

use super::store::{ConnState, Kind, Store};
use std::path::PathBuf;
use std::time::Duration;

pub fn which(bin: &str) -> Option<PathBuf> {
    if bin.contains('/') {
        let p = PathBuf::from(bin);
        return p.is_file().then_some(p);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(bin)).find(|p| p.is_file())
}

/// How often CLI sign-in is re-checked.
pub const RECHECK_S: u64 = 600;

/// `/pointer!=value` / `/pointer==value` against the check's JSON output (empty rule: always true).
pub fn rule_ok(rule: &str, stdout: &str) -> bool {
    if rule.is_empty() {
        return true;
    }
    let (ptr, want, eq) = match rule.split_once("!=") {
        Some((p, v)) => (p, v, false),
        None => match rule.split_once("==") {
            Some((p, v)) => (p, v, true),
            None => return true,
        },
    };
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap_or(serde_json::Value::Null);
    let got = match v.pointer(ptr.trim()) {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(x) => x.to_string(),
    };
    if eq { got == want.trim() } else { !got.is_empty() && got != want.trim() }
}

/// Probe one CLI: (state, note). The check's output is read only for `auth_ok` and never printed or stored
/// (it may name accounts or contain a token, e.g. `gh auth token`).
pub async fn probe(bin: &str, auth_check: &[String], auth_ok: &str) -> (ConnState, String) {
    if which(bin).is_none() {
        return (ConnState::Disconnected, format!("{bin} is not installed"));
    }
    if auth_check.is_empty() {
        return (ConnState::Connected, String::new());
    }
    let mut c = tokio::process::Command::new(&auth_check[0]);
    c.args(&auth_check[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null()).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(15), c.output()).await {
        Ok(Ok(o)) if o.status.success() && rule_ok(auth_ok, &String::from_utf8_lossy(&o.stdout)) => (ConnState::Connected, String::new()),
        Ok(Ok(_)) => (ConnState::Outdated, format!("{bin} is installed but not signed in")),
        Ok(Err(e)) => (ConnState::TemporarilyUnavailable, format!("{bin} check failed: {e}")),
        Err(_) => (ConnState::TemporarilyUnavailable, format!("{bin} auth check timed out")),
    }
}

/// Re-probe every CLI connector and record its "cli" account state.
pub async fn refresh(store: &std::sync::Mutex<Store>) -> Vec<(String, ConnState)> {
    let clis: Vec<(String, String, Vec<String>, String)> = {
        let s = store.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        s.defs.iter().filter_map(|d| match &d.kind {
            Kind::Cli { bin, auth_check, auth_ok, .. } => Some((d.id.clone(), bin.clone(), auth_check.clone(), auth_ok.clone())),
            _ => None,
        }).collect()
    };
    let mut out = vec![];
    for (id, bin, check, rule) in clis {
        let (st, note) = probe(&bin, &check, &rule).await;
        let mut s = store.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = s.upsert_account(&id, "cli", &bin, st, None);
        let _ = s.set_state(&id, "cli", st, &note, None);
        out.push((id, st));
    }
    out
}

/// The `<clis>` context block for connected CLI connectors (empty when none).
pub fn context_block(store: &mut Store) -> String {
    let defs = store.defs.clone();
    let lines: Vec<String> = defs.iter().filter_map(|d| match &d.kind {
        Kind::Cli { bin, usage, .. } => match store.state(&d.id) {
            ConnState::Connected =>
                Some(format!("{bin} (connector: {}): {usage} Credentials are pre-configured; do not log in or print them.", d.id)),
            ConnState::Outdated => Some(format!("{bin} (connector: {}): installed, NOT signed in. Do not use it or probe its auth; \
                                                 offer connect_connector {} to the user instead.", d.id, d.id)),
            _ => None,
        },
        _ => None,
    }).collect();
    if lines.is_empty() { String::new() } else { format!("<clis>\n{}\n</clis>", lines.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s_out(m: &std::sync::Mutex<Store>) {
        m.lock().unwrap().add_custom(super::super::store::ConnectorDef { id: "shout".into(), name: "Signed out".into(), description: "test".into(),
            kind: Kind::Cli { bin: "sh".into(), auth_check: vec!["sh".into(), "-c".into(), "echo '{\"credential_source\":\"none\"}'".into()],
                              auth_ok: "/credential_source!=none".into(), usage: "x".into() },
            auth: super::super::store::Auth::None, keywords: vec![] }).unwrap();
    }

    #[tokio::test]
    async fn probe_states_and_context() {
        let (st, _) = probe("definitely-not-a-cli-xyz", &[], "").await;
        assert_eq!(st, ConnState::Disconnected);
        assert_eq!(probe("sh", &[], "").await.0, ConnState::Connected);
        let sh = |c: &str| vec!["sh".to_string(), "-c".into(), c.into()];
        assert_eq!(probe("sh", &sh("exit 0"), "").await.0, ConnState::Connected);
        assert_eq!(probe("sh", &sh("exit 1"), "").await.0, ConnState::Outdated);
        // exit 0 but signed out (gws auth status style): the JSON rule decides
        let rule = "/credential_source!=none";
        assert_eq!(probe("sh", &sh(r#"echo '{"credential_source": "none"}'"#), rule).await.0, ConnState::Outdated);
        assert_eq!(probe("sh", &sh(r#"echo '{"credential_source": "token_env_var"}'"#), rule).await.0, ConnState::Connected);
        assert_eq!(probe("sh", &sh("echo not json"), rule).await.0, ConnState::Outdated);
        assert!(rule_ok("/a==1", r#"{"a": 1}"#) && !rule_ok("/a==1", r#"{"a": 2}"#) && rule_ok("", "x"));

        let dir = std::env::temp_dir().join(format!("arcmate-cli-{}", uuid::Uuid::new_v4()));
        let mut s = Store::open(&dir);
        s.add_custom(super::super::store::ConnectorDef { id: "shcli".into(), name: "Shell".into(), description: "test".into(),
            kind: Kind::Cli { bin: "sh".into(), auth_check: vec![], auth_ok: String::new(), usage: "Use `sh`.".into() },
            auth: super::super::store::Auth::None, keywords: vec![] }).unwrap();
        let m = std::sync::Mutex::new(s);
        let r = refresh(&m).await;
        assert!(r.contains(&("shcli".to_string(), ConnState::Connected)));
        let block = context_block(&mut m.lock().unwrap());
        assert!(block.contains("sh (connector: shcli)"), "{block}");
        assert!(!block.contains("definitely-not"), "{block}");
        s_out(&m);
        let r = refresh(&m).await;
        assert!(r.contains(&("shout".to_string(), ConnState::Outdated)));
        let block = context_block(&mut m.lock().unwrap());
        assert!(block.contains("sh (connector: shout): installed, NOT signed in"), "{block}");
    }
}
