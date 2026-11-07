#!/usr/bin/env python3
"""Render a .docx/.pptx/.xlsx (via LibreOffice to PDF) or a .pdf to one PNG per page, for looking at the layout.

usage: render.py FILE [--outdir DIR] [--dpi 100] [--first N] [--last N]

Writes DIR/<stem>.pdf (office files only) and DIR/page-<n>.png, removing older page PNGs in DIR first.
Default DIR is <stem>_render next to FILE. Prints JSON {"pdf", "pages", "images"}; on failure {"error"} and exit 1.
"""
import json, os, shutil, subprocess, sys, tempfile
from pathlib import Path


def _soffice():
    """soffice on PATH, else LIBREOFFICE_PROGRAM/soffice.exe (ARCNAVE-DESKTOP: the Windows harness sets it; the
    program folder stays off PATH because it holds its own python.exe)."""
    exe = shutil.which("soffice") or shutil.which("libreoffice")
    prog = os.environ.get("LIBREOFFICE_PROGRAM")
    if not exe and prog and os.path.isfile(os.path.join(prog, "soffice.exe")):
        exe = os.path.join(prog, "soffice.exe")
    return exe


def fail(msg):
    print(json.dumps({"error": msg}))
    sys.exit(1)


def opt(argv, name, default):
    if name in argv:
        i = argv.index(name)
        val = argv[i + 1]
        del argv[i:i + 2]
        return val
    return default


def main(argv):
    argv = list(argv)
    outdir = opt(argv, "--outdir", None)
    dpi = int(opt(argv, "--dpi", 100))
    first, last = opt(argv, "--first", None), opt(argv, "--last", None)
    if not argv:
        fail("usage: render.py FILE [--outdir DIR] [--dpi 100] [--first N] [--last N]")
    src = Path(argv[0]).resolve()
    if not src.is_file():
        fail(f"{argv[0]} not found")
    out = Path(outdir).resolve() if outdir else src.parent / f"{src.stem}_render"
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("page-*.png"):          # never mix pages from an earlier round
        old.unlink()
    if src.suffix.lower() == ".pdf":
        pdf = src
    else:
        exe = _soffice()
        if not exe:
            fail("LibreOffice (soffice) not found; cannot convert to PDF")
        # own profile: the default one under HOME=/work fails inside the sandbox
        profile = Path(tempfile.mkdtemp(prefix="arcnave-lo-render-")).as_uri()   # one per run: no profile-lock clash (F29)
        try:
            r = subprocess.run([exe, f"-env:UserInstallation={profile}", "--headless", "--norestore",
                                "--convert-to", "pdf", "--outdir", str(out), str(src)],
                               capture_output=True, text=True, timeout=180)
        except subprocess.TimeoutExpired:
            fail("LibreOffice did not finish within 180 s")
        pdf = out / f"{src.stem}.pdf"
        if r.returncode != 0 or not pdf.exists():
            fail(f"LibreOffice could not convert {src.name} (exit {r.returncode}): {(r.stderr or r.stdout).strip()[-300:]}")
    if not shutil.which("pdftoppm"):
        fail("pdftoppm (poppler) not found; cannot render pages")
    cmd = ["pdftoppm", "-r", str(dpi), "-png"]
    if first:
        cmd += ["-f", str(first)]
    if last:
        cmd += ["-l", str(last)]
    r = subprocess.run(cmd + [str(pdf), str(out / "page")], capture_output=True, text=True, timeout=300)
    if r.returncode != 0:
        fail(f"pdftoppm failed (exit {r.returncode}): {r.stderr.strip()[-300:]}")
    # pdftoppm pads page numbers to the page count's width (page-01.png); sort by the number
    images = sorted(out.glob("page-*.png"), key=lambda p: int(p.stem.split("-")[-1]))
    if not images:
        fail("no pages were rendered")
    print(json.dumps({"pdf": str(pdf), "pages": len(images), "images": [str(p) for p in images]}, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
