#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-cr2-precedence-over-valid-tiff: CR2 marker over an IFD0 that is a complete 8x8 grey TIFF page: cr2 is tested before TIFF, so refused as cr2 and never decoded as TIFF.

Inert reproducer (structure plus a canary, no payload). Writes input.cr2 next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-cr2-precedence-over-valid-tiff"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
