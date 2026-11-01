"""Pluggable page parsers for ingest (Phase 2 Batch 3).

ingest.parser_backend = "off" (default) keeps the pdftotext + Qwen-vision route exactly as before.
Any other value names a backend below: it turns one rendered page into markdown (HTML tables, charts as
tables) plus layout blocks in reading order. A page the backend cannot parse falls back to the default route.

  nemotron      Nemotron 3.5 Parse on its own vLLM server, through the model repo's client
                (pip install <model repo>; nemotron_parse.inference.DocumentParser), single|double|triple pass
  paddleocr_vl  PaddleOCR-VL-1.6 pipeline (PP-DocLayout + VLM on a vLLM server; pip install "paddleocr[doc-parser]")
  qwen_self     the harness model itself with ParseBench's layout prompt (no extra model; local profile)

Backends import their client packages lazily, so the harness itself gains no dependency.
"""
from __future__ import annotations

import asyncio
import json
import re
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, List, Optional


@dataclass
class PageParse:
    markdown: str
    blocks: List[Dict[str, Any]] = field(default_factory=list)   # {"cls", "bbox": [x0, y0, x1, y1] in 0..1, "text"}
    backend: str = ""
    raw: str = ""                                                # backend's raw output (kept for scoring)


class ParserBackend:
    name = "base"

    def __init__(self, cfg: Any, llm: Any = None):
        self.cfg = cfg
        self.llm = llm

    async def parse(self, image: bytes, page: int) -> PageParse:   # image = PNG bytes of one page
        raise NotImplementedError


class NemotronBackend(ParserBackend):
    name = "nemotron"

    def __init__(self, cfg: Any, llm: Any = None):
        super().__init__(cfg, llm)
        from nemotron_parse.inference import DocumentParser  # optional dependency
        self._parser = DocumentParser(base_url=cfg.parser_url or "http://127.0.0.1:8100/v1",
                                      model=cfg.parser_model or "nemotron-parse", timeout=float(cfg.parser_timeout_s))
        self.mode = cfg.parser_mode or "double"

    async def parse(self, image: bytes, page: int) -> PageParse:
        from io import BytesIO
        from PIL import Image
        doc = await asyncio.to_thread(self._parser.parse, Image.open(BytesIO(image)), mode=self.mode)
        blocks = [{"cls": b.get("class", ""), "bbox": list(b.get("bbox") or []), "text": b.get("content") or b.get("text") or ""}
                  for b in doc.get("blocks") or []]
        return PageParse(doc.get("markdown") or "", blocks, self.name, doc.get("raw_out") or "")


class PaddleOCRVLBackend(ParserBackend):
    name = "paddleocr_vl"

    def __init__(self, cfg: Any, llm: Any = None):
        super().__init__(cfg, llm)
        from paddleocr import PaddleOCRVL  # optional dependency
        self._pipe = PaddleOCRVL(vl_rec_backend="vllm-server",
                                 vl_rec_server_url=cfg.parser_url or "http://127.0.0.1:8101/v1",
                                 vl_rec_api_model_name=cfg.parser_model or "PaddleOCR-VL-1.6-0.9B")
        self._lock = asyncio.Lock()   # the pipeline object is not documented as thread-safe

    def _run(self, image: bytes) -> PageParse:
        with tempfile.TemporaryDirectory() as td:
            p = Path(td) / "page.png"
            p.write_bytes(image)
            res = list(self._pipe.predict(str(p)))[0]
        return paddle_result_to_parse(res.json, res.markdown, self.name)

    async def parse(self, image: bytes, page: int) -> PageParse:
        async with self._lock:
            return await asyncio.to_thread(self._run, image)


