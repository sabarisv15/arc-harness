//! ArcMate area `media_desktop` (inventory items 18-22, 27, 50, 74-77, 80). Plugs in through `super::ext`.
//!
//! Every feature works locally; where production needs an external platform (a public host, a phone, a cloud
//! model) there is an adapter with a working local implementation.
//!
//! | module      | items  | tools                                   |
//! |-------------|--------|-----------------------------------------|
//! | `host`      | -      | the area's HTTP server (sites, app proxy, ports, handoff pages, MJPEG share, relay, voice) |
//! | `deploy`    | 18, 80 | `site_deploy`, `site_status`            |
//! | `ports`     | 74     | `port_expose`                           |
//! | `render`    | 19     | `doc_render`                            |
//! | `desktop`   | 20     | `computer`                              |
//! | `handoff`   | 20, 76 | `handoff`                               |
//! | `relay`     | 21, 27 | (protocol for the extension / phone)    |
//! | `bridge`    | 21     | `local_browser`                         |
//! | `providers` | 22     | `media_generate`                        |
//! | `voice`     | 50     | `speech`                                |
//! | `device`    | 27     | `phone`                                 |
//! | `profile`   | 75, 76 | `browser_session` (+ `captcha` checks)  |
//! | `snapshots` | 77     | `workspace_snapshot`                    |
//!
//! Model-specific behaviour is driven only by the endpoint's capability flags (`caps.vision`).

pub mod bridge;
pub mod captcha;
pub mod deploy;
pub mod desktop;
pub mod device;
pub mod handoff;
pub mod host;
pub mod ports;
pub mod profile;
pub mod providers;
pub mod relay;
pub mod render;
pub mod snapshots;
pub mod voice;

#[cfg(test)]
mod tests;

use super::ext::{Args, BoxFut, ExtCall, ExtRequest, ExtResponse, ExtTool, Extension};
use super::runtime::Runtime;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const AREA: &str = "media_desktop";

/// What a handler needs; built from an `ExtCall` (or by hand in tests).
#[derive(Clone)]
pub struct Cx {
    /// `<arcmate home>/media_desktop`
    pub home: PathBuf,
    pub workdir: PathBuf,
    pub session: String,
    pub agent_path: String,
    /// the calling agent's endpoint has `caps.vision`
    pub vision: bool,
    pub cfg: Value,
    pub runtime: Option<Arc<Runtime>>,
}

impl Cx {
    pub fn from_call(c: &ExtCall) -> Cx {
        let r = &c.runtime;
        let vision = r.cfg.model(Some(&c.agent.model)).map(|m| m.caps.vision).unwrap_or(false);
        let vision = match std::env::var("ARCMATE_CAP_VISION") {
            Ok(v) => !matches!(v.trim(), "0" | "false" | "off"),
            Err(_) => vision,
        };
        Cx { home: r.cfg.home().join(AREA), workdir: PathBuf::from(&c.workdir), session: c.agent.session.clone(),
             agent_path: c.agent.path.clone(), vision, cfg: r.cfg.ext_config(AREA), runtime: Some(r.clone()) }
    }

    /// A context without a runtime (unit tests, CLI helpers).
    pub fn local(home: &Path, workdir: &Path) -> Cx {
        Cx { home: home.to_path_buf(), workdir: workdir.to_path_buf(), session: "test".into(), agent_path: "/root".into(),
             vision: true, cfg: Value::Null, runtime: None }
    }

    pub fn path(&self, p: &str) -> PathBuf {
        // the bash sandbox mounts the workspace at /work; map those paths back to the host workspace
        if (p == "/work" || p.starts_with("/work/")) && !Path::new("/work").exists() {
            return self.workdir.join(p["/work".len()..].trim_start_matches('/'));
        }
        let pb = PathBuf::from(p);
        if pb.is_absolute() { pb } else { self.workdir.join(pb) }
    }

    /// A per-area setting from `extensions.media_desktop.<k>` in arcmate.yaml.
    pub fn conf(&self, k: &str) -> Option<String> {
        self.cfg.get(k).and_then(|v| v.as_str().map(String::from).or_else(|| (!v.is_null()).then(|| v.to_string())))
    }

    /// Ask the user before a consequential step (always yes without a runtime, i.e. in tests).
    pub async fn confirm(&self, action: &str, details: &str) -> bool {
        match &self.runtime {
            Some(r) => r.gate.confirm(&self.session, action, details, false, None).await,
            None => true,
        }
    }

    /// Post a message to the user channel (no-op without a runtime).
    pub fn post(&self, kind: &str, text: &str) {
        if let Some(r) = &self.runtime {
            r.post(&self.session, kind, text, &[]);
        }
    }

    /// Wake the calling agent with a mail (no-op without a runtime).
    pub fn wake(&self, kind: &str, text: &str) {
        if let Some(r) = &self.runtime {
            let _ = r.deliver(&self.session, &self.agent_path, "/user", "high", kind, text);
        }
    }
}

pub(crate) fn s(a: &Args, k: &str) -> String {
    a.get(k).map(|v| match v { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() }).unwrap_or_default()
}

pub(crate) fn opt(a: &Args, k: &str) -> Option<String> {
    let v = s(a, k);
    (!v.is_empty()).then_some(v)
}

pub(crate) fn i(a: &Args, k: &str) -> Option<i64> {
    a.get(k).and_then(|v| v.as_i64().or_else(|| v.as_f64().map(|f| f as i64)).or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())))
}

