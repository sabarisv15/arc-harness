//! 2026-11-28 M1: OAuth sign-in for remote MCP servers (Streamable HTTP and SSE). Written from:
//!  - Claude Code docs/reference/anthropic-raw/inv/raw/CC-20261125/mcp.md "Authenticate with remote MCP servers"
//!    (:1055-1258): 401 / 403 flags a server you have not signed in to; a stored token rejected with 401 is refreshed
//!    and the request retried once; with no refresh token the server is tried once without it; a configured
//!    `Authorization` header is never replaced by OAuth (:1074); `oauth.clientId` (pre-registered client, :1146-1190),
//!    `oauth.authServerMetadataUrl` (https only, :1212-1229), `oauth.scopes` and `offline_access` (:1233-1255); the
//!    v2-runtime rules (:359-360): a sign-in whose authorization response names an unexpected issuer fails, and
//!    credentials go only to a token endpoint on https or localhost / 127.0.0.1 / ::1; removing a server deletes its
//!    tokens and client registration (:245); configured headers except Authorization go with sign-in, refresh and
//!    revocation requests to the server's origin (:1365, CC2-10-89).
//!  - The MCP authorization spec (modelcontextprotocol.io/specification/2025-06-18/basic/authorization, and its
//!    2025-11-25 revision for the discovery order, PKCE check and scope selection): 401 + `WWW-Authenticate:
//!    Bearer resource_metadata=` (RFC 9728 §5.1), else the well-known protected resource metadata at the endpoint's
//!    path, then at the root; authorization server metadata (RFC 8414 §3.1, then OpenID discovery, path insertion
//!    first); a pre-registered client, else dynamic client registration (RFC 7591); PKCE S256 (RFC 7636) and refusing
//!    an authorization server whose metadata has no `code_challenge_methods_supported`; `state`; the `resource`
//!    parameter (RFC 8707) on authorization and token requests; scopes from the challenge, else the resource's
//!    `scopes_supported`; `Authorization: Bearer` on every request; 403 `insufficient_scope`.
//!  - RFC 8414 §3.3 (the metadata's `issuer` must be the issuer asked for), RFC 9207 (the `iss` response parameter),
//!    RFC 6749 §2.3.1 / §6 (client authentication, refresh), RFC 7009 (revocation), RFC 8252 §7.3 (a loopback
//!    redirect URI with an IP literal), FIPS 180-4 (SHA-256, for PKCE S256).
//!
//! No code was copied. Not done: Client ID Metadata Documents (they need an https-hosted client document), client
//! secrets for pre-registered clients (Claude Code keeps those in the keychain, not in the config), headersHelper.
//! Tokens are never logged or put in error texts; the files are readable by this Windows user only (protected DACL).

use crate::config::Settings;
use crate::mcp::ServerConfig;
use base64::Engine;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The callback route the harness serves on its own port (the redirect URI).
pub const CALLBACK_PATH: &str = "/mcp/oauth/callback";
/// A started sign-in is good for 10 minutes and one callback.
pub const FLOW_TTL: Duration = Duration::from_secs(600);
const META_CAP: usize = 1 << 20;
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);
/// a stored access token this close to its expiry is refreshed before use
const EXPIRY_SKEW_S: f64 = 60.0;

// ------------------------------------------------------------------ texts the UI and the model see

/// M4: the text a chat gets when a server needs sign-in (tool error, row error, note to the model).
pub fn needs_auth_text(server: &str) -> String {
    format!("{server} needs you to sign in: Settings > Connectors")
}

/// mcp.md:1257: a 403 insufficient_scope names the scope the server asks for.
pub fn needs_scope_text(server: &str, scope: &str) -> String {
    let sc = if scope.is_empty() { String::new() } else { format!(" (scope \"{scope}\")") };
    format!("{server} needs additional permissions{sc}: sign in again in Settings > Connectors")
}

/// An error made by needs_auth_text / needs_scope_text.
pub fn is_needs_auth(e: &str) -> bool {
    e.contains(" needs you to sign in: Settings > Connectors") || e.contains(" needs additional permissions")
}

