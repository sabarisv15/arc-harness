"""Harbor agent for Phase 2 re-runs: same as bench_public/terminal_bench/arcnave_agent.py (the full89 baseline
adapter, harness running inside the task container, unsafe backend, vLLM on the docker host), but the uploaded bundle
carries the committed phase2 harness (bench/phase2/tb/build_bundle.sh). Launched by bench/phase2/tb/run_tb.sh.
"""
from __future__ import annotations

import json
import os
import shlex
from pathlib import Path

from harbor.agents.base import BaseAgent
from harbor.environments.base import BaseEnvironment
from harbor.models.agent.context import AgentContext

BUNDLE = Path(__file__).resolve().parent / "bundle"
REMOTE = "/opt/arcnave"


class ArcnaveHarnessAgentP2(BaseAgent):
    @staticmethod
    def name() -> str:
        return "arcnave-harness"

    def version(self) -> str | None:
        return (BUNDLE / "VERSION").read_text().strip() if (BUNDLE / "VERSION").exists() else "phase2"

    async def setup(self, environment: BaseEnvironment) -> None:
        await environment.exec(f"mkdir -p {REMOTE}", user="root")
        await environment.upload_dir(BUNDLE, REMOTE)
        # files benchmarks (WorkBuddy, JobBench): their answers are public on Hugging Face, so keep the agent away from
        # those hosts (Harness² docs, "Web access"; same as the h2 pilot's files_bench.py). Off for TB.
        block = os.environ.get("ARCNAVE_TB_BLOCK_HOSTS", "").strip()
        if block:
            await environment.exec(f"echo {shlex.quote('0.0.0.0 ' + block)} >> /etc/hosts", user="root", timeout_sec=30)
        # the harness brings what its own tools run on, as Claude Code ships its own ripgrep (CC1-22-10): view_pages and
        # the PDF readers need poppler (pdftoppm/pdfinfo/pdftotext); WorkBuddy office images (python:3.12-slim) lack it.
        # Off for TB (the baseline runs keep the task images as they are).
        deps = os.environ.get("ARCNAVE_TB_TOOL_DEPS", "").strip()
        if deps:
            await environment.exec(
                "command -v pdftoppm >/dev/null || { apt-get update -qq && DEBIAN_FRONTEND=noninteractive "
                f"apt-get install -y -qq --no-install-recommends {deps}; }} >/dev/null 2>&1 || true",
                user="root", timeout_sec=300)
        r = await environment.exec("pwd", timeout_sec=30)
        wd = (r.stdout or "/").strip().splitlines()[-1] if r.stdout else "/"
        self._task_wd = wd
        # the harness addresses its workspace as /work; point it at the task's working directory
        await environment.exec(f"[ -e /work ] || ln -s {shlex.quote(wd)} /work; chmod -R a+rX {REMOTE}; "
                               f"{REMOTE}/python/bin/python3 -c 'import yaml, sqlite3; print(\"py ok\")'",
                               user="root", timeout_sec=120)

    async def run(self, instruction: str, environment: BaseEnvironment, context: AgentContext) -> None:
        ilocal = self.logs_dir / "instruction.txt"
        ilocal.write_text(instruction, encoding="utf-8")
        await environment.upload_file(ilocal, "/tmp/arcnave_instruction.txt")
        model = (self.model_name or "qwen3.8-27b").split("/")[-1]
        out = f"{self.environment_logs_dir}/arcnave_result.json"
        env = {"ARCNAVE_CONFIG": f"{REMOTE}/harness_root/bench/config_bench.yaml",
               "ARCNAVE_SANDBOX_BACKEND": "unsafe", "ARCNAVE_ALLOW_UNSAFE_SANDBOX": "1", "ARCNAVE_AUTO_APPROVE": "1",
               "ARCNAVE_DATA_DIR": f"{self.environment_logs_dir}/arcnave_data", "PYTHONDONTWRITEBYTECODE": "1",
               # fix U: the harness tells the model what the container has (TB 2.1: allow_internet = true in all 89)
               "ARCNAVE_SANDBOX_NETWORK": "1" if self._task_allows_internet() else "0"}
        # fixes-v1 smoke/full test: forward the flag switches from the host process (ARCNAVE_FIXES_ALL, ARCNAVE_FIX_<FLAG>)
        env.update({k: v for k, v in os.environ.items() if k == "ARCNAVE_FIXES_ALL" or k.startswith("ARCNAVE_FIX_")})
        # bundles built from commits before phase2-1d have no --deadline-s (harness keeps config max_wall_s)
        has_deadline = "--deadline-s" in (BUNDLE / "tb_run.py").read_text(encoding="utf-8")
        deadline = f"--deadline-s {self._task_agent_timeout()} " if has_deadline else ""
        # /spill (capped tool output, background job output) is a path only read/grep map; bash in the container
        # could not open it (TB 2.1: 11/89 tasks hit "No such file", caffe-cifar-10 lost its build log). Make it real,
        # as /work is: Claude reads a background task's output file directly (CC1-15-19)
        data = f"{self.environment_logs_dir}/arcnave_data"
        cmd = (f"mkdir -p {data}/spill && {{ [ -e /spill ] || ln -s {data}/spill /spill 2>/dev/null; true; }} && cd /work && "
               f"{REMOTE}/python/bin/python3 {REMOTE}/tb_run.py --instruction-file /tmp/arcnave_instruction.txt "
               f"--out {out} --model {shlex.quote(model)} {deadline}"
               f"2>&1 | cat > {self.environment_logs_dir}/arcnave_stdout.txt")   # whole stdout (was the last 20 KB)
        try:
            await environment.exec(cmd, env=env)
        finally:
            if os.environ.get("ARCNAVE_TB_SAVE_DELIVERABLES") == "1":
                # JobBench is judged from the files the agent made (h2 pilot judge_jb.py reads agent/h2_deliverables.tgz);
                # a read-only copy, the verifier still runs on the untouched container. Same find/tar as the h2 pilot.
                logs = self.environment_logs_dir
                grab = ("cd /work && find . -xdev -type f -newer /tmp/arcnave_instruction.txt "
                        "-not -path './.skills/*' -not -path './.arc/*' -not -path '*/__pycache__/*' -size -5M "
                        f"2>/dev/null | head -100 > {logs}/h2_deliverables.txt; "
                        f"tar czf {logs}/h2_deliverables.tgz -T {logs}/h2_deliverables.txt 2>/dev/null || true")
                try:
                    await environment.exec(grab, timeout_sec=120)
                except Exception:
                    pass
            self._fill(context)

    def _task_toml(self) -> dict:
        """The task's task.toml, read through the trial config Harbor writes next to the agent logs ({} if unknown)."""
        try:
            import tomllib
            trial = json.loads((self.logs_dir.parent / "config.json").read_text(encoding="utf-8"))
            return tomllib.loads((Path(trial["task"]["path"]) / "task.toml").read_text(encoding="utf-8"))
        except Exception:
            return {}

    def _task_agent_timeout(self) -> float:
        """The task's own agent timeout (task.toml [agent] timeout_sec). Harbor enforces the same value; 0 = unknown
        (the harness then uses its config)."""
        try:
            return float(self._task_toml().get("agent", {}).get("timeout_sec") or 0)
        except Exception:
            return 0.0

    def _task_allows_internet(self) -> bool:
        """allow_internet from task.toml, in whichever table it sits; True when the file says nothing (TB 2.1 default)."""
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
        context.metadata = {k: r.get(k) for k in ("steps", "tool_calls", "reasoning_tokens", "stopped_by", "wall_s",
                                                  "error", "http_400", "context_overflow", "llm_base_url", "workdir")}

    def populate_context_post_run(self, context: AgentContext) -> None:
        self._fill(context)
