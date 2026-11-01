"""OS-level sandbox for tool execution.

Perplexity rule copied here: "If the sandbox is unavailable, the harness
disables itself before any tool calls" (fail-closed).

Backends
  bwrap   : bubblewrap user namespace, read-only system, private /work, never the host network (--unshare-net always);
            Web on = internet only through the allowlist proxy (netproxy.py), which refuses the machine's own and the
            cloud metadata addresses. seccomp-free but PR_SET_NO_NEW_PRIVS.
  unshare : util-linux `unshare -rn` (user+net namespace) + rlimits. Weaker; no network at all (no proxy path).
  unsafe  : plain subprocess with rlimits. DEV/TEST ONLY; refused unless
            ARCNAVE_ALLOW_UNSAFE_SANDBOX=1.
"""
from __future__ import annotations

import os
try:
    import resource
except ImportError:  # Windows dev box (eval --mock only); Linux always has it
    resource = None
import shlex
import shutil
import subprocess
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional

from .config import settings
from . import netproxy


@dataclass
class ExecResult:
    stdout: str
    stderr: str
    exit_code: int
    duration_s: float
    timed_out: bool = False
    truncated: bool = False


class SandboxUnavailable(RuntimeError):
    pass


def _truncate(s: str, limit: int) -> (str, bool):
    if len(s) <= limit:
        return s, False
    head = s[: limit // 2]
    tail = s[-limit // 2:]
    return head + f"\n...[truncated {len(s) - limit} chars]...\n" + tail, True


class Sandbox:
    def __init__(self, workdir: str, backend: Optional[str] = None, network: Optional[bool] = None):
        cfg = settings().sandbox
        self.workdir = str(Path(workdir).resolve())
        Path(self.workdir).mkdir(parents=True, exist_ok=True)
        self.backend = backend or cfg.backend
        self.network = cfg.network if network is None else network
        self.timeout_s = cfg.timeout_s
        self.memory_mb = cfg.memory_mb
        self.cpu_seconds = cfg.cpu_seconds
        self.max_file_mb = cfg.max_file_mb
        self.max_output = cfg.max_output_chars
        self.ro_binds = [p for p in cfg.ro_binds if Path(p).exists()]
        self.ok = False
        self.reason = ""

    @property
    def proxy(self):
        """The allowlist proxy for the current network state (netproxy.py), bwrap only: Web on -> sandbox.web_domains,
        Web off -> sandbox.proxy_domains (empty = no network at all). self.network changes per message (api.py)."""
        return netproxy.proxy(web=self.network) if self.backend == "bwrap" else None

    # ------------------------------------------------------------ self test
    def self_test(self) -> bool:
        """Run a canary; verify isolation properties. Fail-closed on any doubt."""
        cfg = settings().sandbox
        if self.backend == "unsafe":
            if os.environ.get("ARCNAVE_ALLOW_UNSAFE_SANDBOX") != "1":
                self.ok, self.reason = False, "unsafe backend requires ARCNAVE_ALLOW_UNSAFE_SANDBOX=1"
                return False
            self.ok, self.reason = True, "UNSAFE backend (dev only)"
            return True
        if self.backend == "bwrap" and not shutil.which("bwrap"):
            self.ok, self.reason = False, "bwrap not installed (apt install bubblewrap)"
            if not cfg.fail_closed and shutil.which("unshare"):
                self.backend, self.ok, self.reason = "unshare", True, "fallback to unshare"
            return self.ok
        if self.backend == "unshare" and not shutil.which("unshare"):
            self.ok, self.reason = False, "unshare not available"
            return False
        try:
            r = self.run("echo CANARY_OK; python3 -c 'print(1+1)'", timeout_s=20)
        except Exception as e:  # pragma: no cover
            self.ok, self.reason = False, f"self-test exec failed: {e}"
            return False
        if "CANARY_OK" not in r.stdout or "2" not in r.stdout:
            self.ok, self.reason = False, f"self-test output unexpected: {r.stdout[:200]} {r.stderr[:200]}"
            return False
        # Isolation probes. bwrap and unshare never share the host network, Web on or off (A1)
        if not self.network or self.backend in ("bwrap", "unshare"):
            probe = self.run("python3 -c \"import socket;s=socket.socket();s.settimeout(2);\n"
                             "try:\n  s.connect(('1.1.1.1',53));print('NET_OPEN')\nexcept Exception as e:\n  print('NET_CLOSED')\"", timeout_s=15)
            if "NET_CLOSED" not in probe.stdout:
                self.ok, self.reason = False, "network reachable inside sandbox"
                return False
        if self.backend == "bwrap":
            probe = self.run("touch /usr/arcnave_probe 2>&1 && echo WRITE_OK || echo WRITE_DENIED", timeout_s=10)
            if "WRITE_DENIED" not in probe.stdout:
                self.ok, self.reason = False, "system dirs writable inside sandbox"
                return False
        self.ok, self.reason = True, f"{self.backend} ok"
        return True

    # ------------------------------------------------------------ command build
    def _bwrap_cmd(self, cmd: str, env: Dict[str, str]) -> List[str]:
        # --clearenv: the command gets only `env` (--setenv below), not the harness process environment
        # (ARCNAVE_API_TOKEN and the other harness variables leaked into the sandbox before, 2026-10-28)
        argv = ["bwrap", "--clearenv", "--die-with-parent", "--new-session", "--unshare-user", "--unshare-pid",
                "--unshare-ipc", "--unshare-uts", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp",
                "--bind", self.workdir, "/work"]
        # Claude Code sandbox write allowlist denies .git/hooks and .git/config (CC2-22-63, LOG-01c-057): read-only on
        # top of the /work bind, so a hook or fsmonitor planted from here cannot run on the host at the next checkpoint
        for rel in (".git/hooks", ".git/config"):
            if (Path(self.workdir) / rel).exists():
                argv += ["--ro-bind", str(Path(self.workdir) / rel), f"/work/{rel}"]
        argv += ["--chdir", "/work"]
        # never the host network (APP-33-04: vLLM, the harness API and the cloud metadata server live there)
        argv += ["--unshare-net"]
        px = self.proxy
        if px is not None:                             # the allowlist proxy's socket folder (netproxy.py)
            argv += ["--ro-bind", str(px.folder), netproxy.SANDBOX_DIR]
        for p in self.ro_binds:
            argv += ["--ro-bind", p, p]
        # python site-packages / local tools
        for p in ["/usr/local", "/opt", "/etc/ld.so.cache", "/etc/ld.so.conf", "/etc/ld.so.conf.d", "/etc/fonts", "/etc/resolv.conf", "/etc/hosts", "/etc/passwd", "/etc/group"]:
            if Path(p).exists() and p not in self.ro_binds:
                argv += ["--ro-bind", p, p]
        for k, v in env.items():
            argv += ["--setenv", k, v]
        argv += ["--", "/bin/sh", "-lc", cmd]
        return argv

    def _unshare_cmd(self, cmd: str, env: Dict[str, str]) -> List[str]:
        argv = ["unshare", "-rn"]
        argv += ["--", self._shell(), "-lc", f"cd {shlex.quote(self.workdir)} && " + cmd]
        return argv

    def _shell(self) -> str:
        """W: the tool is called bash, so run bash when the host has it (Claude's bash tool runs Bash, MA-35-11);
        /bin/sh (dash in Debian/Ubuntu containers) has no ${PIPESTATUS}, [[ ]] or `time`. bwrap keeps /bin/sh."""
        if settings().fixes.bash_shell and os.name != "nt" and os.path.exists("/bin/bash"):
            return "/bin/bash"
        return "/bin/sh"

    def _limits(self):
        mem = self.memory_mb * 1024 * 1024
        fsize = self.max_file_mb * 1024 * 1024

        def preexec():
            try:
                resource.setrlimit(resource.RLIMIT_AS, (mem, mem))
            except Exception:
                pass
            try:
                resource.setrlimit(resource.RLIMIT_CPU, (self.cpu_seconds, self.cpu_seconds))
            except Exception:
                pass
            try:
                resource.setrlimit(resource.RLIMIT_FSIZE, (fsize, fsize))   # one runaway write cannot fill the disk
            except Exception:
                pass
            try:
                # RLIMIT_NPROC counts every thread of the uid (vLLM alone has ~300+); keep it generous
                n = int(os.environ.get("ARCNAVE_SANDBOX_NPROC", "4096"))
                resource.setrlimit(resource.RLIMIT_NPROC, (n, n))
            except Exception:
                pass
            os.setsid()
        return preexec

    # ------------------------------------------------------------ run
    def _prepare(self, cmd: str, env: Optional[Dict[str, str]] = None):
        """(argv, cwd, env) for one command on this backend; run() and popen() share it, so a background or moved job
        gets exactly the isolation, environment and network proxy of a foreground command."""
        if self.backend != "unsafe" and not self.ok and self.reason and not self.reason.endswith("ok") and "fallback" not in self.reason:
            # allow run() during self_test (ok False, reason "") but not after a failed test
            if self.reason:
                raise SandboxUnavailable(self.reason)
        # fixes-v1 L: sbin dirs on PATH (a bwrap sandbox without /usr/sbin and /sbin hid container tools)
        path = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin" if settings().fixes.env_probe else "/usr/local/bin:/usr/bin:/bin"
        base_env = {"PATH": path, "HOME": "/work", "LANG": "C.UTF-8",
                    "PYTHONDONTWRITEBYTECODE": "1", "MPLBACKEND": "Agg", "TMPDIR": "/tmp", "MPLCONFIGDIR": "/tmp",
                    # numpy/OpenBLAS starts one thread per CPU at import; on 48 vCPUs that exceeds RLIMIT_AS (memory_mb)
                    "OPENBLAS_NUM_THREADS": "1", "OMP_NUM_THREADS": "1"}
        if env:
            base_env.update(env)
        if self.backend == "bwrap" and self.proxy is not None:
            url = f"http://127.0.0.1:{netproxy.PORT}"
            base_env.update({"HTTP_PROXY": url, "HTTPS_PROXY": url, "http_proxy": url, "https_proxy": url,
                             "NO_PROXY": "localhost,127.0.0.1", "no_proxy": "localhost,127.0.0.1"})
            # start the forwarder, wait (max 2 s) until it listens, then run the command
            cmd = (f"python3 {netproxy.SANDBOX_DIR}/fwd.py >/dev/null 2>&1 &\n"
                   f"for i in $(seq 40); do [ -e {netproxy.READY} ] && break; sleep 0.05; done\n" + cmd)
        if self.backend == "bwrap":
            argv = self._bwrap_cmd(cmd, base_env)
            cwd = None
            penv = None
        elif self.backend == "unshare":
            argv = self._unshare_cmd(cmd, base_env)
            cwd = None
            penv = base_env
        else:
            argv = [shutil.which("sh") or "/bin/sh", "-lc", cmd] if os.name == "nt" else [self._shell(), "-lc", cmd]
            cwd = self.workdir
            penv = dict(base_env, HOME=self.workdir)
        return argv, cwd, penv

    def run(self, cmd: str, timeout_s: Optional[int] = None, env: Optional[Dict[str, str]] = None) -> ExecResult:
        argv, cwd, penv = self._prepare(cmd, env)
        t0 = time.time()
        timed_out = False
        try:
            p = subprocess.run(argv, cwd=cwd, env=penv, capture_output=True, text=True,
                               timeout=timeout_s or self.timeout_s, preexec_fn=None if os.name == "nt" else self._limits())
            out, err, code = p.stdout, p.stderr, p.returncode
        except subprocess.TimeoutExpired as e:
            out = (e.stdout or b"").decode("utf-8", "replace") if isinstance(e.stdout, bytes) else (e.stdout or "")
            err = (e.stderr or b"").decode("utf-8", "replace") if isinstance(e.stderr, bytes) else (e.stderr or "")
            code, timed_out = 124, True
            err += f"\n[timeout after {timeout_s or self.timeout_s}s]"
        out, t1 = _truncate(out, self.max_output)
        err, t2 = _truncate(err, self.max_output // 4)
        return ExecResult(out, err, code, time.time() - t0, timed_out, t1 or t2)

    @property
    def supports_background(self) -> bool:
        """A background job must outlive the tool call, not the harness. Every backend starts the command as a child of
        the harness process (Popen), so it can keep running after the call returns:
          bwrap   : --die-with-parent ties the sandbox to the harness process (not to the tool call); the job keeps
                    the same namespaces, read-only system, private /work, network rule and rlimits as a foreground
                    command (same argv from _prepare). Its output goes to a host file through the inherited stdout fd,
                    so the sandbox never sees a host path. Stopping it: SIGTERM/SIGKILL to the bwrap process group
                    (_limits() calls setsid); the sandboxed init gets PDEATHSIG and the pid namespace is torn down.
          unshare : sh runs in the unshare process itself (no --fork), so the process group holds the whole job.
          unsafe  : plain child process (dev / container only).
        The run end kills every job (orchestrator _kill_jobs), so none outlives its task."""
        return self.ok and self.backend in ("bwrap", "unshare", "unsafe")

    def popen(self, cmd: str, out_path: Path, err_path: Optional[Path] = None) -> subprocess.Popen:
        """Start cmd as a job with stdout in out_path and stderr in err_path (or merged into out_path), both harness
        files outside /work. Same argv / env / rlimits as run()."""
        if not self.supports_background:
            raise SandboxUnavailable(f"background commands are not available on the {self.backend} backend "
                                     f"(sandbox not ready: {self.reason or 'self-test not run'})")
        argv, cwd, penv = self._prepare(cmd)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        f = open(out_path, "wb")
        g = open(err_path, "wb") if err_path is not None else None
        try:
            kw = {"creationflags": 0x00000200} if os.name == "nt" else {"preexec_fn": self._limits()}   # _limits() already calls os.setsid()
            return subprocess.Popen(argv, cwd=cwd, env=penv, stdout=f, stderr=g if g is not None else subprocess.STDOUT,
                                    stdin=subprocess.DEVNULL, **kw)
        finally:
            f.close()
            if g is not None:
                g.close()

    def start_background(self, cmd: str, out_path: Path) -> subprocess.Popen:
        """Start cmd detached with stdout+stderr in out_path (a harness state file outside /work)."""
        return self.popen(cmd, out_path)

    def host_path(self, sandbox_path: str) -> Path:
        """Map a path the model sees (/work/... or /spill/...) to the host path. Blocks escapes."""
        p = sandbox_path
        if p == "/spill" or p.startswith("/spill/"):
            # full outputs of capped tool results (tools/base.py); readable by read/grep, never inside /work
            root = (Path(settings().paths.data_dir) / "spill").resolve()
            hp = (root / p[len("/spill"):].lstrip("/")).resolve()
            if not hp.is_relative_to(root):            # path-aware, not a string prefix (spill vs spill2)
                raise PermissionError(f"path escapes spill dir: {sandbox_path}")
            return hp
        if p == "/work" or p.startswith("/work/"):
            p = p[len("/work"):].lstrip("/")
        elif p.startswith("/"):
            if self.backend == "unsafe" and settings().fixes.container_paths:
                return Path(p).resolve()               # T: the container is the sandbox; its files live outside /work
            raise PermissionError(f"path outside workspace: {sandbox_path}")
        hp = (Path(self.workdir) / p).resolve()
        if not hp.is_relative_to(self.workdir):        # a sibling workspace "a2" shares the prefix of "a" (A3)
            raise PermissionError(f"path escapes workspace: {sandbox_path}")
        return hp


def make_sandbox(workdir: str) -> Sandbox:
    sb = Sandbox(workdir)
    sb.self_test()
    if not sb.ok and settings().sandbox.fail_closed:
        raise SandboxUnavailable(f"sandbox self-test failed (fail-closed): {sb.reason}")
    return sb