// ------------------------------------------------------------------ SHA-256 (FIPS 180-4 §6.2), base64url, randomness

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 of `data` (FIPS 180-4: pad to 448 mod 512 bits plus the 64-bit length, 64 rounds per block).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[4 * i], block[4 * i + 1], block[4 * i + 2], block[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

pub fn b64url(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// 32 random bytes as base64url (43 characters): two v4 UUIDs from the OS generator (244 random bits). RFC 7636 §4.1
/// asks for a 32-octet random sequence for the verifier; the same is used for `state`.
fn random_token() -> String {
    let mut b = Vec::with_capacity(32);
    for _ in 0..2 {
        b.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    b64url(&b)
}

/// RFC 7636 §4.2: code_challenge = BASE64URL(SHA256(ASCII(code_verifier))).
pub fn pkce_challenge(verifier: &str) -> String {
    b64url(&sha256(verifier.as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn now_s() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

// ------------------------------------------------------------------ URLs

/// RFC 8707 §2 / MCP "Canonical Server URI": lowercase scheme and host, no fragment, no trailing slash on an empty path.
pub fn canonical(url: &str) -> String {
    let u = url.trim().split('#').next().unwrap_or("");
    let Some((scheme, rest)) = u.split_once("://") else { return u.to_string() };
    let cut = rest.find(['/', '?']).unwrap_or(rest.len());
    let (auth, tail) = rest.split_at(cut);
    let tail = if tail == "/" { "" } else { tail };
    format!("{}://{}{}", scheme.to_lowercase(), auth.to_lowercase(), tail)
}

/// scheme://authority of a URL (lowercase).
pub fn origin_of(url: &str) -> String {
    let c = canonical(url);
    let Some((scheme, rest)) = c.split_once("://") else { return c };
    let cut = rest.find(['/', '?']).unwrap_or(rest.len());
    format!("{scheme}://{}", &rest[..cut])
}

/// The path of a URL without query and without a trailing slash ("" for the root).
fn path_of(url: &str) -> String {
    let c = canonical(url);
    let rest = c.split_once("://").map(|x| x.1).unwrap_or("");
    let p = rest.find('/').map(|i| &rest[i..]).unwrap_or("");
    p.split('?').next().unwrap_or("").trim_end_matches('/').to_string()
}

/// RFC 9728 §3.1 and MCP 2025-11-25 "Protected Resource Metadata Discovery": at the endpoint's path, then the root.
pub fn prm_urls(server_url: &str) -> Vec<String> {
    let (o, p) = (origin_of(server_url), path_of(server_url));
    let mut v = vec![];
    if !p.is_empty() {
        v.push(format!("{o}/.well-known/oauth-protected-resource{p}"));
    }
    v.push(format!("{o}/.well-known/oauth-protected-resource"));
    v
}

/// MCP 2025-11-25 "Authorization Server Metadata Discovery" (RFC 8414 §3.1 and §5): with a path, OAuth path insertion,
/// OpenID path insertion, OpenID path appending; without, OAuth then OpenID.
pub fn as_urls(issuer: &str) -> Vec<String> {
    let (o, p) = (origin_of(issuer), path_of(issuer));
    if p.is_empty() {
        vec![format!("{o}/.well-known/oauth-authorization-server"), format!("{o}/.well-known/openid-configuration")]
    } else {
        vec![format!("{o}/.well-known/oauth-authorization-server{p}"), format!("{o}/.well-known/openid-configuration{p}"),
             format!("{o}{p}/.well-known/openid-configuration")]
    }
}

/// mcp.md:360 (credentials only to an https or loopback token endpoint) and MCP "Communication Security" (every
/// authorization server endpoint on https); the loopback exception lets a server on this computer sign in.
pub fn secure_endpoint(url: &str) -> bool {
    if url.contains('\\') {
        return false;
    }
    url.starts_with("https://") || (url.starts_with("http://") && crate::mcp_http::is_local(url))
}

/// SEC-9: permit loopback OAuth endpoints ONLY when the MCP server itself is loopback.
/// For remote MCP servers, require https:// and apply netguard::private_or_local() to block SSRF
/// against localhost, RFC-1918, link-local, and cloud metadata endpoints.
pub fn secure_endpoint_for_server(endpoint: &str, server_url: &str, label: &str) -> Result<(), String> {
    if endpoint.contains('\\') {
        return Err(format!("Refusing {label} with invalid URL syntax"));
    }
    let parsed = reqwest::Url::parse(endpoint).map_err(|e| format!("Invalid {label} URL: {e}"))?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(format!("Refusing {label} with embedded userinfo"));
    }
    let server_local = crate::mcp_http::is_local(server_url);
    if server_local {
        if !secure_endpoint(endpoint) {
            return Err(format!("Refusing to send credentials to non-https {label} {} (mcp.md:360)", origin_of(endpoint)));
        }
        return Ok(());
    }
    if parsed.scheme() != "https" {
        return Err(format!("Refusing non-https {label} {} for remote MCP server", origin_of(endpoint)));
    }
    if let Some(why) = crate::netguard::url_private_or_local(endpoint) {
        return Err(format!("Refusing {label} {} for remote MCP server: {why}", origin_of(endpoint)));
    }
    Ok(())
}

/// The protected resource a metadata document names may be the server URL itself or a path prefix of it on the same
/// origin (RFC 9728 §3.3 / §7.3; the MCP TypeScript SDK that Claude Code runs on, mcp.md:345, accepts the prefix form).
pub fn resource_ok(resource: &str, server_url: &str) -> bool {
    let (r, s) = (canonical(resource), canonical(server_url));
    if origin_of(&r) != origin_of(&s) {
        return false;
    }
    let (rp, sp) = (path_of(&r), path_of(&s));
    rp.is_empty() || sp == rp || sp.starts_with(&format!("{rp}/"))
}

/// RFC 8252 §7.3: the redirect URI is the harness's own loopback port with an IP literal (the callback route).
pub fn redirect_uri(s: &Settings) -> String {
    let host = match s.host.as_str() {
        "localhost" => "localhost".to_string(),
        "::1" => "[::1]".to_string(),
        _ => "127.0.0.1".to_string(),
    };
    format!("http://{host}:{}{CALLBACK_PATH}", s.port)
}

/// RFC 6750 §3 / RFC 9110 §11.6.1: the auth-params of the Bearer challenge in a WWW-Authenticate value (lowercase
/// names; quoted values unescaped). Empty when there is no Bearer challenge.
pub fn parse_challenge(h: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let low = h.to_lowercase();
    let start = if low.starts_with("bearer") { Some(6) } else { low.find(", bearer").map(|i| i + 8).or_else(|| low.find(" bearer ").map(|i| i + 7)) };
    let Some(mut i) = start else { return out };
    let b: Vec<char> = h.chars().collect();
    // char indices equal byte indices only for ASCII; the header is ASCII in practice, and a non-ASCII one parses short
    if h.len() != b.len() {
        return out;
    }
    loop {
        while i < b.len() && (b[i] == ' ' || b[i] == ',' || b[i] == '\t') {
            i += 1;
        }
        let ns = i;
        while i < b.len() && b[i] != '=' && b[i] != ',' && b[i] != ' ' {
            i += 1;
        }
        if i >= b.len() || b[i] != '=' {
            // a new scheme (`Basic ...`) or a bare token ends the Bearer parameters
            break;
        }
        let name: String = b[ns..i].iter().collect::<String>().to_lowercase();
        i += 1;
        let mut val = String::new();
        if i < b.len() && b[i] == '"' {
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' && i + 1 < b.len() {
                    i += 1;
                }
                val.push(b[i]);
                i += 1;
            }
            i += 1;
        } else {
            while i < b.len() && b[i] != ',' {
                val.push(b[i]);
                i += 1;
            }
            val = val.trim().to_string();
        }
        if !name.is_empty() {
            out.insert(name, val);
        }
        if i >= b.len() {
            break;
        }
    }
    out
}

/// A server that signs in with OAuth: remote, and no `Authorization` header of its own (mcp.md:1074).
pub fn oauth_capable(cfg: &ServerConfig) -> bool {
    (cfg.transport == "http" || cfg.transport == "sse") && !cfg.headers.keys().any(|k| k.eq_ignore_ascii_case("authorization"))
}

/// CC2-10-89: the configured headers except Authorization, for a request to the server's own origin.
fn origin_headers(server_url: &str, to: &str, headers: &BTreeMap<String, String>) -> Vec<(String, String)> {
    if origin_of(server_url) != origin_of(to) {
        return vec![];
    }
    headers.iter().filter(|(k, _)| !k.eq_ignore_ascii_case("authorization")).map(|(k, v)| (k.clone(), v.clone())).collect()
}

// ------------------------------------------------------------------ the token store

fn store_dir(s: &Settings) -> PathBuf {
    Path::new(&s.paths.data_dir).join("mcp_oauth")
}

/// One file per server endpoint (its canonical URL, hashed).
pub fn store_file(s: &Settings, url: &str) -> PathBuf {
    store_dir(s).join(format!("{}.json", hex(&sha256(canonical(url).as_bytes())[..16])))
}

/// The stored sign-in of an endpoint (client registration, tokens, needs_auth flag).
pub fn load(s: &Settings, url: &str) -> Option<Map<String, Value>> {
    let t = std::fs::read_to_string(store_file(s, url)).ok()?;
    let m = serde_json::from_str::<Value>(&t).ok()?.as_object().cloned()?;
    (m.get("server_url").and_then(Value::as_str) == Some(canonical(url).as_str())).then_some(m)
}

fn save(s: &Settings, url: &str, m: &Map<String, Value>) -> Result<(), String> {
    use std::io::Write;
    let d = store_dir(s);
    std::fs::create_dir_all(&d).map_err(|e| format!("could not create the sign-in folder: {e}"))?;
    tighten(&d, true);
    let mut m = m.clone();
    m.insert("server_url".into(), json!(canonical(url)));
    m.insert("updated_at".into(), json!(now_s()));
    let p = store_file(s, url);
    // P3-23: unique UUID temp file created with 0o600 permissions before writing secret token bytes
    let tmp = p.with_extension(format!("json.{}.tmp", uuid::Uuid::new_v4()));
    let payload = serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default();
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).map_err(|e| format!("could not save the sign-in: {e}"))?;
    if let Err(e) = f.write_all(payload.as_bytes()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("could not save the sign-in: {e}"));
    }
    drop(f);
    tighten(&tmp, false);
    if let Err(e) = std::fs::rename(&tmp, &p) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("could not save the sign-in: {e}"));
    }
    Ok(())
}

