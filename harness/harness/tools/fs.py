"""File tools: read / write / edit / grep / glob. All paths are workspace-relative or /work/...

Output discipline (Perplexity "keep context small"): read is capped; large
results tell the model to use offset/limit instead of dumping everything.

Claude Code tool behaviour re-implemented here (code.claude.com/docs/en/tools-reference):
- read: the whole file up to the token cap by default; over the cap, its first part with a PARTIAL view notice (that
  read does not count as reading the file); a whole file over 256 KB, or an offset/limit range over the cap, is an
  error naming a smaller range or grep; notices for an empty file and an offset past the end. PDFs and images go to
  read_media (page images in the agent's context) when ingest.scan_route is "image"; a PDF over 10 pages needs pages.
- write: refuses content with U+FFFD; replacing an existing file needs a read of the whole file.
- edit: a PARTIAL read does not count; a file changed on disk since the read is edited only on a unique match, and
  the result says the file has other changes.
- grep: output_mode files_with_matches (default) | content | count (with a total); case-sensitive unless -i;
  head_limit / offset paging ("No entries at this offset").
"""
from __future__ import annotations

import asyncio
import bisect
import codecs
import fnmatch
import hashlib
import inspect
import os
import re
import threading
import time
from pathlib import Path
from typing import Any, List, Optional

from ..config import settings
from ..llm import estimate_tokens
from ..gates import scan_injection
from .base import tool, ToolContext, existing_path, spill_root, tool_path

# binary formats read() cannot show; the error names the tool that can (Claude Code Read refuses them too)
BINARY = {".pdf", ".png", ".jpg", ".jpeg", ".webp", ".gif", ".xlsx", ".xls", ".docx", ".pptx", ".zip"}
MEDIA = {".pdf", ".png", ".jpg", ".jpeg", ".webp", ".gif"}
WHOLE_FILE_MAX_BYTES = 256 * 1024      # Claude Read: a whole file over 256 KB is refused
READ_MAX_LINES = 2000                  # lines per ranged read
PDF_WHOLE_MAX_PAGES = 10               # Claude Read: a PDF over 10 pages is read in ranges (`pages`)


def _p(ctx: ToolContext, path: str) -> Path:
    return tool_path(ctx, path)              # /spill: this chat's own folders only


def _spill_read_only(path: str, p: Path) -> str:
    """Error text when p is under the spill folder: saved tool outputs are read with read and grep, never changed."""
    try:
        if not Path(p).is_relative_to(spill_root()):
            return ""
    except Exception:
        return ""
    return (f"[error] {path} is under /spill, which holds saved tool outputs and is read-only: write and edit cannot "
            "change it. Save your own files under /work.")


def _git_protected(ctx: ToolContext, p: Path) -> str:
    """Error text when p is /work/.git or below. Claude Code's sandbox write allowlist denies .git/hooks and
    .git/config (2.1.149); the host runs git in this folder, so the whole .git folder is closed to write and edit
    (CC2-22-63, LOG-01c-057, LOG2E-W23-01)."""
    try:
        rel = p.resolve().relative_to(Path(ctx.sandbox.workdir).resolve())
    except ValueError:
        return ""
    if rel.parts and rel.parts[0].lower() == ".git":
        return (f"[error] /work/{rel.as_posix()} is under /work/.git, a protected path: git hooks and config there would "
                "run outside the sandbox. write and edit cannot change it; leave the .git folder alone.")
    return ""


def _sha(data: bytes) -> str:
    return hashlib.sha1(data).hexdigest()


def _known(ctx: ToolContext, p: Path, whole: bool = False) -> bool:
    """A file the model has read or written in this chat. write over / edit of any other existing file is refused
    until it reads it (Claude Code: Edit and Write need a prior Read), so `old` and overwrites match what is there.
    A read cut short by the token cap (PARTIAL view) does not count. whole=True (write): a read of only some lines
    (offset/limit) does not count either, because write replaces the whole file.
    files_touched (the run receipt) is not used here: bash adds every file name it finds in a command to it, and a name
    in a command is not a read. write and edit record their own files in files_read (_mark_read)."""
    k = str(p)
    if k not in ctx.extra.get("files_read", set()):
        return False
    return not whole or k not in ctx.extra.get("files_ranged", set())


def _mark_read(ctx: ToolContext, p: Path, data: Optional[bytes] = None, whole: bool = True) -> None:
    """Record a read (files_read is saved with the session state) and the file's mtime + hash at that moment."""
    k = str(p)
    reads = ctx.extra.setdefault("files_read", set())
    ranged = ctx.extra.setdefault("files_ranged", set())
    stamps = ctx.extra.setdefault("read_stamps", {})
    try:
        new = [p.stat().st_mtime_ns, _sha(data if data is not None else p.read_bytes())]
    except OSError:
        new = None
    if whole:
        ranged.discard(k)
    elif k not in reads or k in ranged or stamps.get(k) != new:      # a part of a file not seen whole as it is now
        ranged.add(k)
    reads.add(k)
    ctx.extra.setdefault("files_partial", set()).discard(k)
    if new is not None:
        stamps[k] = new


# Claude Code Edit/Write (tools-reference "Edit tool behavior"): viewing a file with one of these commands, on one file
# with no pipes or redirects, counts as reading it, as long as the command printed some of the file's text
_WHOLE_VIEW = ("cat", "nl", "bat", "batcat")
_PART_VIEW = ("head", "tail")
_GREP_LIKE = ("grep", "egrep", "fgrep", "rg")


