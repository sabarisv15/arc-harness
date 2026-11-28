"""Reproduce the empty web_search of the GAIA run: SearXNG on 127.0.0.1:8888, rounds of 16 queries at once (the run's
concurrency); print per round how many came back empty and which engines SearXNG reports unresponsive (and why)."""
import json, urllib.parse, urllib.request, concurrent.futures as cf, collections, time
Q = ["Mercedes Sosa studio albums", "Nature 2020 research articles count", "harlequin shrimp length", "Eliud Kipchoge marathon pace",
     "Moon perigee minimum", "PubChem compound classification", "Yoshi Circuit world record 150cc", "Monterey Bay Aquarium octopus",
     "Ben and Jerry graveyard flavors", "BASE search engine DDC 633", "Philippines average height 2023", "World Bank gross savings",
     "ORCID Tatjana Gavrilenko", "Biopython PDB parser distance", "Thinking Machine 1961 film", "Penguin dataset bill length"]
def one(q):
    u = "http://127.0.0.1:8888/search?" + urllib.parse.urlencode({"q": q, "format": "json"})
    try:
        d = json.load(urllib.request.urlopen(u, timeout=30))
        return len(d.get("results", [])), d.get("unresponsive_engines", [])
    except Exception as e:
        return -1, [["http", type(e).__name__]]
for rnd in range(1, 7):
    with cf.ThreadPoolExecutor(16) as ex:
        res = list(ex.map(one, [f"{q} {rnd}" if rnd > 1 else q for q in Q]))
    empty = sum(1 for n, _ in res if n == 0)
    un = collections.Counter(f"{e[0]}: {e[1]}" for _, u in res for e in u)
    print(f"round {rnd}: empty {empty}/16, results {[n for n, _ in res]}, unresponsive {dict(un)}", flush=True)
    time.sleep(3)
