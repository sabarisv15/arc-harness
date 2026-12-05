//! Items 38 + 85: usage/budget ledger, caps (block/warn per user/project/org, per day/month, USD or tokens),
//! analytics grouped by any dimension, and spend alerts at 50/80/100 % (each fired once per cap+period).

use super::model::Caps;
use super::{append_jsonl, now_s, read_json, read_jsonl, write_json, ymd, Intel};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const ALERT_LEVELS: [f64; 3] = [0.5, 0.8, 1.0];

pub fn ledger_path(i: &Intel) -> std::path::PathBuf {
    i.path("usage/ledger.jsonl")
}

/// The area's own ledger plus the core gateway's exact usage rows (model calls), mapped to ledger shape. The core
/// store has sessions -> project; user and org come from the identity (one tenant per runtime).
pub fn all_rows(i: &Intel) -> Vec<Value> {
    let mut v = read_jsonl(&ledger_path(i));
    if let Some(r) = crate::arcmate::runtime::rt() {
        v.extend(store_rows(&r.store, i));
    }
    v
}

pub fn store_rows(st: &crate::arcmate::store::Store, i: &Intel) -> Vec<Value> {
    let sql = "SELECT u.session, u.agent, u.model, u.prompt, u.completion, u.cost, u.ts, COALESCE(s.project,'') \
               FROM usage u LEFT JOIN sessions s ON s.id=u.session WHERE u.kind='call'";
    st.q(sql, &[]).unwrap_or_default().iter().map(|r| {
        let g = |k: usize| crate::arcmate::store::val_json(&r[k]);
        let ts = g(6).as_f64().unwrap_or(0.0);
        json!({"ts": ts, "day": ymd(ts), "kind": "llm", "user": i.id.user, "org": i.id.org.clone().unwrap_or_default(),
               "session": g(0), "agent": g(1), "model": g(2), "in": g(3).as_i64().unwrap_or(0), "out": g(4).as_i64().unwrap_or(0),
               "cost": g(5).as_f64().unwrap_or(0.0), "project": g(7), "purpose": "agent"})
    }).collect()
}

pub fn cost(c: &Caps, tin: i64, tout: i64) -> f64 {
    (tin.max(0) as f64 * c.price_in + tout.max(0) as f64 * c.price_out) / 1_000_000.0
}

fn base(i: &Intel, kind: &str) -> serde_json::Map<String, Value> {
    let t = now_s();
    let mut m = serde_json::Map::new();
    m.insert("ts".into(), json!(t));
    m.insert("day".into(), json!(ymd(t)));
    m.insert("kind".into(), json!(kind));
    m.insert("user".into(), json!(i.id.user));
    m.insert("project".into(), json!(i.id.project.clone().unwrap_or_default()));
    m.insert("org".into(), json!(i.id.org.clone().unwrap_or_default()));
    m.insert("session".into(), json!(i.id.session));
    m
}

pub fn record_llm(i: &Intel, model: &str, c: &Caps, tin: i64, tout: i64, purpose: &str) -> Value {
    let mut m = base(i, "llm");
    m.insert("model".into(), json!(model));
    m.insert("in".into(), json!(tin));
    m.insert("out".into(), json!(tout));
    m.insert("cost".into(), json!(cost(c, tin, tout)));
    m.insert("purpose".into(), json!(purpose));
    let v = Value::Object(m);
    let _ = append_jsonl(&ledger_path(i), &v);
    let _ = fire_alerts(i);
    v
}

