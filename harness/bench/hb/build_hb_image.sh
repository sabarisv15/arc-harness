#!/bin/bash
# On the bench VM: build the static harness binary, put the bundle and our Docker files into the Harness-Bench
# checkout, register the harness. The image itself is built by the benchmark's own runner on first use
# (tools/harness_runtime.py build_harness_image; it rebuilds when the Dockerfile or entrypoint changes).
# usage: bash build_hb_image.sh [picker row, default qwen3.8-flash] [version tag]
# Needs: ~/arc/harness (source), ~/harness-bench (git clone), ~/tb-venv (PyYAML), musl target (as for the TB bundle).
set -euo pipefail
MODEL=${1:-qwen3.8-flash}
VER=${2:-$(cat ~/arc/VERSION 2>/dev/null | cut -c1-7 || echo dev)-hb1}
HB=~/harness-bench
cd ~/arc/harness
export CC_x86_64_unknown_linux_musl=musl-gcc
~/.cargo/bin/cargo build --release --target x86_64-unknown-linux-musl --features reqwest/native-tls-vendored 2>&1 | tail -2
BIN=target/x86_64-unknown-linux-musl/release/arc-harness
file $BIN | grep -q -E "statically linked|static-pie" || { echo "NOT a static binary: $(file $BIN)"; exit 1; }
D=$HB/docker/harnesses/arcnave
rm -rf $D && mkdir -p $D/bundle
cp bench/hb/docker/harnesses/arcnave/Dockerfile bench/hb/docker/harnesses/arcnave/entrypoint.sh $D/
cp $BIN $D/bundle/arc-harness
cp bench/hb/render_runtime_config.py $D/bundle/
~/tb-venv/bin/python bench/hb/make_hb_config.py config.desktop.yaml $D/bundle/config_hb.yaml "$MODEL" > ~/hb_config_summary.txt
echo "rust $(cat ~/arc/VERSION 2>/dev/null || echo unknown) $(date -u +%F) model $MODEL" > $D/bundle/VERSION
~/tb-venv/bin/python bench/hb/register_arcnave.py $HB "$VER"
# the runner rebuilds only when the Dockerfile or entrypoint changes: drop an image built from an older bundle
docker image rm -f "harnessbench/arcnave:$VER" > /dev/null 2>&1 || true
du -sh $D/bundle; ls -la $D $D/bundle
echo "HB_BUNDLE_OK $VER"
