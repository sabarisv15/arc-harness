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
  native  : ARCNAVE-DESKTOP. Windows desktop app: commands run in Git Bash on the user's own computer, in the folder
            the user chose, with no sandbox. Claude Code on native Windows works this way (Git Bash is its shell;
            sandboxing exists only on macOS, Linux and WSL2) and asks permission before commands and edits instead
            (Orchestrator._native_approval). The model sees the real folder path, as in Claude Code's working
            directory line; /work stays a name the file tools accept for that folder.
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
from typing import Dict, List, Optional, Tuple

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
        self.scratch: Optional[Path] = None      # native: the chat's scratch folder outside the user's folder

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
        if self.backend == "native":
            return self._native_self_test()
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

    # ------------------------------------------------------------ native (Windows desktop app)
    def _native_self_test(self) -> bool:
        if os.name != "nt":
            self.ok, self.reason = False, "native backend is for the Windows desktop app only"
            return False
        if not git_bash():
            self.ok, self.reason = False, "Git Bash not found (install Git for Windows, or set ARCNAVE_GIT_BASH)"
            return False
        self.ok, self.reason = True, ""
        r = self.run("echo CANARY_OK; python -c 'print(1+1)'", timeout_s=30)
        if "CANARY_OK" not in r.stdout or "2" not in r.stdout:
            self.ok, self.reason = False, f"self-test output unexpected: {r.stdout[:200]} {r.stderr[:200]}"
            return False
        self.ok, self.reason = True, "native ok"
        return True

    def _native_env(self, extra: Dict[str, str]) -> Dict[str, str]:
        """The user's own environment (Claude Code's commands inherit it), minus the harness's secrets and config."""
        env = {k: v for k, v in os.environ.items()
               if not k.upper().startswith(("ARCNAVE_", "BRIDGE_", "MSYS", "ORIGINAL_PATH"))}
        env.update(extra)
        env.update({"PYTHONUTF8": "1", "PYTHONIOENCODING": "utf-8", "PYTHONDONTWRITEBYTECODE": "1", "MPLBACKEND": "Agg",
                    "CHERE_INVOKING": "1"})
        # python3 is the Microsoft Store stub on Windows; the shim folder makes it the same Python as `python`
        env["PATH"] = str(_shim_dir()) + os.pathsep + os.environ.get("PATH", "")
        # ARCNAVE-DESKTOP: LibreOffice from tools\libreoffice (the VM sandbox has it as a system package). Its program
        # folder is not put on PATH: it holds its own python.exe. Skill scripts find soffice.exe through this variable
        # (Anthropic's skills locate LibreOffice through a helper, scripts/office/soffice.py); bash gets the shims.
        lo = _lo_program()
        if lo is not None:
            env["LIBREOFFICE_PROGRAM"] = str(lo)
        return env

    def bash_path(self, p: Optional[str] = None) -> str:
        """A Windows path as Git Bash writes it (D:\\a b -> /d/a b)."""
        return to_bash(p or self.workdir)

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
        elif self.backend == "native":
            argv = [git_bash(), "-lc", cmd]
            cwd = self.workdir
            # Linux-only values from base_env stay out (Windows keeps its own PATH, HOME, temp and locale)
            penv = self._native_env({k: v for k, v in base_env.items()
                                     if k not in ("PATH", "HOME", "LANG", "TMPDIR", "MPLCONFIGDIR")})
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
            if os.name == "nt":
                out, err, code = _run_nt(argv, cwd, penv, timeout_s or self.timeout_s)
            else:
                p = subprocess.run(argv, cwd=cwd, env=penv, capture_output=True, stdin=subprocess.DEVNULL, text=True,
                                   timeout=timeout_s or self.timeout_s, preexec_fn=self._limits())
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
        return self.ok and self.backend in ("bwrap", "unshare", "unsafe", "native")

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
        if self.backend == "native":
            return self._native_host_path(p)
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

    def skills_root(self) -> Path:
        """Where skill folders are copied. native: outside the user's folder (Claude Code keeps skills in its own
        folder, never in the project), so nothing appears among the user's files."""
        if self.backend == "native":
            import hashlib
            key = hashlib.sha1(self.workdir.lower().encode("utf-8")).hexdigest()[:12]
            return Path(settings().paths.data_dir) / "skillcopies" / key
        return Path(self.workdir) / ".skills"

    def _native_host_path(self, p: str) -> Path:
        """native: /work/..., a path relative to the folder, or a real path inside it (D:\\..., D:/..., /d/...).
        Skill copies are readable too. Anything else is refused (Claude Code: edits stay in the working directory)."""
        root = Path(self.workdir)
        sk = self.skills_root().resolve()
        if p == "/work/.skills" or p.startswith("/work/.skills/"):
            hp = (sk / p[len("/work/.skills"):].lstrip("/")).resolve()
            if not hp.is_relative_to(sk):
                raise PermissionError(f"path escapes the skills folder: {p}")
            return hp
        if self.scratch is not None and (p == "/work/rows" or p.startswith("/work/rows/")):
            # working data (transcribe_pages, the pdf-tools CSVs) lives in the chat's scratch folder, like Claude
            # Code's scratchpad: a 2026-11-01 E-waste chat left rows/ in the user's folder and a later turn reused it
            sc = self.scratch.resolve()
            hp = (sc / p[len("/work/"):]).resolve()
            if not hp.is_relative_to(sc):
                raise PermissionError(f"path escapes the scratch folder: {p}")
            return hp
        if self.scratch is not None and (p == "/work/scratchpad" or p.startswith("/work/scratchpad/")):
            # ARCNAVE-DESKTOP: /work/scratchpad is the chat's scratch folder itself (it is named "scratchpad"). On
            # 2026-11-04 it fell through to <folder>/scratchpad, so one chat's notes and FINDINGS.md were read by the next
            sc = self.scratch.resolve()
            hp = (sc / p[len("/work/scratchpad"):].lstrip("/")).resolve()
            if not hp.is_relative_to(sc):
                raise PermissionError(f"path escapes the scratch folder: {p}")
            return hp
        if p == "/work" or p.startswith("/work/"):
            hp = (root / p[len("/work"):].lstrip("/")).resolve()
        else:
            hp = Path(from_bash(p))
            hp = (hp if hp.is_absolute() else root / hp).resolve()
        if hp.is_relative_to(sk):
            return hp
        if self.scratch is not None and hp.is_relative_to(self.scratch.resolve()):
            return hp
        if not hp.is_relative_to(root):
            raise PermissionError(f"path outside the chat's folder ({self.workdir}): {p}")
        return hp


