//! O5 cost ledger. One row per provider request (`request_id` PRIMARY KEY: replays, re-ingested outbox files and
//! re-synced usage rows are ignored, never double counted). A global cap (USD, 0 = none) is held as f64 bits in an
//! atomic and persisted; `set_cap` swaps it in one store, so a change takes effect for the very next `admit`.
//! `admit` + `record` run under one mutex, so concurrent workers cannot both slip under the cap.
//! `reconcile` compares the ledger with a provider's real balance through a `BalanceSource` adapter (a command that
//! prints the balance, or a stub when no API exists).

use super::db::{f, i, s, Orch};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

#[derive(Debug, Clone, Default)]
pub struct Entry {
    pub request_id: String,
    pub worker: String,
    pub model: String,
    pub prompt: i64,
    pub completion: i64,
    pub cost: f64,
    pub source: String,
}

pub fn cap(o: &Orch) -> f64 {
    f64::from_bits(o.cap.load(Ordering::SeqCst))
}

/// Change the global cap at run time (atomic swap; persisted). Returns the previous cap.
pub fn set_cap(o: &Orch, usd: f64) -> Result<f64, String> {
    if !(usd.is_finite() && usd >= 0.0) {
        return Err("cap must be a number >= 0 (0 = no cap)".into());
    }
    let _g = o.spend.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    o.set_kv("global_cap_usd", &usd.to_string());
    let prev = f64::from_bits(o.cap.swap(usd.to_bits(), Ordering::SeqCst));
    o.event("", "cap_changed", &format!("{prev} -> {usd}"));
    Ok(prev)
}

pub fn total(o: &Orch) -> f64 {
    o.q("SELECT COALESCE(SUM(cost),0) FROM orch_ledger", &[]).ok().and_then(|r| r.first().map(|x| f(&x[0]))).unwrap_or(0.0)
}

pub fn worker_total(o: &Orch, w: &str) -> f64 {
    o.q("SELECT COALESCE(SUM(cost),0) FROM orch_ledger WHERE worker=?", &[w.into()]).ok().and_then(|r| r.first().map(|x| f(&x[0]))).unwrap_or(0.0)
}

fn check(o: &Orch, worker: &str, est: f64) -> Result<(), String> {
    let c = cap(o);
    let t = total(o);
    if c > 0.0 && t + est > c + 1e-12 {
        return Err(format!("[budget] global cap ${c:.4} reached (spent ${t:.4}, this needs ~${est:.4})"));
    }
    if let Some(w) = o.worker(worker) {
        let wt = worker_total(o, worker);
        if w.budget_usd > 0.0 && wt + est > w.budget_usd + 1e-12 {
            return Err(format!("[budget] {worker}'s budget ${:.4} reached (spent ${wt:.4})", w.budget_usd));
        }
    }
    Ok(())
}

/// May `worker` spend about `est` more? (global cap and the worker's own budget)
pub fn admit(o: &Orch, worker: &str, est: f64) -> Result<(), String> {
    let _g = o.spend.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    check(o, worker, est)
}

/// Record one request. Returns false when the request id was already in the ledger.
pub fn record(o: &Orch, e: &Entry) -> Result<bool, String> {
    if e.request_id.is_empty() {
        return Err("request_id is required (the ledger is keyed by it)".into());
    }
    let _g = o.spend.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let n = o.x("INSERT OR IGNORE INTO orch_ledger (request_id, worker, model, prompt, completion, cost, ts, source) VALUES (?,?,?,?,?,?,?,?)",
                &[e.request_id.as_str().into(), e.worker.as_str().into(), e.model.as_str().into(), e.prompt.into(), e.completion.into(),
                  e.cost.into(), super::now().into(), e.source.as_str().into()])?;
    if n > 0 && !e.worker.is_empty() {
        o.touch(&e.worker);
    }
    Ok(n > 0)
}

/// A usage report from a worker message (`{"request_id", "model", "prompt", "completion", "cost"}`).
pub fn record_json(o: &Orch, worker: &str, v: &Value) -> Result<bool, String> {
    let n = |k: &str| v[k].as_i64().or_else(|| v[k].as_f64().map(|x| x as i64)).unwrap_or(0);
    record(o, &Entry { request_id: v["request_id"].as_str().unwrap_or("").to_string(), worker: worker.into(),
                       model: v["model"].as_str().unwrap_or("").into(), prompt: n("prompt"), completion: n("completion"),
                       cost: v["cost"].as_f64().unwrap_or(0.0), source: "worker".into() })
}

