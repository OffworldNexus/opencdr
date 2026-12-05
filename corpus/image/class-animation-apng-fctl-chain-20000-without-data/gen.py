#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-animation-apng-fctl-chain-20000-without-data: APNG: 20000 fcTL chunks with no frame data.

Inert reproducer (structure plus a canary, no payload). Writes input.apng next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-animation-apng-fctl-chain-20000-without-data"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
