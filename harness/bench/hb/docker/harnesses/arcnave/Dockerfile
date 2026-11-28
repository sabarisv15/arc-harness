# Arcnave Rust harness as a Harness-Bench harness image (2026-11-26).
# Build context = the Harness-Bench repo root (tools/harness_runtime.py build_harness_image), with this folder copied
# to docker/harnesses/arcnave/ and the harness bundle in docker/harnesses/arcnave/bundle/ (build_hb_image.sh).
# The task toolchain below is the benchmark's own (same pinned bases, requirements.lock, apt packages and frontend
# block as its other harness images), so the agent sees the same programs whichever harness runs. Only the last block
# is ours: one static binary and its run-time files; nothing is installed at run time.
FROM python:3.12-slim-bookworm@sha256:d50fb7611f86d04a3b0471b46d7557818d88983fc3136726336b2a4c657aa30b AS task-toolchain

ARG PIP_INDEX_URL
ARG PIP_EXTRA_INDEX_URL
ARG PIP_TRUSTED_HOST
COPY docker/openclaw/requirements.lock /tmp/harnessbench-requirements.lock
RUN python -m pip install --disable-pip-version-check --no-cache-dir \
      --requirement /tmp/harnessbench-requirements.lock \
    && rm /tmp/harnessbench-requirements.lock

FROM python:3.12-slim@sha256:57cd7c3a7a273101a6485ba99423ee568157882804b1124b4dd04266317710de

RUN apt-get update \
    && apt-get install -y --no-install-recommends bash ca-certificates curl git ripgrep sqlite3 \
    && rm -rf /var/lib/apt/lists/*

# BEGIN MULTIMODAL FRONTEND AGENT TOOLCHAIN
ENV PLAYWRIGHT_BROWSERS_PATH=/ms-playwright \
    NODE_PATH=/usr/local/lib/node_modules:/opt/frontend-deps/node_modules \
    npm_config_cache=/opt/npm-cache
RUN apt-get update \
    && apt-get install -y --no-install-recommends nodejs npm \
    && npm install --global playwright@1.55.0 \
    && playwright install --with-deps chromium \
    && mkdir -p /opt/frontend-deps /opt/npm-cache /ms-playwright \
    && cd /opt/frontend-deps \
    && npm init -y \
    && npm install --package-lock=false \
       @vitejs/plugin-react@4.3.4 \
       vite@5.4.11 \
       typescript@5.6.3 \
       react@18.3.1 \
       react-dom@18.3.1 \
       lucide-react@0.468.0 \
       @types/react@18.3.12 \
       @types/react-dom@18.3.1 \
    && chromium_path="$(find /ms-playwright -path '*/chrome-linux/chrome' -type f -print -quit)" \
    && ln -sf "$chromium_path" /usr/local/bin/chromium \
    && chown -R 1000:1000 /opt/frontend-deps /opt/npm-cache /ms-playwright \
    && npm cache verify \
    && rm -rf /var/lib/apt/lists/*
COPY docker/harnesses/multimodal-npm /opt/harnessbench/frontend-bin/npm
RUN chmod 0755 /opt/harnessbench/frontend-bin/npm
ENV PATH="/opt/harnessbench/frontend-bin:${PATH}"
# END MULTIMODAL FRONTEND AGENT TOOLCHAIN

RUN useradd --create-home --uid 1000 harness
COPY --from=task-toolchain /usr/local/ /usr/local/
COPY docker/openclaw/verify_toolchain.py /opt/harnessbench/verify_toolchain.py

# The Arcnave harness: static musl binary, base config, config renderer (bundle/, made by build_hb_image.sh).
# /work and /spill are names the harness's tool output may use; the root file system is read-only at run time, so
# they are made here (both point into the writable mounts).
COPY docker/harnesses/arcnave/bundle/ /opt/arcnave/
COPY docker/harnesses/arcnave/entrypoint.sh /opt/harness/bin/run
RUN ln -sf /usr/local/bin/python3 /usr/bin/python3 \
    && python /opt/harnessbench/verify_toolchain.py --python-only \
    && chmod 0755 /opt/harness/bin/run /opt/arcnave/arc-harness \
    && chmod -R a+rX /opt/arcnave \
    && mkdir -p /opt/arcnave/noskills \
    && ln -s /workspace /work \
    && ln -s /state/arcnave/data/spill /spill \
    && ARCNAVE_ROOT=/opt/arcnave ARCNAVE_SKILLS_DIR=/opt/arcnave/noskills ARCNAVE_SANDBOX_BACKEND=unsafe \
       ARCNAVE_ALLOW_UNSAFE_SANDBOX=1 ARCNAVE_DATA_DIR=/tmp/arcnave-build-check \
       /opt/arcnave/arc-harness config /opt/arcnave/config_hb.yaml > /dev/null \
    && rm -rf /tmp/arcnave-build-check

USER 1000:1000
ENTRYPOINT ["/opt/harness/bin/run"]
