#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-lying-header-bmp-row-bytes-wrap-24bpp: BMP lying structure: width 0x55555556 at 24 bpp wraps the row size.

Inert reproducer (structure plus a canary, no payload). Writes input.bmp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-lying-header-bmp-row-bytes-wrap-24bpp"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