def _bash_view_target(cmd: str):
    """(file word, whole) when cmd only views one file the Claude Code way, else None:
    cat|nl|bat|batcat [-flags] FILE; head|tail [-flags] FILE; sed -n 'X,Yp' FILE; grep|egrep|fgrep|rg [-flags] PATTERN FILE.
    Pipes, redirects, chains, substitutions or a second file make it something else."""
    import shlex
    if not cmd or re.search(r"[|<>;&`$\n]", cmd):
        return None
    try:
        words = shlex.split(cmd)
    except ValueError:
        return None
    if not words:
        return None
    prog, rest = words[0], words[1:]
    if prog == "sed":
        if len(rest) == 3 and rest[0] == "-n" and re.fullmatch(r"\d+(,\d+)?p", rest[1]):
            return rest[2], False
        return None
    if prog in ("head", "tail"):         # head -n 40 FILE: a flag may take a number
        args = [w for i, w in enumerate(rest) if not w.startswith("-")
                and not (i and rest[i - 1] in ("-n", "-c") and w.isdigit())]
    else:
        args = [w for w in rest if not w.startswith("-")]
    if prog in _WHOLE_VIEW:
        flags = [w for w in rest if w.startswith("-")]
        return (args[0], not flags) if len(args) == 1 else None
    if prog in _PART_VIEW:
        return (args[0], False) if len(args) == 1 else None
    if prog in _GREP_LIKE:
        return (args[1], False) if len(args) == 2 else None
    return None


def mark_bash_view(ctx: ToolContext, cmd: str, truncated: bool = False, shown_chars: Optional[int] = None) -> None:
    """cat / nl / bat show the whole file (a whole read, unless the output was cut or a flag changed it); head, tail,
    sed -n and grep show part of it (a ranged read: enough for edit, not for write, which replaces the whole file).
    Called only after a command that exited 0 and printed something, so a grep that matched nothing does not count."""
    t = _bash_view_target(cmd)
    if t is None:
        return
    target, whole = t
    try:
        p = _p(ctx, target)
    except Exception:
        return
    if not p.is_file():
        return
    try:
        data = p.read_bytes()
    except OSError:
        return
    if whole and shown_chars is not None and shown_chars < len(_decode(data)[0].rstrip()):
        whole = False                                  # the output was cut before the end of the file
    _mark_read(ctx, p, data, whole=whole and not truncated)


def _mark_partial(ctx: ToolContext, p: Path) -> None:
    if str(p) not in ctx.extra.get("files_read", set()):
        ctx.extra.setdefault("files_partial", set()).add(str(p))


def _decode(data: bytes):
    """(text, encoding name or ""): UTF-8 with a BOM and UTF-16 LE/BE with a BOM are decoded properly (Claude Code Read
    decodes UTF-16LE with BOM; Excel "Unicode text" exports are UTF-16LE). Anything else: UTF-8, bad bytes replaced."""
    if data.startswith(codecs.BOM_UTF8):
        return data.decode("utf-8-sig", errors="replace"), "UTF-8"
    if data.startswith((codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE)):
        le = data.startswith(codecs.BOM_UTF16_LE)
        return data.decode("utf-16", errors="replace"), "UTF-16 " + ("LE" if le else "BE")
    return data.decode("utf-8", errors="replace"), ""


def _bom_of(p: Path) -> bytes:
    """The byte order mark an existing file starts with (b"" when none, or when it cannot be read)."""
    try:
        with open(p, "rb") as f:
            start = f.read(3)
    except OSError:
        return b""
    for bom in (codecs.BOM_UTF8, codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE):
        if start.startswith(bom):
            return bom
    return b""


def _encode_like(text: str, bom: bytes):
    """(bytes, encoding name or ""): text in the encoding the replaced file had, so a UTF-16 or UTF-8-with-BOM file
    (an Excel "Unicode text" export) stays readable by the program that made it. No mark: plain UTF-8."""
    if not bom:
        return text.encode("utf-8"), ""
    text = text[1:] if text.startswith("\ufeff") else text
    if bom == codecs.BOM_UTF8:
        return bom + text.encode("utf-8"), "UTF-8 with byte order mark"
    le = bom == codecs.BOM_UTF16_LE
    return bom + text.encode("utf-16-le" if le else "utf-16-be"), "UTF-16 " + ("LE" if le else "BE")


def _numbered(lines: List[str], start: int) -> str:
    return "\n".join(f"{i + start:6d}| {l}" for i, l in enumerate(lines))


def _fit(lines: List[str], cap: int) -> int:
    """How many of these lines fit under cap tokens (line-number prefix included)."""
    acc = n = 0
    for l in lines:
        acc += estimate_tokens(l) + 2
        if acc > cap:
            break
        n += 1
    return n


def _image_route() -> bool:
    return getattr(settings().ingest, "scan_route", "transcribe") == "image"


def _parse_pages(pages: Any) -> Optional[List[int]]:
    """'3', '1-5', '1,3,5-7', 4 or [1, 3] -> sorted unique 1-based page numbers; None when not given."""
    if pages is None or pages == "" or pages == []:
        return None
    # ARCNAVE-DESKTOP 2026-11-04: "[1, 2, 3, 4]" as a string (the list form our own error text suggests) failed on "[1"
    items = pages if isinstance(pages, (list, tuple)) else str(pages).strip().strip("[]").split(",")
    out: List[int] = []
    for it in items:
        s = str(it).strip()
        if not s:
            continue
        if "-" in s:
            a, b = (x.strip() for x in s.split("-", 1))
            lo, hi = int(a), int(b)
            if lo > hi:
                raise ValueError(f"range {s} runs backwards")
            out.extend(range(lo, hi + 1))
        else:
            out.append(int(s))
    if any(x < 1 for x in out):
        raise ValueError("page numbers start at 1")
    return sorted(set(out)) or None


def _sandbox_name(ctx: ToolContext, p: Path, path: str) -> str:
    try:
        return "/work/" + p.resolve().relative_to(Path(ctx.sandbox.workdir).resolve()).as_posix()
    except Exception:
        return path


