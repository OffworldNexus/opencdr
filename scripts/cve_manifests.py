# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Corpus manifests of the CVE ledger: discovery and validation of corpus/<class>/*/cve.toml
against skill cve-corpus.

Corpus paths are untrusted: symlinks are refused, a manifest is read at most 64 KiB, and the
TOML parser's failures (syntax, depth, overflow) become `CVE_MANIFEST_TOML`. TOML is parsed,
never executed, and no file is opened besides cve.toml and the presence of gen.py.
"""

from __future__ import annotations

import tomllib
from pathlib import Path

from cve_model import (
    BUG_CLASSES,
    CLASSES,
    EXPECTS,
    ID_RE,
    REPRODUCERS,
    SLUG_RE,
    Manifest,
    Problem,
)

MAX_MANIFEST_BYTES = 64 * 1024
REQUIRED = (
    "id",
    "class",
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
    "variant": str,
    "analogue_note": str,
    "sources": list,
    "must_not_contain": list,
    "must_contain": list,
    "max_memory_mb": int,
    "max_fuel": int,
}


def discover(root: Path, corpus: Path, problems: list[Problem]) -> list[Manifest]:
    """Every corpus/<class>/<entry>/cve.toml that passes its own schema checks."""
    base = root / corpus
    if base.is_symlink():
        problems.append(
            Problem(
                "CVE_MANIFEST_SYMLINK", f"{corpus}: a symlinked corpus root is refused"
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
                    f"corpus/{class_dir.name}: not a media class ({', '.join(CLASSES)})",
                )
            )
            continue
        for entry_dir in _subdirs(class_dir, f"corpus/{class_dir.name}", problems):
            path = entry_dir / "cve.toml"
            rel = f"corpus/{class_dir.name}/{entry_dir.name}"
            if path.is_symlink():
                problems.append(
                    Problem(
                        "CVE_MANIFEST_SYMLINK",
                        f"{rel}/cve.toml: a symlinked manifest is refused",
                    )
                )
                continue
            if not path.is_file():
                problems.append(
                    Problem("CVE_MANIFEST_MISSING_FILE", f"{rel}/: no cve.toml")
                )
                continue
            manifest = load_manifest(class_dir.name, entry_dir.name, path, problems)
            if manifest is not None:
                found.append(manifest)
    return found


def load_manifest(
    cls: str, dirname: str, path: Path, problems: list[Problem]
) -> Manifest | None:
    rel = f"corpus/{cls}/{dirname}/cve.toml"
    data = _parse(path, rel, problems)
    if data is None:
        return None
    _check_fields(rel, cls, data, problems)
    gen = path.parent / "gen.py"
    if data.get("reproducer") == "generator" and not gen.is_file():
        problems.append(
            Problem(
                "CVE_MANIFEST_MISSING_FILE",
                f"corpus/{cls}/{dirname}/gen.py: reproducer = generator needs it",
            )
        )
    if gen.is_symlink():
        problems.append(
            Problem(
                "CVE_MANIFEST_SYMLINK",
                f"corpus/{cls}/{dirname}/gen.py: a symlinked generator is refused",
            )
        )
    row_id, variant = data.get("id"), data.get("variant")
    if not isinstance(row_id, str) or not ID_RE.fullmatch(row_id):
        return None
    if variant is not None and not isinstance(variant, str):
        return None
    expected = row_id if variant is None else f"{row_id}-{variant}"
    if dirname != expected:
        problems.append(
            Problem(
                "CVE_MANIFEST_DIRNAME",
                f"{rel}: directory must be named <id> or <id>-<variant> from the manifest's own fields",
            )
        )
    bug_class = data.get("bug_class")
    sources = data.get("sources")
    return Manifest(
        (cls, row_id, variant),
        rel,
        bug_class if isinstance(bug_class, str) else "",
        tuple(s for s in sources if isinstance(s, str))
        if isinstance(sources, list)
        else (),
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


def _subdirs(path: Path, rel: str, problems: list[Problem]) -> list[Path]:
    if not path.is_dir():
        return []
    found: list[Path] = []
    for child in sorted(path.iterdir()):
        if child.name.startswith("."):
            continue
        if child.is_symlink():
            problems.append(
                Problem(
                    "CVE_MANIFEST_SYMLINK",
                    f"{rel}/{child.name}: a symlinked directory is refused",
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
    _check_values(rel, cls, data, problems)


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
    if "id" in text and not ID_RE.fullmatch(text["id"]):
        bad("CVE_MANIFEST_VALUE", "field 'id' must be a CVE id or a class slug")
    if "variant" in text and not SLUG_RE.fullmatch(text["variant"]):
        bad("CVE_MANIFEST_VALUE", "field 'variant' must be a lowercase token")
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
    must = data.get("must_contain")
    if isinstance(must, list) and must and data.get("expect") != "disarmed":
        bad(
            "CVE_MANIFEST_MUST_CONTAIN",
            "field 'must_contain' needs expect = \"disarmed\"",
        )
