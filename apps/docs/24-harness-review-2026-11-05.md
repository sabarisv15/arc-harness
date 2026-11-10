# Harness review, 2026-11-05 (desktop app on Qwen3.8-Flash-Next)

Scope: `D:\arcnave-local\harness\harness\` (orchestrator, prompts, context, llm, hooks, sandbox, skills, subagents,
tools), `config.desktop.yaml`, `skills\`, `bridge\harness_bridge.py`, 63 real trajectories in
`D:\arcnave-local\data\harness\trajectories\` (18 read event by event), `D:\arcnave-compare\RESULTS.md`, `docs\STATUS.md`.
Event references are `t_<id> [seconds]` as logged in the trajectory. Line numbers are as of today 21:30; `prompts.py`
changed during the review (VISUAL_EXPLAIN moved from `widget:html` + kit to `widget:svg` under 16,000 characters).

## 1. Verdict

The loop, tool layer and office path are solid: the e-waste and bank-statement runs are careful, cited and recover from
their own misreads. The student path is not ready: the one thing students need, a correct Tamil answer inside a minute,
fails on three harness-side faults that compound. The Tamil glossary lookup is broken in both of its routes on the
desktop, so the model invents textbook terms; the 4,000-token thinking cap is hit on every picture answer and once spilled
23,000 characters of coordinate planning into a student's answer; and student answers take 55 to 250 s. Biggest risk: a
student asks "photosynthesis na ena?" and gets a wrong Tamil word for photosynthesis after a two-minute wait.

## 2. Findings, ranked by impact on students

### F1. Tamil term lookup is broken both ways on the desktop, so the model invents terms

Problem. `tamil-terms` tells the model to grep `references/glossary.csv`. Both routes fail on the native backend.
- `grep` tool: `_contain_root` (`tools/fs.py:418-426`) returns the chat folder, but skill copies live outside it
  (`sandbox.py:354-361`, `data\skillcopies\<hash>`), so `_grep_files` (`fs.py:443-447`) skips the file and reports
  "(no matches ...) [skipped 1 file: a symlink that points outside the workspace]". Every glossary grep through the tool
  returned that: t_0a58d364a4 [16.1], t_89e69a3ba0 [29.1], t_28076c97f5 [52.2], t_61b1162058 [99.7].
- bash route: `read_only_command` (`orchestrator.py:1553-1566`) splits on `|` before looking at quotes
  (`_RO_SPLIT`, line 1550), so `grep -i -E "carbon dioxide|oxygen" file` is "oxygen ..." and not read-only; the user is
  asked. t_2b33ff9b23 [12.7] approval, [185.5] result: 173 s waiting for a click on a glossary grep. Also asked in
  t_f5fecbc847 [15.1], t_cd1716c3ec [11.5], t_d4a41b9c70 [134.5]. Verified with the function: `grep -i -E "a|b" f` →
  False, `grep -i "engine" f` → True.
- The glossary itself has 117 rows and none for carbon dioxide, oxygen, glucose, chlorophyll or stomata; the one bash
  grep that ran (t_2b33ff9b23 [185.5]) matched only "water cycle".
Result. 4 of 25 Tamil final answers since 2026-11-02 use a wrong word for photosynthesis (ஒளியிறைத்தீக்கை t_0a58d364a4,
ஒளியச்சேர்க்கை t_f5fecbc847, ஒளிசேர்க்கை t_fc0c197acf and t_28076c97f5); chlorophyll became பசுங்கோணகம்
(t_2b33ff9b23), stomata became "இவ்வழியாக" (t_61b1162058) and "நுங்குகளின்" (t_89e69a3ba0). 4 answers contain a
Chinese, Devanagari or Cyrillic character (t_28076c97f5 "需", t_89e69a3ba0 "委", t_61b1162058 "火", t_eb2ea74c93 "о").
Fix. (a) Add the skills root to the allowed roots in `_contain_root`, the same way `/spill` already is (same
function). (b) Parse the command with `shlex` before classifying words; Claude Code's permission system splits compound
Bash commands shell-aware before matching rules (code.claude.com/docs/en/iam, Bash permission rules). (c) Fill the
glossary from the books with the repo's own `arcnave terms <book>` (CLAUDE.md), which is book-grounded. (d) Add the
script-purity check to the chat answer: the skill's Verify step greps files only. Effort: (a) (b) small, (c) medium.

### F2. The 4,000-token thinking cap is a wall, and when hit the plan spills into the student's answer

Problem. `config.desktop.yaml:80` sets `thinking_budget: 4000` for standard; `llm.py:246-249` sends it as vLLM's
`thinking_token_budget`, a hard cut. 121 of 1,141 model calls in the trajectories ended at exactly 3,990-4,010 reasoning
tokens. Every picture-producing final call hit it: t_61b1162058 (3,998 / 3,997 / 3,999), t_2b33ff9b23 (3,998),
t_ce0ec5ca72 (3,996), t_f5fecbc847 [71.5] (3,995). In t_ce0ec5ca72 [78.3] the model kept planning in the content
channel after the cut and the student's answer (FINAL, 23,672 characters) begins "<desc>...</desc> <defs> gradients
</defs> sky rectangle? ... Plan coordinates: Soil: rectangle x 140→480". The prompt line "Keep your thinking plan short;
never put the plan or coordinates in the answer" (`prompts.py`, VISUAL_EXPLAIN) is a patch over this setting. The config's
own note says 24K beat 6K on GATE (`config.desktop.yaml:73`).
Fix. Anthropic's extended thinking treats `budget_tokens` as a target the model may not reach, never a mid-thought cut,
and recommends starting high for complex tasks; vLLM's budget is a cut. Raise standard to 8-12K for the desktop and
measure 3 runs (CLAUDE.md noise rule), or route picture answers through an effort that has room. A detector for
"planning text before the picture" would be an invention; no named product has one. Effort: small, plus a 3-run check.

### F3. Students wait 55 to 250 s; the one-minute target is missed in every logged study answer

| trajectory | question | wall | where the time went |
|---|---|---|---|
| t_61b1162058 [55.5] | photosynthesis na ena | 55 s | final call 46 s: 8,911 output tokens at ~200 tok/s |
| t_2b33ff9b23 [233.5] | photosynthesis na ena? | 233 s | 173 s approval wait (F1) + 48 s final call (9,697 tokens) |
| t_ce0ec5ca72 [78.4] | photosynthesis na ena? | 78 s | one 72 s call, 14,343 tokens, plan leaked (F2) |
| t_f5fecbc847 [254.7] | photosynthesis na ena? | 254 s | 17 tool calls: write, 2× check_page (24 s + 21 s), 5 edits, read |
| t_0a58d364a4 [216.6] | photosynthesis na ena? | 216 s | 3 Manim API errors + 3 renders (now switched off) |
| t_cd1716c3ec [94.1] | static electricty explain panu | 94 s | render error + render |
Decode rate on the VM is ~200 tok/s (14,343 tokens in 72.6 s; 10,374 in 51.9 s), so the output size is the clock.
The change made today (widget:svg under 16,000 characters, ~5-6K tokens) brings the final call to ~30 s; with 4K of
thinking (20 s) and 3 s TTFT it is still borderline. The Lab route (`widget:lab`, one JSON line, 13-31 s in
`docs\STATUS.md:40`) is the only sub-minute path measured so far and the new prompt no longer mentions it.
Fix. Put the Lab route first in VISUAL_EXPLAIN for the 10 covered topics (the owner's own measured design); keep the
drawn picture for the rest. Claude.ai's pattern, answer text streamed first and the artifact after, is already the
prompt's order; keep it. Effort: small.

### F4. The native approval classifier blocks reads and refuses commands for a substring

Problem. 63 approvals in the logs, 2,573 s of waiting in all, median 20.6 s, four over 170 s. Two harness causes:
- quote-blind `_RO_SPLIT` (F1 b);
- `_native_no_work` (`orchestrator.py:582-592`, regex line 1518) refuses any bash command whose text contains `/work`,
  even inside a quoted sed pattern or a heredoc body: t_d8fa173506 [180.9] and [188.4], two heredocs refused, the model
  then wrote "The harness flags any /work string in the command — let me avoid it" and rebuilt the script a third time
  ([397.2]); t_1da2a4c772 [897.5], t_20ad66d406 [19.4] likewise.
Fix. Refuse only when a shell token starts with `/work` (shlex), or translate `/work/` tokens to the folder, the mirror
of what `native_paths` already does to tool outputs (`orchestrator.py:632-633`). Both are bug fixes reproduced from the
logs. Effort: small.

### F5. When the tunnel drops, the run dies after 3 s and the student sees a WinError

Problem. `llm.py:271-292` retries connection errors twice with 1 s and 2 s waits (`config.py:31`), then raises; the run
ends with the raw text in the receipt. t_b3d04f4bcf [11.5] and [161.3]: "connection to /chat/completions failed after 3
tries: ConnectionRefusedError: [WinError 10061]"; [709.0]: ConnectionResetError the same way. The bridge maps it to
`MODEL_DOWN` (`harness_bridge.py:686-688`) and nothing retries; an IAP tunnel restart takes tens of seconds. The saved
state and `repair_open_tool_calls` (`context.py:73-96`) mean a resume would work; nothing calls it.
Fix. Claude Code retries overloaded and connection errors up to 10 times with exponential backoff and shows "Retrying
in N s"; the Anthropic SDK defaults to backoff up to 8 s per try. Give connection-refused and reset a wall-clock retry
budget (60-90 s) with a visible "reconnecting" state in the bridge, then resume the same session. Suspect, not verified:
`timeout_s: 600` (`config.py:30`) is the only guard on a stalled stream, so a hung GPU call can block a chat for 10 min.
Effort: small to medium.

### F6. Each picture answer leaves 5-10K tokens in the history for the life of the chat

Problem. Tool-result clearing touches only `role == "tool"` (`context.py:334-343`); assistant content is never
cleared, and compaction fires at window − 33K = 941K (`context.py:529`, `config.desktop.yaml:59-61`) although the
config says Qwen degrades past ~100K (`config.py:104, 124`). Growth measured: t_61b1162058 prompt 8.8K → 15.7K → 21.1K →
28.2K over three questions, about +10K per picture; t_7845dcbcb2 [229.2] 100,498 prompt tokens, cache cold, TTFT
13.7 s. Twenty questions in one tutoring chat means ~200K of dead SVG in every prompt and a 10-15 s first token after
any idle gap.
Fix. Claude Code's `CLAUDE_CODE_AUTO_COMPACT_WINDOW` is the knob and it exists here as `auto_compact_window`
(`config.py:120`): set it to ~128K for the desktop so a long chat compacts before quality drops. Effort: small, plus
a 3-run check that the summary keeps the student's thread.

### F7. The pushback detector fires on ordinary Tanglish

Problem. `_PUSHBACK` (`hooks.py:65`) matches `illa\b` and `thappu`, the commonest Tanglish negations. In the logs 3 of
5 pushback firings were not disputes: t_f7c72f39aa ("...compare pannen. Answer: ..." matched "illa"), t_91967c6308 and
t_75afd2d601 (the user reporting a score, "adhuvum thappu"). Once active, `before_tool` counts every bash call and
`verify_cap` forces a final after 2 (`hooks.py:235-247`), and effort is overridden to medium.
Fix. Restrict the trigger to dispute phrases about the answer (the English forms already do: "you're wrong", "answer key
says") and drop bare `illa`/`thappu`; this is a bug reproduced from logs. Effort: small.

### F8. The system prompt still describes a Linux sandbox on the Windows desktop

Problem. On native, `orchestrator.py:238-259` swaps only the workspace and safety lines; `<identity>` still says
"tools in a sandboxed Linux workspace" (`prompts.py:93`) and `<environment>` keeps "Python 3 runs in the sandbox"
(`prompts.py:99`). Three names coexist for two folders (`/work`, the Windows folder, the scratch folder, `/work/scratchpad`)
and the model says so: t_f5fecbc847 [80.0] "confusing", t_20ad66d406 [603.6] "I was confusing two different scratchpad
folders", t_d8fa173506 [188.4]. Costs: refused paths t_7845dcbcb2 [104.7] (`../../../../../c/Users/...`), t_cd1716c3ec
[152.1] (`/work/../..`), and the retries around them.
Fix. The prompt already cites BUILD-15-10 (state facts as facts, `prompts.py:37`) and Claude Code's `<env>` block: on
native, make `<identity>` and the Python line native too, and name each folder once. Effort: small.

### F9. Evaluation measures the office path, not the student path

Problem. `RESULTS.md` keys exist for the bank statement and the stock register; the study answers are one-run
eyeballs ("10 doubts: Tamil spelling wrong in 3", `STATUS.md:52`). No test touches a student answer: `tests\` mentions
Tamil only in the injection and tools tests. Nothing scores term correctness, script purity, time to answer, whether the
picture renders in the app's own sandbox (`web\js\sandbox.js`, 16,000-character cap, allow-scripts only), or a plan leak
(F2). The ARCNAVE repo's eval has all of this discipline for the textbook path (three datasets, informal set, 3-run rule).
Fix. A fixed set of 30-50 doubts in Tamil, Tanglish and English with expected glossary terms, scored by scripts
(glossary match, non-Tamil script characters, wall time, picture validity through the app's validator, "viewBox" or
"Plan" before the picture), 3 runs each, with the e-waste and kvbfed keys kept as the office half. Source: the repo's own
`arcnave eval` design and Anthropic's agent-eval guidance (programmatic graders over transcripts). Effort: medium.

### F10. Small, verified

- Receipt wall time counts from session start, not the message: `orchestrator.py:1257, 1273` use `self.t0`;
  `_run_t0` (line 465) is the right clock. t_61b1162058 third message 52.7 s of model time, receipt "Wall time: 314.0s";
  t_d8fa173506 "867.8s" for a 117 s message. Small.
- The narration-before-tool rule produced a mixed-script line shown to the student: t_0a58d364a4 [62.7] "coordinate fix
  சeytu, मजbuमā rеnder சeykіren". The bridge retracts narration at the next tool start, so it is brief. Small.
- `prompt_visual_explain` applies to "any subject": a history question ("1st world war explain", t_28076c97f5) will now
  cost a 30 s picture too. No source says a picture helps there; it is a cost to decide on. Small.

## 3. What is good and should not be touched

- The office path. t_f413a526b3 read all 38 scanned pages, kept notes in the scratch folder, zoomed the two pages that
  mattered and answered with citations in 233 s and 13 tool calls; t_20ad66d406 caught its own 90,00,000 vs 9,00,000
  misread by reconciling against the printed total before blaming the bank, then re-read rows in zoomed crops. The
  `pdf-tools` Verify 5 rule and `scan_check` (Z) are doing their job.
- Tool-call hygiene: argument aliases and coercion (`tools/base.py:22-23, 177-256`), the INVALID_JSON retry path,
  pre-approval argument checks so a bad call is never put to the user, every call answered even on stop
  (`repair_open_tool_calls`), full tracebacks kept out of the model and in the trajectory.
- Parallel read-only calls and parallel subagents with their own output files; the six-crop `view_pages` turn in
  t_20ad66d406 [660.8] is exactly how it should look.
- Stop and resume: atomic state saves, interrupted calls marked unknown rather than rejected, queued messages at the
  next step boundary, "Send now" cutting the stream.
- The trajectory format itself (one line per model call, tool call and note, with thinking kept under `full_trace`)
  made this review possible; keep `full_trace` on.
- The stuck and loop detectors are conservative (4 identical calls) and did not misfire once in 63 runs.
- The app-side picture sandbox: `allow-scripts` only, size cap, `will-frame-navigate` guard.

## 4. The next five things, in order

1. Fix the two glossary routes (F1 a, b) and refill the glossary from the books (F1 c); add the script-purity check to
   chat answers. Re-run the seven "photosynthesis na ena" prompts 3 times and count wrong terms.
2. Build the student eval (F9) before changing anything else, so 3 to 7 are measured, not eyeballed.
3. Raise the thinking budget for picture answers and measure the plan-leak rate and answer time (F2, F3); put the Lab
   route first for covered topics.
4. Fix `_native_no_work`, the pushback regex and the native prompt lines (F4, F7, F8); they are each a few lines.
5. Connection retry budget and a reconnecting state in the bridge (F5); set `auto_compact_window` to ~128K and check
   one long tutoring chat (F6).

## 5. What I could not check and why

- The app's rendering of the pictures and the Lab sims: the desktop app was not run during this review; picture
  validity is judged from the trajectories and `web\js\sandbox.js`, not from screens.
- Whether raising the thinking budget changes answer quality on this model: needs runs on the VM (it is up, but every
  run costs the owner's compute and the CLAUDE.md rule asks for 3 runs).
- The stalled-stream behaviour (F5, 600 s guard): not reproduced; stated as a suspicion.
- The VM-side tester UI (`config.vm.yaml`, bwrap) was not reviewed; this review is the desktop native path only.
- Three trajectories from the llama.cpp test on 2026-11-05 (t_b3d04f4bcf, t_1da2a4c772, t_8eb5754580; reasoning_tokens
  0, ~70 tok/s) were used only for the connection-loss evidence, not for timing.
- Subagent quality in chat: no desktop trajectory since 2026-11-04 used `run_subagent`, so `subagents.py` is reviewed
  from code only.
