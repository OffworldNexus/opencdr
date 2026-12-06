#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Refuse Git LFS pointer files where real test inputs are expected.

A checkout made with `GIT_LFS_SKIP_SMUDGE=1`, or without `git lfs install`, holds a ~130-byte pointer
text where the real bytes belong, so tests fail confusingly or pass on nothing. This tool checks every
file that `.gitattributes` marks `filter=lfs` under the given paths. Hidden directories are checked too;
only `.git` is skipped. A zero-byte file is a placeholder with no payload (such as a committed
`corpus/.gitkeep`), so it is not checked and does not count as an input. It fails on the first pointer it
finds and never prints file bytes.

Pointer detection is lenient on purpose (it also catches legacy headers); strict validation of a
pointer is `parse_pointer` in tools/lfs_git.py, which is what guard.py uses.

Run: `uv run --no-project tools/lfs_check.py tests/inputs`
Fix: `git lfs install --local && git lfs pull`

Exit codes: 0 every Git LFS file holds real bytes; 2 usage error (no path, or an unknown option, which
is named); 3 a pointer file was found; 4 nothing to check (a path is missing, empty or holds only
zero-byte placeholders, or no file under the paths is Git LFS-tracked); 5 a file could not be read; 6 git
could not report the LFS attributes (not a Git work tree, or git is missing). Exit 1 is not used.

Importable: `scan(paths)` returns a `Report` or raises `NothingToCheck`.
"""

from __future__ import annotations

import os
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from lfs_git import GitError, lfs_filtered, looks_like_pointer, parse_argv, printable

VERSION = "4"
POINTER_HEAD_BYTES = 1024
GIT_DIR = ".git"
FIX = "git lfs install --local && git lfs pull"
USAGE = (
    "usage: lfs_check.py <file-or-directory>...\n"
    "checks that every Git LFS-tracked file under the paths holds real bytes, not a pointer\n"
    "options: -h, --help, --version"
)

EXIT_OK = 0
EXIT_USAGE = 2
EXIT_POINTER = 3
EXIT_NOTHING = 4
EXIT_UNREADABLE = 5
EXIT_GIT = 6


class NothingToCheck(ValueError):
    """The given paths hold no Git LFS-tracked file, so the check would prove nothing."""


@dataclass(frozen=True, slots=True)
class Report:
    """The outcome of a scan: how many Git LFS files were read and which are pointers."""

    checked: int
    pointers: tuple[Path, ...]


def is_pointer(path: Path) -> bool:
    with path.open("rb") as handle:
        return looks_like_pointer(handle.read(POINTER_HEAD_BYTES))


def _files_under(path: Path) -> list[Path]:
    """The files under `path` that hold a payload: zero-byte placeholders are not inputs."""
    if path.is_file():
        found = [path]
    elif path.is_dir():
        found = [
            child
            for child in path.rglob("*")
            if child.is_file() and GIT_DIR not in child.relative_to(path).parts
        ]
    else:
        return []
    return [candidate for candidate in found if candidate.stat().st_size > 0]


def lfs_files(cwd: Path, files: Sequence[Path]) -> list[Path]:
    """The files whose `filter` attribute is `lfs`: one batched `check-attr` call via lfs_git."""
    names = [PurePosixPath(os.path.relpath(f.resolve(), cwd.resolve())) for f in files]
    tracked = lfs_filtered(cwd, names)
    return [f for f, name in zip(files, names, strict=True) if name in tracked]


def scan(paths: Sequence[Path], cwd: Path | None = None) -> Report:
    base = Path.cwd() if cwd is None else cwd
    files: set[Path] = set()
    for path in paths:
        found = _files_under(path)
        if not found:
            msg = f"no files under '{path}' (missing, empty or only zero-byte placeholders)"
            raise NothingToCheck(msg)
        files.update(found)
    tracked = lfs_files(base, sorted(files))
    if not tracked:
        msg = "no Git LFS-tracked file under the given paths"
        raise NothingToCheck(msg)
    pointers = tuple(path for path in tracked if is_pointer(path))
    return Report(checked=len(tracked), pointers=pointers)


def main(argv: Sequence[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    handled, paths = parse_argv(
        args, prog="lfs_check", usage=USAGE, version=VERSION, takes_paths=True
    )
    if handled is not None:
        return handled
    if not paths:
        print(f"lfs_check: give one or more paths\n{USAGE}", file=sys.stderr)
        return EXIT_USAGE
    try:
        report = scan([Path(arg) for arg in paths])
    except NothingToCheck as error:
        print(
            f"lfs_check: {printable(str(error))}; an empty input set must not pass",
            file=sys.stderr,
        )
        return EXIT_NOTHING
    except GitError as error:
        print(
            f"lfs_check: cannot read Git LFS attributes: {printable(str(error))}",
            file=sys.stderr,
        )
        return EXIT_GIT
    except OSError as error:
        name = printable(str(error.filename or "<unknown>"))
        print(f"lfs_check: cannot read '{name}': {error.strerror}", file=sys.stderr)
        return EXIT_UNREADABLE
    if report.pointers:
        first = printable(str(report.pointers[0]))
        print(
            f"lfs_check: {len(report.pointers)} Git LFS pointer file(s), not real bytes; "
            f"first: {first}\n  fix: {FIX}",
            file=sys.stderr,
        )
        return EXIT_POINTER
    print(
        f"lfs_check: OK ({report.checked} Git LFS file(s) checked, none is a Git LFS pointer)"
    )
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
