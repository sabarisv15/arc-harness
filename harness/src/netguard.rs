//! Addresses the sandbox network, web_fetch and the browser must never reach (port of harness/netguard.py).
//!
//! local_kind (the sandbox proxy, Claude Code CC2-22-80): loopback, link-local (169.254.169.254 = cloud metadata),
//! unspecified, this machine's own addresses. private_or_local (web_fetch, check_page) is stricter.
//!
//! Change from Python (W18): private_or_local also refuses 100.64.0.0/10 (shared address space: carrier-grade NAT
//! and Tailscale's tailnet addresses) and the rest of 192.0.0.0/24, which Python's ipaddress does not count as private,
//! so web_fetch would open http://100.x.y.z/ on the user's tailnet (reproduced: check_url accepted 100.100.100.100).
//! The rule is now "globally reachable only" (IANA special-purpose address registries; OWASP SSRF prevention: allow
//! only public addresses).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

/// The IP of a host string (brackets and %zone dropped, IPv4-mapped IPv6 unwrapped), or None for a name.
pub fn parse_ip(s: &str) -> Option<IpAddr> {
    let s = s.trim().trim_matches(['[', ']']);
    let s = s.split('%').next().unwrap_or("");
    let a: IpAddr = s.parse().ok()?;
    Some(match a {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() { Some(v4) => IpAddr::V4(v4), None => IpAddr::V6(v6) },
        v4 => v4,
    })
}

fn v4_in(a: Ipv4Addr, net: [u8; 4], bits: u32) -> bool {
    let m = if bits == 0 { 0 } else { u32::MAX << (32 - bits) };
    (u32::from(a) & m) == (u32::from(Ipv4Addr::from(net)) & m)
}

fn v6_in(a: Ipv6Addr, net: &str, bits: u32) -> bool {
    let n: Ipv6Addr = net.parse().unwrap();
    let m = if bits == 0 { 0 } else { u128::MAX << (128 - bits) };
    (u128::from(a) & m) == (u128::from(n) & m)
}

const METADATA_V6: &str = "fd20:ce::254";

#[cfg(target_os = "linux")]
fn default_gateways() -> Vec<String> {
    let mut out = vec![];
    if let Ok(t) = std::fs::read_to_string("/proc/net/route") {
        for line in t.lines().skip(1) {
            let c: Vec<&str> = line.split_whitespace().collect();
            if c.len() > 2 && c[1] == "00000000" && c[2] != "00000000" {
                if let Ok(v) = u32::from_str_radix(c[2], 16) {
                    out.push(Ipv4Addr::from(v.swap_bytes()).to_string());
                }
            }
        }
    }
    out
}

#[cfg(not(target_os = "linux"))]
fn default_gateways() -> Vec<String> {
    vec![]
}

fn binds(ip: IpAddr) -> bool {
    std::net::TcpListener::bind(SocketAddr::new(ip, 0)).is_ok()
}

/// An address of one of this machine's interfaces (binding to it works only then).
pub fn is_own_address(a: IpAddr) -> bool {
    if default_gateways().contains(&a.to_string()) {
        return true;
    }
    let probe: IpAddr = if a.is_ipv6() { "2001:db8::1".parse().unwrap() } else { "192.0.2.1".parse().unwrap() };
    if binds(probe) {
        // the kernel binds any address (ip_nonlocal_bind): only the host name's own addresses count
        let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
        let own: Vec<IpAddr> = (host.as_str(), 0).to_socket_addrs().map(|i| i.map(|s| s.ip()).collect()).unwrap_or_default();
        return own.contains(&a);
    }
    binds(a)
}

/// "" when ip may be connected to, else what it is.
/// P3-20: shares IPv6 transition-prefix (NAT64, 6to4, Teredo, ULA, site-local) and CGNAT blocking with not_global().
pub fn local_kind(ip: &str) -> String {
    let Some(a) = parse_ip(ip) else { return String::new() };
    let k = match a {
        IpAddr::V4(v) if v.is_loopback() => "loopback",
        IpAddr::V6(v) if v.is_loopback() => "loopback",
        IpAddr::V4(v) if v4_in(v, [169, 254, 0, 0], 16) => "link-local (cloud metadata)",
        IpAddr::V6(v) if v6_in(v, "fe80::", 10) || v == METADATA_V6.parse::<Ipv6Addr>().unwrap() => "link-local (cloud metadata)",
        IpAddr::V4(v) if v.is_unspecified() || v4_in(v, [0, 0, 0, 0], 8) => "unspecified",
        IpAddr::V6(v) if v.is_unspecified() => "unspecified",
        IpAddr::V4(v) if v4_in(v, [100, 64, 0, 0], 10) => "shared address space (CGNAT/tailnet)",
        IpAddr::V6(v) if v6_in(v, "64:ff9b::", 96) || v6_in(v, "64:ff9b:1::", 48) => "NAT64 transition",
        IpAddr::V6(v) if v6_in(v, "2002::", 16) || v6_in(v, "2001::", 32) => "IPv6 transition (6to4/Teredo)",
        IpAddr::V6(v) if v6_in(v, "fc00::", 7) || v6_in(v, "fec0::", 10) => "unique/site-local IPv6",
        IpAddr::V6(v) if v6_in(v, "::", 96) || v6_in(v, "::ffff:0:0", 96) => "IPv4-embedded IPv6",
        _ if is_own_address(a) => "this machine's own",
        _ => "",
    };
    k.to_string()
}