/// Keep a pre-registered client's secret with the endpoint's sign-in, not in the config file (mcp.md:1146-1190: Claude
/// Code takes `--client-secret` apart from the JSON config and keeps it in secure storage). An empty secret removes it.
pub fn set_client_secret(s: &Settings, url: &str, secret: &str) -> Result<(), String> {
    let mut m = load(s, url).unwrap_or_default();
    let secret = secret.trim();
    if secret.is_empty() {
        m.remove("client_secret");
    } else {
        m.insert("client_secret".into(), json!(secret));
    }
    // a new secret means a new client: old tokens and registrations go
    m.remove("tokens");
    m.remove("client");
    save(s, url, &m)
}

/// Delete an endpoint's tokens and client registration (mcp.md:245). True when there was a file.
pub fn forget(s: &Settings, url: &str) -> bool {
    std::fs::remove_file(store_file(s, url)).is_ok()
}

/// Flag (or clear) "needs sign-in" for an endpoint, so GET /mcp/servers shows it without an open chat.
pub fn mark_needs_auth(s: &Settings, url: &str, reason: Option<&str>) {
    let mut m = load(s, url).unwrap_or_default();
    let before = m.get("needs_auth") == Some(&Value::Bool(true));
    match reason {
        Some(r) => {
            m.insert("needs_auth".into(), json!(true));
            m.insert("needs_auth_reason".into(), json!(r));
        }
        None => {
            if !before {
                return;
            }
            m.insert("needs_auth".into(), json!(false));
            m.remove("needs_auth_reason");
        }
    }
    let _ = save(s, url, &m);
}

/// What GET /mcp/servers shows about an endpoint's sign-in (never a token).
pub fn status(s: &Settings, url: &str) -> Value {
    let m = load(s, url).unwrap_or_default();
    let tok = m.get("tokens").and_then(Value::as_object);
    json!({"signed_in": tok.is_some_and(|t| t.get("access_token").is_some()),
           "needs_auth": m.get("needs_auth") == Some(&Value::Bool(true)),
           "reason": m.get("needs_auth_reason").cloned().unwrap_or(Value::Null),
           "expires_at": tok.and_then(|t| t.get("expires_at")).cloned().unwrap_or(Value::Null),
           "scope": tok.and_then(|t| t.get("scope")).cloned().unwrap_or(Value::Null),
           "can_refresh": tok.is_some_and(|t| t.get("refresh_token").is_some()),
           "client": m.get("client").and_then(|c| c.get("source")).cloned().unwrap_or(Value::Null)})
}

/// Readable and writable by this Windows user only: a protected DACL with one ACE for the process user's SID
/// (inherited by files in the folder). Microsoft docs "Creating a Security Descriptor for a New Object" (InitializeAcl,
/// AddAccessAllowedAceEx, SetSecurityDescriptorDacl, SetFileSecurityW). Best effort: a failure leaves the inherited ACL.
#[cfg(windows)]
fn tighten(p: &Path, dir: bool) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::*;
    // GetCurrentProcessToken() is the pseudo-handle -4 (a header inline function, Windows 8+); TOKEN_QUERY is allowed
    let token = -4isize as windows_sys::Win32::Foundation::HANDLE;
    unsafe {
        let mut len = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
        if len == 0 {
            return;
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        if GetTokenInformation(token, TokenUser, buf.as_mut_ptr() as _, len, &mut len) == 0 {
            return;
        }
        let tu = &*(buf.as_ptr() as *const TOKEN_USER);
        let sid = tu.User.Sid;
        let acl_len = std::mem::size_of::<ACL>() as u32 + std::mem::size_of::<ACCESS_ALLOWED_ACE>() as u32 - 4 + GetLengthSid(sid);
        let mut acl_buf = vec![0u64; (acl_len as usize).div_ceil(8)];
        let acl = acl_buf.as_mut_ptr() as *mut ACL;
        if InitializeAcl(acl, acl_len, ACL_REVISION) == 0 {
            return;
        }
        let flags = if dir { OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE } else { 0 };
        if AddAccessAllowedAceEx(acl, ACL_REVISION, flags, 0x001F_01FF, sid) == 0 {
            return;
        }
        let mut sd: SECURITY_DESCRIPTOR = std::mem::zeroed();
        let psd = &mut sd as *mut SECURITY_DESCRIPTOR as PSECURITY_DESCRIPTOR;
        if InitializeSecurityDescriptor(psd, 1) == 0 || SetSecurityDescriptorDacl(psd, 1, acl, 0) == 0 {
            return;
        }
        let w: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
        SetFileSecurityW(w.as_ptr(), DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, psd);
    }
}

#[cfg(unix)]
fn tighten(p: &Path, dir: bool) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(if dir { 0o700 } else { 0o600 }));
}

#[cfg(not(any(windows, unix)))]
fn tighten(_: &Path, _: bool) {}

// ------------------------------------------------------------------ HTTP

async fn send(rb: reqwest::RequestBuilder, what: &str, url: &str) -> Result<(u16, reqwest::header::HeaderMap, Vec<u8>), String> {
    let r = tokio::time::timeout(HTTP_TIMEOUT, rb.send()).await.map_err(|_| format!("{what} at {} timed out", origin_of(url)))?
        .map_err(|e| format!("{what} at {} failed: {}", origin_of(url), e.without_url()))?;
    let st = r.status().as_u16();
    let h = r.headers().clone();
    let body = crate::mcp_http::read_capped(r, META_CAP).await?;
    Ok((st, h, body))
}

