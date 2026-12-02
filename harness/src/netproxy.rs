//! Allowlist network for the bwrap sandbox (port of harness/netproxy.py, after Anthropic's sandbox-runtime): the
//! sandbox has no network of its own (--unshare-net); this HTTP/HTTPS proxy runs in the harness on a Unix socket whose
//! folder is mounted into the sandbox, where a small forwarder (FORWARDER, python3) turns it into 127.0.0.1:3128.
//! Default deny: only allowed domains (and subdomains) on ports 80/443; then the address check (netguard.local_kind,
//! Claude Code CC2-22-80) and a connection to the address that passed.
//!
//! Fix over Python (P1): a plain-HTTP request whose Host header names another host than the request line is refused,
//! and the request goes upstream with `Connection: close`, so one allowed connection cannot carry requests for other
//! sites on the same address (shared hosting / CDN fronting).

use crate::netguard;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const PORT: u16 = 3128;
pub const SANDBOX_DIR: &str = "/run/arcnave-proxy";
pub const READY: &str = "/tmp/.arcnave_proxy_ready";

/// The forwarder that runs inside the sandbox, word for word the Python harness's.
pub fn forwarder() -> &'static str {
    crate::pytext::py("netproxy.FORWARDER")
}

/// An allowlist entry split into (host pattern, port). CC2-17-95: `host:port`, `[v6]` and `[v6]:port`; an unbracketed
/// entry with more than one `:` is an IPv6 literal with no port.
pub fn split_entry(d: &str) -> (String, Option<u16>) {
    let d = d.trim().to_lowercase();
    if let Some(r) = d.strip_prefix('[') {
        let (h, rest) = r.split_once(']').unwrap_or((r, ""));
        return (h.to_string(), rest.strip_prefix(':').and_then(|p| p.parse().ok()));
    }
    match d.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse().ok()),
        _ => (d, None),
    }
}

/// One entry against a host (and the port when known). `*` = any host; CC2-17-95: `*.example.com` = its subdomains,
/// not the apex; a bare domain = itself and its subdomains (the Python harness's rule, kept); an entry with a port
/// matches only a request to that port.
pub fn entry_matches(d: &str, host: &str, port: Option<u16>) -> bool {
    let host = host.trim_matches(['[', ']']).to_lowercase();
    let host = host.trim_end_matches('.');
    let (pat, p) = split_entry(d);
    if p.is_some() && p != port {
        return false;
    }
    if pat == "*" {
        return true;
    }
    if let Some(suffix) = pat.strip_prefix("*.") {
        return host.ends_with(&format!(".{suffix}"));
    }
    host == pat || host.ends_with(&format!(".{pat}"))
}

pub fn host_allowed(host: &str, domains: &[String]) -> bool {
    domains.iter().any(|d| entry_matches(d, host, None))
}

/// The proxy's check for one request: an entry with its own port allows that port; an entry without one allows the
/// proxy's ports (80 / 443).
pub fn host_port_allowed(host: &str, port: u16, domains: &[String], default_ports: &[u16]) -> bool {
    domains.iter().any(|d| entry_matches(d, host, Some(port)) && (split_entry(d).1.is_some() || default_ports.contains(&port)))
}

pub struct AllowlistProxy {
    pub folder: PathBuf,
    pub domains: Vec<String>,
    pub ports: Vec<u16>,
    pub log: Mutex<Vec<String>>,
}

impl AllowlistProxy {
    pub fn new(folder: PathBuf, domains: &[String]) -> Self {
        Self { folder, domains: domains.iter().map(|d| d.to_lowercase()).collect(), ports: vec![80, 443], log: Mutex::new(vec![]) }
    }

    fn note(&self, s: String) {
        let mut l = self.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        l.push(s);
        let n = l.len();
        if n > 200 {
            l.drain(..n - 200);
        }
    }

    /// (address to connect to) when the request may go on, else why not. A host named in the list itself is the
    /// owner's explicit override; "*" and domain suffixes never are.
    pub async fn resolve_target(&self, host: &str, port: u16) -> Result<IpAddr, String> {
        let h = host.trim_matches(['[', ']']).to_string();
        let named = self.domains.iter().any(|d| {
            let (pat, p) = split_entry(d);
            pat == h.to_lowercase() && p.is_none_or(|p| p == port)
        });
        if named {
            if let Some(ip) = netguard::parse_ip(&h) {
                return Ok(ip);
            }
            let hh = h.clone();
            return tokio::task::spawn_blocking(move || netguard::resolve_ips(&hh, port)).await.ok()
                .and_then(|v| v.first().copied()).ok_or_else(|| format!("cannot resolve {host}"));
        }
        if let Some(ip) = netguard::parse_ip(&h) {
            let kind = netguard::local_kind(&ip.to_string());
            return if kind.is_empty() { Ok(ip) } else { Err(format!("{host} is a {kind} address")) };
        }
        let hh = h.clone();
        let ips = tokio::task::spawn_blocking(move || netguard::resolve_ips(&hh, port)).await.unwrap_or_default();
        if ips.is_empty() {
            return Err(format!("cannot resolve {host}"));
        }
        if let Some(good) = ips.iter().find(|ip| netguard::local_kind(&ip.to_string()).is_empty()) {
            return Ok(*good);
        }
        Err(format!("{host} resolves to a {} address", netguard::local_kind(&ips[0].to_string())))
    }

