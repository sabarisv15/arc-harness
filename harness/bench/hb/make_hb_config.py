"""Base config for the Harness-Bench harness image = the desktop app's config.desktop.yaml with only what the
benchmark's trial container and its controlled profile need changed (same idea as bench/tb/make_tb_config.py).
Written as JSON (valid YAML) so the image needs no YAML library to fill in the per-trial values.

usage: make_hb_config.py <config.desktop.yaml> <out config_hb.yaml> [picker row id, default qwen3.8-flash]
Harness-Bench rules these lines follow (its docker/README.md "Harness OCI contract", tools/harness_runtime.py):
  - the trial container is the isolation: read-only root, /workspace + /state + /tmp writable, no route out except the
    controller's model proxy; "User profiles, memory, MCP servers, plugins, skills, subagents and public web tools are
    disabled in the controlled core profile".
  - model URL, model name, turn limit, context window and output cap come per trial (render_runtime_config.py).
"""
import json, sys, yaml

d = yaml.safe_load(open(sys.argv[1], encoding="utf-8"))
model = sys.argv[3] if len(sys.argv) > 3 else "qwen3.8-flash"
rows = {m["id"]: m for m in d.get("models") or []}
if model not in rows:
    sys.exit(f"model {model!r} is not a picker row (rows: {sorted(rows)})")
d["llm"].update(rows[model]["llm"])            # template and sampling of the row; URL and model are set per trial
d["llm"]["api_key_file"] = ""                  # the key never enters the container (ARCNAVE_LLM_API_KEY placeholder)
d.pop("models", None); d.pop("default_model", None)
sb = d["sandbox"]
sb["backend"] = "unsafe"                       # the trial container is the sandbox
sb["network"] = False                          # no internet in a trial: the prompt must not promise it
for k in ("native_isolation", "wsl_distro", "wsl_private_tmp", "wsl_fail_if_unavailable"):
    sb.pop(k, None)
# the container's own limits apply (4 GB, 2 CPUs, 512 processes); the harness's desktop limits are set far above them
# (TB B5: the 300 s CPU limit killed a task's own long job)
sb["cpu_seconds"] = 10_000_000
sb["memory_mb"] = 4_000_000
sb["max_file_mb"] = 4_000_000
d.pop("browser", None)                         # the Windows Playwright path does not exist in the image
d["web"]["fetch_enabled"] = False              # public web tools are off in the controlled profile
d["web"]["search_url"] = ""
d["web"]["search_start_cmd"] = []; d["web"]["search_stop_cmd"] = []
d["fixes"]["background_exec"] = True           # desktop: off only because its bwrap backend had no background jobs
d["offline_mode"] = False                      # no cloud calls is the desktop's meaning; the model proxy is the "cloud" here
d.setdefault("gates", {})["always_ask"] = []   # headless: nobody answers an always-ask prompt
for k in ("port", "host", "hooks"):
    d.pop(k, None)
d["workspace_files"] = True                    # the task's seed files are listed in the first message (TB B9)
d["budget"]["max_wall_s"] = 0                  # the controller owns the task deadline (it is not passed to a harness)
json.dump(d, open(sys.argv[2], "w", encoding="utf-8"), indent=1)
print(json.dumps({k: d[k] for k in ("llm", "sandbox", "web", "budget")}, indent=1))
