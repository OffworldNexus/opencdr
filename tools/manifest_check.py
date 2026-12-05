#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Check the test-input provenance manifests against every file under tests/inputs/.

Spec: docs/research/test-inputs.md, sections 6 to 8; the per-entry rules are in tools/manifest_rules.py.
Every file that git knows under tests/inputs/ (index entries and untracked files) needs exactly one entry,
except the exempt files: README.md, NOTICE.md, *.toml, licenses/*.txt, gen/*.py and zero-byte hidden files.
Only regular files count: a symbolic link (mode 120000), a submodule (mode 160000) or a symlink in the work
tree is refused. Sizes of indexed files come from the index; untracked files are sized from the work tree.
An accepted entry's sha256 must equal the LFS pointer oid in the index (LFS files) or the sha256 of the real
bytes in the work tree (other files). Every provenance.toml under tests/inputs is read and no other file: the example
is not. A manifest sits in its format directory (tests/inputs/valid/<format>/ or tests/inputs/wild/<format>/), and each
entry's name lies under that directory, so every file has exactly one entry in exactly one manifest.

Only field names, entry names and paths are printed. Never file bytes, never metadata values.

Exit codes: 0 consistent; 1 violations (listed on stderr, each naming the entry and the field); 2 usage error,
a manifest that cannot be read (for example, it nests too deeply), or the repository cannot be inspected.
Run: `uv run --no-project tools/manifest_check.py [tests/inputs]`.
"""

from __future__ import annotations

import hashlib
import sys
import tomllib
from collections.abc import Mapping, Sequence
from pathlib import Path, PurePosixPath
from typing import Any

from lfs_git import (
    INPUTS_ROOT,
    POINTER_MAX_BYTES,
    GitError,
    Pointer,
    PointerError,
    blob_sizes,
    blob_verdicts,
    candidates,
    index_records,
    lfs_filtered,
    looks_like_pointer,
    parse_argv,
    parse_pointer,
    printable,
    repository_root,
    starts_with,
)
from manifest_rules import MANIFEST_NAME, EntryRules, Violation, exempt, manifest_dir

VERSION = "3"
REGULAR_MODES = ("100644", "100755")
USAGE = (
    "usage: manifest_check.py [tests/inputs]\n"
    "checks the provenance manifests against every file under tests/inputs/; "
    "the only path it takes is tests/inputs"
)
EXIT_OK = 0
EXIT_VIOLATIONS = 1
EXIT_USAGE = 2


class ManifestUnreadable(Exception):
    """A manifest cannot be read, for example because it nests too deeply to parse."""


def _worktree_verdict(path: Path, lfs: bool) -> Pointer | str:
    """A work-tree file as Pointer(sha256 of its real bytes, size), or the reason it cannot be one. An LFS
    file that is a pointer contributes its declared oid; anything else is hashed as it is."""
    try:
        with path.open("rb") as handle:
            head = handle.read(POINTER_MAX_BYTES)
            if lfs and looks_like_pointer(head):
                if len(head) >= POINTER_MAX_BYTES:
                    return "malformed Git LFS pointer: too large"
                try:
                    return parse_pointer(head)
                except PointerError as error:
                    return str(error)
            digest = hashlib.sha256(head)
            size = len(head)
            for chunk in iter(lambda: handle.read(1 << 20), b""):
                digest.update(chunk)
                size += len(chunk)
    except OSError as error:
        return error.strerror or "cannot be read"
    return Pointer(oid=digest.hexdigest(), size=size)


def _load_manifests(
    root: Path, inputs: Path
) -> tuple[list[tuple[str, str, dict[str, Any]]], list[Violation]]:
    """(label, manifest path relative to tests/inputs/, record) for every [[file]] table."""
    records: list[tuple[str, str, dict[str, Any]]] = []
    violations: list[Violation] = []
    for manifest in sorted(inputs.rglob(MANIFEST_NAME)):
        rel = manifest.relative_to(inputs).as_posix()
        label = f"tests/inputs/{rel}"
        if manifest.is_symlink():
            violations.append(
                Violation(
                    label, "path", "symbolic link refused: commit the manifest itself"
                )
            )
            continue
        if manifest_dir(rel) is None:
            violations.append(
                Violation(
                    label,
                    "path",
                    f"a manifest belongs at tests/inputs/valid/<format>/{MANIFEST_NAME} "
                    f"or tests/inputs/wild/<format>/{MANIFEST_NAME}",
                )
            )
        try:
            with manifest.open("rb") as handle:
                data = tomllib.load(handle)
        except RecursionError as error:
            raise ManifestUnreadable(
                f"{label}: nests too deeply; flatten it"
            ) from error
        except (OSError, ValueError) as error:
            violations.append(Violation(label, "toml", f"not readable TOML: {error}"))
            continue
        items = data.get("file", [])
        if not isinstance(items, list) or not all(
            isinstance(item, dict) for item in items
        ):
            violations.append(
                Violation(label, "file", "[[file]] must be an array of tables")
            )
            continue
        records.extend(
            (f"{label} file[{i}]", rel, item) for i, item in enumerate(items)
        )
    return records, violations


def _listed(
    root: Path, entries: Mapping[PurePosixPath, str]
) -> dict[PurePosixPath, bool]:
    """Every path under tests/inputs/ that git knows: index entries (True) and untracked files (False)."""
    found = {p: True for p in entries if starts_with(p.parts, INPUTS_ROOT)}
    for cand in candidates(root):
        if not cand.staged and starts_with(cand.path.parts, INPUTS_ROOT):
            found.setdefault(cand.path, False)
    return found


def _untracked_size(path: Path) -> int:
    return path.stat().st_size if path.is_file() else 1


def inspect(root: Path, inputs: Path) -> tuple[tuple[Violation, ...], int, int]:
    """Every violation, the number of manifest entries and the number of files checked."""
    records = index_records(root)
    entries = {path: blob for path, (_, blob) in records.items()}
    manifests, violations = _load_manifests(root, inputs)
    listed = _listed(root, entries)
    indexed_regular = [
        p for p, indexed in listed.items() if indexed and records[p][0] in REGULAR_MODES
    ]
    stored = blob_sizes(root, [entries[p] for p in indexed_regular])
    kept: list[PurePosixPath] = []
    for path in sorted(listed):
        rel = PurePosixPath(*path.parts[len(INPUTS_ROOT) :]).as_posix()
        if path.name.casefold() == ".gitattributes":
            violations.append(
                Violation(
                    rel,
                    "path",
                    ".gitattributes is refused under tests/inputs/: attributes belong at the repository root",
                )
            )
            continue
        if listed[path] and records[path][0] not in REGULAR_MODES:
            mode = records[path][0]
            violations.append(
                Violation(
                    rel, "path", f"index mode {mode} is refused: commit a regular file"
                )
            )
            continue
        if (root / path).is_symlink():
            violations.append(
                Violation(
                    rel,
                    "path",
                    "symbolic link refused under tests/inputs/: commit the file itself",
                )
            )
            continue
        size = stored[entries[path]] if listed[path] else _untracked_size(root / path)
        if not exempt(PurePosixPath(rel), size):
            kept.append(path)
    tracked = lfs_filtered(root, kept)
    by_blob = blob_verdicts(
        root, {entries[p] for p in kept if listed[p] and p in tracked}, stored
    )
    files: dict[str, Pointer | str] = {}
    for path in kept:
        rel = PurePosixPath(*path.parts[len(INPUTS_ROOT) :]).as_posix()
        if listed[path] and path in tracked:
            files[rel] = by_blob[entries[path]]
        elif (root / path).exists():
            files[rel] = _worktree_verdict(root / path, lfs=path in tracked)
        else:
            violations.append(
                Violation(
                    rel,
                    "name",
                    "listed in the index but missing from the work tree; restore it",
                )
            )
    names: set[str] = set()
    folded: set[str] = set()
    for where, manifest, record in manifests:
        name = record.get("name")
        if isinstance(name, str):
            if name.casefold() in folded:
                violations.append(
                    Violation(
                        name, "name", "duplicate entry (names are compared casefolded)"
                    )
                )
            names.add(name)
            folded.add(name.casefold())
        violations.extend(EntryRules(where, manifest, record, files, inputs).run())
    for name in sorted(set(files) - names):
        reason = (
            "file under tests/inputs/ has no manifest entry: add one to its provenance.toml, "
            "or make it an exempt file (README.md, NOTICE.md, *.toml, licenses/*.txt, gen/*.py)"
        )
        violations.append(Violation(name, "name", reason))
    return tuple(violations), len(manifests), len(files)


def main(argv: Sequence[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    handled, positional = parse_argv(
        args, prog="manifest_check", usage=USAGE, version=VERSION, takes_paths=True
    )
    if handled is not None:
        return handled
    try:
        root = repository_root(Path.cwd())
    except GitError as error:
        if "not a git repository" in str(error).lower():
            detail = "not inside a git checkout; run manifest_check from inside the OpenCDR checkout"
        else:
            detail = printable(str(error))
        print(f"manifest_check: {detail}", file=sys.stderr)
        return EXIT_USAGE
    inputs = root.joinpath(*INPUTS_ROOT)
    if len(positional) > 1:
        print(
            "manifest_check: takes at most one path, tests/inputs; see --help",
            file=sys.stderr,
        )
        return EXIT_USAGE
    if positional and (Path.cwd() / positional[0]).resolve() != inputs.resolve():
        shown = printable(positional[0])
        print(
            f"manifest_check: cannot check '{shown}': only tests/inputs can be checked",
            file=sys.stderr,
        )
        return EXIT_USAGE
    try:
        violations, entry_count, file_count = inspect(root, inputs)
    except ManifestUnreadable as error:
        print(f"manifest_check: cannot read {printable(str(error))}", file=sys.stderr)
        return EXIT_USAGE
    except RecursionError:
        print(
            "manifest_check: a manifest nests too deeply to read; flatten it",
            file=sys.stderr,
        )
        return EXIT_USAGE
    except (GitError, OSError) as error:
        print(
            f"manifest_check: cannot inspect: {printable(str(error))}", file=sys.stderr
        )
        return EXIT_USAGE
    if violations:
        lines = [f"manifest_check: {len(violations)} violation(s):"]
        lines.extend(
            f"  X {printable(v.label)}: field {v.field}: {printable(v.reason)}"
            for v in violations
        )
        print("\n".join(lines), file=sys.stderr)
        return EXIT_VIOLATIONS
    if entry_count == 0 and file_count == 0:
        print(
            "manifest_check: OK (0 manifest entries, 0 files: tests/inputs holds no media)"
        )
    else:
        noun = "entry" if entry_count == 1 else "entries"
        print(
            f"manifest_check: OK ({entry_count} manifest {noun}, {file_count} file(s) checked)"
        )
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
