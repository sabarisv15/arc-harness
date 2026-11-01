#!/usr/bin/env bash
# Serve Qwen3.8-27B for the harness on one RTX PRO 6000 (96GB) with vLLM.
# Modes: ./serve.sh mtp      -> NVFP4 + built-in MTP speculative decoding (stable, ~150 tok/s)
#        ./serve.sh dflash2  -> NVFP4 + DFlash2 drafter (needs vLLM build with dflash PRs; ~200+ tok/s)
#        ./serve.sh plain    -> NVFP4, no spec decode (baseline)
#        ./serve.sh fast     -> second model Qwen3.6-35B-A3B on port 8001
set -euo pipefail
MODE="${1:-mtp}"
# vLLM's has_flashinfer() needs nvcc on PATH (or flashinfer-jit-cache); CUDA toolkits usually live here
for d in /usr/local/cuda/bin /usr/local/cuda-13.0/bin /usr/local/cuda-12.9/bin; do [[ -x "$d/nvcc" ]] && export PATH="$d:$PATH" && break; done
MODEL="${ARCNAVE_MODEL_PATH:-Inferact/Qwen3.8-27B-NVFP4}"        # alt: RadixArk/Qwen3.8-27B-NVFP4-BF16-LMHead (dense lm_head, needed for DFlash2)
SERVED="${ARCNAVE_SERVED_NAME:-qwen3.8-27b}"
PORT="${ARCNAVE_VLLM_PORT:-8000}"
CTX="${ARCNAVE_MAX_LEN:-131072}"          # 100K effective + headroom; 262144 possible but KV cache shrinks
UTIL="${ARCNAVE_GPU_UTIL:-0.90}"           # leave room for sidecars (embeddings/PII) if you run them on the same GPU
# Extra vLLM flags, e.g. ARCNAVE_VLLM_EXTRA="--attention-backend TRITON_ATTN" when FlashInfer cubins are missing
# (vLLM 0.31 + flashinfer 0.7 without nvcc dies in CUDA-graph capture: "FlashInfer backend is not available").
EXTRA=(${ARCNAVE_VLLM_EXTRA:-})
COMMON=("${EXTRA[@]}" --served-model-name "$SERVED" --port "$PORT" --tensor-parallel-size 1
        --max-model-len "$CTX" --kv-cache-dtype fp8 --gpu-memory-utilization "$UTIL"
        --enable-prefix-caching --max-num-batched-tokens 8192 --max-num-seqs 16
        --reasoning-parser qwen3 --enable-auto-tool-choice --tool-call-parser qwen3_coder)
# ARCNAVE_TEXT_ONLY=1 skips the vision tower (saves memory) — but then view_pages / VLM OCR in ingest will not work.
if [[ "${ARCNAVE_TEXT_ONLY:-0}" == "1" ]]; then COMMON+=(--language-model-only); fi
case "$MODE" in
  plain)
    exec vllm serve "$MODEL" "${COMMON[@]}" ;;
  mtp)
    # vLLM 0.27.1+: num_speculative_tokens max 3 (4 crashes the engine on some builds)
    exec vllm serve "$MODEL" "${COMMON[@]}" --speculative-config '{"method":"mtp","num_speculative_tokens":3}' ;;
  dflash2)
    # requires vLLM with DFlash support (PRs #52816/#52883 or z-lab fork) + dense bf16 lm_head checkpoint
    MODEL="${ARCNAVE_MODEL_PATH:-RadixArk/Qwen3.8-27B-NVFP4-BF16-LMHead}"
    exec vllm serve "$MODEL" "${COMMON[@]}" --speculative-config '{"method":"dflash","model":"z-lab/Qwen3.8-27B-DFlash2","num_speculative_tokens":7}' ;;
  fast)
    exec vllm serve "${ARCNAVE_FAST_MODEL_PATH:-Qwen/Qwen3.6-35B-A3B-FP8}" --served-model-name qwen3.6-35b-a3b --port 8001 \
      --max-model-len 65536 --kv-cache-dtype fp8 --gpu-memory-utilization 0.35 --enable-prefix-caching \
      --reasoning-parser qwen3 --enable-auto-tool-choice --tool-call-parser qwen3_coder ;;
  *) echo "unknown mode $MODE"; exit 1 ;;
esac
