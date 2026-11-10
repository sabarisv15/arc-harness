# Raw mode capability probe: Qwen3.8-27B and interactive examples

**Question.** In the raw chat mode (the answer model alone, no pipeline: `ARCNAVE_CHAT_MODE=raw`, Colab notebook 06),
how well does Qwen3.8-27B turn a student's question into an interactive example, and is thinking worth it?

**Set-up.** Colab notebook 07 (`scripts/raw_probe.py`), 2026-10-24, A100-SXM4-40GB, `Qwen3.8-27B-UD-Q4_K_XL.gguf`,
one llama-server slot with the native 262,144-token context (it loaded at full size), model-card sampling, the raw widget
prompt (`src/arcnave/raw_prompt.py`). 14 tasks (all eight declarative widget types plus `widget:html` illustrations and
simulations; Tamil, Tanglish and English), each with thinking off and on; a probe cap of 32,768 tokens per reply.
Widget JSON is checked with the UI's own validator (`web/vendor/widgets.js`). Results:
`arcnave-lab/runs/07_raw_probe_27b_q4-20261024-0748/` (summary.md, gallery.html, probe.jsonl).

## Results

| thinking | replies | with widget | all widgets valid | type fits | mean time | cut off |
|---|---|---|---|---|---|---|
| off | 14 | 14 | 12 | 14 | 25 s | 0 |
| on | 14 | 13 | 11 | 13 | 147 s | 1 |

The run's own summary showed 11 and 9 valid: three `widget:html` replies were flagged for "loading an external file",
but the match was the SVG namespace URI (`http://www.w3.org/2000/svg`), which loads nothing. The check now ignores it
and the table above is the re-scored run.

- **Maths and science were right in every answer checked:** projectile 40 m / 10 m / 2.83 s (g = 10; 40.8 m with g = 9.8),
  MVT c = 2/√3 ≈ 1.155, parallel circuit 2 A, −1 < x ≤ 2, rainfall total 75 mm with Friday highest, pendulum T ≈ 2.01 s
  at 1 m.
- **The remaining invalid widgets broke schema limits the prompt did not state:** graph `animate.steps` > 40, a geometry
  reveal `CA` for the segment `AC`, a flow node label over 40 characters, more than 10 timeline events. The prompt now
  states each limit.
- **All six `widget:html` replies ran without a script error** and fit 415-520 px tall; one was 700 px wide (now told
  "never wider than 680 px"). Thinking on gave the richer ones: an MVT graph with Play, a slider and "Jump to c"; a
  flower in the rain with a pause button and a rain-density slider; a pendulum that times its own swings.
- **Comprehension:** with thinking off, "flower mela rain" was read as a flower *mela* (market); thinking on read it as
  rain on a flower. The prompt now tells the model that students write Tamil in English letters. One thinking reply
  mixed Bengali letters into a Tamil word; the prompt now asks for Tamil script only.
- **Thinking cost:** 6x slower on average. The MVT answer reasoned for 33k characters (~6 min); the heart task reasoned
  for 78k characters, hit the 32k-token cap after 13 min and never answered.

## Decisions

- Thinking stays **off by default** in the raw chat: as valid, never cut off, 6x faster. Turn it on for a hard,
  open-ended illustration or simulation.
- Thinking on now stops at `raw_thinking_cap` = 16,384 tokens (reasoning + answer; the best thinking answers used up to
  ~10k). A cut-off turn shows the "reached its limit" message instead of holding the only slot for minutes.
- Next: re-run notebook 07 to check the prompt changes (valid rate, Tanglish reading), and try the model's vision input
  (`mmproj-F16.gguf`, 0.86 GB) for photos of textbook diagrams and questions.
