#!/bin/bash
# Node 22 LTS from nodejs.org (checksum-verified) for @anthropic-ai/sandbox-runtime (engines: node >= 22.12.0)
set -euo pipefail
cd /tmp
curl -fsSL -o SHASUMS256.txt https://nodejs.org/dist/latest-v22.x/SHASUMS256.txt
F=$(grep -oE 'node-v22\.[0-9]+\.[0-9]+-linux-x64\.tar\.xz' SHASUMS256.txt | head -1)
echo "file: $F"
curl -fsSL -o "$F" "https://nodejs.org/dist/latest-v22.x/$F"
grep " $F\$" SHASUMS256.txt | sha256sum -c -
rm -rf /opt/node22 && mkdir -p /opt/node22
tar -xJf "$F" -C /opt/node22 --strip-components=1
for b in node npm npx; do ln -sf "/opt/node22/bin/$b" "/usr/local/bin/$b"; done
hash -r
echo "node: $(/usr/local/bin/node --version)"
/usr/local/bin/npm config set prefix /usr/local
/usr/local/bin/npm install -g --silent @anthropic-ai/sandbox-runtime docx pptxgenjs pdf-lib > /tmp/npm2.log 2>&1 && echo npm_ok
srt --version 2>&1 | head -1
NODE_PATH=/usr/local/lib/node_modules /usr/local/bin/node -e "require('docx');require('pptxgenjs');require('pdf-lib');console.log('node libs ok')"
