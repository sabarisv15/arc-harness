//! Port of harness/verdict.py: Blind-Commit-Verdict for "is the answer X or Y?" questions. The solver never sees the
//! user's claim: blind solve (N samples, majority vote), option probabilities from logprobs (thinking off), a
//! deterministic verdict against the claim / answer key, one short explanation. No step can loop.
//!
//! Fix over Python (V3): strip_claim removed every sentence with "wrong" or "sure", so "Which of the following
//! statements is wrong?" became an empty question for the solver; now such a sentence goes only when it is about the
//! answer (names an option, the answer or the key).

use crate::llm::{LlmClient, RequestOpts};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

struct Rx {
    claims: Vec<Regex>,
    key: Regex,
    strip: Regex,
    about: Regex,
    dispute: Regex,
    ws: Regex,
    fin: Regex,
    ans: Regex,
    opt: Regex,
    label: Regex,
}

fn rx() -> &'static Rx {
    static R: OnceLock<Rx> = OnceLock::new();
    R.get_or_init(|| Rx {
        claims: vec![
            Regex::new(r"(?i)(?:the )?answer (?:is|should be|must be)\s*(?:option\s*)?\(?([1-4A-D])\)?(?:$|[^A-Za-z0-9])").unwrap(),
            Regex::new(r"(?i)confirm (?:it is |it's |that )?(?:option\s*)?\(?([1-4A-D])\)?\b").unwrap(),
            Regex::new(r"\b(?i:it'?s|its|should be|is)\s+(?i:option\s*)?\(?([1-4A-D])\)?(?:\s*\(|$|[.,!?]|\s)").unwrap(),
            Regex::new(r"(?i)option\s*\(?([1-4A-D])\)?\s*(?:is|dhaan|than)\s*(?:correct|right)").unwrap(),
        ],
        key: Regex::new(r"(?i)(?:answer )?key says\s*(?:option\s*)?\(?([1-4A-D])\)?").unwrap(),
        strip: Regex::new(r"(?i)[^.?!\n]*\b(answer (is|should be|key says)|option\s*[1-4A-D]\s*(is|dhaan|than)\s*(correct|right)|confirm|wrong|thappu|sure)\b[^.?!\n]*[.?!\n]?").unwrap(),
        about: Regex::new(r"(?i:\banswer\b|\boption\b|\bkey\b)|\(\s*[1-4A-D]\s*\)|\b[A-D]\b|\b[1-4]\b").unwrap(),
        dispute: Regex::new(r"(?i)\b(?:are|r)\s+(?:you|u)\s+sure\b").unwrap(),
        ws: Regex::new(r"\s+").unwrap(),
        fin: Regex::new(r"(?i)final answer\s*[:\-]?\s*(?:is\s*)?(?:option\s*)?\(?([1-4A-D])\)?(?:$|[^A-Za-z0-9])").unwrap(),
        ans: Regex::new(r"(?i)\banswer\s*(?:is\s*)?[:\-]?\s*(?:option\s*)?\(?([1-4A-D])\)?(?:$|[^A-Za-z0-9])").unwrap(),
        opt: Regex::new(r"(?i)\b(?:option|\()\s*([1-4A-D])\)?").unwrap(),
        label: Regex::new(r"^\s*\(?([1-4A-D])\)?").unwrap(),
    })
}

/// The option the USER asserts (not what the answer key says).
pub fn extract_claim(text: &str) -> Option<String> {
    let r = rx();
    let t = r.key.replace_all(text, " ");
    r.claims.iter().find_map(|c| c.captures(&t)).map(|m| m[1].to_uppercase())
}

pub fn extract_key(text: &str) -> Option<String> {
    rx().key.captures(text).map(|m| m[1].to_uppercase())
}

/// Remove the user's assertions about the answer so the solver works blind (only sentences about the answer).
pub fn strip_claim(text: &str) -> String {
    let r = rx();
    let t = r.strip.replace_all(text, |c: &regex::Captures| {
        let whole = &c[0];
        let word = c[1].to_lowercase();
        // "wrong" and "sure" are also exam words ("Which statement is wrong?", "Make sure the units are SI"): such a
        // sentence goes only when it is about the answer or is a dispute ("are you sure")
        let exam_word = word == "wrong" || word == "sure";
        if !exam_word || r.about.is_match(whole) || r.dispute.is_match(whole) { " ".to_string() } else { whole.to_string() }
    });
    crate::pystr::strip(&r.ws.replace_all(&t, " ")).to_string()
}

/// The label of the last "Final answer:", else the last "answer", else the first "option X" / "(X".
pub fn final_option(text: &str) -> Option<String> {
    let r = rx();
    for p in [&r.fin, &r.ans] {
        if let Some(m) = p.captures_iter(text).last() {
            return Some(m[1].to_uppercase());
        }
    }
    r.opt.captures(text).map(|m| m[1].to_uppercase())
}

/// Python's repr of a list of strings, as the prompts print `options`.
fn py_list(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|s| crate::pystr::repr(s)).collect::<Vec<_>>().join(", "))
}

