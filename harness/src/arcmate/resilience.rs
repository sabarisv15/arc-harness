//! Provider resilience for the model gateway (S5): full-jitter exponential backoff (honouring Retry-After), a
//! per-endpoint circuit breaker (closed -> open after N consecutive transient failures -> half-open probe after a
//! cooldown that doubles up to a ceiling), and the breaker state for `/health`. Model-agnostic: it only sees endpoint
//! ids, HTTP statuses and errors.
//!
//! Tuning: `configure(&json)` (e.g. from `extensions: {resilience: {...}}`) or env `ARCMATE_RESILIENCE` (a JSON
//! object with the same keys). Defaults are below.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    /// upstream attempts per request (first try included)
    pub max_attempts: u32,
    /// backoff base and ceiling (seconds); the sleep is uniform in [0, min(max, base * 2^n)]
    pub base_delay_s: f64,
    pub max_delay_s: f64,
    /// a Retry-After longer than this ends the retries (the error is surfaced with the wait in it)
    pub max_retry_after_s: f64,
    /// one upstream attempt (connect + response body); a hang fails the attempt after this
    pub attempt_timeout_s: f64,
    /// all attempts and sleeps of one request together
    pub total_budget_s: f64,
    /// consecutive transient failures that open the breaker
    pub fail_threshold: u32,
    /// first open period; doubles after each failed half-open probe, up to max_cooldown_s
    pub cooldown_s: f64,
    pub max_cooldown_s: f64,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { max_attempts: 5, base_delay_s: 1.0, max_delay_s: 20.0, max_retry_after_s: 120.0, attempt_timeout_s: 600.0,
                 total_budget_s: 900.0, fail_threshold: 5, cooldown_s: 30.0, max_cooldown_s: 300.0 }
    }
}

impl Policy {
    /// Overlay the keys present in `v` on the defaults (unknown keys ignored; bad values keep the default).
    pub fn from_json(v: &Value) -> Policy {
        let mut p = Policy::default();
        let f = |k: &str, d: f64| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).unwrap_or(d);
        p.max_attempts = (f("max_attempts", p.max_attempts as f64) as u32).clamp(1, 20);
        p.base_delay_s = f("base_delay_s", p.base_delay_s);
        p.max_delay_s = f("max_delay_s", p.max_delay_s).max(p.base_delay_s);
        p.max_retry_after_s = f("max_retry_after_s", p.max_retry_after_s);
        p.attempt_timeout_s = f("attempt_timeout_s", p.attempt_timeout_s).max(0.05);
        p.total_budget_s = f("total_budget_s", p.total_budget_s).max(p.attempt_timeout_s.min(1.0));
        p.fail_threshold = (f("fail_threshold", p.fail_threshold as f64) as u32).max(1);
        p.cooldown_s = f("cooldown_s", p.cooldown_s);
        p.max_cooldown_s = f("max_cooldown_s", p.max_cooldown_s).max(p.cooldown_s);
        p
    }
}

fn policy_cell() -> &'static RwLock<Policy> {
    static P: OnceLock<RwLock<Policy>> = OnceLock::new();
    P.get_or_init(|| {
        let env = std::env::var("ARCMATE_RESILIENCE").ok().and_then(|s| serde_json::from_str::<Value>(&s).ok());
        RwLock::new(env.map(|v| Policy::from_json(&v)).unwrap_or_default())
    })
}

