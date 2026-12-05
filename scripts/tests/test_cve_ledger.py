"""Story CVE-2: the CVE ledger validates the corpus and curated rows, and gates releases.

Each test runs the real generator on a temporary repository built from a curated page and
TOML manifests: synthetic inert fixtures only, nothing generated, opened or executed. The
last test parses the committed ledger page read-only.
"""

from __future__ import annotations

import io
import json
import os
import re
import tempfile
import unittest
from pathlib import Path

import cve_ledger as ledger
from cve_model import ClassLedger

REPO = Path(__file__).resolve().parents[2]
ROW_HEADER = "| Ref | Format | Id | Class | Title | Source | Status | Notes |"
SEPARATOR = "|---|---|---|---|---|---|---|---|"
ROW_BUG = "heap-out-of-bounds-write"
SOURCE_URL = "https://nvd.nist.gov/vuln/detail/CVE-2099-0001"
SOURCE = f"[NVD]({SOURCE_URL})"
CVE_A = "CVE-2099-0001-synthetic"
CVE_B = "CVE-2099-0002-other"
CVE_C = "CVE-2099-0003-deferred"
DEFERRED_RAW = "not-applicable: deferred past M1 (#66): synthetic deferred row"


def row(
    ref: str,
    row_id: str,
    *,
    status: str = "planned",
    notes: str = "variants: png",
    fmt: str = "PNG",
    bug: str = ROW_BUG,
    source: str = SOURCE,
) -> str:
    return f"| {ref} | {fmt} | {row_id} | {bug} | Synthetic row | {source} | {status} | {notes} |"


def page(rows: list[str], totals: str | None = None) -> str:
    lines = ["# CVE coverage ledger", "", "Intro paragraph.", ""]
    if totals is not None:
        lines += [totals, ""]
    lines += [
        "| Class | Status |",
        "|---|---|",
        "| image | planned |",
        "| pdf | planned |",
        "",
        "## Curated image list",
        "",
        "<!-- curated:image:begin -->",
        "",
        ROW_HEADER,
        SEPARATOR,
        *rows,
        "",
        "<!-- curated:image:end -->",
        "",
    ]
    return "\n".join(lines)


def manifest(row_id: str, *, variant: str | None = None, **overrides: object) -> str:
    fields: dict[str, object] = {
        "id": row_id,
        "class": "image",
        "title": "Synthetic inert fixture",
        "affected": "synthetic",
        "sources": [SOURCE_URL],
        "bug_class": ROW_BUG,
        "reproducer": "fixture",
        "expect": "either",
        "canary": "OPENCDR-CANARY-TEST",
        "must_not_contain": ["OPENCDR-CANARY-TEST"],
        "max_memory_mb": 64,
        "max_fuel": 2000000000,
    }
    if variant is not None:
        fields["variant"] = variant
    fields.update(overrides)
    return "".join(
        f"{key} = {json.dumps(value)}\n"
        for key, value in fields.items()
        if value is not None
    )


def run(
    root: Path, *args: str, oracle: ledger.OracleRunner | None = None
) -> tuple[int, str, str]:
    out, err = io.StringIO(), io.StringIO()
    code = ledger.main(list(args), root=root, out=out, err=err, oracle=oracle)
    return code, out.getvalue(), err.getvalue()


def by_class(analysis: ledger.Analysis) -> dict[str, ClassLedger]:
    return {led.cls: led for led in analysis.ledgers}


def counting_runner(analysis: ledger.Analysis) -> tuple[int, list[ledger.Problem]]:
    """A real injected oracle runner for the tests: it exercises every covered entry, no more."""
    return sum(len(led.covered) for led in analysis.ledgers), []