def git_bash() -> str:
    """Git for Windows' bash.exe (Claude Code: CLAUDE_CODE_GIT_BASH_PATH, else found next to git.exe). Never
    System32 bash.exe, which is WSL."""
    env = os.environ.get("ARCNAVE_GIT_BASH", "")
    if env and Path(env).is_file():
        return env
    cands = []
    git = shutil.which("git")
    if git:
        g = Path(git).resolve()
        cands += [g.parent.parent / "bin" / "bash.exe", g.parent.parent.parent / "bin" / "bash.exe"]
    cands += [Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Git" / "bin" / "bash.exe",
              Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "Git" / "bin" / "bash.exe"]
    for c in cands:
        if c.is_file():
            return str(c)
    return ""


def to_bash(p: str) -> str:
    """D:\\a b -> /d/a b (Git Bash form)."""
    s = str(p).replace("\\", "/")
    if len(s) >= 2 and s[1] == ":":
        s = "/" + s[0].lower() + s[2:]
    return s


def from_bash(p: str) -> str:
    """/d/x -> D:/x; other paths unchanged."""
    s = str(p)
    if os.name == "nt" and len(s) >= 2 and s[0] == "/" and s[1].isalpha() and (len(s) == 2 or s[2] == "/"):
        return s[1].upper() + ":/" + s[3:]
    return s


def _shim_dir() -> Path:
    d = Path(settings().paths.data_dir) / "shim"
    f = d / "python3"
    if not f.exists():
        d.mkdir(parents=True, exist_ok=True)
        f.write_text('#!/bin/sh\nexec python "$@"\n', encoding="utf-8", newline="\n")
    lo = _lo_program()
    for name in ("soffice", "libreoffice"):            # bash only; Python scripts use LIBREOFFICE_PROGRAM
        s = d / name
        if lo is not None and not s.exists():
            s.write_text(f'#!/bin/sh\nexec "{to_bash(str(lo / "soffice.exe"))}" "$@"\n', encoding="utf-8", newline="\n")
        elif lo is None and s.exists():
            s.unlink()
    return d


def kill_tree(proc: subprocess.Popen) -> None:
    """ARCNAVE-DESKTOP: stop a command and every process it started. On Windows terminate() ends only bash.exe and its
    python/node children keep running; Claude Code stops a command's tree with tree-kill, which on Windows runs
    `taskkill /pid <pid> /T /F`. Elsewhere the caller's process-group kill already covers the tree."""
    if os.name == "nt":
        subprocess.run(["taskkill", "/PID", str(proc.pid), "/T", "/F"], capture_output=True, stdin=subprocess.DEVNULL)
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
    else:
        proc.kill()


def _run_nt(argv: List[str], cwd: Optional[str], env: Dict[str, str], timeout_s: int) -> Tuple[str, str, int]:
    """ARCNAVE-DESKTOP: subprocess.run(timeout=) on Windows kills only the direct child, then waits for the pipes,
    which a grandchild still holds: a 3 s timeout returned after 25.7 s (2026-11-01). Kill the whole tree instead.
    Output is UTF-8 (the locale code page garbles Tamil and fails on it)."""
    p = subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, encoding="utf-8", errors="replace")
    try:
        out, err = p.communicate(timeout=timeout_s)
    except subprocess.TimeoutExpired:
        kill_tree(p)
        out, err = p.communicate()
        raise subprocess.TimeoutExpired(argv, timeout_s, output=out, stderr=err)
    return out, err, p.returncode


def _lo_program() -> Optional[Path]:
    """ARCNAVE-DESKTOP: <repo>\\tools\\libreoffice\\program when LibreOffice was extracted there (Windows only)."""
    if os.name != "nt":
        return None
    p = Path(__file__).resolve().parents[2] / "tools" / "libreoffice" / "program"
    return p if (p / "soffice.exe").is_file() else None


def make_sandbox(workdir: str) -> Sandbox:
    sb = Sandbox(workdir)
    sb.self_test()
    if not sb.ok and settings().sandbox.fail_closed:
        raise SandboxUnavailable(f"sandbox self-test failed (fail-closed): {sb.reason}")
    return sb
