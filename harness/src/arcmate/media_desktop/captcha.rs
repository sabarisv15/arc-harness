//! Item 76: human-check and sensitive-step detection, shared by the browser session (75) and the local-browser bridge
//! (21). Policy (the Teammate browser-use rule): the agent may click a plain "I am human" checkbox once itself
//! (reCAPTCHA v2 anchor, Cloudflare Turnstile, hCaptcha checkbox); image/audio puzzles, logins without saved
//! credentials, 2FA codes and payment entry are handed to the user (handoff.rs). Detection looks at what any page
//! snapshot already has: frame URLs, the visible text and form field types/names.

use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    /// a checkbox challenge the agent may try once (frame src)
    Checkbox(String),
    /// a puzzle the user must solve
    Puzzle(String),
    Login,
    TwoFactor,
    Payment,
}

impl Check {
    pub fn kind(&self) -> &'static str {
        match self {
            Check::Checkbox(_) | Check::Puzzle(_) => "captcha",
            Check::Login => "login",
            Check::TwoFactor => "2fa",
            Check::Payment => "payment",
        }
    }
    pub fn advice(&self) -> &'static str {
        match self {
            Check::Checkbox(_) => "human-check checkbox: try action=solve_checkbox once; if a puzzle appears, handoff kind=captcha",
            Check::Puzzle(_) => "image/audio human check: do not guess; handoff kind=captcha",
            Check::Login => "login form: use saved credentials only if the user gave them; otherwise handoff kind=login",
            Check::TwoFactor => "verification code needed: handoff kind=2fa (never guess codes)",
            Check::Payment => "payment form: never enter card details; handoff kind=payment",
        }
    }
}

const CHECKBOX_FRAMES: &[&str] = &["recaptcha/api2/anchor", "recaptcha/enterprise/anchor", "challenges.cloudflare.com", "hcaptcha.com/captcha/v1"];
const PUZZLE_FRAMES: &[&str] = &["recaptcha/api2/bframe", "recaptcha/enterprise/bframe", "hcaptcha.com/captcha/v1/challenge", "arkoselabs.com", "funcaptcha", "geo.captcha-delivery.com"];
const PUZZLE_TEXT: &[&str] = &["select all images", "select all squares", "verify you are human", "i'm not a robot", "i am not a robot",
    "are you a robot", "press and hold", "complete the security check", "unusual traffic", "checking your browser", "just a moment..."];
const OTP_TEXT: &[&str] = &["verification code", "one-time code", "one time password", "2-step verification", "two-factor", "authenticator app",
    "enter the code", "we sent a code", "otp"];
const PAY_HINTS: &[&str] = &["cc-number", "cardnumber", "card-number", "card number", "cvc", "cvv", "security code", "expiry", "cc-exp"];

/// Inspect one page: `frames` (iframe src list), `text` (visible text), `elements` ([{tag,type,name}]).
pub fn detect(frames: &[String], text: &str, elements: &[Value]) -> Vec<Check> {
    let mut out = vec![];
    let low = text.to_lowercase();
    let low = &low[..low.len().min(20_000)];
    if let Some(f) = frames.iter().find(|f| PUZZLE_FRAMES.iter().any(|p| f.contains(p))) {
        out.push(Check::Puzzle(f.clone()));
    } else if let Some(f) = frames.iter().find(|f| CHECKBOX_FRAMES.iter().any(|p| f.contains(p))) {
        out.push(Check::Checkbox(f.clone()));
    } else if PUZZLE_TEXT.iter().any(|p| low.contains(p)) {
        out.push(Check::Puzzle("text".into()));
    }
    let field = |e: &Value| format!("{} {} {}", e["type"].as_str().unwrap_or(""), e["name"].as_str().unwrap_or(""),
                                    e["autocomplete"].as_str().unwrap_or("")).to_lowercase();
    let fields: Vec<String> = elements.iter().map(field).collect();
    if fields.iter().any(|f| PAY_HINTS.iter().any(|h| f.contains(h))) {
        out.push(Check::Payment);
    }
    if fields.iter().any(|f| f.contains("one-time-code")) || (OTP_TEXT.iter().any(|p| contains_word(low, p))
        && elements.iter().any(|e| matches!(e["type"].as_str(), Some("text" | "tel" | "number")))) {
        out.push(Check::TwoFactor);
    } else if fields.iter().any(|f| f.starts_with("password")) {
        out.push(Check::Login);
    }
    out
}

fn contains_word(hay: &str, w: &str) -> bool {
    hay.match_indices(w).any(|(i, _)| {
        let before = hay[..i].chars().last().map(|c| !c.is_alphanumeric()).unwrap_or(true);
        let after = hay[i + w.len()..].chars().next().map(|c| !c.is_alphanumeric()).unwrap_or(true);
        before && after
    })
}

/// The JSON note added to a page result when something was found.
pub fn note(checks: &[Check]) -> Option<Value> {
    if checks.is_empty() {
        return None;
    }
    Some(json!(checks.iter().map(|c| json!({"kind": c.kind(), "advice": c.advice()})).collect::<Vec<_>>()))
}
