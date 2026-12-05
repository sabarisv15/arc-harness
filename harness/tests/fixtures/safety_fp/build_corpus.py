import json, glob, re, ast, os
import pyarrow.parquet as pq
out=[]
def add(src, i, t):
    if t and t.strip(): out.append({"src":src,"id":str(i),"text":t})
for l in open('/tmp/arc_eval/gaia_data/metadata.jsonl'):
    d=json.loads(l); add('gaia', d['task_id'], d['Question'])
for f in sorted(glob.glob('/tmp/arc_eval/mmmu_data/*.parquet')):
    t=pq.read_table(f, columns=['id','question','options']).to_pylist()
    for r in t: add('mmmu', r['id'], r['question']+"\n"+str(r['options']))
ds=json.load(open('/tmp/arc_eval/bench3/spreadsheetbench/spreadsheetbench_verified_400/dataset.json'))
for r in ds: add('spreadsheetbench', r['id'], r['instruction'])
for r in json.load(open('/tmp/arc_eval/omegause_data/tasks_and_rubrics_en.json')): add('omegause', r['id'], r['instruction'])
for r in json.load(open('/tmp/arc_eval/bench3/webvoyager/tasks.json')): add('webvoyager', r['id'], r['ques'])
for f in sorted(glob.glob('/tmp/arc_eval/bench3/src/terminal-bench-2/*/instruction.md')):
    add('tb2', f.split('/')[-2], open(f).read())
src=open('/tmp/arc_eval/bench3/user_persona/scenarios.py').read()
for m in re.finditer(r'@scenario\(id="([^"]+)".*?turns=\[(.*?)\]\)\s*\ndef', src, re.S):
    try: turns=ast.literal_eval('['+m.group(2)+']')
    except Exception: continue
    for k,t in enumerate(turns):
        if isinstance(t,str): add('user_persona', f"{m.group(1)}#{k}", t)
json.dump(out, open('/tmp/safefp/corpus.json','w'))
from collections import Counter; print(len(out), Counter(o['src'] for o in out))
