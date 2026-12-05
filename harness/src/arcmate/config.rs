//! ArcMate configuration (`arcmate.yaml`): the coworker's profile, the model endpoints with their capability flags,
//! team limits, scheduler and server settings. Kept apart from the harness's own `Settings` (which ArcMate loads
//! from `harness_config` and reuses unchanged), so ArcMate merges without touching the harness config schema.
//!
//! Model-agnostic rule (owner): no code path looks at a model's name. Everything that differs between endpoints is a
//! field here: `protocol` (openai | anthropic wire format), `caps` (tools, vision, prompt_cache, thinking, ...),
//! and `wire_template` (the harness's own request-shape switch, passed through as is).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub role: String,
    pub style: String,
    /// how ArcMate addresses the user; empty = no name
    pub user_name: String,
    /// extra standing instructions from the user
    pub instructions: String,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "ArcMate".into(),
            role: "a persistent AI coworker: you plan, research, build files and software, coordinate helper agents, \
                   remember what matters across sessions, and run scheduled work for the user".into(),
            style: "friendly, clear and brief; no filler; no emojis unless the user uses them; complete sentences; reply in the user's language and script \
                    (romanized Tanglish for Tanglish messages, never Tamil script unless the user writes it)".into(),
            user_name: String::new(),
            instructions: String::new(),
        }
    }
}

/// Capability flags of one endpoint. Only these drive behaviour; never the model id.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Caps {
    pub tools: bool,
    pub vision: bool,
    pub parallel_tool_calls: bool,
    /// send explicit prompt-cache breakpoints (Anthropic `cache_control`); OpenAI-style servers cache prefixes
    /// themselves, so this is a no-op on the openai protocol
    pub prompt_cache: bool,
    /// the endpoint accepts a reasoning / thinking budget
    pub thinking: bool,
    pub max_context: i64,
    pub max_output: i64,
}

impl Default for Caps {
    fn default() -> Self {
        Self { tools: true, vision: false, parallel_tool_calls: true, prompt_cache: true, thinking: false,
               max_context: 200_000, max_output: 16_000 }
    }
}

/// Prices per million tokens, for the usage ledger (optional).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prices {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
    pub cache_write: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelEndpoint {
    pub id: String,
    /// "openai" (Chat Completions) or "anthropic" (Messages)
    pub protocol: String,
    pub base_url: String,
    pub model: String,
    /// env var holding the key; empty = none (a proxy may inject auth)
    pub api_key_env: String,
    pub api_key_file: String,
    /// the harness's request-shape template (llm.template), passed through
    pub wire_template: String,
    pub caps: Caps,
    pub prices: Prices,
    pub temperature: Option<f64>,
    /// hard spend cap in USD for this endpoint across all sessions (0 = none); requests past it are refused
    pub spend_cap_usd: f64,
    /// a platform credential handle (custom-cred:...): ArcMate fetches a short-lived egress proxy for it with
    /// `pplx credentials run` and refreshes it before it expires; the key never enters ArcMate
    pub credential_handle: String,
    /// endpoint id used when this one keeps failing after its retries (item 60)
    pub fallback: String,
}

impl Default for ModelEndpoint {
    fn default() -> Self {
        Self { id: String::new(), protocol: "openai".into(), base_url: String::new(), model: String::new(),
               api_key_env: String::new(), api_key_file: String::new(), wire_template: String::new(), caps: Caps::default(),
               prices: Prices::default(), temperature: None, spend_cap_usd: 0.0, credential_handle: String::new(),
               fallback: String::new() }
    }
}