pub fn policy() -> Policy {
    policy_cell().read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

/// Set the policy (keys missing from `v` keep their defaults). `Value::Null` leaves the current policy alone.
pub fn configure(v: &Value) {
    if v.is_object() {
        *policy_cell().write().unwrap_or_else(std::sync::PoisonError::into_inner) = Policy::from_json(v);
    }
}

// ------------------------------------------------------------------ errors and backoff

/// Statuses worth another attempt: rate limits, timeouts, server errors. (401/403/407 are handled by the caller:
/// a short-lived egress credential may need refreshing.)
pub fn transient_status(st: u16) -> bool {
    st == 408 || st == 425 || st == 429 || st >= 500
}

/// Retry-After as seconds: delta-seconds or an HTTP date. None when absent or unparsable.
pub fn retry_after(v: Option<&str>, now: std::time::SystemTime) -> Option<f64> {
    let s = v?.trim();
    if let Ok(n) = s.parse::<f64>() {
        return (n.is_finite() && n >= 0.0).then_some(n);
    }
    let t = httpdate(s)?;
    Some(t.duration_since(now).map(|d| d.as_secs_f64()).unwrap_or(0.0))
}

/// IMF-fixdate (`Sun, 06 Nov 1994 08:49:37 GMT`), the form servers send.
fn httpdate(s: &str) -> Option<std::time::SystemTime> {
    let p: Vec<&str> = s.split_whitespace().collect();
    if p.len() != 6 || p[5] != "GMT" {
        return None;
    }
    let day: i64 = p[1].parse().ok()?;
    let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == p[2])? as i64 + 1;
    let year: i64 = p[3].parse().ok()?;
    let hms: Vec<i64> = p[4].split(':').filter_map(|x| x.parse().ok()).collect();
    if hms.len() != 3 {
        return None;
    }
    // days from civil (Howard Hinnant)
    let y = if mon <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (mon + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400 + hms[0] * 3600 + hms[1] * 60 + hms[2];
    (secs >= 0).then(|| std::time::UNIX_EPOCH + Duration::from_secs(secs as u64))
}

/// A uniform random fraction in [0, 1) (no rand crate: v4 UUIDs are random).
fn unit() -> f64 {
    (uuid::Uuid::new_v4().as_u128() >> 75) as f64 / (1u64 << 53) as f64
}

/// Full-jitter backoff for retry number `n` (0 = after the first failure), never below a server's Retry-After.
pub fn backoff(p: &Policy, n: u32, retry_after_s: Option<f64>) -> Duration {
    let cap = (p.base_delay_s * 2f64.powi(n.min(30) as i32)).min(p.max_delay_s);
    let j = unit() * cap;
    Duration::from_secs_f64(retry_after_s.map(|r| r.max(j)).unwrap_or(j))
}

// ------------------------------------------------------------------ circuit breaker

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Closed,
    Open,
    HalfOpen,
}

impl State {
    pub fn as_str(&self) -> &'static str {
        match self {
            State::Closed => "closed",
            State::Open => "open",
            State::HalfOpen => "half_open",
        }
    }
}

#[derive(Debug)]
struct Breaker {
    state: State,
    fails: u32,
    opened: Option<Instant>,
    cooldown: f64,
    probing: bool,
    trips: u64,
    last_error: String,
    last_change: std::time::SystemTime,
}

impl Breaker {
    fn new(p: &Policy) -> Breaker {
        Breaker { state: State::Closed, fails: 0, opened: None, cooldown: p.cooldown_s, probing: false, trips: 0,
                  last_error: String::new(), last_change: std::time::SystemTime::now() }
    }
}

/// What the breaker allows for one attempt.
#[derive(Debug, PartialEq)]
pub enum Admit {
    /// closed: go ahead
    Go,
    /// half-open: this attempt is the single probe
    Probe,
    /// open (or a probe is already in flight): don't call; retry after this many seconds
    Refuse(f64),
}

fn breakers() -> &'static Mutex<HashMap<String, Breaker>> {
    static B: OnceLock<Mutex<HashMap<String, Breaker>>> = OnceLock::new();
    B.get_or_init(Default::default)
}

fn with<R>(ep: &str, f: impl FnOnce(&mut Breaker, &Policy) -> R) -> R {
    let p = policy();
    let mut g = breakers().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let b = g.entry(ep.to_string()).or_insert_with(|| Breaker::new(&p));
    f(b, &p)
}

pub fn admit(ep: &str) -> Admit {
    with(ep, |b, _| match b.state {
        State::Closed => Admit::Go,
        State::Open => {
            let waited = b.opened.map(|t| t.elapsed().as_secs_f64()).unwrap_or(f64::MAX);
            if waited >= b.cooldown {
                b.state = State::HalfOpen;
                b.probing = true;
                b.last_change = std::time::SystemTime::now();
                Admit::Probe
            } else {
                Admit::Refuse(b.cooldown - waited)
            }
        }
        State::HalfOpen if !b.probing => {
            b.probing = true;
            Admit::Probe
        }
        State::HalfOpen => Admit::Refuse(1.0),
    })
}

