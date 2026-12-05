#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-truncation-webp-riff-size-exceeds-file: WebP truncated: RIFF size claims 1 MiB, file is 100 bytes.

Inert reproducer (structure plus a canary, no payload). Writes input.webp next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-truncation-webp-riff-size-exceeds-file"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
