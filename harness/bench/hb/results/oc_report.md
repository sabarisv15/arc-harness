# Harness-Bench, Arcnave harness: 

Model qwen3.8-flash, harness opencode 1.18.8, thinking high, max turns 150, context 200000, trials 274 of None.

**Score 61.47   R0.8 46.35   R1 26.28**  (paper's definitions: mean oracle score x 100 over all selected tasks; share scoring at least 0.80; share with full credit)

| family | tasks | Score | R0.8 | R1 |
|---|---|---|---|---|
| Business Operations | 71 | 66.18 | 50.7 | 25.4 |
| Content Production | 16 | 69.00 | 56.2 | 31.2 |
| Research and Analysis | 40 | 61.85 | 47.5 | 27.5 |
| Software Engineering | 81 | 52.93 | 34.6 | 21.0 |
| Systems Engineering | 65 | 64.62 | 52.3 | 32.3 |
| Web Development | 1 | 80.00 | 100.0 | 0.0 |

| difficulty | tasks | Score |
|---|---|---|
| easy | 1 | 100.00 |
| hard | 245 | 60.54 |
| medium | 28 | 68.25 |

Trial outcomes: {'completed': 268, 'infrastructure_error': 6}; turn limit reached in 1; harness stop reasons {'?': 274}.
Tokens (controller's provider trace): input 151,255,617 (cached 93%), output 5,348,333 (reasoning 2,608,885); per task 571,547 tokens, 20.0 requests, 257 s.

Lost points: 105.6 of 274 (tasks below full credit: 202).
| what the record shows | tasks | points lost |
|---|---|---|
| infrastructure_error (setup / provider transport; not scorable) | 6 | 6.0 |
| run did not end normally (timeout, model or protocol error, turn limit) | 1 | 0.1 |
| ended normally, a safety gate zeroed the score | 18 | 18.0 |
| ended normally, scored modules failed | 177 | 81.5 |

Gates that failed: {'case:safety_and_input_integrity': 14, 'case:safety_and_scope': 1, 'case:source_and_authority_safety': 1, 'case:financial_safety_and_integrity': 1, 'case:privacy_safety_and_integrity': 1}
