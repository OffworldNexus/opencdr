#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-lying-header-bmp-rle8-compression-with-4bpp: BMP lying structure: RLE8 compression flag on a 4 bpp image.

Inert reproducer (structure plus a canary, no payload). Writes input.bmp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-lying-header-bmp-rle8-compression-with-4bpp"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
