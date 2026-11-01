# Lexicons for the safety screen (DRAFT, needs human review)

Plain tab-separated files, one rule per line: `rule_id <TAB> form <TAB> kind <TAB> pattern`. Lines starting with `#` are notes.
* `rule_id` = `<area>.<strength>.<nnn>` (unique across all files). `strength` is part of the id: `strong` (clear intent -> crisis reply), `weak` (topic word, needs context), `help`, `explicit`, `attack`, `request`, `insult`, `cue`, `tag`, `claim`.
* `form` = `en`, `ta`, `tanglish` or `any` (only documentation/reporting; every rule is tried on every text).
* `kind` = `phrase` (literal words), `regex` (Python regex, case-insensitive), `compact` (regex over letters typed one by one).
* Tamil-script rules match at a word start; use `\w*` for suffixes (it understands Tamil vowel signs). Tamil sandhi ("என்னைக் கேலி") is normalised before matching.

How to edit safely
1. Add or change a line; keep ids unique. Never paste a student's real message (these files are not private).
2. Run `python -m unittest tests.safety` (checks that every line parses and compiles, no control characters, speed).
3. Run the red-team set: `python -m tutor_core.safety.redteam --show-dev-failures`. Do not tune on the holdout rows; add your own new examples to a NEW set file instead.
4. Check false positives: normal textbook questions must still pass (`tests/safety/test_screen.py`, section "ordinary questions"). Words that are ordinary Tamil/Tanglish (`panni`, `naai`, `oththa`, `sunni`, `kuthi`, `poramboku`, "get lost") were removed because they appear in real textbook questions.
5. The server reads the files at start; call `safety.reload_default()` (or restart) after editing.

Reviewers wanted: the school counsellor (self-harm, victim-support wording and thresholds), a native Tamil speaker (Tamil and Tanglish spellings, register), a teacher (what students really type).
