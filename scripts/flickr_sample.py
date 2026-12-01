"""Download a sample of freely licensed Flickr photos to tune the sharpness measure.

Run from the repo root:
    uv run scripts/flickr_sample.py [--count 300] [--out ~/sito-tuning/flickr]

Half of the photos come from everyday searches (people, family, street, pets,
landscape, food), half from searches for blurry shots. Only photos with a
free license (CC0, Public Domain Mark, CC BY, CC BY-SA) that are at least
2048 px on their long edge and whose EXIF names a camera and a capture time
are kept; each is saved at Flickr's 2048 px size as <id>.jpg. Title, author,
license and page of every photo go into sources.json next to them, and photos
already listed there are skipped, so the script tops up an existing sample
(also one gathered by hand in a browser, in the same format).

The API key is read from ~/.config/sito-dev/flickr-api-key and never printed.
The sample stays outside the repository and is never committed.
"""

from __future__ import annotations

import argparse
import json
import time
import urllib.parse
import urllib.request
from collections.abc import Iterator
from dataclasses import asdict, dataclass
from pathlib import Path

API = "https://api.flickr.com/services/rest/"
USER_AGENT = "sito-tuning/1.0 (+https://github.com/lukaszkalnik/sito)"
KEY_FILE = Path.home() / ".config" / "sito-dev" / "flickr-api-key"
DEFAULT_OUT = Path.home() / "sito-tuning" / "flickr"

# Flickr license ids (flickr.photos.licenses.getInfo) with their names.
LICENSES = {
    "4": "CC BY 2.0",
    "5": "CC BY-SA 2.0",
    "9": "CC0 1.0",
    "10": "Public Domain Mark 1.0",
    "11": "CC BY 4.0",
    "12": "CC BY-SA 4.0",
}

QUERIES = {
    "everyday": [
        "people",
        "family",
        "street",
        "dog",
        "cat",
        "landscape",
        "food",
        "children",
        "portrait",
        "city",
    ],
    "blurry": ["blurry", "out of focus", "motion blur", "camera shake", "blurred"],
}

# Seconds between API calls: well under Flickr's 3600 calls an hour.
PAUSE = 1.1
# At most this many photos from one author, so the sample is varied.
PER_OWNER = 3


@dataclass(frozen=True)
class Source:
    """One photo of the sample, as listed in sources.json."""

    file: str
    id: str
    title: str
    author: str
    license: str
    page: str
    group: str
    query: str
    camera: str


def read_sources(out: Path) -> list[Source]:
    """The photos already in the sample."""
    path = out / "sources.json"
    if not path.exists():
        return []
    entries = json.loads(path.read_text(encoding="utf-8"))["photos"]
    return [Source(**entry) for entry in entries]


def write_sources(out: Path, sources: list[Source]) -> None:
    """Writes sources.json, keeping the existing order and appending new photos."""
    data = {"photos": [asdict(source) for source in sources]}
    text = json.dumps(data, ensure_ascii=False, indent=2) + "\n"
    (out / "sources.json").write_text(text, encoding="utf-8")


class Flickr:
    """A minimal client of the Flickr REST API, pausing between calls."""

    def __init__(self, key: str) -> None:
        self._key = key
        self._last = 0.0

    def call(self, method: str, **params: str) -> dict:
        wait = self._last + PAUSE - time.monotonic()
        if wait > 0:
            time.sleep(wait)
        query = {
            "method": method,
            "api_key": self._key,
            "format": "json",
            "nojsoncallback": "1",
            **params,
        }
        request = urllib.request.Request(
            f"{API}?{urllib.parse.urlencode(query)}",
            headers={"User-Agent": USER_AGENT},
        )
        with urllib.request.urlopen(request, timeout=30) as response:
            data = json.load(response)
        self._last = time.monotonic()
        if data.get("stat") != "ok":
            raise RuntimeError(f"{method} failed: {data.get('message', data)}")
        return data

    def search(self, text: str, page: int) -> list[dict]:
        data = self.call(
            "flickr.photos.search",
            text=text,
            license=",".join(LICENSES),
            media="photos",
            content_types="0",
            safe_search="1",
            sort="relevance",
            extras="url_k,owner_name,license",
            per_page="100",
            page=str(page),
        )
        return data["photos"]["photo"]

    def camera(self, photo_id: str) -> str | None:
        """The camera named in the photo's EXIF, if it also has a capture time."""
        try:
            data = self.call("flickr.photos.getExif", photo_id=photo_id)
        except RuntimeError:
            return None  # EXIF hidden by its owner
        exif = data["photo"].get("exif", [])
        tags = {entry.get("tag") for entry in exif}
        camera = data["photo"].get("camera", "")
        return camera if camera and "DateTimeOriginal" in tags else None


def candidates(flickr: Flickr, query: str) -> Iterator[dict]:
    """Search results for `query` that have a 2048 px size, page by page."""
    for page in range(1, 6):
        results = flickr.search(query, page)
        yield from (photo for photo in results if photo.get("url_k"))
        if len(results) < 100:
            return


def download(url: str, path: Path) -> None:
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=60) as response:
        data = response.read()
    path.write_bytes(data)
    time.sleep(0.5)


def gather(flickr: Flickr, out: Path, group: str, wanted: int, sources: list[Source]) -> None:
    """Adds photos of `group` to `sources` (and saves them) until it has `wanted`."""

    def have() -> int:
        return sum(1 for s in sources if s.group == group)

    known = {s.id for s in sources}
    queries = QUERIES[group]
    per_query = -(-wanted // len(queries))
    for query in queries:
        taken = sum(1 for s in sources if s.group == group and s.query == query)
        for photo in candidates(flickr, query):
            if have() >= wanted or taken >= per_query:
                break
            owner = photo.get("ownername", "")
            owners = sum(1 for s in sources if s.author == owner)
            if photo["id"] in known or owners >= PER_OWNER:
                continue
            camera = flickr.camera(photo["id"])
            if camera is None:
                continue
            file = f"{photo['id']}.jpg"
            download(photo["url_k"], out / file)
            source = Source(
                file=file,
                id=photo["id"],
                title=photo.get("title", ""),
                author=owner,
                license=LICENSES[str(photo["license"])],
                page=f"https://www.flickr.com/photos/{photo['owner']}/{photo['id']}",
                group=group,
                query=query,
                camera=camera,
            )
            sources.append(source)
            known.add(source.id)
            taken += 1
            write_sources(out, sources)
            print(f"{group}: {have()} of {wanted} ({query}: {source.title[:40]})")
        if have() >= wanted:
            return


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--count", type=int, default=300, help="photos in all")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = parser.parse_args()

    if not KEY_FILE.exists():
        raise SystemExit(f"No API key: see docs/slices/17-sharpness.md ({KEY_FILE})")
    flickr = Flickr(KEY_FILE.read_text(encoding="utf-8").strip())
    out = args.out.expanduser()
    out.mkdir(parents=True, exist_ok=True)
    sources = read_sources(out)
    for group in QUERIES:
        gather(flickr, out, group, args.count // len(QUERIES), sources)
    print(f"{len(sources)} photos in {out}")


if __name__ == "__main__":
    main()
