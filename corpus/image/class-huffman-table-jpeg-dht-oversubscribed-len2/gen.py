#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-huffman-table-jpeg-dht-oversubscribed-len2: JPEG Huffman table: five codes of length 2 (Kraft sum 1.25).

Inert reproducer (structure plus a canary, no payload). Writes input.jpg next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-huffman-table-jpeg-dht-oversubscribed-len2"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
