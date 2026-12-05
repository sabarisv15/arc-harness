#!/usr/bin/env bash
# Production hygiene gate: the release binary must not carry evaluation-suite names or task ids in any embedded
# asset, prompt, tool description or note (the model can read embedded assets, e.g. the browser driver it is given).
# Usage: scripts/check_binary_hygiene.sh path/to/arc-harness   (exit 1 and the offending strings on a hit)
set -u
BIN="${1:?usage: $0 BINARY}"
SUITES='webvoyager|assistantbench|spreadsheetbench|omegause|officeval|terminal-bench|tbench|tb2lite|bench3'
# WebVoyager-style task ids ("Site Name--12") and AssistantBench-style 64-hex task ids
IDS='[A-Za-z][A-Za-z ]{1,30}--[0-9]{1,3}\b|\b[0-9a-f]{64}\b'
n1=$(strings -n 5 "$BIN" | grep -ciE "$SUITES")
n2=$(strings -n 5 "$BIN" | grep -cE "$IDS")
if [ "$n1" != 0 ] || [ "$n2" != 0 ]; then
  echo "hygiene: $n1 suite-name and $n2 task-id strings in $BIN" >&2
  strings -n 5 "$BIN" | grep -iE "$SUITES|$IDS" | cut -c1-200 | head -20 >&2
  exit 1
fi
echo "hygiene: ok ($BIN)"
