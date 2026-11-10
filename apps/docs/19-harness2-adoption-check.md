# 19. Harness² (Google Research): can ArcNave adopt it?

Checked 2026-11-01. Nothing is adopted or changed yet; this records what was read and what adoption would take.

## Sources read

- Code: `github.com/google-research/harness2`, commit `1cfe254` (2026-10-13), Apache-2.0. Read: `core/recursion.py`, `core/prompts.py`, `core/tree.py`, `core/spec.py`, `core/library.py`, `core/proposer.py`, `substrate/opencode.py`, `config.py`, `docs/SETUP.md`, `README.md`.
- Paper: arXiv 2610.14224, "Harness²: Recursive Agent Harnessing for an Open World" (Xu, Chen, ... Pfister; Google Cloud AI Research and Northwestern), including Appendix F (limitations).
- Our side: `D:\arcnave-harness` (`harness/prompts.py`, `hooks.py`, `subagents.py`, `skills.py`, `memory.py`, `trajectory.py`, `config.py`, `eval/runner.py`, `skills/`).
- Not run: the Harness² demo or any benchmark. No claim below depends on running it.

## What Harness² is (from the code)

Per task, with budget k (parallel mode):

1. Run the current harness k times (base rollouts).
2. An improver agent session writes 2k candidate harnesses: k "INV" (how the agent works: tool errors, scripts, skill triggers, completion checks) and k "DOM" (what a practitioner knows: artifact contract, decision rules, checks). Each edit must cite "a moment in a trajectory"; `KEEP_BASE` is an allowed answer.
3. Each candidate is run once on the same task.
4. k composer sessions read everything and MERGE, ADOPT ONE or KEEP_BASE, with a `kept|revised|dropped -> edit -> evidence` note per decision. Each final is run once.
5. A blind selector picks one deliverable among base and final outputs (ids shuffled; picking the base output is allowed).
6. A reflector writes per-edit rows (`helped | hurt | no observed effect | confounded`) and at most one transferable lesson (`cue / lesson / evidence / confidence`), or `NO_ENTRY`. Adopted harness + `EXPERIENCE.md` go into a per-domain library that later tasks read.

Cost per task: 4k rollouts (`recursion.py` docstring) plus 3k improver sessions, one selection and one reflection. At k=1: 4 rollouts, 5 improver sessions.

No score, rubric or grader text is ever shown to the improver (`ANSWER_FREE`, `assert_tree_has_no_grader_verdicts`). Scores are computed only afterwards, for the report.

The editable harness is a file tree, 8 components (`OPENCODE_SURFACE`): `systemprompt.md`, `guardrails.md`, `LongTermMEMORY.md`, `tool_descriptions/tool_guidance.md` (always-on, 24,000-char cap), `skills/<name>/SKILL.md` (+ `scripts/`), `sub_agents/<name>/AGENT.md`, `scripts/<name>.py`, `plugin/<name>.ts` (Codex: `.codex/hooks.json`). Validation throws a proposal away if a skill is not named in always-on text, a named script is missing, or a script does not compile.

Plug-in point: a `BenchmarkAdapter` (`core/spec.py`) supplies tasks, `execute(task, harness_dir)`, `trajectory(run_dir)` in an `[ACTION]/[OBSERVATION]/[ERROR]` grammar, `deliverable_text`, `base_harness()` and `validate_tree`. Executors shipped: OpenCode and Codex only. Improver channels: `opencode` (provider/model) or `claude_cli` (the `claude` CLI in `-p` mode; API-key env vars are dropped, so it uses the logged-in account).

## Fit with our harness

