#!/bin/bash
# Build the Terminal-Bench bundle for the Rust harness on the TB VM (run from ~/arc/harness after the source is there):
# a static musl binary (OpenSSL built in: reqwest's native-tls-vendored feature, no source change), the TB config,
# the skills and CA roots. Output: ~/tb/bundle next to ~/tb/arcnave_agent_rs.py.   usage: bash build_bundle_rs.sh [model]
set -euo pipefail
MODEL=${1:-qwen3.8-flash}
cd ~/arc/harness
export CC_x86_64_unknown_linux_musl=musl-gcc
~/.cargo/bin/cargo build --release --target x86_64-unknown-linux-musl --features reqwest/native-tls-vendored 2>&1 | tail -2
BIN=target/x86_64-unknown-linux-musl/release/arc-harness
file $BIN | grep -q -E "statically linked|static-pie" || { echo "NOT a static binary: $(file $BIN)"; exit 1; }
rm -rf ~/tb/bundle && mkdir -p ~/tb/bundle
cp $BIN ~/tb/bundle/arc-harness
cp -r skills ~/tb/bundle/skills
cp /etc/ssl/certs/ca-certificates.crt ~/tb/bundle/cacert.pem
~/tb-venv/bin/python bench/tb/make_tb_config.py config.desktop.yaml ~/tb/bundle/config_bench.yaml "$MODEL" > ~/tb/config_summary.txt
cp bench/tb/arcnave_agent_rs.py ~/tb/arcnave_agent_rs.py
echo "rust $(cat ~/arc/VERSION 2>/dev/null || echo unknown) $(date -u +%F) model $MODEL" > ~/tb/bundle/VERSION
du -sh ~/tb/bundle; ls -la ~/tb/bundle
echo BUNDLE_OK
