//! The area's one in-process HTTP server (hyper, already in the build). Routes:
//!  - `GET  /healthz`
//!  - `GET  /sites/<name>/[v<N>/]<path>`          static deploys (deploy.rs); v<N> previews a non-current version
//!  - `ANY  /apps/<name>/<path>`                   reverse proxy to the backend of the current app version
//!  - `ANY  /p/<port>/<path>`                      reverse proxy to an exposed local port (ports.rs)
//!  - `GET  /handoff/<id>?k=<key>`                 the user's handoff page (handoff.rs)
//!  - `POST /handoff/<id>/done?k=<key>`            the user finished (body: optional note)
//!  - `GET  /desktop/<display>/stream?k=<key>`     MJPEG screen share (multipart/x-mixed-replace)
//!  - `GET  /desktop/<display>/shot?k=<key>`       one PNG
//!  - `POST /desktop/<display>/input?k=<key>`      {"action":"click","x","y"} | {"action":"type","text"} | {"action":"key","key"}
//!  - `GET|POST /relay/<channel>/...?t=<token>`    relay.rs protocol (browser extension, phone)
//!  - `POST /voice/stt?t=` (audio body) -> {"text"}, `POST /voice/tts?t=` {"text"} -> audio/wav
//!
//! The base URL in preview links is `$ARCMATE_PUBLIC_BASE` when set (a tunnel or reverse proxy in front of this
//! port), else `http://127.0.0.1:<port>`. Bind address: `$ARCMATE_HOST_BIND` (default 127.0.0.1); port:
//! `$ARCMATE_HOST_PORT`, else the one saved in host.json, else any free port.

use super::{relay::Hub, write_private, Cx};
use bytes::Bytes;
use http_body_util::{combinators::BoxBody, BodyExt, Full, StreamBody};
use hyper::body::{Frame, Incoming};
use hyper::{Request, Response};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub type Body = BoxBody<Bytes, Infallible>;
const MAX_BODY: usize = 64 << 20;

pub struct HostState {
    pub root: PathBuf,
    pub port: u16,
    /// API token for relay / voice endpoints (never shown to the model; clients read host.json)
    pub token: String,
    pub hub: Hub,
    /// exposed ports: port -> {"label", "since"}
    pub ports: Mutex<BTreeMap<u16, Value>>,
    /// running app backends: name -> (backend port, version)
    pub apps: Mutex<HashMap<String, (u16, u32)>>,
}

impl HostState {
    pub fn base(&self) -> String {
        match std::env::var("ARCMATE_PUBLIC_BASE") {
            Ok(b) if !b.trim().is_empty() => b.trim().trim_end_matches('/').to_string(),
            _ => format!("http://127.0.0.1:{}", self.port),
        }
    }
}

fn hosts() -> &'static tokio::sync::Mutex<HashMap<PathBuf, Arc<HostState>>> {
    static H: OnceLock<tokio::sync::Mutex<HashMap<PathBuf, Arc<HostState>>>> = OnceLock::new();
    H.get_or_init(Default::default)
}

/// The host for a tool call (port from `extensions.media_desktop.host_port`).
pub async fn for_cx(cx: &Cx) -> Result<Arc<HostState>, String> {
    ensure_port(&cx.home, cx.conf("host_port").and_then(|p| p.parse().ok())).await
}

/// The running host for `root`, started on first use.
pub async fn ensure(root: &Path) -> Result<Arc<HostState>, String> {
    ensure_port(root, None).await
}

