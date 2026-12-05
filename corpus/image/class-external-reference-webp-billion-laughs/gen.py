#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-external-reference-webp-billion-laughs: WEBP XMP reference: billion laughs (reserved .invalid names, no network).

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-external-reference-webp-billion-laughs"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
