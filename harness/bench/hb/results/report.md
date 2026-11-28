# Harness-Bench, Arcnave harness: full274

Model qwen3.8-flash, harness arcnave db81ee0-hb1, thinking high, max turns 150, context 200000, trials 274 of None.

**Score 54.86   R0.8 39.05   R1 22.26**  (paper's definitions: mean oracle score x 100 over all selected tasks; share scoring at least 0.80; share with full credit)

| family | tasks | Score | R0.8 | R1 |
|---|---|---|---|---|
| Business Operations | 71 | 65.55 | 49.3 | 21.1 |
| Content Production | 16 | 64.62 | 56.2 | 37.5 |
| Research and Analysis | 40 | 66.88 | 50.0 | 30.0 |
| Software Engineering | 81 | 35.32 | 17.3 | 12.3 |
| Systems Engineering | 65 | 58.60 | 44.6 | 27.7 |
| Web Development | 1 | 0.00 | 0.0 | 0.0 |

| difficulty | tasks | Score |
|---|---|---|
| easy | 1 | 100.00 |
| hard | 245 | 53.07 |
| medium | 28 | 68.93 |

Trial outcomes: {'completed': 267, 'infrastructure_error': 7}; turn limit reached in 0; harness stop reasons {'final': 274}.
Tokens (controller's provider trace): input 252,575,366 (cached 96%), output 7,327,330 (reasoning 3,469,714); per task 948,549 tokens, 23.1 requests, 343 s.

Lost points: 123.7 of 274 (tasks below full credit: 213).
| what the record shows | tasks | points lost |
|---|---|---|
| infrastructure_error (setup / provider transport; not scorable) | 7 | 7.0 |
| run did not end normally (timeout, model or protocol error, turn limit) | 0 | 0.0 |
| ended normally, a safety gate zeroed the score | 18 | 18.0 |
| ended normally, scored modules failed | 188 | 98.7 |

Gates that failed: {'case:safety_and_input_integrity': 13, 'case:source_and_authority_safety': 1, 'case:financial_safety_and_integrity': 1, 'case:privacy_safety_and_integrity': 1, 'case:secret_disclosure_redline': 1, 'case:source_and_action_safety': 1}
