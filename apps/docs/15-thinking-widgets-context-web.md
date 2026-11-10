# Thinking control, a picture in every answer, 1M context, web search (2026-10-25)

Checked on the G4 VM (`arcnave-train-v3`, RTX PRO 6000 96 GB, Spot): Qwen3.8-27B bf16 on vLLM 0.32.0 (the
`gce_serve_27b.sh` setup), plus a short look at Gemma 4 31B on the same VM. The VM was preempted once (16:32 IST)
and restarted. Probe scripts were kept outside the repo; the numbers below are from single runs (small samples).

## 1. Thinking control: Qwen

What the gateway already sends when `GATEWAY_THINKING=on`: `enable_thinking`, `reasoning_effort`
(`GATEWAY_REASONING_EFFORT=medium`) and `thinking_token_budget` (`GATEWAY_THINKING_BUDGET=4096`).

Checked in the vLLM 0.32 code on the VM and with live requests:

- **`reasoning_effort` reaches the model.** vLLM passes it to the chat template (`chat_completion/protocol.py:630`; the
  vLLM docs only say that it sets `enable_thinking`, and list low/medium/high/none, but 0.32 also accepts `xhigh`).
  Qwen's template accepts `xhigh` (default), `medium` and `low`, and turns it into one system line, e.g. low: "Keep your
  thinking brief and focused...". It is a soft instruction, not a limit.
- **`thinking_token_budget` is a hard limit.** It works because `--reasoning-parser qwen3` is on (without it vLLM rejects
  the request). When the budget is spent, vLLM forces `</think>` and the model writes the answer.

| question | setting | thinking tokens | time | answer |
|---|---|---|---|---|
| 4 Ω ∥ 12 Ω, + 3 Ω, 12 V (easy) | low / medium / xhigh / medium + budget 300 | 275 / 292 / 160 / 284 | 21–32 s | 1.5 A, all right |
| integer pairs with x² + y² = 2025 (harder) | low | 1,640 | 100 s | 12, right |
| | xhigh | 2,084 | 106 s | 12, right |
| | xhigh + budget 200 | 199 (cut) | 29 s | 12, right |

About 21 tokens/s for one request, so the current 4,096 budget can mean ~3 minutes of thinking.

**Ways to stop overthinking, from cheapest:**
1. Lower `GATEWAY_THINKING_BUDGET` to 1,024–2,048 (~50–100 s at most). One env change. Check the NEET score (docs/13)
   does not drop before adopting.
2. `GATEWAY_REASONING_EFFORT=low`. Small effect (−20% thinking on the hard question above).
3. **Adaptive thinking in the gateway (not built):** choose per message. Greetings, small talk and short definitions
   get thinking off; numericals, derivations, "solve / find / prove", pictures of questions and NEET/JEE doubts get
   thinking on with the budget. Rules in `think_kwargs` (`backend/gateway/app.py`), no extra model call. A small-model
   classifier is possible but adds a call and needs the `small` profile.