async fn get_json(s: &Settings, server_url: &str, url: &str, what: &str, extra: &[(String, String)]) -> Result<Option<Map<String, Value>>, String> {
    secure_endpoint_for_server(url, server_url, what)?;
    crate::mcp::reach_check(s, url, what)?;
    let mut rb = crate::mcp_http::client().get(url).header("Accept", "application/json");
    for (k, v) in extra {
        rb = rb.header(k, v);
    }
    let (st, _, body) = send(rb, what, url).await?;
    if st != 200 {
        return Ok(None);
    }
    Ok(serde_json::from_slice::<Value>(&body).ok().and_then(|v| v.as_object().cloned()))
}

/// The error and error_description of an OAuth error answer (RFC 6749 §5.2), redacted; never the body itself.
fn oauth_error(st: u16, body: &[u8]) -> String {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let e = v.get("error").and_then(Value::as_str).unwrap_or("");
    let d = v.get("error_description").and_then(Value::as_str).unwrap_or("");
    let t: String = format!("HTTP {st}{}{}", if e.is_empty() { String::new() } else { format!(" {e}") },
                            if d.is_empty() { String::new() } else { format!(": {d}") }).chars().take(300).collect();
    crate::gates::redact_tokens(&t).0
}

fn s_of<'a>(m: &'a Map<String, Value>, k: &str) -> &'a str {
    m.get(k).and_then(Value::as_str).unwrap_or("")
}

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

// ------------------------------------------------------------------ discovery

/// What discovery found for one server.
#[derive(Clone, Debug)]
struct Discovered {
    resource: String,
    issuer: String,
    meta: Map<String, Value>,
    scope: String,
}

/// An unauthenticated request to the server: its 401 / 403 challenge, if any (MCP: "MCP request without token").
async fn probe(cfg: &ServerConfig) -> HashMap<String, String> {
    let extra = origin_headers(&cfg.url, &cfg.url, &cfg.headers);
    let rb = if cfg.transport == "sse" {
        crate::mcp_http::client().get(&cfg.url).header("Accept", "text/event-stream")
    } else {
        let body = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": crate::mcp::PROTOCOL_VERSION,
            "capabilities": {}, "clientInfo": {"name": crate::mcp::CLIENT_NAME, "version": env!("CARGO_PKG_VERSION")}}});
        crate::mcp_http::client().post(&cfg.url).header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream").body(body.to_string())
    };
    let mut rb = rb;
    for (k, v) in &extra {
        rb = rb.header(k, v);
    }
    let Ok(Ok(r)) = tokio::time::timeout(HTTP_TIMEOUT, rb.send()).await else { return HashMap::new() };
    if !matches!(r.status().as_u16(), 401 | 403) {
        return HashMap::new();
    }
    r.headers().get("www-authenticate").and_then(|v| v.to_str().ok()).map(parse_challenge).unwrap_or_default()
}

/// The authorization server metadata of `issuer`, from the first well-known URL that answers; its `issuer` must be the
/// one asked for (RFC 8414 §3.3).
async fn fetch_as(s: &Settings, server_url: &str, issuer: &str) -> Result<Map<String, Value>, String> {
    for u in as_urls(issuer) {
        if let Some(m) = get_json(s, server_url, &u, "authorization server metadata", &[]).await? {
            let got = s_of(&m, "issuer");
            if canonical(got).trim_end_matches('/') != canonical(issuer).trim_end_matches('/') {
                return Err(format!("the authorization server metadata at {} names the issuer {:?}, not {:?}, so it was not used \
                                    (RFC 8414 §3.3)", origin_of(&u), got, issuer));
            }
            return Ok(m);
        }
    }
    Err(format!("no authorization server metadata found for {} (tried RFC 8414 and OpenID discovery)", origin_of(issuer)))
}

async fn discover(s: &Settings, cfg: &ServerConfig, challenge: &HashMap<String, String>) -> Result<Discovered, String> {
    let oauth = cfg.raw.get("oauth").cloned().unwrap_or(Value::Null);
    // RFC 9728: the challenge's resource_metadata first, then the well-known URLs
    let mut cands: Vec<String> = challenge.get("resource_metadata").filter(|u| u.starts_with("http")).cloned().into_iter().collect();
    cands.extend(prm_urls(&cfg.url));
    let mut prm: Option<Map<String, Value>> = None;
    for u in cands {
        let extra = origin_headers(&cfg.url, &u, &cfg.headers);
        if let Some(m) = get_json(s, &cfg.url, &u, "protected resource metadata", &extra).await? {
            if !str_list(m.get("authorization_servers")).is_empty() {
                prm = Some(m);
                break;
            }
        }
    }
    let mut resource = canonical(&cfg.url);
    if let Some(p) = &prm {
        let r = s_of(p, "resource");
        if !r.is_empty() {
            if !resource_ok(r, &cfg.url) {
                return Err(format!("the server's protected resource metadata names the resource {r:?}, which is not {} or a part of \
                                    it, so sign-in stopped (RFC 9728 §3.3)", origin_of(&cfg.url)));
            }
            resource = canonical(r);
        }
    }
    let pinned = oauth.get("authServerMetadataUrl").and_then(Value::as_str).filter(|u| !u.is_empty());
    let (issuer, meta) = if let Some(mu) = pinned {
        // mcp.md:1212-1229: the configured metadata URL replaces discovery; it must be https
        if !mu.starts_with("https://") {
            return Err("oauth.authServerMetadataUrl must use https:// (mcp.md:1229)".into());
        }
        let m = get_json(s, &cfg.url, mu, "authorization server metadata", &[]).await?
            .ok_or_else(|| format!("no authorization server metadata at {}", origin_of(mu)))?;
        (s_of(&m, "issuer").to_string(), m)
    } else if let Some(p) = &prm {
        // RFC 9728 §7.6: the client picks one of the listed authorization servers; the first is used
        let iss = str_list(p.get("authorization_servers")).remove(0);
        (iss.clone(), fetch_as(s, &cfg.url, &iss).await?)
    } else {
        // mcp.md:1212: no protected resource metadata -> RFC 8414 metadata on the server's own origin
        let iss = origin_of(&cfg.url);
        (iss.clone(), fetch_as(s, &cfg.url, &iss).await.map_err(|e| format!("the server publishes no protected resource metadata and {e}"))?)
    };
    for k in ["authorization_endpoint", "token_endpoint"] {
        let u = s_of(&meta, k);
        if u.is_empty() {
            return Err(format!("the authorization server metadata has no {k}"));
        }
        secure_endpoint_for_server(u, &cfg.url, k)?;
    }
    // MCP 2025-11-25 "Authorization Code Protection": no code_challenge_methods_supported = no PKCE -> refuse
    if !str_list(meta.get("code_challenge_methods_supported")).iter().any(|m| m == "S256") {
        return Err("the authorization server does not list PKCE S256 in code_challenge_methods_supported, so sign-in stopped \
                    (MCP authorization: clients must refuse without PKCE)".into());
    }
    // scope: oauth.scopes (mcp.md:1233-1251), the metadata URL's scopes_supported when one is pinned (:1215, 1253), the
    // challenge's scope, else the resource's scopes_supported (MCP 2025-11-25 "Scope Selection Strategy")
    let mut scope = oauth.get("scopes").and_then(Value::as_str).map(str::to_string)
        .or_else(|| pinned.map(|_| str_list(meta.get("scopes_supported")).join(" ")))
        .or_else(|| challenge.get("scope").cloned())
        .or_else(|| prm.as_ref().map(|p| str_list(p.get("scopes_supported")).join(" ")))
        .unwrap_or_default().trim().to_string();
    // mcp.md:1255: offline_access is added when the authorization server offers it, so the token can be refreshed
    if !scope.is_empty() && str_list(meta.get("scopes_supported")).iter().any(|x| x == "offline_access")
        && !scope.split_whitespace().any(|x| x == "offline_access") {
        scope.push_str(" offline_access");
    }
    Ok(Discovered { resource, issuer, meta, scope })
}

