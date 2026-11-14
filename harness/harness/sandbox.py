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
import re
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
        # native + WSL2/bubblewrap isolation (config sandbox.native_isolation); isolated only after its self-test passed
        self.isolation = (getattr(cfg, "native_isolation", "") or "") if self.backend == "native" else ""
        self.isolated = False
        self.isolation_reason = ""
        self.web_hosts: set = set()              # hosts web_fetch may read in this chat (the orchestrator shares the set)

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
        if self.isolation == "wsl":
            self._wsl_self_test()
        return True

    # ------------------------------------------------------------ native + WSL2 / bubblewrap isolation
    def _wsl_self_test(self) -> bool:
        """Probe the WSL2 sandbox once: canary, Linux system read-only, no network with Web off, no other drives, not
        root, no Windows interop, Unix sockets blocked (the runtime's seccomp filter, CC2-17-92; on WSL2 that also
        closes the interop socket, CC2-22-24) and no new user namespace (the runtime's namespace limit). Any failure
        leaves isolated False: commands then go through the normal approval flow (Claude Code: commands that cannot be
        sandboxed use the normal permission flow, CC2-17-57), and the reason is kept for the log."""
        self.isolated, self.isolation_reason = False, ""
        if os.name != "nt" or not shutil.which("wsl.exe"):
            self.isolation_reason = "wsl.exe not found"
            return False
        if _wsl_path(self.workdir) is None:
            self.isolation_reason = f"folder is not on a drive letter: {self.workdir}"
            return False
        probe = ("echo CANARY_OK; python3 -c 'print(1+1)'\n"
                 "touch /usr/arcnave_probe 2>/dev/null && echo USR_WRITABLE || echo USR_DENIED\n"
                 "[ -e /mnt/c/Windows ] && echo MNT_VISIBLE || echo MNT_HIDDEN\n"
                 "[ \"$(id -u)\" = 0 ] && echo IS_ROOT || echo NOT_ROOT\n"
                 "[ -e /proc/sys/fs/binfmt_misc/WSLInterop ] && echo INTEROP_ON || echo INTEROP_OFF\n"
                 "python3 -c \"import socket;s=socket.socket();s.settimeout(2)\ntry:\n  s.connect(('1.1.1.1',53));"
                 "print('NET_OPEN')\nexcept Exception: print('NET_CLOSED')\"\n"
                 "python3 -c \"import socket\ntry:\n  socket.socket(socket.AF_UNIX); print('UNIX_OPEN')\n"
                 "except Exception: print('UNIX_BLOCKED')\"\n"
                 "unshare -U true 2>/dev/null && echo USERNS_OPEN || echo USERNS_BLOCKED\n")
        self.isolated = True                          # let _prepare build the WSL argv for the probe
        try:
            argv, cwd, penv, cleanup = self._wsl_prepare(probe, {}, network=False)
            try:
                out, err, code = _run_nt(argv, cwd, penv, 60)
            finally:
                cleanup()
        except Exception as e:
            self.isolated, self.isolation_reason = False, f"WSL sandbox probe failed: {e}"
            return False
        want = ("CANARY_OK", "USR_DENIED", "MNT_HIDDEN", "NOT_ROOT", "INTEROP_OFF", "NET_CLOSED", "UNIX_BLOCKED",
                "USERNS_BLOCKED")
        missing = [w for w in want if w not in out]
        if missing or "\n2" not in "\n" + out.replace("\r", ""):
            self.isolated = False
            self.isolation_reason = f"WSL sandbox probe: missing {missing or ['python3']}: {out[-300:]} {err[-300:]}"
            return False
        self.isolation_reason = "wsl ok"
        return True

    # Windows programs cannot run inside the Linux sandbox; a command that runs one goes unsandboxed and is asked first
    # (Claude Code: "commands that cannot be sandboxed use the normal flow", CC2-17-57). Matched like Claude Code's
    # sandbox.excludedCommands: by the program each subcommand runs, every subcommand checked (CC2-17-58), never by
    # words anywhere in the text: a `# start counting` comment in a heredoc sent a Python run outside (2026-11-10,
    # t_f501c94ea0). soffice is not here: the distro has LibreOffice (Anthropic's office skills run it inside their
    # sandbox, GH1-03-35, GH1-04-39).
    _WIN_PROGRAMS = {"powershell", "pwsh", "cmd", "start", "explorer", "winget", "choco", "clip", "where", "wsl"}
    _WIN_EXT = (".exe", ".bat", ".cmd", ".ps1", ".com")

    def runs_isolated(self, cmd: str) -> bool:
        """True when this bash command will run inside the WSL2 sandbox (approval not needed, CC2-17-57)."""
        if not (self.backend == "native" and self.isolated and self.isolation == "wsl"):
            return False
        from .orchestrator import _segments, _strip_heredocs    # the approval parser (heredoc bodies are stdin)
        raw = _strip_heredocs(cmd or "")
        segs = _segments(raw if raw is not None else (cmd or ""))
        if not segs:
            return True                          # unparsable: the sandbox is the safe side (a Windows program fails)
        for words in segs:
            words = [w for w in words if not re.match(r"^\w+=", w)]          # VAR=value prefixes
            if not words:
                continue
            prog = words[0].replace("\\", "/")
            base = prog.rsplit("/", 1)[-1].lower()
            if base in self._WIN_PROGRAMS or base.endswith(self._WIN_EXT) or re.match(r"^[A-Za-z]:/", prog):
                return False
            # a Windows path as an argument (C:\x, C:/x; unquoted, the shell turns C:\x into C:x) names a file the
            # sandbox cannot see; a one-letter scheme is a drive letter, not a URL
            if any(re.match(r"^[A-Za-z]:(?!//)", w) for w in words[1:]):
                return False
        return True

    # programs and skill scripts that start LibreOffice (Anthropic's skills, 2026-11-12: scripts/office/soffice.py in
    # docx, pptx and xlsx; xlsx scripts/recalc.py, pptx scripts/thumbnail.py and docx scripts/accept_changes.py call
    # it). Their SKILL.md
    # runs them as relative `scripts/...` paths from the skill folder, so the bare relative forms match too.
    _LO_PROGRAMS = {"soffice", "libreoffice", "soffice.bin", "lowriter", "localc", "loimpress"}
    _LO_SCRIPTS = ("scripts/office/soffice.py", "scripts/recalc.py", "scripts/thumbnail.py",
                   "scripts/accept_changes.py")

    def _runs_libreoffice(self, cmd: str) -> bool:
        from .orchestrator import _segments, _strip_heredocs
        raw = _strip_heredocs(cmd or "")
        for words in _segments(raw if raw is not None else (cmd or "")) or []:
            words = [w for w in words if not re.match(r"^\w+=", w)]
            if not words:
                continue
            if words[0].rsplit("/", 1)[-1] in self._LO_PROGRAMS:
                return True
            if any(w.replace("\\", "/").endswith(self._LO_SCRIPTS) for w in words[1:]):
                return True
        return False

    def _wsl_prepare(self, cmd: str, env: Dict[str, str], network: Optional[bool] = None):
        """(argv, cwd, env, cleanup) running cmd inside the WSL2 distro under Anthropic's sandbox runtime (`srt`,
        @anthropic-ai/sandbox-runtime; Claude Code's Linux/WSL2 sandbox, CC2-22-4, CC2-22-21): bubblewrap, the seccomp
        filter that blocks Unix sockets (CC2-17-92), no new user namespaces, and network only through its allow-only
        proxy (ENG2-08-09). The settings follow the runtime's own model (its README): reads deny-then-allow (Windows
        drives and home folders denied, the chat's folder, scratch folder, skill copies and this command's files
        re-allowed), writes only to the folder and the scratch folder (the folder's .git/hooks and .git/config denied,
        as in the bwrap backend), domains: none with Web off; with Web on sandbox.wsl_web_domains plus every host
        web_fetch may read in this chat (CC2-17-89). The model's /d/... paths resolve through the distro's /d -> /mnt/d
        links. The command text and the settings go in files (a newline-safe hand-over through wsl.exe)."""
        import json as _json
        import uuid
        cfg = settings().sandbox
        root = Path(settings().paths.data_dir) / "wslcmd"
        root.mkdir(parents=True, exist_ok=True)
        _prune(root, 86400)
        d = root / uuid.uuid4().hex
        d.mkdir()
        # temp files: the chat's scratch folder (writable, per chat); srt's own /tmp/claude does not exist in the
        # distro (pip failed: "cd: /tmp/claude: No such file or directory", 2026-11-10); the command's folder otherwise
        tmp_host = (self.scratch / ".tmp") if self.scratch is not None else (d / "tmp")
        tmp_host.mkdir(parents=True, exist_ok=True)
        tmp = self.bash_path(str(tmp_host)) if self.scratch is not None else _wsl_path(str(tmp_host))
        # /opt/arcnave/bin: the soffice wrapper (headless VCL plugin, as Anthropic's soffice wrapper sets, GH1-03-42)
        lin = {"PATH": "/opt/arcnave/bin:/opt/arcnave/venv/bin:/usr/local/bin:/usr/bin:/bin", "HOME": tmp,
               "LANG": "C.UTF-8",
               "TMPDIR": tmp, "MPLCONFIGDIR": tmp + "/mpl", "PYTHONUTF8": "1",
               "PYTHONIOENCODING": "utf-8", "PYTHONDONTWRITEBYTECODE": "1",
               # Anthropic's soffice wrapper forces the headless VCL plugin so LibreOffice runs in a sandbox (GH1-03-42)
               "SAL_USE_VCLPLUGIN": "svp", "NODE_PATH": "/usr/local/lib/node_modules",
               # matplotlib font fallback list (matplotlib docs, "Font fallback", 3.6+): Tamil labels drew as boxes with
               # DejaVu Sans alone (reproduced 2026-11-10, "Glyph 2997 missing from font(s) DejaVu Sans")
               "MATPLOTLIBRC": "/opt/arcnave/matplotlibrc"}
        nl = chr(10)
        exports = "".join(f"export {k}={shlex.quote(str(v))}{nl}" for k, v in {**env, **lin}.items()
                          if re.match(r"^[A-Za-z_][A-Za-z0-9_]*$", k) and chr(0) not in str(v))
        (d / "cmd.sh").write_text(exports
                                  + f"cd {shlex.quote(self.bash_path())} || exit 1{nl}" + cmd + nl,
                                  encoding="utf-8", newline=nl)
        folder = _wsl_path(self.workdir)
        # /var/tmp (the distro's, never Windows files): LibreOffice's launcher puts its pipe in /tmp or /var/tmp and
        # stops with "no valid pipe path found" when neither is writable (oosplash, reproduced 2026-11-10); Anthropic's
        # office skills run LibreOffice where a temp folder is writable. /tmp stays read-only and TMPDIR is per chat.
        reads, writes = [folder, _wsl_path(str(d))], [folder, "/var/tmp"]
        if self.scratch is None:
            writes.append(_wsl_path(str(tmp_host)))
        if self.scratch is not None and _wsl_path(str(self.scratch)):
            reads.append(_wsl_path(str(self.scratch)))
            writes.append(_wsl_path(str(self.scratch)))
        try:
            sk = self.skills_root()
            if sk.exists() and _wsl_path(str(sk)):
                reads.append(_wsl_path(str(sk)))
        except Exception:
            pass
        deny_w = [folder + "/" + rel for rel in (".git/hooks", ".git/config") if (Path(self.workdir) / rel).exists()]
        net = self.network if network is None else network
        domains: List[str] = []
        if net:
            domains = list(dict.fromkeys(list(cfg.wsl_web_domains) + sorted(self.web_hosts)))
        conf = {"network": {"allowedDomains": domains, "deniedDomains": []},
                "filesystem": {"denyRead": ["/mnt", "/home", "/root"], "allowRead": reads,
                               "allowWrite": writes, "denyWrite": deny_w}}
        if self._runs_libreoffice(cmd):
            # LibreOffice cannot start under the runtime's Unix-socket filter: it binds its pipe and connects to it
            # (strace, 2026-11-10: connect ECONNREFUSED, exit 0, no PDF), so a socket shim does not carry it. The
            # runtime's own switch lifts only that filter for this command (allowAllUnixSockets, CC2-17-92); files,
            # network and namespaces stay as above. The switch would reopen WSL2's interop socket, which this distro
            # has turned off (/etc/wsl.conf [interop] enabled=false).
            conf["network"]["allowAllUnixSockets"] = True
        (d / "settings.json").write_text(_json.dumps(conf), encoding="utf-8")
        # rlimits as on the bwrap backend (memory, CPU seconds, file size); prlimit is util-linux
        argv = ["wsl.exe", "-d", cfg.wsl_distro, "--cd", folder, "--exec", "/usr/local/bin/srt",
                "--settings", _wsl_path(str(d / "settings.json")), "--",
                "/usr/bin/prlimit", f"--as={self.memory_mb * 1024 * 1024}", f"--cpu={self.cpu_seconds}",
                f"--fsize={self.max_file_mb * 1024 * 1024}", "/bin/bash", _wsl_path(str(d / "cmd.sh"))]
        penv = {k: v for k, v in os.environ.items()
                if not k.upper().startswith(("ARCNAVE_", "BRIDGE_", "WSLENV"))}

        def cleanup():
            shutil.rmtree(d, ignore_errors=True)
        return argv, None, penv, cleanup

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
        # 2026-11-13 (GAIA run, bwrap on Ubuntu): 172 commands failed with dash syntax errors on bash-only syntax
        # (arrays, [[ ]], $'..'); the tool is called bash, so bwrap runs bash too when fixes.bash_shell is on (MA-35-11).
        argv += ["--", self._shell(), "-lc", cmd]
        return argv

    def _unshare_cmd(self, cmd: str, env: Dict[str, str]) -> List[str]:
        argv = ["unshare", "-rn"]
        argv += ["--", self._shell(), "-lc", f"cd {shlex.quote(self.workdir)} && " + cmd]
        return argv

    def _shell(self) -> str:
        """W: the tool is called bash, so run bash when the host has it (Claude's bash tool runs Bash, MA-35-11);
        /bin/sh (dash in Debian/Ubuntu containers) has no ${PIPESTATUS}, [[ ]] or `time`. bwrap uses it too (2026-11-13)."""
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
            # 2026-11-13 (GAIA run on Ubuntu 24.04): `pip install` in bwrap failed with "externally-managed-environment"
            # (PEP 668) and the model gave up on the package. /usr is read-only here, so pip can only write the user
            # site under HOME=/work; PEP 668 leaves that choice to the environment, and pip reads every option from a
            # PIP_<NAME> variable (pip docs, Configuration: environment variables). Claude's code execution tool lets
            # the model pip install what it needs (TOOLS-18-29).
            base_env.setdefault("PIP_BREAK_SYSTEM_PACKAGES", "1")
            base_env.setdefault("PIP_USER", "1")
            # GAIA run 2 smoke: "yt-dlp is installed in '/work/.local/bin' which is not on PATH" (pip's own warning
            # names the fix: put the user scripts folder on PATH)
            base_env["PATH"] = "/work/.local/bin:" + base_env["PATH"]
            # start the forwarder, wait (max 2 s) until it listens, then run the command
            cmd = (f"python3 {netproxy.SANDBOX_DIR}/fwd.py >/dev/null 2>&1 &\n"
                   f"for i in $(seq 40); do [ -e {netproxy.READY} ] && break; sleep 0.05; done\n" + cmd)
        if self.backend == "bwrap":
            argv = self._bwrap_cmd(cmd, base_env)
            cwd = None
            penv = None
        elif self.backend == "native" and self.runs_isolated(cmd):
            # the command file stays until _prune (a background job reads it after this returns)
            argv, cwd, penv, _ = self._wsl_prepare(cmd, {k: v for k, v in base_env.items()
                                                         if k not in ("PATH", "HOME", "TMPDIR", "MPLCONFIGDIR")})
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
                out, err, code = _run_posix(argv, cwd, penv, timeout_s or self.timeout_s, self._limits())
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


