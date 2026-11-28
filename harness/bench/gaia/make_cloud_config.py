"""config.cloud.yaml for the bench VM = the desktop app's config.desktop.yaml (same prompt, tools, skills, budgets,
efforts), with only what a headless Linux VM needs changed. 2026-11-26 version for the Rust harness (~/arc/harness):

- sandbox: bwrap instead of native + WSL (the WSL-only keys go).
- model: the picker row named on the command line becomes default_model AND the base llm section (uploads and anything
  that reads the base section use it too). Without this a request would run on the desktop default, Claude Sonnet
  through the adapter on 127.0.0.1:18100, which does not exist on the VM.
- web: SearXNG is started by start_searxng.sh, not wsl.exe.
- gates.always_ask: empty. With ARCNAVE_AUTO_APPROVE=1 an always_ask action (bash text matching `mail ` / deleting
  under docs/ or uploads/) is still asked, and the API's approval wait has no time limit: with nobody to answer, the
  task would hang until the driver's timeout. Runs 1 and 2 logged 10 and 19 such "send:" prompts (curl loops).
  This is a measurement setting, not a product change."""
import sys
from pathlib import Path

import yaml

H = Path.home() / "arc" / "harness"
model = sys.argv[1] if len(sys.argv) > 1 else "qwen3.8-flash"
c = yaml.safe_load((H / "config.desktop.yaml").read_text(encoding="utf-8"))
rows = {m["id"]: m for m in c.get("models") or []}
if model not in rows:
    sys.exit(f"model {model!r} is not a picker row in config.desktop.yaml (rows: {sorted(rows)})")
c["default_model"] = model
c["llm"].update(rows[model]["llm"])
c["sandbox"]["backend"] = "bwrap"
for k in ("native_isolation", "wsl_distro", "wsl_private_tmp", "wsl_fail_if_unavailable"):
    c["sandbox"].pop(k, None)
c["browser"]["python"] = ""                # check_page is not offered (fixes.claude_tools_only)
c["web"]["search_start_cmd"] = []          # start_searxng.sh starts SearXNG as its own user
c["web"]["search_stop_cmd"] = []
c.setdefault("gates", {})["always_ask"] = []
# 2026-11-26 harness-gap fixes for unattended runs, each from Claude's docs (bench\attribution-20261126.md):
# (1) Stop hook that checks the final answer's form (Claude Code hooks: a Stop hook that exits 2 sends the agent back
#     to work; best-practices "Give Claude a check to run"). 6 of run 3's 33 lost answers had the right value in the
#     wrong form.
#     GAIA_NO_HOOK=1 leaves it out: a run that compares models keeps run 3's setup (which had no hook).
import os
if os.environ.get("GAIA_NO_HOOK") != "1":
    c["hooks"] = {"Stop": [{"hooks": [{"type": "command", "command": f"python3 {Path.home() / 'gaia_stop_hook.py'}", "timeout": 60}]}]}
    # GH1-20-200 / ENG1-04-07: a judge should be a model other than the one under test (self-evaluation is lenient).
    # The hook reads GAIA_HOOK_MODEL from the harness's environment at run time; its default is gaia_stop_hook.py's
    # HOOK_MODEL_DEFAULT (kept equal here). A warning, not a stop: run 3's measured setup used the same model.
    judge = os.environ.get("GAIA_HOOK_MODEL", "qwen3.8-flash")
    if judge == model:
        print(f"WARNING: the Stop-hook judge model ({judge}) is the agent model; set GAIA_HOOK_MODEL to another picker "
              "row in the harness's environment (GH1-20-200)", file=sys.stderr)
# (2) A turn limit (Claude Code --max-turns: "No limit by default"; Agent SDK agent loop: "Without limits, the loop
#     runs until Claude finishes on its own ... can run long on open-ended prompts", example "max_turns=30  # Prevent
#     runaway sessions"). The docs give no value for long research tasks; 200 is from run 3: no right answer needed
#     more than 154 model calls. A turn limit alone would not have ended run 3's 2 h 50 min question (136 slow calls),
#     so the harness's own wall limit is set too: 7,200 s, above the slowest right answer (4,553 s).
c["budget"]["max_steps"] = 200
c["budget"]["max_wall_s"] = 7200
(H / "config.cloud.yaml").write_text(yaml.safe_dump(c, sort_keys=False, allow_unicode=True), encoding="utf-8")
print("wrote", H / "config.cloud.yaml", "model", c["llm"]["model"], "at", c["llm"]["base_url"])
