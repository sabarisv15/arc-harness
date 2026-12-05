//! Premium data sources as connector plugins (item 83). A provider is a JSON manifest: base URL, how the key is sent
//! (query parameter or header, from the connector account's vault handle), endpoints with parameter templates, a
//! result trimmer (JSON pointers) and a local daily quota. Built in: Alpha Vantage (market data), OpenAlex and
//! Crossref (research databases). More: drop `<manifest>.json` files in `<home>/connectors/data/`.
//! A 429, a provider "rate limit" note or an exhausted local quota sets the account QUOTA_EXHAUSTED; 401/403 OUTDATED.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Endpoint {
    pub description: String,
    #[serde(default = "get")]
    pub method: String,
    pub path: String,
    /// query parameters; values may hold `{arg}` placeholders
    #[serde(default)]
    pub query: BTreeMap<String, String>,
    #[serde(default)]
    pub required: Vec<String>,
    /// optional args (name -> description), shown in the lazy schema
    #[serde(default)]
    pub optional: BTreeMap<String, String>,
    /// JSON pointer to the list/object to keep, and fields to keep from each item
    #[serde(default)]
    pub root: String,
    #[serde(default)]
    pub fields: Vec<String>,
}

fn get() -> String {
    "GET".into()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Manifest {
    pub id: String,
    pub base_url: String,
    /// "query:<param>" | "header:<name>" | "bearer" | "none"
    #[serde(default)]
    pub auth: String,
    #[serde(default)]
    pub per_day: u32,
    /// substrings in a 200 body that mean "rate limited"
    #[serde(default)]
    pub quota_markers: Vec<String>,
    pub endpoints: BTreeMap<String, Endpoint>,
}

fn ep(desc: &str, path: &str, q: &[(&str, &str)], req: &[&str], opt: &[(&str, &str)], root: &str, fields: &[&str]) -> Endpoint {
    Endpoint { description: desc.into(), method: "GET".into(), path: path.into(),
               query: q.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
               required: req.iter().map(|s| s.to_string()).collect(),
               optional: opt.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
               root: root.into(), fields: fields.iter().map(|s| s.to_string()).collect() }
}

pub fn builtin() -> Vec<Manifest> {
    vec![
        Manifest { id: "alpha_vantage".into(), base_url: "https://www.alphavantage.co".into(), auth: "query:apikey".into(), per_day: 25,
                   quota_markers: vec!["rate limit".into(), "API call frequency".into(), "premium endpoint".into()],
                   endpoints: BTreeMap::from([
                       ("quote".to_string(), ep("Latest price, change and volume for a stock symbol.", "/query",
                           &[("function", "GLOBAL_QUOTE"), ("symbol", "{symbol}")], &["symbol"], &[], "/Global Quote", &[])),
                       ("daily".to_string(), ep("Daily OHLCV series (latest 100 days).", "/query",
                           &[("function", "TIME_SERIES_DAILY"), ("symbol", "{symbol}")], &["symbol"], &[], "", &[])),
                       ("fx".to_string(), ep("Currency exchange rate.", "/query",
                           &[("function", "CURRENCY_EXCHANGE_RATE"), ("from_currency", "{from}"), ("to_currency", "{to}")],
                           &["from", "to"], &[], "/Realtime Currency Exchange Rate", &[])),
                       ("search".to_string(), ep("Find ticker symbols by company name.", "/query",
                           &[("function", "SYMBOL_SEARCH"), ("keywords", "{keywords}")], &["keywords"], &[], "/bestMatches", &[])),
                   ]) },
        Manifest { id: "openalex".into(), base_url: "https://api.openalex.org".into(), auth: "none".into(), per_day: 10_000,
                   quota_markers: vec![], endpoints: BTreeMap::from([
                       ("works".to_string(), ep("Search scholarly works (papers) by text.", "/works",
                           &[("search", "{query}"), ("per-page", "{limit}")], &["query"], &[("limit", "results, default 5")], "/results",
                           &["/display_name", "/publication_year", "/cited_by_count", "/doi", "/primary_location/source/display_name"])),
                       ("authors".to_string(), ep("Search authors.", "/authors", &[("search", "{query}"), ("per-page", "{limit}")], &["query"],
                           &[("limit", "results, default 5")], "/results", &["/display_name", "/works_count", "/cited_by_count", "/last_known_institutions/0/display_name"])),
                   ]) },
        Manifest { id: "crossref".into(), base_url: "https://api.crossref.org".into(), auth: "none".into(), per_day: 10_000,
                   quota_markers: vec![], endpoints: BTreeMap::from([
                       ("works".to_string(), ep("Search publications; returns DOI, title, journal, year.", "/works",
                           &[("query", "{query}"), ("rows", "{limit}")], &["query"], &[("limit", "results, default 5")], "/message/items",
                           &["/DOI", "/title/0", "/container-title/0", "/issued/date-parts/0/0", "/is-referenced-by-count"])),
                   ]) },
    ]
}

pub fn load(extra_dir: &std::path::Path) -> Vec<Manifest> {
    let mut m = builtin();
    for e in std::fs::read_dir(extra_dir).map(|r| r.flatten().collect::<Vec<_>>()).unwrap_or_default() {
        if let Some(x) = std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<Manifest>(&t).ok()) {
            m.retain(|y| y.id != x.id);
            m.push(x);
        }
    }
    m
}