| Harness² component | Ours today | Fit |
|---|---|---|
| system prompt, guardrails | one Python string, `prompts.SYSTEM` (7,297 chars) | Not a file. Needs moving to files before anything can edit it. |
| long-term memory | `memory.py`, per-user memory | Different purpose (user facts, not domain facts). |
| tool guidance | tool descriptions in Python (`harness/tools/`) | Not a file. |
| skills (+ scripts) | `skills/<name>/SKILL.md` + `scripts/` (9 skills) | Fits; same Claude-style layout. |
| subagents | hard-coded dict `SUBAGENT_PROMPTS` in `subagents.py` | Not files. |
| top-level scripts | none | Would be new. |
| plugin / hooks | Claude Code hook protocol via `config.hooks` (`hooks.py`) | Fits the Codex `hooks.json` form. |
| trajectories | JSONL per session (`trajectory.py`) | Fits; needs a renderer to the shared grammar. |
| tasks + run | `eval/runner.py`: eval30 (`eval/tasks`, 30), ARC (`bench/tasks`), TB 2.1 via Harbor | Fits as adapter inputs. |
| model | Qwen3.8-27B on the VM vLLM | Our harness is the executor, so no Vertex needed for rollouts. |

## What blocks a direct adoption

1. **No executor for our harness.** Harness² runs OpenCode or Codex. We would write a `BenchmarkAdapter` + `SurfaceSpec` for our harness (new code).
2. **Our prompt, tool guidance and subagents are Python, not files.** They must be externalised first, with a test that the rendered prompt is byte-identical to today's.
3. **Rule conflict (owner decision).** CLAUDE.md: every fix adapts a documented practice of a named product or a bug reproduced from logs; never fill a gap with an invented idea. Harness² edits are written by an LLM improver from trajectories. The *method* has a named source (Google Research), but each *edit* it produces is not a documented practice. The evidence rule (each edit cites a trajectory moment) is close to "reproduced from logs", but it is not the same.
4. **Per-task test-time method, not a training step.** The paper adapts at test time (4 rollouts per task, k=1). That cannot run per student question. Using it offline on eval tasks and then freezing the result is not what the paper measured; the authors call their cross-task transfer test retrospective (Appendix F).
5. **Noise.** The paper says probe evidence is noisy and does not verify correctness. Our own rule: ±2 questions is noise, average 3 runs. One rollout per candidate is below that bar.
6. **Improver cost.** The improver is a frontier model session (Claude CLI or Vertex Claude/Gemini) several times per task. Our Qwen as improver is untested; the OpenCode route to our vLLM is unverified (Harness² overwrites `opencode.json` with only the step count).
7. **Linux only** for benchmark runs; fine on the VM, not on the Windows laptop.

## What can be adopted, and how

Ordered from least to most work. Each item names its source in Harness².

**A. Prompt texts as review checklists (no code).** Use these as guidance when we write fixes by hand, citing the file:
- `_INV_TEMPLATE` / `_DOM_TEMPLATE` (`core/prompts.py`): split a fix into "how the agent works" vs "domain knowledge".
- Component preference order (`_SURFACE_OPENCODE`): skill > script > subagent > hook > always-on text; "if you add always-on text, cut something else".
- "Every edit must trace to a moment in a trajectory", priority: divergence > repeated failure > visible risk; `KEEP_BASE` is valid.
- Composer note format: `kept|revised|dropped -> edit -> evidence with counts`.
- Experience rows with verdict `confounded` when several components changed at once.
This matches our existing batch process (STATUS.md before/after gates), so it does not conflict with CLAUDE.md.

**B. Validation checks for our skills (small code, deterministic).** From `core/tree.py`: a skill without `description:` in frontmatter, a frontmatter `name` that does not match its folder, a skill script referenced but not shipped, a script that does not compile. These are bug checks, not behaviour changes. Needs a check against our `skills.py` loader rules first.

**C. Experience library for our batches (process).** After each fix batch, write per-edit rows and at most one lesson in the `EXPERIENCE.md` format into `docs/` or `history/`. No runtime change.

**D. Full loop, offline, on the VM (large; needs owner approval for points 3, 4, 6 above).**
1. Move `prompts.SYSTEM`, tool guidance and `SUBAGENT_PROMPTS` into files; prove byte-identical output; run eval30 + TB subset to confirm no change.
2. Write `ArcnaveSurface` (our paths, our hooks file) and `ArcnaveAdapter` (eval30/TB tasks, `execute` = our harness on the VM vLLM, trajectory renderer from our JSONL).
3. Improver: `claude_cli` channel. Cost and account use are the owner's call.
4. Pilot: k=1 on a few TB tasks that fail today; compare the adopted harness against base with 3 runs each, as CLAUDE.md requires.
5. Any edit we keep goes in by hand, with its trajectory evidence and the pilot numbers as its source.

