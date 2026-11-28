#!/usr/bin/env bash
# Harness-Bench one-shot wrapper for the Arcnave Rust harness (contract: the benchmark's docker/README.md,
# "Harness OCI contract"): one agent turn on the prompt in $HARNESSBENCH_PROMPT, work in /workspace, state in /state,
# native records in /trace, exit code forwarded. Nothing is installed here and the only model endpoint used is the
# one in $HARNESSBENCH_CONFIG (the controller's per-trial proxy; it holds the real key).
set -euo pipefail

: "${HARNESSBENCH_PROMPT:?}"
: "${HARNESSBENCH_CONFIG:?}"
: "${HARNESSBENCH_WORKSPACE:?}"
: "${HARNESSBENCH_STATE:?}"
: "${HARNESSBENCH_TRACE:?}"

A=/opt/arcnave
export HOME="${HARNESSBENCH_STATE}/home"
S="${HARNESSBENCH_STATE}/arcnave"
T="${HARNESSBENCH_TRACE}/arcnave"
mkdir -p "${HOME}" "${S}/data/spill" "${T}"

# base config (baked in the image) + this trial's model URL, model, turn limit, context window, output cap
effort="$(python3 "${A}/render_runtime_config.py" "${A}/config_hb.yaml" "${HARNESSBENCH_CONFIG}" "${S}/config.yaml")"

export ARCNAVE_ROOT="${A}"
export ARCNAVE_DATA_DIR="${S}/data"
export ARCNAVE_SANDBOX_BACKEND=unsafe          # this container is the sandbox
export ARCNAVE_ALLOW_UNSAFE_SANDBOX=1
export ARCNAVE_AUTO_APPROVE=1                  # nobody answers an approval prompt
export ARCNAVE_SANDBOX_NETWORK=0               # the trial container reaches only the model proxy
export ARCNAVE_LLM_API_KEY=local-vllm-no-auth  # placeholder, as in the other harness images; the proxy adds the key
# controlled core profile: no skills, no subagents, no public web tools (memory is never loaded by `arc-harness tb`)
export ARCNAVE_SKILLS_DIR="${A}/noskills"
export ARCNAVE_TB_DENY_TOOLS=load_skill,run_subagent,ListAgents,SendMessage,web_fetch,web_search
# The harness starts the model's commands with a clean environment. These are the variables the controller and the
# image set for every harness (the list the benchmark gives nanobot as allowedEnvKeys, plus HOME): without
# GIT_CONFIG_GLOBAL git refuses the task repositories (exit 128), and a HOME inside /workspace leaves dot files
# where the benchmark compares the workspace (smoke 2026-11-26).
export ARCNAVE_PASS_ENV=HOME,GIT_CONFIG_GLOBAL,NODE_PATH,PLAYWRIGHT_BROWSERS_PATH,npm_config_cache

round="$(date +%s)"
# A/B arm only (2026-11-27): when the bundle carries task_note.txt, that harness note is put under the task text.
# The stock bundle has no such file, so the scored runs are unchanged.
P="${HARNESSBENCH_PROMPT}"
if [[ -s "${A}/task_note.txt" ]]; then
  P="${S}/prompt-${round}.txt"
  { cat "${HARNESSBENCH_PROMPT}"; printf '\n\n'; cat "${A}/task_note.txt"; } > "${P}"
fi
set +e
"${A}/arc-harness" tb "${S}/config.yaml" -- "${HARNESSBENCH_WORKSPACE}" "${P}" \
  "${T}/result-${round}.json" 0 "${effort}" \
  > >(tee "${T}/stdout-${round}.log") \
  2> >(tee "${T}/stderr-${round}.log" >&2)
status=$?
set -e

# native trace: the harness's own trajectory (one JSON line per model call, tool call and harness note)
cp -r "${S}/data/trajectories" "${T}/trajectories-${round}" 2>/dev/null || true
# `arc-harness tb` exits 0 when the run ended on a model or sandbox error (it records it); the controller reads the
# exit code, so forward that as a failure
if [[ "${status}" -eq 0 ]] && python3 -c \
  'import json,sys; sys.exit(0 if json.load(open(sys.argv[1], encoding="utf-8")).get("stopped_by") in ("error", "killed_before_end") else 1)' \
  "${T}/result-${round}.json" 2>/dev/null; then
  status=1
fi
chmod -R a+rX "${HARNESSBENCH_WORKSPACE}" "${HARNESSBENCH_TRACE}" 2>/dev/null || true
exit "${status}"
