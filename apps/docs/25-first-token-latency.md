# 25. First-answer delay in the desktop app: root cause and fix (2026-11-06)

Owner: "1st thinking ku exactly 6-8 seconds aaguthu, ena root cause?" Then: "previous sessions paathuka, only proven fix
tha pananum".

## Measured (app trajectories `D:\arcnave-local\data\harness\trajectories`, 61 messages, 2026-11-04 to 11-06)
| | First message of a chat | Later messages |
|---|---|---|
| Harness time before the model request | median 1.99 s | 0.01 s |
| Time to first token | median 3.1 s (prompt cache never hit: `cached_tokens` 0 in 35/35) | 2.5 s (10K cached) |
A plain "hi" (24 thinking tokens) took 6.0 s for its first step, so the thinking is not the cause.

Same 10,232-token request (scratchpad `ttft.json`), time to first byte:
| Path | Time |
|---|---|
| On the VM itself (`localhost:8000`) | 0.006-0.009 s |
| Laptop -> IAP tunnel `:18000`, new connection | 2.27-2.38 s |
| Laptop -> IAP tunnel, `/v1/models` (no model work), new connection | 1.92-1.95 s |
| Laptop -> IAP tunnel, same connection kept alive | `/v1/models` 0.26 s, chat 0.40 s |
| Laptop -> public `sslip.io` link (TLS), new connection | 1.08-1.23 s |

## Root cause
1. Every model request opened a new TCP connection (`harness/llm.py` `_post_sync`, `models_sync`, `context_window`).
   The desktop app reaches the VM with `gcloud compute start-iap-tunnel`, which opens a new IAP WebSocket to Google
   for every TCP connection: ~1.9 s before the request reaches vLLM, on every step of every answer.
2. `api.py` makes a new `VLLMClient` per chat, and its `context_window()` cache lived on that object, so every chat
   started with a `/v1/models` call on another new connection: the ~2.0 s before the first request.
Both together: ~4 s of the 6-8 s; the rest is prompt prefill without cache plus thinking and answer tokens.

## Earlier sessions (checked before fixing)
- 2026-11-01: the app moved from one `ssh -L` stream to `start-iap-tunnel` because 6 parallel image requests stalled
  on one stream (`desktop/vm.cjs:155-158`). The fix below keeps one connection per parallel request.
- No earlier session measured or changed the per-connection cost; "TTFT 0.85 s cold / 0.09 s cached" (2026-11-02)
  was measured on the VM, not through the tunnel. Local Anthropic rule files have no rule on HTTP connection reuse.

## Fix (proven practice, written for the stdlib client; `llm.py` stays standard-library only)
Sources:
- Anthropic Python SDK docs (platform.claude.com/docs/en/cli-sdks-libraries/sdks/python): each client sends its
  requests through one httpx client with connection limits; connections are closed only when the client is closed
  ("Managing HTTP resources"); the SDK sets TCP keep-alive ("Long requests").
- httpx docs, "Why use a Client?": connection pooling reuses the TCP connection instead of recreating one per request;
  "reduced latency across requests (no handshaking)".