async def _read_media(ctx: ToolContext, p: Path, path: str, pages: Any) -> Optional[str]:
    """PDF / image through docs.read_media (page images attached to the agent's context). None: not available."""
    try:
        from .docs import read_media
    except ImportError:
        return None
    pl = None
    if p.suffix.lower() == ".pdf":
        from .docs import pdf_page_count
        mx = int(getattr(settings().ingest, "agent_image_max_pages", 20) or 20)
        try:
            pl = _parse_pages(pages)
        except ValueError as e:
            return f"[error] bad pages {pages!r}: {e}. Use a range such as '1-5', or a list such as [1, 3]."
        n = pdf_page_count(p)
        if pl is None and n > PDF_WHOLE_MAX_PAGES:
            return (f"[error] {path} has {n} pages. A PDF over {PDF_WHOLE_MAX_PAGES} pages is read in ranges: pass "
                    f"pages, e.g. pages='1-5' (at most {mx} pages per call). Its page text, when ingested, is in "
                    "/work/docs/<id>/pages/NNN.md (grep it to find the pages you need).")
        if pl is not None:
            if n and pl[-1] > n:
                return f"[error] {path} has {n} pages; pages {', '.join(str(x) for x in pl if x > n)} do not exist."
            if len(pl) > mx:
                return f"[error] {len(pl)} pages asked; at most {mx} pages per call. Split the range into several reads."
    out = read_media(ctx, _sandbox_name(ctx, p, path), pages=pl, region=None, zoom=1.0)
    if inspect.isawaitable(out):
        out = await out
    return out if isinstance(out, str) else str(out)


_READ_DESC = ("Read a text file in the workspace (or list a folder) and get numbered lines like '    12| text'. "
              "Use it for code, notes, CSV/JSON and the page text of uploaded documents (/work/docs/<id>/pages/NNN.md). "
              "Without offset and limit it shows the whole file up to the read limit (about {cap} tokens); a longer "
              "file shows only its start with a PARTIAL view notice, and that view does not count as reading the file "
              "for edit or write. A whole file over 256 KB, or an offset/limit range over the read limit, is refused: "
              "read a smaller range or grep for the lines you need. A Jupyter notebook (.ipynb) is shown as its cells "
              "with their outputs. {media}If the name is slightly misspelled and "
              "exactly one close name exists, that file is opened with a note.")
_MEDIA_TEXT = ("It shows text only: for PDF or image pages use view_pages, for xlsx/docx/pptx use python in bash or the "
               "matching skill. ")
_MEDIA_IMAGE = ("A PDF or an image (png, jpg, gif, webp) is shown to you as page images: a PDF of up to 10 pages "
                "whole, a longer one only with pages (e.g. '1-5', at most {mx} pages per call). For xlsx/docx/pptx use "
                "python in bash or the matching skill. ")
_READ_PARAMS = {"type": "object", "properties": {
    "path": {"type": "string", "description": "file or folder path, e.g. /work/report.md"},
    "offset": {"type": "integer", "description": "1-based first line to show (leave out to read the whole file)"},
    "limit": {"type": "integer", "description": "number of lines to show from offset (max 2000)"}},
    "required": ["path"]}


def _read_schema():
    cap = settings().budget.read_tool_max_tokens
    if not _image_route():
        return {"description": _READ_DESC.format(cap=cap, media=_MEDIA_TEXT), "parameters": _READ_PARAMS}
    mx = int(getattr(settings().ingest, "agent_image_max_pages", 20) or 20)
    params = {"type": "object", "properties": dict(_READ_PARAMS["properties"], pages={
        "type": "string", "description": f"PDF only: pages to show, e.g. '3', '1-5' or '1,4,7' (at most {mx})"}),
        "required": ["path"]}
    return {"description": _READ_DESC.format(cap=cap, media=_MEDIA_IMAGE.format(mx=mx)), "parameters": params}


def _notebook_text(text: str) -> Optional[str]:
    """A Jupyter notebook as its cells with their outputs (Claude Code Read: ".ipynb files return all cells with their
    outputs, including code, markdown, and visualizations"); None when it is not valid notebook JSON."""
    import json
    try:
        cells = json.loads(text).get("cells")
    except Exception:
        return None
    if not isinstance(cells, list):
        return None
    j = lambda v: "".join(v) if isinstance(v, list) else str(v or "")
    out = []
    for i, c in enumerate(cells, 1):
        if not isinstance(c, dict):
            continue
        kind = c.get("cell_type", "code")
        out.append(f"<cell {i} type={kind}" + (f" id={c['id']}" if c.get("id") else "") + ">")
        out.append(j(c.get("source")).rstrip())
        for o in c.get("outputs") or []:
            if not isinstance(o, dict):
                continue
            if o.get("output_type") == "stream":
                out.append(f"[output {o.get('name', 'stdout')}]\n" + j(o.get("text")).rstrip())
            elif o.get("output_type") == "error":
                out.append(f"[error output] {o.get('ename', '')}: {o.get('evalue', '')}")
            else:
                d = o.get("data") or {}
                if "text/plain" in d:
                    out.append("[output]\n" + j(d["text/plain"]).rstrip())
                kinds = [k for k in d if k.startswith("image/")]
                if kinds:
                    out.append(f"[{kinds[0]} output not shown; save it to a file with python and read that file]")
        out.append(f"</cell {i}>")
    return "\n".join(out) if out else "(notebook with no cells)"