class CveLedgerStoryTest(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def build(
        self,
        rows: list[str],
        manifests: dict[str, str] | None = None,
        totals: str | None = None,
    ) -> None:
        (self.root / "docs/testing").mkdir(parents=True, exist_ok=True)
        (self.root / ledger.DOC).write_text(page(rows, totals), encoding="utf-8")
        for rel, text in (manifests or {}).items():
            target = self.root / "corpus" / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8")

    def page_text(self) -> str:
        return (self.root / ledger.DOC).read_text(encoding="utf-8")

    def test_CVE_2_empty_corpus_is_valid_but_release_stays_blocked(self) -> None:
        self.build([row("P01", CVE_A)])
        code, out, err = run(self.root)
        self.assertEqual(code, 0, err)
        self.assertIn("planned (image): P01", out)
        self.assertIn("oracle: NOT WIRED (0 entries exercised)", out)
        self.assertIn("| pdf | 0 | 0 | 0 | 0 | no curated block |", self.page_text())
        code, _, err = run(self.root, "--release")
        self.assertEqual(code, 1)
        self.assertIn(
            "CVE_RELEASE_PLANNED image: 1 in-scope row(s) still planned: P01", err
        )
        self.assertIn("CVE_ORACLE_NOT_WIRED", err)

    def test_CVE_2_manifest_missing_field_is_named_without_input_bytes(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {
                f"image/{CVE_A}-png/cve.toml": manifest(
                    CVE_A, variant="png", canary=None, affected="SECRET-MARKER-42"
                )
            },
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_MISSING_FIELD", err)
        self.assertIn("'canary'", err)
        self.assertNotIn("SECRET-MARKER-42", err)

    def test_CVE_2_manifest_without_a_matching_row_is_an_orphan(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {
                f"image/{CVE_B}-png/cve.toml": manifest(CVE_B, variant="png"),
                f"image/{CVE_A}-jpeg/cve.toml": manifest(CVE_A, variant="jpeg"),
            },
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertEqual(err.count("CVE_MANIFEST_ORPHAN"), 2, err)

    def test_CVE_2_directory_name_must_match_id_and_variant(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {f"image/{CVE_A}-jpeg/cve.toml": manifest(CVE_A, variant="png")},
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_DIRNAME", err)

    def test_CVE_2_row_is_covered_only_when_every_listed_variant_has_a_manifest(
        self,
    ) -> None:
        self.build(
            [row("P01", CVE_A, notes="variants: png, jpeg")],
            {f"image/{CVE_A}-png/cve.toml": manifest(CVE_A, variant="png")},
        )
        partial = by_class(ledger.analyse(self.root))["image"]
        self.assertEqual(partial.planned, ("P01",))
        self.assertEqual(partial.covered, ())
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn("| image | planned |", self.page_text())
        jpeg = self.root / "corpus/image" / f"{CVE_A}-jpeg"
        jpeg.mkdir(parents=True)
        (jpeg / "cve.toml").write_text(
            manifest(CVE_A, variant="jpeg"), encoding="utf-8"
        )
        full = by_class(ledger.analyse(self.root))["image"]
        self.assertEqual(full.covered, ("P01",))
        self.assertEqual(full.planned, ())
        code, _, err = run(self.root)
        self.assertEqual(code, 0, err)
        self.assertIn(
            "| image | covered (manifests present; oracle not wired) |",
            self.page_text(),
        )

    def test_CVE_2_status_cell_stays_planned_while_any_row_is_planned(self) -> None:
        self.build(
            [row("P01", CVE_A), row("P02", CVE_B)],
            {f"image/{CVE_A}-png/cve.toml": manifest(CVE_A, variant="png")},
        )
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn("| image | planned |", self.page_text())

    def test_CVE_2_empty_oracle_file_does_not_wire_the_oracle(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {f"image/{CVE_A}-png/cve.toml": manifest(CVE_A, variant="png")},
        )
        (self.root / "scripts").mkdir()
        (self.root / ledger.ORACLE).write_text("", encoding="utf-8")
        code, out, err = run(self.root, "--release")
        self.assertEqual(code, 1)
        self.assertIn("CVE_ORACLE_NOT_WIRED", err)
        self.assertNotIn("CVE_RELEASE_PLANNED", err)
        self.assertIn("oracle: NOT WIRED (0 entries exercised)", out)

    def test_CVE_2_injected_oracle_runner_is_what_wires_the_release(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {f"image/{CVE_A}-png/cve.toml": manifest(CVE_A, variant="png")},
        )
        code, _, err = run(self.root, "--release")
        self.assertEqual(code, 1)
        self.assertIn("CVE_ORACLE_NOT_WIRED", err)
        code, out, err = run(self.root, "--release", oracle=counting_runner)
        self.assertEqual(code, 0, err)
        self.assertNotIn("CVE_ORACLE_NOT_WIRED", err)
        self.assertIn("oracle: wired (1 entries exercised)", out)
        self.assertIn("| image | covered |", self.page_text())

    def test_CVE_2_deferred_rows_never_block_the_release(self) -> None:
        rows = [
            row("P01", CVE_A),
            row(
                "R01",
                CVE_C,
                status=DEFERRED_RAW,
                fmt="RAW",
                notes="deferred variants: dng",
            ),
        ]
        self.build(
            rows, {f"image/{CVE_A}-png/cve.toml": manifest(CVE_A, variant="png")}
        )
        code, out, err = run(self.root, "--release", oracle=counting_runner)
        self.assertEqual(code, 0, err)
        self.assertRegex(out, r"(?m)^image\s+1\s+0\s+0\s+1\s+covered$")
        self.assertIn("| image | covered |", self.page_text())

    def test_CVE_2_class_with_only_not_applicable_rows_is_not_covered(self) -> None:
        self.build(
            [
                row(
                    "R01",
                    CVE_C,
                    status=DEFERRED_RAW,
                    fmt="RAW",
                    notes="deferred variants: dng",
                )
            ]
        )
        code, out, err = run(self.root)
        self.assertEqual(code, 0, err)
        self.assertIn("n/a (no in-scope rows)", out)
        self.assertIn("| image | n/a (no in-scope rows) |", self.page_text())
        code, _, err = run(self.root, "--release", oracle=counting_runner)
        self.assertEqual(code, 1)
        self.assertIn("CVE_RELEASE_NO_COVERAGE image", err)
        self.assertNotIn("CVE_RELEASE_PLANNED", err)

    def test_CVE_2_deferred_status_is_only_valid_on_raw_rows(self) -> None:
        self.build([row("P01", CVE_A, status=DEFERRED_RAW, notes="variants: png")])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_DEFERRED_INVALID", err)
        self.build(
            [
                row(
                    "R01",
                    CVE_C,
                    status="not-applicable: deferred past M1: no issue",
                    fmt="RAW",
                )
            ]
        )
        self.assertIn("CVE_ROW_DEFERRED_INVALID", run(self.root)[2])

    def test_CVE_2_expect_either_and_rejected_are_accepted(self) -> None:
        self.build([row("P01", CVE_A)])
        path = self.root / f"corpus/image/{CVE_A}-png/cve.toml"
        path.parent.mkdir(parents=True, exist_ok=True)
        for expect in ("either", "rejected"):
            path.write_text(
                manifest(CVE_A, variant="png", expect=expect), encoding="utf-8"
            )
            code, _, err = run(self.root)
            self.assertEqual(code, 0, f"expect={expect}: {err}")
            self.assertEqual(err, "")

    def test_CVE_2_must_contain_requires_expect_disarmed(self) -> None:
        self.build([row("P01", CVE_A)])
        path = self.root / f"corpus/image/{CVE_A}-png/cve.toml"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(
            manifest(CVE_A, variant="png", must_contain=["OPENCDR-KEEP"]),
            encoding="utf-8",
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_MUST_CONTAIN", err)
        path.write_text(
            manifest(
                CVE_A, variant="png", expect="disarmed", must_contain=["OPENCDR-KEEP"]
            ),
            encoding="utf-8",
        )
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_check_detects_drift_and_writes_are_idempotent(self) -> None:
        self.build([row("P01", CVE_A)])
        original_block = page([row("P01", CVE_A)]).split(
            "<!-- curated:image:begin -->"
        )[1]
        self.assertEqual(run(self.root)[0], 0)
        page_path = self.root / ledger.DOC
        written = self.page_text()
        self.assertIn(ledger.GEN_BEGIN, written)
        self.assertIn(original_block, written)
        self.assertEqual(run(self.root, "--check")[0], 0)
        self.assertEqual(run(self.root)[0], 0)
        self.assertEqual(self.page_text(), written)
        drifted = written.replace(
            "| image | 0 | 1 | 0 | 0 | planned |", "| image | 0 | 7 | 0 | 0 | planned |"
        )
        page_path.write_text(drifted, encoding="utf-8")
        code, _, err = run(self.root, "--check")
        self.assertEqual(code, 1)
        self.assertIn("CVE_LEDGER_DRIFT", err)
        self.assertEqual(self.page_text(), drifted)

    def test_CVE_2_committed_ledger_page_parses_to_its_own_totals(self) -> None:
        text = (REPO / ledger.DOC).read_text(encoding="utf-8")
        totals = re.search(
            r"Totals: (\d+) rows \([^)]*\); (\d+) `planned`, (\d+) `not-applicable` \(of which (\d+) deferred",
            text,
        )
        self.assertIsNotNone(totals, "the page must keep its Totals line")
        assert totals is not None
        rows, planned, not_applicable, deferred = (
            int(group) for group in totals.groups()
        )
        analysis = ledger.analyse(REPO)
        self.assertEqual(analysis.problems, [])
        self.assertGreaterEqual(len(analysis.rows), 100)
        self.assertEqual(len(analysis.rows), rows)
        image = by_class(analysis)["image"]
        self.assertEqual(len(image.deferred), deferred)
        self.assertEqual(
            len(image.not_applicable) + len(image.deferred), not_applicable
        )
        self.assertEqual(len(image.planned) + len(image.covered), planned)

    def test_CVE_2_malformed_row_is_named_by_line_without_echoing_cells(self) -> None:
        bad = (
            f"| P09 | PNG | {CVE_B} | {ROW_BUG} | SECRET-CELL-77 | {SOURCE} | planned |"
        )
        self.build([row("P01", CVE_A), bad])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_MALFORMED", err)
        self.assertIn("line", err)
        self.assertNotIn("SECRET-CELL-77", err)

    def test_CVE_2_stray_pipe_line_in_a_block_is_malformed(self) -> None:
        self.build([row("P01", CVE_A), "stray | SECRET-STRAY-99 text"])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_MALFORMED", err)
        self.assertIn("line", err)
        self.assertNotIn("SECRET-STRAY-99", err)

    def test_CVE_2_row_status_must_be_planned_or_carry_a_reason(self) -> None:
        self.build([row("P01", CVE_A, status="later")])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_STATUS", err)

    def test_CVE_2_totals_line_must_match_the_parsed_row_count(self) -> None:
        self.build([row("P01", CVE_A)], totals="Totals: 9 rows (synthetic)")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROWCOUNT", err)
        self.build([row("P01", CVE_A)], totals="Totals: 1 rows (synthetic)")
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_manifest_for_a_row_that_is_not_planned_is_rejected(self) -> None:
        rows = [
            row(
                "R01",
                CVE_C,
                status=DEFERRED_RAW,
                fmt="RAW",
                notes="deferred variants: dng",
            )
        ]
        self.build(rows, {f"image/{CVE_C}/cve.toml": manifest(CVE_C)})
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_STATUS", err)

    def test_CVE_2_generator_reproducer_needs_its_gen_py(self) -> None:
        self.build([row("P01", CVE_A)])
        entry = self.root / f"corpus/image/{CVE_A}-png"
        entry.mkdir(parents=True)
        (entry / "cve.toml").write_text(
            manifest(CVE_A, variant="png", reproducer="generator"), encoding="utf-8"
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_MISSING_FILE", err)
        (entry / "gen.py").write_text(
            "# inert placeholder for this fixture\n", encoding="utf-8"
        )
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_manifest_bug_class_must_match_the_row_class(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {
                f"image/{CVE_A}-png/cve.toml": manifest(
                    CVE_A, variant="png", bug_class="use-after-free"
                )
            },
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_CLASS_MISMATCH", err)

    def test_CVE_2_manifest_source_must_appear_in_the_row_source_cell(self) -> None:
        self.build(
            [row("P01", CVE_A)],
            {
                f"image/{CVE_A}-png/cve.toml": manifest(
                    CVE_A, variant="png", sources=["https://example.org/other"]
                )
            },
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SOURCE_MISMATCH", err)

    def test_CVE_2_symlinked_manifest_is_refused(self) -> None:
        self.build([row("P01", CVE_A)])
        entry = self.root / f"corpus/image/{CVE_A}-png"
        entry.mkdir(parents=True)
        real = self.root / "elsewhere.toml"
        real.write_text(manifest(CVE_A, variant="png"), encoding="utf-8")
        os.symlink(real, entry / "cve.toml")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SYMLINK", err)
        self.assertNotIn("CVE_MANIFEST_TOML", err)

    def test_CVE_2_symlinked_entry_directory_is_refused(self) -> None:
        self.build([row("P01", CVE_A)])
        real = self.root / "elsewhere"
        real.mkdir()
        (real / "cve.toml").write_text(manifest(CVE_A, variant="png"), encoding="utf-8")
        (self.root / "corpus/image").mkdir(parents=True)
        os.symlink(real, self.root / f"corpus/image/{CVE_A}-png")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SYMLINK", err)

    def test_CVE_2_oversized_manifest_is_refused_before_it_is_read(self) -> None:
        self.build([row("P01", CVE_A)])
        entry = self.root / f"corpus/image/{CVE_A}-png"
        entry.mkdir(parents=True)
        (entry / "cve.toml").write_text("# " + "x" * (64 * 1024), encoding="utf-8")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_TOO_BIG", err)

    def test_CVE_2_deeply_nested_manifest_is_a_toml_error_not_a_crash(self) -> None:
        self.build([row("P01", CVE_A)])
        entry = self.root / f"corpus/image/{CVE_A}-png"
        entry.mkdir(parents=True)
        (entry / "cve.toml").write_text(
            "a = " + "[" * 20000 + "]" * 20000 + "\n", encoding="utf-8"
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_TOML", err)
        self.assertNotIn("Traceback", err)

    def test_CVE_2_ledger_page_is_replaced_atomically_without_leftovers(self) -> None:
        self.build([row("P01", CVE_A)])
        self.assertEqual(run(self.root)[0], 0)
        self.assertEqual(
            sorted(os.listdir(self.root / "docs/testing")), ["CVE-COVERAGE.md"]
        )
        self.assertIn(ledger.GEN_BEGIN, self.page_text())

    def test_CVE_2_release_message_lists_ten_refs_and_the_next_steps(self) -> None:
        rows = [
            row(f"P{number:02d}", f"CVE-2099-{number:04d}-synthetic")
            for number in range(1, 13)
        ]
        self.build(rows)
        code, _, err = run(self.root, "--release")
        self.assertEqual(code, 1)
        self.assertIn("P10 and 2 more", err)
        self.assertNotIn("P11", err)
        self.assertIn("add corpus/image/<id>[-<variant>]/cve.toml per row", err)
        self.assertIn("mark the row not-applicable", err)

    def test_CVE_2_generated_section_counts_planned_refs_by_prefix(self) -> None:
        self.build(
            [row("P01", CVE_A), row("P02", CVE_B), row("A01", CVE_C, fmt="APNG")]
        )
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn(
            "Planned in scope (image): P 2, A 1; full list: make cve", self.page_text()
        )

    def test_CVE_2_status_text_for_a_class_without_a_block_is_no_curated_block(
        self,
    ) -> None:
        self.build([row("P01", CVE_A)])
        self.assertEqual(
            by_class(ledger.analyse(self.root))["pdf"].status, "no curated block"
        )
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn("| pdf | 0 | 0 | 0 | 0 | no curated block |", self.page_text())
        self.assertIn("| pdf | planned |", self.page_text())


if __name__ == "__main__":
    unittest.main()
