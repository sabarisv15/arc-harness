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

/// Probe one CLI: (state, note). Never prints the check's output (it may name accounts or tokens).
pub async fn probe(bin: &str, auth_check: &[String]) -> (ConnState, String) {
    if which(bin).is_none() {
        return (ConnState::Disconnected, format!("{bin} is not installed"));
    }
    if auth_check.is_empty() {
        return (ConnState::Connected, String::new());
    }
    let mut c = tokio::process::Command::new(&auth_check[0]);
    c.args(&auth_check[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null()).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(15), c.status()).await {
        Ok(Ok(s)) if s.success() => (ConnState::Connected, String::new()),
        Ok(Ok(_)) => (ConnState::Outdated, format!("{bin} is installed but not signed in")),
        Ok(Err(e)) => (ConnState::TemporarilyUnavailable, format!("{bin} check failed: {e}")),
        Err(_) => (ConnState::TemporarilyUnavailable, format!("{bin} auth check timed out")),
    }
}

/// Re-probe every CLI connector and record its "cli" account state.
pub async fn refresh(store: &std::sync::Mutex<Store>) -> Vec<(String, ConnState)> {
    let clis: Vec<(String, String, Vec<String>)> = {
        let s = store.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        s.defs.iter().filter_map(|d| match &d.kind {
            Kind::Cli { bin, auth_check, .. } => Some((d.id.clone(), bin.clone(), auth_check.clone())),
            _ => None,
        }).collect()
    };
    let mut out = vec![];
    for (id, bin, check) in clis {
        let (st, note) = probe(&bin, &check).await;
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
        Kind::Cli { bin, usage, .. } if store.state(&d.id) == ConnState::Connected =>
            Some(format!("{bin} (connector: {}): {usage} Credentials are pre-configured; do not log in or print them.", d.id)),
        _ => None,
    }).collect();
    if lines.is_empty() { String::new() } else { format!("<clis>\n{}\n</clis>", lines.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn probe_states_and_context() {
        let (st, _) = probe("definitely-not-a-cli-xyz", &[]).await;
        assert_eq!(st, ConnState::Disconnected);
        assert_eq!(probe("sh", &[]).await.0, ConnState::Connected);
        assert_eq!(probe("sh", &["sh".into(), "-c".into(), "exit 0".into()]).await.0, ConnState::Connected);
        assert_eq!(probe("sh", &["sh".into(), "-c".into(), "exit 1".into()]).await.0, ConnState::Outdated);

        let dir = std::env::temp_dir().join(format!("arcmate-cli-{}", uuid::Uuid::new_v4()));
        let mut s = Store::open(&dir);
        s.add_custom(super::super::store::ConnectorDef { id: "shcli".into(), name: "Shell".into(), description: "test".into(),
            kind: Kind::Cli { bin: "sh".into(), auth_check: vec![], usage: "Use `sh`.".into() },
            auth: super::super::store::Auth::None, keywords: vec![] }).unwrap();
        let m = std::sync::Mutex::new(s);
        let r = refresh(&m).await;
        assert!(r.contains(&("shcli".to_string(), ConnState::Connected)));
        let block = context_block(&mut m.lock().unwrap());
        assert!(block.contains("sh (connector: shcli)"), "{block}");
        assert!(!block.contains("definitely-not"), "{block}");
    }
}