def paddle_result_to_parse(res_json: Dict[str, Any], res_md: Any, name: str = "paddleocr_vl") -> PageParse:
    """PaddleOCRVL result (.json, .markdown) -> PageParse. Boxes are pixels; normalised by the page size."""
    r = res_json.get("res", res_json)
    w = float(r.get("width") or 0) or None
    h = float(r.get("height") or 0) or None
    blocks = []
    for b in r.get("parsing_res_list") or []:
        x0, y0, x1, y1 = (list(b.get("block_bbox") or [0, 0, 0, 0]) + [0, 0, 0, 0])[:4]
        bbox = [x0 / w, y0 / h, x1 / w, y1 / h] if w and h else [x0, y0, x1, y1]
        blocks.append({"cls": b.get("block_label", ""), "bbox": bbox, "text": b.get("block_content") or ""})
    md = res_md.get("markdown_texts", "") if isinstance(res_md, dict) else str(res_md or "")
    return PageParse(md, blocks, name, json.dumps(r.get("parsing_res_list") or [], ensure_ascii=False))


# Layout prompt from ParseBench (run-llama/ParseBench, Apache-2.0: parse_bench/inference/providers/parse/qwen.py,
# PROMPT_LAYOUT), so qwen_self is scored the same way as the published "Qwen 3.8 27B" row.
QWEN_LAYOUT_PROMPT = (
    "Please output the layout information from the PDF image, "
    "including each layout element's bbox, its category, and the "
    "corresponding text content within the bbox.\n"
    "\n"
    "1. Bbox format: [x1, y1, x2, y2] using normalized 0-1000 coordinates.\n"
    "\n"
    "2. Layout Categories: The possible categories are "
    "['Caption', 'Footnote', 'Formula', 'List-item', 'Page-footer', "
    "'Page-header', 'Picture', 'Section-header', 'Table', 'Text', 'Title'].\n"
    "\n"
    "3. Text Extraction & Formatting Rules:\n"
    "    - Picture: If the picture is a chart or graph, extract all data points "
    "and format as an HTML table with flat combined column headers "
    "(e.g., 'Revenue 2023' not nested header rows). Include axis labels "
    "as column/row headers. For non-chart pictures, the text field should "
    "be omitted.\n"
    "    - Formula: Format its text as LaTeX.\n"
    "    - Table: Format its text as HTML.\n"
    "    - All Others (Text, Title, etc.): Format their text as Markdown.\n"
    "\n"
    "4. Constraints:\n"
    "    - The output text must be the original text from the image, "
    "with no translation.\n"
    "    - All layout elements must be sorted according to human reading order.\n"
    "\n"
    "5. Final Output: Return ONLY a JSON array. Each element MUST be:\n"
    '{"bbox": [x1, y1, x2, y2], "category": "<category>", "text": "<content>"}\n'
    "No markdown fences, no prose outside the JSON.\n"
)


# fixes-v1 I: the Qwen 3 VL layout prompt as printed in the ParseBench paper, appendix C.2 (arXiv 2604.08538v3). Line breaks
# between the numbered lines are not in the source text I could read; one "\n" is used.
QWEN_LAYOUT_PROMPT_C2 = (
    "Please output the layout information from the PDF image, including each layout element's bbox, "
    "its category, and the corresponding text content within the bbox.\n"
    "1. Bbox format: [x1, y1, x2, y2] using normalized 0-1000 coordinates.\n"
    "2. Layout Categories: ['Caption', 'Footnote', 'Formula', 'List-item', 'Page-footer', "
    "'Page-header', 'Picture', 'Section-header', 'Table', 'Text', 'Title'].\n"
    "3. Text Extraction & Formatting Rules: Picture charts as HTML tables, Formula as LaTeX, "
    "Table as HTML, all others as Markdown.\n"
    "4. Constraints: Original text only, no translation. Reading order.\n"
    "5. Final Output: Return ONLY a JSON array.\n"
)

# fixes-v1 K: formatting lines appended AFTER the base prompt (so I stays testable alone). The wording is ours, not from a source.
QWEN_FORMAT_LINES = (
    "6. Inline formatting: in the text field keep bold as **bold**, strikethrough as ~~strikethrough~~, "
    "superscripts as <sup>superscript</sup>, and hyperlinks as [text](url), wherever the page shows them.\n"
)


def layout_prompt(cfg: Any) -> str:
    """Prompt for qwen_self: the repo's PROMPT_LAYOUT, or (I) the paper's C.2 prompt; (K) formatting lines appended last."""
    p = QWEN_LAYOUT_PROMPT_C2 if getattr(cfg, "parser_prompt_c2", False) else QWEN_LAYOUT_PROMPT
    if getattr(cfg, "parser_format_lines", False):
        p += QWEN_FORMAT_LINES
    return p