pub async fn ensure_port(root: &Path, port: Option<u16>) -> Result<Arc<HostState>, String> {
    let mut g = hosts().lock().await;
    if let Some(h) = g.get(root) {
        return Ok(h.clone());
    }
    std::fs::create_dir_all(root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
    let cfg_path = root.join("host.json");
    let saved: Value = std::fs::read(&cfg_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
    let token = saved["token"].as_str().map(String::from).unwrap_or_else(super::rand_token);
    let bind = std::env::var("ARCMATE_HOST_BIND").unwrap_or_else(|_| "127.0.0.1".into());
    let want: u16 = port.or_else(|| std::env::var("ARCMATE_HOST_PORT").ok().and_then(|p| p.parse().ok()))
        .or_else(|| saved["port"].as_u64().map(|p| p as u16)).unwrap_or(0);
    let listener = match tokio::net::TcpListener::bind((bind.as_str(), want)).await {
        Ok(l) => l,
        Err(_) => tokio::net::TcpListener::bind((bind.as_str(), 0)).await.map_err(|e| format!("cannot listen: {e}"))?,
    };
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    write_private(&cfg_path, serde_json::to_string_pretty(&json!({"port": port, "token": token})).unwrap().as_bytes())
        .map_err(|e| e.to_string())?;
    let st = Arc::new(HostState { root: root.to_path_buf(), port, token, hub: Hub::default(), ports: Default::default(),
                                  apps: Default::default() });
    let s2 = st.clone();
    tokio::spawn(async move { serve(s2, listener).await });
    g.insert(root.to_path_buf(), st.clone());
    drop(g);
    super::ports::load(&st);
    super::deploy::restore_apps(&st).await;
    Ok(st)
}

async fn serve(st: Arc<HostState>, listener: tokio::net::TcpListener) {
    loop {
        let Ok((stream, _)) = listener.accept().await else { continue };
        let st = st.clone();
        tokio::spawn(async move {
            let io = hyper_util::rt::TokioIo::new(stream);
            let svc = hyper::service::service_fn(move |req: Request<Incoming>| {
                let st = st.clone();
                async move { Ok::<_, Infallible>(handle(st, req).await) }
            });
            let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, svc).await;
        });
    }
}

pub fn full(b: impl Into<Bytes>) -> Body {
    Full::new(b.into()).boxed()
}

pub fn resp(code: u16, ctype: &str, b: impl Into<Bytes>) -> Response<Body> {
    Response::builder().status(code).header("content-type", ctype).header("cache-control", "no-store").body(full(b)).unwrap()
}

pub fn jresp(code: u16, v: Value) -> Response<Body> {
    resp(code, "application/json", v.to_string())
}

pub fn query(uri: &hyper::Uri) -> HashMap<String, String> {
    uri.query().unwrap_or("").split('&').filter_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (!k.is_empty()).then(|| (k.to_string(), unquote(&v.replace('+', " "))))
    }).collect()
}

fn token_ok(st: &HostState, req: &Request<Incoming>, q: &HashMap<String, String>) -> bool {
    let bearer = req.headers().get("authorization").and_then(|h| h.to_str().ok()).and_then(|h| h.strip_prefix("Bearer "));
    let t = q.get("t").map(String::as_str).or(bearer).unwrap_or("");
    !t.is_empty() && t == st.token
}

pub fn mime_of(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// Serve `rel` from `dir` (no traversal; directories serve index.html; unknown paths fall back to index.html for SPAs).
pub fn serve_dir(dir: &Path, rel: &str) -> Response<Body> {
    let rel = unquote(rel.split('?').next().unwrap_or(""));
    if rel.split('/').any(|c| c == "..") || rel.contains('\\') {
        return resp(403, "text/plain", "forbidden");
    }
    let mut p = dir.join(rel.trim_start_matches('/'));
    if p.is_dir() {
        p = p.join("index.html");
    }
    if !p.is_file() {
        let spa = dir.join("index.html");
        if Path::new(&rel).extension().is_none() && spa.is_file() {
            p = spa;
        } else {
            return resp(404, "text/plain", "not found");
        }
    }
    match std::fs::read(&p) {
        Ok(b) => resp(200, mime_of(&p), b),
        Err(_) => resp(404, "text/plain", "not found"),
    }
}

/// Forward a request to 127.0.0.1:<port><path> and return its answer.
pub async fn proxy(req: Request<Incoming>, port: u16, path: &str, prefix: &str) -> Response<Body> {
    let (parts, body) = req.into_parts();
    let Ok(body) = http_body_util::Limited::new(body, MAX_BODY).collect().await.map(|c| c.to_bytes()) else {
        return resp(413, "text/plain", "body too large");
    };
    let q = parts.uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    let url = format!("http://127.0.0.1:{port}{}{q}", if path.is_empty() { "/" } else { path });
    let client = match reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(120)).build() {
        Ok(c) => c,
        Err(e) => return resp(500, "text/plain", e.to_string()),
    };
    let method = reqwest::Method::from_bytes(parts.method.as_str().as_bytes()).unwrap_or(reqwest::Method::GET);
    let mut rb = client.request(method, &url);
    for (k, v) in parts.headers.iter() {
        let k = k.as_str();
        if !matches!(k, "host" | "content-length" | "connection" | "transfer-encoding") {
            rb = rb.header(k, v.as_bytes());
        }
    }
    rb = rb.header("x-forwarded-prefix", prefix);
    match rb.body(body.to_vec()).send().await {
        Ok(r) => {
            let mut out = Response::builder().status(r.status().as_u16());
            for (k, v) in r.headers() {
                let k = k.as_str();
                if !matches!(k, "content-length" | "connection" | "transfer-encoding") {
                    // rewrite absolute redirects into the prefix
                    if k == "location" {
                        let l = v.to_str().unwrap_or("");
                        if l.starts_with('/') {
                            out = out.header("location", format!("{prefix}{l}"));
                            continue;
                        }
                    }
                    out = out.header(k, v.as_bytes());
                }
            }
            let b = r.bytes().await.unwrap_or_default();
            out.body(full(b)).unwrap()
        }
        Err(e) => resp(502, "text/plain", format!("upstream on port {port} not answering: {e}")),
    }
}

