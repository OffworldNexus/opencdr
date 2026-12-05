#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Repository hygiene guard for OpenCDR.

The guard judges three sets of files, so a clean CI checkout with nothing staged is checked too:
- every index entry under `corpus/` and `tests/inputs/` (committed or staged). An entry that is
  `filter=lfs` must be a valid Git LFS pointer: raw bytes where a pointer belongs, or a malformed
  pointer, is a violation. A valid pointer is capped at LFS_MAX_FILE_BYTES (8 MiB) by its declared
  size and counted in the total. A plain (non-LFS) entry over 64 KiB is a violation;
- every staged file, sized from its index blob (never the work tree), so shrinking it after
  `git add` cannot dodge the check;
- every untracked, non-ignored file, sized from the work tree.

It refuses:
- an LFS entry under `corpus/` or `tests/inputs/` that is not a valid pointer, or a valid pointer over
  LFS_MAX_FILE_BYTES;
- the Git LFS total under those folders above LFS_TOTAL_MAX_BYTES (1 GiB): the declared size of each
  distinct valid pointer there, plus the work-tree size of untracked LFS files there. Malformed pointers
  count as nothing, and the violation is reported instead;
- a plain file over 64 KiB under those folders (text stays plain git);
- any other file over 5 MiB. An LFS file outside those two folders (a nested `.gitattributes` elsewhere)
  is only capped at 5 MiB and is never counted in the total;
- a `.env` secret (`.env.example` is allowed), an archive or binary artefact outside LFS folders and
  goldens, and a committed `.wasm` outside goldens.