@tool("read", _READ_DESC.format(cap=8000, media=_MEDIA_TEXT), _READ_PARAMS, read_only=True, schema_fn=_read_schema)
async def read(ctx: ToolContext, path: str, offset: Optional[int] = None, limit: Optional[int] = None,
               pages: Any = None) -> str:
    p, note = existing_path(ctx, path)
    if p is None:
        return note
    if p.is_dir():
        items = sorted(os.listdir(p))[:300]
        return note + ("\n".join(items) or "(empty dir)")
    ext = p.suffix.lower()
    if ext in BINARY:
        if ext in MEDIA and _image_route():
            out = await _read_media(ctx, p, path, pages)
            if out is not None:
                return note + out
        how = "view_pages(path, pages=[...])" if ext in MEDIA \
            else "python in bash (openpyxl / python-docx / zipfile) or the matching skill"
        return f"[error] {path} is a binary {ext} file and read shows text only. Use {how}."
    try:
        data = p.read_bytes()
    except Exception as e:
        return f"[error] cannot read {path}: {e}"
    ranged = (offset is not None and int(offset or 1) > 1) or (limit is not None and int(limit or 0) > 0)
    if not ranged and len(data) > WHOLE_FILE_MAX_BYTES:
        nl = data.count(b"\n") + 1
        return (f"{note}[error] {path} is {len(data) // 1024} KB ({nl} lines), over the 256 KB limit "
                "for reading a whole file. Read a part with offset and limit (e.g. offset=1, limit=200), or grep for "
                "the lines you need.")
    text, enc = _decode(data)
    if enc:
        note += f"[note] {path} is {enc} text (byte order mark); shown decoded.\n"
    if not text:
        _mark_read(ctx, p, data)
        return f"{note}[{path} exists but its contents are empty (0 lines)]"
    if ext == ".ipynb" and not ranged:
        nb = _notebook_text(text)
        if nb is not None:
            tok = estimate_tokens(nb)
            if tok > settings().budget.read_tool_max_tokens:
                return (f"{note}[error] the cells of {path} come to about {tok} tokens, over the read limit. Read part "
                        "of it with offset and limit (raw JSON), or print a slice of cells with python in bash.")
            _mark_read(ctx, p, data)
            return note + nb
    lines = text.splitlines()
    total = len(lines)
    cap = settings().budget.read_tool_max_tokens
    start = max(1, int(offset or 1))
    if start > total:
        return f"{note}[offset {start} is past the end of {path}: the file has {total} lines]"
    if ranged:
        n = max(1, min(int(limit or READ_MAX_LINES), READ_MAX_LINES))
        chunk = lines[start - 1: start - 1 + n]
        body = _numbered(chunk, start)
        tok = estimate_tokens(body)
        if tok > cap:
            fit = _fit(chunk, cap)
            how = (f"about {fit} lines from offset={start} fit" if fit else
                   f"line {start} alone is over it; look at part of it with grep or python in bash")
            return (f"{note}[error] lines {start}-{start + len(chunk) - 1} of {path} come to about {tok} tokens, over "
                    f"the read limit of about {cap} tokens. Read a smaller range ({how}), or grep for the lines you "
                    "need.")
        last = start + len(chunk) - 1
        _mark_read(ctx, p, data, whole=(start == 1 and last >= total))
        if start == 1 and last >= total:
            footer = f"\n[lines 1-{total} of {total}]"
        else:
            footer = (f"\n[lines {start}-{last} of {total} - PARTIAL view"
                      + (f"; continue with offset={last + 1}, limit={n}]" if last < total else "]"))
    else:
        body = _numbered(lines, 1)
        if estimate_tokens(body) <= cap:
            _mark_read(ctx, p, data)
            footer = f"\n[lines 1-{total} of {total}]"
        else:
            k = _fit(lines, cap)
            if k == 0:
                return (f"{note}[error] line 1 of {path} alone is over the read limit of about {cap} tokens; look at "
                        "part of it with grep or python in bash.")
            body = _numbered(lines[:k], 1)
            _mark_partial(ctx, p)
            footer = (f"\n[lines 1-{k} of {total} - PARTIAL view: the file is over the read limit of about {cap} "
                      f"tokens, so this is only its start and it does not count as reading the file for edit or "
                      f"write. Read on with offset={k + 1}, limit={k}, or grep for specific content]")
    # untrusted content is scanned for instruction-like text. 2026-11-07 (audit F12): every file the model reads is
    # data it did not write itself (Claude: file contents are data, never instructions; the user's own folder on the
    # desktop holds downloaded and shared files), so the scan runs on every read, not only under /docs, /downloads
    # and /uploads. It only prepends a warning line; nothing is removed.
    r = scan_injection(body, source=path)
    if r.blocked:
        body = r.redacted
    return note + body + footer


@tool("write", "Create a new file, or replace a whole file, in the workspace with the given UTF-8 text. Use it for "
      "reports, scripts and data you generate. To change part of an existing file use edit, so the rest stays "
      "intact. Replacing an existing file is refused unless you have read the whole file (or written it) in this "
      "chat (showing all of it with cat in bash counts), so you do not overwrite work you have not seen. Text "
      "containing the replacement character U+FFFD is refused. Office files (docx, xlsx, pptx, pdf) are binary: "
      "write a script that builds them and run it with bash, as the matching skill (docx, xlsx, pptx, pdf) "
      "describes.",
      {"type": "object", "properties": {"path": {"type": "string", "description": "file path under /work"},
                                        "content": {"type": "string", "description": "the complete new file text"}},
       "required": ["path", "content"]})
async def write(ctx: ToolContext, path: str, content: str) -> str:
    if "�" in content:
        return (f"[error] the content for {path} contains U+FFFD, the replacement character read shows for bytes it "
                "could not decode, so writing it would save garbled text. Rebuild the text from its source instead "
                "(for example python in bash, opening the file with its real encoding), or remove those characters.")
    p = ctx.sandbox.host_path(path)
    if _spill_read_only(path, p):
        return _spill_read_only(path, p)
    if _git_protected(ctx, p):
        return _git_protected(ctx, p)
    if p.is_file() and not _known(ctx, p, whole=True):
        k = str(p)
        if k in ctx.extra.get("files_read", set()) or k in ctx.extra.get("files_partial", set()):
            return (f"[error] you have read only part of {path} (PARTIAL view), and write replaces the whole file. "
                    "Read the whole file first, or use edit to change the part you read.")
        return (f"[error] {path} already exists and you have not read it in this chat. Read it first, then write the "
                "whole new content (or use edit for a partial change).")
    if settings().fixes.patch_in_place and p.is_file() and str(p) in ctx.extra.get("written_this_run", set()):
        return (f"[error] {path} was already written in this task, so it is not written whole again. Test it first "
                "(check_page for a page, run it with bash for a script), then fix what fails with edit, one change "
                "at a time. A full rewrite happens only when the user asks for one in a new message.")
    existed = p.exists()
    p.parent.mkdir(parents=True, exist_ok=True)
    data, enc = _encode_like(content, _bom_of(p) if existed else b"")
    p.write_bytes(data)                              # bytes as given: no newline translation on any OS
    ctx.extra.setdefault("files_touched", set()).add(str(path))
    ctx.extra.setdefault("written_this_run", set()).add(str(p))
    _mark_read(ctx, p, data)
    return (f"{'replaced' if existed else 'created'} {path} ({len(content)} chars"
            + (f"; kept the file's {enc} encoding" if enc else "") + ")")


