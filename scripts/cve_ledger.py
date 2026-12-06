# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""CVE coverage ledger: the gate behind `make cve`, `make cve-check` and `make cve-links`.

Validates the curated rows of docs/testing/CVE-COVERAGE.md and every corpus manifest
(corpus/<class>/<slug>/cve.toml, skill cve-corpus). A manifest proves the curated rows named in
its `rows` key. Derives each row's status, prints the per-class ledger and regenerates the
ledger section and the status cell of that page (atomically). Stdlib only; the network is used
only by --links (cve_links.py).

The outcome oracle is an injected runner (`main(..., oracle=...)`, default None). Without one
the oracle is NOT WIRED: no file on disk counts as wired, and `--release` always fails.

Model and parser: cve_model.py. Manifests: cve_manifests.py. Links: cve_links.py.
Exit codes: 0 ok, 1 validation, --release, --check or --links failure, 2 usage error.
"""

from __future__ import annotations

import argparse
import os
import re
import sys
import tempfile
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import TextIO

from cve_links import check_links
from cve_manifests import discover
from cve_model import (
    CLASSES,
    TOTALS_RE,
    ClassLedger,
    Manifest,
    Problem,
    Row,
    curated_blocks,
    derive,
    parse_table,
)

REPO_ROOT = Path(__file__).resolve().parent.parent
DOC = Path("docs/testing/CVE-COVERAGE.md")
ORACLE = Path("scripts/cve_oracle.sh")
CORPUS = Path("corpus")
GEN_BEGIN = "<!-- generated:ledger:begin -->"
GEN_END = "<!-- generated:ledger:end -->"
RELEASE_CLASS = "image"
LISTED_REFS = 10
COLUMNS = ("class", "covered", "planned", "n/a", "deferred", "status")
WIDTHS = (10, 7, 7, 5, 8, 0)
COVERED_UNWIRED = "covered (manifests present; oracle not wired)"

# An injected outcome-oracle runner: returns (entries exercised, problems). Not wired by default.
OracleRunner = Callable[["Analysis"], tuple[int, list[Problem]]]


@dataclass(slots=True)
class Analysis:
    """What the oracle runner receives: the page, the derived ledgers and every well-formed manifest
    (with its optional `[policy]` table in `Manifest.policy`)."""

    doc: str
    rows: list[Row]
    ledgers: list[ClassLedger]
    problems: list[Problem]
    manifests: list[Manifest] = field(default_factory=list)


def _link(
    manifest: Manifest, index: dict[tuple[str, str], Row], problems: list[Problem]
) -> bool:
    """Every Ref must name a planned row of the manifest's class, and the sources must overlap."""
    before = len(problems)
    linked: list[Row] = []
    for ref in manifest.rows:
        row = index.get((manifest.cls, ref))
        if row is None:
            problems.append(
                Problem(
                    "CVE_MANIFEST_ROW_UNKNOWN",
                    f"{manifest.rel}: rows lists {ref}, which the {manifest.cls} curated block does not hold",
                )
            )
        elif not row.planned:
            problems.append(
                Problem(
                    "CVE_MANIFEST_ROW_STATUS",
                    f"{manifest.rel}: rows lists {ref}, which is not-applicable or deferred; an entry proves a planned row",
                )
            )
        else:
            linked.append(row)
    if len(problems) == before:
        _check_identity_and_sources(manifest, linked, problems)
    if len(problems) == before:
        _check_format_used(manifest, linked, problems)
    return len(problems) == before


def _check_identity_and_sources(
    manifest: Manifest, linked: list[Row], problems: list[Problem]
) -> None:
    """A CVE row must belong to the manifest's CVE id, and share a source URL with it. Class rows
    need no source overlap."""
    for row in linked:
        if not row.row_id.startswith("CVE-"):
            continue
        if not (
            row.row_id == manifest.ident or row.row_id.startswith(manifest.ident + "-")
        ):
            problems.append(
                Problem(
                    "CVE_MANIFEST_ROW_IDENTITY",
                    f"{manifest.rel}: rows lists {row.ref}, a CVE row of a different Id",
                )
            )
        if not any(url in row.sources for url in manifest.sources):
            problems.append(
                Problem(
                    "CVE_MANIFEST_SOURCE_MISMATCH",
                    f"{manifest.rel}: no source URL appears in the Source cell of CVE row {row.ref}",
                )
            )


def _check_format_used(
    manifest: Manifest, linked: list[Row], problems: list[Problem]
) -> None:
    """When every linked row lists variants, the entry's format must be one of them. A linked row
    without variants accepts any format."""
    if not linked or any(not row.variants for row in linked):
        return
    if not any(manifest.fmt in row.variants for row in linked):
        problems.append(
            Problem(
                "CVE_MANIFEST_FORMAT_UNUSED",
                f"{manifest.rel}: field 'format' is in none of the variants of the linked rows",
            )
        )


