"""Git access, the Git LFS pointer grammar and the test-input layout, shared by the guard and the test-input tools.

Each tool runs as `uv run --no-project tools/<name>.py`, which puts `tools/` on `sys.path`, so `import lfs_git`
works. This module is the one place that asks git anything, the one place that defines a valid pointer, and the
one place that names the test-input layout. Limits and messages stay in each caller. `parse_argv` answers usage
errors with EXIT_USAGE (2), the code every tool uses for them.
"""

from __future__ import annotations

import re
import subprocess
import sys
from collections.abc import Iterable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

# The test-input layout, in one place: guard, manifest_check and package_check all read it.
INPUTS_ROOT = ("tests", "inputs")
CORPUS_ROOT = ("corpus",)
FUZZ_ROOT = ("fuzz",)
EXCLUDED_ROOTS = (INPUTS_ROOT, CORPUS_ROOT, FUZZ_ROOT)

POINTER_VERSION = b"version https://git-lfs.github.com/spec/v1"
POINTER_MAX_BYTES = 1024
LFS_FILTER = b"lfs"
NOT_A_POINTER = "not a Git LFS pointer (raw bytes where a pointer belongs)"
EXIT_USAGE = 2
VALID_OPTIONS = ("-h", "--help", "--version")

_OID = re.compile(rb"sha256:[0-9a-f]{64}")
_SIZE = re.compile(rb"[0-9]+")


class GitError(RuntimeError):
    """git could not answer: not a work tree, git missing, or an unexpected reply."""


class PointerError(ValueError):
    """The blob is not a valid Git LFS pointer. The message says why and never echoes the bytes."""


@dataclass(frozen=True, slots=True)
class Pointer:
    """A valid Git LFS pointer: the object's sha256 and the size of the real file it stands for."""

    oid: str
    size: int


@dataclass(frozen=True, slots=True)
class Candidate:
    """A path git reports as staged in the index, or untracked (and not ignored) in the work tree."""

    path: PurePosixPath
    staged: bool


def printable(text: str) -> str:
    """Show a name on a terminal: undecodable bytes and control characters (ESC, CR, LF) become escapes."""
    decoded = text.encode("utf-8", "surrogateescape").decode(
        "utf-8", "backslashreplace"
    )
    return "".join(
        ch if ch.isprintable() else ch.encode("unicode_escape").decode("ascii")
        for ch in decoded
    )


def to_path(raw: bytes) -> PurePosixPath:
    """A path name from git, kept as bytes: undecodable bytes survive as surrogate escapes."""
    return PurePosixPath(raw.decode("utf-8", "surrogateescape"))


def starts_with(parts: Sequence[str], root: tuple[str, ...]) -> bool:
    """`parts` begins with `root`, compared casefolded: a case-insensitive checkout must not dodge a root."""
    return tuple(part.casefold() for part in parts[: len(root)]) == root


def contains(parts: Sequence[str], root: tuple[str, ...]) -> bool:
    """`root` occurs anywhere in `parts`, at any depth, compared casefolded."""
    return any(starts_with(parts[i:], root) for i in range(len(parts)))


def git(root: Path, *args: str, stdin: bytes | None = None) -> bytes:
    """Run git in `root` and return its stdout. Any failure raises GitError, never a traceback."""
    try:
        result = subprocess.run(
            ["git", *args], cwd=root, input=stdin, capture_output=True, check=False
        )
    except OSError as error:
        msg = f"cannot run git: {error.strerror or type(error).__name__}"
        raise GitError(msg) from error
    if result.returncode != 0:
        detail = result.stderr.decode("utf-8", "replace").strip()
        msg = f"git {' '.join(args)} failed: {detail or f'exit {result.returncode}'}"
        raise GitError(msg)
    return result.stdout


def repository_root(start: Path) -> Path:
    raw = git(start, "rev-parse", "--show-toplevel")
    return Path(raw.decode("utf-8", "surrogateescape").rstrip("\n"))


