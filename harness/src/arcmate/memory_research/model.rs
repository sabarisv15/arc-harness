//! Capability-flagged model abstraction used by council/extraction/consolidation/research.
//! No model names are special-cased: callers ask for capabilities (json, reasoning, vision, long context, cheap) and
//! the registry ranks the configured models by those flags.

use super::Intel;
use serde_json::{json, Value};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Caps {
    pub json_mode: bool,
    pub tools: bool,
    pub vision: bool,
    pub reasoning: bool,
    pub long_context: bool,
    /// USD per million input / output tokens (0 = unknown/free); used by the usage ledger
    pub price_in: f64,
    pub price_out: f64,
    /// relative quality tier 1..5 (council weight), 0 = unknown
    pub tier: u8,
}

impl Caps {
    pub fn from_json(v: &Value) -> Caps {
        let b = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
        let f = |k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
        Caps { json_mode: b("json_mode"), tools: b("tools"), vision: b("vision"), reasoning: b("reasoning"),
               long_context: b("long_context"), price_in: f("price_in"), price_out: f("price_out"),
               tier: v.get("tier").and_then(|x| x.as_u64()).unwrap_or(0) as u8 }
    }
    pub fn to_json(&self) -> Value {
        json!({"json_mode": self.json_mode, "tools": self.tools, "vision": self.vision, "reasoning": self.reasoning,
               "long_context": self.long_context, "price_in": self.price_in, "price_out": self.price_out, "tier": self.tier})
    }
    /// does this model satisfy every flag set in `need`
    pub fn satisfies(&self, need: &Caps) -> bool {
        (!need.json_mode || self.json_mode) && (!need.tools || self.tools) && (!need.vision || self.vision)
            && (!need.reasoning || self.reasoning) && (!need.long_context || self.long_context)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Completion {
    pub text: String,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub model: String,
}

#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub messages: Vec<Value>,
    pub max_tokens: i64,
    pub json: bool,
    pub temperature: Option<f64>,
}

impl Ask {
    pub fn new(system: &str, user: &str) -> Ask {
        let mut m = vec![];
        if !system.is_empty() {
            m.push(json!({"role": "system", "content": system}));
        }
        m.push(json!({"role": "user", "content": user}));
        Ask { messages: m, max_tokens: 1200, json: false, temperature: None }
    }
    pub fn json(mut self) -> Ask {
        self.json = true;
        self
    }
    pub fn max(mut self, n: i64) -> Ask {
        self.max_tokens = n;
        self
    }
}

pub trait Model: Send + Sync {
    fn id(&self) -> String;
    fn caps(&self) -> Caps;
    fn complete<'a>(&'a self, ask: Ask) -> BoxFut<'a, Result<Completion, String>>;
}

pub type ModelRef = Arc<dyn Model>;

/// A configured ArcMate endpoint, called through the core model gateway (spend caps + exact usage ledger apply).
pub struct RuntimeModel {
    pub rt: Arc<crate::arcmate::runtime::Runtime>,
    pub id: String,
    pub caps: Caps,
}

pub fn caps_of(ep: &crate::arcmate::config::ModelEndpoint) -> Caps {
    Caps { json_mode: ep.caps.tools, tools: ep.caps.tools, vision: ep.caps.vision, reasoning: ep.caps.thinking,
           long_context: ep.caps.max_context >= 200_000, price_in: ep.prices.input, price_out: ep.prices.output, tier: 0 }
}

impl Model for RuntimeModel {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn caps(&self) -> Caps {
        self.caps.clone()
    }
    fn complete<'a>(&'a self, ask: Ask) -> BoxFut<'a, Result<Completion, String>> {
        Box::pin(async move {
            let sys = ask.messages.iter().filter(|m| m["role"] == "system").filter_map(|m| m["content"].as_str()).collect::<Vec<_>>().join("\n");
            let user = ask.messages.iter().filter(|m| m["role"] != "system").filter_map(|m| m["content"].as_str()).collect::<Vec<_>>().join("\n\n");
            let sys = if ask.json && !sys.contains("JSON") { format!("{sys}\nReply with JSON only.") } else { sys };
            let text = crate::arcmate::extras::chat(&self.rt, Some(&self.id), &sys, &user, ask.max_tokens.max(16)).await?;
            Ok(Completion { prompt_tokens: ((sys.len() + user.len()) / 4) as i64, completion_tokens: (text.len() / 4) as i64,
                            text, model: self.id.clone() })
        })
    }
}

