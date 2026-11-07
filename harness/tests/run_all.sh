#!/usr/bin/env bash
# Offline test suite (no GPU needed). 2026-11-07 (audit F11): every tests/test_*.py module, not one; the old
# `eval.runner` mock benchmark no longer exists in this tree.
set -e; cd "$(dirname "$0")/.."
python3 -m unittest discover -s tests -t . -p "test_*.py"
echo "ALL OFFLINE TESTS DONE"
