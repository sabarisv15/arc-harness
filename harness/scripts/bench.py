#!/usr/bin/env python3
"""Measure tok/s, TTFT and thinking behaviour of the served model, per reasoning_effort.
Usage: python3 scripts/bench.py [--base http://127.0.0.1:8000/v1] [--model qwen3.8-27b] [--concurrency 1,4,8]
"""
import argparse, asyncio, json, os, statistics, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
if not os.environ.get("ARCNAVE_CONFIG") and os.path.exists(os.path.join(ROOT, "config.yaml")):
    os.environ["ARCNAVE_CONFIG"] = os.path.join(ROOT, "config.yaml")
from harness.llm import VLLMClient

PROMPTS = {
  "code": "Write a Python function that parses a CSV of student marks and returns the top 3 students per subject. Include a docstring and a small test.",
  "prose": "Explain Newton's three laws of motion for a Class 9 student in about 300 words with one everyday example each.",
  "tamil": "நியூட்டனின் மூன்று விதிகளையும் 9-ஆம் வகுப்பு மாணவருக்கு எளிய தமிழில் 200 வார்த்தைகளில் விளக்கவும்.",
  "mcq": "A body of mass 2 kg accelerates at 3 m/s^2. Net force? Options: 1) 6 N 2) 1.5 N 3) 5 N 4) 0.67 N. End with 'Final answer: <option>'.",
}

async def one(c, name, prompt, effort, budget):
    t0=time.time(); ttft=None; n_r=0; n_c=0; res=None
    async for ev in c.stream([{"role":"user","content":prompt}], reasoning_effort=effort, thinking_budget=budget, max_tokens=budget+2048):
        if ev["type"] in ("reasoning","content") and ttft is None: ttft=time.time()-t0
        if ev["type"]=="done": res=ev["result"]
    dt=time.time()-t0
    toks=res.completion_tokens or 0
    return dict(name=name, effort=effort, ttft=round(ttft or 0,2), wall=round(dt,1), completion=toks, reasoning=res.reasoning_tokens, tps=round(toks/max(0.001,dt-(ttft or 0)),1))

async def main():
    ap=argparse.ArgumentParser(); ap.add_argument("--base", default=os.environ.get("ARCNAVE_LLM_BASE_URL","http://127.0.0.1:8000/v1")); ap.add_argument("--model", default=os.environ.get("ARCNAVE_LLM_MODEL","qwen3.8-27b")); ap.add_argument("--concurrency", default="1,4"); ap.add_argument("--efforts", default="low,medium,xhigh")
    a=ap.parse_args(); c=VLLMClient(base_url=a.base, model=a.model)
    print("models:", c.models_sync())
    rows=[]
    for eff in a.efforts.split(","):
        budget={"low":2048,"medium":6000,"xhigh":24000}[eff]
        for name,p in PROMPTS.items():
            r=await one(c,name,p,eff,budget); rows.append(r); print(json.dumps(r))
    print("\nsingle-stream tok/s by effort:", {e: round(statistics.mean([r["tps"] for r in rows if r["effort"]==e]),1) for e in a.efforts.split(",")})
    print("thinking tokens by effort:", {e: int(statistics.mean([r["reasoning"] for r in rows if r["effort"]==e])) for e in a.efforts.split(",")})
    for conc in [int(x) for x in a.concurrency.split(",") if int(x)>1]:
        t0=time.time(); rs=await asyncio.gather(*[one(c,"code",PROMPTS["code"],"low",2048) for _ in range(conc)]); dt=time.time()-t0
        tot=sum(r["completion"] for r in rs); print(f"concurrency {conc}: aggregate {round(tot/dt,1)} tok/s, per-stream {round(statistics.mean(r['tps'] for r in rs),1)} tok/s, ttft p50 {statistics.median(r['ttft'] for r in rs)}s")
asyncio.run(main())
