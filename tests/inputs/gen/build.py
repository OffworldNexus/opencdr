# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==13.0.0"]
# ///
"""Generate every test input under tests/inputs/valid/ and write one provenance.toml per format directory.

Run from the repository root: `uv run --no-project tests/inputs/gen/build.py`. The run is deterministic: the same
bytes and the same manifests every time. Pillow is pinned here because the stdlib cannot write JPEG or WebP.
The per-format counts are checked against the plan (docs/research/test-inputs.md, section 2a) before anything is
written, so a missing or extra file fails the run.
"""

from __future__ import annotations

import shutil
import sys
from collections import Counter

import anim_gif
import apng
import bmp
import gif
import huge
import jpeg
import manifest
import png
import tiff
import webp
from common import INPUTS_DIR, VALID_DIR, Item

EXPECTED = {
    "png": 31,
    "jpeg": 22,
    "gif": 10,
    "webp": 13,
    "bmp": 11,
    "tiff": 11,
    "apng": 10,
    "gif-anim": 10,
    "webp-anim": 10,
    "tiff-multipage": 10,
}


def collect() -> list[Item]:
    items = [
        *png.items(),
        *huge.items(),
        *apng.items(),
        *gif.items(),
        *anim_gif.items(),
        *bmp.items(),
        *tiff.items(),
        *tiff.multipage_items(),
        *jpeg.items(),
        *webp.items(),
        *webp.anim_items(),
    ]
    for item in items:
        if not item.path.startswith(f"valid/{item.kind}/"):
            raise SystemExit(f"build: {item.path} is not under valid/{item.kind}/")
    counts = Counter(item.kind for item in items)
    if dict(counts) != EXPECTED:
        raise SystemExit(
            f"build: counts {dict(counts)} do not match the plan {EXPECTED}"
        )
    if len({item.path for item in items}) != len(items):
        raise SystemExit("build: duplicate file names")
    return sorted(items, key=lambda item: item.path)


def main() -> int:
    items = collect()
    if VALID_DIR.exists():
        shutil.rmtree(VALID_DIR)
    for item in items:
        target = INPUTS_DIR / item.path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(item.data)
    manifests = manifest.render_all(items)
    for relpath, text in manifests.items():
        (INPUTS_DIR / relpath).write_text(text, encoding="utf-8")
    total = sum(len(item.data) for item in items)
    print(
        f"build: wrote {len(items)} files, {total} bytes under {VALID_DIR.name}/ "
        f"and {len(manifests)} provenance.toml manifests (one per format directory)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