// ------------------------------------------------------------------ sign-in flows

struct Flow {
    server: String,
    url: String,
    verifier: String,
    redirect: String,
    created: Instant,
    found: Discovered,
    client: Map<String, Value>,
    headers: BTreeMap<String, String>,
}

fn flows() -> &'static Mutex<HashMap<String, Flow>> {
    static F: std::sync::OnceLock<Mutex<HashMap<String, Flow>>> = std::sync::OnceLock::new();
    F.get_or_init(|| Mutex::new(HashMap::new()))
}

/// RFC 7591 §3.1: register this app as a public client with the loopback redirect URI.
async fn register(s: &Settings, cfg: &ServerConfig, reg: &str, redirect: &str) -> Result<Map<String, Value>, String> {
    secure_endpoint_for_server(reg, &cfg.url, "registration endpoint")?;
    crate::mcp::reach_check(s, reg, "client registration")?;
    let body = json!({"client_name": "Arcnave", "redirect_uris": [redirect], "grant_types": ["authorization_code", "refresh_token"],
                      "response_types": ["code"], "token_endpoint_auth_method": "none"});
    let mut rb = crate::mcp_http::client().post(reg).header("Content-Type", "application/json").header("Accept", "application/json")
        .body(body.to_string());
    for (k, v) in origin_headers(&cfg.url, reg, &cfg.headers) {
        rb = rb.header(k, v);
    }
    let (st, _, b) = send(rb, "client registration", reg).await?;
    let v: Map<String, Value> = serde_json::from_slice::<Value>(&b).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if !(200..300).contains(&st) || s_of(&v, "client_id").is_empty() {
        return Err(format!("client registration failed: {}", oauth_error(st, &b)));
    }
    let secret = v.get("client_secret").and_then(Value::as_str).filter(|x| !x.is_empty());
    // RFC 7591 §2: an omitted token_endpoint_auth_method means client_secret_basic
    let method = v.get("token_endpoint_auth_method").and_then(Value::as_str).map(str::to_string)
        .unwrap_or_else(|| if secret.is_some() { "client_secret_basic".into() } else { "none".into() });
    let mut c = Map::new();
    c.insert("client_id".into(), json!(s_of(&v, "client_id")));
    if let Some(x) = secret {
        c.insert("client_secret".into(), json!(x));
    }
    c.insert("auth_method".into(), json!(method));
    c.insert("redirect_uri".into(), json!(redirect));
    c.insert("source".into(), json!("dcr"));
    Ok(c)
}

/// POST /mcp/servers/{name}/auth/start: discovery, the client, PKCE and state; returns the authorization URL for the
/// system browser.
pub async fn start(s: &Settings, cfg: &ServerConfig) -> Result<String, String> {
    if !(cfg.transport == "http" || cfg.transport == "sse") {
        return Err(format!("{} is a local (stdio) server; OAuth sign-in is for remote servers (MCP authorization: stdio takes \
                            credentials from the environment)", cfg.name));
    }
    if !oauth_capable(cfg) {
        return Err(format!("{} has an Authorization header configured, so it signs in with that header and not OAuth; remove the \
                            header to use sign-in (mcp.md:1074)", cfg.name));
    }
    crate::mcp::reach_check(s, &cfg.url, &cfg.name)?;
    let challenge = probe(cfg).await;
    let found = discover(s, cfg, &challenge).await?;
    let redirect = redirect_uri(s);
    let oauth = cfg.raw.get("oauth").cloned().unwrap_or(Value::Null);
    let stored = load(s, &cfg.url).unwrap_or_default();
    // MCP 2025-11-25 "Client Registration Approaches": a pre-registered client first, then dynamic registration
    let client = if let Some(id) = oauth.get("clientId").and_then(Value::as_str).filter(|x| !x.is_empty()) {
        let mut c = Map::new();
        c.insert("client_id".into(), json!(id));
        match stored.get("client_secret").and_then(Value::as_str).filter(|x| !x.is_empty()) {
            // RFC 6749 §2.3.1: a confidential client sends its secret with the token request
            Some(sec) => {
                c.insert("client_secret".into(), json!(sec));
                c.insert("auth_method".into(), json!("client_secret_post"));
            }
            None => { c.insert("auth_method".into(), json!("none")); }
        }
        c.insert("redirect_uri".into(), json!(redirect));
        c.insert("source".into(), json!("config"));
        c
    } else if let Some(c) = stored.get("client").and_then(Value::as_object)
        .filter(|c| s_of(c, "redirect_uri") == redirect && c.get("source") == Some(&json!("dcr")) && s_of(&stored, "issuer") == found.issuer) {
        c.clone()
    } else if let Some(reg) = found.meta.get("registration_endpoint").and_then(Value::as_str).filter(|x| !x.is_empty()) {
        let c = register(s, cfg, reg, &redirect).await?;
        // the registration is kept with the endpoint's other sign-in data (mcp.md:245 removes both together)
        let mut m = stored.clone();
        m.insert("client".into(), Value::Object(c.clone()));
        m.insert("issuer".into(), json!(found.issuer));
        if m.get("issuer") != stored.get("issuer") {
            m.remove("tokens");
        }
        save(s, &cfg.url, &m)?;
        c
    } else {
        return Err("Incompatible auth server: does not support dynamic client registration. Add the server with a pre-registered \
                    client: \"oauth\": {\"clientId\": \"...\"} (mcp.md:1146-1190)".into());
    };
    let verifier = random_token();
    let state = random_token();
    let mut q: Vec<(&str, String)> = vec![("response_type", "code".into()), ("client_id", s_of(&client, "client_id").to_string()),
        ("redirect_uri", redirect.clone()), ("code_challenge", pkce_challenge(&verifier)), ("code_challenge_method", "S256".into()),
        ("state", state.clone()), ("resource", found.resource.clone())];
    if !found.scope.is_empty() {
        q.push(("scope", found.scope.clone()));
    }
    // Google gives a refresh token only for offline access; without it the Gmail / Drive sign-in lasts about an hour
    // (developers.google.com/workspace/guides/configure-mcp-servers: "access_type=offline"; Google OAuth 2.0 for web
    // server apps: access_type=offline, prompt=consent to get the refresh token again)
    if crate::permrules::host_of(s_of(&found.meta, "authorization_endpoint")).as_deref() == Some("accounts.google.com") {
        q.push(("access_type", "offline".into()));
        q.push(("prompt", "consent".into()));
    }
    let pairs: Vec<(&str, &str)> = q.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let ep = s_of(&found.meta, "authorization_endpoint").to_string();
    let url = format!("{ep}{}{}", if ep.contains('?') { "&" } else { "?" }, crate::pyurl::urlencode(&pairs));
    let mut f = flows().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f.retain(|_, x| x.created.elapsed() < FLOW_TTL);
    // P3-23: bound pending OAuth flows map
    while f.len() >= 64 {
        if let Some(oldest) = f.iter().min_by_key(|(_, x)| x.created).map(|(k, _)| k.clone()) {
            f.remove(&oldest);
        } else {
            break;
        }
    }
    f.insert(state, Flow { server: cfg.name.clone(), url: cfg.url.clone(), verifier, redirect, created: Instant::now(), found, client,
                           headers: cfg.headers.clone() });
    Ok(url)
}

