#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-prefix-code-webp-green-complete-deep-chain: WebP VP8L prefix code: complete code with lengths 1..14 and two of 15 (second-level tables).

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-prefix-code-webp-green-complete-deep-chain"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
