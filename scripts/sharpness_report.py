"""Write a local page for choosing the blur threshold over a folder of photos.

Run from the repo root:
    uv run --with pillow scripts/sharpness_report.py <folder>

Measures every photo of the folder with the `sharpness` example of sito-core
(nothing is cached or changed), makes 400 px thumbnails, and writes
report.html into the folder, with its scripts and thumbnails in
<folder>/.sharpness-report/. Serve the folder on localhost to open it, e.g.
    python3 -m http.server --bind 127.0.0.1 --directory <folder> 8017
and open http://127.0.0.1:8017/report.html. The page stays on the machine.

If the folder has a sources.json (the Flickr sample, see flickr_sample.py),
each photo's title, author, license and page are shown with it.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
from dataclasses import asdict, dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ASSETS = Path(__file__).resolve().parent / "sharpness_report"
REPORT_DIR = ".sharpness-report"
THUMB_EDGE = 400
# Formats the browser shows directly; others are viewed through a large preview.
BROWSER_FORMATS = {".jpg", ".jpeg", ".png", ".webp", ".gif"}


@dataclass(frozen=True)
class Photo:
    """One measured photo as the page needs it."""

    file: str  # path relative to the folder, with forward slashes
    score: int | None
    unjudged: str | None
    series: int | None
    taken_at: str
    ms: float
    thumb: str | None
    view: str
    source: dict | None


def parse_lines(lines: list[str], folder: Path) -> list[dict]:
    """The example's JSON lines, with paths made relative to `folder`."""
    measured = []
    for line in lines:
        line = line.strip()
        if not line:
            continue
        entry = json.loads(line)
        path = Path(entry["path"])
        entry["file"] = (
            path.relative_to(folder).as_posix() if path.is_absolute() else path.as_posix()
        )
        measured.append(entry)
    return measured


def measure(folder: Path) -> list[dict]:
    """Runs the sharpness example on `folder` and returns its measurements."""
    command = [
        "cargo",
        "run",
        "--release",
        "--quiet",
        "-p",
        "sito-core",
        "--example",
        "sharpness",
        "--",
        str(folder),
        "--json",
    ]
    result = subprocess.run(command, cwd=REPO, check=True, capture_output=True, text=True)
    sys.stderr.write(result.stderr.splitlines()[-1] + "\n" if result.stderr else "")
    return parse_lines(result.stdout.splitlines(), folder)


def thumbnail(folder: Path, file: str, edge: int) -> str | None:
    """A JPEG of the photo at most `edge` px, made once; its path relative to `folder`."""
    from PIL import Image, ImageOps  # only needed when writing a report

    source = folder / file
    stat = source.stat()
    key = hashlib.blake2b(f"{file}|{stat.st_size}|{stat.st_mtime_ns}|{edge}".encode()).hexdigest()[
        :20
    ]
    target = folder / REPORT_DIR / "thumbs" / f"{key}.jpg"
    if not target.exists():
        try:
            with Image.open(source) as image:
                image = ImageOps.exif_transpose(image).convert("RGB")
                image.thumbnail((edge, edge))
                target.parent.mkdir(parents=True, exist_ok=True)
                image.save(target, quality=85)
        except OSError:
            return None
    return target.relative_to(folder).as_posix()


def build_photos(folder: Path, measured: list[dict], sources: dict[str, dict]) -> list[Photo]:
    photos = []
    for entry in measured:
        file = entry["file"]
        thumb = thumbnail(folder, file, THUMB_EDGE)
        if Path(file).suffix.lower() in BROWSER_FORMATS:
            view = file
        else:
            view = thumbnail(folder, file, 2000) or file
        photos.append(
            Photo(
                file=file,
                score=entry["score"],
                unjudged=entry["unjudged"],
                series=entry["series"],
                taken_at=entry["taken_at"],
                ms=round(entry["decode_ms"] + entry["measure_ms"]),
                thumb=thumb,
                view=view,
                source=sources.get(file),
            )
        )
    return photos


def read_sources(folder: Path) -> dict[str, dict]:
    path = folder / "sources.json"
    if not path.exists():
        return {}
    return {
        entry["file"]: entry for entry in json.loads(path.read_text(encoding="utf-8"))["photos"]
    }


def page(folder: Path, photos: list[Photo]) -> str:
    data = {"folder": str(folder), "photos": [asdict(photo) for photo in photos]}
    # Escaped so no title can end the script element early.
    payload = json.dumps(data, ensure_ascii=False).replace("</", "<\\/")
    template = (ASSETS / "report.html").read_text(encoding="utf-8")
    return template.replace("__DATA__", payload)


def write_report(folder: Path, photos: list[Photo]) -> Path:
    assets = folder / REPORT_DIR
    assets.mkdir(exist_ok=True)
    for name in ("page.mjs", "logic.mjs", "page.css"):
        shutil.copyfile(ASSETS / name, assets / name)
    report = folder / "report.html"
    report.write_text(page(folder, photos), encoding="utf-8")
    return report


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    folder = args.folder.expanduser().resolve()
    measured = measure(folder)
    photos = build_photos(folder, measured, read_sources(folder))
    report = write_report(folder, photos)
    print(f"{len(photos)} photos: {report}")


if __name__ == "__main__":
    main()