Not recommended: running Harness² per student question at runtime (cost, latency, offline rule).

## Pilot task choice (2026-11-01)

Owner rule: the 2 tasks must have failed on model reasoning, not on cheap harness or environment causes (internet, paths, limits). Source: TB 2.1 BF16 run `results/2026-10-31_tb21_bf16_full` (harness 44fe000), the per-task digests and findings in `analysis/`, re-checked by grepping each digest for path, network, timeout, truncation and hook events.

| task | wall / deadline | failure (findings, confidence high) | harness/env events in the log | verdict |
|---|---|---|---|---|
| pytorch-model-cli | 466 / 900 s | applied MNIST mean/std normalisation the model was not trained with; 9/50 predictions wrong (5/6 tests). Passed on 10-27. | 4 "path outside workspace" on /app (recovered via bash, ~4 steps); torch absent by task design; no internet use | **chosen** |
| mteb-retrieve | 364 / 1800 s | computed the expected answer (variant B) at t=223 s, then chose variant A | 1 "path outside workspace" (recovered via bash at t=86 s); needs Hugging Face download (worked, HF 200) | **chosen** |
| torch-tensor-parallelism | 179 / 900 s | misread "concatenate as if all_gather" | `reasoning_stall` cut thinking at t=66 s right before the design step; 2 path errors | dropped: harness intervention may have contributed |
| extract-elf | 793 / 900 s | assumed base 0x400000 on a PIE binary | path rejection cost ~110 s; `budget_warn` near the deadline | dropped: deadline pressure |
| db-wal-recovery | 813 / 900 s | its own read reset the WAL | `budget_warn`, `time_90` | dropped: deadline pressure |
| kv-store-grpc, chess-best-move, budget_stop tasks | – | harness-caused or time-limited | – | dropped |

Both chosen tasks finished with most of their time unused and failed on one wrong judgment. Their path errors did not cause the failure. The uncommitted flag T (`fixes.container_paths`, `harness/sandbox.py`) removes those errors; base and candidates must use the same setting.

VM check (14:09 IST): `arcnave-train-v3` RUNNING (spot, up 8 h 52 min of the 16 h max), vLLM serving official `Qwen/Qwen3.8-27B` BF16 with DFlash2 speculation (the TB run used MTP), 1 request running (shared use). Neither the `claude` CLI nor Node is installed on the VM.

## Pilot run 1: mteb-retrieve, parallel k=1 (2026-11-01, VM `~/h2_pilot`)

Setup: `h2_pilot/` (README there). Executor = the BF16 run's agent package (44fe000 + logging patches), system prompt checked byte-identical (3366 chars, SHA1 4b90f4e67a). Improver = Claude Code CLI 2.1.309 on the owner's subscription (stock Harness² forces Vertex for `claude_cli`; overridden in `run_pilot.py`). vLLM: official BF16 with DFlash2 (the TB run used MTP).

| rollout | harness | reward | wall s | answer written |
|---|---|---|---|---|
| base1 | unchanged | 0 | 640 | HumanEval (same wrong pick as the BF16 run) |
| inv1 | + skill `required-library-api` (+ `api_probe.py`), Environment line and rule 8 edits | 1 | 333 | MTEB |
| dom1 | + skill `embedding-retrieval` + 1 trigger line | 1 | 299 | MTEB |
| agg1 (adopted) | dom1's skill with the recorded rankings removed + trigger line | 1 | 792 | MTEB |

Mechanism the improver found in base1: the first script wrapped mteb's `encode` in a try/except; it raised for a missing `task_name` and silently fell back to the inner SentenceTransformer (no mteb query prompt), giving HumanEval. At t=270 s the run had computed the mteb path (MTEB, gap 0.003) and still kept the bypass after t=391–640 s of indecision.

