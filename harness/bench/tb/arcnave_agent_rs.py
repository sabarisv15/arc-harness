"""Harbor agent for the RUST harness (2026-11-26; Harbor 0.27). Successor of the Python-harness adapter (arcnave_agent_p2.py, in git history; Python harness
removed 2026-11-22): the harness runs INSIDE the task container as one static binary (`arc-harness tb`, sandbox backend
"unsafe": the container is the isolation), the model is a hosted API (Qwen Cloud Token Plan) reached from the container.

Bundle folder next to this file (bench/tb/build_bundle_rs.sh makes it):
  bundle/arc-harness         static x86_64-unknown-linux-musl binary
  bundle/config_bench.yaml   make_tb_config.py output
  bundle/skills/             the harness's skills (ARCNAVE_ROOT/skills)
  bundle/cacert.pem          CA roots for the binary's built-in OpenSSL (slim task images have none)
  bundle/VERSION             git commit + date
The model key is read on the HOST from ARCNAVE_TB_KEY_FILE and passed to the harness process as an environment
variable; the harness does not pass its environment on to the commands the model runs.

Earlier cheap bugs this file answers (apps/docs/21-benchmark-diagnosis.md section 3):
  B2  /work was only a symlink to the task directory, so `ls -la /work` showed a bare link and the model took the
      workspace for empty. Now /work is a bind mount when the container allows it; else the symlink stays AND the
      harness runs with the real directory as its workspace, with the file listing under the task (B9).
  B6  result written only at the end: `arc-harness tb` writes it at the start and again at the end.
"""
from __future__ import annotations

import json
import os
import shlex
from pathlib import Path

from harbor.agents.base import BaseAgent
from harbor.agents.capabilities import AgentCapabilities
from harbor.environments.base import BaseEnvironment
from harbor.models.agent.context import AgentContext

BUNDLE = Path(__file__).resolve().parent / "bundle"
REMOTE = "/opt/arcnave"


