#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-structure-bmp-rle8-bomb-16384x16384: BMP: RLE8 of 16384x16384 zero pixels from about 2 MB.

Inert reproducer (structure plus a canary, no payload). Writes input.bmp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-structure-bmp-rle8-bomb-16384x16384"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
