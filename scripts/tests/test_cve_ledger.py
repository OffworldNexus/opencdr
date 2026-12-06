"""Story CVE-2: the CVE ledger validates the corpus and curated rows, and gates releases.

Each test runs the real generator on a temporary repository: a curated page, TOML manifests and
input bytes that are hashed for real. Synthetic inert fixtures only; nothing is generated,
opened or executed. The last tests read the committed page and Makefile without running a gate.
"""

from __future__ import annotations

import hashlib
import io
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import MappingProxyType

import cve_ledger as ledger
from cve_model import ClassLedger, Manifest

REPO = Path(__file__).resolve().parents[2]
ROW_HEADER = "| Ref | Format | Id | Class | Title | Source | Status | Notes |"
SEPARATOR = "|---|---|---|---|---|---|---|---|"
ROW_BUG = "heap-out-of-bounds-write"
SOURCE_URL = "https://nvd.nist.gov/vuln/detail/CVE-2099-0001"
SOURCE = f"[NVD]({SOURCE_URL})"
CVE_ID = "CVE-2099-0001-synthetic"
ENTRY_ID = "class-synthetic-entry"
INPUT = (
    b"OPENCDR-SYNTHETIC-INPUT\n"  # deliberately not a PNG: magic bytes are not checked
)
DEFERRED_RAW = "not-applicable: deferred past M1 (#66): synthetic deferred row"
AUTO = "auto"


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


