# TB container lane config = the desktop app config (owner's latest decisions, D:\arcnave-local\harness\config.desktop.yaml)
# with only what the container needs changed. Usage: make_tb_config.py <config.desktop.yaml> <out config_bench.yaml>
import sys, yaml
d = yaml.safe_load(open(sys.argv[1], encoding="utf-8"))
d["sandbox"]["backend"] = "unsafe"            # the task container is the sandbox (the adapter sets the same env)
d["sandbox"]["network"] = True                # the adapter passes the task's allow_internet (ARCNAVE_SANDBOX_NETWORK)
d.pop("browser", None)                        # the Windows Playwright path does not exist in the container
d["llm"]["base_url"] = "http://172.17.0.1:8000/v1"   # tb_run.py sets the gateway URL through env anyway
d["fixes"]["background_exec"] = True          # desktop: off only because bwrap had no background jobs; V needs it
d["offline_mode"] = False                     # else load_settings forces network off and the prompt says "no internet"
d["web"]["fetch_enabled"] = True
d["gates"]["always_ask"] = []                 # headless: nobody answers an always-ask prompt
for k in ("port", "host", "workspace_files"):
    d.pop(k, None)
yaml.safe_dump(d, open(sys.argv[2], "w", encoding="utf-8"), sort_keys=False, allow_unicode=True)
print(yaml.safe_dump({k: d[k] for k in ("llm", "sandbox", "fixes", "offline_mode", "web", "efforts")}, sort_keys=False))