/// Non-LLM metered usage (tool calls, search queries, sandbox minutes) with an explicit cost.
pub fn record_other(i: &Intel, kind: &str, name: &str, units: f64, cost_usd: f64) -> Value {
    let mut m = base(i, kind);
    m.insert("model".into(), json!(name));
    m.insert("units".into(), json!(units));
    m.insert("in".into(), json!(0));
    m.insert("out".into(), json!(0));
    m.insert("cost".into(), json!(cost_usd));
    let v = Value::Object(m);
    let _ = append_jsonl(&ledger_path(i), &v);
    let _ = fire_alerts(i);
    v
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cap {
    pub scope: String, // user | project | org
    pub id: String,
    pub period: String, // day | month
    pub usd: Option<f64>,
    pub tokens: Option<i64>,
    pub hard: bool,
}

impl Cap {
    fn from(v: &Value) -> Option<Cap> {
        Some(Cap { scope: v.get("scope")?.as_str()?.into(), id: v.get("id")?.as_str()?.into(),
                   period: v.get("period").and_then(|p| p.as_str()).unwrap_or("month").into(),
                   usd: v.get("usd").and_then(|x| x.as_f64()), tokens: v.get("tokens").and_then(|x| x.as_i64()),
                   hard: v.get("hard").and_then(|x| x.as_bool()).unwrap_or(true) })
    }
    fn key(&self) -> String {
        format!("{}:{}:{}", self.scope, self.id, self.period)
    }
}

pub fn caps(i: &Intel) -> Vec<Cap> {
    let mut v: Vec<Cap> = read_json(&i.path("usage/caps.json")).and_then(|x| x.as_array().cloned()).unwrap_or_default()
        .iter().filter_map(Cap::from).collect();
    // org admin settings may carry a monthly cap too
    if let Some(org) = &i.id.org {
        let s = super::admin::load(i, org);
        if let Some(u) = s.monthly_usd_cap {
            v.push(Cap { scope: "org".into(), id: org.clone(), period: "month".into(), usd: Some(u), tokens: None, hard: true });
        }
    }
    v
}

pub fn set_cap(i: &Intel, c: &Cap) -> Result<(), String> {
    let p = i.path("usage/caps.json");
    let mut all: Vec<Value> = read_json(&p).and_then(|x| x.as_array().cloned()).unwrap_or_default();
    all.retain(|x| Cap::from(x).map(|y| y.key() != c.key()).unwrap_or(false));
    all.push(json!({"scope": c.scope, "id": c.id, "period": c.period, "usd": c.usd, "tokens": c.tokens, "hard": c.hard}));
    write_json(&p, &Value::Array(all))
}

fn period_of(day: &str, period: &str) -> String {
    if period == "day" { day.to_string() } else { day.get(..7).unwrap_or(day).to_string() }
}

/// Spend (usd, tokens) of one cap's scope in the current period.
pub fn spent(rows: &[Value], c: &Cap, now: f64) -> (f64, i64) {
    let cur = period_of(&ymd(now), &c.period);
    let mut usd = 0.0;
    let mut tok = 0;
    for r in rows {
        let day = r.get("day").and_then(|d| d.as_str()).unwrap_or("");
        if period_of(day, &c.period) != cur || r.get(&c.scope).and_then(|x| x.as_str()) != Some(c.id.as_str()) {
            continue;
        }
        usd += r.get("cost").and_then(|x| x.as_f64()).unwrap_or(0.0);
        tok += r.get("in").and_then(|x| x.as_i64()).unwrap_or(0) + r.get("out").and_then(|x| x.as_i64()).unwrap_or(0);
    }
    (usd, tok)
}

fn applies(c: &Cap, i: &Intel) -> bool {
    match c.scope.as_str() {
        "user" => c.id == i.id.user,
        "project" => i.id.project.as_deref() == Some(c.id.as_str()),
        "org" => i.id.org.as_deref() == Some(c.id.as_str()),
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CapCheck {
    Ok,
    Warn(Vec<String>),
    Block(String),
}

/// Would spending `extra_usd` more break a cap that applies to this identity?
pub fn check_caps(i: &Intel, extra_usd: f64) -> CapCheck {
    let rows = all_rows(i);
    let now = now_s();
    let mut warns = vec![];
    for c in caps(i).iter().filter(|c| applies(c, i)) {
        let (u, t) = spent(&rows, c, now);
        let over_usd = c.usd.map(|lim| u + extra_usd >= lim).unwrap_or(false);
        let over_tok = c.tokens.map(|lim| t >= lim).unwrap_or(false);
        if over_usd || over_tok {
            let why = format!("{} {} {} cap: spent ${u:.4} / {} tokens (limit {}{})", c.scope, c.id, c.period, t,
                              c.usd.map(|x| format!("${x}")).unwrap_or_default(),
                              c.tokens.map(|x| format!(" {x} tok")).unwrap_or_default());
            if c.hard {
                return CapCheck::Block(why);
            }
            warns.push(why);
        } else if c.usd.map(|lim| lim > 0.0 && u + extra_usd >= lim * 0.8).unwrap_or(false) || c.tokens.map(|lim| lim > 0 && t as f64 >= lim as f64 * 0.8).unwrap_or(false) {
            warns.push(format!("{} {} {} cap nearly reached: spent ${u:.4} / {t} tokens (limit {}{})", c.scope, c.id, c.period,
                               c.usd.map(|x| format!("${x}")).unwrap_or_default(), c.tokens.map(|x| format!(" {x} tok")).unwrap_or_default()));
        }
    }
    if warns.is_empty() { CapCheck::Ok } else { CapCheck::Warn(warns) }
}

/// Fire threshold alerts once per cap/period/level. Returns the new alerts.
pub fn fire_alerts(i: &Intel) -> Vec<Value> {
    let rows = all_rows(i);
    let ap = i.path("usage/alerts.jsonl");
    let seen: Vec<String> = read_jsonl(&ap).iter().filter_map(|a| a.get("key").and_then(|k| k.as_str()).map(String::from)).collect();
    let now = now_s();
    let mut out = vec![];
    for c in caps(i).iter().filter(|c| applies(c, i)) {
        let (u, t) = spent(&rows, c, now);
        let frac = match (c.usd, c.tokens) {
            (Some(l), _) if l > 0.0 => u / l,
            (_, Some(l)) if l > 0 => t as f64 / l as f64,
            _ => continue,
        };
        for lvl in ALERT_LEVELS {
            let key = format!("{}:{}:{}", c.key(), period_of(&ymd(now), &c.period), lvl);
            if frac >= lvl && !seen.contains(&key) {
                let a = json!({"ts": now, "key": key, "scope": c.scope, "id": c.id, "period": c.period,
                               "level": lvl, "spent_usd": u, "tokens": t,
                               "message": format!("{} '{}' reached {:.0}% of its {} budget", c.scope, c.id, lvl * 100.0, c.period)});
                let _ = append_jsonl(&ap, &a);
                out.push(a);
            }
        }
    }
    out
}

pub fn alerts(i: &Intel, since: f64) -> Vec<Value> {
    read_jsonl(&i.path("usage/alerts.jsonl")).into_iter().filter(|a| a.get("ts").and_then(|t| t.as_f64()).unwrap_or(0.0) >= since).collect()
}

/// Analytics: totals grouped by `by` (user|project|org|model|day|kind|purpose|session), optionally filtered
/// to rows whose `filter` fields equal the given values, and to days >= since_day.
pub fn analytics(i: &Intel, by: &str, filter: &BTreeMap<String, String>, since_day: Option<&str>) -> Value {
    let rows = all_rows(i);
    let mut g: BTreeMap<String, (f64, i64, i64, u64)> = BTreeMap::new();
    let (mut tu, mut tt, mut n) = (0.0, 0i64, 0u64);
    for r in &rows {
        if filter.iter().any(|(k, v)| r.get(k).and_then(|x| x.as_str()) != Some(v.as_str())) {
            continue;
        }
        let day = r.get("day").and_then(|d| d.as_str()).unwrap_or("");
        if let Some(s) = since_day {
            if day < s {
                continue;
            }
        }
        let key = r.get(by).and_then(|x| x.as_str()).filter(|x| !x.is_empty()).unwrap_or("(none)").to_string();
        let e = g.entry(key).or_default();
        let c = r.get("cost").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let ti = r.get("in").and_then(|x| x.as_i64()).unwrap_or(0);
        let to = r.get("out").and_then(|x| x.as_i64()).unwrap_or(0);
        e.0 += c;
        e.1 += ti;
        e.2 += to;
        e.3 += 1;
        tu += c;
        tt += ti + to;
        n += 1;
    }
    let mut groups: Vec<Value> = g.into_iter().map(|(k, (c, ti, to, n))| json!({"key": k, "usd": round6(c), "in": ti, "out": to, "calls": n})).collect();
    groups.sort_by(|a, b| b["usd"].as_f64().partial_cmp(&a["usd"].as_f64()).unwrap_or(std::cmp::Ordering::Equal)
        .then(b["calls"].as_u64().cmp(&a["calls"].as_u64())));
    json!({"by": by, "total_usd": round6(tu), "total_tokens": tt, "calls": n, "groups": groups})
}

fn round6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}