def analyse(root: Path) -> Analysis:
    """Parse the curated page and the corpus, validate both, derive every row's status."""
    doc_path = root / DOC
    if not doc_path.is_file():
        return Analysis(
            "",
            [],
            [],
            [Problem("CVE_LEDGER_DOC", f"{DOC}: the ledger page is missing")],
        )
    doc = doc_path.read_text(encoding="utf-8")
    problems: list[Problem] = []
    blocks = curated_blocks(doc, problems)
    rows_by_class = {
        cls: parse_table(cls, line, text, problems)
        for cls, (line, text) in blocks.items()
    }
    rows = [row for rows in rows_by_class.values() for row in rows]
    totals = TOTALS_RE.search(doc)
    if totals is None:
        problems.append(
            Problem(
                "CVE_ROWCOUNT",
                "the page has no 'Totals: N rows' line to check the curated row count against",
            )
        )
    elif int(totals.group(1)) != len(rows):
        problems.append(
            Problem(
                "CVE_ROWCOUNT",
                f"the Totals line says {totals.group(1)} rows, the curated blocks hold {len(rows)}",
            )
        )
    index = {(row.cls, row.ref): row for row in rows}
    covering: dict[tuple[str, str], set[str]] = {}
    manifests = discover(root, CORPUS, problems)
    for manifest in manifests:
        if not _link(manifest, index, problems):
            continue
        for ref in manifest.rows:
            covering.setdefault((manifest.cls, ref), set()).add(manifest.fmt)
    frozen = {key: frozenset(formats) for key, formats in covering.items()}
    ledgers = [derive(cls, rows_by_class.get(cls), frozen) for cls in CLASSES]
    return Analysis(doc, rows, ledgers, problems, manifests)


def oracle_line(wired: bool, exercised: int) -> str:
    if wired:
        return f"oracle: wired ({exercised} entries exercised)"
    return "oracle: NOT WIRED (0 entries exercised)"


def status_text(led: ClassLedger, wired: bool) -> str:
    """The class status as printed and written; `covered` says so when the oracle is not wired."""
    if led.status == "covered" and not wired:
        return COVERED_UNWIRED
    return led.status


def _cells(led: ClassLedger, wired: bool) -> tuple[str, str, str, str, str, str]:
    """The one place where a class's numbers and status are formatted, for text and markdown."""
    return (
        led.cls,
        str(len(led.covered)),
        str(len(led.planned)),
        str(len(led.not_applicable)),
        str(len(led.deferred)),
        status_text(led, wired),
    )


def _prefix_counts(refs: Sequence[str]) -> str:
    counts: dict[str, int] = {}
    for ref in refs:
        counts[ref[:1]] = counts.get(ref[:1], 0) + 1
    return ", ".join(f"{prefix} {count}" for prefix, count in counts.items())


def generated_body(ledgers: Sequence[ClassLedger], wired: bool, exercised: int) -> str:
    lines = [
        "_Generated by `make cve` from the curated rows and `corpus/`; edits between these markers are overwritten._",
        "",
        "| Class | Covered | Planned | Not applicable | Deferred past M1 | Status |",
        "|---|---:|---:|---:|---:|---|",
    ]
    lines += ["| " + " | ".join(_cells(led, wired)) + " |" for led in ledgers]
    lines.append("")
    for led in ledgers:
        if led.planned:
            lines += [
                f"Planned in scope ({led.cls}): {_prefix_counts(led.planned)}; full list: make cve",
                "",
            ]
    note = (
        ""
        if wired
        else " `covered` means a valid manifest exists; the outcome oracle that runs each entry on every host has not run."
    )
    lines.append(oracle_line(wired, exercised) + "." + note)
    return "\n".join(lines)


def print_ledger(
    ledgers: Sequence[ClassLedger], wired: bool, exercised: int, out: TextIO
) -> None:
    print("CVE coverage ledger (scripts/cve_ledger.py)", file=out)
    print(
        "  ".join(
            f"{value:<{width}}" for value, width in zip(COLUMNS, WIDTHS, strict=True)
        ).rstrip(),
        file=out,
    )
    for led in ledgers:
        values = _cells(led, wired)
        print(
            "  ".join(
                f"{value:<{width}}" for value, width in zip(values, WIDTHS, strict=True)
            ).rstrip(),
            file=out,
        )
    for led in ledgers:
        if led.planned:
            print(f"  planned ({led.cls}): {', '.join(led.planned)}", file=out)
    print(oracle_line(wired, exercised), file=out)


def _ensure_markers(text: str, problems: list[Problem]) -> str:
    if GEN_BEGIN in text or GEN_END in text:
        return text
    anchor = text.find("\n## Curated ")
    if anchor < 0:
        problems.append(
            Problem(
                "CVE_LEDGER_MARKERS",
                "no '## Curated' heading to place the generated section before",
            )
        )
        return text
    return f"{text[: anchor + 1]}{GEN_BEGIN}\n{GEN_END}\n\n{text[anchor + 1 :]}"


def _splice(text: str, body: str, problems: list[Problem]) -> str:
    if (
        text.count(GEN_BEGIN) != 1
        or text.count(GEN_END) != 1
        or text.index(GEN_BEGIN) > text.index(GEN_END)
    ):
        problems.append(
            Problem(
                "CVE_LEDGER_MARKERS",
                "generated:ledger markers must appear once each, begin before end",
            )
        )
        return text
    start = text.index(GEN_BEGIN) + len(GEN_BEGIN)
    return f"{text[:start]}\n{body}\n{text[text.index(GEN_END) :]}"


