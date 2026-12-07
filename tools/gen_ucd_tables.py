#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Generate the Unicode tables of the metadata text predicate from the pinned UCD (ADR-0004 decision 9).

One parse of the pinned Unicode Character Database 18.0.0 writes both outputs, deterministically (sorted
ranges, no timestamps):

- crates/opencdr-ir/src/tables/v1.rs      Rust, `// @generated`, read by `opencdr-ir`'s `tables`
- proofs/OpenCDR/IR/Tables/V1.lean        Lean, the `Tables.v1` instance and `invisibleRanges`
- proofs/OpenCDR/IR/Tables/V1Trees.lean   Lean, the range trees of `Tables.v1` as static literals (the runtime's)

The derivation lives in `tools/ucd_tables/` (`sources`, `derive`, `render_rust`, `render_lean`, `render_trees`); this file
is the command line and the composition root: it alone reads the cache location from the environment.

Usage (from the repository root):

    uv run --no-project tools/gen_ucd_tables.py            regenerate both files
    uv run --no-project tools/gen_ucd_tables.py --check    regenerate in memory and diff; exit 1 on drift

The input files are cached under $XDG_CACHE_HOME/opencdr/ucd/18.0.0 (default ~/.cache/...), never in the
repository. Each is checked against the SHA-256 pinned in `tools/ucd_tables/sources.py` before it is parsed.
`make tables-check` runs `--check` and then the exhaustive cross-checks in `tools/tests/tables_exhaustive.py`.

Exit codes: 0 ok; 1 the committed files differ from the regeneration (a unified diff head is printed);
2 usage error; 3 a UCD file cannot be fetched, fails its pin or has a line the generator does not read
(the message names the file and the line number, never the file's text).
"""

from __future__ import annotations

import argparse
import difflib
import os
import sys
from pathlib import Path

from ucd_tables.derive import CODE_POINTS, JOINING_CODES, Tables, build_tables
from ucd_tables.render_lean import render_lean
from ucd_tables.render_rust import render_rust
from ucd_tables.render_trees import render_trees
from ucd_tables.sources import UCD_VERSION, UcdError, load_files

__all__ = [
    "CODE_POINTS",
    "JOINING_CODES",
    "REPO",
    "Tables",
    "build_tables",
    "cache_dir",
    "load_files",
]

EXIT_OK = 0
EXIT_DRIFT = 1
EXIT_USAGE = 2
EXIT_UCD = 3

REPO = Path(__file__).resolve().parents[1]
RUST_OUT = REPO / "crates" / "opencdr-ir" / "src" / "tables" / "v1.rs"
LEAN_OUT = REPO / "proofs" / "OpenCDR" / "IR" / "Tables" / "V1.lean"
TREES_OUT = REPO / "proofs" / "OpenCDR" / "IR" / "Tables" / "V1Trees.lean"


def cache_dir() -> Path:
    """The UCD cache, outside the repository. The only environment read in the generator."""
    root = os.environ.get("XDG_CACHE_HOME")
    base = Path(root) if root else Path.home() / ".cache"
    return base / "opencdr" / "ucd" / UCD_VERSION


def _summary(tables: Tables) -> str:
    return (
        f"allowed {len(tables.allowed)} ranges, ccc {len(tables.ccc)} ranges, "
        f"joining {len(tables.joining)} ranges, emoji base ranges {len(tables.emoji_vs_bases)}, "
        f"invisible {len(tables.invisible)} ranges, maybe {len(tables.maybe)} ranges, "
        f"decomposable {len(tables.decomposable)} ranges, composing {len(tables.composing)} rows"
    )


def _drift(path: Path, generated: str) -> str:
    committed = path.read_text(encoding="utf-8") if path.is_file() else ""
    if committed == generated:
        return ""
    relative = path.relative_to(REPO).as_posix()
    diff = list(
        difflib.unified_diff(
            committed.splitlines(keepends=True),
            generated.splitlines(keepends=True),
            fromfile=f"{relative} (committed)",
            tofile=f"{relative} (regenerated)",
        )
    )
    return "".join(diff[:40])


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument(
        "--check",
        action="store_true",
        help="regenerate in memory and diff against the committed files (exit 1 on drift)",
    )
    args = parser.parse_args(argv)
    try:
        tables = build_tables(load_files(cache_dir()))
    except UcdError as error:
        print(f"gen_ucd_tables: {error}", file=sys.stderr)
        return EXIT_UCD
    outputs = (
        (RUST_OUT, render_rust(tables)),
        (LEAN_OUT, render_lean(tables)),
        (TREES_OUT, render_trees(tables)),
    )
    if args.check:
        drift = [(path, diff) for path, text in outputs if (diff := _drift(path, text))]
        for path, diff in drift:
            print(diff, file=sys.stderr, end="" if diff.endswith("\n") else "\n")
            state = "is stale" if path.is_file() else "is missing"
            print(f"gen_ucd_tables: {path.relative_to(REPO)} {state}", file=sys.stderr)
        if drift:
            print(
                "gen_ucd_tables: run `uv run --no-project tools/gen_ucd_tables.py` and commit the result",
                file=sys.stderr,
            )
            return EXIT_DRIFT
        print(
            f"gen_ucd_tables: all {len(outputs)} outputs current ({_summary(tables)})"
        )
        return EXIT_OK
    for path, text in outputs:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {path.relative_to(REPO)}")
    print(f"gen_ucd_tables: {_summary(tables)}")
    return EXIT_OK


if __name__ == "__main__":
    sys.exit(main())