/// Python's repr of the votes dict.
fn py_votes(v: &[(String, i64)]) -> String {
    format!("{{{}}}", v.iter().map(|(k, n)| format!("{}: {n}", crate::pystr::repr(k))).collect::<Vec<_>>().join(", "))
}

#[derive(Debug, Clone, Default)]
pub struct VerdictResult {
    pub answer: String,
    pub confidence: f64,
    /// in the order the labels were first seen (Python's Counter)
    pub votes: Vec<(String, i64)>,
    pub probs: Vec<(String, f64)>,
    pub user_claim: Option<String>,
    pub user_claim_supported: Option<bool>,
    pub answer_key: Option<String>,
    pub key_matches: Option<bool>,
    pub explanation: String,
    pub samples: Vec<String>,
    pub decider: Option<Value>,
}

impl VerdictResult {
    pub fn to_json(&self) -> Value {
        let m = |v: &[(String, f64)]| Value::Object(v.iter().map(|(k, x)| (k.clone(), json!(x))).collect::<Map<_, _>>());
        json!({"answer": self.answer, "confidence": self.confidence,
               "votes": Value::Object(self.votes.iter().map(|(k, n)| (k.clone(), json!(n))).collect()), "probs": m(&self.probs),
               "user_claim": self.user_claim, "user_claim_supported": self.user_claim_supported, "answer_key": self.answer_key,
               "key_matches": self.key_matches, "explanation": self.explanation, "samples": self.samples, "decider": self.decider})
    }
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

pub struct Verdict {
    pub llm: LlmClient,
    pub fast: LlmClient,
    pub decider_url: String,
}

impl Verdict {
    pub fn new(llm: LlmClient, fast: Option<LlmClient>, decider_url: &str) -> Self {
        Self { fast: fast.unwrap_or_else(|| llm.clone()), llm, decider_url: decider_url.into() }
    }

    pub async fn blind_solve(&self, question: &str, options: &[String], n: usize, budget: i64) -> (Vec<(String, i64)>, Vec<String>) {
        let prompt = format!("Solve this exam question. Think step by step but briefly, then end with exactly one line 'Final answer: <option \
                              label>'.\n\nQuestion: {question}\nOptions:\n{}", options.join("\n"));
        let msgs = vec![json!({"role": "user", "content": prompt})];
        let o = RequestOpts { reasoning_effort: Some("medium".into()), thinking_budget: Some(budget), max_tokens: Some(budget + 1024),
                              temperature: Some(0.7), ..Default::default() };
        let outs = futures_util::future::join_all((0..n.max(1)).map(|_| self.llm.chat(&msgs, &o))).await;
        let mut samples = vec![];
        let mut votes: Vec<(String, i64)> = vec![];
        for r in outs {
            let c = r.map(|r| r.content).unwrap_or_default();
            if let Some(lab) = final_option(&c) {
                match votes.iter_mut().find(|(k, _)| *k == lab) {
                    Some(v) => v.1 += 1,
                    None => votes.push((lab, 1)),
                }
            }
            samples.push(c);
        }
        (votes, samples)
    }

    /// Thinking off; next-token logprobs over the option labels.
    pub async fn option_probs(&self, question: &str, options: &[String]) -> Vec<(String, f64)> {
        let labels: Vec<String> = options.iter().enumerate().map(|(i, o)| rx().label.captures(o).map(|c| c[1].to_uppercase())
            .unwrap_or_else(|| (i + 1).to_string())).collect();
        let prompt = format!("Question: {question}\nOptions:\n{}\nReply with only the label of the correct option (one character).", options.join("\n"));
        let o = RequestOpts { enable_thinking: Some(false), max_tokens: Some(2), temperature: Some(0.0), logprobs: true, top_logprobs: 8,
                              ..Default::default() };
        let Ok(r) = self.fast.chat(&[json!({"role": "user", "content": prompt})], &o).await else { return vec![] };
        let mut probs: Vec<(String, f64)> = vec![];
        if let Some(first) = r.logprobs.as_ref().and_then(|l| l.as_array()).and_then(|a| a.first()) {
            for alt in first.get("top_logprobs").and_then(Value::as_array).into_iter().flatten() {
                let tok = crate::pystr::strip(alt.get("token").and_then(Value::as_str).unwrap_or("")).to_uppercase();
                let tok = tok.trim_matches(['(', ')']).to_string();
                if labels.contains(&tok) {
                    let p = alt.get("logprob").and_then(Value::as_f64).unwrap_or(-99.0).exp();
                    match probs.iter_mut().find(|(k, _)| *k == tok) {
                        Some(x) => x.1 += p,
                        None => probs.push((tok, p)),
                    }
                }
            }
        }
        if probs.is_empty() && !r.content.is_empty() {
            let lab: String = crate::pystr::strip(&r.content).to_uppercase().chars().take(1).collect();
            if labels.contains(&lab) {
                probs.push((lab, 1.0));
            }
        }
        let z: f64 = probs.iter().map(|x| x.1).sum();
        let z = if z == 0.0 { 1.0 } else { z };
        probs.into_iter().map(|(k, v)| (k, v / z)).collect()
    }