pub(crate) fn b(a: &Args, k: &str) -> bool {
    a.get(k).map(|v| v.as_bool().unwrap_or_else(|| matches!(v.as_str(), Some("true" | "1" | "yes")))).unwrap_or(false)
}

pub(crate) fn out(v: Value) -> String {
    serde_json::to_string(&v).unwrap_or_default()
}

pub(crate) fn rand_token() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub(crate) fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub(crate) fn which(bin: &str) -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file())).unwrap_or(false)
}

pub(crate) fn write_private(p: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(p, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The marker core turns into an image on the tool result when the model has caps.vision.
pub(crate) fn img_marker(p: &Path) -> String {
    format!("[[image:{}]]", p.display())
}

pub type Run = fn(Cx, Args) -> BoxFut<Result<String, String>>;

fn tool(name: &str, group: &str, desc: &str, params: Value, f: Run) -> ExtTool {
    ExtTool::new(name, group, desc, params, move |c: ExtCall| {
        let cx = Cx::from_call(&c);
        f(cx, c.args)
    })
}

pub fn all_tools() -> Vec<ExtTool> {
    let mut v = vec![];
    for (name, group, desc, params, f, consequential) in [
        deploy::spec(), deploy::status_spec(), ports::spec(), render::spec(), desktop::spec(), handoff::spec(), bridge::spec(),
        providers::spec(), voice::spec(), device::spec(), profile::spec(), snapshots::spec(),
    ] {
        let t = tool(name, group, desc, params, f);
        v.push(if consequential { t.consequential() } else { t });
    }
    v
}

pub type Spec = (&'static str, &'static str, &'static str, Value, Run, bool);

pub struct Area;

impl Extension for Area {
    fn name(&self) -> &'static str {
        AREA
    }
    fn tools(&self) -> Vec<ExtTool> {
        all_tools()
    }
    fn schema(&self) -> &'static str {
        "CREATE TABLE IF NOT EXISTS media_desktop_events (id INTEGER PRIMARY KEY, ts INTEGER, session TEXT, kind TEXT, detail TEXT);"
    }
    fn policies(&self) -> Vec<String> {
        vec![
            "Human checks (CAPTCHA, 'I am human'): try the checkbox once yourself; if a challenge remains, or a login without saved credentials, 2FA code or payment entry is needed, call handoff and wait; never solve image puzzles by guessing or enter payment details.".into(),
            "Phone actions (alarm, reminder, call, SMS, apps) go to the phone tool, never the sandbox. Take a workspace_snapshot before risky bulk file changes.".into(),
        ]
    }
    fn mail_kinds(&self) -> Vec<&'static str> {
        vec!["handoff_done"]
    }
    fn format_mail(&self, _from: &str, kind: &str, text: &str) -> Option<String> {
        (kind == "handoff_done").then(|| format!("[handoff finished] {text}"))
    }
    fn route(&self, r: Arc<Runtime>, req: &ExtRequest) -> Option<BoxFut<ExtResponse>> {
        if req.segments.len() < 2 || req.segments[0] != "v1" || req.segments[1] != AREA {
            return None;
        }
        let home = r.cfg.home().join(AREA);
        Some(Box::pin(async move {
            match host::ensure(&home).await {
                Ok(h) => ExtResponse::Json(200, json!({"host": h.base(), "healthz": format!("{}/healthz", h.base())})),
                Err(e) => ExtResponse::Json(500, json!({"error": e})),
            }
        }))
    }
    fn before_share(&self, path: &Path) -> Result<Vec<String>, String> {
        share_check(path)
    }
    fn start(&self, r: Arc<Runtime>) {
        // S4 long-run hygiene (metrics, disk quotas, orphan reaping); `extensions.hygiene: {enabled: false}` turns it off
        let hc = r.cfg.ext_config("hygiene");
        if hc.get("enabled").and_then(Value::as_bool).unwrap_or(true) {
            super::hygiene::spawn(r.cfg.home(), super::hygiene::HygieneCfg::from_json(&hc));
        }
        // start the host so deployed apps come back after a restart
        let ec = r.cfg.ext_config(AREA);
        if ec.get("autostart_host").and_then(Value::as_bool).unwrap_or(true) {
            let home = r.cfg.home().join(AREA);
            let port = ec.get("host_port").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|x| x.parse().ok()))).map(|p| p as u16);
            tokio::spawn(async move {
                let _ = host::ensure_port(&home, port).await;
            });
        }
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}

/// Share guard (ext before_share hook): internal credential stores never leave the box; pairing files get a warning.
pub fn share_check(path: &Path) -> Result<Vec<String>, String> {
    let p = path.to_string_lossy().replace('\\', "/");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let inside = |seg: &str| p.contains(&format!("/{AREA}/{seg}"));
    if name == "secrets.json" && inside("deploy/") || name == "host.json" && inside("") || inside("browser/") && p.contains("/user-data")
        || name == "relay_tokens.json" && inside("") || inside("snapshots/") {
        return Err(format!("refused: {name} is an internal credential or state file of the {AREA} area"));
    }
    if name == "phone-pairing.txt" || (name == "config.json" && path.parent().map(|d| d.join("background.js").is_file()).unwrap_or(false)) {
        return Ok(vec!["this file holds a device pairing token: share it only with the account owner".into()]);
    }
    Ok(vec![])
}
