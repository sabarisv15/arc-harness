# Live harness check (2026-10-29)

The live UI harness `~/arcnave-ui/harness` on arcnave-train-v3 was pulled to `D:\arcnave-harness-live\harness`.

- **Same code as the research copy.** `harness/`, `skills/`, `tests/`, `config.yaml`, `config.ui.yaml` and
  `bench/config_bench.yaml` are byte-identical to `D:\arcnave-harness`. Only bench scripts, docs and deploy files differ, and
  most of those differences are line endings. Every file:line in the cluster files therefore applies to the live harness.
- **How it runs.** The live UI harness runs as the normal user `sabarivigneshs_arcnave_in`, not root, on 127.0.0.1:8900.
  Data lives under `~/arcnave-ui/data`, not /opt. Workspaces are `data/workspaces/<user>/t_<10 hex>`.
- **VM service account scopes:** `devstorage.read_write` and `logging.write`. A metadata token therefore gives read and
  write access to the project's Cloud Storage buckets.

## Reproduced on the VM
The probes used the live harness code in a throwaway `/tmp` workspace; no user data was touched and everything was removed
afterwards.

| Item | Result |
|---|---|
| A1 metadata from the sandbox | **Reproduced.** With Web on, bwrap reaches `169.254.169.254` and lists `429754814581-compute@developer.gserviceaccount.com` (the probe stopped there and fetched no token). With Web off it is unreachable. |
| A2 git hook escape | **Reproduced.** A `pre-commit` hook written from inside bwrap to `/work/.git/hooks` ran on the host at the next `Workspace.checkpoint` as `sabarivigneshs_arcnave_in`. |
| A3 path prefix | **Reproduced.** `host_path('/work/../arc_probe2/x')` with workdir `/tmp/arc_probe` returned `/tmp/arc_probe2/x`. In practice the risk is low: live workspace names are a fixed length (`t_` + 10 hex), so no sibling name can extend another. It is still a one-line fix. |

## Confirmed in the live code (not run)
| Item | Evidence |
|---|---|
| A4 grep follows symlinked files | `tools/fs.py:382-388`: `os.walk` yields each file with no resolve or containment check |
| A7 | Root and /opt do not apply to the live UI (it runs as a normal user, with data in home). `session_id` used unchecked in paths still applies. |
| B1 clearing never runs | `context.py:421-422`: when `auto_compact` is set, `enforce` returns before masking |
| B2 notes dropped | `context.py:149` defines `add_note`, and nothing calls it |
| C1 empty reply ends the run | `orchestrator.py:519-534`: with no tool calls, `final_text` (even empty) ends the loop |
| C3 bad JSON | `llm.py:120` returns `{"_raw": raw}` |
| C5 no date | no date or time in `prompts.py`, `orchestrator.py` or `context.py` |

## Student arrear chat (owner's verdict, 2026-10-29)
The request was a 400-page consolidated result PDF: arrears for serials 818-872 plus ECE (SW).

| | New harness, t_328fa8dfc4 (Claude-rep code) | Old harness, t_179b376b40 |
|---|---|---|
| Owner's verdict | **perfect output** | garbage and wrong data |
| Method | parsed `NNN.layout.txt` with a script; data read from files | read pages by vision, then pasted the data into Python source |
| Time, calls | 772 s, 39 calls (771 s model time, 2 s tools) | 765 s, 26 calls |
| Prompt tokens summed over calls | 2,034,682, mostly prefix-cache hits; the harness only estimates the cached share | 830,598 |

This bears out the "data in files, not in thinking or script source" rule. About 5 of the 12.9 minutes went on finding
column positions by hand, and the parser was rewritten 4 times. The planned speed fix is the `pdftotext -bbox-layout` route
(GH1-02-46), and it must keep the parse-from-file method.

## Fix count
- **Priority fixes: 24.** These are A1-A6, plus the session_id path check left from A7, B1-B6, C1-C9 and D1-D3. Each is
  listed in [13-index-and-gaps.md](13-index-and-gaps.md) with its rule IDs and proven source.
- **Owner decisions: 3** (subagent tokens in the 600K budget, reasoning_stall on tables, budget notes).
- **Long tail:** 2,650 action rows (1,049 ADOPT, 1,699 CHECK, 156 OWNER). Many are the same gap found by several clusters.
  They are worked through after the 24, as smaller items.
