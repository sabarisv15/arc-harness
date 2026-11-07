#!/usr/bin/env python3
"""Bulk-ingest a folder (textbooks, PDFs, notes) into an index scope. Usage: python3 scripts/ingest_folder.py ./textbooks syllabus"""
import asyncio, os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from pathlib import Path
from harness.ingest import Ingestor
async def main(folder, scope):
    ing=Ingestor(); files=[p for p in Path(folder).rglob("*") if p.suffix.lower() in (".pdf",".docx",".pptx",".xlsx",".txt",".md",".png",".jpg",".jpeg")]
    print(len(files), "files")
    failed = []
    for p in files:
        try:
            m = await ing.ingest(p, scope)
        except Exception as e:                      # one bad file must not end the batch (audit 2026-11-07 F29)
            failed.append(p); print(f"!! {p}: {type(e).__name__}: {e}"); continue
        print(m["file"], m["pages"], "pages", m["seconds"], "s", "vlm pages:", m["route"].count("vlm"))
    if failed:
        print(len(failed), "file(s) failed:", *map(str, failed), sep="\n  ")
asyncio.run(main(sys.argv[1], sys.argv[2] if len(sys.argv)>2 else "syllabus"))
