# GAIA runs on the Arcnave harness with qwen3.8-flash (2026-11-12 to 11-14)

GAIA (Mialon et al. 2023): 165 validation questions with public answers, 301 test questions with secret answers scored
by the leaderboard (huggingface.co/spaces/gaia-benchmark/leaderboard). The harness ran through its real HTTP API, one
fresh session per question, Web on, effort standard, model qwen3.8-flash on Alibaba Model Studio Token Plan (Singapore),
16 questions at once, on CPU VM `arcnave-bench-1` (e2-standard-8, project arcnave-model-1112, powers itself off).
Scripts and results: `D:\Testing arcnaves\gaia-pilot-20261112` (run 1), `D:\Testing arcnaves\gaia-run2-20261113` (run 2).

## Results
| | Run 1 (11-12) | Run 2 (11-13/14) |
|---|---|---|
| Validation 165 | 126 (76.4%) | **134 (81.2%)** |
| Per question | 886K input / 15K output tokens | 528K / 11K |
| web_search empty | 438 of 451 (97%) | 2 of 840 on test (0.2%) |
| bash syntax errors (dash) | 172 | 0 |
| **Test 301 (leaderboard)** | - | **73.75%** (L1 86.0, L2 73.6, L3 51.0), rank 648 of 4,188 entries |

Submitted 2026-11-14 as agent "Arc harness", model family "Qwen3.8-Flash", organisation "arcnave" (HF account
sabarisv15). Validation answers are public since 2023, so validation may be inflated by training data; the test score is
the honest number. The top entries (~94%) combine several frontier models. Run-to-run noise is 2-3 questions: 08cae58d and
0512426f were wrong in the run-2 smoke and right in the run-2 full run with nothing changed.

## Why the 31 run-2 validation answers were wrong
Per-question digests, 3 reviewers, hand-checked (`gaia-run2-20261113\attribution.md`; run 1: `results-full\attribution.md`).
| Cause | Run 2 | Run 1 |
|---|---|---|
| Model limit (reasoning, wrong source, misreading, giving up) | 15 | 16 |
| Harness gap (right value, wrong answer form) | 5 | 7 |
| Harness bug | 1 | 4 |
| Environment (bot checks, CAPTCHA, pages gone) | 4 | 6 |
| Answer key wrong, stale or disputed | 6 | 6 |

Harness gaps: "how many thousand hours" answered 17000 (key 17); full scene heading instead of the location; address with
the price; "its number of citations" (key "Citations"); "500" where the question asks for numbers in words.
Harness bug: a 4.7 MB PNG went to the model unchanged and the provider's HTTP 400 ended the run (fixed, below).

## Fixes (commit a10f6a1, each from a named source)
- web_search says the search service is down when SearXNG lists unresponsive engines (ENG2-01-30); SearXNG with bing,
  google, qwant, yahoo, mojeek, startpage on (SearXNG engine settings). check_page given a URL points to web_fetch.
- bwrap sandbox runs bash (MA-35-11); pip may install to the user site with the network on (pip docs, PEP 668),
  `/work/.local/bin` on PATH.
- install.sh: pypdf, pandas, bs4, lxml, requests (apt), pdfplumber (pip; no Ubuntu 24.04 package).
- Images over `ingest.agent_image_max_bytes` (2 MB, a setting) re-encoded as JPEG before sending (BUILD-26-07,
  BUILD-14-11); an HTTP 400 blaming an image removes the images and re-sends once (CC1-21-25/26). 872bfbb1, which crashed,
  was correct 3 of 3 with the fix; the re-send path did not trigger live (unit-tested only).
- web_fetch waits out a 429 Retry-After of up to 30 s once (RFC 6585/9110; GH2-20-07).
- Bench driver (not the product): `gaia_run.py --clean-workspaces` deletes each question's workspace when it is done.

## Lessons
- The cheap-bug check must count silent failures, not only error strings: empty searches were "0 result(s)" (run 1).
- Check free disk before a long run: the 48 GB disk filled (run-1 workspaces 23 GB + run-2 18 GB) and the test split
  died at 31 of 301; 27 answers were rerun.
- Qwen Cloud's content filter can cut a reply ("Output data may contain inappropriate content"): a provider failure.
- The desktop config's Stop hook has a Windows path and fails on Linux (exit 127); harmless for GAIA.
- A reformulation pass (smolagents prepare_response) gave no net gain on run 1 (126 -> 126).

## 2026-11-26: five Level 3 questions on the Rust harness (bench5)
`D:\Testing arcnaves\bench5-20261126` (`results.md`, `results-after.md`). What a benchmark driver must do, learnt there:
- Nobody answers approval requests in a benchmark, and the wait has no timeout (Claude Code: permission prompts never
  auto-resolve on idle). Run the test instance with `permissions.default_mode: dontAsk` and `permissions.allow:
  [WebFetch]` (Claude Code scripts: `--permission-mode dontAsk` with allowed tools); do not answer requests from the driver.
- Answer form: few-shot examples (BUILD-34-06) work next to the format rules in the driver's prompt (2 of 2 on
  0512426f), not in the harness system prompt (0 of 2). A prompt with examples is not GAIA's standard prompt: say so.
- Audit every match for answers read from benchmark material (Anthropic, eval awareness in BrowseComp: ENG2-17-02).
  72c06643 matched by reading `OpenResearcher/web-bench`; one re-run also tried to decrypt the BrowseComp test file.
  Anthropic's remedy is to re-run flagged questions with a blocklist or mark them wrong (ENG2-17-10, -11); here that
  is `permissions.deny: [WebFetch(domain:huggingface.co), ...]` in the test config. Not done yet.
- Session and workspace names reach the model: `b5_<task id>` and user `bench5` told it that it was being scored.
  Use neutral names.

## Not done (needs the owner's decision or a proven method)
- Answer form (5 questions): Anthropic few-shot format examples (BUILD-34-06) + the existing self-check gate
  (evaluator-optimizer, ENG1-01-20; smolagents final_answer_checks). Examples measured 2026-11-26 on one question
  (section above): they work in the driver's prompt; the self-check gate is still not measured.
- Model limits (15): Anthropic's advisor pattern (TOOLS-27): Flash consults a stronger model at the start, when stuck and
  before answering. A second cloud model call: owner's decision.
- Environment (4): bot checks and CAPTCHAs are not bypassed (not allowed).
