"""Runs inside the Harness-Bench harness image at the start of a trial (entrypoint.sh): the base config baked into the
image + the controller's per-trial config.json -> the config `arc-harness tb` reads. Standard library only (the base
config is written as JSON, which is YAML too). Prints the harness effort name for the benchmark's thinking level.

usage: render_runtime_config.py <base config (JSON)> <HARNESSBENCH_CONFIG> <out>
config.json keys (written by the "arcnave" branch of tools/harness_runtime.py render_harness_config):
  base_url, model, max_tokens, temperature, context_window, max_turns, thinking
"""
import json, sys

base = json.load(open(sys.argv[1], encoding="utf-8"))
trial = json.load(open(sys.argv[2], encoding="utf-8"))

base["llm"]["base_url"] = str(trial["base_url"]).rstrip("/")
base["llm"]["model"] = trial["model"]
base["llm"]["temperature"] = float(trial.get("temperature", 1.0))
# the benchmark's input-context threshold (paper: 200K): the harness compacts before it, not at the model's own window
base["llm"]["max_model_len"] = int(trial.get("context_window") or base["llm"].get("max_model_len") or 200000)
# The controller's proxy counts every model request and refuses request max_turns + 1 (HTTP 400). The harness's own
# step limit sits 5 below it: after its budget stop it still needs one write-only step and the final answer, and a
# compaction or a retried request counts as a request too.
turns = int(trial.get("max_turns") or 150)
base["budget"]["max_steps"] = max(1, turns - 5)
cap = int(trial.get("max_tokens") or 32768)
for e in base.get("efforts", {}).values():
    e["max_tokens"] = min(int(e.get("max_tokens") or cap), cap)
    e["max_steps"] = 0
    e["subagents_allowed"] = 0
json.dump(base, open(sys.argv[3], "w", encoding="utf-8"), indent=1)
# benchmark thinking level -> harness effort name (the app's four efforts: light / standard / high / ultra)
print({"off": "light", "minimal": "light", "low": "light", "medium": "standard", "high": "high", "xhigh": "ultra"}
      .get(str(trial.get("thinking") or "high"), "high"))
