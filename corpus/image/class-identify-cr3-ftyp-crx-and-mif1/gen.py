#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-cr3-ftyp-crx-and-mif1: CR3 whose compatible brands also name mif1: cr3 is tested before heif, so named cr3.

Inert reproducer (structure plus a canary, no payload). Writes input.cr3 next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-cr3-ftyp-crx-and-mif1"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