@tool("edit", "Replace an exact piece of text in an existing workspace file. `old` must match the file exactly "
      "(spaces, tabs and line breaks count) and must appear once; add a few surrounding lines to make it unique, "
      "or set replace_all=true to change every occurrence (for example a renamed variable). Read the file in this "
      "chat before editing it (a read cut short with a PARTIAL view notice does not count; reading the lines with "
      "offset and limit does, and so does showing it with cat, head, tail, sed -n or grep on that one file in "
      "bash, with no pipe), and copy `old` from that read without the line-number prefix. If the file changed "
      "since your read, the edit is made only when `old` matches exactly once. Use write instead to create a file "
      "or replace all of it.",
      {"type": "object", "properties": {"path": {"type": "string", "description": "file path under /work"},
                                        "old": {"type": "string", "description": "exact current text to replace"},
                                        "new": {"type": "string", "description": "replacement text"},
                                        "replace_all": {"type": "boolean", "description": "replace every occurrence", "default": False}},
       "required": ["path", "old", "new"]})
async def edit(ctx: ToolContext, path: str, old: str, new: str, replace_all: bool = False) -> str:
    p = ctx.sandbox.host_path(path)
    if _spill_read_only(path, p):
        return _spill_read_only(path, p)
    if _git_protected(ctx, p):
        return _git_protected(ctx, p)
    if not p.is_file():
        return f"[error] not found: {path}. Use write to create a new file."
    if old == "":
        return ("[error] old is empty, so there is no text to find. Give the exact text to replace (copy it from a "
                "read of the file); to replace the whole file use write.")
    if not _known(ctx, p):
        if str(p) in ctx.extra.get("files_partial", set()):
            return (f"[error] your read of {path} was cut short at the read limit (PARTIAL view), so it does not count "
                    "as reading it. Read the lines you will change with offset and limit, then edit.")
        return f"[error] read {path} before editing it, so `old` matches the current text exactly."
    raw = p.read_bytes()
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError:
        return f"[error] {path} is not UTF-8 text; edit works on text files only (use python in bash for this file)."
    if old == new:
        return "[error] old and new are the same; nothing to change."
    stamp = ctx.extra.get("read_stamps", {}).get(str(p))
    changed = bool(stamp) and stamp[1] != _sha(raw)                  # changed on disk since the last read / write
    # read shows lines without their line ends, so `old` copied from it has \n where a Windows file has \r\n
    crlf = "\r\n" in text
    old_crlf = crlf and "\n" in old and "\r" not in old and old not in text
    if old_crlf:
        old = old.replace("\n", "\r\n")
    if old_crlf or (crlf and text.count("\n") == text.count("\r\n")):   # new text takes the file's line ends too
        new = re.sub(r"(?<!\r)\n", "\r\n", new)
        if old == new:
            return "[error] old and new are the same; nothing to change."
    n = text.count(old)
    if n == 0:
        return (f"[error] old text not found in {path}. "
                + ("The file has changed since you read it: read it again, then copy `old` from that read."
                   if changed else
                   "Read the lines again and copy them exactly (spaces, tabs and line breaks count; leave out the "
                   "'    12| ' line-number prefix)."))
    if n > 1 and (changed or not replace_all):
        at, i = [], text.find(old)
        while i >= 0 and len(at) < 10:
            at.append(text.count("\n", 0, i) + 1)
            i = text.find(old, i + 1)
        if changed:
            return (f"[error] {path} has changed since you read it and old text matches {n} places (lines "
                    f"{', '.join(map(str, at))}). Read it again before editing.")
        return (f"[error] old text matches {n} places in {path} (lines {', '.join(map(str, at))}). Add surrounding "
                "lines to make it unique, or set replace_all=true to change every one.")
    out = text.replace(old, new) if replace_all else text.replace(old, new, 1)
    data = out.encode("utf-8")
    p.write_bytes(data)                              # keeps the file's own line endings (CRLF stays CRLF)
    ctx.extra.setdefault("files_touched", set()).add(str(path))
    if stamp:                                        # this edit is known; other changes stay flagged in this result only
        ctx.extra["read_stamps"][str(p)] = [p.stat().st_mtime_ns, _sha(data)]
    msg = f"edited {path} ({n if replace_all else 1} replacement{'s' if replace_all and n > 1 else ''})"
    if changed:
        msg += (". Note: the file has other changes since your last read (made outside this edit); re-read it before "
                "edits that depend on the surrounding content.")
    return msg


GREP_MAX = 100
GREP_MODES = ("files_with_matches", "content", "count")


def _contain_root(ctx: ToolContext, root: Path) -> Path:
    """The folder a search under root may read from: the workspace, the spill folder for /spill paths, or the skill
    copies for a skill's own files. 2026-11-06 (audit 05, docs/24 F1): on the desktop the skill copies live outside the
    user's folder (sandbox.skills_root), which read already allows, but grep refused them, so the tamil-terms glossary
    lookup always came back empty; a skill's bundled files are meant to be read by the agent (Agent Skills docs,
    progressive disclosure: references are loaded when needed)."""
    try:
        rel = root.relative_to(spill_root())
        if rel.parts:                                # one chat's spill folder (root itself passed tool_path)
            return spill_root() / rel.parts[0]
    except Exception:
        pass
    try:
        skills = Path(ctx.sandbox.skills_root()).resolve()
        if root.resolve().is_relative_to(skills):
            return skills
    except Exception:
        pass
    return Path(ctx.sandbox.workdir).resolve()


