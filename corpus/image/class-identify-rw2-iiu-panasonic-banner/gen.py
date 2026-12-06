#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-rw2-iiu-panasonic-banner: RW2: `II` 0x0055 header, a Panasonic banner and a small IFD at offset 24; named rw2, refused.

Inert reproducer (structure plus a canary, no payload). Writes input.rw2 next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-rw2-iiu-panasonic-banner"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