def _status_cell(
    text: str, led: ClassLedger, wired: bool, problems: list[Problem]
) -> str:
    cut = text.find(f"<!-- curated:{led.cls}:begin -->")
    head, tail = text[:cut], text[cut:]
    pattern = rf"^\| {re.escape(led.cls)} \| [^|\n]* \|$"
    head, count = re.subn(
        pattern, f"| {led.cls} | {status_text(led, wired)} |", head, flags=re.MULTILINE
    )
    if count != 1:
        problems.append(
            Problem(
                "CVE_LEDGER_TABLE",
                f"the status table needs exactly one '| {led.cls} |' row (found {count})",
            )
        )
    return head + tail


def render_doc(
    analysis: Analysis, body: str, wired: bool, problems: list[Problem]
) -> str:
    """The page with the generated section and each curated class's status cell updated."""
    text = _splice(_ensure_markers(analysis.doc, problems), body, problems)
    for led in analysis.ledgers:
        if led.has_block:
            text = _status_cell(text, led, wired, problems)
    return text


def write_atomic(path: Path, text: str) -> None:
    """Write through a temporary file in the same directory, then rename over the page."""
    fd, tmp = tempfile.mkstemp(dir=path.parent, prefix=f".{path.name}.", suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        os.chmod(tmp, path.stat().st_mode & 0o777)
        os.replace(tmp, path)
    except BaseException:
        Path(tmp).unlink(missing_ok=True)
        raise


def _release_gate(ledgers: Sequence[ClassLedger], wired: bool, err: TextIO) -> int:
    problems: list[str] = []
    image = next(led for led in ledgers if led.cls == RELEASE_CLASS)
    if not image.has_block or not image.covered:
        problems.append(
            f"CVE_RELEASE_NO_COVERAGE {RELEASE_CLASS}: a release needs the curated block and at least one covered row"
        )
    for led in ledgers:
        if led.planned:
            shown = ", ".join(led.planned[:LISTED_REFS])
            more = len(led.planned) - LISTED_REFS
            tail = f" and {more} more" if more > 0 else ""
            problems.append(
                f"CVE_RELEASE_PLANNED {led.cls}: {len(led.planned)} in-scope row(s) still planned: {shown}{tail}; "
                f"add corpus/{led.cls}/<slug>/cve.toml with rows = [...] per row, or mark the row not-applicable "
                f"with a reason in {DOC}"
            )
    if not wired:
        problems.append(
            f"CVE_ORACLE_NOT_WIRED covered rows have not been run by the outcome oracle; add {ORACLE} "
            "(the outcome oracle) and an injected runner, or do not release"
        )
    for line in problems:
        print(line, file=err)
    return 1 if problems else 0


def _fail(problems: Sequence[Problem], err: TextIO) -> int:
    for problem in problems:
        print(f"{problem.code} {problem.message}", file=err)
    print(f"cve: {len(problems)} problem(s); the ledger page was not written", file=err)
    return 1


def _parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="make cve",
        description="Validate the CVE corpus and curated rows, print the coverage ledger and regenerate docs/testing/CVE-COVERAGE.md.",
        epilog="through make: make cve ARGS=--release|--check|--links",
    )
    parser.add_argument(
        "--release",
        action="store_true",
        help="fail while any in-scope row is planned, or the oracle is not wired",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail if the ledger page differs from what would be written; write nothing",
    )
    parser.add_argument(
        "--links",
        action="store_true",
        help="check every Source URL over the network; writes nothing",
    )
    return parser


def main(
    argv: Sequence[str] | None = None,
    *,
    root: Path = REPO_ROOT,
    out: TextIO | None = None,
    err: TextIO | None = None,
    oracle: OracleRunner | None = None,
) -> int:
    out = sys.stdout if out is None else out
    err = sys.stderr if err is None else err
    args = _parser().parse_args(argv)
    analysis = analyse(root)
    if analysis.problems:
        return _fail(analysis.problems, err)
    exercised, oracle_problems = oracle(analysis) if oracle is not None else (0, [])
    if oracle_problems:
        return _fail(oracle_problems, err)
    wired = oracle is not None
    render_problems: list[Problem] = []
    body = generated_body(analysis.ledgers, wired, exercised)
    new_doc = render_doc(analysis, body, wired, render_problems)
    if render_problems:
        return _fail(render_problems, err)
    print_ledger(analysis.ledgers, wired, exercised, out)
    status = 0
    if args.check:
        if new_doc != analysis.doc:
            print(
                f"CVE_LEDGER_DRIFT {DOC} differs from the generated ledger: run make cve",
                file=err,
            )
            status = 1
    elif not args.links and new_doc != analysis.doc:
        write_atomic(root / DOC, new_doc)
    if args.release:
        status |= _release_gate(analysis.ledgers, wired, err)
    if args.links:
        status |= check_links(analysis.rows, out, err)
    return status


if __name__ == "__main__":
    raise SystemExit(main())
