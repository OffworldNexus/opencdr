"""Story CVE-2: an identify entry may assert its typed rejection code, and no other entry may.

Each test runs the real generator on a temporary repository, as test_cve_ledger.py does: a curated
page, TOML manifests and inert input bytes that are hashed for real. The last test reads the
committed corpus without running any gate and checks its floor: the 659 entries that predate the
WebP odd-dimension positive-path entry. The corpus only grows, so the count is a floor, not an exact
pin. The last test also pins the typed code of the 35 committed identify entries.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

import cve_expect_code as expect_code
import cve_ledger as ledger
from cve_model import BUG_CLASSES

from tests.test_cve_ledger import (
    ENTRY_ID,
    INPUT,
    REPO,
    by_class,
    manifest,
    page,
    row,
    run,
)

IDENTIFY_FILE = "input.jp2"
IDENTIFY = {
    "format": "jp2",
    "file": IDENTIFY_FILE,
    "family": "identify",
    "expect": "rejected",
}
COMMITTED_ENTRIES_FLOOR = 659


def identify_codes():
    """The corpus generator's table of identify codes (corpus/image/_lib/identify_codes.py)."""
    sys.path.insert(0, str(REPO / "corpus/image"))
    try:
        from _lib import identify_codes as codes
    finally:
        sys.path.remove(str(REPO / "corpus/image"))
    return codes


IDENTIFY_ENTRIES = 35
# Identify inputs that match no rule of docs/design/images-ir.md section 4.3: refused as unknown-format.
NEAR_MISSES = {
    "class-identify-jp2-signature-box-truncated-11-bytes",
    "class-identify-jp2-jp2-brand-in-ftyp-at-offset-4",
    "class-identify-j2k-codestream-soc-then-eoc",
    "class-identify-j2k-codestream-cod-before-siz",
    "class-identify-svg-xml-stylesheet-prologue-before-root",
    "class-identify-svg-uppercase-root-name",
    "class-identify-svg-root-name-svgx",
    "class-identify-svg-html-page-holding-an-svg",
}