/// Pull a runtime worker's usage rows from the ArcMate store (`usage.id` -> request id `usage:<id>`).
pub fn sync_runtime(o: &Orch, store: &crate::arcmate::store::Store, worker: &str, session: &str, path: &str) -> usize {
    let rows = store.q("SELECT id, model, prompt, completion, cost FROM usage WHERE session=? AND agent=? ORDER BY id", &[session.into(), path.into()])
        .unwrap_or_default();
    rows.iter().filter(|r| record(o, &Entry { request_id: format!("usage:{}", i(&r[0])), worker: worker.into(), model: s(&r[1]),
        prompt: i(&r[2]), completion: i(&r[3]), cost: f(&r[4]), source: "runtime".into() }).unwrap_or(false)).count()
}

pub fn summary(o: &Orch) -> Value {
    let rows = o.q("SELECT worker, COUNT(*), SUM(prompt), SUM(completion), SUM(cost) FROM orch_ledger GROUP BY worker ORDER BY SUM(cost) DESC", &[])
        .unwrap_or_default();
    let c = cap(o);
    let t = total(o);
    json!({"global_cap_usd": c, "spent_usd": (t * 1e6).round() / 1e6, "remaining_usd": if c > 0.0 { json!(((c - t) * 1e6).round() / 1e6) } else { Value::Null },
           "workers": rows.iter().map(|r| json!({"worker": s(&r[0]), "requests": i(&r[1]), "prompt": i(&r[2]), "completion": i(&r[3]),
                                                  "cost_usd": (f(&r[4]) * 1e6).round() / 1e6})).collect::<Vec<_>>(),
           "last_reconcile": serde_json::from_str::<Value>(&o.kv("last_reconcile")).unwrap_or(Value::Null)})
}

// ------------------------------------------------------------------ reconcile

/// A provider's real remaining balance (USD). `Ok(None)` = the provider has no balance API.
pub trait BalanceSource: Send {
    fn balance(&self) -> Result<Option<f64>, String>;
    fn name(&self) -> String;
}

pub struct NoBalanceApi;
impl BalanceSource for NoBalanceApi {
    fn balance(&self) -> Result<Option<f64>, String> {
        Ok(None)
    }
    fn name(&self) -> String {
        "stub (provider has no balance API)".into()
    }
}

/// A configured command that prints the balance (a number, or JSON with `balance` / `remaining`); credentials stay
/// in the command's own wrapper (e.g. a credential handle runner), never in the orchestrator.
pub struct CommandBalance(pub Vec<String>);
impl BalanceSource for CommandBalance {
    fn balance(&self) -> Result<Option<f64>, String> {
        let (cmd, args) = self.0.split_first().ok_or("empty balance command")?;
        let out = std::process::Command::new(cmd).args(args).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("balance command failed ({})", out.status));
        }
        let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if let Ok(v) = t.parse::<f64>() {
            return Ok(Some(v));
        }
        let v: Value = serde_json::from_str(&t).map_err(|_| "balance command printed neither a number nor JSON".to_string())?;
        Ok(["balance", "remaining", "available", "credit"].iter().find_map(|k| v[*k].as_f64().or_else(|| v[*k].as_str().and_then(|x| x.parse().ok()))))
    }
    fn name(&self) -> String {
        format!("command {}", self.0.first().cloned().unwrap_or_default())
    }
}

/// Compare provider spend (opening balance - current balance) with the ledger. The opening balance is captured on the
/// first successful call. Drift beyond `tolerance_usd` is flagged.
pub fn reconcile(o: &Orch, src: &dyn BalanceSource, tolerance_usd: f64) -> Value {
    let ledger = total(o);
    let res = match src.balance() {
        Err(e) => json!({"ok": false, "source": src.name(), "error": e, "ledger_usd": ledger}),
        Ok(None) => json!({"ok": true, "source": src.name(), "ledger_usd": ledger, "note": "no balance API; ledger is the only record"}),
        Ok(Some(bal)) => {
            let open = o.kv("opening_balance").parse::<f64>().unwrap_or_else(|_| {
                let ob = bal + ledger;
                o.set_kv("opening_balance", &ob.to_string());
                ob
            });
            let provider = open - bal;
            let drift = provider - ledger;
            if drift.abs() > tolerance_usd {
                o.event("", "ledger_drift", &format!("provider ${provider:.4} vs ledger ${ledger:.4}"));
            }
            json!({"ok": drift.abs() <= tolerance_usd, "source": src.name(), "balance_usd": bal, "provider_spend_usd": provider,
                   "ledger_usd": ledger, "drift_usd": (drift * 1e6).round() / 1e6})
        }
    };
    o.set_kv("last_reconcile", &json!({"ts": super::now().round(), "result": res}).to_string());
    res
}
