# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Shared model of the CVE ledger: closed vocabularies, the curated-row parser and the
derived status of each media class. Imported by cve_manifests.py, cve_links.py and
cve_ledger.py.

A manifest links to curated rows by Ref (`rows = [...]`). A row with `variants:` is covered
when every variant has a linked manifest whose `format` is that variant; a row without
variants is covered by any linked manifest.

Errors are `Problem(code, message)` values. Messages name a file, a line or a Ref, never
the content of a cell or of a manifest value.
"""

from __future__ import annotations

import re
from collections.abc import Mapping
from dataclasses import dataclass, field
from types import MappingProxyType

# A value of a manifest's optional `[policy]` table: a flat setting, never a nested table.
PolicyValue = bool | int | str | tuple[str, ...]

CLASSES = ("image", "pdf", "audio", "video", "container")
FORMATS = frozenset(
    {"PNG", "APNG", "JPEG", "GIF", "WebP", "BMP", "TIFF", "RAW", "X", "META", "OUT"}
)
BUG_CLASSES = frozenset(
    {
        "dimension-integer-overflow",
        "table-oversubscription",
        "heap-out-of-bounds-read",
        "heap-out-of-bounds-write",
        "use-after-free",
        "decompression-bomb",
        "pixel-flood",
        "recursion-bomb",
        "polyglot-trailing-data",
        "active-content-in-metadata",
        "external-reference",
        "script-or-action",
        "font-exploit",
        "codec-state-confusion",
        "container-chunk-overflow",
        "truncated-stream",
        "animation-frame-bomb",
        "metadata-text-injection",
        "odd-dimension-edge-loss",
    }
)
REPRODUCERS = frozenset({"generator", "fixture", "structural-analogue"})
EXPECTS = frozenset({"rejected", "disarmed", "either"})
TABLE_HEADER = ("Ref", "Format", "Id", "Class", "Title", "Source", "Status", "Notes")
RAW_FORMAT = "RAW"
DEFERRED_MARK = "deferred past M1"
DEFERRED_PREFIX = "not-applicable: deferred past M1 (#66):"
NO_BLOCK = "no curated block"
NO_SCOPE = "n/a (no in-scope rows)"
REF_RE = re.compile(r"[A-Z][0-9]{2}")
ID_RE = re.compile(r"(?:CVE-[0-9]{4}-[0-9]{4,}|class)(?:-[a-z0-9]+)+")
SLUG_RE = re.compile(r"[a-z0-9]+")
URL_RE = re.compile(r"https?://[^\s)\]]+")
BLOCK_RE = re.compile(
    r"<!-- curated:([a-z]+):begin -->\n(.*?)<!-- curated:\1:end -->", re.DOTALL
)
TOTALS_RE = re.compile(r"^Totals: (\d+) rows", re.MULTILINE)


@dataclass(frozen=True, slots=True)
class Problem:
    """One failure: a stable code and a message that names no input bytes."""

    code: str
    message: str


@dataclass(frozen=True, slots=True)
class Row:
    """A curated row. `reason` is empty for `planned`, else the not-applicable reason."""

    cls: str
    ref: str
    row_id: str
    bug_class: str
    sources: tuple[str, ...]
    reason: str
    variants: tuple[str, ...]
    deferred: bool

    @property
    def planned(self) -> bool:
        return not self.reason


@dataclass(frozen=True, slots=True)
class Manifest:
    """A corpus entry that passed its schema and file checks.

    `rows` are the Refs it proves, `fmt` its lowercase `format` ('' when absent), `sources`
    its source URLs. `bug_class` is documentation only: it is not a link key. `policy` is the
    optional `[policy]` table, read-only and empty when the manifest has none: the Policy
    settings the entry runs under, handed to the outcome oracle as written (lists become tuples).
    `expect_code` and `expect_input_format` are the optional typed rejection code (cve_expect_code.py),
    '' when the entry has none. Once an oracle runner is wired, it must assert that a `Rejected`
    outcome's `code` equals `expect_code` and its `input_format` equals `expect_input_format`; when
    they are empty it must assert no typed code.
    """

    cls: str
    rel: str
    rows: tuple[str, ...]
    fmt: str
    sources: tuple[str, ...]
    ident: str
    policy: Mapping[str, PolicyValue] = field(
        default_factory=lambda: MappingProxyType({}), compare=False, hash=False
    )
    expect_code: str = field(default="")
    expect_input_format: str = field(default="")


@dataclass(frozen=True, slots=True)
class ClassLedger:
    """Derived statuses of one media class.

    `covered` needs at least one covered row and no planned row; a class whose rows are
    all not-applicable or deferred has no in-scope rows and is never covered.
    """

    cls: str
    has_block: bool
    covered: tuple[str, ...] = ()
    planned: tuple[str, ...] = ()
    not_applicable: tuple[str, ...] = ()
    deferred: tuple[str, ...] = ()

    @property
    def status(self) -> str:
        if not self.has_block:
            return NO_BLOCK
        if self.planned:
            return "planned"
        if self.covered:
            return "covered"
        return NO_SCOPE


def _covered(row: Row, formats: frozenset[str]) -> bool:
    if not row.variants:
        return bool(formats)
    return all(variant in formats for variant in row.variants)


def derive(
    cls: str, rows: list[Row] | None, covering: Mapping[tuple[str, str], frozenset[str]]
) -> ClassLedger:
    """`covering` maps (class, Ref) to the lowercase formats of the valid manifests linked to it."""
    if rows is None:
        return ClassLedger(cls, has_block=False)
    covered: list[str] = []
    planned: list[str] = []
    not_applicable: list[str] = []
    deferred: list[str] = []
    for row in rows:
        if not row.planned:
            (deferred if row.deferred else not_applicable).append(row.ref)
        elif _covered(row, covering.get((cls, row.ref), frozenset())):
            covered.append(row.ref)
        else:
            planned.append(row.ref)
    return ClassLedger(
        cls,
        True,
        tuple(covered),
        tuple(planned),
        tuple(not_applicable),
        tuple(deferred),
    )


def curated_blocks(doc: str, problems: list[Problem]) -> dict[str, tuple[int, str]]:
    """Map class -> (first line number, text) of each curated block in the page."""
    blocks: dict[str, tuple[int, str]] = {}
    matches = list(BLOCK_RE.finditer(doc))
    if doc.count("<!-- curated:") != 2 * len(matches):
        problems.append(
            Problem("CVE_BLOCK_MARKERS", "curated begin and end markers must pair up")
        )
    for match in matches:
        cls = match.group(1)
        if cls not in CLASSES or cls in blocks:
            problems.append(
                Problem(
                    "CVE_BLOCK_CLASS", f"curated block {cls!r} is unknown or repeated"
                )
            )
            continue
        blocks[cls] = (doc.count("\n", 0, match.start(2)) + 1, match.group(2))
    return blocks


def parse_table(
    cls: str, first_line: int, text: str, problems: list[Problem]
) -> list[Row]:
    """Parse the ledger table of one curated block. Bad rows and stray `|` lines are problems.

    Blank lines, headings and prose without `|` are allowed; any other line holding `|` must be
    a complete row with the ledger's eight columns.
    """
    rows: list[Row] = []
    refs: set[str] = set()
    headers = 0
    for number, raw in enumerate(text.splitlines(), first_line):
        line = raw.strip()
        if not line or "|" not in line:
            continue
        if not line.startswith("|"):
            problems.append(
                Problem(
                    "CVE_ROW_MALFORMED",
                    f"line {number}: a line holding '|' must be a table row",
                )
            )
            continue
        cells = _cells(line)
        if cells is None:
            problems.append(
                Problem(
                    "CVE_ROW_MALFORMED",
                    f"line {number}: a table row must have {len(TABLE_HEADER)} cells",
                )
            )
        elif cells == list(TABLE_HEADER):
            headers += 1
        elif _is_separator(cells):
            continue
        elif cells[0] == "Ref":
            problems.append(
                Problem(
                    "CVE_TABLE_HEADER",
                    f"line {number}: header differs from the ledger header",
                )
            )
        else:
            row = _row(cls, number, cells, refs, problems)
            if row is not None:
                rows.append(row)
    if not headers:
        problems.append(
            Problem("CVE_TABLE_HEADER", f"curated {cls} block has no ledger table")
        )
    return rows


def _cells(line: str) -> list[str] | None:
    if not line.endswith("|"):
        return None
    cells = [cell.strip() for cell in line[1:-1].split("|")]
    return cells if len(cells) == len(TABLE_HEADER) else None


def _is_separator(cells: list[str]) -> bool:
    return all(re.fullmatch(r":?-{3,}:?", cell) for cell in cells)


def _reason(status: str) -> str | None:
    """'' for planned, the reason for not-applicable, None when the status is invalid."""
    if status == "planned":
        return ""
    prefix = "not-applicable:"
    reason = status[len(prefix) :].strip()
    return reason if status.startswith(prefix) and reason else None


def _variants(notes: str) -> tuple[str, ...] | None:
    """The single `variants: a, b` segment of Notes; None when it is malformed."""
    prefix = "variants:"
    found = [
        seg.strip()[len(prefix) :]
        for seg in notes.split(";")
        if seg.strip().startswith(prefix)
    ]
    if len(found) > 1:
        return None
    if not found:
        return ()
    names = tuple(name.strip() for name in found[0].split(","))
    if not all(SLUG_RE.fullmatch(name) for name in names) or len(set(names)) != len(
        names
    ):
        return None
    return names


def _row(
    cls: str,
    number: int,
    cells: list[str],
    refs: set[str],
    problems: list[Problem],
) -> Row | None:
    ref, fmt, row_id, bug_class, title, source, status, notes = cells
    if not REF_RE.fullmatch(ref):
        problems.append(
            Problem(
                "CVE_ROW_REF",
                f"line {number}: Ref must be one capital letter and two digits",
            )
        )
        return None
    where = f"{ref} (line {number})"
    reason = _reason(status)
    variants = _variants(notes)
    sources = tuple(URL_RE.findall(source))
    looks_deferred = DEFERRED_MARK in status
    deferred_ok = fmt == RAW_FORMAT and status.startswith(DEFERRED_PREFIX)
    checks = (
        (ref not in refs, "CVE_ROW_DUPLICATE", "Ref is used by another row"),
        (
            fmt in FORMATS,
            "CVE_ROW_FORMAT",
            f"Format must be one of {', '.join(sorted(FORMATS))}",
        ),
        (
            bool(ID_RE.fullmatch(row_id)),
            "CVE_ROW_ID",
            "Id must be CVE-<year>-<number>-<slug> or class-<slug>",
        ),
        (
            bug_class in BUG_CLASSES,
            "CVE_ROW_CLASS",
            "Class is not in the shared bug-class list (skill cve-corpus)",
        ),
        (bool(title), "CVE_ROW_FIELD", "Title is empty"),
        (bool(sources), "CVE_ROW_SOURCE", "Source needs at least one http(s) link"),
        (
            reason is not None,
            "CVE_ROW_STATUS",
            "Status must be `planned` or `not-applicable: <reason>`",
        ),
        (
            variants is not None,
            "CVE_ROW_VARIANT",
            "Notes list variants once, as lowercase tokens: `variants: png, jpeg`",
        ),
        (
            not looks_deferred or deferred_ok,
            "CVE_ROW_DEFERRED_INVALID",
            f"a deferred status needs Format RAW and the prefix `{DEFERRED_PREFIX}`",
        ),
    )
    failed = [
        Problem(code, f"{where}: {message}") for ok, code, message in checks if not ok
    ]
    if failed:
        problems.extend(failed)
        return None
    refs.add(ref)
    return Row(
        cls, ref, row_id, bug_class, sources, reason or "", variants or (), deferred_ok
    )
