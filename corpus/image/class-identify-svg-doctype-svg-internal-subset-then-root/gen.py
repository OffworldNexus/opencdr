#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-svg-doctype-svg-internal-subset-then-root: SVG: a DOCTYPE naming svg with an internal subset holding only a comment (no entity); named svg.

Inert reproducer (structure plus a canary, no payload). Writes input.svg next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-svg-doctype-svg-internal-subset-then-root"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
