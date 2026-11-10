# Audit 01: context window, prompt caching, thinking preservation, context editing, compaction, images

Date: 2026-11-06. Read-only audit of `D:\arcnave-local\harness` against the current Anthropic docs. Nothing in the
code, config, model server or VM was changed.

**Scope and method**
- Config in force: `config.desktop.yaml`, with `auto_compact: true` (line 61), `clear_tool_results_after_tokens: 100000`
  (63), `medium_effort: true` (108), `clear_tool_results: true` (113), `keep_loop_thinking: true` (119) and
  `clear_warning: true` (120). The window is 974,592 tokens, read from `/v1/models`.
- Docs fetched today as `.md`:
  - platform.claude.com/docs/en/build-with-claude/: preserved-thinking, thinking, context-editing, compaction (all
    subpages), prompt-caching, cache-diagnostics, context-windows, effort, task-budgets,
    mid-conversation-system-messages, vision, message-threads, release-notes/overview.
  - code.claude.com/docs/en/: prompt-caching, context-window, how-claude-code-works, model-config.
- How "new" was decided: the raw 10-29 doc snapshots are not on this machine, so I could not diff the text. Each
  current rule was searched for in `docs/anthropic-rules/*.md`. A rule counts as new only if it is not in those tables.
  Rule IDs from the 10-29 tables are reused. New rules get IDs `CTX-N-xx`.
- Model caveat: the model is Qwen3.8-Flash-Next on vLLM. Thinking signatures, the prefix check and the server-side
  features do not exist there, so they apply only as practices to copy. Where a rule's reason is "signature
  validity", the benefit for Qwen is marked *inferred*.
- Server caveat (docs/25): vLLM runs this hybrid model with `mamba_cache_mode: align`. The Qwen template renders the
  tools first, then the system text. Only a continuation of the same conversation reuses the cache. Any edit inside
  the history costs a re-prefill from the edit point, or from the block boundary before it.

## Addendum (2026-11-07, re-check after the audit)

