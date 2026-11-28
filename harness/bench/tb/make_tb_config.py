# TB container lane config = the desktop app config (owner's latest decisions, harness/config.desktop.yaml) with only
# what a task container needs changed. 2026-11-26 version for the Rust harness (`arc-harness tb`).
# Usage: make_tb_config.py <config.desktop.yaml> <out config_bench.yaml> [picker row id, default qwen3.8-flash]
# Each change names the earlier cheap bug it answers (apps/docs/21-benchmark-diagnosis.md section 3).
import sys, yaml
d = yaml.safe_load(open(sys.argv[1], encoding="utf-8"))
model = sys.argv[3] if len(sys.argv) > 3 else "qwen3.8-flash"
rows = {m["id"]: m for m in d.get("models") or []}
if model == "vllm":
    # A self-hosted vLLM endpoint (2026-11-26 TB 4.0 on nvidia/Qwen3.8-Flash-Next-FP4-Local): TB_VLLM_URL (…/v1),
    # TB_VLLM_MODEL (served name), TB_VLLM_CTX (window). Template and sampling = what the app used with this model
    # on the VM (config.desktop.yaml history: template qwen, the Flash-Next card's thinking values 1.0 / 0.95 /
    # top_k 20 / min_p 0); the other llm keys stay the desktop base section's (the app's vLLM lane).
    import os
    rows[model] = {"llm": {"base_url": os.environ["TB_VLLM_URL"], "model": os.environ["TB_VLLM_MODEL"],
                           "template": "qwen", "temperature": 1.0, "top_p": 0.95, "top_k": 20, "min_p": 0.0,
                           "max_model_len": int(os.environ.get("TB_VLLM_CTX", "262144")),
                           # The model VM is Spot: a preemption takes the endpoint away for 15 to 20 min (VM start +
                           # model load). The harness's retry wait is 0.5 s doubling to 32 s (llm.rs), so the desktop
                           # value 10 gives up after ~160 s. 60 tries ride out about 30 min of "connection refused"
                           # (model loading) and longer while the VM itself is down (each try then takes ~2 min).
                           "max_retries": int(os.environ.get("TB_VLLM_RETRIES", "60"))}}
if model not in rows:
    sys.exit(f"model {model!r} is not a picker row (rows: {sorted(rows)})")
d["llm"].update(rows[model]["llm"])            # the CLI runs on the llm section; the picker is the API's
d["llm"]["api_key_file"] = ""                  # the key comes in ARCNAVE_LLM_API_KEY (never written into the container)
d.pop("models", None); d.pop("default_model", None)
# Thinking cap per call (llm.max_thinking_tokens = Claude Code MAX_THINKING_TOKENS; Model Studio `thinking_budget`).
# 2026-11-26: three TB tasks were lost to single calls of 499 to 1,020 s of thinking (24,549 to 34,770 tokens).
# 16,000: Anthropic extended thinking, "For complex tasks, start with a larger budget of 16,000 tokens or more";
# above 32k "produces long-running requests that can hit system timeouts".
d["llm"]["max_thinking_tokens"] = int(sys.argv[4]) if len(sys.argv) > 4 else 16000
sb = d["sandbox"]
sb["backend"] = "unsafe"                       # the task container is the sandbox (the adapter sets the same env)
sb["network"] = True                           # the adapter passes the task's allow_internet (ARCNAVE_SANDBOX_NETWORK)
for k in ("native_isolation", "wsl_distro", "wsl_private_tmp", "wsl_fail_if_unavailable"):
    sb.pop(k, None)
# B5: the harness's own sandbox limits (CPU 300 s, address space 4 GB, file 2 GB) also applied inside the task
# container and on background jobs (TB feal-linear killed at 300.2 s, 4 GB MemoryError). The task's limits are the
# container's (task.toml cpus / memory_mb); these are set far above them.
sb["cpu_seconds"] = 10_000_000
sb["memory_mb"] = 4_000_000
sb["max_file_mb"] = 4_000_000
d.pop("browser", None)                         # the Windows Playwright path does not exist in the container
d["web"]["search_url"] = ""                    # no SearXNG in the container: web_search is not offered (not a dead tool)
d["web"]["search_start_cmd"] = []; d["web"]["search_stop_cmd"] = []
d["web"]["fetch_enabled"] = True               # B1: web_fetch works in the container (Rust: no httpx to miss)
d["fixes"]["background_exec"] = True           # desktop: off only because bwrap had no background jobs; V needs it
d["offline_mode"] = False                      # else load_settings forces network off and the prompt says "no internet"
d.setdefault("gates", {})["always_ask"] = []   # headless: nobody answers an always-ask prompt
for k in ("port", "host", "hooks"):
    d.pop(k, None)
# P0-A turn-limit (Agent SDK "Defaults: no max turns, no max budget"; Terminal-Bench sets only a time limit). TB 4.0
# 2026-11-27: the 600K token budget stopped rs-archive-clone, uefi-bootkit, takens-embedding-lean and biped attempt 1
# with 4 to 6.6 h of the 8 h unused. The task's own time limit is the bound; TB_TOKEN_BUDGET puts a cap back.
import os as _os
d["budget"]["max_total_tokens"] = int(_os.environ.get("TB_TOKEN_BUDGET", "0"))
d["workspace_files"] = True                    # B9: the old TB config dropped the workspace listing (path-tracing never saw /app/orig)
yaml.safe_dump(d, open(sys.argv[2], "w", encoding="utf-8"), sort_keys=False, allow_unicode=True)
print(yaml.safe_dump({k: d[k] for k in ("llm", "sandbox", "offline_mode", "web", "workspace_files")}, sort_keys=False))
