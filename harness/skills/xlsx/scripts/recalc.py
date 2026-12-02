"""
Excel Formula Recalculation Script
Recalculates all formulas in an Excel file using LibreOffice
"""

import contextlib
import json
import os
import platform
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path
from xml.etree import ElementTree as StdET

try:
    from lxml import etree as LxmlET
except ImportError:
    LxmlET = None

from office.soffice import get_soffice_env, run_soffice

from openpyxl import load_workbook

SPREADSHEET_NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
REL_NS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
PKG_REL_NS = "http://schemas.openxmlformats.org/package/2006/relationships"

MACRO_FILENAME = "Module1.xba"
SOFFICE_MISSING = "soffice not found on PATH; LibreOffice is required to recalculate"

MAX_LOCATIONS = 100

EXTERNAL_REF_RE = re.compile(r"""(?<![\w"\[])'?\[\d+\][^!"\[\]]*'?!""")

RECALCULATE_MACRO = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE script:module PUBLIC "-//OpenOffice.org//DTD OfficeDocument 1.0//EN" "module.dtd">
<script:module xmlns:script="http://openoffice.org/2000/script" script:name="Module1" script:language="StarBasic">
    Sub RecalculateAndSave()
      ThisComponent.calculateAll()
      ThisComponent.store()
      ThisComponent.close(True)
    End Sub
