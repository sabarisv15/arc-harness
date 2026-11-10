# Stage 4f — Server soak test and the Colab lab (2026-10-23)

## Question
In Stage 4c, long-running model servers seemed to give more **uncited answers**. The same code produced 5 of 44 uncited on servers that had run for hours, and 1 of 44 on fresh servers. One suspect was llama-server's prompt cache, since Qwen3.5 is a hybrid model with recurrent state. The project rule since then has been to restart servers before every comparison.

## Method
- **Soak test:** start the model servers once, then run all three eval sets (student 50, textbook 44, held-out 14) **6 times in a row without a restart**. That is 648 questions per arm.
- **Two arms**, run at the same time on two identical Colab L4 runtimes (same llama.cpp b11819 build, same GGUF files, same code):
  - **A (`colab-cache`):** default llama-server, with the prompt cache on.
  - **B (`colab-nocache`):** `--no-cache-prompt`.
- **What we count:**
  - `raw_uncited`: the model's answer had no citation before auto-citation, which is the Stage 4c symptom.
  - Correctness, refusals and latency, per cycle.
- **Laptop check:** a 2-cycle run of arm A on the laptop (RTX 4050) before it was stopped.
- **Tools:**
  - `scripts/soak.sh` (Linux) / `scripts/soak.ps1` (Windows) run the test.
  - `scripts/soak_report.py` builds the per-cycle table.
  - The notebooks `colab/notebooks/01_soak_cache.ipynb` and `02_soak_nocache.ipynb` run it on Colab.

## Results (Colab L4, 6 cycles, about 31 minutes per arm)

| Cycle | A: uncited (stu/txt/held) | A: correct % (stu/txt/held) | B: uncited (stu/txt/held) | B: correct % (stu/txt/held) |
|---|---|---|---|---|
| 1 | 3/3/0 = 6 | 73.8 / 91.7 / 100 | 4/1/1 = 6 | 76.2 / 97.2 / 100 |
| 2 | 2/4/0 = 6 | 71.4 / 94.4 / 100 | 5/2/1 = 8 | 73.8 / 94.4 / 100 |
| 3 | 3/3/0 = 6 | 71.4 / 94.4 / 100 | 3/2/1 = 6 | 71.4 / 97.2 / 100 |
| 4 | 4/3/0 = 7 | 73.8 / 97.2 / 100 | 4/2/1 = 7 | 73.8 / 91.7 / 100 |
| 5 | 4/3/1 = 8 | 73.8 / 97.2 / 100 | 1/2/1 = 4 | 76.2 / 94.4 / 100 |
| 6 | 3/1/2 = 6 | 73.8 / 97.2 / 100 | 2/3/1 = 6 | 73.8 / 91.7 / 100 |
| **Cycles 1–3 vs 4–6** | **18 vs 21** | | **20 vs 17** | |

- **Refusal tests:** 20 of 20 refused in every cycle, in both arms.
- **Answers rescued by auto-citation:** every uncited answer, so correctness never depended on it.
- **Latency:** p50 / p95 = 2.8–3.0 s / 4.6–5.2 s on the L4, with no growth over time in either arm. The laptop's p50 is about 6.8 s.
  - `--no-cache-prompt` **cost nothing measurable**: every question has a different prompt, so the cache rarely helps.
- **LLM server memory:** flat at about 9.6–9.9 GB in both arms. No growth.
- **Laptop, arm A, 2 cycles:** 6 and 6 uncited, the same as the Colab cycles.

## Findings
1. **No drift.** Over 648 questions with no restart, the uncited count stays flat with the prompt cache on (6 → 6) and off (6 → 6).
2. **The prompt cache is not the cause.** Both arms behave the same, and turning the cache off neither helps nor costs time.
3. **Uncited answers are question-specific, not server-specific.** The same questions repeat across cycles and arms:

   | Question | Uncited (A + B, out of 12 cycles) |
   |---|---|
   | t06 | 11 |
   | ta22 | 10 |
   | ta20 | 9 |
   | s04 | 9 |
   | s01 | 8 |
   | h01 | 8 |

   Stage 4c's long-running list (ta06, ta20, ta22, ta25, en07) overlaps this list. Its 5-versus-1 difference sits at the edge of the per-cycle range seen here: textbook uncited counts are 1–4, including on brand-new servers. **It was most likely sampling noise on these questions, not server state.**
4. **What is not covered:**
   - runs of several hours;
   - the laptop's Windows/CUDA build over a long run (only 2 cycles);
   - many concurrent users.

## Decisions
- **Keep the default llama-server settings.** `--no-cache-prompt` gives no benefit. The `-LlmExtraArgs` / extra-args hooks stay for future experiments.
- **Keep restarting servers before comparison runs** as cheap hygiene, but the reason in CLAUDE.md now reflects this result.
- **Next for uncited answers:** look at the repeat questions (t06, ta22, ta20, s04, s01, h01) and why the model skips `[n]` on them. Auto-citation already covers them, but fixing the cause would lower the dependence on it.

## The Colab lab (built for this test)
Testing moved partly to Colab Pro. The final model still runs on the laptop.

- **`scripts/sync-lab.ps1`** mirrors the project into the shared Drive folder `arcnave-edu/arcnave-lab/`:
  - `arcnave/` (a copy of the project) and `arcnave.tgz` (one archive, so Colab can unpack it in seconds);
  - test notebooks into `notebooks/`.
- **`colab/make_notebooks.py`** builds the notebooks. Every cell shows a live progress bar. The test cell shows the round, the set, questions done and time left.
  - Results and logs go to `arcnave-lab/runs/<notebook>-<time>/`, and are saved even if the test fails.
- **Cache in Drive (`arcnave-lab/cache/`):**
  - llama.cpp b11819 builds: one for sm75/80/89/90 together and one for sm89 only;
  - the three model GGUFs.

  A new runtime is ready in about 3–4 minutes. Big comparison models (17 GB or more) download from Hugging Face instead, because Drive reads run at about 20 MB/s.
- **`colab/simulate_notebook.py`** rehearses a notebook on the laptop with fakes for Drive, GPU and the test, on both the success and failure paths. **Run it before every sync.** It caught two real bugs that would have cost GPU time.
- **Colab-specific settings:**
  - Colab's own server uses port 8080, so Qwen runs on **8090** (`LLM_PORT`, `ARCNAVE_LLM_URL`);
  - `LLM_MODEL` swaps the answer model.
- **Lessons (each one cost compute units):**
  - Port 8080 is taken on Colab.
  - Two runtimes creating the same Drive folder at once makes duplicate folders with the same name, and Colab then reads one of them at random.
  - Notebooks must be safe to re-run in the same session: stop old servers and unlink the binary before copying.
  - Colab's view of Drive can lag for minutes after a change.

## Next
- **`03_qwen38_27b_q4`** (ready): the same pipeline with Qwen3.8-27B UD-Q4_K_XL on an A100, compared with the Stage 4e 4B results. This is a ceiling test only; the 27B does not fit the laptop.
- **Quantization check of the laptop model:** Qwen3.5-4B at Q4 vs Q6 vs Q8 on Tamil questions, then check that the winner fits the RTX 4050.
