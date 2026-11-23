//! `/goal`: a completion condition the user sets for a chat, as in Claude Code ("Keep Claude working toward a goal").
//! After each turn a separate model call judges the condition against the conversation; "not yet met" sends its
//! reason back as the next instruction, "met" and "impossible" clear the goal. It is a session-scoped prompt-based
//! Stop hook: opt-in, so a chat without a goal gets no check and no extra model call. The evaluator calls no tools:
//! it only judges what the conversation already shows. Texts are our own words.
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// "The condition can be up to 4,000 characters."
pub const GOAL_MAX_CHARS: usize = 4000;
/// `/goal clear` and its aliases.
pub const CLEAR_WORDS: [&str; 6] = ["clear", "stop", "off", "reset", "none", "cancel"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goal {
    pub condition: String,
    /// when it was set (seconds since the epoch)
    pub set_at: f64,
    /// turns evaluated so far
    pub turns: i64,
    /// the evaluator's most recent reason
    pub last_reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GoalCmd {
    Set(String),
    Status,
    Clear,
}

/// The user's message as a /goal command: `/goal <condition>`, `/goal` (status), `/goal clear` (or an alias).
pub fn parse_command(text: &str) -> Option<GoalCmd> {
    let t = text.trim();
    let rest = t.strip_prefix("/goal")?;
    if !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None; // e.g. "/goals"
    }
    let rest = rest.trim();
    if rest.is_empty() {
        return Some(GoalCmd::Status);
    }
    if CLEAR_WORDS.contains(&rest.to_lowercase().as_str()) {
        return Some(GoalCmd::Clear);
    }
    Some(GoalCmd::Set(rest.to_string()))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Met(String),
    NotYet(String),
    Impossible(String),
}

/// The message that starts the turn when a goal is set: the condition is the directive, and the model is told how
/// the goal is judged ("write the condition as something Claude's own output can demonstrate").
pub fn directive(condition: &str) -> String {
    format!("{condition}\n\n[Goal set by the user. After each of your replies a separate check reads this conversation and decides \
             whether the goal above is met; when it is not, you are asked to continue. The check cannot run anything itself, so \
             show the evidence here: the commands you ran and what they printed.]")
}

/// The evaluator's question, sent after the conversation so far.
pub fn check_message(condition: &str) -> String {
    format!("[Goal check. This message is from the application, not from the user.]\n\
             The user set this goal for the chat:\n<goal>\n{condition}\n</goal>\n\
             Judge it only from what this conversation shows (the assistant's replies and the tool results). Do not call \
             tools and do not continue the work. A claim that no tool result shows does not count as met.\n\
             Reply with one JSON object and nothing else:\n\
             {{\"ok\": true, \"reason\": \"<what in the conversation shows it>\"}} when the goal is met;\n\
             {{\"ok\": false, \"reason\": \"<what is still missing or not shown>\"}} when it is not met yet;\n\
             {{\"ok\": false, \"impossible\": true, \"reason\": \"<why>\"}} when it can never be met.")
}

/// The evaluator's reply: the first JSON object in it with a boolean "ok".
pub fn parse_verdict(content: &str) -> Option<Verdict> {
    let (a, b) = (content.find('{')?, content.rfind('}')?);
    if b < a {
        return None;
    }
    let v: Value = serde_json::from_str(&content[a..=b]).ok()?;
    let truthy = |x: Option<&Value>| match x {
        Some(Value::Bool(b)) => Some(*b),
        Some(Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "true" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    };
    let ok = truthy(v.get("ok"))?;
    let reason = v.get("reason").and_then(Value::as_str).unwrap_or("").trim().to_string();
    Some(if ok {
        Verdict::Met(reason)
    } else if truthy(v.get("impossible")) == Some(true) {
        Verdict::Impossible(reason)
    } else {
        Verdict::NotYet(reason)
    })
}

/// "Not yet met": the reason goes back to the model as guidance for the next turn.
pub fn continue_note(condition: &str, reason: &str) -> String {
    let why = if reason.is_empty() { "the check did not find it shown in the conversation".to_string() } else { reason.to_string() };
    format!("[Goal not met yet] {why}\nThe goal: {condition}\nContinue working toward it and show the evidence in your reply. \
             If something blocks it, say what.")
}

fn mins(seconds: f64) -> String {
    let s = seconds.max(0.0) as i64;
    if s < 60 { format!("{s} s") } else if s < 3600 { format!("{} min", s / 60) } else { format!("{} h {} min", s / 3600, (s % 3600) / 60) }
}

/// `/goal` with no argument. `last` = how the previous goal of this chat ended ("met", "impossible", "cleared").
pub fn status_text(goal: Option<&Goal>, last: Option<&(String, Goal)>, now: f64) -> String {
    match (goal, last) {
        (Some(g), _) => {
            let mut s = format!("Goal active: {}\nRunning for {} · turns checked: {}", g.condition, mins(now - g.set_at), g.turns);
            if !g.last_reason.is_empty() {
                s += &format!("\nLatest check: {}", g.last_reason);
            }
            s + "\nSend /goal clear to remove it."
        }
        (None, Some((how, g))) if how == "met" => {
            format!("No goal set. The last goal was met after {} turn(s): {}{}", g.turns, g.condition,
                    if g.last_reason.is_empty() { String::new() } else { format!("\nReason: {}", g.last_reason) })
        }
        _ => "No goal set. Send /goal <condition> to set one, for example: /goal every figure in the answer is shown in a tool result".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_forms() {
        assert_eq!(parse_command("/goal all tests pass"), Some(GoalCmd::Set("all tests pass".into())));
        assert_eq!(parse_command("  /goal   totals match the printed total \n"), Some(GoalCmd::Set("totals match the printed total".into())));
        assert_eq!(parse_command("/goal"), Some(GoalCmd::Status));
        for w in CLEAR_WORDS {
            assert_eq!(parse_command(&format!("/goal {w}")), Some(GoalCmd::Clear), "{w}");
        }
        assert_eq!(parse_command("/goal CLEAR"), Some(GoalCmd::Clear));
        // a condition that merely starts with a clear word is a condition
        assert_eq!(parse_command("/goal stop after 20 turns or when the build passes"), Some(GoalCmd::Set("stop after 20 turns or when the build passes".into())));
        assert_eq!(parse_command("/goals x"), None);
        assert_eq!(parse_command("what is /goal"), None);
        assert_eq!(parse_command("hi"), None);
    }

    #[test]
    fn verdict_forms() {
        assert_eq!(parse_verdict(r#"{"ok": true, "reason": "tests passed in step 4"}"#), Some(Verdict::Met("tests passed in step 4".into())));
        assert_eq!(parse_verdict("```json\n{\"ok\": false, \"reason\": \"sum not shown\"}\n```"), Some(Verdict::NotYet("sum not shown".into())));
        assert_eq!(parse_verdict(r#"Verdict: {"ok": false, "impossible": true, "reason": "file is gone"}"#), Some(Verdict::Impossible("file is gone".into())));
        assert_eq!(parse_verdict(r#"{"ok": "false"}"#), Some(Verdict::NotYet(String::new())));
        assert_eq!(parse_verdict(""), None);
        assert_eq!(parse_verdict("\n\n"), None);
        assert_eq!(parse_verdict("the goal is met"), None);
        assert_eq!(parse_verdict(r#"{"reason": "no ok field"}"#), None);
    }

    #[test]
    fn texts() {
        let g = Goal { condition: "sums match".into(), set_at: 100.0, turns: 2, last_reason: "Federal sum is 1,000 short".into() };
        let s = status_text(Some(&g), None, 100.0 + 125.0);
        assert!(s.contains("Goal active: sums match") && s.contains("Running for 2 min") && s.contains("turns checked: 2"), "{s}");
        assert!(s.contains("Latest check: Federal sum is 1,000 short"));
        assert!(status_text(None, None, 0.0).starts_with("No goal set."));
        assert!(status_text(None, Some(&("met".into(), g.clone())), 0.0).contains("The last goal was met after 2 turn(s): sums match"));
        assert!(check_message("X holds").contains("<goal>\nX holds\n</goal>") && check_message("X").contains("{\"ok\": true"));
        assert!(continue_note("X holds", "Y missing").starts_with("[Goal not met yet] Y missing\nThe goal: X holds\n"));
        assert!(directive("X holds").starts_with("X holds\n\n[Goal set by the user."));
    }
}
