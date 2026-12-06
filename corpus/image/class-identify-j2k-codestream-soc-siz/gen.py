#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-j2k-codestream-soc-siz: raw JPEG 2000 codestream: SOC then SIZ, a COM with the canary, an empty tile-part and EOC; named jpeg2000, refused.

Inert reproducer (structure plus a canary, no payload). Writes input.j2k next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-j2k-codestream-soc-siz"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