/// Lazy schema: endpoint names + one line, or one endpoint's arguments.
pub fn describe(m: &Manifest, endpoint: Option<&str>) -> Result<String, String> {
    if let Some(e) = endpoint.filter(|e| !e.is_empty()) {
        let x = m.endpoints.get(e).ok_or_else(|| format!("{} has no endpoint {e}", m.id))?;
        return Ok(json!({"tool": e, "description": x.description, "required": x.required, "optional": x.optional}).to_string());
    }
    Ok(format!("{} endpoints (call connector_call with tool=<name>, args):\n{}", m.id,
               m.endpoints.iter().map(|(k, v)| format!("{k}({}): {}", v.required.join(", "), v.description)).collect::<Vec<_>>().join("\n")))
}

fn fill(t: &str, args: &Map<String, Value>) -> String {
    let mut out = t.to_string();
    for (k, v) in args {
        let s = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
        out = out.replace(&format!("{{{k}}}"), &s);
    }
    out
}

/// Keep `root` and, per item, only `fields` (pointer -> short key).
pub fn trim(v: &Value, e: &Endpoint) -> Value {
    let root = if e.root.is_empty() { v.clone() } else { v.pointer(&e.root).cloned().unwrap_or(v.clone()) };
    let pick = |item: &Value| -> Value {
        if e.fields.is_empty() {
            return item.clone();
        }
        let mut o = Map::new();
        for f in &e.fields {
            let parts: Vec<&str> = f.trim_start_matches('/').split('/').filter(|p| p.parse::<usize>().is_err()).collect();
            let mut key = parts.last().copied().unwrap_or(f).to_string();
            if o.contains_key(&key) {
                key = parts.join(".");
            }
            if let Some(x) = item.pointer(f).filter(|x| !x.is_null()) {
                o.insert(key, x.clone());
            }
        }
        Value::Object(o)
    };
    match root {
        Value::Array(a) => Value::Array(a.iter().map(pick).collect()),
        x => pick(&x),
    }
}

pub enum Outcome {
    Ok(String),
    Quota(String),
    Auth(String),
    Err(String),
}

/// Build the request URL (key included when the auth is a query parameter) and headers.
pub fn request_parts(m: &Manifest, e: &Endpoint, args: &Map<String, Value>, key: Option<&str>) -> Result<(String, Vec<(String, String)>), String> {
    for r in &e.required {
        if args.get(r).map(|v| v.is_null() || v.as_str() == Some("")).unwrap_or(true) {
            return Err(format!("missing argument {r}"));
        }
    }
    let mut args = args.clone();
    if !args.contains_key("limit") {
        args.insert("limit".into(), json!(5));
    }
    let mut q: Vec<(String, String)> = e.query.iter().map(|(k, v)| (k.clone(), fill(v, &args))).filter(|(_, v)| !v.contains('{')).collect();
    let mut headers = vec![];
    let need_key = !(m.auth.is_empty() || m.auth == "none");
    if need_key && key.is_none() {
        return Err(format!("{} needs an API key: connect it with connect_connector", m.id));
    }
    if let Some(k) = key {
        if let Some(p) = m.auth.strip_prefix("query:") {
            q.push((p.to_string(), k.to_string()));
        } else if let Some(h) = m.auth.strip_prefix("header:") {
            headers.push((h.to_string(), k.to_string()));
        } else if m.auth == "bearer" {
            headers.push(("authorization".into(), format!("Bearer {k}")));
        }
    }
    let pairs: Vec<(&str, &str)> = q.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    Ok((format!("{}{}?{}", m.base_url.trim_end_matches('/'), e.path, crate::pyurl::urlencode(&pairs)), headers))
}

