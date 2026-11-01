# Phase 2 Batch 3 Step 1: document parsing / ingest proposal

**Status (2026-10-26): waiting for approval.** Revision 2 adds a pluggable parser backend, two hardware profiles
(G4/CUDA and local 32 GB unified memory), real memory footprints, and a corrected reading of the "7 GB free" (§6).
This step is evidence, search and a proposal only. No code was changed,
no GPU job was run, and nothing was committed or edited on the VM. Batch 4 has not started. The baseline numbers in
`CHECKLIST_RESULTS_PUBLIC.md` stay as they are (ParseBench arcnave-100 = **18.6**).

Evidence = the ParseBench run on VM `arcnave-train-v3`, read with read-only `ssh`/`tar` and copied to the session scratchpad:
`~/arcnave-harness-public/bench_public/parsebench/` (`out_arcnave/`, `data_arcnave100/`, `tokens.jsonl`, `arcnave_pb.py`),
`harness/ingest.py` and `config.yaml` at the public-harness checkout, the `parse_bench` 1.0.4 package in `.venv-pb`, and the
served model's `config.json` in the HF cache. Web sources are linked inline. Wherever a number is mine and does not come
from a source, it is labelled **(my estimate)**.

---

## 1. Evidence: where the 18.6 comes from

### 1.1 Per-dimension breakdown