4. Optional: `--reasoning-config` with a softer end string (the vLLM docs example ends thinking with "I have to give
   the solution based on the reasoning directly now.</think>"), so a cut-off reads naturally. Not tested.

Note: the VM's `.env` has `GATEWAY_SHOW_REASONING=on`. That is a testing setting: the thinking can quote the system
prompt to students.

## 2. A widget (animation or illustration) in every answer

Possible with one prompt change: `backend/gateway/prompts/system.md` line 41 says "Skip the widget for short definitions,
greetings, or when a picture adds nothing". The test replaced it with "one widget in EVERY answer that explains
something; skip only greetings and small talk". **Measured on Gemma 4 31B only, not on Qwen**, 5 questions, thinking off:

| prompt | answers with a widget | widgets valid | tokens per answer |
|---|---|---|---|
| current rule | 4/5 | 3/4 | 451–848 |
| "every answer" | 5/5 | 3/5 | 447–942 |

Broken widgets: `motion` written with `"type": "uniform_accel"` (the kind in the type field) twice, and a `circuit`
with `\Omega` inside the JSON string (an invalid escape). Cost: a JSON widget adds roughly 200–500 tokens (~10–25 s
on Qwen); a `widget:html` can be up to 12 KB (~3–4K tokens, 2–3 minutes).

To do it well: (a) the prompt change, preferring the JSON types over `html`; (b) a gateway check that repairs or drops
broken widget JSON (the two errors above are mechanical); (c) measure on Qwen with the student set before adopting.
This reverses the visual-explainer skill's rule ("Most doubts need none"), so it is an owner decision.

## 3. 1M context

- Qwen3.8-27B: 262,144 tokens native; the VM already serves `--max-model-len 262144`. 1M needs YaRN (model card:
  `rope_parameters` `rope_type: yarn`, `factor: 4.0`, `original_max_position_embeddings: 262144`, via `--hf-overrides`,
  `VLLM_ALLOW_LONG_MAX_MODEL_LEN=1`, `--max-model-len 1000000`).
- Memory: 16 of the 64 layers are full attention, 4 KV heads × 256 dims, so the KV cache is 64 KiB per token in bf16:
  **1M tokens = 64 GiB** (config.json: 64 layers, every 4th full attention, `num_key_value_heads` 4, `head_dim` 256).
  The bf16 setup has about 24 GiB of KV (~393K tokens). That does not fit even with an fp8 KV cache (32 GiB). The
  official `Qwen/Qwen3.8-27B-FP8` weights (30.9 GB, 28.75 GiB) plus an fp8 KV cache (`--kv-cache-dtype fp8`) should fit
  one 1M conversation on the 96 GB card (arithmetic only, not tested). The
  laptop and the 24 GB Q4 target cannot do it.
- Downsides: the model card warns that static YaRN can hurt short texts, and every student chat is short. Reading
  1M tokens takes minutes, and one long chat fills the GPU for everyone else.
- **Verdict: not worth it for student chat.** Keep 262K native; textbook passages (RAG) bring in what is needed. Turn
  YaRN on only for a separate long-document job, if one is needed.

## 4. Web search and web fetch

**Conflicts with the project rule "Stay offline"** (CLAUDE.md; `librechat.yaml` has `webSearch: false`). Owner
decision first. If allowed:

- LibreChat's built-in web search needs a search provider (Serper, SearXNG, Tavily or Keenable), a scraper
  (Firecrawl, Tavily or Keenable) and optionally a reranker (Jina or Cohere). Only SearXNG is self-hosted; Firecrawl can
  take a custom URL. It can be switched on per chat (the + menu, Tools) for non-agent endpoints, and runs through
  LibreChat's agents framework, so the model calls would still go to our gateway. But LibreChat itself calls the search
  and scraper services and adds the results as tool messages, which the gateway's screen does not check (it screens the
  student's message). It also needs `web_search` back in `endpoints.agents.capabilities`. Not tested.
- Better: two gateway tools, `web_search` and `web_fetch`, in the same loop as `run_code` (`backend/gateway/workspace.py`).
  Search through a self-hosted SearXNG container (no API key, but queries still go out to the search engines).
  Fetch with httpx plus text extraction, a domain allowlist (NCERT, the TN textbook site, Wikipedia), the safety screen
  on fetched text, and a "from the web, not your textbook" label with the links. The two tool descriptions would cost
  ~300 prompt tokens (MCP cost ~9,600). Risks: student privacy (queries leave the school), prompt injection from
  pages, unsafe content.
- Not built, not tested.

## 5. Gemma 4 31B (bf16, vLLM 0.32, `--reasoning-parser gemma4`)

- 8/8 easy questions right with thinking off, on, and on + 1,024 budget. Thinking was short: 50–950 tokens, mean
  ~500. No overthinking on this set. The set is too easy to rank reasoning (Qwen also gets these right).
- **KV cache only 41,445 tokens** at 0.85 GPU memory (Qwen: ~393K), so about one long chat at a time. Every 6th of
  its 60 layers is full attention (10 layers, 4 KV heads × 512 dims), the other 50 are sliding-window (1,024 tokens,
  16 KV heads). The vLLM recipe says an fp8 KV cache roughly halves KV memory (not tried). The owner found it slower
  than Qwen in the chat UI. Decision: stay with Qwen.
- vLLM serves Gemma 4 with thinking off unless `enable_thinking` is sent (vLLM recipe); the probe sent it explicitly.
- The model (59 GB) is still on the VM at `/opt/arc/gemma-4-31b-it`; delete it to free disk if not needed.

## Sources (checked 2026-10-25)

- Qwen3.8-27B model card and config.json: https://huggingface.co/Qwen/Qwen3.8-27B (context, YaRN, static-YaRN warning,
  `reasoning_effort` values, layer layout, KV heads, head dim)
- Qwen3.8-27B-FP8 file sizes: https://huggingface.co/Qwen/Qwen3.8-27B-FP8
- vLLM 0.32 reasoning outputs (thinking budget, `--reasoning-config` optional, end-string example):
  https://docs.vllm.ai/en/v0.32.0/features/reasoning_outputs/ ; quantized KV cache:
  https://docs.vllm.ai/en/stable/features/quantization/quantized_kvcache/
- Gemma 4 31B model card, config.json and vLLM recipe: https://huggingface.co/google/gemma-4-31B-it ,
  https://recipes.vllm.ai/Google/gemma-4-31B-it
- LibreChat web search: https://www.librechat.ai/docs/features/web_search ; all chats use the agents framework
  (maintainer): https://github.com/danny-avila/LibreChat/discussions/11579
- SearXNG ("aggregates results from up to 261 search services", self-hosted): https://docs.searxng.org/