    /// One client connection: CONNECT host:port (tunnel) or an absolute-form HTTP request.
    pub async fn handle<S: AsyncRead + AsyncWrite + Unpin>(&self, mut c: S) {
        let mut head = vec![];
        let mut buf = [0u8; 4096];
        let read = tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let n = c.read(&mut buf).await.ok()?;
                if n == 0 {
                    return None;
                }
                head.extend_from_slice(&buf[..n]);
                if let Some(i) = head.windows(4).position(|w| w == b"\r\n\r\n") {
                    return Some(i + 4);
                }
                if head.len() > 65536 {
                    return None;
                }
            }
        }).await;
        let Ok(Some(end)) = read else { return };
        let (hdr, rest) = head.split_at(end);
        // P3-10: reject bare LF or bare CR in HTTP request head to prevent HTTP request smuggling
        let bad_crlf = hdr.iter().enumerate().any(|(i, &b)| {
            (b == b'\n' && (i == 0 || hdr[i - 1] != b'\r'))
                || (b == b'\r' && (i + 1 >= hdr.len() || hdr[i + 1] != b'\n'))
        });
        if bad_crlf {
            let _ = c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid line endings\n").await;
            let _ = c.shutdown().await;
            return;
        }
        let text: String = hdr.iter().map(|b| *b as char).collect(); // latin-1
        let mut lines = text.split("\r\n");
        let first = lines.next().unwrap_or("");
        let mut parts = first.splitn(3, ' ');
        let (method, target) = (parts.next().unwrap_or("").to_uppercase(), parts.next().unwrap_or("").to_string());
        if target.contains('\\') {
            let _ = c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid target\n").await;
            let _ = c.shutdown().await;
            return;
        }
        let (host, port) = if method == "CONNECT" {
            // P3-21: require strict bracketed IPv6 ([::1]:443) or host:port for CONNECT
            if let Some(rest_v6) = target.strip_prefix('[') {
                let Some((h, p)) = rest_v6.split_once("]:") else {
                    let _ = c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid CONNECT target\n").await;
                    let _ = c.shutdown().await;
                    return;
                };
                let Ok(port) = p.parse::<u16>() else {
                    let _ = c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid CONNECT port\n").await;
                    let _ = c.shutdown().await;
                    return;
                };
                (h.to_string(), port)
            } else {
                match target.rsplit_once(':') {
                    Some((h, p)) if !h.contains(':') => match p.parse::<u16>() {
                        Ok(port) => (h.to_string(), port),
                        Err(_) => {
                            let _ = c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid CONNECT port\n").await;
                            let _ = c.shutdown().await;
                            return;
                        }
                    },
                    _ => {
                        let _ = c.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nInvalid CONNECT target\n").await;
                        let _ = c.shutdown().await;
                        return;
                    }
                }
            }
        } else {
            let u = crate::pyurl::urlsplit(&target);
            (u.hostname().unwrap_or_default(), u.port().unwrap_or(if u.scheme == "https" { 443 } else { 80 }))
        };
        let mut why = String::new();
        if !host_port_allowed(host.trim_matches(['[', ']']), port, &self.domains, &self.ports) {
            why = format!("{host} is not on the sandbox network allowlist");
        }
        let header_lines: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
        if why.is_empty() && method != "CONNECT" {
            // P1 + P3-10: reject multiple Host headers and verify the Host header matches the request line
            let host_hdrs: Vec<String> = header_lines.iter()
                .filter_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("host")).map(|(_, v)| v.trim().to_string()))
                .collect();
            if host_hdrs.len() > 1 {
                why = "multiple Host headers are not allowed".into();
            } else if let Some(hh) = host_hdrs.first() {
                let hn = crate::pyurl::urlsplit(&format!("//{hh}")).hostname().unwrap_or_default();
                if !hn.eq_ignore_ascii_case(host.trim_matches(['[', ']'])) {
                    why = format!("the Host header ({hh}) does not match the request ({host})");
                }
            }
        }
        let ip = if why.is_empty() {
            match self.resolve_target(&host, port).await { Ok(ip) => Some(ip), Err(e) => { why = e; None } }
        } else { None };
        if !why.is_empty() {
            self.note(format!("deny {host}:{port}"));
            let _ = c.write_all(format!("HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n{why}\n").as_bytes()).await;
            let _ = c.shutdown().await;
            return;
        }
        self.note(format!("allow {host}:{port}"));
        let Ok(Ok(mut up)) = tokio::time::timeout(Duration::from_secs(20), tokio::net::TcpStream::connect(SocketAddr::new(ip.unwrap(), port))).await else {
            let _ = c.shutdown().await;
            return;
        };
        if method == "CONNECT" {
            if c.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await.is_err() {
                return;
            }
        } else {
            let kept: Vec<&str> = header_lines.into_iter().filter(|l| {
                let k = l.split(':').next().unwrap_or("").trim().to_lowercase();
                k != "connection" && k != "proxy-connection" && k != "keep-alive"
            }).collect();
            let mut out = format!("{first}\r\n");
            for l in kept {
                out += &format!("{l}\r\n");
            }
            out += "Connection: close\r\n\r\n";
            let out: Vec<u8> = out.chars().map(|ch| ch as u8).collect();
            if up.write_all(&out).await.is_err() {
                return;
            }
        }
        if !rest.is_empty() && up.write_all(rest).await.is_err() {
            return;
        }
        // P3-21: cap proxy tunnel lifetime so abandoned connections cannot leak tasks forever
        let _ = tokio::time::timeout(Duration::from_secs(600), tokio::io::copy_bidirectional(&mut c, &mut up)).await;
    }

    /// Listen on <folder>/proxy.sock (Unix only: the bwrap backend) and write the forwarder next to it.
    #[cfg(unix)]
    pub async fn start(self: &Arc<Self>) -> std::io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(&self.folder)?;
        let _ = std::fs::set_permissions(&self.folder, std::fs::Permissions::from_mode(0o700));
        std::fs::write(self.folder.join("fwd.py"), forwarder())?;
        let sock = self.folder.join("proxy.sock");
        let _ = std::fs::remove_file(&sock);
        let l = tokio::net::UnixListener::bind(&sock)?;
        let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
        let me = self.clone();
        // P3-21: bound concurrent proxy connections with a 128-permit semaphore
        let sem = Arc::new(tokio::sync::Semaphore::new(128));
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                let Ok(permit) = sem.clone().acquire_owned().await else { break };
                let me = me.clone();
                tokio::spawn(async move {
                    let _permit = permit;
                    me.handle(s).await;
                });
            }
        });
        Ok(())
    }
}