The overall score is the unweighted mean of the five dimensions. arcnave-100 has 20 PDFs per category and is **not**
Perplexity's ParseBench-100. The official rows below are on the full 2,078-page set
([leaderboard.csv](https://github.com/run-llama/ParseBench/blob/main/leaderboard.csv), last updated 2026-10-23).

| dimension (category, metric) | **Arcnave ingest** (arcnave-100) | pypdf (arcnave-100) | pypdf (official, full set) | Qwen 3.8 27B, official, no thinking | Qwen 3.8 27B, official, thinking | gap to Qwen-27B no-think |
|---|---|---|---|---|---|---|
| Tables (table, GriTS-TRM composite) | **0.0** | 0.0 | 0.00 | 84.52 | 66.82 | −84.5 |
| Charts (chart, rule pass rate) | **0.0** | 0.0 | 0.00 | 16.59 | 69.17 | −16.6 |
| Content faithfulness (text_content) | **80.3** | 68.6 | 62.50 | 86.57 | 88.28 | −6.3 |
| Semantic formatting (text_formatting) | **4.1** | 0.0 | 0.91 | 55.29 | 59.77 | −51.2 |
| Visual grounding (layout, rule pass rate) | **8.8** (18/20 pages error) | 5.0 | 10.92 | 58.53 | 64.56 | −49.7 |
| **Overall** | **18.6** | 14.7 | 14.87 | 60.30 | 69.72 | −41.7 |

Notes:
- **Our own model is already on the leaderboard.** "Qwen 3.8 27B" is parse-bench's own `qwen3_8_27b_parse_with_layout`
  pipeline (a layout-JSON prompt with bboxes, HTML tables and charts as tables). The leaderboard runs the FP8 checkpoint
  (`qwen3.8-27b-fp8` in the pipeline config); we serve NVFP4. The model card reports ParseBench 70.79 on FP8
  ([Qwen/Qwen3.8-27B](https://huggingface.co/Qwen/Qwen3.8-27B)). The 18.6 is therefore a pipeline problem, not a model limit.
- **A weak check on the subset:** pypdf scores 14.7 on arcnave-100 and 14.87 on the full set. That suggests the subset is not
  badly skewed, but only for a weak parser. With 20 pages per category, one page moves a category by 5 points and the overall
  by 1 point.
- Weakest first: **tables (0)** and **charts (0)**, then **semantic formatting (4.1)** and **visual grounding (8.8)**.
  Content faithfulness (80.3) is the only dimension near the open models.

### 1.2 What went wrong, page by page

| dimension | evidence | root cause |
|---|---|---|
| Tables | `222876fb_page22` ("Table 2. MODE Pin Function"): **every cell's text is in our output** (`MODE PIN`, `OUTPUT FORMAT`, `0`, `Offset Binary`, `Off`, …), but as loose lines. 0/20 table pages contain any `<table>` or markdown table. | The pdftotext text route has no table structure, so GriTS finds no table to match. The cells are present but the structure is lost (and the header is not marked as a header). |
| Charts | 0/20 chart pages have a table, so every rule fails with "No tables found in content". `MonthlyTreasuryStatement_202509_p6` came out as `Fi` / `gur` / `e3.Mont` / `hl` / `yRecei` / … In 4/20 chart pages, more than 30% of lines are 3 characters or fewer: pdftotext breaks the glyphs of kerned or rotated chart text. | Charts have a text layer (axis labels, > 200 chars), so they never reach the VLM (`min_text_chars_for_text_route: 200`). Even on the VLM route, `VLM_PROMPT` asks for figures to be "described precisely", not for their data points as a table. |
| Visual grounding | 18/20 layout pages: *"Inference output is not LayoutOutput and no provider adapter matched"* (`parse_bench/evaluation/layout_adapters/adapters.py:77`). | The adapter returns `ParseOutput` with markdown only, without `layout_pages` (bboxes and classes), and the harness keeps no bboxes. Part of this is measurement: no parser can score here unless the adapter emits `layout_pages`. Part is real: the ingest has no regions and no reading-order segments. |
| Semantic formatting | `is_bold` 1.8%, `is_italic` 0%, `is_title` 4.7%, `title_hierarchy` 3.2%, `is_latex` 30.8%. Only 2/39 text pages have any `**` or `#` markup, and both came through the VLM route. | pdftotext emits plain text. Bold, headings, italics, underline and superscript are lost. |
| Content faithfulness | `order` 72.2%, `is_header` / `is_footer` 0%, `missing_sentence` 66.8%. Examples: `text_simple__att10k` 0.20, `text_multicolumns__paperchem` 0.66, `text_misc__overlapping` 0.58. | Reading order: multi-column interleave, table-like blocks scrambled (pdftotext without `-layout`), overlapping text layers duplicated. Handwriting on printed forms is lost when a text layer exists, because the VLM is skipped. |

The route cost (`tokens.jsonl`): 11/99 pages went to the VLM. Those pages took **2.7–11.4 s/page** wall for
192–1,116 completion tokens, about **100 completion tok/s per stream**. The other pages took about 0.05 s. The VLM route
renders at `page_dpi: 110`.

### 1.3 Can our model read images?

**Yes.** The served checkpoint `Inferact/Qwen3.8-27B-NVFP4` has `architectures = Qwen3_5ForConditionalGeneration` with a
`vision_config` (27-layer ViT, `out_hidden_size` 5120), `language_model_only = False`, and `model.visual*` in the quantisation
ignore list, so the vision tower stays BF16. vLLM is started without disabling multimodal input, and the 11 VLM-route pages
in this run got image answers. The Qwen model card describes it as "a native vision-language model".

---

## 2. Search: offline, open-weight parsers with proven scores

The ParseBench numbers below are from the official [leaderboard.csv](https://github.com/run-llama/ParseBench/blob/main/leaderboard.csv)
(full 2,078 pages; paper: [arXiv:2604.08538](https://arxiv.org/abs/2604.08538)). The order of the dimension scores is
Tables / Charts / Content / Formatting / Grounding.

| system | ParseBench overall | T / Ch / CF / SF / VG | license | size | speed (source) | Tamil evidence | verdict |
|---|---|---|---|---|---|---|---|
| **[Nemotron-3.5-Parse](https://huggingface.co/nvidia/Nemotron-3.5-Parse)** | **75.20** (triple pass), 74.92 (double), 72.74 (single) | 84.67 / 64.40 / 87.96 / 68.28 / 70.67 | [OpenMDW-1.1](https://github.com/OpenMDW/openmdw) (permissive, commercial use allowed; [OSI review pending](https://lists.opensource.org/pipermail/license-review_lists.opensource.org/2026-August/006150.html) as of Aug 2026) | 0.63B | 15.42 / 11.65 / 10.62 pages/s on 1×H100 BF16 (single / double / triple) | IndicVisionBench Tamil **91.24 ANLS-char, CER 7.41** (88 pages); MOSCAR Tamil 99.92 char-bag F1. Both are vendor-reported, and the card warns these "do not guarantee accuracy on complex scanned documents, handwriting, degraded images". | **Primary candidate** |
| [LightOnOCR-3-4B](https://huggingface.co/lightonai/LightOnOCR-3-4B) | 75.1 | 83.8 / 66.1 / 89.9 / 67.6 / 68.3 | Apache-2.0 | ~4–5B | no figure; about 1,433 output tokens/page with grounding | no language list; Tamil not mentioned | Secondary (Tamil unknown) |
| [MinerU2.5-Pro-2605-1.2B](https://huggingface.co/opendatalab/MinerU2.5-Pro-2605-1.2B) | 72.78 | 77.59 / 61.64 / 87.88 / 57.49 / 79.30 | weights Apache-2.0; code [MinerU Open Source License](https://github.com/opendatalab/MinerU/blob/master/LICENSE.md) (Apache-2.0 plus a 100M MAU / USD 20M monthly-revenue threshold and an attribution rule) | 1.2B | 2.12 "fps" on 1×A100 (vllm-async-engine) | tags zh/en only; Tamil not mentioned | Secondary (Tamil risk) |
| Qwen 3.8 27B, thinking (ours, [card](https://huggingface.co/Qwen/Qwen3.8-27B)) | 69.72 | 66.82 / **69.17** / 88.28 / 59.77 / 64.56 | Apache-2.0 | 27B (already served) | no source figure | no published Tamil OCR number | In-place option (charts) |
| Qwen 3.8 27B, no thinking (ours) | 60.30 | **84.52** / 16.59 / 86.57 / 55.29 / 58.53 | Apache-2.0 | 27B (already served) | no source figure | as above | In-place option (no new model) |
| [PaddleOCR-VL-1.6](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.6) | 67.43 | 67.77 / 54.24 / 82.71 / 54.64 / 77.8 | Apache-2.0 | 0.9B | no number in text (batch 512 on an A100 chart only) | Tamil listed as supported in the [PaddleOCR-VL FAQ](https://www.paddleocr.ai/latest/en/version3.x/algorithm/PaddleOCR-VL/PaddleOCR-VL.html); no score | Fallback (cleanest license) |
| [Chandra-ocr-2](https://huggingface.co/datalab-to/chandra-ocr-2) | 70.1 | 89.2 / 65.1 / 83.7 / 61.4 / 51.2 | code Apache-2.0; **weights modified OpenRAIL-M**: free only below USD 2M funding/revenue, and not to be used "competitively with our API" | 5B | 1.44 pages/s on 1×H100 | Tamil 77.7% (vendor, 43-language table) | **Excluded**: weights are not open source. Your call if the license is acceptable. |
| [Docling](https://github.com/docling-project/docling) (docling-models) | 50.65 | 66.41 / 52.76 / 66.93 / **1.03** / 66.11 | code MIT; model licenses per package | — | — | through its OCR engine | Not recommended (formatting near 0) |
| rakedoc-nano / florin-parser-nano / KDL / aeddix (KDL-based) | 72.4–77.2 | e.g. rakedoc 86.44 / 64.89 / 88.84 / 71.68 / 74.28 | **AGPL-3.0** ("inherited from the KDL weights", [rakedoc card](https://huggingface.co/cloudraker/rakedoc-nano)) | ~1.2B | — | "English-heavy … other domains are untested" | **Excluded** (AGPL, English-only) |
| PyMuPDF4LLM | 53.49 | 72.00 / 2.19 / 79.34 / 52.04 / 61.89 | AGPL (PyMuPDF) | CPU | — | — | **Excluded** (project rule: no PyMuPDF) |
| Tesseract `tam` | no ParseBench row | — | Apache-2.0 | CPU | — | synthetic Tamil: CER 0.078, WER 0.61 ([arXiv 2507.18264](https://arxiv.org/html/2507.18264v1)); Document AI did best at CER 0.0078 | Text-only fallback; no tables, charts or formatting |
| olmOCR, Marker | no ParseBench row (the "Datalab" rows at 67.8–70.0 are the paid API) | — | olmOCR Apache-2.0; Marker GPL-3.0 | — | — | — | No proven ParseBench number |
| Proprietary APIs (Anthropic Opus 5.5 78.89, Fable 5.1 78.12, Gemini, GPT, LlamaParse 85.9–88.8) | reference only | — | proprietary | — | — | — | **Excluded** (offline, open-source only) |

Two patterns are proven in these sources. I propose only these.

1. **A small dedicated parser model on every page, with tables and charts output as HTML and bboxes kept.** Every
   open-weight row above 70 is a 0.6–1.2B page parser that outputs markdown with HTML tables, chart data as tables, and
   bboxes with classes (Nemotron, MinerU2.5-Pro, LightOnOCR-3, PaddleOCR-VL). The text-layer-only rows (pypdf 14.87,
   PyMuPDF text 16.02, MarkItDown 18.63) sit where we are.
2. **A second pass on table and chart regions.** Nemotron reports +2.18 overall for double pass (re-parsing table and chart
   crops selected from its own first pass) over single pass. Triple pass adds 0.28 more at about 9% lower throughput.

What the evidence does **not** prove:
- **Tamil textbook pages** (Samacheer layout, broken Tamil text layers, scans): **no proven pattern found.** The only Tamil
  numbers are vendor-reported (Nemotron, Chandra) or on synthetic clean renders (Tesseract). This has to be decided by our
  own real-world test (§5.2).
- **Routing charts to Qwen thinking:** the leaderboard does show Qwen-27B thinking at 69.17 on charts against Nemotron's
  64.40, while thinking drops tables from 84.52 to 66.82. But combining the two in one pipeline is **my design**, not a
  published pattern. It is an optional test arm only.

---

## 3. Proposed pipeline (for approval)

```
file ──► existing step: type detection, pdftotext text layer, char count, Tamil defect ratio  (unchanged; kept as the
         │                fallback and for the search index)
         ▼
   render every page (resolution per the parser card: Nemotron max 1664×2048 → about 200 dpi for A4; today 110 dpi)
         ▼
 Route A — all pages: Nemotron-3.5-Parse, double pass  ──► markdown + HTML tables + chart tables + bboxes/classes
         │      (the triple-pass detector union is an optional arm; +0.28 is within noise)
         │
         ├─ Route B — Tamil-dominant or scanned pages (existing detector: < 200 chars or Tamil defect ratio > 0.03):
         │      decided by test §5.2 among  (1) Nemotron  (2) Qwen3.8-27B with the existing VLM_PROMPT
         │      (3) PaddleOCR-VL-1.6.  Default until tested = today's Qwen route (no regression).
         │
         ├─ Route C — regions classed Chart: Nemotron output by default.
         │      Optional arm: Qwen3.8-27B thinking on the chart crop (my design; adopt only if §5.1 shows a gain worth the cost)
         │
         └─ Fallback — parser error or timeout: today's pdftotext / Qwen output for that page (today's behaviour)
         ▼
 page .md the agent reads (same files as today) + a sidecar layout JSON (bboxes, classes, reading order)
```

Fallback if Nemotron fails the license check or the GPU fit: the same routes with **PaddleOCR-VL-1.6** (Apache-2.0)
in Route A. If no second model can run at all: **Qwen3.8-27B with parse-bench's own layout prompt** on every page
(official 60.30, no new model or license, but much slower; see §4).

The ParseBench adapter (`bench_public/parsebench/arcnave_pb.py`, not the harness) must also emit `layout_pages`.
Otherwise visual grounding stays at about 0 for any parser.

---

## 4. Speed, cost and risk

| item | number | source |
|---|---|---|
| Today, text route | about 0.05 s/page; 0.7 s/page average over arcnave-100 | `tokens.jsonl` (measured) |
| Today, Qwen VLM route | 2.7–11.4 s/page, about 100 completion tok/s per stream | `tokens.jsonl` (measured) |
| Nemotron-3.5-Parse | 15.42 / 11.65 / 10.62 pages/s (single / double / triple), whole H100 | model card |
| Nemotron on our shared RTX PRO 6000, small memory slice | **2–5 pages/s (my estimate)**: lower memory bandwidth than an H100 and a small KV budget next to Qwen. Must be measured. | — |
| Qwen3.8-27B, layout prompt, every page | **about 10–20 s/page per stream (my estimate)**: 1,000–2,000 output tokens at about 100 tok/s. Thinking adds reasoning tokens on top. It competes with agent traffic on the same server. | derived from measured tok/s |
| A 300-page Tamil textbook | Nemotron double pass about 1–3 min; Qwen-for-every-page about 15–25 min with 4 parallel streams **(my estimates)** | — |

Risks:
1. **GPU memory (G4 profile).** The 6.84 GiB that is free is an artifact of vLLM preallocating its KV pool. It is not
   what Qwen needs: of Qwen's 88.75 GiB, 57.25 GiB is the KV pool and 24.6 GiB is weights (see §6.2). Nemotron needs about
   2.5–3.5 GiB **(my estimate)**, so it should fit at `gpu_memory_utilization ≈ 0.06`. If it does not, dropping Qwen from
   0.90 to 0.85 frees about 4.8 GiB and still leaves room for about 10 full 131k contexts. It is still your call, because
   it touches the Batch 1 server.
2. **vLLM plugin.** Nemotron needs its own plugin, for vLLM `>=0.25,<0.33`. The VM runs 0.31.0, so it is in range. It
   should go in a **separate venv and process** so the harness venv stays untouched.
3. **License.** OpenMDW-1.1 reads as permissive and allows commercial use, but OSI approval was still pending in Aug 2026.
   This needs a legal look before shipping. PaddleOCR-VL-1.6 (Apache-2.0) is the clean fallback.
4. **Tamil.** None of the ParseBench gains are proven on Tamil. ParseBench is English enterprise documents. Nemotron's
   Tamil numbers are vendor-reported on IndicVisionBench, not textbook scans, and its Indic CER varies a lot (Gujarati
   34.08, Malayalam 42.47). Route B therefore defaults to today's behaviour until §5.2 decides.
5. **Downstream token budget.** HTML tables and markup make page `.md` files larger, so the agent reads more tokens per page
   (this interacts with Batch 1's budget hook). Measure tokens per page.
6. **Precision.** The leaderboard's Qwen rows are FP8 and ours is NVFP4, so the Qwen numbers may not transfer exactly.
7. **Content faithfulness on clean digital pages.** Replacing an exact text layer with model OCR can introduce digit or
   character errors. The source numbers say the net effect is positive (87.96 vs our 80.3), but check the
   `bag_of_digit` rule separately.

**Expected ParseBench gain:** the source numbers are 75.20 (Nemotron triple pass), 74.92 (double), 72.74 (single),
67.43 (PaddleOCR-VL-1.6) and 60.30 / 69.72 (Qwen-27B, official full set). **My estimate** for arcnave-100 with Route A plus
an adapter that emits `layout_pages`: about **60–75 overall** (from 18.6). The uncertainty comes from the 20-page-per-category
subset, a GPU slice smaller than the vendor's H100, and the Nemotron numbers being vendor-run. Not a claim until measured.

---

## 5. Test plan (after approval, once Batch 1/2 free the GPU)

### 5.1 ParseBench, per dimension (bench_public only; the harness is not edited)

| arm | how | runs |
|---|---|---|
| A0 baseline | the existing 18.6 run, not re-run and not changed | — |
| A1 Qwen-27B layout prompt | parse-bench's built-in `qwen3_8_27b_parse_with_layout` pointed at our :8000 (an alias pipeline in `bench_public` for the model name `qwen3.8-27b`) | 1 screening run on arcnave-100 |
| A2 Qwen-27B thinking, charts only | `qwen3_8_27b_thinking_parse_with_layout`, chart category only (cost control) | 1 |
| A3 Nemotron single / double / triple | separate venv and vLLM process, small memory slice; adapter emits markdown and `layout_pages` | 1 each |
| A4 PaddleOCR-VL-1.6 | parse-bench's built-in `paddleocr_vl_1_6_vllm` | 1 |
| A5 winner, confirmation | 3 runs on arcnave-100 (CLAUDE.md noise rule) plus 1 run on the **full 2,078 pages** for a direct comparison with the leaderboard | 3 + 1 |

For each arm, report all five dimensions, the overall score, pages/s, GPU memory, tokens/page, and the parse-bench
failure count.

### 5.2 Real-world set: 18 documents (Tamil, scanned, tables, charts)

| # | type | count | source |
|---|---|---|---|
| 1 | Samacheer Tamil-medium digital pages with a broken text layer (Science TM, Social TM) | 5 | `Samacheer books/` (local) |
| 2 | Scanned or photographed Tamil textbook pages (clean scan plus phone photo) | 4 | to be made from the same books |
| 3 | Table pages (2 Tamil, 1 English) | 3 | Samacheer Science / Maths |
| 4 | Chart and graph pages (bar, pie, line) | 3 | Samacheer Maths statistics / Science graphs |
| 5 | English-medium digital pages (control) | 2 | `Samacheer books/` |
| 6 | Handwritten or mixed Tamil-English notes | 1 | to be collected |

- **Gold:** hand transcriptions by a Tamil reader (NFC Unicode), tables as HTML, chart values as numbers.
- **Metrics:** Tamil CER and word accuracy on grapheme clusters after NFC; table GriTS (parse-bench's own metric code);
  chart values within 5% (parse-bench rule format); reading-order pass; s/page; tokens/page.
- **Baseline:** today's ingest output on the same 18 documents.
- **Adoption gates (proposed; please approve or change):**
  - (a) ParseBench arcnave-100 overall ≥ 55 as a mean of 3 runs.
  - (b) Tamil CER **no worse** than today on sets 1, 2 and 6. If a parser is worse on Tamil, it does not get Route B.
  - (c) Table GriTS and chart pass rate improve on sets 3 and 4.
  - (d) The Qwen agent server still runs with the Batch 1 settings, at the same `gpu_memory_utilization` or one you approve.

---

## 6. Two profiles: pluggable parser backend (revision 2)

New requirement (2026-10-26): after post-training, the model ships as **Q4** and runs locally on a **32 GB
unified-memory device** that has no CUDA. The parser therefore becomes a pluggable backend, with one profile per target.

### 6.1 Backend interface and profiles (design; no code yet)

```
ParserBackend.parse(page_image, text_layer, lang_hint) -> PageParse
    PageParse = markdown (HTML tables, charts as tables) + layout [{bbox, class, order}] + backend + seconds + tokens
config: parser.profile = g4_cuda | local_32gb      (one ParseBench adapter shared by every backend)

g4_cuda     Route A: nemotron_3_5_parse (vLLM, separate process and venv)   fallback: paddleocr_vl_1_6 (vLLM)
            Routes B and C as in §3.
local_32gb  Route A: picked by test from paddleocr_vl_1_6 (llama.cpp GGUF or MLX-VLM) | mineru25_pro (llama.cpp/ONNX)
            | qwen_self (the shipped Q4 Qwen plus its mmproj, no extra model)
            fallback: pdftotext text layer, plus qwen_self for Tamil and scanned pages (today's behaviour)
```

The routing itself (backend chosen per profile, fallback per page) is **my design**, not a published pattern. Each backend
only produces the same `PageParse`, so the pipeline above it does not change.

### 6.2 What the "7 GB" really is (G4)

| item | GiB | source |
|---|---|---|
| GPU total | 95.59 (97,887 MiB) | `nvidia-smi` |
| Qwen vLLM process, used | 88.75 (90,876 MiB) | `nvidia-smi --query-compute-apps` |
| **free** | **6.84** (7,002 MiB) | difference |
| inside Qwen's 88.75: weights | 24.57 (language layers 18.18, lm_head 2.37, embeddings 2.37, MTP 0.79, **vision 0.86**) | sum of tensor bytes in the served NVFP4 checkpoint |
| inside: KV cache pool | **57.25** = 1,490,437 tokens, "11.37×" a full 131k context | vLLM log `Available KV cache memory` (03:14 UTC start; the current process restarted at 14:55 with the same flags, **assumed** the same size) |
| inside: CUDA graph pool | 0.25 | vLLM log |
| inside: the rest (CUDA context, allocator, activation peak) | about 6.7 | 88.75 minus the above |

So **vLLM overhead is about 64 GiB of the 88.75 GiB, and 57.25 GiB of that is a preallocated KV pool.** The model's real
weights are 24.6 GiB. The 6.84 GiB free is what is left after `--gpu-memory-utilization 0.90`, not a measure of what
Qwen needs. Each extra vLLM process adds its own CUDA context and allocator (about 0.5–1 GiB, **my estimate**) plus
whatever KV pool its own `gpu_memory_utilization` grants.

### 6.3 Candidates: real weights and non-CUDA support

Weights are measured from the safetensors headers and file sizes on Hugging Face (2026-10-26), without runtime overhead.

| candidate | params (header) | weights on disk | weights at runtime | quantised ports (size) | non-CUDA path | status of that path |
|---|---|---|---|---|---|---|
| **Nemotron-3.5-Parse** ([card](https://huggingface.co/nvidia/Nemotron-3.5-Parse)) | 0.631B (encoder 431M, decoder 116M, embeddings 74M); **stored FP32** | 2.35 GiB | 1.18 GiB BF16 | community only: [MLX 4-bit](https://huggingface.co/geoHeil/Nemotron-3.5-Parse-MLX-4bit) 0.99 GB, [MLX bf16](https://huggingface.co/geoHeil/Nemotron-3.5-Parse-MLX-bf16) 1.26 GB, [ONNX](https://huggingface.co/XDcobra/Nemotron-3.5-Parse-ONNX) fp16/int8, [GGUF](https://huggingface.co/SkyContact/Nemotron-3.5-Parse-GGUF) 0.87–1.31 GB | The card lists **Linux** only and says it is "optimized to run on NVIDIA GPU-accelerated systems". Transformers with `trust_remote_code` exists, but its example is on `cuda:0`. | **Not official.** The community ports are 0–5 days old with 0–171 downloads. The GGUF is an encoder-decoder, and I found no evidence that upstream llama.cpp supports it. **Unverified.** |
| **PaddleOCR-VL-1.6** ([card](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.6)) | 0.959B BF16 (vision 466M, LM 255M, embeddings and head 212M) | 1.79 GiB, plus the layout model [PP-DocLayoutV2](https://huggingface.co/PaddlePaddle/PP-DocLayoutV2) 0.20 GB | 1.79 GiB + 0.19 GiB | **official** [GGUF](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.6-GGUF): model 0.94 GB + mmproj 0.88 GB; [MLX 4-bit](https://huggingface.co/mlx-community/PaddleOCR-VL-1.6-4bit) 0.70 GB | (1) **llama.cpp** `llama-server --mmproj` with `--vl_rec_backend llama-cpp-server` (official GGUF card). (2) **Apple Silicon**: an official [MLX-VLM guide](https://www.paddleocr.ai/latest/en/version3.x/pipeline_usage/PaddleOCR-VL-Apple-Silicon.html) (`mlx-vlm>=0.3.11`). | **Official.** Only the VLM step runs on MLX or llama.cpp; the pipeline still needs PaddlePaddle (CPU). The guide is "verified … on the Apple M4" only, Docker is not supported, and no memory or speed numbers are given. |
| **MinerU2.5-Pro-2605** ([card](https://huggingface.co/opendatalab/MinerU2.5-Pro-2605-1.2B)) | 1.156B BF16 (vision 662M, LM 358M, embeddings 136M) | 2.15 GiB | 2.15 GiB | community: [GGUF](https://huggingface.co/mradermacher/MinerU2.5-Pro-2605-1.2B-GGUF) Q4_K_M 0.40 GB / Q8_0 0.53 GB + mmproj Q8 0.71 GB; MLX 4/8-bit | The [MinerU README](https://github.com/opendatalab/MinerU) says the base install ships **ONNX + llama.cpp (Vulkan by default)** and is "suitable for CPU-only, Apple Silicon". The standard/advanced tier with ONNX + llama.cpp needs about 2 GB of downloads and **8 GB of RAM minimum, "CPU works"**. MLX is in the `full` extra. | **Official.** Tamil is not mentioned anywhere (tags zh/en). |
| **Qwen3.8-27B own vision** (ours) | vision tower 0.461B BF16 (measured from the checkpoint) | — | mmproj 0.87 GiB BF16 / 0.59 GiB Q8_0 | [ggml-org GGUF](https://huggingface.co/ggml-org/Qwen3.8-27B-GGUF) (llama.cpp's own org): Q4_K_M 18.97 GB, mmproj BF16 0.93 GB / Q8_0 0.63 GB; [unsloth](https://huggingface.co/unsloth/Qwen3.8-27B-GGUF) UD-Q4_K_M 16.46 GB, UD-IQ4_XS 14.25 GB; [MLX 4-bit](https://huggingface.co/mlx-community/Qwen3.8-27B-4bit) 16.05 GB | llama.cpp (Metal, Vulkan, CPU) with `--mmproj`; MLX | **Official GGUF and mmproj exist.** ParseBench 60.30 was measured on FP8. Q4 and our post-training are **not measured**. |

### 6.4 Local 32 GB budget

**Assumptions about the device, all unverified because the device is not known yet:**
- **D1.** 32 GiB of unified memory, Apple Silicon M-series with Metal. This follows the earlier "ships as Q4 on a Mac"
  note. If it is an x86 or AMD iGPU machine, read "Metal" as "Vulkan"; the memory numbers stay the same.
- **D2.** The default macOS GPU wired limit on a 32 GB machine is about 21–24 GB. This is a community estimate
  ([ivanopcode](https://github.com/ivanopcode/devnote-override-macos-metal-vram-cap)), not an Apple document. It can be raised
  with `iogpu.wired_limit_mb`, but the setting is lost on reboot.
- **D3.** The OS plus the chat app use about 6 GiB **(my estimate)**.
- **D4.** The post-trained Q4 has the same size as the public Q4 files, since the architecture is the same.
- **D5.** Memory bandwidth is between 120 GB/s (M4) and 273 GB/s (M4 Pro). Speed numbers depend on this.

KV sizes are computed from the served `config.json`. Only 16 of the 64 layers are full attention (`full_attention_interval
4`), with 4 KV heads × head_dim 256. That gives **64 KiB/token at f16** and **34 KiB/token at q8_0**. The 48 linear-attention
layers keep a fixed state of 48 heads × 128 × 128 in f32, which is **0.15 GiB per sequence** whatever the context length.
One page image costs about 1,100–1,200 tokens at 110 dpi (the measured prompt tokens in `tokens.jsonl`) and about 3,300 at
1664×2048 (patch 16, merge 2).

| component (GiB) | **A: tight** (UD-IQ4_XS, q8 KV) | **B: standard** (ggml-org Q4_K_M, f16 KV) | source |
|---|---|---|---|
| Qwen Q4 weights | 13.27 | 17.67 | HF file sizes |
| mmproj (vision) | 0.59 (Q8_0) | 0.87 (BF16) | HF file sizes |
| KV, 32k context | 1.06 | 2.00 | computed |
| linear-attention state (1 sequence) | 0.15 | 0.15 | computed |
| llama.cpp compute buffers (text and image) | 1.0 | 1.5 | **my estimate** |
| **Qwen stack** | **16.1** | **22.2** | |
| parser: PaddleOCR-VL-1.6 GGUF + PP-DocLayoutV2 + PaddlePaddle CPU runtime | 1.69 + 0.19 + ~0.75 = **2.6** | **2.6** | HF sizes; runtime **my estimate** |
| (or) parser: MinerU2.5-Pro Q4_K_M + mmproj Q8 + compute | 1.03 + ~0.5 = **1.5** | 1.5 | HF sizes; compute **my estimate** |
| OS + app | 6.0 | 6.0 | **D3** |
| **All at once (Qwen + PaddleOCR-VL + OS)** | **24.7 / 32 → fits** | **30.8 / 32 → no headroom** | |
| GPU side only (Qwen + parser) vs the 21–24 GB wired limit (**D2**) | 18.7 → under the limit | 24.8 → **over** the default limit; needs the sysctl raise | |
| **Sequential: ingest phase** (parser only, Qwen unloaded) | 2.6 + 6 = 8.6 | 8.6 | |
| **Sequential: chat phase** (Qwen only) | 16.1 + 6 = 22.1 | 22.2 + 6 = 28.2 | |

**Reading:**
- **Option A, everything loaded at once,** fits only with the tight quantisation (IQ4_XS, q8 KV, 32k context). A 64k context
  adds another 1.06–2.0 GiB. The IQ4_XS quality on our post-trained model is unmeasured.
- **Option B, sequential load,** is the safe choice. The parser runs alone during ingest, then is unloaded before Qwen is
  loaded for chat. Even the standard Q4_K_M with f16 KV then fits (28.2 GiB peak). Loading 15–18 GiB from SSD costs a few
  seconds **(my estimate)**.
- **`qwen_self` as the local parser** needs no extra memory (only the mmproj). But it is slow, because the 27B model decodes
  every page. At about 1,000–2,000 output tokens per page and **7–16 tok/s (my estimate from D5: bandwidth ÷ weight
  size)**, a page takes about 1–5 min, and a 300-page book about **5–25 hours**. A 1B parser at Q4–Q8 reads about 15× fewer
  bytes per token, which gives roughly 10–20 s/page **(my estimate)**.
- **Option (my design, not sourced):** the fixed Samacheer textbooks can be parsed once with the G4 profile, and the parsed
  pages and index shipped to the device. The local parser then only handles documents a student uploads. This takes the
  hours-long ingest off the device completely.

### 6.5 Recommendation per profile

| profile | Route A parser | why | open risk |
|---|---|---|---|
| **(a) G4 / CUDA** | Nemotron-3.5-Parse (fallback PaddleOCR-VL-1.6) | highest open ParseBench score (75.2), measured Tamil numbers, 0.63B | OpenMDW OSI status; the GPU fit is to be measured (§6.2 says it is likely) |
| **(b) local 32 GB, non-CUDA** | **PaddleOCR-VL-1.6** first, MinerU2.5-Pro second, `qwen_self` as the Tamil/scanned fallback | the only candidates with **official** non-CUDA paths (official GGUF and MLX guide; MinerU's ONNX/llama.cpp base install); Apache-2.0; Tamil listed for PaddleOCR-VL | PaddlePaddle CPU still needed; Apple support verified on M4 only; MinerU Tamil unknown |
| **not for (b)** | Nemotron | no official non-CUDA path; community ports unverified | it can join (b) later only if a port passes the same tests |

Expected ParseBench for (b), from the source numbers: PaddleOCR-VL-1.6 67.43, MinerU2.5-Pro 72.78, Qwen-27B 60.30 (FP8).
**My estimate:** quantised local runs will land somewhat lower, by an unmeasured amount. This needs a test.

### 6.6 Added tests

- **T-local-1 (no Mac needed):** run the local-profile backends through llama.cpp **Vulkan/CPU on the laptop** (the 780M
  iGPU already runs bge-m3 on Vulkan) on arcnave-100 and the 18 real-world documents. Quality does not depend on the
  device. Speed on the laptop is **not** the device's speed.
- **T-local-2:** the post-trained Q4 Qwen (`qwen_self`, with its mmproj) on ParseBench and the Tamil set. Post-training
  may damage vision if it was text-only, and nothing has measured Q4 on documents yet.
- **T-local-3 (needs the real device):** peak memory (process RSS plus the Metal allocation reported in the llama.cpp
  startup log), s/page, and chat tok/s in Options A and B. All D1–D5 assumptions are re-checked here.

---

## 7. Decisions needed from you

1. Approve **Nemotron-3.5-Parse for the G4 profile** (OpenMDW-1.1), or start with **PaddleOCR-VL-1.6** (Apache-2.0)?
2. Approve **PaddleOCR-VL-1.6 first, then MinerU2.5-Pro** for the local 32 GB profile, with Option B (sequential load) as
   the default?
3. If Nemotron does not fit at `gpu_memory_utilization ≈ 0.06`, may Qwen go from 0.90 to 0.85 (§6.2: about 10 full
   contexts would remain)?
4. What exactly is the target device (chip, memory bandwidth, OS)? D1–D5 stay assumptions until you tell me.
5. Should the fixed textbooks be pre-parsed on G4 and shipped, so the device only parses uploads?
6. Is Chandra-ocr-2 out for good? Approve the §5.2 gates, and who writes the Tamil gold for the 18 documents?
