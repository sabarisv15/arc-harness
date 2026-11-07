#!/usr/bin/env python3
"""Recalculate an .xlsx in place with LibreOffice (headless), then report formula errors as JSON.

usage: recalc.py WORKBOOK.xlsx [--timeout SECONDS] [--force]

Prints one JSON object:
  {"status": "success" | "errors_found", "total_formulas": N, "total_errors": N,
   "error_summary": {"#DIV/0!": {"count": N, "locations": ["Sheet!A3", ...], "truncated": N}, ...}}
or, when nothing could be recalculated, {"error": "..."} and exit code 1. Every other case exits 0, so read
"status": a clean exit is not a clean workbook. Workbooks with external links are refused unless --force.
"""
import json, os, shutil, subprocess, sys, tempfile, zipfile
from pathlib import Path


def _soffice():
    """soffice on PATH, else LIBREOFFICE_PROGRAM/soffice.exe (ARCNAVE-DESKTOP: the Windows harness sets it; the
    program folder stays off PATH because it holds its own python.exe)."""
    exe = shutil.which("soffice") or shutil.which("libreoffice")
    prog = os.environ.get("LIBREOFFICE_PROGRAM")
    if not exe and prog and os.path.isfile(os.path.join(prog, "soffice.exe")):
        exe = os.path.join(prog, "soffice.exe")
    return exe

ERRORS = ("#NULL!", "#DIV/0!", "#VALUE!", "#REF!", "#NAME?", "#NUM!", "#N/A")
MAX_LOCATIONS = 100
# LibreOffice keeps the cached values of an Excel file unless told to recalculate on load (0 = always).
XCU = ('<?xml version="1.0" encoding="UTF-8"?>\n'
       '<oor:items xmlns:oor="http://openoffice.org/2001/registry" xmlns:xs="http://www.w3.org/2001/XMLSchema" '
       'xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">\n'
       '<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="OOXMLRecalcMode" oor:op="fuse">'
       '<value>0</value></prop></item>\n'
       '<item oor:path="/org.openoffice.Office.Calc/Formula/Load"><prop oor:name="ODFRecalcMode" oor:op="fuse">'
       '<value>0</value></prop></item>\n'
       '</oor:items>\n')
FILTERS = {".xlsx": "xlsx:Calc MS Excel 2007 XML", ".xlsm": "xlsm:Calc MS Excel 2007 VBA XML"}


def fail(msg):
    print(json.dumps({"error": msg}))
    sys.exit(1)


def external_links(path):
    with zipfile.ZipFile(path) as z:
        return [n for n in z.namelist() if n.startswith("xl/externalLinks/") and n.endswith(".xml")]


def scan(path):
    """Count formulas (formula load) and error values (cached-value load) in every sheet."""
    import openpyxl
    total = 0
    wb = openpyxl.load_workbook(path, data_only=False)
    for ws in wb.worksheets:
        for row in ws.iter_rows():
            for c in row:
                if c.data_type == "f" or (isinstance(c.value, str) and c.value.startswith("=")):
                    total += 1
    summary = {}
    wbv = openpyxl.load_workbook(path, data_only=True)
    for ws in wbv.worksheets:
        for row in ws.iter_rows():
            for c in row:
                v = c.value
                if isinstance(v, str) and v.strip() in ERRORS:
                    e = summary.setdefault(v.strip(), {"count": 0, "locations": [], "truncated": 0})
                    e["count"] += 1
                    if len(e["locations"]) < MAX_LOCATIONS:
                        e["locations"].append(f"{ws.title}!{c.coordinate}")
                    else:
                        e["truncated"] += 1
    n_err = sum(e["count"] for e in summary.values())
    return {"status": "errors_found" if n_err else "success", "total_formulas": total,
            "total_errors": n_err, "error_summary": summary}


def calc_installed():
    """The Calc module (libsclo) ships in the libreoffice-calc package, separately from Writer/Impress."""
    exe = _soffice()
    prog = Path(os.path.realpath(exe)).parent if exe else Path("/usr/lib/libreoffice/program")
    return any(prog.glob("*sclo*")) or any(Path("/usr/lib/libreoffice/program").glob("libsclo*"))  # Windows: sclo.dll


def recalc(path, timeout):
    exe = _soffice()
    if not exe:
        fail("LibreOffice (soffice) not found, so nothing was recalculated")
    ext = path.suffix.lower()
    if ext not in FILTERS:
        fail(f"unsupported file type {ext}; recalc.py handles .xlsx and .xlsm")
    # own profile: the default one under HOME=/work fails inside the sandbox, and this one sets recalc-on-load
    profile = Path(tempfile.mkdtemp(prefix="arcnave-lo-recalc-"))   # one per run: no profile-lock clash (F29)
    (profile / "user").mkdir(parents=True, exist_ok=True)
    (profile / "user" / "registrymodifications.xcu").write_text(XCU, encoding="utf-8")
    out = Path(tempfile.mkdtemp(prefix="recalc-", dir=str(path.parent)))
    try:
        cmd = [exe, f"-env:UserInstallation={profile.as_uri()}", "--headless", "--norestore",
               "--convert-to", FILTERS[ext], "--outdir", str(out), str(path)]
        try:
            r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired:
            fail(f"LibreOffice did not finish within {timeout} s; nothing was recalculated (try --timeout 120)")
        res = out / path.name
        if "source file could not be loaded" in (r.stderr or r.stdout) and not calc_installed():
            fail("LibreOffice Calc is not installed (only Writer/Impress), so spreadsheets cannot be recalculated "
                 "here; the workbook is unchanged")
        if r.returncode != 0 or not res.exists() or res.stat().st_size == 0:
            fail(f"LibreOffice could not recalculate the file (exit {r.returncode}): "
                 f"{(r.stderr or r.stdout).strip()[-300:]}")
        os.replace(res, path)
    finally:
        shutil.rmtree(out, ignore_errors=True)


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    timeout = 30
    if "--timeout" in argv:
        i = argv.index("--timeout")
        if i + 1 >= len(argv) or not argv[i + 1].isdigit():
            fail("--timeout needs a number of seconds, e.g. --timeout 120")
        timeout = int(argv[i + 1])
        args.remove(argv[i + 1])
    if not args:
        fail("usage: recalc.py WORKBOOK.xlsx [--timeout SECONDS] [--force]")
    path = Path(args[0]).resolve()
    if not path.exists():
        fail(f"{args[0]} not found")
    try:
        links = external_links(path)
    except zipfile.BadZipFile:
        fail(f"{args[0]} is not an .xlsx (zip) file")
    if links and "--force" not in argv:
        fail(f"workbook has {len(links)} external link(s) ({', '.join(links[:3])}); their values cannot be "
             "refreshed here. Re-run with --force to recalculate anyway")
    try:
        import openpyxl  # noqa: F401
    except ImportError:
        fail("openpyxl is not installed, so formulas cannot be counted")
    recalc(path, timeout)
    result = scan(path)
    if result["total_formulas"] and not result["total_errors"]:
        # LibreOffice wrote no values at all: the recalculation did not happen
        import openpyxl
        wbv = openpyxl.load_workbook(path, data_only=True)
        wbf = openpyxl.load_workbook(path, data_only=False)
        vals = [wbv[ws.title][c.coordinate].value for ws in wbf.worksheets for row in ws.iter_rows()
                for c in row if c.data_type == "f"]
        if vals and all(v is None for v in vals):
            fail("LibreOffice saved the file but no formula has a value; the recalculation did not run")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main(sys.argv[1:])
