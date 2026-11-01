#!/usr/bin/env python3
"""Bulk-ingest a folder (textbooks, PDFs, notes) into an index scope. Usage: python3 scripts/ingest_folder.py ./textbooks syllabus"""
import asyncio, os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from pathlib import Path
from harness.ingest import Ingestor
async def main(folder, scope):
    ing=Ingestor(); files=[p for p in Path(folder).rglob("*") if p.suffix.lower() in (".pdf",".docx",".pptx",".xlsx",".txt",".md",".png",".jpg",".jpeg")]
    print(len(files), "files")
    for p in files:
        m=await ing.ingest(p, scope); print(m["file"], m["pages"], "pages", m["seconds"], "s", "vlm pages:", m["route"].count("vlm"))
asyncio.run(main(sys.argv[1], sys.argv[2] if len(sys.argv)>2 else "syllabus"))