</script:module>"""


def has_gtimeout():
    try:
        subprocess.run(
            ["gtimeout", "--version"], capture_output=True, timeout=1, check=False
        )
        return True
    except (FileNotFoundError, subprocess.TimeoutExpired):
        return False


def _stamp(path):
    st = os.stat(path)
    return st.st_mtime_ns, st.st_size


def setup_libreoffice_macro(profile_dir: Path, timeout=30):
    url = profile_dir.as_uri()
    try:
        run_soffice(
            ["--headless", "--terminate_after_init", f"-env:UserInstallation={url}"],
            capture_output=True,
            timeout=timeout,
        )
    except FileNotFoundError:
        return None, SOFFICE_MISSING
    except subprocess.TimeoutExpired:
        return None, "LibreOffice timed out creating its profile; formulas were NOT recalculated"

    macro_dir = profile_dir / "user" / "basic" / "Standard"
    if not macro_dir.exists():
        return None, "LibreOffice did not create a usable profile; formulas were NOT recalculated"

    try:
        (macro_dir / MACRO_FILENAME).write_text(RECALCULATE_MACRO)
    except OSError as e:
        return None, f"Could not install the recalculation macro: {e}"

    return url, None


def external_links_at_risk(filename):
    try:
        with zipfile.ZipFile(filename) as archive:
            names = archive.namelist()
    except (zipfile.BadZipFile, OSError):
        return []
    if not any(n.startswith("xl/externalLinks/") for n in names):
        return []

    with contextlib.ExitStack() as stack:
        formulas = load_workbook(filename, data_only=False)
        stack.callback(formulas.close)
        values = load_workbook(filename, data_only=True)
        stack.callback(values.close)

        external_names = [
            name
            for name, dn in formulas.defined_names.items()
            if isinstance(getattr(dn, "value", None), str) and EXTERNAL_REF_RE.search(dn.value)
        ]
        name_re = (
            re.compile(r"\b(" + "|".join(re.escape(n) for n in external_names) + r")\b")
            if external_names
            else None
        )

        at_risk = []
        for sheet in formulas.sheetnames:
            ws = formulas[sheet]
            if not hasattr(ws, "iter_rows"):  
                continue
            cached = values[sheet]
            for row in ws.iter_rows():
                for cell in row:
                    v = cell.value
                    if not (isinstance(v, str) and v.startswith("=")):
                        continue
                    reaches_out = EXTERNAL_REF_RE.search(v) or (name_re and name_re.search(v))
                    if reaches_out and cached[cell.coordinate].value is None:
                        at_risk.append(f"{sheet}!{cell.coordinate}")
        return at_risk


def recalc(filename, timeout=30, force=False):
    if not Path(filename).exists():
        return {"error": f"File {filename} does not exist"}

    abs_path = str(Path(filename).absolute())

    if not os.access(abs_path, os.W_OK):
        return {"error": f"{filename} is not writable; recalculation rewrites the file in place"}

    try:
        get_soffice_env()
    except Exception as e:  
        return {"error": f"Could not prepare the LibreOffice environment: {e}"}

    if not force:
        try:
            at_risk = external_links_at_risk(filename)
        except Exception as e:  
            return {"error": f"Could not inspect {filename} for external links: {e}"}
        if at_risk:
            shown = at_risk[:MAX_LOCATIONS]
            return {
                "error": (
                    "Refusing to recalculate: this workbook links to another workbook, and "
                    f"{len(at_risk)} linked cell(s) have lost their cached value (openpyxl strips "
                    "these on save). Recalculating would resolve them to #NAME? and delete the "
                    "external links for good. Copy those cells' values from the original file "
                    "before saving, or pass --force to accept the loss. Charts and conditional "
                    "formats can hold external references too, so this list may not be exhaustive."
                ),
                "external_link_cells": shown,
                "external_link_cells_truncated": max(0, len(at_risk) - len(shown)),
            }

    with tempfile.TemporaryDirectory(
        prefix="recalc-lo-profile-", ignore_cleanup_errors=True
    ) as profile_dir:
        return _recalc_with_profile(filename, abs_path, timeout, Path(profile_dir))


def _sheet_xml_map(archive: zipfile.ZipFile) -> dict[str, str]:
    """Return {sheet_name: zip_member_path} for an OOXML workbook."""
    if "xl/workbook.xml" not in archive.namelist() or "xl/_rels/workbook.xml.rels" not in archive.namelist():
        return {}
    wb_root = StdET.fromstring(archive.read("xl/workbook.xml"))
    rels_root = StdET.fromstring(archive.read("xl/_rels/workbook.xml.rels"))
    rels = {}
    for rel in rels_root.findall(f"{{{PKG_REL_NS}}}Relationship"):
        rid = rel.get("Id")
        target = rel.get("Target")
        if rid and target:
            if target.startswith("/"):
                resolved = target.lstrip("/")
            else:
                resolved = posixpath.normpath(posixpath.join("xl", target))
            rels[rid] = resolved
    out = {}
    for sheet in wb_root.findall(f".//{{{SPREADSHEET_NS}}}sheet"):
        name = sheet.get("name")
        rid = sheet.get(f"{{{REL_NS}}}id")
        if name and rid and rid in rels:
            out[name] = rels[rid]
    return out


def _read_shared_strings(archive: zipfile.ZipFile) -> list[str]:
    if "xl/sharedStrings.xml" not in archive.namelist():
        return []
    root = StdET.fromstring(archive.read("xl/sharedStrings.xml"))
    strings = []
    for si in root.findall(f"{{{SPREADSHEET_NS}}}si"):
        parts = [t.text or "" for t in si.findall(f".//{{{SPREADSHEET_NS}}}t")]
        strings.append("".join(parts))
    return strings


def _extract_recalc_values(recalc_path: str) -> dict[str, dict[str, tuple[str | None, str]]]:
    """Extract {sheet_name: {coord: (cell_type, value_text)}} from a LibreOffice-recalculated workbook."""
    values: dict[str, dict[str, tuple[str | None, str]]] = {}
    with zipfile.ZipFile(recalc_path, "r") as zf:
        shared = _read_shared_strings(zf)
        sheet_map = _sheet_xml_map(zf)
        for sheet_name, member in sheet_map.items():
            if member not in zf.namelist():
                continue
            root = StdET.fromstring(zf.read(member))
            sheet_vals: dict[str, tuple[str | None, str]] = {}
            for c in root.findall(f".//{{{SPREADSHEET_NS}}}c"):
                coord = c.get("r")
                if not coord:
                    continue
                ctype = c.get("t")
                v = c.find(f"{{{SPREADSHEET_NS}}}v")
                if ctype == "s":
                    if v is not None and v.text is not None:
                        try:
                            idx = int(v.text)
                            if 0 <= idx < len(shared):
                                sheet_vals[coord] = ("str", shared[idx])
                        except ValueError:
                            pass
                elif ctype == "inlineStr":
                    is_el = c.find(f"{{{SPREADSHEET_NS}}}is")
                    if is_el is not None:
                        txt = "".join(t.text or "" for t in is_el.findall(f".//{{{SPREADSHEET_NS}}}t"))
                        sheet_vals[coord] = ("str", txt)
                elif ctype in ("str", "b", "e"):
                    if v is not None:
                        sheet_vals[coord] = (ctype, v.text or "")
                else:
                    if v is not None and v.text is not None:
                        sheet_vals[coord] = (None, v.text)
            values[sheet_name] = sheet_vals
    return values


def _patch_sheet_xml(raw_xml: bytes, sheet_vals: dict[str, tuple[str | None, str]]) -> tuple[bytes, bool]:
    """Patch only <v> and cell type `t` on formula cells (<c> with <f>), preserving all other XML and styles."""
    if not sheet_vals:
        return raw_xml, False
    f_tag = f"{{{SPREADSHEET_NS}}}f"
    v_tag = f"{{{SPREADSHEET_NS}}}v"
    c_tag = f"{{{SPREADSHEET_NS}}}c"

    if LxmlET is not None:
        parser = LxmlET.XMLParser(remove_blank_text=False, resolve_entities=False)
        root = LxmlET.fromstring(raw_xml, parser=parser)
        changed = False
        for c in root.iter(c_tag):
            f_el = c.find(f_tag)
            if f_el is None:
                continue
            coord = c.get("r")
            if not coord or coord not in sheet_vals:
                continue
            ctype, vtext = sheet_vals[coord]
            if ctype is None:
                if "t" in c.attrib:
                    del c.attrib["t"]
            else:
                c.set("t", ctype)
            v_el = c.find(v_tag)
            if v_el is None:
                v_el = LxmlET.Element(v_tag)
                f_idx = list(c).index(f_el)
                c.insert(f_idx + 1, v_el)
            v_el.text = vtext
            changed = True
        if not changed:
            return raw_xml, False
        return LxmlET.tostring(root, xml_declaration=True, encoding="UTF-8"), True

    # Stdlib fallback: preserve all original xmlns declarations on the root element.
    for prefix, uri in re.findall(r'xmlns(?::([A-Za-z0-9_.-]+))?="([^"]+)"', raw_xml.decode("utf-8", errors="ignore")[:4096]):
        StdET.register_namespace(prefix, uri)
    root = StdET.fromstring(raw_xml)
    changed = False
    for c in root.iter(c_tag):
        f_el = c.find(f_tag)
        if f_el is None:
            continue
        coord = c.get("r")
        if not coord or coord not in sheet_vals:
            continue
        ctype, vtext = sheet_vals[coord]
        if ctype is None:
            c.attrib.pop("t", None)
        else:
            c.set("t", ctype)
        v_el = c.find(v_tag)
        if v_el is None:
            v_el = StdET.Element(v_tag)
            f_idx = list(c).index(f_el)
            c.insert(f_idx + 1, v_el)
        v_el.text = vtext
        changed = True
    if not changed:
        return raw_xml, False
    return StdET.tostring(root, encoding="utf-8", xml_declaration=True), True


def _inject_cached_values(orig_path: str, recalc_path: str) -> None:
    """Copy computed formula cached values from recalc_path into orig_path without altering styles/themes/formatting."""
    recalc_vals = _extract_recalc_values(recalc_path)
    orig_dir = str(Path(orig_path).parent)
    fd, tmp_out = tempfile.mkstemp(prefix=".recalc-patch-", suffix=".xlsx", dir=orig_dir)
    os.close(fd)
    try:
        with zipfile.ZipFile(orig_path, "r") as zin:
            sheet_map = _sheet_xml_map(zin)
            member_to_sheet = {member: name for name, member in sheet_map.items()}
            with zipfile.ZipFile(tmp_out, "w") as zout:
                for info in zin.infolist():
                    data = zin.read(info.filename)
                    sheet_name = member_to_sheet.get(info.filename)
                    if sheet_name and sheet_name in recalc_vals:
                        data, _ = _patch_sheet_xml(data, recalc_vals[sheet_name])
                    out_info = zipfile.ZipInfo(info.filename, date_time=info.date_time)
                    out_info.compress_type = info.compress_type
                    out_info.external_attr = info.external_attr
                    zout.writestr(out_info, data)
        os.replace(tmp_out, orig_path)
    except Exception:
        with contextlib.suppress(OSError):
            os.unlink(tmp_out)
        raise


def _recalc_with_profile(filename, abs_path, timeout, profile_dir: Path):
    started = time.monotonic()
    profile_url, err = setup_libreoffice_macro(profile_dir, timeout=timeout)
    if err:
        return {"error": err}

    timeout = max(5, int(timeout - (time.monotonic() - started)))

    # Recalculate on a scratch copy so LibreOffice never overwrites the workbook's styles, themes, or formatting.
    suffix = Path(abs_path).suffix or ".xlsx"
    scratch_path = str(profile_dir / f"scratch{suffix}")
    shutil.copy2(abs_path, scratch_path)
    before = _stamp(scratch_path)

    cmd = [
        "soffice",
        "--headless",
        "--norestore",
        f"-env:UserInstallation={profile_url}",
        "vnd.sun.star.script:Standard.Module1.RecalculateAndSave?language=Basic&location=application",
        scratch_path,
    ]

    if platform.system() == "Linux" and shutil.which("timeout"):
        cmd = ["timeout", str(timeout)] + cmd
    elif platform.system() == "Darwin" and has_gtimeout():
        cmd = ["gtimeout", str(timeout)] + cmd

    timed_out = f"LibreOffice timed out after {timeout}s; formulas were NOT recalculated. Re-run with a longer timeout."

    try:
        result = subprocess.run(
            cmd, capture_output=True, text=True, env=get_soffice_env(), timeout=timeout + 15
        )
    except subprocess.TimeoutExpired:
        return {"error": timed_out}
    except FileNotFoundError:
        return {"error": SOFFICE_MISSING}

    if result.returncode == 124:
        return {"error": timed_out}

    if result.returncode != 0:
        detail = (result.stderr or "").strip() or f"soffice exited {result.returncode}"
        return {"error": f"LibreOffice failed to recalculate: {detail}"}

    if _stamp(scratch_path) == before:
        return {
            "error": (
                "LibreOffice exited cleanly but never rewrote the file, so nothing was "
                "recalculated. Check that no other LibreOffice instance is running, then retry."
            )
        }

    try:
        if zipfile.is_zipfile(abs_path) and zipfile.is_zipfile(scratch_path):
            _inject_cached_values(abs_path, scratch_path)
        else:
            shutil.copy2(scratch_path, abs_path)

        wb = load_workbook(scratch_path, data_only=True)

        excel_errors = [
            "#VALUE!",
            "#DIV/0!",
            "#REF!",
            "#NAME?",
            "#NULL!",
            "#NUM!",
            "#N/A",
        ]
        error_details = {err: [] for err in excel_errors}
        total_errors = 0

        for sheet_name in wb.sheetnames:
            ws = wb[sheet_name]
            if not hasattr(ws, "iter_rows"):  
                continue
            for row in ws.iter_rows():
                for cell in row:
                    if cell.value is not None and isinstance(cell.value, str):
                        for err in excel_errors:
                            if err in cell.value:
                                location = f"{sheet_name}!{cell.coordinate}"
                                error_details[err].append(location)
                                total_errors += 1
                                break

        result = {
            "status": "success" if total_errors == 0 else "errors_found",
            "total_errors": total_errors,
            "error_summary": {},
        }

        for err_type, locations in error_details.items():
            if locations:
                entry = {"count": len(locations), "locations": locations[:MAX_LOCATIONS]}
                if len(locations) > MAX_LOCATIONS:
                    entry["locations_truncated"] = len(locations) - MAX_LOCATIONS
                result["error_summary"][err_type] = entry

        wb.close()

        wb_formulas = load_workbook(filename, data_only=False)
        formula_count = 0
        for sheet_name in wb_formulas.sheetnames:
            ws = wb_formulas[sheet_name]
            if not hasattr(ws, "iter_rows"):  
                continue
            for row in ws.iter_rows():
                for cell in row:
                    if (
                        cell.value
                        and isinstance(cell.value, str)
                        and cell.value.startswith("=")
                    ):
                        formula_count += 1
        wb_formulas.close()

        result["total_formulas"] = formula_count

        return result

    except Exception as e:
        return {"error": str(e)}


def main():
    args = [a for a in sys.argv[1:] if a != "--force"]
    force = "--force" in sys.argv[1:]

    if not args:
        print("Usage: python recalc.py <excel_file> [timeout_seconds] [--force]")
        print("\nRecalculates all formulas in an Excel file using LibreOffice")
        print("\nReturns JSON with error details:")
        print("  - status: 'success' or 'errors_found'")
        print("  - total_errors: Total number of Excel errors found")
        print("  - total_formulas: Number of formulas in the file")
        print("  - error_summary: Breakdown by error type with locations")
        print("    - #VALUE!, #DIV/0!, #REF!, #NAME?, #NULL!, #NUM!, #N/A")
        print("\nOn any failure the JSON has an 'error' key and no 'status'.")
        print("--force recalculates even when it would destroy external links.")
        sys.exit(1)

    filename = args[0]
    timeout = int(args[1]) if len(args) > 1 else 30

    result = recalc(filename, timeout, force=force)
    print(json.dumps(result, indent=2))
    sys.exit(1 if "error" in result else 0)


if __name__ == "__main__":
    main()