/// The token request (RFC 6749 §4.1.3 / §6) with the client's authentication (§2.3.1) and `resource` (RFC 8707).
async fn token_call(s: &Settings, server_url: &str, headers: &BTreeMap<String, String>, endpoint: &str, client: &Map<String, Value>,
                    mut form: Vec<(&str, String)>) -> Result<Map<String, Value>, String> {
    secure_endpoint_for_server(endpoint, server_url, "token endpoint")?;
    crate::mcp::reach_check(s, endpoint, "token endpoint")?;
    let (id, secret, method) = (s_of(client, "client_id"), s_of(client, "client_secret"), s_of(client, "auth_method"));
    let basic = method == "client_secret_basic" && !secret.is_empty();
    if !basic {
        form.push(("client_id", id.to_string()));
        if method == "client_secret_post" && !secret.is_empty() {
            form.push(("client_secret", secret.to_string()));
        }
    }
    let pairs: Vec<(&str, &str)> = form.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut rb = crate::mcp_http::client().post(endpoint).header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json").body(crate::pyurl::urlencode(&pairs));
    if basic {
        // RFC 6749 §2.3.1: the id and secret form-encoded, then Basic
        let enc = |x: &str| crate::pyurl::urlencode(&[("", x)])[1..].to_string();
        let cred = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", enc(id), enc(secret)));
        rb = rb.header("Authorization", format!("Basic {cred}"));
    }
    for (k, v) in origin_headers(server_url, endpoint, headers) {
        rb = rb.header(k, v);
    }
    let (st, _, b) = send(rb, "the token request", endpoint).await?;
    let v: Map<String, Value> = serde_json::from_slice::<Value>(&b).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if st != 200 || s_of(&v, "access_token").is_empty() {
        return Err(format!("the token endpoint refused: {}", oauth_error(st, &b)));
    }
    let tt = s_of(&v, "token_type");
    if !tt.is_empty() && !tt.eq_ignore_ascii_case("bearer") {
        return Err(format!("the token endpoint gave a {tt:?} token; only Bearer tokens are used (OAuth 2.1 §5.1.1)"));
    }
    Ok(v)
}

/// The tokens to store from a token answer; a refresh answer without a new refresh_token keeps the old one.
fn token_record(v: &Map<String, Value>, old_refresh: Option<&str>) -> Value {
    let mut t = Map::new();
    t.insert("access_token".into(), json!(s_of(v, "access_token")));
    if let Some(r) = v.get("refresh_token").and_then(Value::as_str).filter(|x| !x.is_empty()).or(old_refresh) {
        t.insert("refresh_token".into(), json!(r));
    }
    if let Some(e) = v.get("expires_in").and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).filter(|x| x.is_finite() && *x > 0.0) {
        t.insert("expires_at".into(), json!(now_s() + e));
    }
    if let Some(sc) = v.get("scope").and_then(Value::as_str) {
        t.insert("scope".into(), json!(sc));
    }
    Value::Object(t)
}

/// GET /mcp/oauth/callback: only a state this harness issued, once, within 10 minutes. Returns the server's name and URL.
pub async fn finish(s: &Settings, q: &HashMap<String, String>) -> Result<(String, String), String> {
    let state = q.get("state").cloned().unwrap_or_default();
    let flow = flows().lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&state)
        .ok_or("This sign-in link is unknown, already used or expired. Start the sign-in again from Settings > Connectors.")?;
    if flow.created.elapsed() > FLOW_TTL {
        return Err("This sign-in took longer than 10 minutes and expired. Start it again from Settings > Connectors.".into());
    }
    if let Some(e) = q.get("error") {
        let d = q.get("error_description").map(|d| format!(": {d}")).unwrap_or_default();
        return Err(format!("The service did not sign you in ({e}{d}).").chars().take(400).collect());
    }
    // mcp.md:359, RFC 9207 §2.4: an `iss` that is not the issuer fails; a server that promises `iss` must send it
    let promised = flow.found.meta.get("authorization_response_iss_parameter_supported") == Some(&Value::Bool(true));
    match q.get("iss") {
        Some(i) if canonical(i).trim_end_matches('/') != canonical(&flow.found.issuer).trim_end_matches('/') => {
            return Err("The sign-in answer names an unexpected issuer, so it was refused (mcp.md:359, RFC 9207).".into());
        }
        None if promised => return Err("The sign-in answer has no issuer (iss), which this service promised, so it was refused (RFC 9207).".into()),
        _ => {}
    }
    let code = q.get("code").cloned().filter(|c| !c.is_empty()).ok_or("The sign-in answer has no authorization code.")?;
    let ep = s_of(&flow.found.meta, "token_endpoint").to_string();
    let v = token_call(s, &flow.url, &flow.headers, &ep, &flow.client, vec![("grant_type", "authorization_code".into()), ("code", code),
        ("redirect_uri", flow.redirect.clone()), ("code_verifier", flow.verifier.clone()), ("resource", flow.found.resource.clone())]).await?;
    let mut m = load(s, &flow.url).unwrap_or_default();
    m.insert("server".into(), json!(flow.server));
    m.insert("issuer".into(), json!(flow.found.issuer));
    m.insert("resource".into(), json!(flow.found.resource));
    let keep = ["token_endpoint", "authorization_endpoint", "revocation_endpoint", "registration_endpoint", "issuer"];
    let am: Map<String, Value> = flow.found.meta.iter().filter(|(k, _)| keep.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    m.insert("as".into(), Value::Object(am));
    m.insert("client".into(), Value::Object(flow.client.clone()));
    m.insert("tokens".into(), token_record(&v, None));
    m.insert("needs_auth".into(), json!(false));
    m.remove("needs_auth_reason");
    save(s, &flow.url, &m)?;
    Ok((flow.server, flow.url))
}

