#!/usr/bin/env bash
# Offline test suite + mock benchmark (no GPU needed)
set -e; cd "$(dirname "$0")/.."
python3 -m unittest -v tests.test_harness
python3 -m eval.runner --mock --trials 1 --out /tmp/arcnave_eval_mock.json | tail -3
echo "ALL OFFLINE TESTS DONE"
