#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-lying-header-webp-vp8x-canvas-2pow24-square: WebP lying structure: VP8X canvas 16777216x16777216 over a 4x4 image.

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-lying-header-webp-vp8x-canvas-2pow24-square"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
