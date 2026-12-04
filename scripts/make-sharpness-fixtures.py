"""Generate the sharpness fixtures into fixtures/sharpness/.

Run from the repo root:
    uv run --with scikit-image --with pillow --with piexif scripts/make-sharpness-fixtures.py

Each series is one freely licensed scikit-image sample photo, enlarged to
1200 px on its long edge (the measure needs at least 1024 px), with copies
blurred by known amounts, as near-identical shots of one camera taken a
second apart. The files are committed; rerun only when the set changes and
update fixtures/README.md accordingly. The output is deterministic.
"""

from __future__ import annotations

from datetime import datetime, timedelta
from pathlib import Path

import numpy as np
import piexif
from PIL import Image, ImageFilter
from skimage import data

OUT = Path(__file__).resolve().parent.parent / "fixtures" / "sharpness"

LONG_EDGE = 1200
QUALITY = 88
MOTION_LENGTH = 9
NOISE_SIGMA = 6.0

# (name, sample, copies, time of the first shot). A copy is
# (suffix, Gaussian sigma or None, motion blur, noise).
Copy = tuple[str, float | None, bool, bool]
FULL: list[Copy] = [
    ("0-original", None, False, False),
    ("1-sigma0.5", 0.5, False, False),
    ("2-sigma1", 1.0, False, False),
    ("3-sigma2", 2.0, False, False),
    ("4-sigma4", 4.0, False, False),
    ("5-motion", None, True, False),
    ("6-noisy", None, False, True),
]
SLIGHT: list[Copy] = [
    ("0-original", None, False, False),
    ("1-sigma0.5", 0.5, False, False),
    ("2-sigma0.5-noisy", 0.5, False, True),
]
SERIES = [
    ("astronaut", data.astronaut, FULL, datetime(2024, 6, 1, 12, 0, 0)),
    ("coffee", data.coffee, FULL, datetime(2024, 6, 1, 12, 5, 0)),
    ("rocket", data.rocket, SLIGHT, datetime(2024, 6, 1, 12, 10, 0)),
]


def enlarged(pixels: np.ndarray) -> Image.Image:
    image = Image.fromarray(pixels).convert("RGB")
    scale = LONG_EDGE / max(image.size)
    size = (round(image.width * scale), round(image.height * scale))
    return image.resize(size, Image.Resampling.LANCZOS)


def motion_blurred(image: Image.Image) -> Image.Image:
    """Horizontal motion blur: each pixel the mean of MOTION_LENGTH in its row."""
    pixels = np.asarray(image, dtype=np.float64)
    kernel = np.ones(MOTION_LENGTH) / MOTION_LENGTH
    out = np.apply_along_axis(
        lambda row: np.convolve(row, kernel, mode="same"), 1, pixels
    )
    return Image.fromarray(np.clip(out, 0, 255).round().astype(np.uint8))


def noisy(image: Image.Image, seed: int) -> Image.Image:
    rng = np.random.default_rng(seed)
    pixels = np.asarray(image, dtype=np.float64)
    out = pixels + rng.normal(0.0, NOISE_SIGMA, pixels.shape)
    return Image.fromarray(np.clip(out, 0, 255).round().astype(np.uint8))


def made(original: Image.Image, copy: Copy, seed: int) -> Image.Image:
    _, sigma, motion, noise = copy
    image = original
    if sigma is not None:
        image = image.filter(ImageFilter.GaussianBlur(sigma))
    if motion:
        image = motion_blurred(image)
    if noise:
        image = noisy(image, seed)
    return image


def exif(taken: datetime) -> bytes:
    stamp = taken.strftime("%Y:%m:%d %H:%M:%S").encode()
    return piexif.dump(
        {
            "0th": {piexif.ImageIFD.Make: b"Sito", piexif.ImageIFD.Model: b"Fixture"},
            "Exif": {piexif.ExifIFD.DateTimeOriginal: stamp},
        }
    )


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, sample, copies, start in SERIES:
        original = enlarged(sample())
        for index, copy in enumerate(copies):
            image = made(original, copy, seed=index)
            taken = start + timedelta(seconds=index)
            path = OUT / f"{name}_{copy[0]}.jpg"
            image.save(path, "JPEG", quality=QUALITY, exif=exif(taken))
            print(f"wrote {path.name} ({path.stat().st_size // 1024} KiB)")


if __name__ == "__main__":
    main()
