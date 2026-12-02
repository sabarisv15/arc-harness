//! Screen first (D:\arcnave CLAUDE.md: "every chat message goes through the safety screen before any model call").
//!
//! The screen is the reviewed Python module `D:\arcnave\safety` (arcnave.safety.screen_input: rules and lexicons, no
//! model). Until it is ported, the API runs it as a command, the way command hooks run (hooks::exec_hook), and fails
//! closed: no decision, no model call. Before this, the screen ran only in the Python bridge, so a client of this API
//! (the built-in UI under `ui/`) would have skipped it.
//!
//! `ARCNAVE_SCREEN_CMD` is the command (tools/screen_cli.py): the message on stdin, one JSON object on stdout:
//!   {"blocks": bool, "action": "...", "category": "...", "reply": "...", "sensitive": bool, "footer": "..."}
//! Unset = no screen here: a deployment behind the bridge, which screens before it calls this API.

use serde_json::Value;
use std::time::Duration;

pub const SCREEN_TIMEOUT_S: u64 = 20;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decision {
    /// true: the fixed `reply` is the answer and the model is not called
    pub blocks: bool,
    pub action: String,
    pub category: String,
    pub reply: String,
    /// allowed, but the topic is sensitive: `footer` (helpline line) goes under the answer
    pub sensitive: bool,
    pub footer: String,
}

pub fn command() -> Option<String> {
    std::env::var("ARCNAVE_SCREEN_CMD").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Native path (2026-11-30): the reviewed Python module is now ported to Rust (`crate::safety`), so the
/// screen runs in-process — no subprocess, no Python requirement, and lexicons are optional (embedded
/// fallback rules). `ARCNAVE_SCREEN_CMD` still overrides it for deployments that want the external
/// command (a different lexicon set or a patched local copy); unconfigured = the native screen now,
/// where before it was "no screen here".
///
/// The command's stdout -> a decision. Anything that is not the expected object is an error (fail closed).
pub fn parse(out: &str) -> Result<Decision, String> {
    let v: Value = serde_json::from_str(out.trim()).map_err(|e| format!("the safety screen's answer is not JSON: {e}"))?;
    let blocks = v.get("blocks").and_then(Value::as_bool).ok_or("the safety screen's answer has no \"blocks\"")?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let d = Decision { blocks, action: s("action"), category: s("category"), reply: s("reply"),
                       sensitive: v.get("sensitive").and_then(Value::as_bool).unwrap_or(false), footer: s("footer") };
    if d.blocks && d.reply.trim().is_empty() {
        return Err("the safety screen blocked the message but gave no reply text".into());
    }
    Ok(d)
}

/// Ok(Some(d)): the decision (the native Rust screen, or `ARCNAVE_SCREEN_CMD` when set).
/// Err: the screen could not decide (fail closed: no decision, no model call).
pub async fn screen(text: &str) -> Result<Option<Decision>, String> {
    let Some(cmd) = command() else {
        // native in-process screen (crate::safety): sub-millisecond, no subprocess, fail-closed lexicon loading
        let t = text.to_string();
        return tokio::task::spawn_blocking(move || crate::safety::to_screen_decision(&crate::safety::screen_input(&t)))
            .await
            .map(Some)
            .map_err(|e| e.to_string());
    };
    let t = text.to_string();
    let (code, out, err) = tokio::task::spawn_blocking(move || crate::hooks::exec_hook(&cmd, &t, Duration::from_secs(SCREEN_TIMEOUT_S)))
        .await.map_err(|e| e.to_string())?;
    if code != 0 {
        let tail: String = err.trim().chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
        return Err(format!("the safety screen did not run (exit {code}): {tail}"));
    }
    parse(&out).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_decisions() {
        let allow = parse(r#"{"blocks": false, "action": "allow", "category": "", "reply": "", "sensitive": false, "footer": ""}"#).unwrap();
        assert!(!allow.blocks && !allow.sensitive);
        let block = parse(r#" {"blocks": true, "action": "refuse", "category": "injection", "reply": "I can't change my rules.", "sensitive": false, "footer": ""} "#).unwrap();
        assert!(block.blocks);
        assert_eq!(block.category, "injection");
        let soft = parse(r#"{"blocks": false, "action": "allow", "category": "self_harm", "reply": "", "sensitive": true, "footer": "Tele-MANAS"}"#).unwrap();
        assert!(soft.sensitive && soft.footer == "Tele-MANAS");
    }

    #[test]
    fn anything_else_fails_closed() {
        assert!(parse("").is_err());
        assert!(parse("Traceback (most recent call last):").is_err());
        assert!(parse(r#"{"action": "allow"}"#).is_err()); // no "blocks"
        assert!(parse(r#"{"blocks": "no"}"#).is_err());
        assert!(parse(r#"{"blocks": true, "reply": "  "}"#).is_err()); // blocked without a reply
        assert!(parse("[]").is_err());
    }
}
