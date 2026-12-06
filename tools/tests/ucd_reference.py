"""An independent reading of the pinned UCD, for the exhaustive cross-check (ir-proofs.md §4, IMG-4).

It shares only the input text with `tools/gen_ucd_tables.py`, and it takes a different route to each
answer: General Category comes from the `UnicodeData.txt` rows (First/Last pairs as spans, every unlisted
code point `Cn`) where the generator reads `DerivedGeneralCategory.txt`; each property is a set of code
points, filled one code point at a time, where the generator fills masks span by span; and the answers
are plain per-code-point arrays. `tables_exhaustive.py` compares both readings over every code point.
"""

from __future__ import annotations

from dataclasses import dataclass

CODE_POINTS = 0x110000
# General categories that never enter `allowed` (Cn: unassigned, which UnicodeData does not list).
EXCLUDED_CATEGORIES = frozenset({"Cc", "Cf", "Cs", "Co", "Cn", "Zl", "Zp"})
# The categories of the invisible set; Default_Ignorable_Code_Point is added from its own file.
INVISIBLE_CATEGORIES = frozenset({"Cc", "Cf", "Zl", "Zp"})
JOINING_CODES = {"U": 0, "L": 1, "R": 2, "D": 3, "C": 4, "T": 5}
EMOJI_SELECTORS = frozenset({"FE0E", "FE0F"})


@dataclass(frozen=True)
class Reference:
    """One byte per code point for each answer (`bytes` of length `CODE_POINTS`)."""

    allowed: bytes
    ccc: bytes
    joining: bytes
    emoji_bases: bytes
    invisible: bytes
    noncharacter: bytes


def _data_rows(text: str) -> list[list[str]]:
    rows: list[list[str]] = []
    for raw in text.splitlines():
        body = raw.partition("#")[0].strip()
        if body:
            rows.append([field.strip() for field in body.split(";")])
    return rows


def _span(field: str) -> range:
    first, _, last = field.partition("..")
    return range(int(first, 16), int(last or first, 16) + 1)


def build(files: dict[str, str]) -> Reference:
    """Read the pinned files' text into one answer per code point."""
    category: dict[int, str] = {}
    ccc = bytearray(CODE_POINTS)
    pending_first: int | None = None
    for fields in _data_rows(files["UnicodeData.txt"]):
        point = int(fields[0], 16)
        if fields[1].endswith(", First>"):
            pending_first = point
            continue
        if fields[1].endswith(", Last>") and pending_first is not None:
            span = range(pending_first, point + 1)
            pending_first = None
        else:
            span = range(point, point + 1)
        for each in span:
            category[each] = fields[2]
            ccc[each] = int(fields[3])

    nfc_not_yes: set[int] = set()
    for fields in _data_rows(files["DerivedNormalizationProps.txt"]):
        if fields[1] == "NFC_QC" and fields[2] in ("N", "M"):
            nfc_not_yes.update(_span(fields[0]))

    noncharacters: set[int] = set()
    for fields in _data_rows(files["PropList.txt"]):
        if fields[1] == "Noncharacter_Code_Point":
            noncharacters.update(_span(fields[0]))

    ignorable: set[int] = set()
    for fields in _data_rows(files["DerivedCoreProperties.txt"]):
        if fields[1] == "Default_Ignorable_Code_Point":
            ignorable.update(_span(fields[0]))

    joining = bytearray(CODE_POINTS)
    for fields in _data_rows(files["DerivedJoiningType.txt"]):
        for each in _span(fields[0]):
            joining[each] = JOINING_CODES[fields[1]]

    emoji = bytearray(CODE_POINTS)
    for fields in _data_rows(files["emoji-variation-sequences.txt"]):
        base, selector = fields[0].split()
        if selector in EMOJI_SELECTORS:
            emoji[int(base, 16)] = 1

    allowed = bytearray(CODE_POINTS)
    invisible = bytearray(CODE_POINTS)
    nonchar = bytearray(CODE_POINTS)
    for point in range(CODE_POINTS):
        cat = category.get(point, "Cn")
        if point in noncharacters:
            nonchar[point] = 1
        if point in ignorable or cat in INVISIBLE_CATEGORIES:
            invisible[point] = 1
        if (
            cat not in EXCLUDED_CATEGORIES
            and point not in nfc_not_yes
            and point not in noncharacters
            and point not in ignorable
        ):
            allowed[point] = 1

    return Reference(
        allowed=bytes(allowed),
        ccc=bytes(ccc),
        joining=bytes(joining),
        emoji_bases=bytes(emoji),
        invisible=bytes(invisible),
        noncharacter=bytes(nonchar),
    )
