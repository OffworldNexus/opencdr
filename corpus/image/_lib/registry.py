"""The entry registry: every variant, its manifest text and the shared gen.py body."""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

from . import (
    apng,
    audit,
    bmp,
    bmp_more,
    cves,
    extras,
    families,
    gif,
    gif_more,
    identify,
    identify_svg,
    jpeg,
    jpeg_lying,
    jpeg_more,
    png,
    png_more,
    tiffvars,
    webp,
    webp_more,
    webp_positive,
)
from .core import Variant, canary_for
from .rows import rows_for

BASE_FORBIDDEN = ("<script", "/JavaScript", "/Launch")
MAX_FUEL = 2_000_000_000


def all_variants() -> list[Variant]:
    mods = [
        extras,
        png, png_more, apng, jpeg, jpeg_lying, jpeg_more, gif, gif_more, webp, webp_more,
        webp_positive, bmp, bmp_more, tiffvars, families, cves, identify, identify_svg,
    ]  # fmt: skip
    out: list[Variant] = []
    for m in mods:
        if hasattr(m, "variants"):
            out += m.variants()
    seen: set[str] = set()
    for v in out:
        if v.slug in seen:
            raise ValueError(f"duplicate slug {v.slug}")
        seen.add(v.slug)
    return sorted(audit.apply(out), key=lambda v: v.slug)


def by_slug(slug: str) -> Variant:
    for v in all_variants():
        if v.slug == slug:
            return v
    raise KeyError(slug)


def toml_str(s: str) -> str:
    out = ['"']
    for ch in s:
        o = ord(ch)
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif o < 0x20 or o == 0x7F or o == 0x202E:
            out.append(f"\\u{o:04x}")
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def toml_value(x: str | int | bool) -> str:
    """A [policy] value: bool, integer or string (the manifest layer bounds the rest)."""
    if isinstance(x, bool):
        return "true" if x else "false"
    return str(x) if isinstance(x, int) else toml_str(x)


def toml_list(items) -> str:
    return "[" + ", ".join(toml_str(i) for i in items) + "]"


def manifest(v: Variant, sha256: str, size: int) -> str:
    canary = canary_for(v.slug).decode()
    forbid = list(dict.fromkeys([*BASE_FORBIDDEN, canary, *v.extra_forbidden]))
    lines = [
        f"id = {toml_str(v.entry_id)}",
        'class = "image"',
        f"format = {toml_str(v.fmt)}",
        f"family = {toml_str(v.family)}",
        f"title = {toml_str(v.title)}",
        f"affected = {toml_str(v.affected)}",
        f"sources = {toml_list(v.sources)}",
        f"rows = {toml_list(rows_for(v.slug, v.fmt, v.family))}",
        f"bug_class = {toml_str(v.bug_class)}",
        f"reproducer = {toml_str(v.reproducer)}",
        f"analogue_note = {toml_str(v.analogue_note)}",
        f"expect = {toml_str(v.expect)}",
        *([f"expect_code = {toml_str(v.expect_code)}"] if v.expect_code else []),
        *(
            [f"expect_input_format = {toml_str(v.expect_input_format)}"]
            if v.expect_input_format
            else []
        ),
        f"canary = {toml_str(canary)}",
        f"must_not_contain = {toml_list(forbid)}",
        f"max_memory_mb = {v.max_memory_mb}",
        f"max_fuel = {MAX_FUEL}",
        f'file = "input.{v.ext}"',
        f"sha256 = {toml_str(sha256)}",
        f"bytes = {size}",
    ]
    if v.policy:
        lines += ["", "[policy]", *(f"{k} = {toml_value(x)}" for k, x in v.policy)]
    return "\n".join(lines) + "\n"


GEN_TEMPLATE = '''#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Entry {slug}: {title}.

Inert reproducer (structure plus a canary, no payload). Writes input.{ext} next to this file, or into
--out DIR, and prints "<sha256> <bytes>". Manifest and rules: cve.toml, corpus/README.md.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from _lib.registry import run

SLUG = "{slug}"

if __name__ == "__main__":
    run(SLUG, Path(__file__), sys.argv)
'''


def gen_script(v: Variant) -> str:
    return GEN_TEMPLATE.format(slug=v.slug, title=v.title.replace('"', "'"), ext=v.ext)


def write_entry(slug: str, out_dir: Path) -> tuple[str, int]:
    v = by_slug(slug)
    data = v.data()
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / f"input.{v.ext}").write_bytes(data)
    digest = hashlib.sha256(data).hexdigest()
    print(f"{digest} {len(data)}")
    return digest, len(data)


def run(slug: str, script: Path, argv: list[str]) -> None:
    """The body of every gen.py: write input.<ext> beside the script, or into --out DIR."""
    if len(argv) not in (1, 3) or (len(argv) == 3 and argv[1] != "--out"):
        print(f"usage: {script.name} [--out DIR]", file=sys.stderr)
        sys.exit(2)
    out = Path(argv[2]) if len(argv) == 3 else script.parent
    write_entry(slug, out.resolve())


if __name__ == "__main__":
    sys.exit("run an entry's gen.py, or corpus/image/scaffold.py")
