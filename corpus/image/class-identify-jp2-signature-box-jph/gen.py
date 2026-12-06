#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-jp2-signature-box-jph: JPH (brand jph, High-Throughput JPEG 2000): signature box, ftyp, header boxes, a free box with the canary and an empty codestream; named jpeg2000, refused.

Inert reproducer (structure plus a canary, no payload). Writes input.jp2 next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-jp2-signature-box-jph"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
