"""Which addresses the sandbox's network and the browser must never reach. One module decides for netproxy.py (bash egress),
tools/page_probe.py (check_page) and tools/web.py (web_fetch). Standard library only: page_probe.py runs in the browser
venv and loads this file by path.

Claude Code sandbox proxy (CC2-22-80): after the allowlist check the name is resolved, and the connection is refused when
it resolves only to local addresses: loopback, link-local (169.254.169.254 is the cloud metadata server), unspecified, this
machine's own addresses (docker bridge gateways included). Private ranges such as 10.0.0.0/8 still connect there.
web_fetch and check_page are stricter (private ranges too): private_or_local()."""
from __future__ import annotations

import ipaddress
import socket
from typing import List, Optional, Set

_METADATA_V6_ADDRS = frozenset({
    ipaddress.ip_address("fd20:ce::254"),    # GCP metadata server over IPv6
    ipaddress.ip_address("fd00:ec2::254"),   # AWS IMDSv2 over IPv6
})
_THIS_NET = ipaddress.ip_network("0.0.0.0/8")
_CGNAT_NET = ipaddress.ip_network("100.64.0.0/10")
_V6_ULA = ipaddress.ip_network("fc00::/7")
_V6_LINK_LOCAL = ipaddress.ip_network("fe80::/10")
_V6_6TO4 = ipaddress.ip_network("2002::/16")
_V6_TEREDO = ipaddress.ip_network("2001::/32")
_V6_NAT64_WK = ipaddress.ip_network("64:ff9b::/96")
_V6_NAT64_LOCAL = ipaddress.ip_network("64:ff9b:1::/48")


def has_unsafe_url_authority(url: str) -> bool:
    """Reject backslashes or userinfo '@' in URL authority (P3-07/PY-03 authority confusion)."""
    if not url or "\\" in url:
        return True
    idx = url.find("://")
    if idx < 0:
        return False
    rest = url[idx + 3:]
    end = len(rest)
    for sep in ("/", "?", "#"):
        pos = rest.find(sep)
        if 0 <= pos < end:
            end = pos
    authority = rest[:end]
    return "@" in authority or "\\" in authority or any(c.isspace() for c in authority)


def parse_ip(s: str):
    """ip_address of a host string (brackets and %zone dropped, IPv4-mapped/6to4/NAT64 unwrapped), or None for a name."""
    s = (s or "").strip().strip("[]").split("%", 1)[0]
    try:
        a = ipaddress.ip_address(s)
    except ValueError:
        return None
    if a.version == 6 and a.ipv4_mapped:
        return a.ipv4_mapped
    return a


def _default_gateways() -> Set[str]:
    """Default-route gateways (Linux /proc/net/route). In a container this is the docker bridge gateway = the host."""
    out: Set[str] = set()
    try:
        with open("/proc/net/route", encoding="ascii") as f:
            next(f, None)
            for line in f:
                c = line.split()
                if len(c) > 2 and c[1] == "00000000" and c[2] != "00000000":
                    g = bytes.fromhex(c[2])[::-1]
                    out.add(".".join(str(b) for b in g))
    except (OSError, ValueError):
        pass
    return out


def _binds(ip: str, family: int) -> bool:
    try:
        s = socket.socket(family, socket.SOCK_STREAM)
    except OSError:
        return False
    try:
        s.bind((ip, 0))
        return True
    except OSError:
        return False
    finally:
        s.close()


def is_own_address(a) -> bool:
    """True when a is an address of one of this machine's interfaces (docker0 and compose bridges included): binding to
    it works only then. If the kernel lets us bind a documentation address too (ip_nonlocal_bind), the test says nothing
    and only the host name's own addresses count."""
    fam = socket.AF_INET6 if a.version == 6 else socket.AF_INET
    if str(a) in _default_gateways():
        return True
    probe = "2001:db8::1" if a.version == 6 else "192.0.2.1"
    if _binds(probe, fam):
        try:
            own = {i[4][0] for i in socket.getaddrinfo(socket.gethostname(), None)}
        except OSError:
            own = set()
        return str(a) in own
    return _binds(str(a), fam)


def _is_v6_transition_or_ula(a) -> bool:
    if a.version != 6:
        return False
    return (
        a in _V6_ULA
        or a in _V6_LINK_LOCAL
        or a in _V6_6TO4
        or a in _V6_TEREDO
        or a in _V6_NAT64_WK
        or a in _V6_NAT64_LOCAL
    )


def local_kind(ip: str) -> str:
    """Empty string when ip may be connected to, else what it is: loopback, link-local, unspecified, IPv6 ULA/transition, or own."""
    a = parse_ip(ip)
    if a is None:
        return ""
    if a.is_loopback:
        return "loopback"
    if a.is_link_local or a in _METADATA_V6_ADDRS or (a.version == 6 and a in _V6_LINK_LOCAL):
        return "link-local (cloud metadata)"
    if a.is_unspecified or (a.version == 4 and a in _THIS_NET):
        return "unspecified"
    if _is_v6_transition_or_ula(a):
        return "ipv6-private-or-transition"
    if is_own_address(a):
        return "this machine's own"
    return ""


def private_or_local(ip: str) -> bool:
    """web_fetch / check_page rule: private, loopback, link-local, ULA, transition, CGNAT, reserved, multicast, unspecified, or own."""
    a = parse_ip(ip)
    if a is None:
        return False
    if a.version == 4 and a in _CGNAT_NET:
        return True
    if _is_v6_transition_or_ula(a):
        return True
    return bool(a.is_private or a.is_loopback or a.is_link_local or a.is_reserved or a.is_multicast or a.is_unspecified
                or getattr(a, "is_site_local", False) or local_kind(ip))


def resolve_ips(host: str, port: int = 443) -> List[str]:
    """Every address a host name resolves to ([] when it does not resolve); an IP literal is returned as it is."""
    if not host or "\\" in host or any(c.isspace() for c in host):
        return []
    if parse_ip(host) is not None:
        return [str(parse_ip(host))]
    try:
        return [i[4][0] for i in socket.getaddrinfo(host, port, 0, socket.SOCK_STREAM)]
    except OSError:
        return []


def resolve_pinned(host: str, port: int = 443, *, allow_private: bool = False):
    """Resolve host to pinned (family, sockaddr) tuples; returns [] if any resolved IP is disallowed (PY-03)."""
    if not host or "\\" in host or any(c.isspace() for c in host):
        return []
    try:
        infos = socket.getaddrinfo(host, port, 0, socket.SOCK_STREAM)
    except OSError:
        return []
    if not infos:
        return []
    pinned = []
    for fam, _typ, _proto, _canon, sockaddr in infos:
        ip = sockaddr[0]
        if allow_private:
            if local_kind(ip):
                return []
        else:
            if private_or_local(ip):
                return []
        pinned.append((fam, sockaddr))
    return pinned


def only_local(host: str, port: int = 443) -> Optional[str]:
    """The address kind when host is, or resolves to ANY local address (the proxy refuses it); None when safe (PY-03)."""
    ips = resolve_ips(host, port)
    kinds = [local_kind(i) for i in ips]
    for k in kinds:
        if k:
            return k
    return None


def any_private(host: str, port: int = 443) -> bool:
    """check_page rule: host is, or resolves to at least one, private or local address. Fails closed on empty DNS (PY-03)."""
    ips = resolve_ips(host, port)
    if not ips:
        return True
    return any(private_or_local(i) for i in ips)
