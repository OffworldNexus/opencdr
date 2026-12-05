#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Repository hygiene guard for OpenCDR.

Checks every staged file and every untracked, non-ignored file. A staged file is sized from the Git
index (never the work tree), so deleting or shrinking it after `git add` cannot dodge the check. An
untracked file is sized from the work tree. The guard refuses:
- a file over 5 MiB, unless it is Git LFS-tracked AND under `corpus/` or `tests/inputs/`; such a file
  is checked against LFS_MAX_FILE_BYTES (task #59 re-decides it). An LFS attribute elsewhere never
  relaxes a limit;
- a file over 64 KiB under `corpus/` or `tests/inputs/` that is not Git LFS (text stays plain git);
- a staged LFS file whose index blob is not a Git LFS pointer (git-lfs was not applied at `git add`);
- a `.env` secret (`.env.example` is allowed), an archive or binary artefact outside LFS folders and
  goldens, and a committed `.wasm` outside goldens.

LFS status is asked of git in one batched `git check-attr` call, never inferred from file names.
Rules and fixes: CONTRIBUTING.md "Test inputs and Git LFS".

Exit codes: 0 no violation; 1 one or more violations (listed on stderr); 2 a usage error (an unknown
or extra argument) or the guard could not inspect the repository.

Run via `make guard` or `uv run --no-project tools/guard.py`. Options: `-h`/`--help` and `--version`.
"""

from __future__ import annotations

import subprocess
import sys
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

VERSION = "2"
MAX_FILE_BYTES = 5 * 1024 * 1024
GOLDEN_MAX_FILE_BYTES = 1024 * 1024
CORPUS_MAX_FILE_BYTES = 64 * 1024
# Provisional per-file cap for Git LFS inputs; task #59 re-decides it from the non-RAW corpus.
LFS_MAX_FILE_BYTES = 16 * 1024 * 1024
POINTER_HEADER = b"version https://git-lfs.github.com/spec/v1"
POINTER_MAX_BYTES = 1024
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
LFS_FILTER = "lfs"
ALLOWED_ENV_FILES = frozenset({".env.example"})
VALID_OPTIONS = ("-h", "--help", "--version")

BINARY_HINT = (
    "fix: `git lfs track '<pattern>'` and check .gitattributes (binaries under corpus/ and "
    "tests/inputs/ are Git LFS)"
)
TEXT_HINT = "shrink it, or generate it smaller with its gen.py"
NOT_POINTER_REASON = (
    "staged as raw bytes where a Git LFS pointer belongs (git-lfs was not applied at git add); "
    "fix: `git lfs install --local`, then `git add --renormalize {path}`"
)

USAGE = (
    "usage: guard.py [-h | --help | --version]\n"
    "checks staged and untracked files in the current repository; takes no other argument"
)

EXIT_OK = 0
EXIT_VIOLATIONS = 1
EXIT_USAGE = 2
EXIT_GUARD_FAILED = 2


class GuardError(RuntimeError):
    """The guard could not inspect the work tree."""


@dataclass(frozen=True, slots=True)
class Violation:
    """One candidate file that breaks a repository hygiene rule."""

    path: str
    reason: str


@dataclass(frozen=True, slots=True)
class Candidate:
    """A file the guard inspects: staged in the index, or untracked in the work tree."""

    path: PurePosixPath
    staged: bool


def _mib(size: int) -> str:
    return f"{size / (1024 * 1024):.1f} MiB"


def _kib(size: int) -> str:
    return f"{size / 1024:.1f} KiB"


def _git(root: Path, *args: str, stdin: str | None = None) -> str:
    result = subprocess.run(
        ["git", *args],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
        input=stdin,
    )
    if result.returncode != 0:
        msg = f"git {' '.join(args)} failed in {root}: {result.stderr.strip()}"
        raise GuardError(msg)
    return result.stdout


def _git_bytes(root: Path, *args: str) -> bytes:
    result = subprocess.run(["git", *args], cwd=root, capture_output=True, check=False)
    if result.returncode != 0:
        msg = f"git {' '.join(args)} failed in {root}"
        raise GuardError(msg)
    return result.stdout


def repository_root(start: Path) -> Path:
    return Path(_git(start, "rev-parse", "--show-toplevel").strip())


def candidates(root: Path) -> tuple[Candidate, ...]:
    output = _git(
        root, "status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames"
    )
    found: list[Candidate] = []
    for record in output.split("\0"):
        if len(record) < 4:
            continue
        index_status, worktree_status, path = record[0], record[1], record[3:]
        staged = index_status in "AMRC"
        untracked = index_status == "?" and worktree_status == "?"
        if staged or untracked:
            found.append(Candidate(PurePosixPath(path), staged=staged))
    return tuple(found)


def lfs_tracked(root: Path, paths: Sequence[PurePosixPath]) -> frozenset[PurePosixPath]:
    """The paths whose `filter` attribute is `lfs`, asked of git in one NUL-separated batch."""
    if not paths:
        return frozenset()
    payload = "".join(f"{path.as_posix()}\0" for path in paths)
    # `check-attr -z` prints one `path NUL attribute NUL value NUL` triple per input path.
    fields = _git(root, "check-attr", "-z", "--stdin", "filter", stdin=payload).split(
        "\0"
    )
    return frozenset(
        PurePosixPath(name)
        for name, value in zip(fields[0::3], fields[2::3], strict=False)
        if value == LFS_FILTER
    )


def index_blobs(root: Path) -> dict[PurePosixPath, str]:
    """Path to blob id for every index entry, from `git ls-files -s -z`."""
    mapping: dict[PurePosixPath, str] = {}
    for record in _git(root, "ls-files", "-s", "-z").split("\0"):
        if not record:
            continue
        meta, _, name = record.partition("\t")
        fields = meta.split(" ")
        if len(fields) != 3:
            msg = "unexpected `git ls-files -s` record"
            raise GuardError(msg)
        mapping[PurePosixPath(name)] = fields[1]
    return mapping


def blob_sizes(root: Path, blobs: Sequence[str]) -> dict[str, int]:
    """The stored size of each index blob, from `git cat-file --batch-check` (never the work tree)."""
    unique = sorted(set(blobs))
    if not unique:
        return {}
    stdin = "".join(f"{blob}\n" for blob in unique)
    lines = _git(
        root, "cat-file", "--batch-check=%(objectsize)", stdin=stdin
    ).splitlines()
    if len(lines) != len(unique):
        msg = "`git cat-file` returned an unexpected number of sizes"
        raise GuardError(msg)
    sizes: dict[str, int] = {}
    for blob, line in zip(unique, lines, strict=True):
        if not line.isdigit():
            msg = f"blob {blob} is not in the object store"
            raise GuardError(msg)
        sizes[blob] = int(line)
    return sizes


def pointer_declared_size(blob: bytes) -> int | None:
    """The `size` a Git LFS pointer declares for its real file, or None if the blob is not a pointer."""
    if len(blob) >= POINTER_MAX_BYTES:
        return None
    lines = blob.splitlines()
    if not lines or lines[0].rstrip(b"\r") != POINTER_HEADER:
        return None
    for line in lines[1:]:
        if line.startswith(b"size "):
            digits = line[len(b"size ") :].strip()
            return int(digits) if digits.isdigit() else None
    return None


def is_secret_env(path: PurePosixPath) -> bool:
    name = path.name
    if name in ALLOWED_ENV_FILES:
        return False
    return name == ".env" or name.startswith(".env.")


def is_text(path: PurePosixPath) -> bool:
    return path.name.lower().endswith(TEXT_EXTENSIONS)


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
            return (Violation(str(path), reason),)
        return ()
    found: list[Violation] = []
    if in_lfs_folder(path) and size > CORPUS_MAX_FILE_BYTES:
        found.append(Violation(str(path), _not_lfs_reason(path, size)))
    elif in_golden_folder(path) and size > GOLDEN_MAX_FILE_BYTES:
        reason = f"{_mib(size)} golden file exceeds {_mib(GOLDEN_MAX_FILE_BYTES)} limit"
        found.append(Violation(str(path), reason))
    if size > MAX_FILE_BYTES:
        reason = f"{_mib(size)} exceeds {_mib(MAX_FILE_BYTES)} hard limit"
        found.append(Violation(str(path), reason))
    return tuple(found)


def check_file(
    path: PurePosixPath, size: int | None, lfs: bool
) -> tuple[Violation, ...]:
    violations: list[Violation] = []
    if is_secret_env(path):
        violations.append(
            Violation(str(path), "secret file: commit .env.example instead")
        )
    ext = banned_extension(path)
    if ext is not None and not (in_golden_folder(path) or lfs):
        violations.append(
            Violation(
                str(path),
                f"'{ext}' artefact does not belong in git (allowed only as Git LFS "
                "under corpus/ or tests/inputs/, or as a golden)",
            )
        )
    if path.name.lower().endswith(".wasm") and not in_golden_folder(path):
        violations.append(
            Violation(
                str(path),
                "WASM modules are built by `make wasm` and never committed (goldens excepted)",
            )
        )
    violations.extend(size_violations(path, size, lfs))
    return tuple(violations)


def _file_size(root: Path, path: PurePosixPath) -> int | None:
    absolute = root / path
    try:
        return absolute.stat().st_size if absolute.is_file() else None
    except OSError:
        return None


def _staged_violations(
    root: Path, path: PurePosixPath, blob: str, size: int, attr_lfs: bool
) -> tuple[Violation, ...]:
    """A staged file is judged by its index blob. An LFS attribute makes the blob a pointer whose
    declared size is the real size, whatever the folder; only the folder can exempt it from the limit."""
    if not attr_lfs:
        return check_file(path, size, lfs=False)
    declared = None
    if size < POINTER_MAX_BYTES:
        declared = pointer_declared_size(_git_bytes(root, "cat-file", "blob", blob))
    if declared is None:
        pointer_missing = Violation(str(path), NOT_POINTER_REASON.format(path=path))
        return (pointer_missing, *check_file(path, size, lfs=False))
    return check_file(path, declared, lfs=in_lfs_folder(path))


def inspect(root: Path) -> tuple[tuple[Violation, ...], int, int]:
    found = candidates(root)
    tracked = lfs_tracked(root, [candidate.path for candidate in found])
    entries = index_blobs(root) if any(c.staged for c in found) else {}
    sizes = blob_sizes(
        root, [entries[c.path] for c in found if c.staged and c.path in entries]
    )
    violations: list[Violation] = []
    lfs_count = 0
    for candidate in found:
        path = candidate.path
        attr_lfs = path in tracked
        lfs_count += int(attr_lfs and in_lfs_folder(path))
        if not candidate.staged:
            lfs = attr_lfs and in_lfs_folder(path)
            violations.extend(check_file(path, _file_size(root, path), lfs))
            continue
        blob = entries.get(path)
        if blob is None:
            violations.append(Violation(str(path), "staged but absent from the index"))
            continue
        violations.extend(_staged_violations(root, path, blob, sizes[blob], attr_lfs))
    return tuple(violations), len(found), lfs_count


def main(argv: Sequence[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    if args in (["-h"], ["--help"]):
        print(USAGE)
        return EXIT_OK
    if args == ["--version"]:
        print(f"guard {VERSION}")
        return EXIT_OK
    if args:
        bad = next((arg for arg in args if arg not in VALID_OPTIONS), args[0])
        valid = ", ".join(VALID_OPTIONS)
        print(
            f"guard: unknown argument '{bad}'; valid options: {valid}", file=sys.stderr
        )
        return EXIT_USAGE
    try:
        root = repository_root(Path.cwd())
        violations, checked, lfs_count = inspect(root)
    except GuardError as error:
        print(f"guard: cannot inspect work tree: {error}", file=sys.stderr)
        return EXIT_GUARD_FAILED
    if violations:
        lines = [f"guard: {len(violations)} violation(s); do not commit these files:"]
        lines.extend(f"  X {v.path}: {v.reason}" for v in violations)
        lines.append("See skill git-workflow for repository hygiene rules.")
        print("\n".join(lines), file=sys.stderr)
        return EXIT_VIOLATIONS
    print(
        f"guard: OK ({checked} staged/untracked file(s) checked, "
        f"{lfs_count} Git LFS-tracked)"
    )
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