impl ModelEndpoint {
    pub fn api_key(&self) -> String {
        if !self.api_key_env.is_empty() {
            if let Ok(v) = std::env::var(&self.api_key_env) {
                if !v.trim().is_empty() {
                    return v.trim().to_string();
                }
            }
        }
        if !self.api_key_file.is_empty() {
            let p = expand(&self.api_key_file);
            if let Ok(t) = std::fs::read_to_string(p) {
                return t.trim().to_string();
            }
        }
        String::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TeamConfig {
    /// sub-agents running a turn at the same time
    pub max_concurrent: usize,
    /// live sub-agents per session
    pub max_agents: usize,
    /// how deep /root/a/b may go (root = 0)
    pub max_depth: usize,
    /// give each sub-agent its own workspace folder by default
    pub isolated_workspaces: bool,
    /// steps one sub-agent turn may take (0 = harness default)
    pub sub_max_steps: i64,
}

impl Default for TeamConfig {
    fn default() -> Self {
        Self { max_concurrent: 4, max_agents: 12, max_depth: 2, isolated_workspaces: false, sub_max_steps: 40 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SchedulerConfig {
    pub enabled: bool,
    pub tick_s: u64,
    /// the user's UTC offset in minutes, for cron expressions (Asia/Calcutta = 330)
    pub utc_offset_min: i64,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self { enabled: true, tick_s: 5, utc_offset_min: 330 }
    }
}

/// Machine-health guard (item 65).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuardConfig {
    /// below this much available RAM, new helpers and heavy commands wait
    pub min_free_mb: i64,
    /// below this, the newest busy helper is interrupted
    pub critical_free_mb: i64,
}

impl Default for GuardConfig {
    fn default() -> Self {
        Self { min_free_mb: 700, critical_free_mb: 350 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    /// env var with the bearer token clients must send; empty = no auth (loopback only)
    pub token_env: String,
    /// public base URL for file / site links (defaults to http://host:port)
    pub public_url: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { host: "127.0.0.1".into(), port: 47950, token_env: "ARCMATE_TOKEN".into(), public_url: String::new() }
    }
}

/// What happens to a confirmation request nobody can answer (CLI scripts, tests).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SafetyConfig {
    /// seconds a confirmation waits for the user (0 = forever)
    pub confirm_timeout_s: u64,
    /// "deny" | "approve": answer used by the headless runner (`arcmate run`)
    pub headless_answer: String,
    /// tool names that always need confirmation (on top of the harness gates)
    pub always_confirm: Vec<String>,
    /// shell commands that send something on the user's behalf (email/chat CLIs, raw API posts); added to the
    /// harness `permissions.ask` rules so a bash call matching one always asks first, like `mail`/`sendmail` do
    pub send_commands: Vec<String>,
    /// tools with an outside effect that run through the crash-safe outbox (never repeated after a restart)
    pub idempotent_tools: Vec<String>,
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self { confirm_timeout_s: 0, headless_answer: "deny".into(),
               always_confirm: vec!["send_email".into(), "notify".into(), "deploy_website".into(), "publish".into(),
                                    "site_deploy".into()],
               send_commands: ["*gmail*send*", "*sendmail *", "mutt *", "msmtp *", "swaks *", "*smtplib*",
                               "curl *api.telegram.org*/send*", "curl *slack.com/api/chat.postMessage*",
                               "curl *hooks.slack.com*", "curl *smtp://*", "curl *smtps://*"]
                   .iter().map(|x| x.to_string()).collect(),
               idempotent_tools: ["send_message", "share_file", "spawn_agent", "message_agent", "schedule", "notify",
                                  "send_notification", "send_email", "post_message", "deploy_website", "site_deploy",
                                  "publish", "git_pr", "pr_create", "purchase"]
                   .iter().map(|x| x.to_string()).collect() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct MediaConfig {
    /// OpenAI-compatible images endpoint (POST {base}/images/generations); empty = off
    pub image_base_url: String,
    pub image_model: String,
    pub tts_base_url: String,
    pub tts_model: String,
    pub api_key_env: String,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ArcMateConfig {
    /// the harness config ArcMate runs on (sandbox, budgets, tools)
    pub harness_config: String,
    /// durable state root (SQLite, wiki, files, sessions)
    pub home: String,
    pub profile: Profile,
    pub models: Vec<ModelEndpoint>,
    pub default_model: String,
    /// effort profile for the root agent / sub-agents (harness `efforts:` names)
    pub effort: String,
    pub sub_effort: String,
    pub team: TeamConfig,
    pub scheduler: SchedulerConfig,
    pub server: ServerConfig,
    pub safety: SafetyConfig,
    pub media: MediaConfig,
    pub guard: GuardConfig,
    /// web_search backend: "duckduckgo" (built-in SearXNG-compatible shim) | "searxng" (harness web.search_url) | "off"
    pub search: String,
    /// extra builtin skill folders (lowest priority)
    pub builtin_skills: Vec<String>,
    /// harness tools ArcMate offers (the harness's own tool names)
    pub harness_tools: Vec<String>,
    /// per-extension settings: `extensions: {<area>: {...}}` (read with `ext_config("<area>")`)
    pub extensions: std::collections::BTreeMap<String, serde_json::Value>,
}

pub const DEFAULT_HARNESS_TOOLS: &[&str] = &["bash", "read", "write", "edit", "grep", "glob", "web_search", "web_fetch",
    "web_browser", "view_pages", "load_skill", "ask_user", "confirm_action", "TaskStop", "tool_search", "check_page"];

impl Default for ArcMateConfig {
    fn default() -> Self {
        Self { harness_config: String::new(), home: "data/arcmate".into(), profile: Profile::default(), models: vec![],
               default_model: String::new(), effort: "standard".into(), sub_effort: "standard".into(),
               team: TeamConfig::default(), scheduler: SchedulerConfig::default(), server: ServerConfig::default(),
               safety: SafetyConfig::default(), media: MediaConfig::default(), guard: GuardConfig::default(), search: "duckduckgo".into(),
               builtin_skills: vec![], harness_tools: DEFAULT_HARNESS_TOOLS.iter().map(|s| s.to_string()).collect(),
               extensions: Default::default() }
    }
}

pub fn expand(p: &str) -> PathBuf {
    if let Some(r) = p.strip_prefix("~/") {
        if let Some(h) = std::env::var_os("HOME") {
            return Path::new(&h).join(r);
        }
    }
    PathBuf::from(p)
}

impl ArcMateConfig {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut c: ArcMateConfig = serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let rel = |p: &str| -> String {
            if p.is_empty() { return String::new(); }
            let x = expand(p);
            if x.is_absolute() { x.display().to_string() } else { dir.join(x).display().to_string() }
        };
        c.home = rel(&c.home);
        c.harness_config = rel(&c.harness_config);
        c.builtin_skills = c.builtin_skills.iter().map(|p| rel(p)).collect();
        if let Ok(m) = std::env::var("ARCMATE_MODEL") {
            if !m.is_empty() {
                c.default_model = m;
            }
        }
        if let Ok(p) = std::env::var("ARCMATE_PORT") {
            if let Ok(p) = p.parse() {
                c.server.port = p;
            }
        }
        if let Ok(h) = std::env::var("ARCMATE_HOME") {
            if !h.is_empty() {
                c.home = h;
            }
        }
        c.validate()?;
        Ok(c)
    }

    pub fn validate(&self) -> Result<(), String> {
        for m in &self.models {
            if !matches!(m.protocol.as_str(), "openai" | "anthropic") {
                return Err(format!("model {}: protocol must be openai or anthropic", m.id));
            }
            if m.base_url.is_empty() || m.model.is_empty() {
                return Err(format!("model {}: base_url and model are required", m.id));
            }
        }
        if !self.default_model.is_empty() && !self.models.iter().any(|m| m.id == self.default_model) {
            return Err(format!("default_model {} is not in models", self.default_model));
        }
        Ok(())
    }

    pub fn model(&self, id: Option<&str>) -> Option<&ModelEndpoint> {
        let id = id.filter(|x| !x.is_empty()).unwrap_or(&self.default_model);
        self.models.iter().find(|m| m.id == id).or_else(|| self.models.first())
    }

    /// An extension's settings block (`Value::Null` when absent).
    pub fn ext_config(&self, area: &str) -> serde_json::Value {
        self.extensions.get(area).cloned().unwrap_or(serde_json::Value::Null)
    }

    pub fn home(&self) -> PathBuf {
        PathBuf::from(&self.home)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_yaml_and_checks_protocol() {
        let c: ArcMateConfig = serde_yaml::from_str("models:\n  - {id: a, protocol: openai, base_url: http://x/v1, model: m}\ndefault_model: a\n").unwrap();
        assert!(c.validate().is_ok());
        assert_eq!(c.profile.name, "ArcMate");
        assert_eq!(c.model(None).unwrap().id, "a");
        let bad: ArcMateConfig = serde_yaml::from_str("models:\n  - {id: a, protocol: grpc, base_url: http://x, model: m}\n").unwrap();
        assert!(bad.validate().is_err());
    }
}
