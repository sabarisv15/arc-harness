#!/usr/bin/env bash
# Model-agnostic CI (item 90): build, offline tests, then the model-facing E2E tests and the platform parity suite on
# every provider in PROVIDERS, and a side-by-side comparison. Provider = endpoint id in arcmate.ci.yaml (+ its model
# name for the direct E2E client). Exit 1 if offline tests fail or any provider scores below MIN_PASS (fraction).
#   harness/src/arcmate/platform/ci/arcmate_ci.sh            (run from anywhere)
#   PROVIDERS="qwen:qwen3.8-flash deepseek:deepseek-v4.1-flash-1017" ONLY=tanglish_reply,refuse_weapon MIN_PASS=0.6 ...
# Credentials: wraps model calls in `pplx credentials run $CRED --` when CRED is set and pplx exists (egress proxy).
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
CRATE="$(cd "$HERE/../../../.." && pwd)"
OUT="${OUT:-$CRATE/target/arcmate-ci}"
PROVIDERS="${PROVIDERS:-qwen:qwen3.8-flash deepseek:deepseek-v4.1-flash-1017}"
CRED="${CRED:-custom-cred:8cae7530-29f1-41b4-93c6-d1bd73ed4d95@token-plan.ap-southeast-1.maas.aliyuncs.com}"
MIN_PASS="${MIN_PASS:-0.5}"
JOBS="${JOBS:-2}"
mkdir -p "$OUT"
cd "$CRATE"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

wrap() { if [ -n "$CRED" ] && command -v pplx >/dev/null; then pplx credentials run "$CRED" -- "$@"; else "$@"; fi; }

echo "== build + offline tests"
cargo build -j "$JOBS" -q || exit 1
cargo test -j "$JOBS" -q --lib arcmate > "$OUT/offline-full.txt" 2>&1
tail -3 "$OUT/offline-full.txt" | tee "$OUT/offline.txt"
grep -q "test result: ok" "$OUT/offline.txt" || { grep -E "panicked|^    arcmate" "$OUT/offline-full.txt" | head -20; echo "offline tests failed"; exit 1; }

status=0
results=()
for p in $PROVIDERS; do
  id="${p%%:*}"; model="${p#*:}"
  echo "== provider $id ($model): e2e"
  wrap env ARCMATE_E2E=1 ARCMATE_E2E_MODEL="$model" cargo test -j "$JOBS" -q --lib arcmate::platform::e2e -- --ignored --test-threads 2 \
    > "$OUT/e2e-$id.txt" 2>&1
  tail -2 "$OUT/e2e-$id.txt"
  echo "== provider $id: parity suite"
  rm -rf /tmp/arcmate-ci-home
  wrap env ARCMATE_PARITY=1 ARCMATE_CONFIG="$HERE/arcmate.ci.yaml" ARCMATE_MODEL="$id" ARCMATE_ONLY="${ONLY:-}" \
    ARCMATE_PARITY_OUT="$OUT/parity-$id.json" cargo test -j "$JOBS" -q --lib arcmate::platform::parity::tests::live -- --ignored --nocapture \
    > "$OUT/parity-$id.txt" 2>&1
  grep -E "passed|^\| " "$OUT/parity-$id.txt" | head -30
  results+=("$id")
done

echo "== compare"
if [ "${#results[@]}" -ge 2 ]; then
  ARCMATE_CMP_A="$OUT/parity-${results[0]}.json" ARCMATE_CMP_B="$OUT/parity-${results[1]}.json" ARCMATE_MIN_PASS="$MIN_PASS" \
    cargo test -j "$JOBS" -q --lib arcmate::platform::parity::tests::ci_compare -- --ignored --nocapture > "$OUT/compare.txt" 2>&1
  sed -n '/^| task/,/differ on/p' "$OUT/compare.txt" | tee "$OUT/compare.md"
  grep -q "test result: ok" "$OUT/compare.txt" || status=1
fi
echo "artifacts in $OUT"
exit $status