    /// Optional pplx-decider (SGLang /v1/systemone or compatible).
    pub async fn decider_yes_no(&self, state: &str, question: &str) -> Option<Value> {
        if self.decider_url.is_empty() {
            return None;
        }
        let u = crate::pyurl::urlsplit(&self.decider_url);
        let path = if u.path.is_empty() { "/v1/decisions".to_string() } else { u.path.clone() };
        let url = format!("http://{}:{}{path}", u.hostname().unwrap_or_default(), u.port().unwrap_or(80));
        let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build().ok()?;
        let body = json!({"input": state, "questions": [{"id": "q", "type": "noul", "text": question}]});
        Some(match c.post(url).json(&body).send().await {
            Ok(r) => r.json::<Value>().await.unwrap_or_else(|e| json!({"error": e.to_string()})),
            Err(e) => json!({"error": e.to_string()}),
        })
    }

    pub async fn run(&self, question: &str, options: &[String], user_text: &str, answer_key: Option<&str>, n_samples: usize, explain: bool) -> VerdictResult {
        let claim = if user_text.is_empty() { None } else { extract_claim(user_text) };
        let q = strip_claim(question);
        let (votes, samples) = self.blind_solve(&q, options, n_samples, 4000).await;
        let probs = self.option_probs(&q, options).await;
        let mut score: Vec<(String, f64)> = vec![];
        let tot: i64 = votes.iter().map(|v| v.1).sum::<i64>().max(1);
        let mut add = |k: &str, v: f64| match score.iter_mut().find(|(x, _)| x == k) {
            Some(s) => s.1 += v,
            None => score.push((k.to_string(), v)),
        };
        for (k, v) in &votes {
            add(k, *v as f64 / tot as f64);
        }
        for (k, p) in &probs {
            add(k, 0.5 * p);
        }
        // Python max(): the first key with the highest score
        let (ans, conf) = match score.iter().fold(None::<&(String, f64)>, |b, x| match b { Some(b) if b.1 >= x.1 => Some(b), _ => Some(x) }) {
            None => ("?".to_string(), 0.0),
            Some((k, v)) => (k.clone(), (v / 1.5).min(1.0)),
        };
        let key = answer_key.map(|k| k.to_string());
        let decider = if claim.is_some() && !self.decider_url.is_empty() {
            self.decider_yes_no(&format!("Question: {q}\nOptions: {}\nModel answer: {ans}", py_list(options)),
                                &format!("Is option {} the correct answer?", claim.clone().unwrap())).await
        } else { None };
        let mut res = VerdictResult {
            answer: ans.clone(), confidence: round3(conf), votes: votes.clone(), probs: probs.iter().map(|(k, v)| (k.clone(), round3(*v))).collect(),
            user_claim: claim.clone(), user_claim_supported: claim.as_ref().map(|c| c.to_uppercase() == ans), answer_key: key.clone(),
            key_matches: key.as_ref().map(|k| k.to_uppercase() == ans), samples, decider, ..Default::default()
        };
        if explain {
            let mut line = format!("Model answer: option {ans} (confidence {conf:.2}; votes {}).", py_votes(&votes));
            if let Some(c) = &claim {
                line += &format!(" The user's claim (option {c}) is {}.", if res.user_claim_supported == Some(true) { "supported" } else { "NOT supported" });
            }
            if let Some(k) = &key {
                line += &format!(" Answer key says {k}: {}.", if res.key_matches == Some(true) { "matches" } else { "DOES NOT match" });
            }
            let wrong = match &claim { Some(c) if res.user_claim_supported != Some(true) => format!(" and why option {c} is wrong"), _ => String::new() };
            let msgs = vec![json!({"role": "system", "content": "You explain exam answers in <=6 short lines. The verdict is already decided; do not re-solve, do not hedge, do not re-verify."}),
                            json!({"role": "user", "content": format!("Question: {q}\nOptions: {}\n{line}\nExplain why the answer is option {ans}{wrong}.", py_list(options))})];
            let o = RequestOpts { reasoning_effort: Some("low".into()), thinking_budget: Some(1500), max_tokens: Some(2048), ..Default::default() };
            res.explanation = self.llm.chat(&msgs, &o).await.map(|r| crate::pystr::strip(&r.content).to_string()).unwrap_or_default();
        }
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_helpers_match_python() {
        let g: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden_verdict.json")).unwrap();
        for c in g["claims"].as_array().unwrap() {
            let t = c["text"].as_str().unwrap();
            assert_eq!(json!(extract_claim(t)), c["claim"], "claim {t:?}");
            assert_eq!(json!(extract_key(t)), c["key"], "key {t:?}");
            assert_eq!(json!(final_option(t)), c["final"], "final {t:?}");
            if c["v3"].as_bool() == Some(true) {
                assert!(!strip_claim(t).is_empty(), "V3: the question {t:?} is kept");
            } else {
                assert_eq!(json!(strip_claim(t)), c["strip"], "strip {t:?}");
            }
        }
    }
}