On a clean checkout the guard judges only the index entries under `corpus/` and `tests/inputs/`. The 5 MiB,
`.env`, `.wasm` and banned-extension checks apply to staged and untracked files and to those entries; committed
files elsewhere are not re-judged (CI's fast-check covers the two LFS folders only).
Git is asked in batches only: one `ls-files`, one `check-attr`, one `cat-file` per kind. The shared Git
and pointer code is `tools/lfs_git.py`. Rules and fixes: CONTRIBUTING.md "Test inputs and Git LFS".

Exit codes: 0 no violation; 1 violations (listed on stderr); 2 usage error, or the repository could not
be inspected. Run via `make guard` or `uv run --no-project tools/guard.py`. Options: `-h`, `--help`, `--version`.
"""

from __future__ import annotations

import sys
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from lfs_git import (
    NOT_A_POINTER,
    POINTER_MAX_BYTES,
    GitError,
    Pointer,
    PointerError,
    blob_contents,
    blob_sizes,
    candidates,
    index_entries,
    lfs_filtered,
    lfs_total,
    parse_argv,
    parse_pointer,
    printable,
    repository_root,
)

VERSION = "3"
MAX_FILE_BYTES = 5 * 1024 * 1024
GOLDEN_MAX_FILE_BYTES = 1024 * 1024
CORPUS_MAX_FILE_BYTES = 64 * 1024
LFS_MAX_FILE_BYTES = 8 * 1024 * 1024
LFS_TOTAL_MAX_BYTES = 1024 * 1024 * 1024
# Mirrors the text resets in .gitattributes: these types stay plain git under the LFS folders.
TEXT_EXTENSIONS = (
    ".md",
    ".toml",
    ".py",
    ".txt",
    ".json",
    ".yaml",
    ".yml",
    ".sh",
    ".rs",
)
BANNED_EXTENSIONS = (
    ".whl",
    ".tar",
    ".tar.gz",
    ".tgz",
    ".zip",
    ".so",
    ".dylib",
    ".dll",
    ".pyc",
)

GOLDEN_FOLDER = ("tests", "golden")
TEST_INPUTS_FOLDER = ("tests", "inputs")
CORPUS_FOLDER = "corpus"
ALLOWED_ENV_FILES = frozenset({".env.example"})

BINARY_HINT = (
    "fix: `git lfs track '<pattern>'` and check .gitattributes (binaries under corpus/ and "
    "tests/inputs/ are Git LFS)"
)
TEXT_HINT = "shrink it, or generate it smaller with its gen.py"
POINTER_FIX = "fix: `git lfs install --local`, then `git add --renormalize {path}`"
TOTAL_PATH = "corpus/ and tests/inputs/ (Git LFS total)"
TOTAL_REASON = (
    "{total} of Git LFS objects exceeds the {cap} total cap; fix: drop or shrink inputs "
    "(see docs/testing/TEST-INPUTS-BUDGET.md)"
)

USAGE = (
    "usage: guard.py [-h | --help | --version]\n"
    "checks the index, staged and untracked files in the current repository; takes no arguments"
)
EXIT_OK = 0
EXIT_VIOLATIONS = 1
EXIT_GUARD_FAILED = 2


@dataclass(frozen=True, slots=True)
class Violation:
    """One file, or the total, that breaks a repository hygiene rule. Both fields are printable."""

    path: str
    reason: str


@dataclass(frozen=True, slots=True)
class Inspection:
    """What the guard found: violations, files judged, LFS-tracked files and the LFS total."""

    violations: tuple[Violation, ...]
    checked: int
    lfs_files: int
    lfs_bytes: int


def _violation(path: PurePosixPath | str, reason: str) -> Violation:
    return Violation(printable(str(path)), printable(reason))


def _mib(size: int) -> str:
    return f"{size / (1024 * 1024):.1f} MiB"


def _kib(size: int) -> str:
    return f"{size / 1024:.1f} KiB"


def _cap(size: int) -> str:
    return f"{size // (1024 * 1024)} MiB"


def is_secret_env(path: PurePosixPath) -> bool:
    name = path.name
    if name in ALLOWED_ENV_FILES:
        return False
    return name == ".env" or name.startswith(".env.")


def is_text(path: PurePosixPath) -> bool:
    """Case-sensitive, like the patterns in .gitattributes."""
    return path.name.endswith(TEXT_EXTENSIONS)


def in_golden_folder(path: PurePosixPath) -> bool:
    parts = path.parts
    return any(parts[idx : idx + 2] == GOLDEN_FOLDER for idx in range(len(parts) - 1))


def in_corpus_folder(path: PurePosixPath) -> bool:
    return bool(path.parts) and path.parts[0] == CORPUS_FOLDER


def in_lfs_folder(path: PurePosixPath) -> bool:
    """Folders where binaries must be Git LFS-tracked and plain files stay small."""
    return in_corpus_folder(path) or path.parts[:2] == TEST_INPUTS_FOLDER


def banned_extension(path: PurePosixPath) -> str | None:
    lower = path.name.lower()
    for ext in BANNED_EXTENSIONS:
        if lower.endswith(ext):
            return ext
    return None


def _not_lfs_reason(path: PurePosixPath, size: int) -> str:
    limit = _kib(CORPUS_MAX_FILE_BYTES)
    if is_text(path):
        return f"{_kib(size)} text file over the {limit} limit, not in Git LFS; {TEXT_HINT}"
    return f"{_kib(size)} binary over the {limit} limit, not Git LFS-tracked; {BINARY_HINT}"


def size_violations(
    path: PurePosixPath, size: int | None, lfs: bool
) -> tuple[Violation, ...]:
    if size is None:
        return ()
    if lfs:
        if size > LFS_MAX_FILE_BYTES:
            cap = _mib(LFS_MAX_FILE_BYTES)
            reason = (
                f"{_mib(size)} exceeds the {cap} per-file Git LFS cap; "
                "shrink it, or generate it smaller with its gen.py"
            )
            return (_violation(path, reason),)
        return ()
    found: list[Violation] = []
    if in_lfs_folder(path) and size > CORPUS_MAX_FILE_BYTES:
        found.append(_violation(path, _not_lfs_reason(path, size)))
    elif in_golden_folder(path) and size > GOLDEN_MAX_FILE_BYTES:
        reason = f"{_mib(size)} golden file exceeds {_mib(GOLDEN_MAX_FILE_BYTES)} limit"
        found.append(_violation(path, reason))
    if size > MAX_FILE_BYTES:
        reason = f"{_mib(size)} exceeds {_mib(MAX_FILE_BYTES)} hard limit"
        found.append(_violation(path, reason))
    return tuple(found)


def check_file(
    path: PurePosixPath, size: int | None, lfs: bool
) -> tuple[Violation, ...]:
    violations: list[Violation] = []
    if is_secret_env(path):
        violations.append(_violation(path, "secret file: commit .env.example instead"))
    ext = banned_extension(path)
    if ext is not None and not (in_golden_folder(path) or lfs):
        reason = (
            f"'{ext}' artefact does not belong in git (allowed only as Git LFS "
            "under corpus/ or tests/inputs/, or as a golden)"
        )
        violations.append(_violation(path, reason))
    if path.name.lower().endswith(".wasm") and not in_golden_folder(path):
        reason = "WASM modules are built by `make wasm` and never committed (goldens excepted)"
        violations.append(_violation(path, reason))
    violations.extend(size_violations(path, size, lfs))
    return tuple(violations)


def _file_size(root: Path, path: PurePosixPath) -> int | None:
    absolute = root / path
    try:
        return absolute.stat().st_size if absolute.is_file() else None
    except OSError:
        return None


def _pointer_verdicts(
    root: Path, blobs: set[str], stored: Mapping[str, int]
) -> dict[str, Pointer | str]:
    """Each LFS blob is a valid Pointer or the reason it is not. Blobs at or above
    POINTER_MAX_BYTES are never read: they cannot be pointers."""
    small = [blob for blob in blobs if stored[blob] < POINTER_MAX_BYTES]
    contents = blob_contents(root, small)
    verdicts: dict[str, Pointer | str] = {}
    for blob in blobs:
        if blob not in contents:
            verdicts[blob] = NOT_A_POINTER
            continue
        try:
            verdicts[blob] = parse_pointer(contents[blob])
        except PointerError as error:
            verdicts[blob] = str(error)
    return verdicts


def inspect(root: Path) -> Inspection:
    found = candidates(root)
    entries = index_entries(root)
    staged = [c.path for c in found if c.staged]
    untracked = [c.path for c in found if not c.staged]
    judged = list(dict.fromkeys([*(p for p in entries if in_lfs_folder(p)), *staged]))
    indexed = [p for p in judged if p in entries]
    lfs_set = lfs_filtered(root, list(dict.fromkeys([*judged, *untracked])))
    violations: list[Violation] = [
        _violation(p, "staged but absent from the index")
        for p in judged
        if p not in entries
    ]
    stored = blob_sizes(root, [entries[p] for p in indexed])
    # An empty file has no payload to store, so it needs no pointer (e.g. a committed corpus/.gitkeep).
    lfs_blobs = {entries[p] for p in indexed if p in lfs_set and stored[entries[p]] > 0}
    verdicts = _pointer_verdicts(root, lfs_blobs, stored)
    valid_blobs: set[str] = set()
    lfs_files = 0
    for path in indexed:
        blob = entries[path]
        in_lfs = path in lfs_set and in_lfs_folder(path)
        lfs_files += int(in_lfs)
        if path not in lfs_set or stored[blob] == 0:
            violations.extend(check_file(path, stored[blob], lfs=in_lfs))
            continue
        verdict = verdicts[blob]
        if isinstance(verdict, str):
            fix = POINTER_FIX.format(path=printable(str(path)))
            violations.append(_violation(path, f"{verdict}; {fix}"))
            continue
        if in_lfs:
            valid_blobs.add(blob)
        violations.extend(check_file(path, verdict.size, lfs=in_lfs))
    untracked_bytes = 0
    for path in untracked:
        size = _file_size(root, path)
        in_lfs = path in lfs_set and in_lfs_folder(path)
        if in_lfs and size is not None:
            untracked_bytes += size
            lfs_files += 1
        violations.extend(check_file(path, size, in_lfs))
    total = lfs_total([verdicts[blob] for blob in valid_blobs], untracked_bytes)
    if total > LFS_TOTAL_MAX_BYTES:
        reason = TOTAL_REASON.format(total=_mib(total), cap=_cap(LFS_TOTAL_MAX_BYTES))
        violations.append(_violation(TOTAL_PATH, reason))
    return Inspection(tuple(violations), len(judged) + len(untracked), lfs_files, total)


def main(argv: Sequence[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    handled, _ = parse_argv(
        args, prog="guard", usage=USAGE, version=VERSION, takes_paths=False
    )
    if handled is not None:
        return handled
    try:
        result = inspect(repository_root(Path.cwd()))
    except GitError as error:
        print(
            f"guard: cannot inspect the repository: {printable(str(error))}",
            file=sys.stderr,
        )
        return EXIT_GUARD_FAILED
    if result.violations:
        lines = [
            f"guard: {len(result.violations)} violation(s); do not commit these files:"
        ]
        lines.extend(f"  X {v.path}: {v.reason}" for v in result.violations)
        lines.append("See skill git-workflow for repository hygiene rules.")
        print("\n".join(lines), file=sys.stderr)
        return EXIT_VIOLATIONS
    print(
        f"guard: OK ({result.checked} file(s) checked, {result.lfs_files} Git LFS-tracked, "
        f"LFS total {_mib(result.lfs_bytes)} of {_cap(LFS_TOTAL_MAX_BYTES)})"
    )
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
