#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry class-identify-j2k-codestream-cod-before-siz: SOC followed by COD where SIZ must come first; matches no rule, unknown-format.

Inert reproducer (structure plus a canary, no payload). Writes input.j2k next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "class-identify-j2k-codestream-cod-before-siz"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
