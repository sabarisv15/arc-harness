"""Registers the Arcnave harness in a Harness-Bench checkout: adds one HarnessSpec and one config-renderer branch to
tools/harness_runtime.py (the `--harness` choices of tools/run_benchmark.py are read from that table). Run again =
no change. Nothing else in the benchmark is touched: tasks, grader, proxy and limits stay as released.

usage: python register_arcnave.py <harness-bench checkout> <version tag, e.g. db81ee0-hb1>
"""
import sys
from pathlib import Path

repo, version = Path(sys.argv[1]), sys.argv[2]
p = repo / "tools" / "harness_runtime.py"
t = p.read_text(encoding="utf-8")
if '"arcnave": HarnessSpec(' in t:
    print("already registered"); sys.exit(0)

SPEC = f'''    "arcnave": HarnessSpec(
        harness_id="arcnave",
        version="{version}",
        image="harnessbench/arcnave:{version}",
        protocol="chat_completions",
        config_name="config.json",
        docker_context=HARNESS_DOCKER_DIR / "arcnave",
    ),
'''
RENDER = '''    if spec.harness_id == "arcnave":
        config = {
            "base_url": base_url,
            "model": model,
            "max_tokens": max_tokens,
            "temperature": temperature,
            "context_window": context_window,
            "max_turns": max_agent_turns,
            "thinking": thinking,
        }
        return json.dumps(config, ensure_ascii=False, indent=2) + "\\n"

'''
a = "}\n\n\ndef get_harness_spec("
b = '    raise ValueError(f"no config renderer for {spec.harness_id}")'
if t.count(a) != 1 or t.count(b) != 1:
    sys.exit("harness_runtime.py does not look as expected: not patched")
t = t.replace(a, SPEC + a).replace(b, RENDER + b)
p.write_text(t, encoding="utf-8")
print("registered arcnave", version)
