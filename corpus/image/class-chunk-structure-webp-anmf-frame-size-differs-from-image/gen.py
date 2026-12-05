#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-chunk-structure-webp-anmf-frame-size-differs-from-image: WebP chunk structure: ANMF says 4x4, VP8L says 1x1.

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-chunk-structure-webp-anmf-frame-size-differs-from-image"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