fn refresh_lock(key: &str) -> Arc<tokio::sync::Mutex<()>> {
    static L: std::sync::OnceLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = std::sync::OnceLock::new();
    let mut map = L.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // P3-23: prune idle refresh locks when map grows large
    if map.len() > 256 {
        map.retain(|_, v| Arc::strong_count(v) > 1);
    }
    map.entry(key.to_string()).or_default().clone()
}

/// RFC 6749 §6: a new access token from the stored refresh token. `seen` = the access token that was rejected: when
/// another chat already refreshed, its new token is returned without a second refresh (refresh tokens may rotate). A
/// refresh token the service rejects is deleted and the server flagged "needs sign-in" (mcp.md:1085).
pub async fn refresh(s: &Settings, url: &str, headers: &BTreeMap<String, String>, seen: Option<&str>) -> Result<String, String> {
    let lock = refresh_lock(&canonical(url));
    let _g = lock.lock().await;
    let mut m = load(s, url).ok_or("not signed in")?;
    let tok = m.get("tokens").and_then(Value::as_object).cloned().unwrap_or_default();
    let access = s_of(&tok, "access_token").to_string();
    if !access.is_empty() && seen.is_some_and(|x| x != access) && !expired(&tok) {
        return Ok(access);
    }
    let rt = s_of(&tok, "refresh_token").to_string();
    if rt.is_empty() {
        return Err("no refresh token".into());
    }
    let ep = m.get("as").and_then(|a| a.get("token_endpoint")).and_then(Value::as_str).unwrap_or("").to_string();
    let client = m.get("client").and_then(Value::as_object).cloned().unwrap_or_default();
    let resource = s_of(&m, "resource").to_string();
    let mut form = vec![("grant_type", "refresh_token".to_string()), ("refresh_token", rt.clone())];
    if !resource.is_empty() {
        form.push(("resource", resource));
    }
    match token_call(s, url, headers, &ep, &client, form).await {
        Ok(v) => {
            let rec = token_record(&v, Some(&rt));
            let a = rec["access_token"].as_str().unwrap_or("").to_string();
            m.insert("tokens".into(), rec);
            m.insert("needs_auth".into(), json!(false));
            m.remove("needs_auth_reason");
            save(s, url, &m)?;
            Ok(a)
        }
        Err(e) => {
            if e.contains("HTTP 400") || e.contains("HTTP 401") {
                m.remove("tokens");
                m.insert("needs_auth".into(), json!(true));
                m.insert("needs_auth_reason".into(), json!("the service rejected the stored refresh token"));
                let _ = save(s, url, &m);
            }
            Err(e)
        }
    }
}

fn expired(tok: &Map<String, Value>) -> bool {
    tok.get("expires_at").and_then(Value::as_f64).is_some_and(|t| now_s() >= t - EXPIRY_SKEW_S)
}

/// The access token to send to a server: the stored one, refreshed first when it is about to expire. None when not
/// signed in (or the refresh failed). Second value: a refresh token is stored.
pub async fn access_token(s: &Settings, url: &str, headers: &BTreeMap<String, String>) -> Option<(String, bool)> {
    let m = load(s, url)?;
    let tok = m.get("tokens").and_then(Value::as_object)?.clone();
    let a = s_of(&tok, "access_token").to_string();
    let has_refresh = !s_of(&tok, "refresh_token").is_empty();
    if a.is_empty() {
        return None;
    }
    if expired(&tok) {
        if !has_refresh {
            return Some((a, false));
        }
        return refresh(s, url, headers, Some(&a)).await.ok().map(|t| (t, true));
    }
    Some((a, has_refresh))
}

/// Drop the stored tokens of an endpoint (a rejected token with no refresh token, mcp.md:1083); the client stays.
pub fn drop_tokens(s: &Settings, url: &str) {
    if let Some(mut m) = load(s, url) {
        if m.remove("tokens").is_some() {
            let _ = save(s, url, &m);
        }
    }
}

/// POST /mcp/servers/{name}/logout: revoke where the service supports RFC 7009, then delete the tokens and the client
/// registration (mcp.md:245, `claude mcp logout`).
pub async fn logout(s: &Settings, url: &str, headers: &BTreeMap<String, String>) -> Value {
    let Some(m) = load(s, url) else { return json!({"ok": true, "had_sign_in": false, "revoked": 0}) };
    let tok = m.get("tokens").and_then(Value::as_object).cloned().unwrap_or_default();
    let client = m.get("client").and_then(Value::as_object).cloned().unwrap_or_default();
    let ep = m.get("as").and_then(|a| a.get("revocation_endpoint")).and_then(Value::as_str).unwrap_or("").to_string();
    let (mut revoked, mut errors) = (0, vec![]);
    if !ep.is_empty() {
        for (k, hint) in [("refresh_token", "refresh_token"), ("access_token", "access_token")] {
            let t = s_of(&tok, k);
            if t.is_empty() {
                continue;
            }
            // RFC 7009 §2.1: token + token_type_hint, with the client's authentication; 200 = revoked or unknown
            let form = vec![("token", t.to_string()), ("token_type_hint", hint.to_string())];
            match revoke_call(s, url, headers, &ep, &client, form).await {
                Ok(()) => revoked += 1,
                Err(e) => errors.push(e),
            }
        }
    }
    forget(s, url);
    json!({"ok": true, "had_sign_in": true, "revoked": revoked, "revocation": if ep.is_empty() { "not offered by the service" } else { "supported" },
           "errors": errors})
}

