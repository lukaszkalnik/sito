"""Tests of sharpness_report.py (the page's own logic is tested by
scripts/sharpness_report/logic.test.mjs).

Run from the repo root:
    uv run --with pillow python -m unittest discover -s scripts -p "test_*.py"
"""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import sharpness_report  # noqa: E402


def line(path: str, score: int | None, unjudged: str | None = None) -> str:
    return json.dumps(
        {
            "path": path,
            "score": score,
            "unjudged": unjudged,
            "series": 0 if score else None,
            "taken_at": "2024-06-01 12:00:00",
            "decode_ms": 20.4,
            "measure_ms": 9.8,
            "width": 2000,
            "height": 1500,
        }
    )


class ReportTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name).resolve()

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def photo(self, name: str, size: tuple[int, int] = (800, 600)) -> Path:
        from PIL import Image

        path = self.folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        Image.new("RGB", size, (90, 120, 150)).save(path)
        return path

    def test_example_lines_get_paths_relative_to_the_folder(self) -> None:
        lines = [
            line(str(self.folder / "Zdjęcia" / "ą.jpg"), 73),
            "",
            line(str(self.folder / "b.jpg"), None, "no_edges"),
        ]
        measured = sharpness_report.parse_lines(lines, self.folder)
        self.assertEqual([m["file"] for m in measured], ["Zdjęcia/ą.jpg", "b.jpg"])
        self.assertEqual([m["score"] for m in measured], [73, None])
        self.assertEqual(measured[1]["unjudged"], "no_edges")

    def test_the_report_has_thumbnails_sources_and_safe_data(self) -> None:
        self.photo("a.jpg")
        self.photo("sub/b.jpg")
        (self.folder / "sources.json").write_text(
            json.dumps({"photos": [{"file": "a.jpg", "title": "</script><b>x", "author": "A"}]}),
            encoding="utf-8",
        )
        measured = sharpness_report.parse_lines(
            [line(str(self.folder / "a.jpg"), 80), line(str(self.folder / "sub/b.jpg"), 20)],
            self.folder,
        )
        photos = sharpness_report.build_photos(
            self.folder, measured, sharpness_report.read_sources(self.folder)
        )
        self.assertEqual(photos[0].source["author"], "A")
        self.assertIsNone(photos[1].source)
        self.assertEqual(photos[0].view, "a.jpg")
        self.assertEqual(photos[0].ms, 30)
        for photo in photos:
            self.assertTrue((self.folder / photo.thumb).exists())

        report = sharpness_report.write_report(self.folder, photos)
        html = report.read_text(encoding="utf-8")
        self.assertNotIn("</script><b>", html)
        payload = html.split('id="data">', 1)[1].split("</script>", 1)[0]
        data = json.loads(payload)
        self.assertEqual([p["file"] for p in data["photos"]], ["a.jpg", "sub/b.jpg"])
        for asset in ("page.mjs", "logic.mjs", "page.css"):
            self.assertTrue((self.folder / ".sharpness-report" / asset).exists())

    def test_unreadable_photos_have_no_thumbnail(self) -> None:
        (self.folder / "broken.jpg").write_bytes(b"not a jpeg")
        self.assertIsNone(sharpness_report.thumbnail(self.folder, "broken.jpg", 400))


if __name__ == "__main__":
    unittest.main()
