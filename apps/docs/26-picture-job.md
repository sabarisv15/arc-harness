# Picture job: explanation first, picture checked in the background (2026-11-07)

Owner: "model student ku explain panatum, keela model picture run panatum" (explain first, the picture below), after
first-time pictures broke (a needle that turned out of the frame, flat waves, a missing fence that showed raw code).

## What changed (harness `D:\arcnave-local`, not committed yet)
- `fixes.picture_job` (on in `config.desktop.yaml`). The answer model gets `VISUAL_EXPLAIN_JOB`: a Lab sim is still
  written inline; any other concept picture goes through the new `make_picture(topic, lang, plan)` tool, called first.
  The tool returns at once and the model writes the explanation and the real-life example.
- `tools/picture.py`: a background job asks the model for the `widget:html` block alone (`prompts.PICTURE_SYSTEM`, the
  drawing rules moved out of the answer prompt, plus the rotation-pivot rule). `tools/picture_probe.py` then opens it
  in headless Chromium inside the app kit (~2.7 s) and lists script errors, ids the script names but the drawing
  lacks, no step player, a part that leaves the frame after being inside or is never inside, and cut-off labels.
  Faults go back to the model as a list. The fix rounds (at most 2) answer with `{"old","new"}` edits, the way Claude's
  Edit / str_replace works, not a full rewrite. The orchestrator waits for the job before the run ends and adds the
  picture under the answer as content. A picture with a script fault left is not shown: a one-line note replaces it.
- Bridge: a "Drawing the picture and checking it" step while the job runs; "Planning a picture of ..." for the call.
- Stop hook skips while a picture is pending. Kit (`web/js/widgetkit.js`): an error inside a step now reaches the
  app's "Part of this picture did not work / Ask to fix it" note (it was only logged). This needs an app rebuild;
  the harness copy (`widget_kit_head.html`) is regenerated.
- Sources: Claude Code / Agent SDK subagents (separate work, result handed back); Claude Code "give Claude a way to
  verify its work" and hooks; Claude's custom visuals (text, then the visual below); Claude Edit / str_replace. Not
  from a source: adding the picture later in the same message (Claude draws it in the same reply).

## Measured (VM Qwen3.8-Flash-Next, 3 doubts x 3 runs each design, `D:\arcnave-compare\t18_widgets`)
Seconds until the student can read / until the picture shows:

| Doubt | Today's design (3 runs) | Picture job (3 runs) |
|---|---|---|
| Induction (Tanglish) | 30.1/36.0, 9.2/13.4, 40.7/47.0 | 15.1/40.3, 10.5/35.9, 15.6/83.3 |
| Seasons (Tanglish) | 6.3/10.3, 8.8/11.7, 19.5/23.5 | 7.9/58.7, 5.3/38.5, 9.3/38.7 |
| Lever (Tanglish) | 17.2/39.5, 26.3/54.9, 26.9/496.2 | 16.4/46.4, 12.6/29.2, 12.0/82.8 |
| Mean, reading starts | 20.6 | 11.6 |
| Picture shows | 15-55 s, one run 496 s | 29-83 s (mean 50) |

- Today's design: 1 of 8 checked pictures broken (`Arcnave.set is not a function`: the picture stands still). One lever
  run ignored the no-tools rule and spent 8 minutes writing files, running `check_page` 4 times and building Tamil
  text from code points (in the app every command would ask for approval).
- Picture job: 6 of 10 passed the check at once, 2 fixed by one edit round, 2 shown with layout notes after 2 rounds
  (labels leaving the frame at the last step; in one, the edits did not apply and the block stayed the same).
  No picture with a script fault reached the answer.
- App check (09:58-10:03, `t_dc3ffcdc81`, convex lens): explanation, then "Checked in a browser", then the picture
  saved under the answer. The Browser pane was hidden, so its live view kept "Drawing the picture..." until a reload
  (the UI renders on requestAnimationFrame); not yet seen in a visible app window.

## Limits
- The check finds drawing faults, not wrong science: the lens picture passed but its ray through O runs along the
  axis and the last step's caption (virtual image inside F) does not match the object it shows beyond 2F.
- The picture job's prompt has no prefix cache hit (new chat-like prompt; ~2-4 s prefill).
- The kit error fix and anything in `web/` reach the installed app only after a rebuild + reinstall.
