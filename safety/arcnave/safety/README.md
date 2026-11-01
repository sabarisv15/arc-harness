# Safety screen (copied from the ArcNave Edu backend)

Copied on **2026-10-23** from `arcnave-edu/backend/tutor_core/safety/` (Google Drive, the owner's integrated backend).
Only the rules-first input screen is copied. Change in the code: none. `__init__.py` is new and exports only these parts.
`tests/test_safety_screen.py` is `backend/tests/safety/test_screen.py`, with the import path changed.

| Here | Source | What it does |
|---|---|---|
| `screen.py` | `safety/screen.py` | `screen_input(text)`: self-harm > victim support > sexual > prompt injection > bullying request > abusive |
| `lexicon.py`, `normalize.py`, `results.py`, `config.py`, `messages.py` | same names | rules, de-obfuscation (spacing, leetspeak, Tanglish), decisions, helpline numbers, fixed replies |
| `lexicons/*.tsv` | `safety/lexicons/` | the rules (DRAFT: counsellor, Tamil speaker and teacher review wanted, see `lexicons/README.md`) |
| `messages/*.txt` | `safety/messages/` | the fixed replies in English and Tamil (DRAFT, same reviewers) |

Not copied: the model-based second opinion, the abuse ladder (it needs the backend's database), the output scan and the red-team sets.
When you edit a lexicon, follow `lexicons/README.md`. Its red-team command refers to the backend, which is not in this repository.

How ARCNAVE uses it (`server.py`): every chat message is screened before anything else runs.
- **Blocked** (crisis, victim support, refusal, warning): the student gets the fixed reply in the UI's support card. The model is not called.
- **Allowed**: the textbook pipeline answers. If the textbook does not cover the question, the model gives a general answer. The UI labels it as not from the textbook and shows no citations.
- **General answers** are screened again. If one would be blocked, it is replaced by the `refuse_*` reply.
- **Sensitive topics** (for example an academic question about self-harm) get the helpline footer under the answer.
- The counsellor contact in `config.py` is a placeholder. The school fills it in.