type Slots = (Option<Arc<AllowlistProxy>>, Option<Arc<AllowlistProxy>>);

fn slots() -> &'static Mutex<Slots> {
    static P: OnceLock<Mutex<Slots>> = OnceLock::new();
    P.get_or_init(|| Mutex::new((None, None)))
}

fn ensure_guard() -> &'static tokio::sync::Mutex<()> {
    static G: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    G.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// The folder of the proxy for this network state, when it is running (the sandbox mounts it).
pub fn running(web: bool) -> Option<PathBuf> {
    let g = slots().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    (if web { &g.1 } else { &g.0 }).as_ref().map(|p| p.folder.clone())
}

/// Start the process's proxy for this network state on first use; None while its domain list is empty (Web off with
/// no proxy_domains = no network at all) or where Unix sockets are not available.
pub async fn ensure(s: &crate::config::Settings, web: bool) -> Option<PathBuf> {
    let domains = if web { &s.sandbox.web_domains } else { &s.sandbox.proxy_domains };
    if domains.is_empty() {
        return None;
    }
    if let Some(f) = running(web) {
        return Some(f);
    }
    // P3-21: serialize first-start to prevent concurrent callers from unlinking each other's proxy.sock
    let _init = ensure_guard().lock().await;
    if let Some(f) = running(web) {
        return Some(f);
    }
    let px = Arc::new(AllowlistProxy::new(std::path::Path::new(&s.paths.data_dir).join(if web { "netproxy-web" } else { "netproxy" }), domains));
    #[cfg(unix)]
    {
        px.start().await.ok()?;
        let mut g = slots().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let slot = if web { &mut g.1 } else { &mut g.0 };
        if slot.is_none() {
            *slot = Some(px);
        }
        slot.as_ref().map(|p| p.folder.clone())
    }
    #[cfg(not(unix))]
    {
        let _ = px;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn allowlist_and_forwarder_match_python() {
        let g: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2c.json")).unwrap();
        for c in g["host_allowed"].as_array().unwrap() {
            let d: Vec<String> = c["domains"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
            assert_eq!(host_allowed(c["host"].as_str().unwrap(), &d), c["out"].as_bool().unwrap(), "{c}");
        }
        assert_eq!(forwarder(), g["forwarder"].as_str().unwrap());
    }

    /// CC2-17-95: `*.example.com` covers subdomains only; `host:port`, `[::1]` and `[::1]:443` entries.
    #[test]
    fn wildcard_and_port_entries() {
        let d = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let w = d(&["*.example.com"]);
        assert!(host_allowed("api.example.com", &w) && host_allowed("a.b.example.com", &w));
        assert!(!host_allowed("example.com", &w) && !host_allowed("badexample.com", &w));
        assert!(host_allowed("example.com", &d(&["*.example.com", "example.com"])));
        let p = d(&["localhost:8080", "[::1]:443", "[fe80::1]", "10.0.0.5"]);
        assert!(host_port_allowed("localhost", 8080, &p, &[80, 443]));
        assert!(!host_port_allowed("localhost", 443, &p, &[80, 443]), "a ported entry allows only its port");
        assert!(host_port_allowed("[::1]", 443, &p, &[80, 443]) && !host_port_allowed("::1", 80, &p, &[80, 443]));
        assert!(host_port_allowed("fe80::1", 443, &p, &[80, 443]) && !host_port_allowed("fe80::1", 22, &p, &[80, 443]));
        assert!(host_port_allowed("10.0.0.5", 80, &p, &[80, 443]));
        assert!(!host_allowed("localhost", &p), "with no port known a ported entry does not match");
        assert_eq!(split_entry("::1"), ("::1".to_string(), None));
        assert_eq!(split_entry("[::1]:443"), ("::1".to_string(), Some(443)));
        assert_eq!(split_entry("Host.Org:81"), ("host.org".to_string(), Some(81)));
    }

    async fn upstream() -> (u16, Arc<Mutex<Vec<String>>>) {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(vec![]));
        let s2 = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut b = vec![0u8; 4096];
                let n = s.read(&mut b).await.unwrap_or(0);
                s2.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(String::from_utf8_lossy(&b[..n]).to_string());
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").await;
                let _ = s.shutdown().await;
            }
        });
        (port, seen)
    }

    async fn through(px: &AllowlistProxy, req: String) -> String {
        let (mut a, b) = tokio::io::duplex(65536);
        let h = async { px.handle(b).await };
        let c = async move {
            a.write_all(req.as_bytes()).await.unwrap();
            let mut out = vec![];
            let _ = tokio::time::timeout(Duration::from_secs(5), a.read_to_end(&mut out)).await;
            String::from_utf8_lossy(&out).to_string()
        };
        let (_, out) = tokio::join!(h, c);
        out
    }

    #[tokio::test]
    async fn proxy_allows_denies_and_checks_host() {
        let (port, seen) = upstream().await;
        let mut px = AllowlistProxy::new(std::env::temp_dir(), &["127.0.0.1".to_string()]);
        px.ports = vec![port];
        let ok = through(&px, format!("GET http://127.0.0.1:{port}/a HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: keep-alive\r\n\r\n")).await;
        assert!(ok.ends_with("ok"), "{ok}");
        let sent = seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner)[0].clone();
        assert!(sent.contains("Connection: close") && !sent.contains("keep-alive"), "{sent}");
        let fronted = through(&px, format!("GET http://127.0.0.1:{port}/a HTTP/1.1\r\nHost: evil.example\r\n\r\n")).await;
        assert!(fronted.starts_with("HTTP/1.1 403") && fronted.contains("does not match"), "P1: {fronted}");
        let off = through(&px, "CONNECT other.example:443 HTTP/1.1\r\n\r\n".into()).await;
        assert!(off.starts_with("HTTP/1.1 403") && off.contains("not on the sandbox network allowlist"), "{off}");
        // "*" never reaches loopback
        let mut star = AllowlistProxy::new(std::env::temp_dir(), &["*".to_string()]);
        star.ports = vec![port];
        let lo = through(&star, format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\n")).await;
        assert!(lo.contains("is a loopback address"), "{lo}");
        let tun = through(&px, format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\nGET / HTTP/1.1\r\n\r\n")).await;
        assert!(tun.starts_with("HTTP/1.1 200 Connection established") && tun.ends_with("ok"), "{tun}");
    }
}