def candidates(root: Path) -> tuple[Candidate, ...]:
    """Staged and untracked paths from one `git status -z` call (renames split, ignored files absent)."""
    output = git(
        root, "status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames"
    )
    found: list[Candidate] = []
    for record in output.split(b"\0"):
        if len(record) < 4:
            continue
        index_status, worktree_status = record[0:1], record[1:2]
        staged = index_status in (b"A", b"M", b"R", b"C")
        untracked = index_status == b"?" and worktree_status == b"?"
        if staged or untracked:
            found.append(Candidate(to_path(record[3:]), staged=staged))
    return tuple(found)


def lfs_filtered(
    root: Path, paths: Sequence[PurePosixPath]
) -> frozenset[PurePosixPath]:
    """The paths whose `filter` attribute is `lfs`: ONE `git check-attr -z --stdin` call."""
    if not paths:
        return frozenset()
    payload = b"".join(
        str(path).encode("utf-8", "surrogateescape") + b"\0" for path in paths
    )
    reply = git(root, "check-attr", "-z", "--stdin", "filter", stdin=payload)
    fields = reply.split(b"\0")
    if fields.pop() != b"" or len(fields) != 3 * len(paths):
        msg = "unexpected `git check-attr` reply"
        raise GitError(msg)
    names, attrs, values = fields[0::3], fields[1::3], fields[2::3]
    if any(attr != b"filter" for attr in attrs):
        msg = "unexpected attribute in `git check-attr` reply"
        raise GitError(msg)
    return frozenset(
        to_path(name)
        for name, value in zip(names, values, strict=True)
        if value == LFS_FILTER
    )


def index_records(root: Path) -> dict[PurePosixPath, tuple[str, str]]:
    """Every index entry as path -> (mode, blob id), from `git ls-files -s -z` (the index, not the work tree)."""
    records: dict[PurePosixPath, tuple[str, str]] = {}
    for record in git(root, "ls-files", "-s", "-z").split(b"\0"):
        meta, sep, name = record.partition(b"\t")
        fields = meta.split(b" ")
        if not record:
            continue
        if not sep or len(fields) != 3:
            msg = "unexpected `git ls-files -s` record"
            raise GitError(msg)
        records[to_path(name)] = (fields[0].decode("ascii"), fields[1].decode("ascii"))
    return records


def index_entries(root: Path) -> dict[PurePosixPath, str]:
    """Every index entry as path -> blob id."""
    return {path: blob for path, (_, blob) in index_records(root).items()}


def _stdin_blobs(blobs: Iterable[str]) -> tuple[list[str], bytes]:
    unique = sorted(set(blobs))
    return unique, "".join(f"{blob}\n" for blob in unique).encode("ascii")


def blob_sizes(root: Path, blobs: Iterable[str]) -> dict[str, int]:
    """The stored size of each blob, from ONE `git cat-file --batch-check` call."""
    unique, stdin = _stdin_blobs(blobs)
    if not unique:
        return {}
    lines = git(root, "cat-file", "--batch-check=%(objectsize)", stdin=stdin)
    replies = lines.decode("ascii", "replace").splitlines()
    if len(replies) != len(unique) or not all(line.isdigit() for line in replies):
        msg = "unexpected `git cat-file --batch-check` reply"
        raise GitError(msg)
    return {blob: int(size) for blob, size in zip(unique, replies, strict=True)}


def blob_contents(root: Path, blobs: Iterable[str]) -> dict[str, bytes]:
    """The bytes of each blob, from ONE `git cat-file --batch` call. Callers pass only small blobs."""
    unique, stdin = _stdin_blobs(blobs)
    if not unique:
        return {}
    out = git(root, "cat-file", "--batch", stdin=stdin)
    contents: dict[str, bytes] = {}
    pos = 0
    for blob in unique:
        eol = out.find(b"\n", pos)
        header = out[pos:eol].split(b" ") if eol >= 0 else []
        if len(header) != 3 or header[0] != blob.encode() or header[1] != b"blob":
            msg = "unexpected `git cat-file --batch` reply"
            raise GitError(msg)
        if not header[2].isdigit():
            msg = "unexpected `git cat-file --batch` reply"
            raise GitError(msg)
        size = int(header[2])
        if eol + 1 + size > len(out):
            msg = "truncated `git cat-file --batch` reply"
            raise GitError(msg)
        contents[blob] = out[eol + 1 : eol + 1 + size]
        pos = eol + 2 + size
    return contents


