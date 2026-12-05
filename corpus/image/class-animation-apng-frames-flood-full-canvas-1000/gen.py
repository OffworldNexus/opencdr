#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-animation-apng-frames-flood-full-canvas-1000: APNG: 1000 frames each declaring a 65535x65535 canvas.

Inert reproducer (structure plus a canary, no payload). Writes input.apng next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-animation-apng-frames-flood-full-canvas-1000"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