pub async fn call(m: &Manifest, endpoint: &str, args: &Map<String, Value>, key: Option<&str>) -> Outcome {
    let Some(e) = m.endpoints.get(endpoint) else { return Outcome::Err(format!("{} has no endpoint {endpoint}", m.id)) };
    let (url, headers) = match request_parts(m, e, args, key) {
        Ok(x) => x,
        Err(x) => return Outcome::Err(x),
    };
    let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).user_agent("arcmate/1 (mailto:noreply@arcnave.local)")
        .build().unwrap_or_default();
    let mut rq = c.get(&url);
    for (k, v) in &headers {
        rq = rq.header(k, v);
    }
    let r = match rq.send().await {
        Ok(r) => r,
        Err(x) => return Outcome::Err(super::super::redact::redact(&x.to_string().replace(key.unwrap_or("\u{0}"), "[key]"))),
    };
    let code = r.status().as_u16();
    let body = r.text().await.unwrap_or_default();
    if code == 429 {
        return Outcome::Quota(format!("{} HTTP 429 (rate limit)", m.id));
    }
    if code == 401 || code == 403 {
        return Outcome::Auth(format!("{} HTTP {code}: the key was rejected", m.id));
    }
    if !(200..300).contains(&code) {
        return Outcome::Err(format!("{} HTTP {code}: {}", m.id, body.chars().take(300).collect::<String>()));
    }
    if m.quota_markers.iter().any(|q| body.to_lowercase().contains(&q.to_lowercase())) && body.len() < 2000 {
        return Outcome::Quota(format!("{}: provider rate limit: {}", m.id, body.chars().take(200).collect::<String>()));
    }
    let v: Value = serde_json::from_str(&body).unwrap_or(Value::String(body));
    let out = trim(&v, e).to_string();
    Outcome::Ok(crate::sandbox::truncate(&out, 12_000).0)
}

/// Local daily quota counter: Ok(remaining) or Err when exhausted.
pub fn count_call(dir: &std::path::Path, id: &str, account: &str, per_day: u32) -> Result<u32, String> {
    let p = dir.join("quota.json");
    let mut v: Value = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let day = super::store::now() / 86_400;
    let key = format!("{id}/{account}");
    let (d, n) = (v[&key]["day"].as_u64().unwrap_or(0), v[&key]["n"].as_u64().unwrap_or(0) as u32);
    let n = if d == day { n } else { 0 };
    if per_day > 0 && n >= per_day {
        return Err(format!("{id}: local daily quota of {per_day} calls used up"));
    }
    v[&key] = json!({"day": day, "n": n + 1});
    let _ = std::fs::write(&p, v.to_string());
    Ok(per_day.saturating_sub(n + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_trim_and_quota() {
        let m = builtin().into_iter().find(|m| m.id == "alpha_vantage").unwrap();
        let mut a = Map::new();
        a.insert("symbol".into(), json!("RELIANCE.BSE"));
        let (url, h) = request_parts(&m, &m.endpoints["quote"], &a, Some("KEY123")).unwrap();
        assert!(url.starts_with("https://www.alphavantage.co/query?") && url.contains("function=GLOBAL_QUOTE")
                && url.contains("symbol=RELIANCE.BSE") && url.contains("apikey=KEY123"), "{url}");
        assert!(h.is_empty());
        assert!(request_parts(&m, &m.endpoints["quote"], &a, None).is_err(), "needs a key");
        assert!(request_parts(&m, &m.endpoints["quote"], &Map::new(), Some("k")).is_err(), "missing symbol");
        let oa = builtin().into_iter().find(|m| m.id == "openalex").unwrap();
        let mut a = Map::new();
        a.insert("query".into(), json!("graph neural networks"));
        let (url, _) = request_parts(&oa, &oa.endpoints["works"], &a, None).unwrap();
        assert!(url.contains("search=graph+neural+networks") && url.contains("per-page=5"), "{url}");
        let v = json!({"results": [{"display_name": "Paper A", "publication_year": 2020, "cited_by_count": 5, "doi": null,
                                    "primary_location": {"source": {"display_name": "J"}}, "abstract_inverted_index": {"huge": [1]}}]});
        let t = trim(&v, &oa.endpoints["works"]);
        assert_eq!(t[0]["display_name"], "Paper A", "{t}");
        assert!(t.to_string().contains("\"J\"") && !t.to_string().contains("abstract"), "{t}");
        assert!(describe(&m, None).unwrap().contains("quote(symbol)"));
        let dir = std::env::temp_dir().join(format!("arcmate-q-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(count_call(&dir, "x", "a", 2).unwrap(), 1);
        assert_eq!(count_call(&dir, "x", "a", 2).unwrap(), 0);
        assert!(count_call(&dir, "x", "a", 2).is_err());
    }
}
