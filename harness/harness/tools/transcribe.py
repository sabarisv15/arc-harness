"""transcribe_pages: prompt chaining for scanned multi-page tables (Anthropic "Building effective agents", ENG1-01-12/13:
a fixed sequence of LLM calls with a programmatic check between them, "making each call easier").

Each page goes to the vision model in its own call with only that page's image, thinking off (olmOCR per-page
transcription with its temperature ladder, the same call ingest makes; Qwen3-VL report: Instruct is level with or
ahead of Thinking on OCR). The transcript is written to /work/rows/<pdf name>/page_NNN.md, so the agent parses files instead
of carrying rows in its thinking (2026-10-30, t_8e9b65e6ee: two steps at the 6,000-token thinking cap before the first
row was written, then 16-59 thinking tokens a page once it went page by page).
"""
from __future__ import annotations

import asyncio
import re
from typing import Any, Dict, List, Optional, Tuple

from ..config import settings
from ..fixes import scan_record
from .base import tool, ToolContext, existing_path
from .docs import (MAX_IMAGE_PX, _doc_of, _rotation, image_content_parts, page_rotation, pdf_page_count, prepare_image,
                   render_pdf_page_long_side)

MAX_PAGES_PER_CALL = 60
OUT_DIR = "/work/rows"


def rows_dir(pdf, man: Optional[Dict[str, Any]] = None) -> str:
    """/work/rows/<pdf name without .pdf>: one folder per document. All PDFs used to share /work/rows/page_NNN.md, so
    a second document (or a second subagent) replaced the first one's pages and a glob mixed their rows (2026-11-10).
    An uploaded document (/work/docs/<hash>/) also gets the first 6 characters of its hash, because two uploads can
    have the same file name."""
    stem = "".join(ch if ch.isalnum() or ch in "-_." else "_" for ch in pdf.stem).strip("._")[:60] or "document"
    h = str((man or {}).get("hash") or "")
    return f"{OUT_DIR}/{stem}" + (f"_{h[:6]}" if re.fullmatch(r"[0-9a-f]{16}", h) else "")


def _table_lines(text: str) -> List[str]:
    """Pipe-table body lines (header and separator lines are not data rows; the header is counted once per table)."""
    return [l for l in text.splitlines() if l.strip().startswith("|") and not re.fullmatch(r"\s*\|[\s:\-|]+\|\s*", l)]


async def _one_page(ctx: ToolContext, pdf, pg: int, rot: int, focus: str) -> Tuple[str, str]:
    from ..ingest import VLM_PROMPT                   # lazy: ingest imports tools.docs
    cfg = settings().ingest
    try:
        img = await asyncio.to_thread(render_pdf_page_long_side, pdf, pg, cfg.vlm_long_side_px)
        if rot:
            img = (await asyncio.to_thread(prepare_image, img, MAX_IMAGE_PX, rot))[0]
    except Exception as e:
        return "", f"render failed: {type(e).__name__}: {e}"[:200]
    lead = f"This is page {pg} of {pdf.name}. "
    tail = f"\nWhat matters on this page: {focus.strip()}" if focus and focus.strip() else ""
    msgs = [{"role": "user", "content": image_content_parts([img], "image/jpeg")
             + [{"type": "text", "text": lead + VLM_PROMPT + tail}]}]
    txt, issue = "", ""
    for temp in cfg.vlm_temperatures:                 # olmOCR ladder: low temperature first, warmer on a bad reply
        try:
            r = await ctx.llm.chat(msgs, enable_thinking=False, max_tokens=cfg.vlm_page_max_tokens,
                                   reasoning_effort="low", temperature=temp)
        except Exception as e:
            issue = f"vision call failed: {type(e).__name__}: {e}"[:200]
            continue
        txt = r.content or ""
        if r.finish_reason not in ("stop", ""):
            issue = f"cut off ({r.finish_reason}) at {cfg.vlm_page_max_tokens} tokens"
        elif len(txt.strip()) < cfg.vlm_min_chars:
            issue = "empty"
        else:
            return txt, ""
    return txt, issue


