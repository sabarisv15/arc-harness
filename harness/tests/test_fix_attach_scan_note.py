"""2026-10-30: attached scan pages were viewed a second time because the upload notice said to open them with
view_pages (t_3b98d77153). The notice of an attached PDF now says the images are above; pdf-tools says one page per CSV."""
import unittest
from pathlib import Path

from harness.ingest import Ingestor
from harness.orchestrator import attached_task_text

ROOT = Path(__file__).resolve().parents[1]


def notice(name: str, h: str, routes, scan_route="image") -> str:
    m = {"file": name, "pages": len(routes), "chars": 12, "figures": 0, "hash": h, "source": f"321593_{name}",
         "route": routes, "scan_route": scan_route}
    return "[Attached] " + Ingestor.manifest_summary(None, m)


class TestAttachedTaskText(unittest.TestCase):
    def test_scan_pages_point_to_the_attached_images(self):
        task = notice("kvb.pdf", "aa11", ["image"] * 12) + "\n\nconsolidate the entries"
        path = "/work/docs/aa11/321593_kvb.pdf"
        self.assertIn("Look at them as images with view_pages", task)          # the notice as ingest writes it
        out = attached_task_text(task, [path])
        self.assertNotIn("Look at them as images with view_pages", out)
        self.assertIn("Pages 1-12 are scans with no usable text layer: their images are attached above", out)
        self.assertIn("view_pages only to zoom into a region", out)
        self.assertTrue(out.endswith("consolidate the entries"))
        self.assertIn(f"Original file (for view_pages): {path}", out)            # the file path stays

    def test_text_pdf_line_is_replaced_too(self):
        task = notice("ec.pdf", "bb22", ["text"] * 3)
        self.assertIn("shows any page as an image with its text", task)
        out = attached_task_text(task, ["/work/docs/bb22/321593_ec.pdf"])
        self.assertIn("Every page is attached above as an image with its text.", out)
        self.assertNotIn("shows any page as an image", out)

    def test_only_the_attached_document_changes(self):
        a = notice("big.pdf", "cc33", ["image"] * 3)
        b = notice("small.pdf", "dd44", ["image"] * 2)
        task = a + "\n" + b
        out = attached_task_text(task, ["/work/docs/dd44/321593_small.pdf"])
        self.assertIn(a, out)                                                     # not attached: unchanged
        self.assertIn("Pages 1-2 are scans with no usable text layer: their images are attached above", out)

    def test_nothing_attached_leaves_the_task(self):
        task = notice("kvb.pdf", "aa11", ["image"] * 2)
        self.assertEqual(attached_task_text(task, []), task)
        self.assertEqual(attached_task_text(task, ["/work/docs/zz/none.pdf"]), task)


class TestPdfToolsSkill(unittest.TestCase):
    def test_scan_rows_one_page_per_csv(self):
        s = (ROOT / "skills" / "pdf-tools" / "SKILL.md").read_text(encoding="utf-8")
        # 2026-11-01 (E-waste stock register, 38 scanned pages): a question is answered from the page images (2 min 23 s);
        # transcribe_pages (~14 min, same answer) is no longer offered: rows read off the images go to page CSVs
        self.assertIn("**Default:** look at the pages yourself: `read(path=", s)
        self.assertIn("you must turn into data", s)
        self.assertNotIn("transcribe_pages", s)                                  # not offered on the desktop
        self.assertIn("write each page's rows to `/work/rows/page_NNN.csv`", s)
        self.assertIn("If the pages are attached in the conversation (`[Attached pages]`), read them there", s)


if __name__ == "__main__":
    unittest.main()
