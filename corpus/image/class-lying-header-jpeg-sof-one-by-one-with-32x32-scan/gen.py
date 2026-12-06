#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-lying-header-jpeg-sof-one-by-one-with-32x32-scan: JPEG lying structure: SOF 1x1 over 32x32 worth of entropy data.

Inert reproducer (structure plus a canary, no payload). Writes input.jpg next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-lying-header-jpeg-sof-one-by-one-with-32x32-scan"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
