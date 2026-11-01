"""Allowlist network for the sandbox, after Anthropic's sandbox-runtime (Claude Code's sandbox on Linux): the bwrap
sandbox keeps no network of its own (--unshare-net); this HTTP/HTTPS proxy runs in the harness process on a Unix
socket, the socket's folder is mounted into the sandbox, and a small forwarder inside turns it into 127.0.0.1:3128
(HTTP_PROXY / HTTPS_PROXY). Default deny: only the allowed domains (and their subdomains) on ports 80/443 get through;
everything else gets 403. sandbox-runtime bridges with socat; here the bridge is FORWARDER (python3 is in every sandbox).
Two instances, both with the allowlist check and then the address check (netguard.py, Claude Code CC2-22-80):
  Web off: settings.sandbox.proxy_domains (empty = no network at all);
  Web on : settings.sandbox.web_domains (default "*" = every public host). A name that resolves only to loopback,
           link-local (169.254.169.254 cloud metadata), unspecified or this machine's own addresses is refused even
           under "*", so the sandbox cannot reach vLLM, the harness API or the VM's credentials. Private ranges such as
           10.0.0.0/8 still connect. The connection goes to the address that passed the check (no second lookup)."""
from __future__ import annotations

import asyncio
import socket
import threading
from pathlib import Path
from typing import List, Optional, Tuple
from urllib.parse import urlsplit

from . import netguard
from .config import settings

PORT = 3128
SANDBOX_DIR = "/run/arcnave-proxy"          # where the socket folder appears inside the sandbox
READY = "/tmp/.arcnave_proxy_ready"

# runs inside the sandbox: 127.0.0.1:3128 -> the proxy's Unix socket
FORWARDER = r'''import os, socket, threading
srv = socket.socket(); srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv.bind(("127.0.0.1", %d)); srv.listen(64); open("%s", "w").close()
def pipe(a, b):
    try:
        while True:
            d = a.recv(65536)
            if not d: break
            b.sendall(d)
    except OSError: pass
    for s in (a, b):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
while True:
    c, _ = srv.accept()
    u = socket.socket(socket.AF_UNIX); u.connect("%s/proxy.sock")
    threading.Thread(target=pipe, args=(c, u), daemon=True).start()
    threading.Thread(target=pipe, args=(u, c), daemon=True).start()
''' % (PORT, READY, SANDBOX_DIR)


def host_allowed(host: str, domains: List[str]) -> bool:
    host = (host or "").lower().rstrip(".")
    return "*" in domains or any(host == d or host.endswith("." + d) for d in domains)


class AllowlistProxy:
    def __init__(self, folder: Path, domains: List[str]):
        self.folder, self.domains = folder, [d.lower() for d in domains]
        self.sock = folder / "proxy.sock"
        self.log: List[str] = []                   # "allow host:port" / "deny host:port", newest last (capped)

    def start(self) -> None:
        self.folder.mkdir(parents=True, exist_ok=True)
        (self.folder / "fwd.py").write_text(FORWARDER, encoding="utf-8")
        if self.sock.exists():
            self.sock.unlink()
        ready = threading.Event()

        def serve():
            loop = asyncio.new_event_loop()
            asyncio.set_event_loop(loop)
            loop.run_until_complete(asyncio.start_unix_server(self._handle, path=str(self.sock), limit=65536))
            ready.set()
            loop.run_forever()
        threading.Thread(target=serve, name="arcnave-netproxy", daemon=True).start()
        ready.wait(10)

    def _note(self, s: str) -> None:
        self.log.append(s)
        del self.log[:-200]

    async def resolve_target(self, host: str, port: int) -> Tuple[str, str]:
        """(address to connect to, "") when the request may go on, else ("", why not). Claude Code CC2-22-80: the name is
        resolved after the allowlist check and refused when it resolves only to local addresses; the connection then goes
        to an address that passed. A host named in the list itself (an IP such as 127.0.0.1, or localhost) is the owner's
        explicit override; "*" and domain suffixes never are."""
        h = host.strip("[]")
        if h.lower() in self.domains:
            return h, ""
        if netguard.parse_ip(h) is not None:
            kind = netguard.local_kind(h)
            return ("", f"{host} is a {kind} address") if kind else (h, "")
        try:
            infos = await asyncio.to_thread(socket.getaddrinfo, h, port, 0, socket.SOCK_STREAM)
        except OSError as e:
            return "", f"cannot resolve {host}: {e}"
        ips = [i[4][0] for i in infos]
        good = [ip for ip in ips if not netguard.local_kind(ip)]
        if good:
            return good[0], ""
        return "", f"{host} resolves to a {netguard.local_kind(ips[0]) if ips else 'unknown'} address"

    async def _handle(self, r: asyncio.StreamReader, w: asyncio.StreamWriter) -> None:
        try:
            head = await asyncio.wait_for(r.readuntil(b"\r\n\r\n"), 30)
            method, target, _ = head.split(b"\r\n", 1)[0].decode("latin-1").split(" ", 2)
            if method.upper() == "CONNECT":
                host, _, port = target.rpartition(":")
                port = int(port or 443)
            else:
                u = urlsplit(target)
                host, port = u.hostname or "", u.port or (443 if u.scheme == "https" else 80)
            why = ""
            if port not in (80, 443) or not host_allowed(host, self.domains):
                why = f"{host} is not on the sandbox network allowlist"
            else:
                ip, why = await self.resolve_target(host, port)     # then connect to the address that passed
            if why:
                self._note(f"deny {host}:{port}")
                w.write(f"HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n"
                        f"{why}\n".encode())
                await w.drain()
                return
            self._note(f"allow {host}:{port}")
            ur, uw = await asyncio.wait_for(asyncio.open_connection(ip, port), 20)
            if method.upper() == "CONNECT":
                w.write(b"HTTP/1.1 200 Connection established\r\n\r\n")
                await w.drain()
            else:
                uw.write(head)                      # absolute-form request line: HTTP/1.1 servers accept it
            await asyncio.gather(self._pipe(r, uw), self._pipe(ur, w))
        except Exception:
            pass
        finally:
            w.close()

    @staticmethod
    async def _pipe(a: asyncio.StreamReader, b: asyncio.StreamWriter) -> None:
        try:
            while True:
                d = await a.read(65536)
                if not d:
                    break
                b.write(d)
                await b.drain()
        except Exception:
            pass
        finally:
            try:
                b.close()
            except Exception:
                pass


_proxy: Optional[AllowlistProxy] = None          # Web off: sandbox.proxy_domains
_web_proxy: Optional[AllowlistProxy] = None      # Web on : sandbox.web_domains
_lock = threading.Lock()


def proxy(web: bool = False) -> Optional[AllowlistProxy]:
    """The process's proxy for this network state, started on first use; None while its domain list is empty
    (Web off with no proxy_domains = no network at all)."""
    global _proxy, _web_proxy
    cfg = settings().sandbox
    domains = cfg.web_domains if web else cfg.proxy_domains
    if not domains:
        return None
    with _lock:
        cur = _web_proxy if web else _proxy
        if cur is None:
            cur = AllowlistProxy(Path(settings().paths.data_dir) / ("netproxy-web" if web else "netproxy"), domains)
            cur.start()
            if web:
                _web_proxy = cur
            else:
                _proxy = cur
    return cur
