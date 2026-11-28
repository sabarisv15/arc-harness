"""Cost of a run on a Claude model from the adapter's own usage log (tools/model-adapter/adapter_usage.jsonl): the
Anthropic usage of every call (input, cache_read, cache_write, output), priced per call.

usage: python haiku_cost.py adapter_usage.jsonl [model, default claude-haiku-5-5]
Prices: platform.claude.com/docs/en/about-claude/pricing (read 2026-11-26), USD per million tokens. Claude Haiku 5.5 is
priced by prompt length: a request whose prompt (input + cache reads + cache writes) is over 100,000 tokens pays the
higher row for all of its tokens. Cache writes are the 5-minute kind (the adapter sends cache_control ephemeral)."""
import json, sys

PRICE = {"claude-haiku-5-5": {False: (0.10, 0.125, 0.01, 0.50), True: (0.50, 0.625, 0.05, 2.50)},
         "claude-sonnet-5-5": {False: (2.0, 2.5, 0.10, 10.0), True: (2.0, 2.5, 0.10, 10.0)},
         "claude-opus-5-5": {False: (4.0, 5.0, 0.20, 20.0), True: (4.0, 5.0, 0.20, 20.0)}}
model = sys.argv[2] if len(sys.argv) > 2 else "claude-haiku-5-5"
t = dict(calls=0, big=0, inp=0, rd=0, wr=0, out=0, usd=0.0, usd_big=0.0, no_read=0, errors=0)
for line in open(sys.argv[1], encoding="utf-8"):
    try:
        e = json.loads(line)
    except ValueError:
        continue
    if "error" in e:
        t["errors"] += 1
        continue
    u = (e.get("usage") or {}).get("anthropic")
    if not u or e.get("model") != model:
        continue
    out = int((e["usage"].get("completion_tokens")) or 0)
    prompt = u["input"] + u["cache_read"] + u["cache_write"]
    big = prompt > 100_000
    pi, pw, pr, po = PRICE[model][big]
    usd = (u["input"] * pi + u["cache_write"] * pw + u["cache_read"] * pr + out * po) / 1e6
    t["calls"] += 1; t["big"] += big; t["inp"] += u["input"]; t["rd"] += u["cache_read"]; t["wr"] += u["cache_write"]
    t["out"] += out; t["usd"] += usd; t["usd_big"] += usd if big else 0; t["no_read"] += (u["cache_read"] == 0)
p = max(1, t["inp"] + t["rd"] + t["wr"])
print(f"{model}: {t['calls']} calls ({t['big']} with a prompt over 100K, {t['no_read']} with no cache read), "
      f"adapter error records {t['errors']}")
print(f"prompt {p:,} tokens: cache read {100 * t['rd'] / p:.1f}%, cache write {100 * t['wr'] / p:.1f}%, "
      f"uncached {100 * t['inp'] / p:.1f}%; output {t['out']:,}")
print(f"cost ${t['usd']:.2f} (of it ${t['usd_big']:.2f} in calls over 100K)")
