#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-bomb-tiff-flood-100000x100000-short-strip: TIFF bomb: 100000x100000 grey declared, 64 bytes present.

Inert reproducer (structure plus a canary, no payload). Writes input.tif next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-bomb-tiff-flood-100000x100000-short-strip"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