def layout_json_to_parse(text: str, name: str = "qwen_self") -> PageParse:
    """Qwen layout JSON array -> PageParse (markdown = element texts in order; bbox 0-1000 -> 0..1)."""
    t = re.sub(r"^```(?:json)?\s*|\s*```\s*$", "", (text or "").strip())
    i, j = t.find("["), t.rfind("]")
    items = json.loads(t[i:j + 1]) if i >= 0 and j > i else []
    blocks, parts = [], []
    for it in items:
        if not isinstance(it, dict):
            continue
        bb = it.get("bbox") or it.get("bbox_2d") or [0, 0, 0, 0]
        cls = it.get("category") or it.get("label") or "Text"
        txt = str(it.get("text") or "")
        blocks.append({"cls": cls, "bbox": [float(v) / 1000.0 for v in bb[:4]], "text": txt})
        if txt:
            parts.append(("# " + txt) if cls == "Title" else ("## " + txt) if cls == "Section-header" else txt)
    if not blocks:
        raise ValueError("no layout elements in model output")
    return PageParse("\n\n".join(parts), blocks, name, text)


class QwenSelfBackend(ParserBackend):
    name = "qwen_self"

    async def parse(self, image: bytes, page: int) -> PageParse:
        from .tools.docs import image_content_parts
        msgs = [{"role": "user", "content": image_content_parts([image]) + [{"type": "text", "text": layout_prompt(self.cfg)}]}]
        if not getattr(self.cfg, "parser_runaway_guard", False):
            r = await self.llm.chat(msgs, enable_thinking=False, max_tokens=8000, reasoning_effort="low")
            return layout_json_to_parse(r.content, self.name)
        # fixes-v1 J: per-page max_tokens cap, repetition detector (harness/repetition.py, the one H uses) on the page
        # stream, and ONE retry without thinking when the page ran away
        cap = int(getattr(self.cfg, "parser_max_tokens", 8000))
        thinking = bool(getattr(self.cfg, "parser_thinking", False))
        while True:
            res, runaway = await self._stream_page(msgs, thinking, cap)
            if not runaway:
                return layout_json_to_parse(res.content, self.name)
            if not thinking:                       # nothing left to switch off: the page falls back to the default route
                raise RuntimeError(f"page {page}: runaway output ({getattr(res, 'finish_reason', '') or 'repetition'})")
            thinking = False

    async def _stream_page(self, msgs, thinking: bool, cap: int):
        from .repetition import RepetitionDetector
        det_r, det_c = RepetitionDetector(), RepetitionDetector()
        flag = {"stop": False}
        res = None
        async for ev in self.llm.stream(msgs, should_stop=lambda: flag["stop"], enable_thinking=thinking, max_tokens=cap,
                                        reasoning_effort="low"):
            t = ev.get("type")
            if t == "reasoning" and det_r.feed(ev["text"]):
                flag["stop"] = True
            elif t == "content" and det_c.feed(ev["text"]):
                flag["stop"] = True
            elif t == "error":
                raise RuntimeError(ev.get("error"))
            elif t == "done":
                res = ev["result"]
        runaway = flag["stop"] or res is None or res.finish_reason == "length"
        return res, runaway


BACKENDS = {"nemotron": NemotronBackend, "paddleocr_vl": PaddleOCRVLBackend, "qwen_self": QwenSelfBackend}


def backend_name(cfg: Any) -> Optional[str]:
    v = getattr(cfg, "parser_backend", "off")
    if v is None or v is False:          # YAML reads a bare `off` as False
        return None
    v = str(v).strip().lower()
    return None if v in ("", "off", "none", "false", "0") else v


def get_backend(cfg: Any, llm: Any = None) -> Optional[ParserBackend]:
    name = backend_name(cfg)
    if name is None:
        return None
    if name not in BACKENDS:
        raise ValueError(f"unknown ingest.parser_backend {name!r}; expected off or one of {sorted(BACKENDS)}")
    return BACKENDS[name](cfg, llm)
