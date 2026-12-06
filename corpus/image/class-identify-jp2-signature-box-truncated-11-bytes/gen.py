#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-jp2-signature-box-truncated-11-bytes: the JP2 signature box cut one byte short; no signature, unknown-format.

Inert reproducer (structure plus a canary, no payload). Writes input.jp2 next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-jp2-signature-box-truncated-11-bytes"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
