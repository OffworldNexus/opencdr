#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-structure-bmp-flood-24bpp-32768x32768: BMP: 24 bpp 32768x32768 (3 GiB) with 48 pixel bytes.

Inert reproducer (structure plus a canary, no payload). Writes input.bmp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-structure-bmp-flood-24bpp-32768x32768"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
