#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-chunk-structure-webp-anmf-offset-beyond-canvas: WebP chunk structure: ANMF offset 2^25 on a 4x4 canvas.

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-chunk-structure-webp-anmf-offset-beyond-canvas"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
