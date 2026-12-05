//! Live E2E tests against an OpenAI-compatible endpoint (Qwen through the credential proxy). Ignored by default:
//! `pplx credentials run <handle> -- cargo test -j 2 --lib arcmate::memory_research::e2e -- --ignored --nocapture`
//! With web search: `pplx credentials run <handle> -- bash -c 'ARCMATE_E2E_PROXY=$HTTPS_PROXY; unset HTTPS_PROXY; cargo test ...'`.
//! Env: ARCMATE_E2E_BASE (default the DashScope compatible-mode URL), ARCMATE_E2E_MODEL (default qwen3.8-flash).

use super::model::{Ask, BoxFut, Caps, Completion, Model, ModelRef};
use super::*;
use serde_json::{json, Value};
use std::sync::Arc;

struct Http {
    base: String,
    model: String,
}

impl Model for Http {
    fn id(&self) -> String {
        self.model.clone()
    }
    fn caps(&self) -> Caps {
        Caps { json_mode: true, tools: true, ..Default::default() }
    }
    fn complete<'a>(&'a self, ask: Ask) -> BoxFut<'a, Result<Completion, String>> {
        Box::pin(async move {
            let mut body = json!({"model": self.model, "messages": ask.messages, "max_tokens": ask.max_tokens, "enable_thinking": false});
            if ask.json {
                body["response_format"] = json!({"type": "json_object"});
            }
            // ARCMATE_E2E_PROXY: proxy for the model endpoint only (the credential proxy), so web search goes direct
            let mut b = reqwest::Client::builder();
            if let Ok(p) = std::env::var("ARCMATE_E2E_PROXY") {
                b = b.proxy(reqwest::Proxy::all(p).map_err(|e| e.to_string())?);
            }
            let r = b.build().map_err(|e| e.to_string())?.post(format!("{}/chat/completions", self.base)).bearer_auth("proxy-injected").json(&body)
                .timeout(std::time::Duration::from_secs(120)).send().await.map_err(|e| e.to_string())?;
            let st = r.status();
            let v: Value = r.json().await.map_err(|e| e.to_string())?;
            if !st.is_success() {
                return Err(format!("HTTP {st}: {}", clip(&v.to_string(), 300)));
            }
            Ok(Completion { text: v["choices"][0]["message"]["content"].as_str().unwrap_or("").into(),
                            prompt_tokens: v["usage"]["prompt_tokens"].as_i64().unwrap_or(0), completion_tokens: v["usage"]["completion_tokens"].as_i64().unwrap_or(0),
                            model: self.model.clone() })
        })
    }
}

fn qwen() -> ModelRef {
    Arc::new(Http { base: std::env::var("ARCMATE_E2E_BASE").unwrap_or_else(|_| "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1".into()),
                    model: std::env::var("ARCMATE_E2E_MODEL").unwrap_or_else(|_| "qwen3.8-flash".into()) })
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
}

fn tmp(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("mr_e2e_{tag}_{}", new_id("t")));
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[test]
#[ignore]
fn e2e_council_extract_classify() {
    let m = qwen();
    let v = rt().block_on(council::council(std::slice::from_ref(&m), &m, "Is 1009 a prime number? Answer yes or no with one line of reasoning.", 3, &Default::default())).unwrap();
    println!("council: {}", clip(&v.to_string(), 800));
    assert!(v["final"].as_str().unwrap_or("").to_lowercase().contains("yes") || v["final"].as_str().unwrap_or("").to_lowercase().contains("prime"));
    let schema = json!({"type": "object", "required": ["name", "city", "year"], "properties": {"name": {"type": "string"}, "city": {"type": "string"}, "year": {"type": "integer"}}});
    let e = rt().block_on(council::extract(&m, "Ravi moved to Chennai in 2019 to join ArcNave.", &schema, "", 2, 8000)).unwrap();
    println!("extract: {e}");
    assert_eq!(e["data"]["year"], json!(2019));
    let c = rt().block_on(council::classify(&m, &["app crashes on login".into(), "please add dark mode".into()], &json!(["bug", "feature"]), false, 1)).unwrap();
    println!("classify: {c}");
    assert!(c.to_string().contains("bug") && c.to_string().contains("feature"));
}

#[test]
#[ignore]
fn e2e_consolidation() {
    let i = Intel::open(tmp("i"), Identity { user: "ana".into(), session: "s1".into(), ..Default::default() });
    let st = crate::arcmate::store::Store::open(&tmp("st")).unwrap();
    st.ensure_session("s1", "", "m");
    for t in ["Please always reply in British English.", "I'm building the ArcNave agent harness in Rust.", "My manager Priya reviews my PRs on Fridays.", "I prefer tables over bullet lists."] {
        st.add_message("s1", "user", "text", t, &[]);
    }
    let o = rt().block_on(memory::consolidate(&i, &st, Some(qwen()), false, true)).unwrap();
    let r = memory::render(&o.profile);
    println!("{r}");
    assert!(o.used_model && o.written);
    assert!(r.contains("British") && r.contains("Priya"));
}

#[test]
#[ignore]
fn e2e_research_wide_deep() {
    let m = qwen();
    let v = rt().block_on(research::wide(&m, &research::WebSearcher, &["Rust programming language".into(), "Go programming language".into()],
                                         &["first release year".into(), "creator".into()], "", &Default::default()));
    println!("wide: coverage {} \n{}", v["coverage"], v["markdown"].as_str().unwrap_or(""));
    for r in v["rows"].as_array().unwrap() {
        println!("row {} sources={} err={}", r["entity"], r["sources"], r["error"]);
    }
    assert!(v["coverage"].as_f64().unwrap_or(0.0) >= 0.5, "{v}");
    let d = rt().block_on(research::deep(&m, &research::WebSearcher, "Who created the Zig programming language and when was it first released?", 3, 2));
    println!("deep: {}", clip(&d.to_string(), 1500));
    assert!(d["report"].as_str().unwrap_or("").contains("Kelley") && d.to_string().contains("http"));
}

#[test]
#[ignore]
fn e2e_search_backend() {
    let r = rt().block_on(crate::arcmate::search::search("Rust programming language"));
    println!("{:?}", r.as_ref().map(|v| v.len()));
    println!("{}", clip(&format!("{r:?}"), 600));
}

#[test]
#[ignore]
fn e2e_fetch_focus() {
    use research::Searcher;
    let t = rt().block_on(research::WebSearcher.fetch("https://en.wikipedia.org/wiki/Go_(programming_language)"));
    let t = t.unwrap_or_else(|e| format!("ERR {e}"));
    println!("len {} head {}", t.len(), clip(&t, 300));
    println!("FOCUS:\n{}", research::focus(&t, "Go programming language first release year creator", 3500));
}