def _inside(fp: Path, contain: Path) -> bool:
    try:
        return fp.resolve().is_relative_to(contain)
    except (OSError, RuntimeError):
        return False


# Claude Code Grep `type` (ripgrep file types, CC1 tools-reference "Grep tool behavior"): the common ones, by extension
GREP_TYPES = {
    "py": (".py", ".pyi"), "js": (".js", ".mjs", ".cjs", ".jsx"), "ts": (".ts", ".tsx", ".mts", ".cts"),
    "html": (".html", ".htm"), "css": (".css", ".scss"), "json": (".json", ".jsonl"), "md": (".md", ".markdown"),
    "markdown": (".md", ".markdown"), "txt": (".txt",), "csv": (".csv", ".tsv"), "yaml": (".yaml", ".yml"),
    "xml": (".xml",), "sh": (".sh", ".bash"), "java": (".java",), "c": (".c", ".h"),
    "cpp": (".cpp", ".cc", ".cxx", ".hpp", ".hh", ".h"), "go": (".go",), "rust": (".rs",), "tex": (".tex",),
    "sql": (".sql",), "ps": (".ps1", ".psm1"), "toml": (".toml",), "kotlin": (".kt", ".kts"), "dart": (".dart",),
}


def _brace_expand(pattern: str) -> List[str]:
    """`*.{json,yaml}` -> ['*.json', '*.yaml'] (glob braces, as in Claude Code's Glob and ripgrep globs)."""
    m = re.search(r"\{([^{}]*)\}", pattern)
    if not m:
        return [pattern]
    return [x for part in m.group(1).split(",")
            for x in _brace_expand(pattern[:m.start()] + part + pattern[m.end():])]


def _glob_matcher(glob: str):
    """A file filter for grep's glob: a pattern with a '/' (e.g. 'src/**/*.ts', '**/*.md') matches the path relative to
    the searched folder; one without matches the file name (e.g. '*.md'). Braces expand."""
    from ..skills import _glob_re
    pats = _brace_expand(glob or "*")
    rxs = [_glob_re(p) for p in pats if "/" in p]
    names = [p for p in pats if "/" not in p]
    return lambda rel, fn: any(fnmatch.fnmatch(fn, p) for p in names) or any(r.match(rel) for r in rxs)


def _grep_files(root: Path, glob: str, single: bool, base: str, contain: Optional[Path] = None,
                skipped: Optional[list] = None, exts: Optional[tuple] = None):
    """Files to search. With contain, a file whose resolved path (symlinks followed) is outside it is skipped and
    counted in skipped: grep runs on the host, so a symlink made in bash must not expose a host file (Claude Code applies
    its read limits to files reached through symlinks, LOG-01-B187)."""
    if single:
        if contain is not None and not _inside(root, contain):
            if skipped is not None:
                skipped.append(base)
            return
        yield root, base
        return
    match = _glob_matcher(glob)
    for dp, dns, fns in os.walk(root):
        dns[:] = sorted(d for d in dns if not d.startswith("."))
        for fn in sorted(fns):
            if exts and not fn.lower().endswith(exts):
                continue
            rel = (Path(dp) / fn).relative_to(root).as_posix()
            if match(rel, fn):
                fp = Path(dp) / fn
                if contain is not None and not _inside(fp, contain):
                    if skipped is not None:
                        skipped.append(base + "/" + fp.relative_to(root).as_posix())
                    continue
                yield fp, base + "/" + fp.relative_to(root).as_posix()


def _skip_note(skipped: list, what: str = "file") -> str:
    if not skipped:
        return ""
    return (f"\n[skipped {len(skipped)} {what}{'s' if len(skipped) != 1 else ''}: outside the folders a search may read "
            "(the workspace, /spill and the skill files)]")


_NESTED_REPEAT = re.compile(r"\((?:[^()\\]|\\.)*(?:[+*]|\{\d+,\d*\})(?:[^()\\]|\\.)*\)(?:[+*]|\{\d+,\d*\})")
GREP_TIMEOUT_S = 20.0       # one grep call; the result so far is returned with a note when it passes
GREP_LINE_MAX = 10_000       # a longer line (minified JSON) is searched in pieces of this size
GREP_PIECE_OVERLAP = 200


def _line_hit(rx, line: str) -> bool:
    """rx.search on one line; a line over GREP_LINE_MAX is searched in overlapping pieces, which bounds the time one
    search can take on a long line (a running re search cannot be interrupted). pos/endpos keep ^ and look-behind
    working on the real line."""
    if len(line) <= GREP_LINE_MAX:
        return rx.search(line) is not None
    for a in range(0, len(line), GREP_LINE_MAX - GREP_PIECE_OVERLAP):
        if rx.search(line, a, min(len(line), a + GREP_LINE_MAX)):
            return True
    return False


MULTILINE_MAX_BYTES = 5_000_000     # multiline searches the whole file at once; bigger files are skipped and counted