/// An attempt reached the provider and got a usable answer (or a non-transient client error: the endpoint is up).
pub fn success(ep: &str) {
    with(ep, |b, p| {
        if b.state != State::Closed {
            b.last_change = std::time::SystemTime::now();
        }
        b.state = State::Closed;
        b.fails = 0;
        b.probing = false;
        b.opened = None;
        b.cooldown = p.cooldown_s;
    })
}

/// A transient failure (429, 5xx, connect error, timeout, cut response). Returns true when this opened the breaker.
pub fn failure(ep: &str, error: &str) -> bool {
    with(ep, |b, p| {
        b.last_error = error.chars().take(200).collect();
        match b.state {
            State::HalfOpen => {
                // the probe failed: open again for twice as long
                b.cooldown = (b.cooldown * 2.0).min(p.max_cooldown_s).max(p.cooldown_s.min(p.max_cooldown_s));
                b.state = State::Open;
                b.opened = Some(Instant::now());
                b.probing = false;
                b.trips += 1;
                b.last_change = std::time::SystemTime::now();
                true
            }
            State::Open => false,
            State::Closed => {
                b.fails += 1;
                if b.fails >= p.fail_threshold {
                    b.state = State::Open;
                    b.opened = Some(Instant::now());
                    b.cooldown = p.cooldown_s;
                    b.trips += 1;
                    b.last_change = std::time::SystemTime::now();
                    true
                } else {
                    false
                }
            }
        }
    })
}

/// A probe that ended without a verdict (e.g. the caller gave up): let the next attempt probe.
pub fn release_probe(ep: &str) {
    with(ep, |b, _| b.probing = false)
}

/// Seconds until an open breaker lets a probe through (None when not open).
pub fn retry_in(ep: &str) -> Option<f64> {
    with(ep, |b, _| match (b.state, b.opened) {
        (State::Open, Some(t)) => Some((b.cooldown - t.elapsed().as_secs_f64()).max(0.0)),
        _ => None,
    })
}

pub fn state(ep: &str) -> State {
    with(ep, |b, _| b.state)
}

/// Breaker state of every endpoint seen so far, for `/health`.
pub fn status() -> Value {
    let p = policy();
    let g = breakers().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut eps = serde_json::Map::new();
    for (id, b) in g.iter() {
        let retry_in = match (b.state, b.opened) {
            (State::Open, Some(t)) => (b.cooldown - t.elapsed().as_secs_f64()).max(0.0),
            _ => 0.0,
        };
        eps.insert(id.clone(), json!({
            "state": b.state.as_str(), "consecutive_failures": b.fails, "trips": b.trips,
            "cooldown_s": b.cooldown, "retry_in_s": (retry_in * 10.0).round() / 10.0,
            "last_error": crate::arcmate::redact::redact(&b.last_error),
            "since": b.last_change.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        }));
    }
    json!({"endpoints": eps, "policy": {"max_attempts": p.max_attempts, "fail_threshold": p.fail_threshold,
            "cooldown_s": p.cooldown_s, "max_cooldown_s": p.max_cooldown_s, "attempt_timeout_s": p.attempt_timeout_s}})
}