class CveExpectCodeStoryTest(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / ledger.DOC).parent.mkdir(parents=True)
        (self.root / ledger.DOC).write_text(
            page([row("X01", ENTRY_ID, notes="")], "Totals: 1 rows (synthetic)"),
            encoding="utf-8",
        )

    def write_entry(self, toml: str) -> None:
        target = self.root / "corpus/image/entry-a"
        target.mkdir(parents=True, exist_ok=True)
        (target / "cve.toml").write_text(toml, encoding="utf-8")
        (target / IDENTIFY_FILE).write_bytes(INPUT)

    def identify(self, **overrides: object) -> str:
        return manifest(["X01"], **{**IDENTIFY, **overrides})

    def test_CVE_2_unsupported_format_names_its_input_format_in_the_manifest(
        self,
    ) -> None:
        self.write_entry(
            self.identify(
                expect_code="unsupported-format", expect_input_format="jpeg2000"
            )
        )
        analysis = ledger.analyse(self.root)
        self.assertEqual(analysis.problems, [])
        (entry,) = analysis.manifests
        self.assertEqual(
            (entry.expect_code, entry.expect_input_format),
            ("unsupported-format", "jpeg2000"),
        )
        code, _, err = run(self.root)
        self.assertEqual((code, err), (0, ""))

    def test_CVE_2_unknown_format_asserts_its_code_without_an_input_format(
        self,
    ) -> None:
        self.write_entry(self.identify(expect_code="unknown-format"))
        analysis = ledger.analyse(self.root)
        self.assertEqual(analysis.problems, [])
        (entry,) = analysis.manifests
        self.assertEqual(
            (entry.expect_code, entry.expect_input_format), ("unknown-format", "")
        )
        code, _, err = run(self.root)
        self.assertEqual((code, err), (0, ""))

    def test_CVE_2_typed_code_rules_are_enforced_and_name_no_value(self) -> None:
        cases = {
            "unsupported-format without input_format": {
                "expect_code": "unsupported-format"
            },
            "unknown-format with input_format": {
                "expect_code": "unknown-format",
                "expect_input_format": "heic",
            },
            "input_format alone": {"expect_input_format": "heic"},
            "code outside the closed set": {"expect_code": "SECRET-CODE-61"},
            "input_format outside the closed set": {
                "expect_code": "unsupported-format",
                "expect_input_format": "SECRET-FORMAT-62",
            },
            "non-identify family": {
                "family": "SECRET-FAMILY-63",
                "expect_code": "unsupported-format",
                "expect_input_format": "jpeg2000",
            },
            "expect either": {"expect": "either", "expect_code": "unknown-format"},
            "expect disarmed": {
                "expect": "disarmed",
                "expect_code": "unsupported-format",
                "expect_input_format": "jpeg2000",
            },
        }
        secrets = ("SECRET-CODE-61", "SECRET-FORMAT-62", "SECRET-FAMILY-63")
        for name, overrides in cases.items():
            with self.subTest(name):
                self.write_entry(self.identify(**overrides))
                code, _, err = run(self.root)
                self.assertEqual(code, 1, err)
                self.assertIn("CVE_MANIFEST_EXPECT_CODE", err)
                for secret in secrets:
                    self.assertNotIn(secret, err)

    def test_CVE_2_typed_code_keys_that_are_not_strings_are_field_type_errors(
        self,
    ) -> None:
        cases = {
            "expect_code is a number": {"expect_code": 5},
            "expect_input_format is a boolean": {
                "expect_code": "unsupported-format",
                "expect_input_format": True,
            },
        }
        for name, overrides in cases.items():
            with self.subTest(name):
                self.write_entry(self.identify(**overrides))
                code, _, err = run(self.root)
                self.assertEqual(code, 1, err)
                self.assertIn("CVE_MANIFEST_FIELD_TYPE", err)
                self.assertNotIn("CVE_MANIFEST_EXPECT_CODE", err)

    def test_CVE_2_entry_without_the_typed_keys_has_empty_typed_fields(self) -> None:
        self.write_entry(manifest(["X01"], file=IDENTIFY_FILE, format="jp2"))
        analysis = ledger.analyse(self.root)
        self.assertEqual(analysis.problems, [])
        (entry,) = analysis.manifests
        self.assertEqual((entry.expect_code, entry.expect_input_format), ("", ""))
        self.assertEqual(run(self.root)[0], 0)

    def test_CVE_2_entry_with_an_invalid_typed_code_covers_nothing(self) -> None:
        self.write_entry(
            self.identify(expect_code="unknown-format", expect_input_format="heic")
        )
        image = by_class(ledger.analyse(self.root))["image"]
        self.assertEqual(image.planned, ("X01",))
        self.assertEqual(image.covered, ())
        self.assertEqual(run(self.root)[0], 1)

    def test_CVE_2_odd_dimension_edge_loss_is_a_bug_class_an_entry_may_name(
        self,
    ) -> None:
        self.assertIn("odd-dimension-edge-loss", BUG_CLASSES)
        self.write_entry(self.identify(bug_class="odd-dimension-edge-loss"))
        code, _, err = run(self.root)
        self.assertEqual((code, err), (0, ""))

    def test_CVE_2_committed_corpus_loads_unchanged(self) -> None:
        analysis = ledger.analyse(REPO)
        self.assertEqual(analysis.problems, [])
        self.assertGreaterEqual(len(analysis.manifests), COMMITTED_ENTRIES_FLOOR)

    def test_CVE_2_committed_identify_entries_assert_their_typed_code(self) -> None:
        identify = {
            m.ident: m
            for m in ledger.analyse(REPO).manifests
            if m.ident.startswith("class-identify-")
        }
        self.assertEqual(len(identify), IDENTIFY_ENTRIES)
        # The one entry whose bytes the design's ORF rule does not match (`IISR`, not `IIRS`):
        # it asserts nothing until the guest or the entry is settled, never a guess.
        untyped = {i for i, m in identify.items() if not m.expect_code}
        self.assertEqual(untyped, {"class-identify-orf-iirs-little-endian"})
        unknown = {i for i, m in identify.items() if m.expect_code == "unknown-format"}
        self.assertEqual(unknown, NEAR_MISSES)
        derived = {s for s, name in identify_codes().CODES.items() if name is None}
        self.assertEqual(derived, NEAR_MISSES)
        for ident, entry in identify.items():
            if ident in NEAR_MISSES or ident in untyped:
                self.assertEqual(entry.expect_input_format, "", ident)
                continue
            self.assertEqual(entry.expect_code, "unsupported-format", ident)
            named = {"jp2": "jpeg2000", "j2k": "jpeg2000"}.get(entry.fmt, entry.fmt)
            self.assertEqual(entry.expect_input_format, named, ident)

    def test_CVE_2_every_identify_variant_has_a_row_and_every_row_a_variant(
        self,
    ) -> None:
        codes = identify_codes()
        sys.path.insert(0, str(REPO / "corpus/image"))
        try:
            from _lib import identify, identify_svg
        finally:
            sys.path.remove(str(REPO / "corpus/image"))
        slugs = {v.slug for v in identify.variants() + identify_svg.variants()}
        self.assertEqual(set(codes.CODES), slugs)
        self.assertEqual(len(slugs), IDENTIFY_ENTRIES)
        # The corpus layer keeps its own copy of the closed sets of scripts/cve_expect_code.py.
        for name in codes.CODES.values():
            if name is not None and name != codes.UNTYPED:
                self.assertIn(name, expect_code.EXPECT_INPUT_FORMATS)
        self.assertEqual({codes.UNSUPPORTED, codes.UNKNOWN}, expect_code.EXPECT_CODES)
        with self.assertRaises(KeyError) as raised:
            codes.typed_code("class-identify-svg-no-such-entry")
        self.assertIn("class-identify-svg-no-such-entry", str(raised.exception))


if __name__ == "__main__":
    unittest.main()
