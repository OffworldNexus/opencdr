#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-lying-header-webp-chunk-size-plus-8-wraps: WebP lying structure: VP8L chunk size 0xFFFFFFF8 (size+8 wraps a 32-bit add).

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-lying-header-webp-chunk-size-plus-8-wraps"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
