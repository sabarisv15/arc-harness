//! Connector registry: definitions (catalog + user file), per-connector accounts with a default, and the
//! CONNECTED / DISCONNECTED / QUOTA_EXHAUSTED / OUTDATED / TEMPORARILY_UNAVAILABLE states (items 15, 81).
//! Persisted as JSON under `<data_dir>/arcmate/connectors.json`; never holds a secret (only vault handles).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ConnState {
    Connected,
    Disconnected,
    QuotaExhausted,
    Outdated,
    TemporarilyUnavailable,
}

impl ConnState {
    pub fn as_str(self) -> &'static str {
        match self {
            ConnState::Connected => "CONNECTED",
            ConnState::Disconnected => "DISCONNECTED",
            ConnState::QuotaExhausted => "QUOTA_EXHAUSTED",
            ConnState::Outdated => "OUTDATED",
            ConnState::TemporarilyUnavailable => "TEMPORARILY_UNAVAILABLE",
        }
    }
    /// Map a failed call to the state it implies (401/expired -> reauth, 429 -> quota, 5xx/timeout -> temporary).
    pub fn from_error(e: &str) -> Option<ConnState> {
        let l = e.to_lowercase();
        if l.contains("429") || l.contains("quota") || l.contains("rate limit") {
            Some(ConnState::QuotaExhausted)
        } else if l.contains("401") || l.contains("403") || l.contains("sign in") || l.contains("unauthorized")
            || l.contains("expired") || l.contains("invalid_token") || l.contains("insufficient_scope") {
            Some(ConnState::Outdated)
        } else if l.contains("timed out") || l.contains(" 502") || l.contains(" 503") || l.contains("connection refused") {
            Some(ConnState::TemporarilyUnavailable)
        } else {
            None
        }
    }
}

/// How a connector is reached.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    /// An MCP server (stdio command or http/sse URL).
    Mcp {
        #[serde(default)]
        transport: String,
        #[serde(default)]
        command: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        url: String,
        /// env var name -> vault field ("<handle>.<field>"), injected at start
        #[serde(default)]
        env: BTreeMap<String, String>,
    },
    /// A pre-authenticated CLI (gh, gws ...) used through bash.
    Cli {
        bin: String,
        /// command whose exit 0 means "signed in" (empty: present on PATH is enough)
        #[serde(default)]
        auth_check: Vec<String>,
        /// extra rule on the check's JSON stdout, `/pointer!=value` or `/pointer==value` (for CLIs that exit 0 when signed out)
        #[serde(default)]
        auth_ok: String,
        #[serde(default)]
        usage: String,
    },
    /// A premium data provider (HTTP manifest, see premium.rs).
    Data { provider: String },
    /// A messaging channel (telegram, slack, email ...), see channels.rs.
    Channel { channel: String },
}

