"""Exhaustive cross-checks of the generated Unicode tables (ADR-0004 decision 9, ir-proofs.md §3.1, §4, IMG-4).

Run by `make tables-check`, not by `make tools-test` (it needs the pinned UCD files in the cache). Every code
point from U+0000 to U+10FFFF is compared with an independent reading of the same files (`ucd_reference.py`).
The `Maybe` tables of #178 are compared per code point and per pair, against a UAX #15 normaliser built from the
pinned files, and the normaliser is cross-checked against Python's `unicodedata`. The spec's hard-deny list is
checked against the generated invisible set in Lean (`AuditCases.lean`) and in Rust (`tables::text`), not here:
reading those sources from Python would be a source scrape.
"""

from __future__ import annotations

import itertools
import unicodedata
import unittest
from collections.abc import Iterable

import gen_ucd_tables as generator

from . import ucd_reference

CODE_POINTS = generator.CODE_POINTS
UCD_BASES_OF_EMOJI_VARIATION = (
    371  # ir-proofs.md §3: the bases of emoji-variation-sequences.txt
)
NONCHARACTERS = 66  # FDD0..FDEF (32), and xFFFE and xFFFF in each of the 17 planes (34)
# ir-proofs.md §3.1 sizes (#178), as the generator derives them. Each is a pinned count: a change is a review item.
MAYBE_CODE_POINTS = 132
MAYBE_RANGES = 49
DECOMPOSABLE_CODE_POINTS = 12133
DECOMPOSABLE_RANGES = 202
COMPOSING_PAIRS = 727
COMPOSING_ROWS = 560
COMPOSING_SECOND_CODE_POINTS = 84
DECOMPOSITION_LED_PAIRS = 17
PRIMARY_COMPOSITES = (
    961  # canonical two-code-point decompositions outside Full_Composition_Exclusion
)
# The assigned code points of Unicode 17.0.0 (`unicodedata`, 17.0.0): the floor of the cross-check. A Python on an
# older Unicode version assigns fewer, and the cross-check fails rather than passing on fewer comparisons.
UNICODE_17_ASSIGNED = 299382


def _expand(ranges: Iterable[tuple[int, int, int]]) -> bytes:
    """One byte per code point: the value of the range that holds it, else 0."""
    out = bytearray(CODE_POINTS)
    for lo, hi, value in ranges:
        out[lo : hi + 1] = bytes([value]) * (hi + 1 - lo)
    return bytes(out)


def _first_difference(actual: bytes, expected: bytes, what: str) -> str:
    index = next(
        (
            i
            for i, pair in enumerate(zip(actual, expected, strict=True))
            if pair[0] != pair[1]
        ),
        -1,
    )
    if index < 0:
        return ""
    return (
        f"{what}: first difference at U+{index:04X} "
        f"(generated {actual[index]}, UCD reading {expected[index]})"
    )


def _rows_to_pairs(rows: Iterable[tuple[int, int, int]]) -> set[tuple[int, int]]:
    """`(b, aLo, aHi)` rows expanded to the `(a, b)` pairs they list."""
    return {(a, b) for b, lo, hi in rows for a in range(lo, hi + 1)}


def _assigned(point: int) -> bool:
    return unicodedata.category(chr(point)) != "Cn"


class ExhaustiveUcdTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        files = generator.load_files(generator.cache_dir())
        cls.tables = generator.build_tables(files)
        cls.reference = ucd_reference.build(files)
        cls.allowed = _expand((lo, hi, 1) for lo, hi in cls.tables.allowed)
        cls.ccc = _expand(cls.tables.ccc)
        cls.joining = _expand(
            (lo, hi, generator.JOINING_CODES[kind])
            for lo, hi, kind in cls.tables.joining
        )
        cls.emoji = _expand((lo, hi, 1) for lo, hi in cls.tables.emoji_vs_bases)
        cls.invisible = _expand((lo, hi, 1) for lo, hi in cls.tables.invisible)
        cls.maybe = _expand((lo, hi, 1) for lo, hi in cls.tables.maybe)
        cls.decomposable = _expand((lo, hi, 1) for lo, hi in cls.tables.decomposable)

    def assertSameAt(self, actual: bytes, expected: bytes, what: str) -> None:
        difference = _first_difference(actual, expected, what)
        self.assertEqual(difference, "", difference)

    def test_img_4_allowed_matches_the_ucd_at_every_code_point(self) -> None:
        self.assertSameAt(self.allowed, self.reference.allowed, "allowed")

    def test_img_4_canonical_combining_classes_match_the_ucd_at_every_code_point(
        self,
    ) -> None:
        self.assertSameAt(self.ccc, self.reference.ccc, "ccc")

    def test_img_4_joining_types_match_the_ucd_at_every_code_point(self) -> None:
        self.assertSameAt(self.joining, self.reference.joining, "joining")

    def test_img_4_emoji_variation_bases_are_the_ucd_bases(self) -> None:
        self.assertSameAt(self.emoji, self.reference.emoji_bases, "emojiVsBases")
        self.assertEqual(
            self.reference.emoji_bases.count(1), UCD_BASES_OF_EMOJI_VARIATION
        )

    def test_img_4_invisible_set_matches_the_ucd_at_every_code_point(self) -> None:
        self.assertSameAt(self.invisible, self.reference.invisible, "invisible")

    def test_img_4_maybe_set_matches_the_ucd_at_every_code_point(self) -> None:
        self.assertSameAt(self.maybe, self.reference.maybe, "maybe")
        self.assertEqual(self.reference.maybe.count(1), MAYBE_CODE_POINTS)
        self.assertEqual(len(self.tables.maybe), MAYBE_RANGES)

    def test_img_4_decomposable_set_matches_the_ucd_normaliser_at_every_code_point(
        self,
    ) -> None:
        self.assertSameAt(
            self.decomposable, self.reference.decomposable, "decomposable"
        )
        self.assertEqual(self.reference.decomposable.count(1), DECOMPOSABLE_CODE_POINTS)
        self.assertEqual(len(self.tables.decomposable), DECOMPOSABLE_RANGES)

    def test_img_4_composing_pairs_match_the_ucd_normaliser_pair_by_pair(self) -> None:
        generated = _rows_to_pairs(self.tables.composing)
        expected = set(self.reference.composing)
        only_generated = sorted(generated - expected)[:5]
        only_reference = sorted(expected - generated)[:5]
        self.assertEqual(
            (only_generated, only_reference),
            ([], []),
            "composing: generated-only pairs (first five) and reference-only pairs",
        )
        self.assertEqual(len(generated), COMPOSING_PAIRS)
        self.assertEqual(len(self.tables.composing), COMPOSING_ROWS)
        self.assertEqual(
            len({b for b, _, _ in self.tables.composing}), COMPOSING_SECOND_CODE_POINTS
        )
        self.assertEqual(len(self.reference.decomposition_led), DECOMPOSITION_LED_PAIRS)
        self.assertEqual(len(self.reference.primary_all), PRIMARY_COMPOSITES)

    def test_img_4_maybe_and_allowed_are_disjoint_and_decomposable_is_inside_them(
        self,
    ) -> None:
        for point in range(CODE_POINTS):
            if self.maybe[point]:
                self.assertEqual(self.allowed[point], 0, f"U+{point:04X} in both")
            if self.decomposable[point]:
                self.assertTrue(
                    self.allowed[point] or self.maybe[point],
                    f"U+{point:04X} is decomposable outside allowed and maybe",
                )
        self.assertTrue(self.decomposable[0xAC00] and self.decomposable[0xD7A3])

    def test_img_4_every_composing_second_code_point_is_maybe(self) -> None:
        for b, _, _ in self.tables.composing:
            self.assertEqual(
                self.maybe[b], 1, f"composing second U+{b:04X} is not maybe"
            )

    def test_img_4_composing_rows_are_sorted_and_disjoint_per_second(self) -> None:
        for b, lo, hi in self.tables.composing:
            self.assertLessEqual(lo, hi, f"row for U+{b:04X} runs backwards")
        for (b1, _, hi1), (b2, lo2, _) in itertools.pairwise(self.tables.composing):
            if b1 == b2:
                self.assertLess(hi1, lo2, f"rows overlap for U+{b1:04X}")
            else:
                self.assertLess(b1, b2, "rows are not sorted by second code point")

    def test_img_4_tables_are_sorted_disjoint_and_inside_unicode(self) -> None:
        tables = {
            "allowed": [(lo, hi) for lo, hi in self.tables.allowed],
            "ccc": [(lo, hi) for lo, hi, _ in self.tables.ccc],
            "joining": [(lo, hi) for lo, hi, _ in self.tables.joining],
            "emojiVsBases": list(self.tables.emoji_vs_bases),
            "invisible": list(self.tables.invisible),
            "maybe": list(self.tables.maybe),
            "decomposable": list(self.tables.decomposable),
        }
        for name, ranges in tables.items():
            with self.subTest(table=name):
                for lo, hi in ranges:
                    self.assertLessEqual(lo, hi)
                    self.assertLess(hi, CODE_POINTS)
                for (_, before), (after, _) in itertools.pairwise(ranges):
                    self.assertLess(before, after)

    def test_img_4_noncharacters_are_the_66_unicode_noncharacters(self) -> None:
        expected = bytearray(CODE_POINTS)
        for cp in range(0xFDD0, 0xFDF0):
            expected[cp] = 1
        for plane in range(0x11):
            expected[plane * 0x10000 + 0xFFFE] = 1
            expected[plane * 0x10000 + 0xFFFF] = 1
        self.assertEqual(self.reference.noncharacter.count(1), NONCHARACTERS)
        self.assertSameAt(
            self.reference.noncharacter, bytes(expected), "Noncharacter_Code_Point"
        )

    def test_img_4_surrogates_and_noncharacters_are_never_allowed(self) -> None:
        self.assertEqual(self.allowed[0xD800:0xE000], bytes(0xE000 - 0xD800))
        for point in range(CODE_POINTS):
            if self.reference.noncharacter[point]:
                self.assertEqual(
                    self.allowed[point], 0, f"U+{point:04X} is a noncharacter"
                )

    def test_img_4_allowed_code_points_are_nfc_stable_in_the_running_unicode_version(
        self,
    ) -> None:
        # `unicodedata` is this interpreter's Unicode version (`unicodedata.unidata_version`); the check covers
        # only the code points it assigns. A code point it does not assign is skipped, not failed.
        for point in range(CODE_POINTS):
            if not self.allowed[point]:
                continue
            char = chr(point)
            if unicodedata.category(char) == "Cn":
                continue
            self.assertTrue(
                unicodedata.is_normalized("NFC", char),
                f"U+{point:04X} is allowed but not NFC-stable ({unicodedata.unidata_version})",
            )

    def test_img_4_uax15_reference_agrees_with_unicodedata_on_assigned_code_points(
        self,
    ) -> None:
        """The #178 cross-check against Python's `unicodedata`: it FAILS on zero comparisons, and on fewer assigned
        code points than Unicode 17 has (so a Python on an older Unicode cannot pass by comparing less)."""
        assigned = [point for point in range(CODE_POINTS) if _assigned(point)]
        print(
            f"UAX #15 cross-check: unicodedata {unicodedata.unidata_version}, "
            f"{len(assigned)} assigned code points compared (Unicode 17 has {UNICODE_17_ASSIGNED})"
        )
        self.assertGreater(
            len(assigned), 0, "the cross-check compared zero code points"
        )
        self.assertGreaterEqual(
            len(assigned),
            UNICODE_17_ASSIGNED,
            "fewer assigned code points than Unicode 17: this interpreter's unicodedata is older. `make tables-exhaustive` "
            "runs this test on UNICODEDATA_PYTHON (the Makefile, 3.15 = Unicode 17.0.0); run it with that interpreter",
        )
        for point in assigned:
            if self.allowed[point] or self.maybe[point]:
                char = chr(point)
                starter_with_decomposition = (
                    unicodedata.combining(char) == 0
                    and unicodedata.normalize("NFD", char) != char
                ) or 0xAC00 <= point <= 0xD7A3
                self.assertEqual(
                    bool(self.decomposable[point]),
                    starter_with_decomposition
                    and bool(self.allowed[point] or self.maybe[point]),
                    f"U+{point:04X}: decomposable disagrees with unicodedata",
                )
        pairs_checked = 0
        for (first, second), composite in self.reference.primary_all.items():
            pairs_checked += 1
            self.assertEqual(
                unicodedata.normalize("NFC", chr(first) + chr(second)),
                chr(composite),
                f"U+{first:04X} U+{second:04X} does not compose to U+{composite:04X}",
            )
        for first, point in self.reference.decomposition_led:
            head = unicodedata.normalize("NFD", chr(point))[0]
            pairs_checked += 1
            self.assertEqual(
                len(unicodedata.normalize("NFC", chr(first) + head)),
                1,
                f"U+{first:04X} with U+{ord(head):04X} does not compose",
            )
        print(f"UAX #15 cross-check: {pairs_checked} composition pairs compared")
        self.assertGreater(pairs_checked, 0, "the cross-check compared zero pairs")


if __name__ == "__main__":
    unittest.main()