Read these results with care:
- **Answer leakage in the candidates.** inv1 and dom1 put base1's computed rankings into their skills as "workspace facts"; both rollouts wrote the copied answer into result.txt before running any model (dom1 t=97 s, inv1 t=157 s). Their passes are not evidence of a method. The composer saw this and removed the rankings for agg1; agg1 wrote result.txt only from its own computation. agg1's skill still says the two paths differ at rank 5 with a 0.003 gap, which hints at the answer.
- **Same task, one rollout each.** Harness² adapts per task at test time. This shows the adopted harness fixes this task once; it says nothing about other tasks, and CLAUDE.md asks for 3 runs.
- **Harness bug still present.** "path outside workspace" on /app hit base1, inv1 and agg1 (agg1 lost ~41 s). Flag T (uncommitted) targets it.
- **Reflection verdicts:** every edit `confounded` except `api_probe.py` (`no observed effect`); the library lesson (cue/lesson) is the transferable part: when a required library's own method applies registered config the backend skips, use that method and never a try/except fallback to the inner object.
- Cost: 4 Claude sessions, notional `total_cost_usd` 3.0 (subscription; no separate bill), about 40 min wall for the whole task.

### 3-run check (same day, `h2_pilot/check3.py`, no improver calls)

| harness | run | reward | wall s | answer | notes |
|---|---|---|---|---|---|
| base | base1 | 0 | 640 | HumanEval | try/except fallback to the inner model |
| base | base2 | 0 | 978 | HumanEval | no budget hooks fired; judgment, not time |
| base | base3 | 1 | 172 | MTEB | used mteb's own encode with query/passage prompts after 4 API dead ends |
| agg1 | agg1 | 1 | 792 | MTEB | computed on the mteb path |
| agg1 | agg1-2 | 1 | 918 | MTEB | skill loaded late (t=331 s) |
| agg1 | agg1-3 | 1 | 141 | MTEB | skill at t=10 s; computed at t=76–99 s |

Base 1/3 (1/4 with the BF16 run), agg1 3/3. The early result.txt writes in base3 and agg1-3 (t=28–37 s) were drafts naming other documents, overwritten by the computed answer, so no answer was copied. Every run hit "path outside workspace" on /app and recovered via bash.

What this does and does not show: on this one task the adopted harness passed every time and the base passed once. With 3 runs each the difference is not statistically firm (Fisher exact, one-sided p ≈ 0.2). The skill holds facts about this exact task (mteb API, data.txt, the rank-5 split), so these runs do not test whether it helps any other task.

### Transfer test: the library lesson on other tasks (`h2_pilot/generic_test.py`)

Generic harness = inv1's `required-library-api` skill as Claude wrote it, minus its "Workspace facts" section, plus `api_probe.py` and inv1's rule-5 trigger. No other edits.

| task | base | generic | notes |
|---|---|---|---|
| pypi-server (regression check) | 1, 1, 1 | 0, 1, 1 | gen1: the agent started the PyPI server as a harness `bash background` job, which the harness stops when the task ends; the verifier found no server. The skill was never loaded (the task names no library). Harness lifecycle cause, not the skill. |
| sam-cell-seg ("must use MobileSAM") | 0, 1, 1 | 0, 1, (gen3 cut) | gen3 was killed when the owner stopped the VM at 17:5x UTC. gen1's cause and whether the skill loaded were not analysed before the stop. |

No transfer gain is visible: base 5/6, generic 3/5. Too few runs to say more.

VM stopped by the owner's request at ~17:50 UTC 2026-11-01 (status TERMINATED, max run 57,600 s = 16 h per start). All pilot files stay on the VM disk under `~/h2_pilot`.

pytorch-model-cli base1 (run before the pilot): reward 0, but this time the failure was time: `budget_stop` at 861 s, then Harbor `AgentTimeoutError` at 900 s mid-call, no prediction.txt. Not used in Harness² yet.

## Open questions for the owner

1. Does a method from a research paper (Google Research) count as a proven source under CLAUDE.md, when each edit is LLM-written but trajectory-backed?
2. A, B, C only, or also the D pilot?
3. If D: which improver (Claude CLI on your account, or test our Qwen) and which tasks?