/// How the user signs in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum Auth {
    None,
    /// MCP OAuth 2.1 (PKCE) through the harness's mcp_oauth flow
    Oauth,
    /// a secure credential form; fields are stored in the vault under the account's handle
    Form { fields: Vec<FormField> },
    /// the user signs the CLI in themselves (shown as a hint)
    CliLogin { hint: String },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FormField {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "yes")]
    pub secret: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ConnectorDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: Kind,
    pub auth: Auth,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Account {
    pub id: String,
    #[serde(default)]
    pub label: String,
    pub state: ConnState,
    /// vault handle with this account's credentials (never the secret)
    #[serde(default)]
    pub credential: Option<String>,
    #[serde(default)]
    pub updated_at: u64,
    /// QUOTA_EXHAUSTED clears itself after this time
    #[serde(default)]
    pub quota_reset_at: Option<u64>,
    #[serde(default)]
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ConnectorRec {
    #[serde(default)]
    pub accounts: Vec<Account>,
    #[serde(default)]
    pub default_account: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct OnDisk {
    #[serde(default)]
    records: BTreeMap<String, ConnectorRec>,
    /// user-added definitions (same shape as the catalog)
    #[serde(default)]
    custom: Vec<ConnectorDef>,
}

pub struct Store {
    path: PathBuf,
    pub defs: Vec<ConnectorDef>,
    custom: Vec<ConnectorDef>,
    pub recs: BTreeMap<String, ConnectorRec>,
}

impl Store {
    pub fn open(dir: &Path) -> Store {
        let path = dir.join("connectors.json");
        let disk: OnDisk = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let mut defs = super::catalog::builtin();
        for c in &disk.custom {
            defs.retain(|d| d.id != c.id);
            defs.push(c.clone());
        }
        Store { path, defs, custom: disk.custom, recs: disk.records }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(p) = self.path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let d = OnDisk { records: self.recs.clone(), custom: self.custom.clone() };
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&d).unwrap_or_default()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    pub fn add_custom(&mut self, d: ConnectorDef) -> Result<(), String> {
        if d.id.is_empty() || !d.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("connector id: letters, digits, _ or - only".into());
        }
        self.defs.retain(|x| x.id != d.id);
        self.custom.retain(|x| x.id != d.id);
        self.defs.push(d.clone());
        self.custom.push(d);
        self.save()
    }

    pub fn def(&self, id: &str) -> Option<&ConnectorDef> {
        self.defs.iter().find(|d| d.id == id)
    }

    /// Expire QUOTA_EXHAUSTED accounts whose reset time has passed.
    fn tick(&mut self) {
        let t = now();
        for r in self.recs.values_mut() {
            for a in &mut r.accounts {
                if a.state == ConnState::QuotaExhausted && a.quota_reset_at.is_some_and(|x| x <= t) {
                    a.state = ConnState::Connected;
                    a.quota_reset_at = None;
                }
            }
        }
    }

    /// The account used when none is named: the default, else the first connected one, else the first.
    pub fn account(&mut self, id: &str, name: Option<&str>) -> Option<Account> {
        self.tick();
        let r = self.recs.get(id)?;
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            return r.accounts.iter().find(|a| a.id == n || a.label == n).cloned();
        }
        r.default_account.as_ref().and_then(|d| r.accounts.iter().find(|a| &a.id == d))
            .or_else(|| r.accounts.iter().find(|a| a.state == ConnState::Connected))
            .or_else(|| r.accounts.first()).cloned()
    }

    pub fn state(&mut self, id: &str) -> ConnState {
        if let Some(a) = self.account(id, None) {
            return a.state;
        }
        // keyless data plugins (open APIs) work without any sign-in
        match self.def(id) {
            Some(d) if matches!(d.kind, Kind::Data { .. }) && matches!(d.auth, Auth::None) => ConnState::Connected,
            _ => ConnState::Disconnected,
        }
    }

    /// Create or update an account; the first account becomes the default.
    pub fn upsert_account(&mut self, id: &str, account: &str, label: &str, state: ConnState, credential: Option<String>)
        -> Result<Account, String> {
        if self.def(id).is_none() {
            return Err(format!("unknown connector {id}"));
        }
        let r = self.recs.entry(id.to_string()).or_default();
        let acc = match r.accounts.iter_mut().find(|a| a.id == account) {
            Some(a) => {
                a.state = state;
                if credential.is_some() {
                    a.credential = credential;
                }
                if !label.is_empty() {
                    a.label = label.into();
                }
                a.updated_at = now();
                a.clone()
            }
            None => {
                let a = Account { id: account.into(), label: if label.is_empty() { account.into() } else { label.into() }, state,
                                  credential, updated_at: now(), quota_reset_at: None, note: String::new() };
                r.accounts.push(a.clone());
                a
            }
        };
        if r.default_account.is_none() {
            r.default_account = Some(account.into());
        }
        self.save()?;
        Ok(acc)
    }

    pub fn set_state(&mut self, id: &str, account: &str, state: ConnState, note: &str, reset_in: Option<u64>) -> Result<(), String> {
        let r = self.recs.get_mut(id).ok_or_else(|| format!("{id} has no accounts"))?;
        let a = r.accounts.iter_mut().find(|a| a.id == account).ok_or_else(|| format!("{id} has no account {account}"))?;
        a.state = state;
        a.note = note.chars().take(200).collect();
        a.updated_at = now();
        a.quota_reset_at = if state == ConnState::QuotaExhausted { Some(now() + reset_in.unwrap_or(3600)) } else { None };
        self.save()
    }

    pub fn set_default(&mut self, id: &str, account: &str) -> Result<(), String> {
        let r = self.recs.get_mut(id).ok_or_else(|| format!("{id} has no connected accounts"))?;
        let a = r.accounts.iter().find(|a| a.id == account || a.label == account)
            .ok_or_else(|| format!("{id} has no account {account}; accounts: {}",
                                   r.accounts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>().join(", ")))?;
        r.default_account = Some(a.id.clone());
        self.save()
    }

    pub fn remove_account(&mut self, id: &str, account: &str) -> Result<bool, String> {
        let Some(r) = self.recs.get_mut(id) else { return Ok(false) };
        let before = r.accounts.len();
        r.accounts.retain(|a| a.id != account);
        if r.default_account.as_deref() == Some(account) {
            r.default_account = r.accounts.first().map(|a| a.id.clone());
        }
        let changed = before != r.accounts.len();
        self.save()?;
        Ok(changed)
    }

    /// Search by id/name/description/keywords; empty query lists all. Rows are concise.
    pub fn search(&mut self, query: &str, limit: usize) -> Vec<Value> {
        self.tick();
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
        let mut scored: Vec<(usize, &ConnectorDef)> = self.defs.iter().filter_map(|d| {
            let hay = format!("{} {} {} {}", d.id, d.name, d.description, d.keywords.join(" ")).to_lowercase();
            let s = words.iter().filter(|w| hay.contains(w.as_str())).count();
            (words.is_empty() || s > 0).then_some((s, d))
        }).collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.id.cmp(&b.1.id)));
        let defs: Vec<ConnectorDef> = scored.into_iter().take(limit.max(1)).map(|(_, d)| d.clone()).collect();
        defs.iter().map(|d| self.row(d)).collect()
    }

    pub fn row(&mut self, d: &ConnectorDef) -> Value {
        let st = self.state(&d.id);
        let r = self.recs.get(&d.id).cloned().unwrap_or_default();
        let kind = match &d.kind {
            Kind::Mcp { .. } => "mcp",
            Kind::Cli { .. } => "cli",
            Kind::Data { .. } => "data",
            Kind::Channel { .. } => "channel",
        };
        let mut v = json!({"connector_id": d.id, "name": d.name, "description": d.description, "kind": kind, "status": st.as_str()});
        if !r.accounts.is_empty() {
            v["accounts"] = json!(r.accounts.iter().map(|a| json!({"id": a.id, "label": a.label, "status": a.state.as_str(),
                "default": r.default_account.as_deref() == Some(a.id.as_str())})).collect::<Vec<_>>());
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("arcmate-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn accounts_default_and_states_persist() {
        let d = tmp();
        let mut s = Store::open(&d);
        assert_eq!(s.state("github"), ConnState::Disconnected);
        assert_eq!(s.state("openalex"), ConnState::Connected, "keyless data plugin");
        assert_eq!(s.state("alpha_vantage"), ConnState::Disconnected, "needs a key");
        s.upsert_account("github", "work", "work@x", ConnState::Connected, None).unwrap();
        s.upsert_account("github", "home", "", ConnState::Connected, None).unwrap();
        assert_eq!(s.account("github", None).unwrap().id, "work"); // first is default
        s.set_default("github", "home").unwrap();
        s.set_state("github", "home", ConnState::QuotaExhausted, "429", Some(0)).unwrap();
        let mut s2 = Store::open(&d); // reload from disk
        assert_eq!(s2.recs["github"].default_account.as_deref(), Some("home"));
        // reset time already passed -> back to CONNECTED
        assert_eq!(s2.state("github"), ConnState::Connected);
        s2.set_state("github", "home", ConnState::QuotaExhausted, "429", Some(999)).unwrap();
        assert_eq!(s2.state("github"), ConnState::QuotaExhausted);
        assert_eq!(s2.account("github", Some("work")).unwrap().state, ConnState::Connected);
        assert!(s2.set_default("github", "nope").is_err());
        assert!(s2.remove_account("github", "home").unwrap());
        assert_eq!(s2.recs["github"].default_account.as_deref(), Some("work"));
    }

    #[test]
    fn error_mapping_and_search() {
        assert_eq!(ConnState::from_error("HTTP 429 Too Many Requests"), Some(ConnState::QuotaExhausted));
        assert_eq!(ConnState::from_error("github needs you to sign in"), Some(ConnState::Outdated));
        assert_eq!(ConnState::from_error("odd"), None);
        let mut s = Store::open(&tmp());
        let rows = s.search("sign contracts slack messages", 3);
        assert!(rows.iter().any(|r| r["connector_id"] == "slack"), "{rows:?}");
        let rows = s.search("market data stock", 5);
        assert!(rows.iter().any(|r| r["kind"] == "data"));
        assert!(s.add_custom(ConnectorDef { id: "bad id".into(), name: "x".into(), description: String::new(),
                                            kind: Kind::Data { provider: "x".into() }, auth: Auth::None, keywords: vec![] }).is_err());
    }
}
