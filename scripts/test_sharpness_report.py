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


def line(
    path: str, width: float | None, relative: float | None = None, unjudged: str | None = None
) -> str:
    return json.dumps(
        {
            "path": path,
            "edge_width": width,
            "relative": relative,
            "unjudged": unjudged,
            "series": 3,
            "taken_at": "2024-06-01 12:00:00",
            "camera": "Canon EOS 5D",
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
            line(str(self.folder / "Zdjęcia" / "ą.jpg"), 1.73, 1.0),
            "",
            line(str(self.folder / "b.jpg"), None, None, "no_edges"),
        ]
        measured = sharpness_report.parse_lines(lines, self.folder)
        self.assertEqual([m["file"] for m in measured], ["Zdjęcia/ą.jpg", "b.jpg"])
        self.assertEqual([m["edge_width"] for m in measured], [1.73, None])
        self.assertEqual(measured[1]["unjudged"], "no_edges")

    def test_the_report_has_thumbnails_and_safe_data(self) -> None:
        self.photo("a.jpg")
        self.photo("sub/b.jpg")
        measured = sharpness_report.parse_lines(
            [
                line(str(self.folder / "a.jpg"), 1.5, 1.0),
                line(str(self.folder / "sub/b.jpg"), 2.1, 1.4),
            ],
            self.folder,
        )
        photos = sharpness_report.build_photos(self.folder, measured)
        self.assertEqual(photos[0].view, "a.jpg")
        self.assertEqual(photos[0].ms, 30)
        self.assertEqual((photos[1].relative, photos[1].series), (1.4, 3))
        self.assertEqual(photos[1].camera, "Canon EOS 5D")
        for photo in photos:
            self.assertTrue((self.folder / photo.thumb).exists())

        report = sharpness_report.write_report(self.folder, photos)
        html = report.read_text(encoding="utf-8")
        self.assertNotIn("</script><b>", html)
        payload = html.split('id="data">', 1)[1].split("</script>", 1)[0]
        data = json.loads(payload)
        self.assertEqual([p["file"] for p in data["photos"]], ["a.jpg", "sub/b.jpg"])
        self.assertEqual([p["relative"] for p in data["photos"]], [1.0, 1.4])
        for asset in ("page.mjs", "logic.mjs", "page.css"):
            self.assertTrue((self.folder / ".sharpness-report" / asset).exists())

    def test_unreadable_photos_have_no_thumbnail(self) -> None:
        (self.folder / "broken.jpg").write_bytes(b"not a jpeg")
        self.assertIsNone(sharpness_report.thumbnail(self.folder, "broken.jpg", 400))


if __name__ == "__main__":
    unittest.main()
