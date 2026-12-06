"""Derive the Unicode tables of the metadata text predicate from the parsed UCD (ADR-0004 decision 9, images-ir §4.7).

`allowed`: assigned, `NFC_Quick_Check = Yes`, General Category not Cc Cf Cs Co Cn Zl Zp, not a noncharacter,
not Default_Ignorable_Code_Point. `ccc`: the non-zero canonical combining classes. `joining`: the
DerivedJoiningType rows L, R, D, C, T. `emojiVsBases`: the bases of emoji-variation-sequences.txt.
`invisible`: Cc, Cf, Zl, Zp and Default_Ignorable_Code_Point, the set the hard-deny list and the context set
must cover exactly (checked in Lean, in Rust and by the exhaustive suite).
"""

from __future__ import annotations

import re
from dataclasses import dataclass

from ucd_tables.sources import CODE_POINTS, UcdError, code_point, records, span

# General categories that never enter `allowed`. Unlisted code points are Cn (unassigned).
EXCLUDED_CATEGORIES = frozenset({"Cc", "Cf", "Cs", "Co", "Cn", "Zl", "Zp"})
INVISIBLE_CATEGORIES = frozenset({"Cc", "Cf", "Zl", "Zp"})
JOINING_CODES = {"U": 0, "L": 1, "R": 2, "D": 3, "C": 4, "T": 5}
JOINING_NAMES = {code: name for name, code in JOINING_CODES.items()}
EMOJI_SELECTORS = ("FE0E", "FE0F")


@dataclass(frozen=True)
class Tables:
    """The generated tables: sorted, non-overlapping inclusive ranges."""

    allowed: tuple[tuple[int, int], ...]
    ccc: tuple[tuple[int, int, int], ...]
    joining: tuple[tuple[int, int, str], ...]
    emoji_vs_bases: tuple[tuple[int, int], ...]
    invisible: tuple[tuple[int, int], ...]


def _mask_from_spans(name: str, text: str, prop: str) -> bytearray:
    """1 on every code point of the rows whose property is `prop`, else 0."""
    mask = bytearray(CODE_POINTS)
    for number, fields in records(name, text):
        if fields[1] == prop:
            lo, hi = span(name, number, fields[0])
            mask[lo : hi + 1] = b"\x01" * (hi + 1 - lo)
    return mask


def _category_masks(text: str) -> tuple[bytearray, bytearray]:
    """`(allowed category, invisible category)` masks: 1 where the General Category qualifies. Unlisted is Cn."""
    name = "DerivedGeneralCategory.txt"
    allowed = bytearray(CODE_POINTS)
    invisible = bytearray(CODE_POINTS)
    for number, fields in records(name, text):
        lo, hi = span(name, number, fields[0])
        width = hi + 1 - lo
        if fields[1] not in EXCLUDED_CATEGORIES:
            allowed[lo : hi + 1] = b"\x01" * width
        if fields[1] in INVISIBLE_CATEGORIES:
            invisible[lo : hi + 1] = b"\x01" * width
    return allowed, invisible


def _nfc_yes(text: str) -> bytearray:
    """1 where `NFC_Quick_Check = Yes` (the default for unlisted code points); 0 for `N` and `M`."""
    name = "DerivedNormalizationProps.txt"
    mask = bytearray(b"\x01") * CODE_POINTS
    for number, fields in records(name, text):
        if fields[1] != "NFC_QC":
            continue
        if len(fields) < 3 or fields[2] not in ("N", "M", "Y"):
            raise UcdError(f"{name}:{number}: unexpected NFC_QC value")
        if fields[2] != "Y":
            lo, hi = span(name, number, fields[0])
            mask[lo : hi + 1] = bytes(hi + 1 - lo)
    return mask


def _unicode_data_rows(text: str) -> list[tuple[int, int, int]]:
    """`(lo, hi, ccc)` for every UnicodeData row; `<..., First>` and `<..., Last>` pairs become one range."""
    name = "UnicodeData.txt"
    rows: list[tuple[int, int, int]] = []
    first: int | None = None
    for number, fields in records(name, text, comments=False):
        if len(fields) < 4 or not fields[3].isdigit():
            raise UcdError(f"{name}:{number}: expected a canonical combining class")
        cp = code_point(name, number, fields[0])
        ccc = int(fields[3])
        if fields[1].endswith(", First>"):
            first = cp
        elif fields[1].endswith(", Last>"):
            if first is None:
                raise UcdError(f"{name}:{number}: a Last row without a First row")
            rows.append((first, cp, ccc))
            first = None
        else:
            rows.append((cp, cp, ccc))
    return rows


def _runs(data: bytes | bytearray) -> list[tuple[int, int, int]]:
    """Maximal runs of one non-zero byte value: `(lo, hi, value)`, sorted."""
    return [
        (match.start(), match.end() - 1, match.group(0)[0])
        for match in re.finditer(rb"(?s)([\x01-\xff])\1*", data)
    ]


def build_tables(files: dict[str, str]) -> Tables:
    """Derive every table from the pinned files' text."""
    allowed_category, invisible_category = _category_masks(
        files["DerivedGeneralCategory.txt"]
    )
    nfc_yes = _nfc_yes(files["DerivedNormalizationProps.txt"])
    noncharacter = _mask_from_spans(
        "PropList.txt", files["PropList.txt"], "Noncharacter_Code_Point"
    )
    ignorable = _mask_from_spans(
        "DerivedCoreProperties.txt",
        files["DerivedCoreProperties.txt"],
        "Default_Ignorable_Code_Point",
    )
    allowed = bytes(
        int(bool(category and yes and not nchar and not di))
        for category, yes, nchar, di in zip(
            allowed_category, nfc_yes, noncharacter, ignorable, strict=True
        )
    )
    invisible = bytes(
        int(bool(category or di))
        for category, di in zip(invisible_category, ignorable, strict=True)
    )

    ccc = bytearray(CODE_POINTS)
    for lo, hi, value in _unicode_data_rows(files["UnicodeData.txt"]):
        if value:
            ccc[lo : hi + 1] = bytes([value]) * (hi + 1 - lo)

    joining = bytearray(CODE_POINTS)
    name = "DerivedJoiningType.txt"
    for number, fields in records(name, files[name]):
        code = JOINING_CODES.get(fields[1])
        if code is None:
            raise UcdError(f"{name}:{number}: unknown joining type")
        lo, hi = span(name, number, fields[0])
        joining[lo : hi + 1] = bytes([code]) * (hi + 1 - lo)

    emoji = bytearray(CODE_POINTS)
    name = "emoji-variation-sequences.txt"
    for number, fields in records(name, files[name]):
        parts = fields[0].split()
        if len(parts) != 2 or parts[1] not in EMOJI_SELECTORS:
            raise UcdError(f"{name}:{number}: expected a base and FE0E or FE0F")
        emoji[code_point(name, number, parts[0])] = 1

    return Tables(
        allowed=tuple((lo, hi) for lo, hi, _ in _runs(allowed)),
        ccc=tuple(_runs(ccc)),
        joining=tuple((lo, hi, JOINING_NAMES[code]) for lo, hi, code in _runs(joining)),
        emoji_vs_bases=tuple((lo, hi) for lo, hi, _ in _runs(emoji)),
        invisible=tuple((lo, hi) for lo, hi, _ in _runs(invisible)),
    )
