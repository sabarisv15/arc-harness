#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; cd "$HERE"
[[ -f .venv/bin/activate ]] && source .venv/bin/activate
export ARCNAVE_CONFIG="${ARCNAVE_CONFIG:-$HERE/config.yaml}"
export ARCNAVE_DATA_DIR="${ARCNAVE_DATA_DIR:-$HERE/data}"
exec python3 -m harness.api