def _grep_scan(root: Path, glob: str, single: bool, base: str, contain: Path, skipped: list, rx, mode: str,
               before: int, after: int, need: Optional[int], deadline: float, stop: threading.Event,
               exts: Optional[tuple] = None, multiline: bool = False) -> dict:
    """The search itself, run in a worker thread. It ends early, with what it has, when the deadline passes or stop is
    set; both are checked before each file, every 200 lines and at each long line."""
    entries: List[str] = []
    res = {"entries": entries, "total": 0, "nfiles": 0, "searched": 0, "long_lines": 0, "timed_out": False,
           "too_big": 0}

    def over() -> bool:
        if stop.is_set() or time.monotonic() > deadline:
            res["timed_out"] = True
        return res["timed_out"]

    for fp, shown in _grep_files(root, glob, single, base, contain, skipped, exts):
        if over():
            break
        try:
            size = fp.stat().st_size
            if size > 20_000_000:
                continue
            if multiline and size > MULTILINE_MAX_BYTES:
                res["too_big"] += 1
                continue
            lines = _decode(fp.read_bytes())[0].splitlines()     # as read shows the file (byte order marks handled)
        except Exception:
            continue
        hits = []
        if multiline:
            # Claude Code Grep `multiline: true`: a match may span lines; it is reported at the line where it starts
            text = "\n".join(lines)
            starts = [0]
            for i, line in enumerate(lines[:-1]):
                starts.append(starts[-1] + len(line) + 1)
            seen = set()
            for m in rx.finditer(text):
                seen.add(bisect.bisect_right(starts, m.start()) - 1)
                if over():
                    break
            hits = sorted(seen)
        for i, line in enumerate(lines if not multiline else []):
            if i % 200 == 199 and over():
                break
            if len(line) > GREP_LINE_MAX:
                res["long_lines"] += 1
                if over():
                    break
            if _line_hit(rx, line):
                hits.append(i)
        if not res["timed_out"]:
            res["searched"] += 1
        if hits:
            res["nfiles"] += 1
            res["total"] += len(hits)
            if mode == "files_with_matches":
                entries.append(shown)
            elif mode == "count":
                entries.append(f"{shown}:{len(hits)}")
            elif not (before or after):
                entries.extend(f"{shown}:{i + 1}:{lines[i].rstrip()[:300]}" for i in hits)
            else:                                    # ripgrep style: ':' on matches, '-' on context, '--' between groups
                hit, last = set(hits), -2
                for i in hits:
                    lo, hi = max(0, i - before), min(len(lines) - 1, i + after)
                    if entries and lo > last + 1:
                        entries.append("--")
                    for j in range(max(lo, last + 1), hi + 1):
                        sep = ":" if j in hit else "-"
                        entries.append(f"{shown}{sep}{j + 1}{sep}{lines[j].rstrip()[:300]}")
                    last = max(last, hi)
        if res["timed_out"] or (need is not None and len(entries) >= need):
            break
    return res


@tool("grep", "Search file contents with a regular expression (Python syntax, close to ripgrep's: escape special "
      "characters, e.g. interface\\{\\} to find interface{}) under a folder or in one file. "
      "output_mode: 'files_with_matches' (the default) lists the files that match; 'content' gives path:line:text "
      "for each matching line (-A / -B / -C add lines of context after / before / around); 'count' gives the "
      "matches per file and a total. Case-sensitive unless -i is true. A pattern matches within one line unless "
      "multiline is true, which lets it span lines (. then matches newlines too). At most head_limit entries "
      "(default 100) starting at offset (default 0); the result says when more exist and the offset to continue. Use "
      "it to find where a term, number or name appears before reading, for example in /work/docs/<id>/pages to find "
      "the page that holds a table. Narrow the search with glob (e.g. '*.md', '**/*.{csv,json}', 'docs/*/pages/*.md'), "
      "type (e.g. 'py', 'md', 'csv') or a sub-folder. Hidden folders are skipped; to search a file in one, pass its "
      "path. To find files by name use glob instead.",
      {"type": "object", "properties": {
          "pattern": {"type": "string", "description": "Python regular expression"},
          "path": {"type": "string", "description": "folder (or file) to search", "default": "/work"},
          "glob": {"type": "string", "description": "file filter: a name pattern (*.md) or, with a '/', a path pattern "
                                                    "relative to path (src/**/*.py); braces {a,b} work", "default": "*"},
          "type": {"type": "string", "description": "file type to search, e.g. py, js, ts, md, csv, json, html, txt",
                   "enum": sorted(GREP_TYPES)},
          "multiline": {"type": "boolean", "description": "let the pattern match across lines", "default": False},
          "output_mode": {"type": "string", "enum": list(GREP_MODES), "default": "files_with_matches"},
          "-i": {"type": "boolean", "description": "case-insensitive search", "default": False},
          "-A": {"type": "integer", "description": "content mode: lines to show after each match"},
          "-B": {"type": "integer", "description": "content mode: lines to show before each match"},
          "-C": {"type": "integer", "description": "content mode: lines to show before and after each match"},
          "head_limit": {"type": "integer", "description": "entries to return (default 100; 0 = all)"},
          "offset": {"type": "integer", "description": "entries to skip first (default 0)"}},
       "required": ["pattern"]}, read_only=True)