async fn revoke_call(s: &Settings, server_url: &str, headers: &BTreeMap<String, String>, ep: &str, client: &Map<String, Value>,
                     mut form: Vec<(&str, String)>) -> Result<(), String> {
    if !secure_endpoint(ep) {
        return Err(format!("Refusing to send credentials to non-https revocation endpoint {} (mcp.md:360)", origin_of(ep)));
    }
    crate::mcp::reach_check(s, ep, "revocation endpoint")?;
    let (id, secret, method) = (s_of(client, "client_id"), s_of(client, "client_secret"), s_of(client, "auth_method"));
    let basic = method == "client_secret_basic" && !secret.is_empty();
    if !basic {
        form.push(("client_id", id.to_string()));
        if method == "client_secret_post" && !secret.is_empty() {
            form.push(("client_secret", secret.to_string()));
        }
    }
    let pairs: Vec<(&str, &str)> = form.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut rb = crate::mcp_http::client().post(ep).header("Content-Type", "application/x-www-form-urlencoded").body(crate::pyurl::urlencode(&pairs));
    if basic {
        let enc = |x: &str| crate::pyurl::urlencode(&[("", x)])[1..].to_string();
        rb = rb.header("Authorization", format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", enc(id), enc(secret)))));
    }
    for (k, v) in origin_headers(server_url, ep, headers) {
        rb = rb.header(k, v);
    }
    let (st, _, b) = send(rb, "revocation", ep).await?;
    if st == 200 { Ok(()) } else { Err(format!("revocation refused: {}", oauth_error(st, &b))) }
}

/// The small page the browser shows after the callback (nothing from the request is echoed but escaped text).
pub fn callback_page(ok: bool, text: &str) -> String {
    let title = if ok { "Signed in" } else { "Sign-in failed" };
    let body = html_escape::encode_text(text);
    format!("<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>body{{font-family:Inter,system-ui,\
             sans-serif;margin:15vh auto;max-width:32rem;padding:0 1rem;color:#1f2d24;background:#fff}}h1{{font-size:1.4rem}}\
             </style></head><body><h1>{title}</h1><p>{body}</p></body></html>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_and_pkce_vectors() {
        // FIPS 180-4 examples (NIST CSRC "SHA-256" example values)
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
                   "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        assert_eq!(hex(&sha256(&vec![b'a'; 1000])), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
        // RFC 7636 Appendix B
        assert_eq!(pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        let (a, b) = (random_token(), random_token());
        assert!(a.len() == 43 && a != b && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn urls_challenges_and_endpoints() {
        assert_eq!(canonical("HTTPS://Mcp.Example.com/"), "https://mcp.example.com");
        assert_eq!(canonical("https://mcp.example.com/mcp#x"), "https://mcp.example.com/mcp");
        assert_eq!(prm_urls("https://example.com/public/mcp"), ["https://example.com/.well-known/oauth-protected-resource/public/mcp",
                                                                 "https://example.com/.well-known/oauth-protected-resource"]);
        assert_eq!(prm_urls("https://mcp.stripe.com"), ["https://mcp.stripe.com/.well-known/oauth-protected-resource"]);
        assert_eq!(as_urls("https://auth.example.com/tenant1"), ["https://auth.example.com/.well-known/oauth-authorization-server/tenant1",
            "https://auth.example.com/.well-known/openid-configuration/tenant1", "https://auth.example.com/tenant1/.well-known/openid-configuration"]);
        assert_eq!(as_urls("https://auth.example.com"), ["https://auth.example.com/.well-known/oauth-authorization-server",
                                                         "https://auth.example.com/.well-known/openid-configuration"]);
        let c = parse_challenge(r#"Bearer resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource", scope="files:read""#);
        assert_eq!((c["resource_metadata"].as_str(), c["scope"].as_str()), ("https://mcp.example.com/.well-known/oauth-protected-resource", "files:read"));
        let c = parse_challenge(r#"Basic realm="x", Bearer error="insufficient_scope", scope="a b""#);
        assert_eq!((c["error"].as_str(), c["scope"].as_str()), ("insufficient_scope", "a b"));
        assert!(parse_challenge("Basic realm=x").is_empty());
        assert!(secure_endpoint("https://a.b/token") && secure_endpoint("http://127.0.0.1:9/t") && secure_endpoint("http://localhost/t"));
        assert!(!secure_endpoint("http://192.168.1.4/token") && !secure_endpoint("http://localhost.evil.com/t"));
        assert!(resource_ok("https://mcp.example.com", "https://mcp.example.com/mcp"));
        assert!(resource_ok("https://mcp.example.com/mcp", "https://MCP.example.com/mcp"));
        assert!(!resource_ok("https://mcp.example.com/other", "https://mcp.example.com/mcp"));
        assert!(!resource_ok("https://evil.example.com", "https://mcp.example.com/mcp"));
        assert!(!resource_ok("https://mcp.example.com/m", "https://mcp.example.com/mcp"));
    }

    #[test]
    fn store_is_per_endpoint_and_private() {
        let mut s = Settings::default();
        let d = std::env::temp_dir().join(format!("arc-oauth-{}", uuid::Uuid::new_v4().simple()));
        s.paths.data_dir = d.display().to_string();
        let u = "https://mcp.example.com/mcp";
        assert!(load(&s, u).is_none());
        let mut m = Map::new();
        m.insert("tokens".into(), json!({"access_token": "secret-a", "refresh_token": "secret-r"}));
        save(&s, u, &m).unwrap();
        assert_eq!(load(&s, "HTTPS://mcp.example.com/mcp").unwrap()["tokens"]["access_token"], "secret-a");
        assert!(load(&s, "https://mcp.example.com/other").is_none());
        let st = status(&s, u);
        assert_eq!((st["signed_in"].clone(), st["can_refresh"].clone()), (json!(true), json!(true)));
        assert!(!st.to_string().contains("secret"), "the status never shows a token: {st}");
        mark_needs_auth(&s, u, Some("x"));
        assert_eq!(status(&s, u)["needs_auth"], true);
        mark_needs_auth(&s, u, None);
        assert_eq!(status(&s, u)["needs_auth"], false);
        drop_tokens(&s, u);
        assert_eq!(status(&s, u)["signed_in"], false);
        assert!(forget(&s, u) && load(&s, u).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn sec_9_remote_server_cannot_use_loopback_or_private_oauth_endpoints() {
        assert!(secure_endpoint_for_server("https://169.254.169.254/token", "https://mcp.example.com/mcp", "token_endpoint").is_err());
        assert!(secure_endpoint_for_server("http://127.0.0.1:8080/token", "https://mcp.example.com/mcp", "token_endpoint").is_err());
        assert!(secure_endpoint_for_server("http://127.0.0.1:8080/token", "http://127.0.0.1:9000/mcp", "token_endpoint").is_ok());
        assert!(secure_endpoint_for_server("https://auth.example.com/token", "https://mcp.example.com/mcp", "token_endpoint").is_ok());
    }
}
