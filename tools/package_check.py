#!/usr/bin/env -S uv run --no-project --script
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Refuse a published package that carries test inputs, corpus or fuzz material.

Spec: docs/research/test-inputs.md, section 8. The member names of an artifact are listed, never extracted or
executed. The type comes from the name AND the magic bytes: a zip (`.whl`, `.zip`), a tar (`.tar`, `.tgz`,
`.tar.gz`, `.tar.xz`, `.tar.bz2`, `.crate`), or a text listing: one path per line (`cargo package --list`),
`npm pack --json`, or `npm pack --dry-run` (parsed by tools/npm_listing.py). Anything else is unsupported.

A member under `tests/inputs/`, `corpus/` or `fuzz/` (at any depth, case-insensitive, after normalising the
path) fails, and so does any member with a `..` component, or a tar link that points out of the package or
into an excluded folder. An empty listing is an error, never a clean package.

Exit codes: 0 clean; 1 one or more excluded members (each named, with the fix printed once); 2 usage error, or
an artifact that cannot be read, parsed or recognised (the message names the line or the fix). Run:
`uv run --no-project tools/package_check.py <artifact-or-listing>...`.
"""

from __future__ import annotations

import lzma
import posixpath
import sys
import tarfile
import zipfile
import zlib
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from lfs_git import EXCLUDED_ROOTS, contains, parse_argv, printable
from npm_listing import ListingError, dry_run_names, json_names

VERSION = "3"
MAX_MEMBERS = 1_000_000
ZIP_SUFFIXES = (".whl", ".zip")
TAR_SUFFIXES = (".tar", ".tgz", ".tar.gz", ".tar.xz", ".tar.bz2", ".crate")
SUPPORTED = ".whl .zip .tar .tgz .tar.gz .tar.xz .tar.bz2 .crate, or a text listing"
USAGE = (
    "usage: package_check.py <artifact-or-listing>...\n"
    "lists the members of a wheel, zip, tar, crate or text listing; extracts nothing; "
    "options: -h, --help, --version"
)
FIX = (
    'fix: exclude these members (Cargo `exclude = ["tests/inputs/**"]`, an npm `files` allowlist, '
    "pyproject excludes), or move the module out of tests/inputs/, corpus/ and fuzz/"
)
EXIT_OK = 0
EXIT_VIOLATIONS = 1
EXIT_USAGE = 2


class Unsupported(Exception):
    """The artifact is not a type this tool reads."""


@dataclass(frozen=True, slots=True)
class Member:
    """One member name, and for a tar link the target it points at ("" otherwise)."""

    name: str
    link: str = ""


def _unsupported(shown: str) -> Unsupported:
    return Unsupported(
        f"unsupported artifact {shown}; supported: {SUPPORTED}; "
        "fix: pass one of those types (a text listing is UTF-8, one path per line, no NUL bytes)"
    )


def _parts(name: str) -> tuple[str, ...]:
    return PurePosixPath(posixpath.normpath(name.replace("\\", "/"))).parts


def _excluded(name: str) -> bool:
    parts = _parts(name)
    return any(contains(parts, root) for root in EXCLUDED_ROOTS)


def _dotdot(name: str) -> bool:
    return ".." in name.replace("\\", "/").split("/")


def hit(member: Member) -> str | None:
    """Why this member must not be published, or None. Link targets are never echoed."""
    if _dotdot(member.name):
        return f"member {printable(member.name)} has a '..' component; packages must not escape their root"
    if _excluded(member.name):
        return f"member {printable(member.name)} is test input, corpus or fuzz material"
    if member.link and (_dotdot(member.link) or _excluded(member.link)):
        return f"link {printable(member.name)} points outside the package or into an excluded folder"
    return None


def classify(path: Path) -> str:
    """'zip', 'tar' or 'text', from the magic bytes, and checked against the name. Refuses a mismatch."""
    name = path.name.lower()
    shown = printable(path.name)
    with path.open("rb") as handle:
        head = handle.read(512)
    if head.startswith((b"PK\x03\x04", b"PK\x05\x06")):
        found = "zip"
    elif (
        head.startswith((b"\x1f\x8b", b"BZh", b"\xfd7zXZ\x00"))
        or head[257:262] == b"ustar"
    ):
        found = "tar"
    elif head.startswith(b"\x28\xb5\x2f\xfd"):
        raise _unsupported(shown)
    else:
        found = "text"
    wanted = (
        "zip"
        if name.endswith(ZIP_SUFFIXES)
        else "tar"
        if name.endswith(TAR_SUFFIXES)
        else None
    )
    if wanted is not None and found != wanted:
        msg = (
            f"{shown} is not a valid {wanted} archive (its bytes say otherwise); "
            "fix: rebuild it, or rename it to match its real type"
        )
        raise ListingError(msg)
    if found == "text" and b"\0" in head:
        raise _unsupported(shown)
    return found


def _capped(members: Sequence[Member]) -> list[Member]:
    if len(members) > MAX_MEMBERS:
        msg = f"more than {MAX_MEMBERS:,} members; refusing to scan"
        raise ListingError(msg)
    return list(members)


def _tar(path: Path) -> list[Member]:
    found: list[Member] = []
    with tarfile.open(path, "r:*") as archive:
        for member in archive:  # headers only: nothing is extracted
            if len(found) >= MAX_MEMBERS:
                msg = f"more than {MAX_MEMBERS:,} members; refusing to scan"
                raise ListingError(msg)
            link = member.linkname if member.issym() or member.islnk() else ""
            found.append(Member(member.name, link))
    return found


def _listing(data: bytes, shown: str) -> list[Member]:
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as error:
        raise _unsupported(shown) from error
    if "\0" in text:
        raise _unsupported(shown)
    if text.lstrip()[:1] in ("[", "{"):
        return _capped([Member(name) for name in json_names(text)])
    lines = [line.strip() for line in text.splitlines()]
    if any(line.startswith("npm notice") for line in lines):
        return _capped([Member(name) for name in dry_run_names(lines)])
    return _capped([Member(line) for line in lines if line])


def members(path: Path) -> list[Member]:
    """The member names of an artifact, read without extracting or executing anything."""
    kind = classify(path)
    try:
        if kind == "zip":
            with zipfile.ZipFile(path) as archive:
                return _capped([Member(name) for name in archive.namelist()])
        if kind == "tar":
            return _tar(path)
        return _listing(path.read_bytes(), printable(path.name))
    except (
        zipfile.BadZipFile,
        tarfile.TarError,
        zlib.error,
        lzma.LZMAError,
        EOFError,
        RecursionError,
    ) as error:
        msg = f"cannot parse {printable(path.name)} as an archive ({error.__class__.__name__}); fix: rebuild it"
        raise ListingError(msg) from error


def main(argv: Sequence[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    handled, artifacts = parse_argv(
        args, prog="package_check", usage=USAGE, version=VERSION, takes_paths=True
    )
    if handled is not None:
        return handled
    if not artifacts:
        print(
            f"package_check: give one or more artifacts or listings\n{USAGE}",
            file=sys.stderr,
        )
        return EXIT_USAGE
    hits: list[str] = []
    unreadable = False
    for artifact in artifacts:
        shown = printable(artifact)
        try:
            found = members(Path(artifact))
        except OSError as error:
            print(
                f"package_check: cannot read '{shown}': {error.strerror or type(error).__name__}",
                file=sys.stderr,
            )
            unreadable = True
            continue
        except (ListingError, Unsupported) as error:
            print(f"package_check: {error}", file=sys.stderr)
            unreadable = True
            continue
        if not found:
            print(
                f"package_check: {shown}: no members listed; an empty artifact is refused, not clean",
                file=sys.stderr,
            )
            unreadable = True
            continue
        for member in found:
            reason = hit(member)
            if reason is not None:
                hits.append(f"  X {shown}: {reason}")
    if unreadable:
        return EXIT_USAGE
    if hits:
        print(
            f"package_check: {len(hits)} excluded member(s):\n" + "\n".join(hits),
            file=sys.stderr,
        )
        print(FIX, file=sys.stderr)
        return EXIT_VIOLATIONS
    print(
        f"package_check: OK ({len(artifacts)} artifact(s) checked, no test input, corpus or fuzz member)"
    )
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main())