The harness changed while this audit ran. File:line references below are from the snapshot read on 2026-11-06; in the
current code, for example, `drop_turn_thinking` is at `context.py:185` and `_take_steering` at `orchestrator.py:430`
(called at 1102 and 1486). The status of each item now:
- **Findings 1 and 3** (steering wipes thinking; prior turns' thinking dropped): **addressed but not measured.** A new flag
  `keep_prior_thinking` (`config.py:266`, on in `config.desktop.yaml:120`) skips `drop_turn_thinking` in `add_user`
  (`context.py:176-183`). That covers both the new-message path and the steering path. The 3-run A/B is still open.
- **Finding 2** (forced final drops the tools): **addressed but not measured.** Forced finals now keep `tools` and send
  `tool_choice: "none"` (`orchestrator.py:1106-1114`). Write-only steps keep `auto` and rely on the refusal. Whether this
  vLLM build still renders the tools with `tool_choice: none` has not been checked on the server.
- **Thinking reaching the model** (memory note, verified 2026-11-06 with /tokenize): this vLLM renders past thinking only
  from the `reasoning` field. Since 2026-11-06 `llm.py:91` copies `reasoning_content` to `reasoning`. Before that, no
  kept thinking reached the model, so the thinking rows in the table are about the behaviour from 2026-11-06 on.
- **Findings 4 and 5** (summary call, re-read files in a harness note): not re-checked; assume they are still open.

## 1. Rule table

| ID | Current doc rule (+ URL) | Harness now (file:line) | Verdict | Impact | Proven fix (source) or "no documented method" | Confidence |
|---|---|---|---|---|---|---|
| BUILD-01-12 / BUILD-10-13 / BUILD-08-04 (re-check) | 5.x models keep earlier turns' thinking by default: "Keep all prior turns: Claude Opus 4.5 and later Opus models". Preserving it has "no negative effect on model performance". Clearing it invalidates the cache from that point. platform …/build-with-claude/thinking#thinking-block-preservation-by-model; …/context-editing#thinking-block-clearing | `context.py:176-191`: `add_user` calls `drop_turn_thinking`, which pops `reasoning_content` from every assistant message at each new user message and invalidates the cache from the first of them (`_invalidate_from`, `context.py:187`). `llm.py:313-315` sends `preserve_thinking: true`, so the template would render the old thinking if the harness kept it. | DIFFERENT | M. Each follow-up re-prefills the previous turn (its tool results and images), which raises first-token time. The model also loses its earlier reasoning. | Stop dropping at a new user message (keep all). Clear old thinking only when space is needed, oldest first, never a gap (thinking.md: "Use thinking block clearing if you need to reclaim space"; preserved-thinking: removing from the start is valid, a gap is not). Run a 3-run A/B on the three datasets before adopting (CLAUDE.md work loop). | Docs explicit for Claude. Benefit for Qwen inferred: its card has "Preserve Thinking", but older-turn thinking was never measured on this model. |
| BUILD-15-06 / BUILD-12-02 (re-check, new code path) | "A tool-use loop is one assistant turn"; return its thinking "complete and unmodified". Input typed while the agent works is relayed after the next tool result so the model folds it into the running work. platform …/thinking#thinking-with-tool-use; …/mid-conversation-system-messages#when-to-use-a-mid-conversation-system-message | `orchestrator.py:420-427` `_take_steering` calls `ctx.add_user`, which drops ALL thinking, including the in-progress loop's (`context.py:177-178`). It is called mid-run at `orchestrator.py:1011` (each step) and `orchestrator.py:1367` ("send now"). | DIFFERENT (found by reading code; not reproduced from logs) | M-H. A student who types while the agent works wipes the agent's in-progress reasoning and its cached prefix back to the turn start. | Append the steering text without `drop_turn_thinking`, for example an `add_user(..., drop_thinking=False)` path used only by `_take_steering`. Source: the same two doc sections. Qwen has no mid-conversation system role, so the text stays a user turn after the tool results (`llm.py:60-97`). | Docs explicit. Code path verified by reading. |
| BUILD-14-10 / BUILD-14-16 / BUILD-31-08 (re-check) | Changing `tools` is an invalid edit; changing `tool_choice` is valid ("Add, remove, rename, or edit a tool in `tools`" → Invalid). Withdraw tools with `tool_removal` messages, not by editing `tools`. Gateways should "use `tool_choice: none` instead of removing tools". platform …/preserved-thinking#what-counts-as-an-edit; …/mid-conversation-system-messages#mid-conversation-tool-changes | `orchestrator.py:1014-1018` sends only write/edit schemas on `write_only` and `tools=None` on `force_final` (budget stop, loop stop, verify cap, hook stop). The Qwen template renders tools first (docs/25), so this final step re-prefills the whole conversation. Calls the model still makes are refused at `orchestrator.py:1129-1135`. | DIFFERENT | M. A full re-prefill of up to hundreds of K tokens on the final, user-visible step of every forced finish. | Keep the full `tools` list. Send `tool_choice: "none"` on `force_final`, and on `write_only` a note that only write/edit remain; the existing refusal at 1129-1135 enforces both (preserved-thinking edit table; BUILD-14-16). Check first that this vLLM build keeps tools in the prompt with `tool_choice: none`: vLLM has an opt-in `--exclude-tools-when-tool-choice-none`. | Docs explicit. The vLLM behaviour is inferred and must be checked on the server. |
| BUILD-08-10 / B1 (re-check) | Tool-result clearing: trigger default "100,000 input tokens", keep "3 tool uses", `clear_at_least` none; clearing invalidates the cache from the cleared point. On 5.1+ only server-side edits keep later thinking valid; shorten results before the first send, not after. platform …/context-editing#configuration-options-for-tool-result-clearing; …/preserved-thinking#replace-prefix-edits | `context.py:495-508` (`_auto_clear`) runs from 100K in auto mode (yaml:63, 113). `context.py:328-357` keeps the last 3, `clear_at_least` 10K (`config.py:248-249`), with placeholders that give a spill path or say re-run. Warning at 85% (`context.py:510-521`). | SAME as API context editing (opt-in strategy). DIFFERENT from Claude Code, whose docs describe only compaction near the window. | L | None needed. A client-side clear costs Qwen the same cache as a server-side clear, and there is no signature to break. The owner chose 100K for Qwen's long-context decline (config.py:122-124). | Docs explicit |
| CC1-05-29 / CC1-05-30 (re-check) | When a request limit would be passed, Claude Code "removes a batch of the oldest images and PDFs": one slow turn per batch. code …/prompt-caching#accumulating-many-images (API limit 600 images, 128 MB: platform …/vision#request-limits) | `context.py:272-295` with `orchestrator.py:864-870`: past 40 images the oldest viewed images become stubs, down to 30, in one pass (`config.py:202-203`). Attached PDF pages are never stubbed (`context.py:277-279`). | SAME batch practice. The trigger is DIFFERENT: a fixed 40, against Claude's request limits. | L | No change needed. The 40/30 marks are an owner choice for Qwen and no doc gives a value for Qwen. Attached pages are exempt, while Claude Code also removes PDFs; the window guard `attach_max_window_frac` 0.5 limits the risk. | Docs explicit |
| BUILD-14-07 / BUILD-15-13 / CC1-05-9 (re-check, status changed) | A per-turn reminder is a turn-scoped system message, `clear_at: "next_user_message"`: it "renders for one turn and then costs nothing". A tool-result-only user message counts as the next user message. Do not inject-then-delete other notes. platform …/mid-conversation-system-messages#turn-scoped-system-messages | `context.py:205-212` `add_note` stores notes in history and never deletes them (`orchestrator.py:1007-1013`). Only `TRANSIENT_NOTES` (budget, time, stop notes; `orchestrator.py:108-119`) ride one request. | SAME (DIFFERENT on 10-29) | L | None. The model sees exactly what a turn-scoped message would show it: the note until the next tool result or user message. | Docs explicit |
| BUILD-15-11 (re-check, status changed) | A system message is "Not a place for untrusted content"; file text you treat as untrusted goes in a user turn, without operator authority. platform …/mid-conversation-system-messages#limitations; …/preserved-thinking#faq | After compaction `_recent_files_block` (`orchestrator.py:1496-1520`) pastes up to 5 workspace files into `COMPACTED_NOTE` (`prompts.py:350-353`), a `[Harness note]`. The system prompt tells the model to "follow" bracketed harness notes (`prompts.py:107-108`). | DIFFERENT (SAME on 10-29, before files were re-attached) | L. Runs only after a ~941K compaction, but a student's or web-downloaded file then carries app-instruction weight. | Send the re-read files as file content, outside the `[Harness note]` label: a separate message or block saying "current content of files you read", as Claude Code re-attaches them as `Read` results. Sources: the two doc sections above; code …/context-window#what-survives-compaction. | Docs explicit. Risk inferred. |
| BUILD-14-12 / CTX-N-01 (FAQ rule) | If you write the summary yourself, strip thinking from carried turns: "Strip `thinking` and `redacted_thinking` blocks from the turns you carry across". The recommended scheme is simple compaction. platform …/preserved-thinking#faq; #custom-compaction-on-the-client | `context.py:467-490` `summarize_all_users` keeps the tail (`keep_last_turns_unmasked`) with its `reasoning_content` after a self-written summary. | DIFFERENT | L (compaction only near 941K) | Pop `reasoning_content` from the kept tail at compaction (preserved-thinking FAQ). Keeping every user message verbatim follows Claude Code ("The summary keeps your requests", how-claude-code-works), so that part stays. | Docs explicit for Claude. Benefit for Qwen inferred (no signature). |
| CC1-05-25 (re-check) | The summary request "repeats your conversation's system prompt, tools, and the history being summarized", ending with a summarization instruction, so a warm cache makes it cheap. code …/prompt-caching#compacting-the-conversation | `context.py:477-486`: own system prompt (`SUMMARIZER_AUTO_SYSTEM`) plus the history rendered as text in ≤100K chunks, refined in sequence. Nothing reuses the conversation's cached prefix. | DIFFERENT | L-M. At ~941K that is a cold prefill of the whole history in ~10 sequential calls. | Send the real messages (same system and tools) plus a final summarize instruction (CC prompt-caching). docs/25 shows this server reuses a continuation's prefix ("A plus new turns" cached), so the reuse should hold. Whether Qwen summarises 940K in one call is untested. | Docs explicit. Benefit inferred. |
| CC1-04-6 (re-check) | "the summarization request inherits your session's extended thinking configuration". code …/context-window#what-survives-compaction | `context.py:485` `enable_thinking=False`, effort low. | DIFFERENT | L | Thinking on for the summary call (same source). Measure summary quality first. | Docs explicit |
| BUILD-10-10 (re-check) | "Toggle between turns, not within them": one thinking mode per tool loop. platform …/thinking#thinking-with-tool-use | `orchestrator.py:1385-1388`: on a reasoning stall the call is re-sent mid-turn with `enable_thinking=False`. | DIFFERENT (unchanged) | L (stall path only) | Keep thinking on and steer with text ("Answer directly"), as BUILD-11-07 per-message steering does (platform …/thinking-steering-and-cost). No doc covers a looping-thinking stall specifically. | Docs explicit. Fit to stalls inferred. |
| BUILD-10-14 / BUILD-11-10 | Thinking configuration and effort are rendered into the prompt: changing either "starts a new cache prefix". Keep both constant. platform …/thinking#thinking-and-prompt-caching | `orchestrator.py:1297-1298`: `medium_effort` sends `medium` on every step (yaml:108). The pushback override is also `medium` (1019, 1290-1291). | SAME | L | None | Docs explicit. Whether Qwen's template renders `reasoning_effort` is still unchecked (10-29 open item). |
| BUILD-01-14 / BUILD-10-12 (re-check, status changed) | Within a tool loop, thinking goes back "complete and unmodified". platform …/thinking#preserving-thinking-blocks | `context.py:193-200` stores the whole reasoning (no 4,000-char cut while `keep_loop_thinking`). `llm.py:313-315` sends `preserve_thinking`. | SAME (PARTIAL on 10-29) | L | None | Docs explicit |
| BUILD-12-04 (re-check) | "Store the `content` array from each response and send it back unchanged". platform …/preserved-thinking#append-assistant-turns-exactly-as-returned | `orchestrator.py:1114-1117` rebuilds the assistant turn: arguments re-serialised with `json.dumps`, calls past `max_tool_calls_per_step` (20, yaml:56) dropped. | PARTIAL (unchanged) | L. The template re-renders anyway; only that step's own tokens can miss. | Keep the raw tool-call text and the full call list (same source). Low priority. | Docs explicit |
| CC1-05-24 / CC1-04-10..16 (re-check, status changed) | After compaction, the plan, skills and up to 5 recent files are re-injected and stay. code …/context-window#what-survives-compaction | `orchestrator.py:997-1010` puts `COMPACTED_NOTE` in pending notes, stored by `add_note`. Skills are capped at 20K/100K chars (`orchestrator.py:49`). Files: 5, ≤5,000 tokens each (`orchestrator.py:1496-1501`). | SAME (DIFFERENT on 10-29) | L | None (but see BUILD-15-11) | Docs explicit |
| BUILD-07-02 / CTX auto threshold | 1M-window models "compact before the window fills, at about 967K tokens". Thrash stop after a few attempts. code …/model-config#default-auto-compact-thresholds; …/how-claude-code-works | `context.py:529` trigger = max(win/2, win − 33K) ≈ 941.6K. Thrash guard at `context.py:39, 543-548`. | SAME | L | None | Docs explicit |
| BUILD-15-07 / BUILD-15-12 | A `system` message is "treated as coming from you, the application operator". On Sonnet/Haiku 5.5 harness notices must not mix with the user's words. platform …/mid-conversation-system-messages | `llm.py:60-97`: mid-conversation system notes become user turns tagged `[Harness note]`, and consecutive user turns are merged, so a note can share one message with a steering text. | DIFFERENT (template-forced) | L | No documented method for a template without a mid-conversation system role (the Qwen template rejects it). | Docs explicit |
| BUILD-01-18 / BUILD-01-19 | 5.x models "don't receive these injected tags"; give a task budget (running countdown) instead. platform …/context-windows#context-awareness; …/task-budgets | Budget notes every 10% plus warn and stop (`hooks.py:178,195`; `prompts.py:329-331`). | SAME | L | None | Docs explicit |
| CTX-N-02 (pre-warming) | Pre-warm the cache with "Set `max_tokens: 0` in your request." platform …/prompt-caching#pre-warming-the-cache | Not used. A warm-up was tested on 2026-11-06 and gave 0 cached tokens for new chats (docs/25). | N/A (server) | - | No harness fix. Server-side only (docs/25, item 6 of the brief). | Measured |
| CTX-N-03 (message threads, released 2026-11-02) | Long agent loops "send only the new messages and the `id` of the previous response" for a lower first-token time. platform …/message-threads; release notes 2026-11-02 | Every call re-sends the whole history, with all base64 images, through the IAP tunnel (`context.py:142-146`, `llm.py:318-320`). | MISSING (no server equivalent) | Unknown. Request size through the tunnel was not measured. | No documented method on vLLM's OpenAI API. Measure request bytes per step before acting. | Docs explicit. Impact unmeasured. |
| CC1-20-6 / CTX-N-04 (cache diagnostics) | Compare consecutive requests to find "exactly where the prompt prefix diverged" (model/system/tools/messages changed). Claude Code `/usage` names the likely miss cause. platform …/cache-diagnostics; code …/prompt-caching#check-cache-performance | `orchestrator.py:1390-1409` logs the server `cached_tokens` per call (or an estimate), but not the cause of a miss. | PARTIAL | L, but it would show whether fixes 1-3 work | Log a per-request hash of tools, system and each message, and record the first index that differs from the previous request (the cache-diagnostics method, done client-side). | Docs explicit |
| (brief 6) cross-chat prefix | Cache scope: different working directories build different prefixes. code …/prompt-caching#cache-scope | Per-chat folder in `<environment>` (`orchestrator.py:250-256`). The server does not reuse a shared prefix across chats anyway (docs/25). | SAME as Claude Code; the server limit is N/A | L | Server-side only | Measured (docs/25) |
| (brief 7) connection pooling | (Anthropic SDK keep-alive; httpx client pooling) | `llm.py:131-210`: pooled HTTP connections, keep-alive, dead-socket check, then a fresh connection. | SAME (standard tool practice) | L | None | Code read |

## 2. Rules new or changed since the 10-29 tables

**New in the docs** (not found in the 10-29 tables):
- **CTX-N-03, message threads** (release notes 2026-11-02, beta `message-threads-2026-08-12`). The server keeps the
  conversation, and each request sends only the new messages. The goal is a lower, steadier first-token time in long
  agent loops. This has no vLLM equivalent.
- **`display: "updates"` progress-update thinking blocks** (thinking#progress-updates-between-tool-calls). Each one is
  its own signed thinking block and must be passed back. This is mostly outside this area and N/A for Qwen. Noted only.
- Everything else in this area (preserved-thinking, turn-scoped messages, inline tool changes, per-message effort,
  pre-warming, cache diagnostics, 967K threshold, re-injected skill descriptions) was already in the 10-29 tables. I
  found no text change that alters a rule, but without the raw 10-29 snapshots I cannot rule out wording changes.

**Harness status changed since 10-29** (code changed):
- Now SAME:
  - CC1-05-9, BUILD-14-07: notes are stored, not injected and then deleted.
  - CC1-05-24: the post-compaction note persists.
  - CC1-05-30: images are stubbed in batches.
  - B1 / ENG1-02-32: tool-result clearing runs in auto mode.
  - BUILD-01-14 / BUILD-10-12: whole in-turn thinking goes back.
- Now DIFFERENT:
  - BUILD-15-11: re-attached file contents go in an app-authority note.
  - BUILD-15-06: steering exists now, but it drops in-progress thinking.

## 3. Top 5 findings by impact

1. **Steering mid-run wipes in-progress thinking** (BUILD-15-06 / BUILD-12-02). DIFFERENT, M-H. Docs explicit; found by
   reading the code. `orchestrator.py:1011, 1367` → `add_user` → `context.py:177-178` drops every `reasoning_content`,
   including the current tool loop's. The fix is small: append the steering text without the drop (thinking.md "A
   tool-use loop is one assistant turn"; mid-conversation-system-messages "fold the new input into the work").
2. **Forced final drops the tools** (BUILD-14-10 / BUILD-14-16). DIFFERENT, M. Docs explicit; the vLLM side is inferred.
   `orchestrator.py:1014-1018` sends `tools=None` or a write/edit subset. Qwen renders tools first, so the final step
   re-prefills the whole context. The fix is to keep `tools` and send `tool_choice: "none"` plus the existing refusal
   (1129-1135). First check vLLM's `--exclude-tools-when-tool-choice-none` default on this build.
3. **Older turns' thinking is dropped at every user message** (BUILD-01-12 / BUILD-10-13). DIFFERENT, M. Docs explicit
   for Claude; the benefit for Qwen is inferred. 5.x keeps all and says this has no performance cost; dropping costs a
   re-prefill of the last turn on each follow-up. A/B before adopting.
4. **The summary call ignores the warm prefix** (CC1-05-25), and thinking is off for it (CC1-04-6). DIFFERENT, L-M. Docs
   explicit. `context.py:477-486` re-prefills ~941K tokens cold in chunks. Claude Code repeats the real history and ends
   with a summarize instruction. A related small fix: strip `reasoning_content` from the kept tail (preserved-thinking
   FAQ).
5. **Re-read files go inside a `[Harness note]` the model is told to follow** (BUILD-15-11). DIFFERENT, L. Docs
   explicit. `orchestrator.py:1496-1520` with `prompts.py:107-108`. Send them as file content, not as an app note
   (mid-conversation-system-messages "Not a place for untrusted content").

For checking any of these fixes, CTX-N-04 is cheap: a client-side per-request prefix-divergence log, modelled on cache
diagnostics. It shows whether a change really keeps the prefix.