pub async fn body_bytes(req: Request<Incoming>) -> Bytes {
    http_body_util::Limited::new(req.into_body(), MAX_BODY).collect().await.map(|c| c.to_bytes()).unwrap_or_default()
}

async fn handle(st: Arc<HostState>, req: Request<Incoming>) -> Response<Body> {
    let path = req.uri().path().to_string();
    let q = query(req.uri());
    let segs: Vec<&str> = path.trim_start_matches('/').splitn(3, '/').collect();
    let rest = |n: usize| -> String {
        let mut it = path.trim_start_matches('/').splitn(n + 1, '/');
        for _ in 0..n {
            it.next();
        }
        format!("/{}", it.next().unwrap_or(""))
    };
    match segs.first().copied().unwrap_or("") {
        "healthz" => jresp(200, json!({"ok": true, "port": st.port})),
        "sites" if segs.len() >= 2 => {
            if segs.len() == 2 && !path.ends_with('/') {
                return Response::builder().status(308).header("location", format!("{path}/")).body(full("")).unwrap();
            }
            super::deploy::serve_site(&st.root, segs[1], &rest(2))
        }
        "apps" if segs.len() >= 2 => {
            let name = segs[1].to_string();
            let target = st.apps.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&name).copied();
            match target {
                Some((port, _)) => proxy(req, port, &rest(2), &format!("/apps/{name}")).await,
                None => resp(503, "text/plain", format!("app {name} is not running")),
            }
        }
        "p" if segs.len() >= 2 => {
            let Ok(port) = segs[1].parse::<u16>() else { return resp(400, "text/plain", "bad port") };
            let leased = st.ports.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(&port);
            if !leased {
                return resp(404, "text/plain", "port not exposed");
            }
            proxy(req, port, &rest(2), &format!("/p/{port}")).await
        }
        "handoff" if segs.len() >= 2 => super::handoff::http(&st, req, segs[1], segs.get(2).copied().unwrap_or(""), &q).await,
        "desktop" if segs.len() >= 3 => super::desktop::http(&st, req, segs[1], segs[2], &q).await,
        "relay" if segs.len() >= 3 => {
            let ch = segs[1].to_string();
            let tq = q.get("t").cloned().unwrap_or_default();
            if !(token_ok(&st, &req, &q) || (!tq.is_empty() && channel_token(&st.root, &ch) == tq)) {
                return resp(401, "text/plain", "bad token");
            }
            match segs[2] {
                "poll" => match st.hub.poll(&ch, super::relay::POLL_WAIT).await {
                    Some(c) => jresp(200, c),
                    None => resp(204, "application/json", ""),
                },
                "result" => {
                    let b = body_bytes(req).await;
                    let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
                    jresp(200, json!({"accepted": st.hub.result(&ch, v)}))
                }
                "hello" => {
                    let b = body_bytes(req).await;
                    st.hub.hello(&ch, serde_json::from_slice(&b).unwrap_or(json!({})));
                    jresp(200, json!({"ok": true}))
                }
                _ => resp(404, "text/plain", "not found"),
            }
        }
        "voice" if segs.len() >= 2 => {
            let tq = q.get("t").cloned().unwrap_or_default();
            if !(token_ok(&st, &req, &q) || (!tq.is_empty() && channel_token(&st.root, "phone") == tq)) {
                return resp(401, "text/plain", "bad token");
            }
            super::voice::http(&st, req, segs[1], &q).await
        }
        _ => resp(404, "text/plain", "not found"),
    }
}

/// A streaming body from a channel of chunks (MJPEG).
pub fn stream_body(rx: tokio::sync::mpsc::Receiver<Bytes>) -> Body {
    let s = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|b| (Ok::<_, Infallible>(Frame::data(b)), rx)) });
    StreamBody::new(s).boxed()
}

/// Percent-decoding (lossy UTF-8).
pub fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                o.push(v);
                i += 3;
                continue;
            }
        }
        o.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// The pairing token of one relay channel (`browser`, `phone`), created on first use; `rotate` makes a new one.
pub fn channel_token_opt(root: &Path, ch: &str, rotate: bool) -> String {
    let p = root.join("relay_tokens.json");
    let mut m: serde_json::Map<String, Value> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if rotate || !m.contains_key(ch) {
        m.insert(ch.to_string(), json!(super::rand_token()));
        let _ = write_private(&p, serde_json::to_vec(&m).unwrap().as_slice());
    }
    m[ch].as_str().unwrap_or("").to_string()
}

pub fn channel_token(root: &Path, ch: &str) -> String {
    channel_token_opt(root, ch, false)
}
