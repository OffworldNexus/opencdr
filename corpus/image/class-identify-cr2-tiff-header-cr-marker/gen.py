#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-cr2-tiff-header-cr-marker: CR2: TIFF header with `CR` 2.0 at offset 8 and a small IFD0; named cr2, refused.

Inert reproducer (structure plus a canary, no payload). Writes input.cr2 next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-cr2-tiff-header-cr-marker"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
