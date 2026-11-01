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

_METADATA_V6 = ipaddress.ip_address("fd20:ce::254")          # GCP metadata server over IPv6
_THIS_NET = ipaddress.ip_network("0.0.0.0/8")


def parse_ip(s: str):
    """ip_address of a host string (brackets and %zone dropped, IPv4-mapped IPv6 unwrapped), or None for a name."""
    s = (s or "").strip().strip("[]").split("%", 1)[0]
    try:
        a = ipaddress.ip_address(s)
    except ValueError:
        return None
    return a.ipv4_mapped if a.version == 6 and a.ipv4_mapped else a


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


def local_kind(ip: str) -> str:
    """"" when ip may be connected to, else what it is: loopback, link-local, unspecified or this machine's own address."""
    a = parse_ip(ip)
    if a is None:
        return ""
    if a.is_loopback:
        return "loopback"
    if a.is_link_local or a == _METADATA_V6:
        return "link-local (cloud metadata)"
    if a.is_unspecified or (a.version == 4 and a in _THIS_NET):
        return "unspecified"
    if is_own_address(a):
        return "this machine's own"
    return ""


def private_or_local(ip: str) -> bool:
    """web_fetch / check_page rule: private, loopback, link-local, reserved, multicast, unspecified, or this machine's own."""
    a = parse_ip(ip)
    if a is None:
        return False
    return bool(a.is_private or a.is_loopback or a.is_link_local or a.is_reserved or a.is_multicast or a.is_unspecified
                or getattr(a, "is_site_local", False) or local_kind(ip))


def resolve_ips(host: str, port: int = 443) -> List[str]:
    """Every address a host name resolves to ([] when it does not resolve); an IP literal is returned as it is."""
    if parse_ip(host) is not None:
        return [str(parse_ip(host))]
    try:
        return [i[4][0] for i in socket.getaddrinfo(host, port, 0, socket.SOCK_STREAM)]
    except OSError:
        return []


def only_local(host: str, port: int = 443) -> Optional[str]:
    """The address kind when host is, or resolves only to, local addresses (the proxy refuses it); None when it may go
    ahead (a name that does not resolve fails by itself)."""
    ips = resolve_ips(host, port)
    kinds = [local_kind(i) for i in ips]
    if ips and all(kinds):
        return kinds[0]
    return None


def any_private(host: str, port: int = 443) -> bool:
    """check_page rule: host is, or resolves to at least one, private or local address."""
    return any(private_or_local(i) for i in resolve_ips(host, port))
