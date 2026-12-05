#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Refuse Git LFS pointer files where real test inputs are expected.

A checkout made with `GIT_LFS_SKIP_SMUDGE=1`, or without `git lfs install`, holds a ~130-byte pointer
text where the real bytes belong, so tests fail confusingly or pass on nothing. This tool checks every
file that `.gitattributes` marks `filter=lfs` under the given paths. Hidden directories are checked too;
only `.git` is skipped. It fails on the first pointer it finds and never prints file bytes.

Pointer detection: the first line starts with `version `, and an `oid sha256:` line follows within the
first 1 KiB. That also matches legacy pointer headers.

Run: `uv run --no-project tools/lfs_check.py tests/inputs`
Fix: `git lfs install --local && git lfs pull`

Exit codes: 0 every Git LFS file holds real bytes; 2 usage error (no path, or an unknown option, which
is named); 3 a pointer file was found; 4 nothing to check (a path is missing or empty, or no file under
the paths is Git LFS-tracked); 5 a file could not be read; 6 git could not report the LFS attributes
(not a Git work tree, or git is missing). Exit 1 is not used.

Importable: `scan(paths)` returns a `Report` or raises `NothingToCheck`.
"""

from __future__ import annotations

import os
import subprocess
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

VERSION = "2"
POINTER_PREFIX = b"version "
OID_PREFIX = b"oid sha256:"
POINTER_HEAD_BYTES = 1024
LFS_FILTER = "lfs"
GIT_DIR = ".git"
FIX = "git lfs install --local && git lfs pull"
VALID_OPTIONS = ("-h", "--help", "--version")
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


class GitAttributesError(RuntimeError):
    """git could not report the `filter` attribute of the files."""


@dataclass(frozen=True, slots=True)
class Report:
    """The outcome of a scan: how many Git LFS files were read and which are pointers."""

    checked: int
    pointers: tuple[Path, ...]


def is_pointer(path: Path) -> bool:
    with path.open("rb") as handle:
        head = handle.read(POINTER_HEAD_BYTES)
    lines = head.split(b"\n")
    if not lines or not lines[0].startswith(POINTER_PREFIX):
        return False
    return any(line.startswith(OID_PREFIX) for line in lines[1:])


def _files_under(path: Path) -> list[Path]:
    if path.is_file():
        return [path]
    if not path.is_dir():
        return []
    return [
        child
        for child in path.rglob("*")
        if child.is_file() and GIT_DIR not in child.relative_to(path).parts
    ]


def _git(cwd: Path, *args: str, stdin: str) -> str:
    try:
        result = subprocess.run(
            ["git", *args],
            cwd=cwd,
            capture_output=True,
            text=True,
            check=False,
            input=stdin,
        )
    except OSError as error:
        raise GitAttributesError(error.strerror or type(error).__name__) from error
    if result.returncode != 0:
        raise GitAttributesError(result.stderr.strip() or f"exit {result.returncode}")
    return result.stdout


def lfs_files(cwd: Path, files: Sequence[Path]) -> list[Path]:
    """The files whose `filter` attribute is `lfs`, asked of git in one NUL-separated batch."""
    if not files:
        return []
    payload = "".join(f"{os.path.relpath(f.resolve(), cwd.resolve())}\0" for f in files)
    # `check-attr -z` prints one `path NUL attribute NUL value NUL` triple per input path, in order.
    values = _git(cwd, "check-attr", "-z", "--stdin", "filter", stdin=payload).split(
        "\0"
    )[2::3]
    if len(values) != len(files):
        raise GitAttributesError(
            "git check-attr returned an unexpected number of values"
        )
    return [
        path for path, value in zip(files, values, strict=True) if value == LFS_FILTER
    ]


def scan(paths: Sequence[Path], cwd: Path | None = None) -> Report:
    base = Path.cwd() if cwd is None else cwd
    files: set[Path] = set()
    for path in paths:
        found = _files_under(path)
        if not found:
            msg = f"no files under '{path}' (missing or empty)"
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
    if args in (["-h"], ["--help"]):
        print(USAGE)
        return EXIT_OK
    if args == ["--version"]:
        print(f"lfs_check {VERSION}")
        return EXIT_OK
    unknown = next((arg for arg in args if arg.startswith("-")), None)
    if unknown is not None:
        valid = ", ".join(VALID_OPTIONS)
        print(
            f"lfs_check: unknown option '{unknown}'; valid options: {valid}",
            file=sys.stderr,
        )
        return EXIT_USAGE
    if not args:
        print(f"lfs_check: give one or more paths\n{USAGE}", file=sys.stderr)
        return EXIT_USAGE
    try:
        report = scan([Path(arg) for arg in args])
    except NothingToCheck as error:
        print(f"lfs_check: {error}; an empty input set must not pass", file=sys.stderr)
        return EXIT_NOTHING
    except GitAttributesError as error:
        print(f"lfs_check: cannot read Git LFS attributes: {error}", file=sys.stderr)
        return EXIT_GIT
    except OSError as error:
        name = error.filename or "<unknown>"
        print(f"lfs_check: cannot read '{name}': {error.strerror}", file=sys.stderr)
        return EXIT_UNREADABLE
    if report.pointers:
        print(
            f"lfs_check: {len(report.pointers)} Git LFS pointer file(s), not real bytes; "
            f"first: {report.pointers[0]}\n  fix: {FIX}",
            file=sys.stderr,
        )
        return EXIT_POINTER
    print(
        f"lfs_check: OK ({report.checked} Git LFS file(s) checked, none is a Git LFS pointer)"
    )
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
