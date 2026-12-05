"""The rules one provenance entry must meet, shared by tools/manifest_check.py.

Spec: docs/research/test-inputs.md, sections 6 to 8. Field and entry names are reported; file bytes and metadata
values never are. A digest or size appears only as the fix for a mismatch.
"""

from __future__ import annotations

import datetime
import os
import re
import stat
from collections.abc import Mapping
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import Any

from lfs_git import Pointer

STATUSES = ("accepted", "provisional", "pending", "rejected")
CLASSES = ("generated", "wild")
MANIFEST_NAME = "provenance.toml"
ROOTS = ("valid", "wild")
ROOT_FOR_CLASS = {"generated": "valid", "wild": "wild"}
# The licence allow-list (CONTRIBUTING.md, Licence rules; tests/inputs/wild/README.md).
# fmt: off
LICENCES = frozenset((
    "CC0 1.0 Universal", "Public Domain", "PNG Reference Library License v2", "MIT",
    "BSD-2-Clause", "BSD-3-Clause", "Apache-2.0", "ISC", "Zlib", "Self-made",
    "PngSuite Licence", "ICC no-change grant",
))
ICC_GRANT = "ICC no-change grant"  # the file must be byte-identical to its upstream (modified = false)
# fmt: on
LICENCE_MAX_BYTES = 64 * 1024
HEX64 = re.compile(r"[0-9a-f]{64}")
DATE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")
NOT_ACCEPTED_WITH_FILE = 'with a committed file; set status = "accepted" with sha256 and bytes, or remove the file'


@dataclass(frozen=True, slots=True)
class Violation:
    """One entry (or file) and the field that breaks a rule."""

    label: str
    field: str
    reason: str


def manifest_dir(manifest: str) -> str | None:
    """The format directory a manifest covers: "valid/png" for valid/png/provenance.toml, else None.

    One manifest per format directory: tests/inputs/valid/<format>/ (generated) or tests/inputs/wild/<format>/ (wild).
    """
    parts = PurePosixPath(manifest).parts
    if len(parts) == 3 and parts[0] in ROOTS and parts[2] == MANIFEST_NAME:
        return f"{parts[0]}/{parts[1]}"
    return None


def exempt(rel: PurePosixPath, size: int) -> bool:
    """No manifest entry needed: README, NOTICE, *.toml, licenses/*.txt, gen/*.py, zero-byte hidden."""
    if any(part.startswith(".") for part in rel.parts):
        return size == 0
    folders = rel.parts[:-1]
    return (
        rel.name in ("README.md", "NOTICE.md")
        or rel.name.endswith(".toml")
        or ("licenses" in folders and rel.name.endswith(".txt"))
        or ("gen" in folders and rel.name.endswith(".py"))
    )


def _is_hex(value: object) -> bool:
    return isinstance(value, str) and HEX64.fullmatch(value) is not None


def _nonempty(value: object) -> bool:
    return isinstance(value, str) and value.strip() != ""


def _records(value: object, fields: tuple[tuple[str, type], ...]) -> bool:
    """A list of tables, each holding the named fields with the given types."""
    return isinstance(value, list) and all(
        isinstance(item, dict)
        and all(isinstance(item.get(key), kind) for key, kind in fields)
        for item in value
    )


def safe_name(name: str) -> bool:
    """A relative, non-escaping path."""
    path = PurePosixPath(name)
    return (
        bool(name)
        and not path.is_absolute()
        and ".." not in path.parts
        and "\\" not in name
    )


def licence_problem(inputs: Path, name: str) -> str | None:
    """Why `name` is not a plain-text licence file under licenses/, or None. Each component is lstat-ed."""
    if not safe_name(name) or "licenses" not in PurePosixPath(name).parts[:-1]:
        return "must be a relative path to a file under a licenses/ folder"
    current = inputs
    try:
        for part in PurePosixPath(name).parts:
            current = current / part
            mode = os.lstat(current).st_mode
            if stat.S_ISLNK(mode):
                return "is a symbolic link; commit the licence text itself"
        if not stat.S_ISREG(mode):
            return "is not a regular file under tests/inputs/"
        if os.lstat(current).st_size > LICENCE_MAX_BYTES:
            return "is larger than 64 KiB; a licence text is short"
        data = current.read_bytes()
        data.decode("utf-8")
    except OSError:
        return "is missing under tests/inputs/"
    except UnicodeDecodeError:
        return "is not UTF-8 text"
    return "contains NUL bytes; it is not plain text" if b"\0" in data else None


def _fetch_date_ok(value: object) -> bool:
    """An unquoted TOML date (tomllib has range-checked it), or a quoted YYYY-MM-DD with a real date."""
    if type(value) is datetime.date:
        return True
    if not (isinstance(value, str) and DATE.fullmatch(value)):
        return False
    try:
        datetime.date.fromisoformat(value)
    except ValueError:
        return False
    return True


