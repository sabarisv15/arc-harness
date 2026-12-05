//! Items 26 and 61: per-spawn model / effort / isolation decisions and orchestrator-vs-worker model routing. Routing
//! looks only at capability flags and prices (never model names): the task text is classified into needs (vision,
//! long context, deep reasoning, light/bulk work), endpoints that cannot serve the needs are dropped, and the rest are
//! ranked. Explicit rules from `extensions.platform.routing` win:
//!
//! ```yaml
//! extensions:
//!   platform:
//!     routing: {worker: qwen, orchestrator: big, rules: [{match: "(?i)slides|deck", model: big}]}
//! ```

use super::super::config::ModelEndpoint;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Needs {
    pub vision: bool,
    pub long_context: i64,
    pub deep: bool,
    pub light: bool,
    pub effort: &'static str,
    pub isolated: bool,
}

fn any(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

/// Classify a task brief into capability needs plus a suggested effort and isolation.
pub fn needs(task: &str) -> Needs {
    let t = task.to_lowercase();
    let vision = any(&t, &["screenshot", "image", "photo", "picture", "diagram", "chart", "render", "visual qa", "slide", "scan", "ocr", "figure"]);
    let long = if any(&t, &["entire repo", "whole codebase", "all files", "full transcript", "every page", "1000 pages", "long document", "book"]) { 400_000 }
               else if any(&t, &["pdf", "report", "transcript", "logs"]) { 100_000 } else { 0 };
    let deep = any(&t, &["prove", "architecture", "design a", "root cause", "debug", "plan the", "strategy", "optimi", "algorithm",
                         "security review", "legal review", "contract", "math", "derive", "refactor"]);
    let light = !deep && any(&t, &["summarize", "summarise", "translate", "extract", "classify", "list ", "search for", "look up",
                                   "find the", "collect", "format", "rename", "convert"]);
    let effort = if deep { "high" } else if light { "low" } else { "standard" };
    let isolated = any(&t, &["git", "branch", "build", "cargo", "npm", "install", "edit files", "write code", "refactor", "benchmark"]);
    Needs { vision, long_context: long, deep, light, effort, isolated }
}

fn cost(e: &ModelEndpoint) -> f64 {
    e.prices.input + e.prices.output
}

/// Ranked candidates (best first) with a reason each.
pub fn rank<'a>(models: &'a [ModelEndpoint], n: &Needs, role: &str) -> Vec<(&'a ModelEndpoint, String)> {
    let mut c: Vec<(&ModelEndpoint, f64, String)> = models.iter().filter(|e| e.caps.tools)
        .filter(|e| !n.vision || e.caps.vision)
        .filter(|e| e.caps.max_context >= n.long_context)
        .map(|e| {
            let mut s = 0.0;
            let mut why = vec![];
            if n.deep || role == "orchestrator" {
                if e.caps.thinking { s += 3.0; why.push("thinking"); }
                s += (e.caps.max_output as f64 / 16_000.0).min(4.0);
                s -= cost(e) / 20.0;
            } else {
                // workers and light tasks: cheapest capable endpoint
                s -= cost(e);
                if n.light && e.caps.parallel_tool_calls { s += 0.5; why.push("parallel tools"); }
            }
            if n.vision { why.push("vision"); }
            if n.long_context > 0 { why.push("long context"); }
            if cost(e) == 0.0 { why.push("no listed price"); }
            (e, s, why.join(", "))
        }).collect();
    c.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    c.into_iter().map(|(e, _, w)| (e, w)).collect()
}

/// The endpoint id for a sub-agent task (role "worker") or the root (role "orchestrator").
pub fn route(models: &[ModelEndpoint], cfg: &Value, task: &str, role: &str) -> Option<(String, String)> {
    let r = cfg.get("routing").cloned().unwrap_or(Value::Null);
    let exists = |id: &str| models.iter().any(|m| m.id == id);
    for rule in r.get("rules").and_then(Value::as_array).cloned().unwrap_or_default() {
        let (Some(m), Some(id)) = (rule.get("match").and_then(Value::as_str), rule.get("model").and_then(Value::as_str)) else { continue };
        if regex::Regex::new(m).map(|re| re.is_match(task)).unwrap_or(false) && exists(id) {
            return Some((id.into(), format!("rule {m}")));
        }
    }
    let n = needs(task);
    if let Some(id) = r.get(role).and_then(Value::as_str) {
        if let Some(e) = models.iter().find(|m| m.id == id) {
            if (!n.vision || e.caps.vision) && e.caps.max_context >= n.long_context {
                return Some((id.into(), format!("configured {role}")));
            }
        }
    }
    rank(models, &n, role).first().map(|(e, w)| (e.id.clone(), if w.is_empty() { "best capability/price fit".into() } else { w.clone() }))
}

pub fn explain(models: &[ModelEndpoint], cfg: &Value, task: &str) -> Value {
    let n = needs(task);
    let pick = route(models, cfg, task, "worker");
    json!({"model": pick.as_ref().map(|p| p.0.clone()), "reason": pick.map(|p| p.1), "effort": n.effort, "isolated": n.isolated,
           "needs": {"vision": n.vision, "long_context": n.long_context, "deep": n.deep, "light": n.light},
           "candidates": rank(models, &n, "worker").iter().map(|(e, _)| e.id.clone()).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::super::config::{Caps, Prices};

    fn ep(id: &str, vision: bool, thinking: bool, ctx: i64, out: i64, price: f64) -> ModelEndpoint {
        ModelEndpoint { id: id.into(), caps: Caps { vision, thinking, max_context: ctx, max_output: out, ..Default::default() },
                        prices: Prices { input: price, output: price * 4.0, ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn routes_by_caps_not_names() {
        let ms = vec![ep("a", false, false, 128_000, 8_000, 0.1), ep("b", true, true, 1_000_000, 64_000, 3.0), ep("c", true, false, 200_000, 16_000, 0.5)];
        let none = Value::Null;
        assert_eq!(route(&ms, &none, "summarize these three links", "worker").unwrap().0, "a");
        assert_eq!(route(&ms, &none, "check the screenshot for clipping", "worker").unwrap().0, "c");
        assert_eq!(route(&ms, &none, "find the root cause and design a fix", "worker").unwrap().0, "b");
        assert_eq!(route(&ms, &none, "read the entire repo and map modules", "worker").unwrap().0, "b");
        assert_eq!(route(&ms, &none, "anything", "orchestrator").unwrap().0, "b");
        let cfg = json!({"routing": {"worker": "c", "rules": [{"match": "(?i)deck", "model": "b"}]}});
        assert_eq!(route(&ms, &cfg, "make a Deck", "worker").unwrap().0, "b");
        assert_eq!(route(&ms, &cfg, "summarize", "worker").unwrap().0, "c");
        // configured worker lacking vision is skipped for a vision task
        let cfg2 = json!({"routing": {"worker": "a"}});
        assert_eq!(route(&ms, &cfg2, "describe this photo", "worker").unwrap().0, "c");
        let n = needs("git branch and cargo build then refactor");
        assert!(n.isolated && n.deep && n.effort == "high");
        assert_eq!(explain(&ms, &none, "translate this").get("effort").unwrap(), "low");
    }
}