/// Not globally reachable (Python's is_private / reserved / multicast / ... plus shared address space, W18).
fn not_global(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(v) => {
            const NETS: [([u8; 4], u32); 17] = [([0, 0, 0, 0], 8), ([10, 0, 0, 0], 8), ([100, 64, 0, 0], 10), ([127, 0, 0, 0], 8),
                ([169, 254, 0, 0], 16), ([172, 16, 0, 0], 12), ([192, 0, 0, 0], 24), ([192, 0, 2, 0], 24),
                ([192, 88, 99, 0], 24), ([192, 168, 0, 0], 16), ([198, 18, 0, 0], 15), ([198, 51, 100, 0], 24),
                ([203, 0, 113, 0], 24), ([224, 0, 0, 0], 4), ([240, 0, 0, 0], 4), ([255, 255, 255, 255], 32),
                ([192, 0, 0, 170], 31)];
            let globally_ok = [Ipv4Addr::new(192, 0, 0, 9), Ipv4Addr::new(192, 0, 0, 10)];
            !globally_ok.contains(&v) && NETS.iter().any(|(n, b)| v4_in(v, *n, *b))
        }
        IpAddr::V6(v) => {
            const NETS: [(&str, u32); 14] = [("::", 128), ("::1", 128), ("::ffff:0:0", 96), ("64:ff9b:1::", 48), ("100::", 64),
                ("2001::", 23), ("2001:db8::", 32), ("2002::", 16), ("3fff::", 20), ("fc00::", 7), ("fe80::", 10),
                ("fec0::", 10), ("ff00::", 8), ("::", 8)];
            // Python's is_reserved for IPv6 (RFC 4291 unassigned blocks)
            const RESERVED: [(&str, u32); 14] = [("::", 8), ("100::", 8), ("200::", 7), ("400::", 6), ("800::", 5),
                ("1000::", 4), ("4000::", 3), ("6000::", 3), ("8000::", 3), ("a000::", 3), ("c000::", 3), ("e000::", 4),
                ("f000::", 5), ("f800::", 6)];
            NETS.iter().any(|(n, b)| v6_in(v, n, *b)) || RESERVED.iter().any(|(n, b)| v6_in(v, n, *b)) || v6_in(v, "fe00::", 9)
        }
    }
}

/// web_fetch / check_page rule: anything not globally reachable, or this machine's own.
pub fn private_or_local(ip: &str) -> bool {
    let Some(a) = parse_ip(ip) else { return false };
    not_global(a) || !local_kind(ip).is_empty()
}

/// Every address a host resolves to ([] when it does not); an IP literal as it is.
pub fn resolve_ips(host: &str, port: u16) -> Vec<IpAddr> {
    if let Some(a) = parse_ip(host) {
        return vec![a];
    }
    (host, port).to_socket_addrs().map(|i| i.map(|s| s.ip()).collect()).unwrap_or_default()
}

pub fn only_local(host: &str, port: u16) -> Option<String> {
    let ips = resolve_ips(host, port);
    let kinds: Vec<String> = ips.iter().map(|i| local_kind(&i.to_string())).collect();
    if !ips.is_empty() && kinds.iter().all(|k| !k.is_empty()) { Some(kinds[0].clone()) } else { None }
}

pub fn any_private(host: &str, port: u16) -> bool {
    resolve_ips(host, port).iter().any(|i| private_or_local(&i.to_string()))
}

/// Check whether a URL resolves to a private, local, link-local, or cloud metadata address.
/// Returns Some(reason) if the URL should be refused, or None if it resolves only to public addresses.
pub fn url_private_or_local(url: &str) -> Option<String> {
    if url.contains('\\') {
        return Some("URL contains backslash".into());
    }
    let u = reqwest::Url::parse(url).ok()?;
    let host = u.host_str()?.trim_start_matches('[').trim_end_matches(']');
    let port = u.port_or_known_default().unwrap_or(443);
    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().ends_with(".localhost") {
        return Some(format!("{host} is a loopback host"));
    }
    if any_private(host, port) {
        return Some(format!("{host} resolves to a private or local address"));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn matches_python_except_shared_space() {
        let g: Value = serde_json::from_str(include_str!("../tests/fixtures/python_golden_phase2c.json")).unwrap();
        for c in g["guard"].as_array().unwrap() {
            let ip = c["ip"].as_str().unwrap();
            let want_kind = match ip {
                "100.64.0.1" => "shared address space (CGNAT/tailnet)",
                "fc00::1" | "fec0::1" => "unique/site-local IPv6",
                "224.0.0.1" | "255.255.255.255" if is_own_address(parse_ip(ip).unwrap()) => "this machine's own",
                _ => c["local_kind"].as_str().unwrap(),
            };
            assert_eq!(local_kind(ip), want_kind, "local_kind {ip}");
            let want = c["private_or_local"].as_bool().unwrap() || ip == "100.64.0.1"; // W18
            assert_eq!(private_or_local(ip), want, "private_or_local {ip}");
            assert_eq!(parse_ip(ip).map(|a| a.to_string()), c["parse"].as_str().map(String::from), "parse {ip}");
        }
        assert!(private_or_local("100.100.100.100") && !private_or_local("8.8.8.8") && !private_or_local("2606:4700::1111"));
    }

    #[test]
    fn p3_20_blocks_ipv6_transition_prefixes_and_private_urls() {
        // NAT64 (64:ff9b::/96), 6to4 (2002::/16), Teredo (2001:0000::/32)
        assert!(private_or_local("64:ff9b::7f00:1"));
        assert!(private_or_local("2002:7f00:0001::1"));
        assert!(private_or_local("2001::1234"));
        assert!(url_private_or_local("http://127.0.0.1:8080/mcp").is_some());
        assert!(url_private_or_local("http://169.254.169.254/latest/meta-data").is_some());
        assert!(url_private_or_local("http://sub.localhost/api").is_some());
    }
}