#[cfg(test)]
pub fn reset(ep: &str) {
    breakers().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(ep);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_forms() {
        let now = std::time::UNIX_EPOCH + Duration::from_secs(784111777); // Sun, 06 Nov 1994 08:49:37 GMT
        assert_eq!(retry_after(Some("7"), now), Some(7.0));
        assert_eq!(retry_after(Some("Sun, 06 Nov 1994 08:49:47 GMT"), now), Some(10.0));
        assert_eq!(retry_after(Some("Sun, 06 Nov 1994 08:49:00 GMT"), now), Some(0.0), "a past date means now");
        assert_eq!(retry_after(Some("soon"), now), None);
        assert_eq!(retry_after(None, now), None);
        assert_eq!(retry_after(Some("-3"), now), None);
    }

    #[test]
    fn full_jitter_is_bounded_and_spread() {
        let p = Policy { base_delay_s: 1.0, max_delay_s: 8.0, ..Policy::default() };
        let xs: Vec<f64> = (0..400).map(|_| backoff(&p, 5, None).as_secs_f64()).collect();
        assert!(xs.iter().all(|x| (0.0..=8.0).contains(x)), "capped at max_delay");
        let mean = xs.iter().sum::<f64>() / xs.len() as f64;
        assert!(mean > 2.5 && mean < 5.5, "uniform in [0, 8): mean {mean}");
        assert!(xs.iter().any(|x| *x < 1.0) && xs.iter().any(|x| *x > 7.0), "full jitter spans the range");
        assert!(backoff(&p, 0, None).as_secs_f64() <= 1.0);
        assert!(backoff(&p, 0, Some(3.0)).as_secs_f64() >= 3.0, "Retry-After is a floor");
    }

    #[test]
    fn policy_overlay_and_bad_values() {
        let p = Policy::from_json(&json!({"fail_threshold": 2, "cooldown_s": 0.2, "max_attempts": -4, "attempt_timeout_s": "x"}));
        assert_eq!((p.fail_threshold, p.cooldown_s, p.max_attempts, p.attempt_timeout_s), (2, 0.2, 5, 600.0));
        assert_eq!(Policy::from_json(&Value::Null), Policy::default());
        assert!(transient_status(429) && transient_status(503) && transient_status(408) && !transient_status(400) && !transient_status(401));
    }

    #[test]
    fn breaker_opens_probes_and_doubles_cooldown() {
        // the breaker uses the global policy; a private endpoint id keeps this test independent
        let ep = "test-breaker-ep";
        reset(ep);
        let p = policy();
        for i in 1..p.fail_threshold {
            assert!(!failure(ep, "HTTP 500"), "failure {i} keeps it closed");
            assert_eq!(admit(ep), Admit::Go);
        }
        assert!(failure(ep, "HTTP 500"), "the Nth consecutive failure opens it");
        assert!(matches!(admit(ep), Admit::Refuse(s) if s > 0.0 && s <= p.cooldown_s));
        // cooldown elapsed (pretend): one probe only
        with(ep, |b, _| b.opened = Some(Instant::now() - Duration::from_secs_f64(b.cooldown + 0.01)));
        assert_eq!(admit(ep), Admit::Probe);
        assert_eq!(state(ep), State::HalfOpen);
        assert!(matches!(admit(ep), Admit::Refuse(_)), "a second caller does not probe concurrently");
        assert!(failure(ep, "HTTP 503"), "a failed probe re-opens");
        let c2 = with(ep, |b, _| b.cooldown);
        assert_eq!(c2, (p.cooldown_s * 2.0).min(p.max_cooldown_s));
        for _ in 0..10 {
            with(ep, |b, _| b.opened = Some(Instant::now() - Duration::from_secs_f64(b.cooldown + 0.01)));
            assert_eq!(admit(ep), Admit::Probe);
            failure(ep, "x");
        }
        assert_eq!(with(ep, |b, _| b.cooldown), p.max_cooldown_s, "doubling stops at the ceiling");
        with(ep, |b, _| b.opened = Some(Instant::now() - Duration::from_secs_f64(b.cooldown + 0.01)));
        assert_eq!(admit(ep), Admit::Probe);
        success(ep);
        assert_eq!(state(ep), State::Closed);
        assert_eq!(with(ep, |b, _| b.cooldown), p.cooldown_s, "a good probe resets the cooldown");
        let st = status();
        assert_eq!(st["endpoints"][ep]["state"], "closed");
        assert!(st["endpoints"][ep]["trips"].as_u64().unwrap() >= 2);
        // a success between failures resets the count
        for _ in 1..p.fail_threshold {
            failure(ep, "x");
        }
        success(ep);
        assert!(!failure(ep, "x"));
        assert_eq!(state(ep), State::Closed);
        reset(ep);
    }
}