def _wsl_path(p: str) -> Optional[str]:
    """D:\\a b -> /mnt/d/a b (the WSL2 automount of a Windows drive); None for a path with no drive letter."""
    s = str(Path(p).resolve()).replace("\\", "/")
    if len(s) >= 2 and s[1] == ":" and s[0].isalpha():
        return "/mnt/" + s[0].lower() + s[2:]
    return None


def _prune(folder: Path, max_age_s: float) -> None:
    """Remove command folders (and old single .sh files) older than max_age_s (the WSL command files)."""
    cut = time.time() - max_age_s
    for f in folder.iterdir():
        try:
            if f.stat().st_mtime < cut:
                shutil.rmtree(f, ignore_errors=True) if f.is_dir() else f.unlink()
        except OSError:
            pass


def to_bash(p: str) -> str:
    """D:\\a b -> /d/a b (Git Bash form)."""
    s = str(p).replace("\\", "/")
    if len(s) >= 2 and s[1] == ":":
        s = "/" + s[0].lower() + s[2:]
    return s


def from_bash(p: str) -> str:
    """/d/x -> D:/x; other paths unchanged. /mnt/d/x too: in the WSL2 sandbox /d is a link to the drive's automount
    /mnt/d, and a script that resolves its paths prints /mnt/d/... (render.py's output paths, 2026-11-10)."""
    s = str(p)
    if os.name == "nt" and re.match(r"^/mnt/[A-Za-z](/|$)", s):
        s = s[4:]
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
    `taskkill /pid <pid> /T /F`. Elsewhere the caller's process-group kill already covers the tree.
    A command in the WSL2 sandbox gets SIGTERM inside the distro first: srt covers protected files that do not exist
    yet with empty read-only placeholders in the folder and removes them in cleanupAfterCommand() (its README,
    "Mandatory Deny Paths"); a force-killed wsl.exe left all 12 in the user's folder (reproduced 2026-11-10), a TERM
    let srt exit in 0.2 s with the folder clean."""
    args = proc.args if isinstance(getattr(proc, "args", None), list) else []
    if os.name == "nt" and len(args) > 4 and args[0] == "wsl.exe" and "/usr/local/bin/srt" in args:
        tag = next((a.split("/")[-2] for a in args if a.endswith("/settings.json")), "")
        if re.fullmatch(r"[0-9a-f]{32}", tag or ""):
            subprocess.run(["wsl.exe", "-d", args[2], "--exec", "pkill", "-TERM", "-f", tag], capture_output=True,
                           stdin=subprocess.DEVNULL, timeout=20)
            try:
                proc.wait(timeout=5)
                return
            except subprocess.TimeoutExpired:
                pass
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


def _run_posix(argv: List[str], cwd: Optional[str], env: Optional[Dict[str, str]], timeout_s: int,
               preexec) -> Tuple[str, str, int]:
    """subprocess.run(timeout=) kills only the direct child. The command is a session leader (preexec calls
    os.setsid()), so on the unshare and unsafe backends everything it started is in its process group and would keep
    running, holding the output pipes: at the timeout the whole group is killed. bwrap: killing the bwrap process
    ends the sandbox (--die-with-parent, its pid namespace)."""
    import signal
    p = subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, encoding="utf-8", errors="replace", preexec_fn=preexec)
    try:
        out, err = p.communicate(timeout=timeout_s)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(p.pid, signal.SIGKILL)           # pid == process group id after setsid
        except (ProcessLookupError, PermissionError):
            pass
        p.kill()
        try:
            out, err = p.communicate(timeout=10)
        except subprocess.TimeoutExpired:              # a process that left the group still holds a pipe
            out, err = "", ""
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
