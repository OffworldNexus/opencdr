#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-chunk-structure-png-sbit-gama-chrm-lie: PNG chunk structure: sBIT above the bit depth, gamma 0, zero chromaticities.

Inert reproducer (structure plus a canary, no payload). Writes input.png next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-chunk-structure-png-sbit-gama-chrm-lie"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