def page(rows: list[str], totals: str | None) -> str:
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


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def manifest(rows: list[str] | None, **overrides: object) -> str:
    """A manifest in the #162 key set: rows, format, file, sha256 and bytes are present unless a
    None override drops them."""
    fields: dict[str, object] = {
        "id": ENTRY_ID,
        "class": "image",
        "format": "png",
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
        "rows": rows,
        "file": "input.png",
        "sha256": digest(INPUT),
        "bytes": len(INPUT),
    }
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

    def write_page(self, rows: list[str], totals: str | None = AUTO) -> None:
        (self.root / "docs/testing").mkdir(parents=True, exist_ok=True)
        if totals == AUTO:
            totals = f"Totals: {len(rows)} rows (synthetic)"
        (self.root / ledger.DOC).write_text(page(rows, totals), encoding="utf-8")

    def write_entry(
        self, slug: str, toml: str, files: dict[str, bytes] | None = None
    ) -> Path:
        """Write an entry. By default its input is `input.png` holding INPUT; `{}` writes no file."""
        target = self.root / "corpus/image" / slug
        target.mkdir(parents=True, exist_ok=True)
        (target / "cve.toml").write_text(toml, encoding="utf-8")
        for name, data in ({"input.png": INPUT} if files is None else files).items():
            (target / name).write_bytes(data)
        return target

    def page_text(self) -> str:
        return (self.root / ledger.DOC).read_text(encoding="utf-8")

    def test_CVE_2_empty_corpus_is_valid_but_release_stays_blocked(self) -> None:
        self.write_page([row("P01", ENTRY_ID)])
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
        self.assertIn("CVE_RELEASE_NO_COVERAGE image", err)
        self.assertIn("CVE_ORACLE_NOT_WIRED", err)

    def test_CVE_2_manifest_missing_field_is_named_without_input_bytes(self) -> None:
        self.write_page([row("P01", ENTRY_ID)])
        self.write_entry(
            "entry-a", manifest(["P01"], canary=None, affected="SECRET-MARKER-42")
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_MISSING_FIELD", err)
        self.assertIn("'canary'", err)
        self.assertNotIn("SECRET-MARKER-42", err)

    def test_CVE_2_file_sha256_and_bytes_are_required_so_an_entry_without_input_covers_nothing(
        self,
    ) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry(
            "entry-a", manifest(["P01"], file=None, sha256=None, bytes=None), files={}
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        for field in ("'file'", "'sha256'", "'bytes'"):
            self.assertIn("CVE_MANIFEST_MISSING_FIELD", err)
            self.assertIn(field, err)
        self.assertEqual(by_class(ledger.analyse(self.root))["image"].planned, ("P01",))

    def test_CVE_2_manifest_without_rows_is_refused(self) -> None:
        self.write_page([row("P01", ENTRY_ID)])
        self.write_entry("entry-a", manifest(None))
        self.write_entry("entry-b", manifest([]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertEqual(err.count("CVE_MANIFEST_NO_ROWS"), 2, err)

    def test_CVE_2_rows_are_capped_at_eight_refs(self) -> None:
        rows = [
            row(f"P{n:02d}", f"class-synthetic-{n:02d}", notes="") for n in range(1, 10)
        ]
        self.write_page(rows)
        self.write_entry("entry-a", manifest([f"P{n:02d}" for n in range(1, 10)]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_ROWS_TOO_MANY", err)
        self.write_entry("entry-a", manifest([f"P{n:02d}" for n in range(1, 9)]))
        self.assertNotIn("CVE_MANIFEST_ROWS_TOO_MANY", run(self.root)[2])

    def test_CVE_2_rows_must_name_a_planned_curated_row(self) -> None:
        self.write_page(
            [
                row("P01", ENTRY_ID),
                row(
                    "R01",
                    "CVE-2099-0003-deferred",
                    status=DEFERRED_RAW,
                    fmt="RAW",
                    notes="deferred variants: dng",
                ),
            ]
        )
        self.write_entry("entry-a", manifest(["P99"]))
        self.write_entry("entry-b", manifest(["R01"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_ROW_UNKNOWN", err)
        self.assertIn("CVE_MANIFEST_ROW_STATUS", err)

    def test_CVE_2_cve_row_must_belong_to_the_manifest_id(self) -> None:
        self.write_page([row("P03", CVE_ID, notes="")])
        self.write_entry("entry-a", manifest(["P03"], id="CVE-2099-0002"))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_ROW_IDENTITY", err)
        self.write_entry("entry-a", manifest(["P03"], id="CVE-2099-0001"))
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_every_linked_cve_row_must_share_a_source_with_the_manifest(
        self,
    ) -> None:
        self.write_page(
            [
                row("P03", CVE_ID, notes=""),
                row(
                    "P04",
                    "CVE-2099-0001-other",
                    notes="",
                    source="[X](https://example.org/x)",
                ),
            ]
        )
        self.write_entry("entry-a", manifest(["P03", "P04"], id="CVE-2099-0001"))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SOURCE_MISMATCH", err)
        self.assertIn("CVE row P04", err)

    def test_CVE_2_class_rows_need_no_source_overlap(self) -> None:
        self.write_page(
            [row("P05", ENTRY_ID, notes="", source="[X](https://example.org/x)")]
        )
        self.write_entry("entry-a", manifest(["P05"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 0, err)

    def test_CVE_2_row_without_variants_is_covered_by_any_linked_manifest(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"]))
        analysis = ledger.analyse(self.root)
        self.assertEqual(analysis.problems, [])
        self.assertEqual(by_class(analysis)["image"].covered, ("P01",))
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn(
            "| image | covered (manifests present; oracle not wired) |",
            self.page_text(),
        )

    def test_CVE_2_multi_variant_row_needs_a_linked_manifest_per_format(self) -> None:
        self.write_page([row("P02", ENTRY_ID, notes="variants: png, jpeg")])
        self.write_entry("entry-a", manifest(["P02"], format="PNG"))
        partial = by_class(ledger.analyse(self.root))["image"]
        self.assertEqual(partial.planned, ("P02",))
        self.assertEqual(partial.covered, ())
        self.write_entry(
            "entry-b",
            manifest(["P02"], format="JPEG", file="input.jpg"),
            files={"input.jpg": INPUT},
        )
        full = by_class(ledger.analyse(self.root))["image"]
        self.assertEqual(full.covered, ("P02",))
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_format_must_be_in_the_vocabulary_and_match_the_file_extension(
        self,
    ) -> None:
        self.write_page([row("P06", ENTRY_ID, notes="variants: tiff")])
        self.write_entry("entry-a", manifest(["P06"], format="heif"))
        self.assertIn("CVE_MANIFEST_VALUE", run(self.root)[2])
        self.write_entry("entry-a", manifest(["P06"], format="tiff", file="input.png"))
        self.assertIn("CVE_MANIFEST_FORMAT_FILE", run(self.root)[2])
        self.write_entry(
            "entry-a",
            manifest(["P06"], format="tiff", file="input.tif"),
            files={"input.tif": INPUT},
        )
        code, _, err = run(self.root)
        self.assertEqual(
            code, 0, err
        )  # INPUT is not a TIFF: magic bytes are deliberately not checked

    def test_CVE_2_apng_accepts_the_apng_and_png_extensions_only(self) -> None:
        self.write_page([row("A01", ENTRY_ID, notes="variants: apng")])
        for name in ("input.apng", "input.png"):
            self.write_entry(
                "entry-a",
                manifest(["A01"], format="apng", file=name),
                files={name: INPUT},
            )
            code, _, err = run(self.root)
            self.assertEqual(code, 0, f"{name}: {err}")
        self.write_entry("entry-a", manifest(["A01"], format="apng", file="input.gif"))
        self.assertIn("CVE_MANIFEST_FORMAT_FILE", run(self.root)[2])

    def test_CVE_2_format_must_be_a_variant_of_a_linked_row_that_lists_variants(
        self,
    ) -> None:
        self.write_page(
            [
                row("P02", ENTRY_ID, notes="variants: png, jpeg"),
                row("P03", "class-other", notes=""),
            ]
        )
        self.write_entry(
            "entry-a",
            manifest(["P02"], format="gif", file="input.gif"),
            files={"input.gif": INPUT},
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_FORMAT_UNUSED", err)
        self.write_entry(
            "entry-a",
            manifest(["P03"], format="gif", file="input.gif"),
            files={"input.gif": INPUT},
        )
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_status_cell_stays_planned_while_any_row_is_planned(self) -> None:
        self.write_page(
            [row("P01", ENTRY_ID, notes=""), row("P02", "class-other", notes="")]
        )
        self.write_entry("entry-a", manifest(["P01"]))
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn("| image | planned |", self.page_text())

    def test_CVE_2_sha256_and_bytes_must_match_the_input_file(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"]))
        self.assertEqual(run(self.root)[0], 0)
        self.write_entry("entry-a", manifest(["P01"], bytes=len(INPUT) + 1))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_BYTES_MISMATCH", err)
        self.write_entry("entry-a", manifest(["P01"], sha256="0" * 64))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SHA256_MISMATCH", err)

    def test_CVE_2_file_must_be_a_plain_name_inside_the_entry(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        for name in ("../x", "sub/x", ".hidden"):
            self.write_entry("entry-a", manifest(["P01"], file=name), files={})
            code, _, err = run(self.root)
            self.assertEqual(code, 1, name)
            self.assertIn("CVE_MANIFEST_FILE", err)
            self.assertNotIn(name, err)

    def test_CVE_2_file_symlink_is_refused(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        outside = self.root / "outside.png"
        outside.write_bytes(INPUT)
        target = self.write_entry("entry-a", manifest(["P01"]), files={})
        os.symlink(outside, target / "input.png")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SYMLINK", err)

    def test_CVE_2_directory_name_is_a_plain_slug_shown_escaped(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("bad name", manifest(["P01"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_DIRNAME", err)
        self.assertIn("'bad name'", err)

    def test_CVE_2_hidden_directory_holding_a_manifest_is_an_error(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry(".stash", manifest(["P01"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_HIDDEN", err)
        self.assertIn("'.stash'", err)

    def test_CVE_2_helper_directories_without_a_manifest_are_tooling(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        (self.root / "corpus/image/_lib").mkdir(parents=True)
        (self.root / "corpus/image/_lib/registry.py").write_text(
            "# tooling\n", encoding="utf-8"
        )
        self.write_entry("entry-a", manifest(["P01"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 0, err)

    def test_CVE_2_symlinked_manifest_is_refused(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        entry = self.root / "corpus/image/entry-a"
        entry.mkdir(parents=True)
        real = self.root / "elsewhere.toml"
        real.write_text(manifest(["P01"]), encoding="utf-8")
        os.symlink(real, entry / "cve.toml")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SYMLINK", err)
        self.assertNotIn("CVE_MANIFEST_TOML", err)

    def test_CVE_2_symlinked_entry_directory_is_refused(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        real = self.root / "elsewhere"
        real.mkdir()
        (real / "cve.toml").write_text(manifest(["P01"]), encoding="utf-8")
        (self.root / "corpus/image").mkdir(parents=True)
        os.symlink(real, self.root / "corpus/image/entry-a")
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_SYMLINK", err)

    def test_CVE_2_oversized_manifest_is_refused_before_it_is_read(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", "# " + "x" * (64 * 1024), files={})
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_TOO_BIG", err)

    def test_CVE_2_deeply_nested_manifest_is_a_toml_error_not_a_crash(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", "a = " + "[" * 20000 + "]" * 20000 + "\n", files={})
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_TOML", err)
        self.assertNotIn("Traceback", err)

    def test_CVE_2_generator_reproducer_needs_its_gen_py(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        entry = self.write_entry("entry-a", manifest(["P01"], reproducer="generator"))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_MISSING_FILE", err)
        (entry / "gen.py").write_text(
            "# inert placeholder for this fixture\n", encoding="utf-8"
        )
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_bug_class_is_a_near_fit_not_a_link_key(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"], bug_class="use-after-free"))
        code, _, err = run(self.root)
        self.assertEqual(code, 0, err)

    def test_CVE_2_bare_cve_id_is_a_valid_manifest_id_and_junk_is_not(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"], id="CVE-2004-0200"))
        self.assertEqual(run(self.root)[0], 0)
        self.write_entry("entry-a", manifest(["P01"], id="not an id"))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_VALUE", err)

    def test_CVE_2_totals_line_is_required_and_must_match_the_row_count(self) -> None:
        self.write_page([row("P01", ENTRY_ID)], totals=None)
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROWCOUNT", err)
        self.write_page([row("P01", ENTRY_ID)], totals="Totals: 9 rows (synthetic)")
        self.assertIn("CVE_ROWCOUNT", run(self.root)[2])
        self.write_page([row("P01", ENTRY_ID)], totals="Totals: 1 rows (synthetic)")
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_empty_oracle_file_does_not_wire_the_oracle(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"]))
        (self.root / "scripts").mkdir()
        (self.root / ledger.ORACLE).write_text("", encoding="utf-8")
        code, out, err = run(self.root, "--release")
        self.assertEqual(code, 1)
        self.assertIn("CVE_ORACLE_NOT_WIRED", err)
        self.assertNotIn("CVE_RELEASE_PLANNED", err)
        self.assertIn("oracle: NOT WIRED (0 entries exercised)", out)

    def test_CVE_2_injected_oracle_runner_is_what_wires_the_release(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"]))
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
            row("P01", ENTRY_ID, notes=""),
            row(
                "R01",
                "CVE-2099-0003-deferred",
                status=DEFERRED_RAW,
                fmt="RAW",
                notes="deferred variants: dng",
            ),
        ]
        self.write_page(rows)
        self.write_entry("entry-a", manifest(["P01"]))
        code, out, err = run(self.root, "--release", oracle=counting_runner)
        self.assertEqual(code, 0, err)
        self.assertRegex(out, r"(?m)^image\s+1\s+0\s+0\s+1\s+covered$")

    def test_CVE_2_class_with_only_not_applicable_rows_is_not_covered(self) -> None:
        self.write_page(
            [
                row(
                    "R01",
                    "CVE-2099-0003-deferred",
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
        self.write_page(
            [row("P01", ENTRY_ID, status=DEFERRED_RAW, notes="variants: png")]
        )
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_DEFERRED_INVALID", err)
        self.write_page(
            [
                row(
                    "R01",
                    "CVE-2099-0003-deferred",
                    status="not-applicable: deferred past M1: no issue",
                    fmt="RAW",
                )
            ]
        )
        self.assertIn("CVE_ROW_DEFERRED_INVALID", run(self.root)[2])

    def test_CVE_2_expect_either_and_rejected_are_accepted(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        for expect in ("either", "rejected"):
            self.write_entry("entry-a", manifest(["P01"], expect=expect))
            code, _, err = run(self.root)
            self.assertEqual(code, 0, f"expect={expect}: {err}")
            self.assertEqual(err, "")

    def test_CVE_2_must_contain_requires_expect_disarmed(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"], must_contain=["OPENCDR-KEEP"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_MUST_CONTAIN", err)
        self.write_entry(
            "entry-a",
            manifest(["P01"], expect="disarmed", must_contain=["OPENCDR-KEEP"]),
        )
        self.assertEqual(run(self.root)[0], 0)

    def seen_policies(self) -> dict[str, dict[str, object]]:
        """Run the ledger with an injected oracle runner and return what it received per entry."""
        received: dict[str, dict[str, object]] = {}

        def runner(analysis: ledger.Analysis) -> tuple[int, list[ledger.Problem]]:
            for entry in analysis.manifests:
                received[entry.rel] = dict(entry.policy)
            return counting_runner(analysis)

        code, _, err = run(self.root, oracle=runner)
        self.assertEqual((code, err), (0, ""))
        return received

    def test_CVE_1_policy_table_is_validated_and_reaches_the_oracle(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        policy = (
            '[policy]\nmetadata_groups = ["exif", "xmp"]\nmetadata = "groups"\n'
            "quality = 75\nstrip_all = false\n"
        )
        self.write_entry("entry-a", manifest(["P01"]) + policy)
        self.assertEqual(
            self.seen_policies(),
            {
                "corpus/image/'entry-a'/cve.toml": {
                    "metadata_groups": ("exif", "xmp"),
                    "metadata": "groups",
                    "quality": 75,
                    "strip_all": False,
                }
            },
        )

    def test_CVE_2_manifest_without_policy_table_is_unchanged_and_runs_default(
        self,
    ) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"]))
        self.assertEqual(self.seen_policies(), {"corpus/image/'entry-a'/cve.toml": {}})

    def test_CVE_2_policy_table_must_be_flat_and_bounded_and_echoes_nothing(
        self,
    ) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        leak = "LEAK-ME"
        bad_tables = {
            "nested table": f"[policy.inner]\nkey = {json.dumps(leak)}\n",
            "float": "[policy]\nratio = 1.5\n",
            "list of integers": "[policy]\ngroups = [1, 2]\n",
            "mixed list": f"[policy]\ngroups = [{json.dumps(leak)}, 2]\n",
            "uppercase key": f"[policy]\nBad = {json.dumps(leak)}\n",
            "spaced key": f'[policy]\n"has space" = {json.dumps(leak)}\n',
            "control character": f'[policy]\nnote = "a\\u0007{leak}"\n',
            "long string": f'[policy]\nnote = "{"x" * 257}{leak}"\n',
            "huge integer": "[policy]\nbig = 9007199254740993\n",
            "too many keys": "[policy]\n" + "".join(f"k{i} = {i}\n" for i in range(33)),
            "too many items": "[policy]\ngroups = ["
            + ", ".join('"a"' for _ in range(65))
            + "]\n",
        }
        for name, table in bad_tables.items():
            with self.subTest(name):
                self.write_entry("entry-a", manifest(["P01"]) + table)
                code, _, err = run(self.root)
                self.assertEqual(code, 1, err)
                self.assertIn("CVE_MANIFEST_POLICY", err)
                self.assertNotIn(leak, err)

    def test_CVE_2_policy_must_be_a_table(self) -> None:
        self.write_page([row("P01", ENTRY_ID, notes="")])
        self.write_entry("entry-a", manifest(["P01"], policy=["exif"]))
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_MANIFEST_FIELD_TYPE", err)

    def test_CVE_2_manifest_policy_is_read_only_and_outside_equality(self) -> None:
        base = {
            "cls": "image",
            "rel": "corpus/image/'entry-a'/cve.toml",
            "rows": ("P01",),
            "fmt": "png",
            "sources": (SOURCE_URL,),
            "ident": ENTRY_ID,
        }
        plain = Manifest(**base)
        tuned = Manifest(**base, policy=MappingProxyType({"quality": 75}))
        with self.assertRaises(TypeError):
            tuned.policy["quality"] = 1  # type: ignore[index]
        self.assertEqual(plain, tuned)
        self.assertEqual(hash(plain), hash(tuned))

    def test_CVE_2_check_detects_drift_and_writes_are_idempotent(self) -> None:
        self.write_page([row("P01", ENTRY_ID)])
        original_block = page([row("P01", ENTRY_ID)], "x").split(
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

    def test_CVE_2_cve_check_runs_the_lfs_pointer_check_first(self) -> None:
        result = subprocess.run(
            ["make", "-n", "cve-check"],
            cwd=REPO,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("lfs_check.py", result.stdout)
        self.assertLess(
            result.stdout.index("lfs_check.py"), result.stdout.index("cve.sh --check")
        )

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
        page_problems = [
            p for p in analysis.problems if not p.code.startswith("CVE_MANIFEST_")
        ]
        self.assertEqual(page_problems, [])
        self.assertGreaterEqual(len(analysis.rows), 100)
        self.assertEqual(len(analysis.rows), rows)
        image = by_class(analysis)["image"]
        self.assertEqual(len(image.deferred), deferred)
        self.assertEqual(
            len(image.not_applicable) + len(image.deferred), not_applicable
        )
        self.assertEqual(len(image.planned) + len(image.covered), planned)

    def test_CVE_2_malformed_row_is_named_by_line_without_echoing_cells(self) -> None:
        bad = f"| P09 | PNG | {ENTRY_ID} | {ROW_BUG} | SECRET-CELL-77 | {SOURCE} | planned |"
        self.write_page([row("P01", ENTRY_ID), bad])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_MALFORMED", err)
        self.assertIn("line", err)
        self.assertNotIn("SECRET-CELL-77", err)

    def test_CVE_2_stray_pipe_line_in_a_block_is_malformed(self) -> None:
        self.write_page([row("P01", ENTRY_ID), "stray | SECRET-STRAY-99 text"])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_MALFORMED", err)
        self.assertIn("line", err)
        self.assertNotIn("SECRET-STRAY-99", err)

    def test_CVE_2_row_status_must_be_planned_or_carry_a_reason(self) -> None:
        self.write_page([row("P01", ENTRY_ID, status="later")])
        code, _, err = run(self.root)
        self.assertEqual(code, 1)
        self.assertIn("CVE_ROW_STATUS", err)

    def test_CVE_2_release_message_lists_ten_refs_and_the_next_steps(self) -> None:
        rows = [
            row(f"P{number:02d}", f"class-synthetic-{number:02d}")
            for number in range(1, 13)
        ]
        self.write_page(rows)
        code, _, err = run(self.root, "--release")
        self.assertEqual(code, 1)
        self.assertIn("P10 and 2 more", err)
        self.assertNotIn("P11", err)
        self.assertIn("add corpus/image/<slug>/cve.toml with rows = [...] per row", err)
        self.assertIn("mark the row not-applicable", err)

    def test_CVE_2_generated_section_counts_planned_refs_by_prefix(self) -> None:
        self.write_page(
            [
                row("P01", ENTRY_ID),
                row("P02", "class-b"),
                row("A01", "class-c", fmt="APNG"),
            ]
        )
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn(
            "Planned in scope (image): P 2, A 1; full list: make cve", self.page_text()
        )

    def test_CVE_2_status_text_for_a_class_without_a_block_is_no_curated_block(
        self,
    ) -> None:
        self.write_page([row("P01", ENTRY_ID)])
        self.assertEqual(
            by_class(ledger.analyse(self.root))["pdf"].status, "no curated block"
        )
        self.assertEqual(run(self.root)[0], 0)
        self.assertIn("| pdf | 0 | 0 | 0 | 0 | no curated block |", self.page_text())
        self.assertIn("| pdf | planned |", self.page_text())

    def test_CVE_2_ledger_page_is_replaced_atomically_without_leftovers(self) -> None:
        self.write_page([row("P01", ENTRY_ID)])
        self.assertEqual(run(self.root)[0], 0)
        self.assertEqual(
            sorted(os.listdir(self.root / "docs/testing")), ["CVE-COVERAGE.md"]
        )
        self.assertIn(ledger.GEN_BEGIN, self.page_text())


if __name__ == "__main__":
    unittest.main()