/// Endpoints that satisfy `need` (and the org's allowed-model policy), best first: tier from the area config
/// (`extensions.memory_research.model_tiers: {id: n}`), then cheaper first.
pub fn select(rt: &Arc<crate::arcmate::runtime::Runtime>, intel: &Intel, need: &Caps, n: usize) -> Vec<ModelRef> {
    let tiers = rt.cfg.ext_config("memory_research").get("model_tiers").cloned().unwrap_or(Value::Null);
    let mut v: Vec<(String, Caps)> = rt.cfg.models.iter().map(|ep| {
        let mut c = caps_of(ep);
        c.tier = tiers.get(&ep.id).and_then(|t| t.as_u64()).unwrap_or(0) as u8;
        (ep.id.clone(), c)
    }).filter(|(id, c)| c.satisfies(need) && area_allows(rt, id) && super::admin::check_model(intel, id, c).is_ok()).collect();
    // the default model first among equals, so a one-model setup always works
    let def = rt.cfg.default_model.clone();
    v.sort_by(|a, b| b.1.tier.cmp(&a.1.tier).then((b.0 == def).cmp(&(a.0 == def)))
        .then((a.1.price_in + a.1.price_out).partial_cmp(&(b.1.price_in + b.1.price_out)).unwrap_or(std::cmp::Ordering::Equal)));
    v.into_iter().take(n.max(1)).map(|(id, caps)| Arc::new(RuntimeModel { rt: rt.clone(), id, caps }) as ModelRef).collect()
}

/// Area-level model allowlist: `extensions.memory_research.models: [ids]` or env `ARCMATE_MR_MODELS=a,b`
/// (empty = every configured endpoint).
pub fn area_allows(rt: &crate::arcmate::runtime::Runtime, id: &str) -> bool {
    let mut allow: Vec<String> = rt.cfg.ext_config("memory_research")["models"].as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if let Ok(e) = std::env::var("ARCMATE_MR_MODELS") {
        allow.extend(e.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()));
    }
    allow.is_empty() || allow.iter().any(|a| a == id)
}

/// Scripted model for tests and offline runs: answers by first matching substring of the last user message.
pub struct ScriptModel {
    pub name: String,
    pub caps: Caps,
    pub rules: Vec<(String, String)>,
    pub fallback: String,
}

impl Model for ScriptModel {
    fn id(&self) -> String {
        self.name.clone()
    }
    fn caps(&self) -> Caps {
        self.caps.clone()
    }
    fn complete<'a>(&'a self, ask: Ask) -> BoxFut<'a, Result<Completion, String>> {
        Box::pin(async move {
            let all: String = ask.messages.iter().filter_map(|m| m.get("content").and_then(|c| c.as_str())).collect::<Vec<_>>().join("\n");
            let text = self.rules.iter().find(|(k, _)| all.contains(k.as_str())).map(|(_, v)| v.clone())
                .unwrap_or_else(|| self.fallback.clone());
            Ok(Completion { prompt_tokens: (all.len() / 4) as i64, completion_tokens: (text.len() / 4) as i64, text,
                            model: self.name.clone() })
        })
    }
}

/// Pull the first JSON object/array out of a model reply (code fences, prose around it).
pub fn extract_json(text: &str) -> Option<Value> {
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return Some(v);
    }
    let t = t.trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return Some(v);
    }
    for (open, close) in [('{', '}'), ('[', ']')] {
        if let (Some(a), Some(b)) = (t.find(open), t.rfind(close)) {
            if b > a {
                if let Ok(v) = serde_json::from_str::<Value>(&t[a..=b]) {
                    return Some(v);
                }
            }
        }
    }
    None
}