@tool("transcribe_pages",
      "Transcribe pages of a scanned PDF one page per call: each page is read on its own by the vision model (thinking "
      "off) and written to /work/rows/<pdf name>/page_NNN.md (one folder per PDF; the result names the exact folder), "
      "tables as pipe tables with every row. Use it for a table or "
      "statement that runs over several scanned pages (bank statements, mark lists, registers) instead of reading the "
      "rows into your own reply or thinking. Then parse that folder's page_*.md files with one Python script, and check each "
      "page's first balance or serial number against the previous page's last one. It does not answer questions; "
      "for a question about a page, look at the page itself.",
      {"type": "object", "properties": {
          "path": {"type": "string", "description": "PDF path under /work"},
          "pages": {"type": "array", "items": {"type": "integer"},
                    "description": f"1-based page numbers, at most {MAX_PAGES_PER_CALL} per call (default: every page)"},
          "focus": {"type": "string", "description": "optional: what matters on these pages, e.g. the table's columns"}},
       "required": ["path"]})
async def transcribe_pages(ctx: ToolContext, path: str, pages: Optional[List[int]] = None, focus: str = "") -> str:
    if ctx.llm is None:
        return "[error] no vision model available"
    p, note = existing_path(ctx, path)
    if p is None:
        return note
    if p.suffix.lower() != ".pdf":
        return "[error] transcribe_pages reads PDF files; look at an image file with view_pages"
    n = await asyncio.to_thread(pdf_page_count, p)
    if n <= 0:
        return f"[error] could not read the page count of {p.name}"
    want = [int(x) for x in (pages or range(1, n + 1))]
    bad = [x for x in want if not 1 <= x <= n]
    if bad:
        return f"[error] page(s) {bad} do not exist: {p.name} has {n} pages (1-{n})"
    if len(want) > MAX_PAGES_PER_CALL:
        return (f"[error] {len(want)} pages asked for; at most {MAX_PAGES_PER_CALL} per call. Transcribe pages "
                f"{want[0]}-{want[MAX_PAGES_PER_CALL - 1]} first, then the rest")
    _, man = _doc_of(p)
    out_name = rows_dir(p, man)
    out_dir = ctx.sandbox.host_path(out_name)
    out_dir.mkdir(parents=True, exist_ok=True)
    sem = asyncio.Semaphore(max(1, settings().ingest.vlm_parallel))

    async def run(pg: int) -> Dict[str, Any]:
        async with sem:
            txt, issue = await _one_page(ctx, p, pg, await page_rotation(ctx, p, man, pg), focus)
        name = f"page_{pg:03d}.md"
        (out_dir / name).write_text(txt, encoding="utf-8")
        if ctx.events is not None:
            ctx.events.emit(ctx.session_id, "transcribe_progress", file=p.name, page=pg, issue=issue)
        rows = _table_lines(txt)
        return {"page": pg, "file": f"{out_name}/{name}", "rows": len(rows), "chars": len(txt), "issue": issue,
                "first": rows[1] if len(rows) > 1 else (rows[0] if rows else ""), "last": rows[-1] if rows else ""}

    res = await asyncio.gather(*(run(pg) for pg in want))
    lines = [f"[transcribe_pages] {len(res)} page(s) of {p.name}, one page per vision call (thinking off), written to "
             f"{out_name}/page_NNN.md (this folder holds only {p.name}):"]
    for r in sorted(res, key=lambda x: x["page"]):
        s = f"- {r['file']}: {r['rows']} table lines, {r['chars']} chars"
        if r["issue"]:
            s += f"  [NOT read cleanly: {r['issue']}; look at page {r['page']} with view_pages]"
        lines.append(s)
        if r["first"]:
            lines.append(f"    first row: {r['first'][:200]}")
        if r["last"] and r["last"] != r["first"]:
            lines.append(f"    last row:  {r['last'][:200]}")
    failed = [r["page"] for r in sorted(res, key=lambda x: x["page"]) if r["issue"]]
    scan_record(ctx.extra, str(p), "ocr", want)          # Z: the final-answer check knows which pages are OCR only
    scan_record(ctx.extra, str(p), "unclear", failed)
    if failed:
        # ARCNAVE-DESKTOP: a run with 15 of 38 pages cut off answered "I transcribed every page" (2026-11-01, E-waste)
        warn = (f"WARNING: {len(failed)} of {len(res)} pages were NOT read cleanly (pages {', '.join(map(str, failed))}); "
                "their rows are incomplete. Look at each of them with view_pages before you answer, or name them in "
                "your answer as pages you could not read. Do not say every page was read.")
        lines.insert(1, warn)
        lines.append(warn)
    lines.append("Each page was read on its own and can contain misread digits. Parse the pipe tables of these files "
                 "with one Python script (load the files; never paste rows into the script), and check that each page's "
                 "first balance or serial number follows the previous page's last one before you report totals.")
    return "\n".join(lines)
