#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Create or refresh every corpus/image entry from the registry in _lib/.

For each variant it writes `<slug>/gen.py`, runs the generator body, writes `<slug>/input.<ext>` and
records its sha256 and size in `<slug>/cve.toml`. Deterministic: running it twice changes nothing.
Run with `uv run --no-project corpus/image/scaffold.py`; add `--list` to print slugs only.
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from _lib.registry import all_variants, gen_script, manifest
from _lib.rows import unmapped


def main(argv: list[str]) -> int:
    variants = all_variants()
    if "--list" in argv:
        print("\n".join(v.slug for v in variants))
        return 0
    bad = unmapped(variants)
    if bad:
        print("\n".join(bad.values()), file=sys.stderr)
        print(
            f"scaffold: {len(bad)} entr(ies) with no rows rule in _lib/rows.py; nothing written",
            file=sys.stderr,
        )
        return 1
    total = 0
    for v in variants:
        entry = HERE / v.slug
        entry.mkdir(exist_ok=True)
        data = v.data()
        (entry / f"input.{v.ext}").write_bytes(data)
        (entry / "gen.py").write_text(gen_script(v), encoding="utf-8")
        (entry / "gen.py").chmod(0o755)
        digest = hashlib.sha256(data).hexdigest()
        (entry / "cve.toml").write_text(
            manifest(v, digest, len(data)), encoding="utf-8"
        )
        total += len(data)
    print(f"{len(variants)} entries, {total} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
