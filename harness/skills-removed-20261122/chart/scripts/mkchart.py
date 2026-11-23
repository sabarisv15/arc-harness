#!/usr/bin/env python3
import sys, csv, argparse, html
ap=argparse.ArgumentParser(); ap.add_argument('src'); ap.add_argument('dst'); ap.add_argument('--kind',default='bar'); ap.add_argument('--title',default=''); ap.add_argument('--ylabel',default=''); ap.add_argument('--xlabel',default='')
a=ap.parse_args()
rows=[r for r in csv.reader(open(a.src, encoding='utf-8')) if any(c.strip() for c in r)]
if len(rows) < 2 or len(rows[0]) < 2:
    sys.exit(f'error: {a.src} needs a header row and at least one data row with a label and one value column')
hdr, data = rows[0], rows[1:]
data=[r + [''] * (len(hdr) - len(r)) for r in data]          # a short row keeps its columns in place
def num(x):
    try: return float(str(x).replace(',', '').strip() or 0)
    except ValueError: sys.exit(f'error: {x!r} is not a number (column values must be numbers; labels go in the first column)')
labels=[r[0] for r in data]; series={hdr[j]: [num(r[j]) for r in data] for j in range(1,len(hdr))}
try:
    if __import__('os').environ.get('ARCNAVE_STDLIB_ONLY'): raise ImportError
    import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
    fig,ax=plt.subplots(figsize=(8,4.5),dpi=120)
    if a.kind=='pie': ax.pie(list(series.values())[0], labels=labels, autopct='%1.0f%%')
    elif a.kind=='line':
        for k,v in series.items(): ax.plot(labels,v,marker='o',label=k)
    elif a.kind=='scatter':
        for k,v in series.items(): ax.scatter(labels,v,label=k)
    else:
        import numpy as np; x=np.arange(len(labels)); w=0.8/max(1,len(series))
        for i,(k,v) in enumerate(series.items()): ax.bar(x+i*w,v,w,label=k)
        ax.set_xticks(x+w*(len(series)-1)/2); ax.set_xticklabels(labels, rotation=30, ha='right')
    if a.kind!='pie':
        ax.set_ylabel(a.ylabel); ax.set_xlabel(a.xlabel); ax.grid(alpha=.3)
        if len(series)>1: ax.legend()
    ax.set_title(a.title); fig.tight_layout(); fig.savefig(a.dst); print(f'wrote {a.dst} ({len(series)} series, {len(labels)} points, matplotlib)')
except ImportError:
    # SVG fallback bar/line
    dst=a.dst if a.dst.endswith('.svg') else a.dst.rsplit('.',1)[0]+'.svg'
    W,H=800,450; k=list(series)[0]; vals=[max(0.0, v) for v in series[k]]; mx=max(vals, default=0) or 1; n=len(vals); bw=(W-80)/max(1,n)
    parts=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" font-family="sans-serif" font-size="12">', f'<text x="{W/2}" y="20" text-anchor="middle" font-size="16">{html.escape(a.title)}</text>']
    for i,v in enumerate(vals):
        h=(H-100)*v/mx; x=50+i*bw; y=H-60-h
        parts.append(f'<rect x="{x+4}" y="{y}" width="{bw-8}" height="{h}" fill="#4a7ebb"/><text x="{x+bw/2}" y="{H-45}" text-anchor="middle">{html.escape(labels[i][:12])}</text><text x="{x+bw/2}" y="{y-4}" text-anchor="middle">{v:g}</text>')
    parts.append('</svg>'); open(dst,'w',encoding='utf-8').write('\n'.join(parts)); print(f'wrote {dst} (SVG fallback, no matplotlib)')