async def grep(ctx: ToolContext, pattern: str, path: str = "/work", glob: str = "*",
               output_mode: str = "files_with_matches", head_limit: Optional[int] = None, offset: int = 0,
               **flags) -> str:
    root = _p(ctx, path)
    if not root.exists():
        found, note = existing_path(ctx, path)
        if found is None:
            return note
        root = found
    mode = str(output_mode or "files_with_matches").strip().lower()
    mode = {"files": "files_with_matches", "file": "files_with_matches", "lines": "content"}.get(mode, mode)
    if mode not in GREP_MODES:
        return f"[error] output_mode must be one of {', '.join(GREP_MODES)}, not {output_mode!r}."
    ci = bool(flags.get("-i") or flags.get("i") or flags.get("ignore_case") or flags.get("case_insensitive"))
    multiline = bool(flags.get("multiline"))
    ftype = str(flags.get("type") or "").strip().lower()
    if ftype and ftype not in GREP_TYPES:
        return f"[error] unknown type {ftype!r}; use one of {', '.join(sorted(GREP_TYPES))}, or a glob such as '*.ext'."
    exts = GREP_TYPES.get(ftype) if ftype else None
    try:
        rx = re.compile(pattern, (re.IGNORECASE if ci else 0) | (re.MULTILINE | re.DOTALL if multiline else 0))
    except re.error as e:
        return f"[error] bad regex {pattern!r}: {e}. Escape special characters such as ( ) [ ] . + with a backslash."
    # A repeated group that itself contains a repeat, such as (a+)+ or (.*)*, can take exponential time on one
    # line, and Python's re holds the interpreter lock for the whole search, so the scan thread's deadline cannot
    # stop it: measured, (a+)+$ on 25 characters stalled every chat for 3 s. Such a pattern is refused before it runs.
    if _NESTED_REPEAT.search(pattern):
        return (f"[error] regex {pattern!r} repeats a group that already contains a repeat (like (a+)+ or (.*)*), "
                "which can take very long on some lines. Rewrite it without the outer repeat, for example a+ instead "
                "of (a+)+, or search for a fixed part of the text and narrow down with a second grep.")
    try:
        c = int(flags.get("-C") or flags.get("context") or 0)
        after = max(0, int(flags.get("-A") or c))
        before = max(0, int(flags.get("-B") or c))
        lim = GREP_MAX if head_limit is None else int(head_limit)
        off = max(0, int(offset or 0))
    except (TypeError, ValueError) as e:
        return f"[error] bad number for grep: {e}"
    need = None if mode == "count" or lim <= 0 else off + lim + 1       # stop scanning once paging is decided
    single = root.is_file()
    base = (path if path.startswith("/") else "/work/" + path).rstrip("/")
    skipped: List[str] = []
    stop = threading.Event()
    try:
        # the walk, the file reads and the regex run in a worker thread, so the server keeps answering (Stop included)
        res = await asyncio.to_thread(_grep_scan, root, glob, single, base, _contain_root(ctx, root), skipped, rx, mode,
                                      before, after, need, time.monotonic() + GREP_TIMEOUT_S, stop, exts, multiline)
    finally:
        stop.set()                                   # a cancelled call ends its scan at the next line check
    entries, total, nfiles = res["entries"], res["total"], res["nfiles"]
    notes = ""
    if res.get("too_big"):
        k = res["too_big"]
        notes += (f"\n[{k} file{'s' if k != 1 else ''} over {MULTILINE_MAX_BYTES // 1_000_000} MB "
                  f"{'were' if k != 1 else 'was'} not searched: multiline reads a whole file at once. Search "
                  f"{'them' if k != 1 else 'it'} without multiline]")
    if res["long_lines"]:
        k = res["long_lines"]
        notes += (f"\n[{k} line{'s' if k != 1 else ''} over {GREP_LINE_MAX} characters "
                  f"{'were' if k != 1 else 'was'} searched in pieces of {GREP_LINE_MAX} characters, so a match that "
                  "runs across two pieces can be missed there]")
    if res["timed_out"]:
        notes += (f"\n[search stopped at its {GREP_TIMEOUT_S:g} s time limit after {res['searched']} "
                  f"file{'s' if res['searched'] != 1 else ''}, so this result is PARTIAL: the rest was not searched. "
                  "Narrow the path or glob, or use a simpler pattern]")
    if not total:
        return f"(no matches for {pattern!r} in {path})" + _skip_note(skipped) + notes
    page = entries[off: off + lim] if lim > 0 else entries[off:]
    if not page:
        return f"No entries at this offset (offset={off}; there are {len(entries)} entries). Use a smaller offset."
    out = "\n".join(page)
    out += _skip_note(skipped) + notes
    if len(entries) > off + len(page):
        out += (f"\n[entries {off + 1}-{off + len(page)} shown; more exist: continue with offset={off + len(page)}, "
                "or narrow the pattern, path or glob]")
    if mode == "count":
        out += f"\n[total: {total} match{'es' if total != 1 else ''} in {nfiles} file{'s' if nfiles != 1 else ''}]"
    # hits from untrusted content (ingested docs, downloads) are scanned like read() output
    if mode == "content" and any(seg in h for h in page for seg in ("/docs/", "/downloads/", "/uploads/")):
        r = scan_injection(out, source=path)
        if r.blocked:
            out = r.redacted
    return out


GLOB_MAX = 100


@tool("glob", "List workspace files whose path matches a glob pattern, newest first, at most 100, with their sizes. "
      "Use it to find exact file names before you read them, e.g. '**/*.pdf' or 'docs/*/pages/00*.md'. Paths are "
      "relative to /work; braces match alternatives ('**/*.{csv,xlsx}'); hidden folders are skipped. To search "
      "inside files use grep.",
      {"type": "object", "properties": {"pattern": {"type": "string", "description": "e.g. **/*.pdf"}}, "required": ["pattern"]},
      read_only=True)
async def glob_(ctx: ToolContext, pattern: str) -> str:
    root = Path(ctx.sandbox.workdir)
    if "\x00" in (pattern or ""):
        return "[error] the pattern contains a null byte; remove it and try again."
    pattern = pattern[len("/work/"):] if pattern.startswith("/work/") else pattern
    found, skipped, seen = [], [], set()
    contain = root.resolve()
    # Claude Code Glob: braces as in '*.{json,yaml}' (Path.glob has none, so each alternative is globbed)
    for p in (q for pat in _brace_expand(pattern) for q in root.glob(pat)):
        if p in seen:
            continue
        seen.add(p)
        if any(part.startswith(".") for part in p.relative_to(root).parts):
            continue
        if not _inside(p, contain):                  # symlink to outside the workspace (LOG-01-B187)
            skipped.append(p)
            continue
        try:
            found.append((p.stat().st_mtime, p))
        except OSError:
            continue
    if not found:
        return f"(no files match {pattern!r} under /work)" + _skip_note(skipped, "path")
    found.sort(key=lambda x: x[0], reverse=True)
    out = ["/work/" + p.relative_to(root).as_posix() + ("/" if p.is_dir() else f"  ({p.stat().st_size} B)")
           for _, p in found[:GLOB_MAX]]
    if len(found) > GLOB_MAX:
        out.append(f"[{GLOB_MAX} of {len(found)} shown; narrow the pattern]")
    return "\n".join(out) + _skip_note(skipped, "path")