class ArcnaveRustAgent(BaseAgent):
    # TB 4.0 2026-11-26: cumulative-layout-shift sets [environment] skills_dir, and Harbor refuses an agent without
    # this capability before the trial starts ("does not support skills"). The harness has skills (ARCNAVE_ROOT/skills);
    # setup() copies the task's skills there, as Harbor's BaseAgent doc says ("copy skills from self.skills_dir to
    # the agent's expected location").
    # TB 4.0 2026-11-27: medical-claims-processing declares [[environment.mcp_servers]] (transport "sse") and Harbor
    # refused this agent ("capabilities.mcp_servers"). Harbor hands the servers in self.mcp_servers (MCPServerConfig:
    # name, transport stdio | sse | streamable-http, url, command, args, headers); run() writes them to the harness's
    # user-scope MCP file, as Harbor's claude_code agent writes ~/.claude.json, and the harness connects them
    # (mcp.rs / mcp_http.rs, P0-D). Header values stay ${VAR} placeholders; their values come from mcp_header_env.
    capabilities = AgentCapabilities(skills=True, mcp_servers=True, mcp_http_headers=True)

    @staticmethod
    def name() -> str:
        return "arcnave-harness-rs"

    def version(self) -> str | None:
        return (BUNDLE / "VERSION").read_text().strip() if (BUNDLE / "VERSION").exists() else "rust"

    async def setup(self, environment: BaseEnvironment) -> None:
        await environment.exec(f"mkdir -p {REMOTE}", user="root")
        await environment.upload_dir(BUNDLE, REMOTE)
        r = await environment.exec("pwd", timeout_sec=30)
        wd = (r.stdout or "/").strip().splitlines()[-1] if r.stdout else "/"
        self._task_wd = wd
        q = shlex.quote(wd)
        task_skills = ""
        sd = getattr(self, "skills_dir", None)
        if sd:
            sq = shlex.quote(str(sd))
            r = await environment.exec(
                f"if [ -d {sq} ]; then cp -r {sq}/. {REMOTE}/skills/ && echo TASK_SKILLS=$(ls {sq} | tr '\\n' ' '); "
                f"else echo TASK_SKILLS=missing_dir; fi", user="root", timeout_sec=60)
            task_skills = ((r.stdout or "") + (r.stderr or "")).strip()[-300:]
        # B2: a real /work (bind mount) when the container may mount; else the symlink as before
        r = await environment.exec(
            f"chmod -R a+rX {REMOTE}; chmod a+x {REMOTE}/arc-harness; "
            f"if [ ! -e /work ]; then mkdir -p /work && mount --bind {q} /work 2>/dev/null && echo WORK=bind "
            f"|| {{ rmdir /work 2>/dev/null; ln -s {q} /work && echo WORK=symlink; }}; else echo WORK=exists; fi; "
            f"ARCNAVE_ROOT={REMOTE} {REMOTE}/arc-harness config {REMOTE}/config_bench.yaml >/dev/null && echo HARNESS_OK",
            user="root", timeout_sec=120)
        out = (r.stdout or "") + (r.stderr or "")
        (self.logs_dir / "arcnave_setup.txt").write_text(f"wd={wd}\n{task_skills}\n{out}", encoding="utf-8")
        if "HARNESS_OK" not in out:
            raise RuntimeError(f"arc-harness does not start in this container: {out[-400:]}")
        # TB 4.0 smoke 2026-11-26 (music-harmony): the read tool could not open the task's PDF ("pdfinfo and pdftoppm
        # from poppler-utils"), and the model's own `apt-get install poppler-utils` failed (no `apt-get update`). The
        # desktop app ships poppler next to the harness; a task container has none. Best effort when the image has apt;
        # a failure here never fails the trial. Not only when the task folder has a PDF: in the full run fin-saccr-rwa
        # and biped-contact-dynamics downloaded their PDFs during the task and hit the same error.
        try:
            r = await environment.exec(
                f"if command -v pdftoppm >/dev/null 2>&1; then echo POPPLER=present; "
                f"elif ! command -v apt-get >/dev/null 2>&1; then echo POPPLER=no_apt; "
                f"else (apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq poppler-utils) "
                f">/tmp/arcnave_poppler.log 2>&1; command -v pdftoppm >/dev/null 2>&1 && echo POPPLER=installed "
                f"|| echo POPPLER=install_failed; fi", user="root", timeout_sec=300)
            pop = (r.stdout or "").strip().splitlines()[-1:] or ["POPPLER=unknown"]
        except Exception as e:
            pop = [f"POPPLER=error {type(e).__name__}"]
        with (self.logs_dir / "arcnave_setup.txt").open("a", encoding="utf-8") as f:
            f.write("\n" + pop[0] + "\n")

    async def run(self, instruction: str, environment: BaseEnvironment, context: AgentContext) -> None:
        ilocal = self.logs_dir / "instruction.txt"
        ilocal.write_text(instruction, encoding="utf-8")
        await environment.upload_file(ilocal, "/tmp/arcnave_instruction.txt")
        logs = str(self.environment_logs_dir)
        data = f"{logs}/arcnave_data"
        out = f"{logs}/arcnave_result.json"
        key = Path(os.environ.get("ARCNAVE_TB_KEY_FILE", "~/qwencloud_api_key")).expanduser().read_text().strip()
        env = {"ARCNAVE_ROOT": REMOTE, "ARCNAVE_SANDBOX_BACKEND": "unsafe", "ARCNAVE_ALLOW_UNSAFE_SANDBOX": "1",
               "ARCNAVE_AUTO_APPROVE": "1", "ARCNAVE_DATA_DIR": data, "ARCNAVE_LLM_API_KEY": key,
               "SSL_CERT_FILE": f"{REMOTE}/cacert.pem",
               # the harness tells the model what the container has (TB 2.1: allow_internet = true in all 89)
               "ARCNAVE_SANDBOX_NETWORK": "1" if self._task_allows_internet() else "0"}
        # the harness stops itself a little before Harbor's kill, so its last write step can finish
        t = self._task_agent_timeout()
        deadline = max(60.0, t - max(30.0, t * 0.03)) if t else 0.0
        # a smoke run only (TB 4.0: every task has an 8 h agent timeout): ARCNAVE_TB_DEADLINE_CAP_S shortens the
        # harness's own deadline so the lane can be checked in minutes. Never set for a scored run.
        cap = float(os.environ.get("ARCNAVE_TB_DEADLINE_CAP_S") or 0)
        if cap:
            deadline = min(deadline, cap) if deadline else cap
        wd = getattr(self, "_task_wd", "/work")
        mcp_json = self._mcp_json()
        if mcp_json:
            mlocal = self.logs_dir / "arcnave_mcp.json"
            mlocal.write_text(mcp_json, encoding="utf-8")
            await environment.exec(f"mkdir -p {data}", timeout_sec=30)
            await environment.upload_file(mlocal, f"{data}/mcp.json")
            env.update({k: str(v) for k, v in (getattr(self, "mcp_header_env", None) or {}).items()})
        # /spill (capped tool output, background job output) is a path only read/grep map; make it real for bash too
        # (TB 2.1: 11/89 tasks hit "No such file")
        cmd = (f"mkdir -p {data}/spill && {{ [ -e /spill ] || ln -s {data}/spill /spill 2>/dev/null; true; }} && "
               f"cd {shlex.quote(wd)} && {REMOTE}/arc-harness tb {REMOTE}/config_bench.yaml -- {shlex.quote(wd)} "
               f"/tmp/arcnave_instruction.txt {out} {deadline:.0f} standard 2>&1 | cat > {logs}/arcnave_stdout.txt")
        try:
            await environment.exec(cmd, env=env)
        finally:
            self._fill(context)

    def _mcp_json(self) -> str:
        """The task's MCP servers in the harness's mcpServers shape (mcp.md:113-121, 83-109); "" when there are none."""
        servers = {}
        for m in getattr(self, "mcp_servers", None) or []:
            t = getattr(m, "transport", "sse")
            if t == "stdio":
                servers[m.name] = {"type": "stdio", "command": m.command, "args": list(m.args or [])}
            else:
                e = {"type": "http" if t == "streamable-http" else t, "url": m.url}
                if getattr(m, "headers", None):
                    e["headers"] = dict(m.headers)
                servers[m.name] = e
        return json.dumps({"mcpServers": servers}, indent=2) if servers else ""

    def _task_toml(self) -> dict:
        """The task's task.toml, read through the trial config Harbor writes next to the agent logs ({} if unknown)."""
        try:
            import tomllib
            trial = json.loads((self.logs_dir.parent / "config.json").read_text(encoding="utf-8"))
            return tomllib.loads((Path(trial["task"]["path"]) / "task.toml").read_text(encoding="utf-8"))
        except Exception:
            return {}

    def _task_agent_timeout(self) -> float:
        """The task's own agent timeout (task.toml [agent] timeout_sec); ARCNAVE_TB_DEADLINE_S when the file is not
        found (0 = unknown: the harness then has no wall limit and Harbor's kill ends it)."""
        try:
            return float(self._task_toml().get("agent", {}).get("timeout_sec") or os.environ.get("ARCNAVE_TB_DEADLINE_S") or 0)
        except Exception:
            return 0.0

    def _task_allows_internet(self) -> bool:
        toml = self._task_toml()
        for table in [toml] + [v for v in toml.values() if isinstance(v, dict)]:
            if "allow_internet" in table:
                return bool(table["allow_internet"])
        return True

    def _fill(self, context: AgentContext) -> None:
        p = self.logs_dir / "arcnave_result.json"
        if not p.exists():
            return
        try:
            r = json.loads(p.read_text(encoding="utf-8"))
        except Exception:
            return
        context.n_input_tokens = int(r.get("prompt_tokens") or 0)
        context.n_output_tokens = int(r.get("completion_tokens") or 0)
        context.n_cache_tokens = int(r.get("cached_tokens") or 0)
        context.metadata = {k: r.get(k) for k in ("steps", "tool_calls", "reasoning_tokens", "stopped_by", "wall_s",
                                                  "error", "http_400", "context_overflow", "llm_base_url", "model",
                                                  "workdir", "deadline_s")}

    def populate_context_post_run(self, context: AgentContext) -> None:
        self._fill(context)
