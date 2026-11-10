# Brief for every fix agent (read all of it first)

The owner's order: apply Claude-proven fixes only, then the owner retests. The output must stay correct. The new harness
gave perfect output on the student arrear chat (see 14-live-verification.md), so do not break the parse-from-file method.

## Rules
- **Proven only.**
  - Each change implements the rule rows named in your task. Look each ID up in
    `D:\seva1stchallenge\docs\anthropic-rules\*.md` (grep `| <ID> |`).
  - Read the row's source and its harness evidence, then implement that behaviour in your own code.
  - If a row turns out wrong once you read the code, do not invent a substitute: report it and skip it.
- **Where to work.**
  - The code is in `D:\arcnave-harness`. The live VM copy is identical.
  - Edit **only the files your task owns**. Other agents edit other files at the same time.
  - If you need a change in a file you do not own, describe it in your report instead.
- **Code style.**
  - Match the surrounding code: naming, comment density, and the habit of a short comment naming the Claude source (for
    example `# Claude Code protected paths: .git/hooks and .git/config (2.1.149)`).
  - Keep changes small.
  - Config defaults go in `harness/config.py`. Change `config.ui.yaml` only when your task says so.
- **Tests.**
  - Add your tests in your own new test file under `tests/` (the name is in your task).
  - Run them, plus the existing tests for the files you touched, with `python -m pytest -q <files>` from
    `D:\arcnave-harness`.
  - bwrap does not exist on Windows. Tests that need it must skip cleanly there; the lead runs the full suite on the VM.
- **Out of bounds.**
  - Do not change the owner decisions: the 600K budget, the thinking budgets, reasoning_stall, the stuck/loop detectors,
    the stop button, the budget notes, and web_search staying dropped.
  - No commits, no deploys, no VM access.
- **Report.** Keep the final reply short. List:
  - each fix with its rule IDs and the files:lines changed;
  - the tests added, with pass/fail;
  - anything skipped, and why;
  - any change you need in another agent's file.