- httpcore (httpx's transport): an idle pooled socket that is readable has been closed by the peer and is discarded.
Changes in `D:\arcnave-local\harness\harness\llm.py`:
- A process-wide pool of kept-alive connections per server (up to 20 idle = `subagents_allowed`), TCP keep-alive on
  new connections; a connection returns to the pool only when its reply was read to the end; an aborted or broken
  stream is closed. A pooled connection the peer closed is detected before reuse, or on send, and replaced by a
  fresh one without using a retry. Parallel requests each take their own connection.
- The served context window is cached per process and (base_url, model); a failed lookup is not cached.
Tests: `tests/test_llm_pool.py` (6 tests: reuse, streamed reuse, aborted stream not pooled, closed idle connection
replaced, 5 parallel calls on 5 connections then reused, one `/v1/models` per process). Full suite: 573 run, the same
6 failures + 2 errors as before the change (ingest/parsers/context-overflow tests, unrelated).

## Result through the real tunnel (`D:\arcnave-compare\t15_pool`, new chats)
| | Before | After |
|---|---|---|
| Harness time before the request, new chat | ~2.0 s | 0.01-0.02 s (2.06 s once, for the first chat after the harness starts) |
| Time to first token, first step | ~3.1 s | ~1.15 s |
| "hi", first step done | ~6 s | 1.4-1.6 s |
| Later step of the same answer | ~2.3-2.5 s TTFT | 0.65 s (one sample) |
The app was restarted 2026-11-06 22:43 with this code.

## First message of a chat misses the prompt cache (investigated 2026-11-06, no harness fix)
Owner: "Yes, look into it" (same rule: proven fixes only).
- Where chats differ: the desktop `<environment>` names the chat's own folder (`workspaces\owner\t_<id>`) and scratch
  folder, at token ~4,989 of ~10,400 (tools are rendered first by the template, then the system text). Everything
  before is identical across chats.
- Server: Qwen3.8-Flash-Next is a hybrid model (GDN linear attention); vLLM runs it with `mamba_cache_mode: 'align'`,
  attention block forced to 3,008 tokens, chunked prefill 6,019, MTP speculative decoding, community build
  `0.1.dev21830`. vLLM docs: "align" caches the state only "of the last token of each scheduler step and when the
  token is at position i * block_size"; "all" (every block) is the default only for models that support it.
- Direct requests through the tunnel (`max_tokens` 1, fresh prefix each test):
| Request | Cached tokens |
|---|---|
| A new prompt (10,415) | 0 |
| A again, identical | 10,415 |
| Same up to the folder block, other folder (shares 10,131 tokens) | 0 |
| Same system, longer user message | 10,390 |
| A plus new turns (a follow-up message) | 10,390 |
| After a warm-up request with exactly the shared 10,131 token ids (Anthropic cookbook "speculative caching", GH2-18-03): chat 1, chat 3 | 0, 0 |
- Tried and reverted: moving the folder lines to the end of the system message (documented practice: stable content
  first, volatile last, GH1-20-08 / BUILD-32-01 / LOG-01-D151). Shared prefix grew from ~4,989 to 10,131 tokens, but
  new chats still got 0 cached tokens, with or without the warm-up. No measured benefit, so the change was removed;
  a note stays in `prompts.py`.
- Conclusion: on this server only a continuation of the same conversation reuses the cache; a new chat always pays
  the full ~10K-token prefill (~0.5-0.9 s of the remaining ~1.15 s first token). The cause is in the server's
  hybrid-model cache, not in the harness. Possible server-side routes (untested, VM owned elsewhere): a vLLM build
  where this model supports `mamba_cache_mode all`, or the fine-grained align checkpoints newer vLLM docs describe
  for MTP; check that version's docs first.

## Fixed 2026-11-16: the environment block leaves the system message
Owner: "proven fix venum" / "ne guess panatha, fix thedu".
- Server now: VM v6 serves nvidia/Qwen3.8-Flash-Next-FP4-Local with the NVIDIA card's flags (`--mamba-cache-mode
  align`, block 64, chunked prefill 6,019, MTP 3). Its startup log says: "Request-boundary recurrent checkpoint caching
  is enabled. Supported chat requests retain leading instructions, the complete prompt, and the response endpoint."
  (`--recurrent-checkpoint-policy auto` -> `request_boundaries`; vLLM issue #45238 explains why align mode misses a
  shared prefix whose checkpoint falls in request-unique tokens.) So the reusable state ends where the whole system
  message ends: anything chat-specific inside it makes every new chat a miss, wherever it sits.
- Direct test (23K-token static system message): folder at the end of the system message, new chat: 0 cached; folder
  in the user message instead, new chat: 23,218 of 23,244 cached, first token 4.3 s -> 1.8 s.
- Fix (source: Agent SDK docs SDK-19-37, "environment details ... do not affect the system-prompt cache because they
  are delivered in the conversation"; CC1-30-25, Claude Code puts such context inside a user message): Context sends
  the per-chat `<environment>` block as a user-role `[Harness note]`, merged into the first user turn
  (`harness/context.py`, Rust `src/context.rs`). Tests: Python 820/821 (one unrelated timing test, passes alone),
  Rust 115/115 (context fixture regenerated).
- Through the harness (spare port, same VM, desktop config): old binary, two new chats: 0 and 0 cached of ~16,900;
  new binary: 15,924 of ~16,927 cached on each new chat after the first.

## Still open
- If the VM's served context length changes while the harness runs, the cached window is stale until the harness
  restarts (the app restarts it on Turn on).
