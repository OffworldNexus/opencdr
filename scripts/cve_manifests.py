# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Corpus manifests of the CVE ledger: discovery and validation of corpus/<class>/<slug>/cve.toml
against skill cve-corpus.

Corpus paths are untrusted. Symlinks are refused, a manifest is read at most 64 KiB, the TOML
parser's failures (syntax, depth, overflow) become `CVE_MANIFEST_TOML`, and the input named by
`file` must be a plain file directly in the entry directory whose extension matches `format`.
The input is hashed and sized in chunks, never decoded, and its magic bytes are not checked:
hostile entries are malformed on purpose. Pointer files are `make inputs-check`'s job.

`covered` in the ledger therefore means linked and well-formed, not proven: the outcome oracle proves.
"""

from __future__ import annotations

import hashlib
import re
import tomllib
from pathlib import Path

from cve_expect_code import check as check_expect
from cve_model import (
    BUG_CLASSES,
    CLASSES,
    EXPECTS,
    REF_RE,
    REPRODUCERS,
    Manifest,
    Problem,
)
from cve_policy import check as check_policy
from cve_policy import freeze

MAX_MANIFEST_BYTES = 64 * 1024
HASH_CHUNK_BYTES = 1 << 20
MAX_ROWS = 8
TOOLING_PREFIXES = (".", "_")
SLUG_NAME_RE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]*")
SHA256_RE = re.compile(r"[0-9a-f]{64}")
# A manifest id is the verified CVE id (a bare CVE-YYYY-N, optionally with a slug) or a class slug.
MANIFEST_ID_RE = re.compile(
    r"CVE-[0-9]{4}-[0-9]{4,}(?:-[a-z0-9]+)*|class(?:-[a-z0-9]+)+"
)
# The format vocabulary, and the file extensions each format's input may carry.
MANIFEST_FORMATS: dict[str, tuple[str, ...]] = {
    "png": (".png",),
    "apng": (".apng", ".png"),
    "jpeg": (".jpg", ".jpeg"),
    "gif": (".gif",),
    "webp": (".webp",),
    "bmp": (".bmp",),
    "tiff": (".tif", ".tiff"),
    # Identified and refused, never decoded (corpus family `identify`).
    "jp2": (".jp2", ".jpx", ".jpm", ".jph"),
    "j2k": (".j2k", ".j2c", ".jpc"),
    "cr2": (".cr2",),
    "cr3": (".cr3",),
    "crw": (".crw",),
    "orf": (".orf",),
    "rw2": (".rw2",),
    "raf": (".raf",),
    "mrw": (".mrw",),
    "x3f": (".x3f",),
    "svg": (".svg",),
}
REQUIRED = (
    "id",
    "class",
    "format",
    "title",
    "affected",
    "sources",
    "bug_class",
    "reproducer",
    "expect",
    "canary",
    "must_not_contain",
    "max_memory_mb",
    "max_fuel",
    "file",
    "sha256",
    "bytes",
)
FIELD_TYPES: dict[str, type] = {
    "id": str,
    "class": str,
    "title": str,
    "affected": str,
    "bug_class": str,
    "reproducer": str,
    "expect": str,
    "canary": str,
    "analogue_note": str,
    "format": str,
    "family": str,
    "file": str,
    "sha256": str,
    "bytes": int,
    "rows": list,
    "sources": list,
    "must_not_contain": list,
    "must_contain": list,
    "max_memory_mb": int,
    "max_fuel": int,
    "policy": dict,
    "expect_code": str,
    "expect_input_format": str,
}


def discover(root: Path, corpus: Path, problems: list[Problem]) -> list[Manifest]:
    """Every corpus/<class>/<slug>/cve.toml that passes its own checks."""
    base = root / corpus
    if base.is_symlink():
        problems.append(
            Problem(
                "CVE_MANIFEST_SYMLINK",
                f"{str(corpus)!r}: a symlinked corpus root is refused",
            )
        )
        return []
    found: list[Manifest] = []
    for class_dir in _subdirs(base, str(corpus), problems):
        if class_dir.name == "fuzz":
            continue
        if class_dir.name not in CLASSES:
            problems.append(
                Problem(
                    "CVE_CORPUS_CLASS",
                    f"corpus/{class_dir.name!r}: not a media class ({', '.join(CLASSES)})",
                )
            )
            continue
        for entry in _subdirs(class_dir, f"corpus/{class_dir.name}", problems):
            if not SLUG_NAME_RE.fullmatch(entry.name):
                problems.append(
                    Problem(
                        "CVE_MANIFEST_DIRNAME",
                        f"corpus/{class_dir.name}/{entry.name!r}: a directory name is letters, digits, '.', '_' and '-'",
                    )
                )
                continue
            if (entry / "cve.toml").is_symlink():
                problems.append(
                    Problem(
                        "CVE_MANIFEST_SYMLINK",
                        f"corpus/{class_dir.name}/{entry.name!r}/cve.toml: a symlinked manifest is refused",
                    )
                )
                continue
            if not (entry / "cve.toml").is_file():
                problems.append(
                    Problem(
                        "CVE_MANIFEST_MISSING_FILE",
                        f"corpus/{class_dir.name}/{entry.name!r}/: no cve.toml",
                    )
                )
                continue
            before = len(problems)
            manifest = load_manifest(class_dir.name, entry, problems)
            # An entry that is not well-formed covers nothing: only error-free manifests are linked.
            if manifest is not None and len(problems) == before:
                found.append(manifest)
    return found


def load_manifest(cls: str, entry: Path, problems: list[Problem]) -> Manifest | None:
    rel = f"corpus/{cls}/{entry.name!r}/cve.toml"
    data = _parse(entry / "cve.toml", rel, problems)
    if data is None:
        return None
    _check_fields(rel, cls, data, problems)
    _check_generator(entry, rel, data, problems)
    _check_input(entry, rel, data, problems)
    rows = _rows(rel, data, problems)
    ident, fmt, sources = data.get("id"), data.get("format"), data.get("sources")
    if rows is None or not isinstance(ident, str) or not isinstance(fmt, str):
        return None
    return Manifest(
        cls,
        rel,
        rows,
        fmt.lower(),
        tuple(s for s in sources if isinstance(s, str))
        if isinstance(sources, list)
        else (),
        ident,
        freeze(data.get("policy")),
        expect_code=str(data.get("expect_code", "")),
        expect_input_format=str(data.get("expect_input_format", "")),
    )


def _rows(
    rel: str, data: dict[str, object], problems: list[Problem]
) -> tuple[str, ...] | None:
    value = data.get("rows")
    if not isinstance(value, list) or not value:
        problems.append(
            Problem(
                "CVE_MANIFEST_NO_ROWS",
                f"{rel}: field 'rows' must list the curated Refs this entry proves",
            )
        )
        return None
    if len(value) > MAX_ROWS:
        problems.append(
            Problem(
                "CVE_MANIFEST_ROWS_TOO_MANY",
                f"{rel}: field 'rows' lists more than {MAX_ROWS} Refs",
            )
        )
        return None
    if not all(isinstance(ref, str) and REF_RE.fullmatch(ref) for ref in value):
        problems.append(
            Problem(
                "CVE_MANIFEST_VALUE",
                f"{rel}: field 'rows' entries must be Refs such as P03",
            )
        )
        return None
    if len(set(value)) != len(value):
        problems.append(
            Problem("CVE_MANIFEST_VALUE", f"{rel}: field 'rows' lists a Ref twice")
        )
        return None
    return tuple(value)


def _check_generator(
    entry: Path, rel: str, data: dict[str, object], problems: list[Problem]
) -> None:
    gen = entry / "gen.py"
    if gen.is_symlink():
        problems.append(
            Problem(
                "CVE_MANIFEST_SYMLINK",
                f"{rel}: the generator gen.py is a symlink, refused",
            )
        )
    elif data.get("reproducer") == "generator" and not gen.is_file():
        problems.append(
            Problem(
                "CVE_MANIFEST_MISSING_FILE",
                f"{rel}: reproducer = generator needs gen.py beside it",
            )
        )


def _check_input(
    entry: Path, rel: str, data: dict[str, object], problems: list[Problem]
) -> None:
    """`file` is the input beside cve.toml; `sha256` and `bytes` must match it. A missing `file`
    is reported as a missing field by `_check_fields`."""
    name = data.get("file")
    if not isinstance(name, str):
        return
    if not SLUG_NAME_RE.fullmatch(name):
        problems.append(
            Problem(
                "CVE_MANIFEST_FILE",
                f"{rel}: field 'file' must be a plain name directly in the entry directory",
            )
        )
        return
    fmt = data.get("format")
    if (
        isinstance(fmt, str)
        and fmt.lower() in MANIFEST_FORMATS
        and Path(name).suffix.lower() not in MANIFEST_FORMATS[fmt.lower()]
    ):
        problems.append(
            Problem(
                "CVE_MANIFEST_FORMAT_FILE",
                f"{rel}: the extension of field 'file' does not match field 'format'",
            )
        )
    path = entry / name
    if path.is_symlink():
        problems.append(
            Problem(
                "CVE_MANIFEST_SYMLINK", f"{rel}: field 'file' names a symlink, refused"
            )
        )
        return
    if not path.is_file():
        problems.append(
            Problem(
                "CVE_MANIFEST_FILE",
                f"{rel}: field 'file' names no regular file in the entry directory",
            )
        )
        return
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(HASH_CHUNK_BYTES), b""):
            digest.update(chunk)
    size = path.stat().st_size
    expected_size = data.get("bytes")
    if (
        isinstance(expected_size, int)
        and not isinstance(expected_size, bool)
        and expected_size != size
    ):
        problems.append(
            Problem(
                "CVE_MANIFEST_BYTES_MISMATCH",
                f"{rel}: field 'bytes' differs from the file's size",
            )
        )
    expected_hash = data.get("sha256")
    if isinstance(expected_hash, str) and expected_hash != digest.hexdigest():
        problems.append(
            Problem(
                "CVE_MANIFEST_SHA256_MISMATCH",
                f"{rel}: field 'sha256' differs from the file's digest",
            )
        )


def _parse(path: Path, rel: str, problems: list[Problem]) -> dict[str, object] | None:
    with path.open("rb") as handle:
        raw = handle.read(MAX_MANIFEST_BYTES + 1)
    if len(raw) > MAX_MANIFEST_BYTES:
        problems.append(
            Problem(
                "CVE_MANIFEST_TOO_BIG",
                f"{rel}: over {MAX_MANIFEST_BYTES // 1024} KiB; a manifest is far smaller",
            )
        )
        return None
    try:
        return tomllib.loads(raw.decode("utf-8"))
    except (UnicodeDecodeError, ValueError, OverflowError, RecursionError):
        problems.append(
            Problem(
                "CVE_MANIFEST_TOML", f"{rel}: not UTF-8 TOML that the parser accepts"
            )
        )
        return None


def _holds_manifest(directory: Path) -> bool:
    manifest = directory / "cve.toml"
    return manifest.is_symlink() or manifest.exists()


def _subdirs(path: Path, rel: str, problems: list[Problem]) -> list[Path]:
    """The entry directories. A tooling directory ('.' or '_' prefix) is skipped, unless it holds
    a cve.toml: then it is an error, because a hidden entry would never be checked."""
    if not path.is_dir():
        return []
    found: list[Path] = []
    for child in sorted(path.iterdir()):
        if child.name.startswith(TOOLING_PREFIXES):
            if _holds_manifest(child):
                problems.append(
                    Problem(
                        "CVE_MANIFEST_HIDDEN",
                        f"{rel}/{child.name!r}: a directory beginning with '.' or '_' holds a cve.toml; rename it to a slug",
                    )
                )
            continue
        if child.is_symlink():
            problems.append(
                Problem(
                    "CVE_MANIFEST_SYMLINK",
                    f"{rel}/{child.name!r}: a symlinked directory is refused",
                )
            )
        elif child.is_dir():
            found.append(child)
    return found


def _check_fields(
    rel: str, cls: str, data: dict[str, object], problems: list[Problem]
) -> None:
    unknown = set(data) - set(FIELD_TYPES)
    if unknown:
        problems.append(
            Problem(
                "CVE_MANIFEST_UNKNOWN_FIELD",
                f"{rel}: {len(unknown)} field(s) outside the schema of skill cve-corpus",
            )
        )
    for name in REQUIRED:
        if name not in data:
            problems.append(
                Problem(
                    "CVE_MANIFEST_MISSING_FIELD", f"{rel}: field '{name}' is required"
                )
            )
    for name, value in data.items():
        expected = FIELD_TYPES.get(name)
        if expected is None:
            continue
        wrong = isinstance(value, bool) or not isinstance(value, expected)
        if expected is list and not wrong:
            wrong = not all(isinstance(item, str) for item in value)
        if wrong:
            problems.append(
                Problem(
                    "CVE_MANIFEST_FIELD_TYPE",
                    f"{rel}: field '{name}' has the wrong type",
                )
            )
        elif expected is dict:
            problems.extend(check_policy(rel, value))
    _check_values(rel, cls, data, problems)
    problems.extend(check_expect(rel, data))


def _check_values(
    rel: str, cls: str, data: dict[str, object], problems: list[Problem]
) -> None:
    def bad(code: str, message: str) -> None:
        problems.append(Problem(code, f"{rel}: {message}"))

    text = {name: value for name, value in data.items() if isinstance(value, str)}
    sources = data.get("sources")
    if isinstance(sources, list) and not (
        sources
        and all(
            isinstance(s, str) and s.startswith(("http://", "https://"))
            for s in sources
        )
    ):
        bad("CVE_MANIFEST_VALUE", "field 'sources' needs at least one http(s) URL")
    if "class" in text and text["class"] != cls:
        bad("CVE_MANIFEST_CLASS", "field 'class' must match its corpus class directory")
    if "bug_class" in text and text["bug_class"] not in BUG_CLASSES:
        bad(
            "CVE_MANIFEST_VALUE",
            "field 'bug_class' is not in the shared bug-class list",
        )
    if "reproducer" in text and text["reproducer"] not in REPRODUCERS:
        bad(
            "CVE_MANIFEST_VALUE",
            "field 'reproducer' must be generator, fixture or structural-analogue",
        )
    if "expect" in text and text["expect"] not in EXPECTS:
        bad("CVE_MANIFEST_VALUE", "field 'expect' must be rejected, disarmed or either")
    if "id" in text and not MANIFEST_ID_RE.fullmatch(text["id"]):
        bad("CVE_MANIFEST_VALUE", "field 'id' must be a CVE id or a class slug")
    if "sha256" in text and not SHA256_RE.fullmatch(text["sha256"]):
        bad("CVE_MANIFEST_VALUE", "field 'sha256' must be 64 lowercase hex digits")
    if "format" in text and text["format"].lower() not in MANIFEST_FORMATS:
        bad(
            "CVE_MANIFEST_VALUE",
            f"field 'format' must be one of {', '.join(MANIFEST_FORMATS)}",
        )
    if text.get("reproducer") == "structural-analogue" and not text.get(
        "analogue_note"
    ):
        bad(
            "CVE_MANIFEST_MISSING_FIELD",
            "field 'analogue_note' is required for structural-analogue",
        )
    for name in ("max_memory_mb", "max_fuel"):
        value = data.get(name)
        if isinstance(value, int) and not isinstance(value, bool) and value <= 0:
            bad("CVE_MANIFEST_VALUE", f"field '{name}' must be a positive integer")
    size = data.get("bytes")
    if isinstance(size, int) and not isinstance(size, bool) and size < 0:
        bad("CVE_MANIFEST_VALUE", "field 'bytes' must not be negative")
    must = data.get("must_contain")
    if isinstance(must, list) and must and data.get("expect") != "disarmed":
        bad(
            "CVE_MANIFEST_MUST_CONTAIN",
            "field 'must_contain' needs expect = \"disarmed\"",
        )