def parse_pointer(blob: bytes) -> Pointer:
    """The one definition of a valid Git LFS pointer. Strict: exactly one `oid sha256:<64 hex>` line
    and exactly one `size <digits>` line; other keys (such as `ext-N-...`) are ignored. Raises
    PointerError with the reason; a malformed pointer is never read as size 0."""
    if len(blob) >= POINTER_MAX_BYTES:
        raise PointerError(NOT_A_POINTER)
    lines = blob.split(b"\n")
    if lines[-1] == b"":
        lines.pop()
    if not lines or lines[0] != POINTER_VERSION:
        raise PointerError(NOT_A_POINTER)
    oids = [line[len(b"oid ") :] for line in lines if line.startswith(b"oid ")]
    sizes = [line[len(b"size ") :] for line in lines if line.startswith(b"size ")]
    if len(oids) != 1 or _OID.fullmatch(oids[0]) is None:
        msg = "malformed Git LFS pointer: needs exactly one `oid sha256:<64 hex>` line"
        raise PointerError(msg)
    if len(sizes) != 1 or _SIZE.fullmatch(sizes[0]) is None:
        msg = "malformed Git LFS pointer: needs exactly one `size <digits>` line"
        raise PointerError(msg)
    return Pointer(oid=oids[0][len(b"sha256:") :].decode("ascii"), size=int(sizes[0]))


def blob_verdicts(
    root: Path, blobs: Iterable[str], stored: Mapping[str, int] | None = None
) -> dict[str, Pointer | str]:
    """Each blob as a valid Pointer or the reason it is not, in ONE batch; `stored` skips the size call."""
    unique = set(blobs)
    sizes = blob_sizes(root, unique) if stored is None else stored
    small = [blob for blob in unique if sizes[blob] < POINTER_MAX_BYTES]
    contents = blob_contents(root, small)
    verdicts: dict[str, Pointer | str] = {}
    for blob in unique:
        if blob not in contents:
            verdicts[blob] = NOT_A_POINTER
            continue
        try:
            verdicts[blob] = parse_pointer(contents[blob])
        except PointerError as error:
            verdicts[blob] = str(error)
    return verdicts


def looks_like_pointer(head: bytes) -> bool:
    """Lenient DETECTION for lfs_check: a `version ` first line and an `oid sha256:` line, so legacy
    headers are caught too. Validation is parse_pointer's job, not this one's."""
    lines = head.split(b"\n")
    return lines[0].startswith(b"version ") and any(
        line.startswith(b"oid sha256:") for line in lines[1:]
    )


def lfs_total(pointers: Iterable[Pointer | str], extra_bytes: int) -> int:
    """Sum of declared sizes of the valid pointers, plus extra bytes (work-tree files). An invalid
    pointer (a reason string) is never counted as 0 or as any size."""
    return sum(p.size for p in pointers if isinstance(p, Pointer)) + extra_bytes


def parse_argv(
    argv: Sequence[str], *, prog: str, usage: str, version: str, takes_paths: bool
) -> tuple[int | None, tuple[str, ...]]:
    """(exit code if the flags settled the run, else None; positional args). Options end at `--`; a bad
    option or an unexpected argument exits EXIT_USAGE naming it; help beats version."""
    args = list(argv)
    end = args.index("--") if "--" in args else len(args)
    head, tail = args[:end], args[end + 1 :]
    options = [arg for arg in head if arg.startswith("-")]
    positional = tuple([arg for arg in head if not arg.startswith("-")] + tail)
    unknown = next((opt for opt in options if opt not in VALID_OPTIONS), None)
    if unknown is not None:
        valid = ", ".join(VALID_OPTIONS)
        print(
            f"{prog}: unknown option '{printable(unknown)}'; valid options: {valid}",
            file=sys.stderr,
        )
        return EXIT_USAGE, ()
    if positional and not takes_paths:
        print(
            f"{prog}: unexpected argument '{printable(positional[0])}'; see --help",
            file=sys.stderr,
        )
        return EXIT_USAGE, ()
    if "-h" in options or "--help" in options:
        print(usage)
        return 0, ()
    if "--version" in options:
        print(f"{prog} {version}")
        return 0, ()
    return None, positional