class EntryRules:
    """The rules for one [[file]] entry. `manifest` is the manifest path relative to tests/inputs/."""

    def __init__(
        self,
        where: str,
        manifest: str,
        entry: dict[str, Any],
        files: Mapping[str, Pointer | str],
        inputs: Path,
    ) -> None:
        name = entry.get("name")
        self.entry = entry
        self.name = name if isinstance(name, str) else ""
        self.label = self.name or where
        self.manifest = manifest
        self.files = files
        self.inputs = inputs
        self.cls = entry.get("class")
        self.accepted = entry.get("status") == "accepted"
        self.found: list[Violation] = []

    def bad(self, field: str, reason: str) -> None:
        self.found.append(Violation(self.label, field, reason))

    def run(self) -> list[Violation]:
        self._identity()
        self._hashes()
        self._licence()
        self._provenance()
        self._privacy()
        self._file()
        return self.found

    def _identity(self) -> None:
        if not safe_name(self.name):
            self.bad(
                "name", 'must be relative under tests/inputs/, e.g. "wild/png/x.png"'
            )
        home = manifest_dir(self.manifest)
        if self.cls not in CLASSES:
            self.bad("class", 'must be "generated" or "wild"')
        elif home is not None:
            root = ROOT_FOR_CLASS[self.cls]
            if not home.startswith(f"{root}/"):
                self.bad(
                    "class",
                    f"{self.cls} entries belong in tests/inputs/{root}/<format>/{MANIFEST_NAME}",
                )
        if home is not None and not (
            self.name == home or self.name.startswith(f"{home}/")
        ):
            self.bad(
                "name",
                f"must lie under tests/inputs/{home}/, the format directory of this manifest",
            )
        if not _nonempty(self.entry.get("kind")):
            self.bad("kind", 'must be a non-empty string, e.g. "png"')
        if self.entry.get("status") not in STATUSES:
            self.bad("status", "must be accepted, provisional, pending or rejected")

    def _hashes(self) -> None:
        sha = self.entry.get("sha256")
        upstream = self.entry.get("sha256_upstream")
        if not (_is_hex(sha) or (sha == "" and not self.accepted)):
            self.bad("sha256", "must be 64 lowercase hex (empty only if not accepted)")
        if self.cls == "generated":
            upstream_ok = upstream == "" or _is_hex(upstream)
        else:
            upstream_ok = _is_hex(upstream) or (upstream == "" and not self.accepted)
        if not upstream_ok:
            self.bad(
                "sha256_upstream", "needs 64 lowercase hex (empty only for generated)"
            )
        modified = self.entry.get("modified")
        if not isinstance(modified, bool):
            self.bad("modified", "must be true or false")
        elif modified is False:
            if _is_hex(upstream) and _is_hex(sha) and sha != upstream:
                self.bad(
                    "modified",
                    "modified = false but sha256 differs from sha256_upstream",
                )
            elif self.cls == "wild" and not _is_hex(upstream):
                self.bad("modified", "modified = false needs sha256_upstream")
        size = self.entry.get("bytes")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0:
            self.bad("bytes", "must be a non-negative integer")

    def _licence(self) -> None:
        licence = self.entry.get("licence")
        if not isinstance(licence, str) or licence not in LICENCES:
            self.bad(
                "licence",
                "not on the licence allow-list (CONTRIBUTING.md, Licence rules)",
            )
        elif self.cls == "wild" and licence == "Self-made":
            self.bad(
                "licence",
                'class "wild" cannot be "Self-made": use a licence with its text',
            )
        if licence == ICC_GRANT and self.entry.get("modified") is not False:
            self.bad(
                "modified",
                'licence "ICC no-change grant" covers unchanged files only: modified = false',
            )
        licence_file = self.entry.get("licence_file", "")
        if not isinstance(licence_file, str):
            self.bad("licence_file", "must be a string")
        elif not licence_file:
            if self.accepted:
                self.bad(
                    "licence_file",
                    "accepted entries need a licence file under licenses/",
                )
        elif (problem := licence_problem(self.inputs, licence_file)) is not None:
            self.bad("licence_file", problem)

    def _provenance(self) -> None:
        if self.accepted or self.cls == "wild":
            source = self.entry.get("source_url")
            if not _nonempty(self.entry.get("author")):
                self.bad("author", "needs a non-empty author")
            if not (isinstance(source, str) and source.startswith("https://")):
                self.bad("source_url", "needs an https source_url")
        origin = self.entry.get("origin")
        if self.cls == "wild" and not (
            isinstance(origin, str) and origin.startswith("https://")
        ):
            self.bad("origin", "needs an https origin: the page the file came from")
        if self.cls == "wild" and not _fetch_date_ok(self.entry.get("fetched")):
            self.bad(
                "fetched",
                'needs a real date: fetched = 2026-12-05 (unquoted, or "YYYY-MM-DD")',
            )
        if self.accepted and not _nonempty(self.entry.get("decoded_by")):
            self.bad(
                "decoded_by", "accepted entries need the decoder that checked them"
            )
        if self.cls == "generated" and not _nonempty(self.entry.get("generator")):
            self.bad("generator", 'generated entries need a generator, e.g. "stdlib"')

    def _privacy(self) -> None:
        personal = self.entry.get("personal_data")
        if not isinstance(personal, bool):
            self.bad("personal_data", "must be true or false")
        elif personal and self.accepted:
            self.bad(
                "personal_data", "an accepted entry must have personal_data = false"
            )
        if not _records(
            self.entry.get("privacy_removed"), (("chunk", str), ("bytes", int))
        ):
            self.bad("privacy_removed", "must be a list of {chunk, bytes} tables")
        if not _records(
            self.entry.get("metadata_allowlist"), (("chunk", str), ("reason", str))
        ):
            self.bad("metadata_allowlist", "must be a list of {chunk, reason} tables")

    def _file(self) -> None:
        present = self.name in self.files
        if not self.accepted:
            if present:
                self.bad("status", NOT_ACCEPTED_WITH_FILE)
            return
        if not present:
            self.bad(
                "name",
                "accepted entry has no file under tests/inputs/ (commit it or change status)",
            )
            return
        verdict = self.files[self.name]
        if isinstance(verdict, str):
            self.bad("sha256", f"cannot be checked: {verdict}")
            return
        if self.entry.get("sha256") != verdict.oid:
            self.bad(
                "sha256", f"does not match the file; its real sha256 is {verdict.oid}"
            )
        if self.entry.get("bytes") != verdict.size:
            self.bad(
                "bytes",
                f"does not match the file; its real size is {verdict.size} bytes",
            )
