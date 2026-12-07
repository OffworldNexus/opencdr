"""Derive the Unicode tables of the metadata text predicate from the parsed UCD (ADR-0004 decision 9, images-ir §4.7).

`allowed`: assigned, `NFC_Quick_Check = Yes`, General Category not Cc Cf Cs Co Cn Zl Zp, not a noncharacter,
not Default_Ignorable_Code_Point. `ccc`: the non-zero canonical combining classes. `joining`: the
DerivedJoiningType rows L, R, D, C, T. `emojiVsBases`: the bases of emoji-variation-sequences.txt.
`invisible`: Cc, Cf, Zl, Zp and Default_Ignorable_Code_Point, the set the hard-deny list and the context set
must cover exactly (checked in Lean, in Rust and by the exhaustive suite).

The `Maybe` rule of #178 (ir-proofs.md §3.1) adds three tables:

- `maybe`: `NFC_Quick_Check = Maybe` with the other filters of `allowed`.
- `decomposable`: starters (`ccc = 0`) with a canonical decomposition, and the Hangul syllables; restricted to
  `allowed` or `maybe`.
- `composing`: the pairs `(a, b)` that compose under NFC, as rows `(b, aLo, aHi)`. A pair is the primary
  composite of a canonical two-code-point decomposition that is not a full composition exclusion (the
  exclusions of `CompositionExclusions.txt`, the singletons and the non-starter decompositions), except that a
  pair whose `a` is decomposable and whose `b` is a mark (`ccc b > 0`) is left out. Plus the decomposition-led
  pairs: for each `maybe` code point `C` with a canonical decomposition, whose fully decomposed first code point
  is `d`, every `a` that has a primary composite with `d` gives the pair `(a, C)`.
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
HANGUL_SYLLABLES = (0xAC00, 0xD7A3)


@dataclass(frozen=True)
class Tables:
    """The generated tables: sorted, non-overlapping inclusive ranges, and the `composing` rows."""

    allowed: tuple[tuple[int, int], ...]
    ccc: tuple[tuple[int, int, int], ...]
    joining: tuple[tuple[int, int, str], ...]
    emoji_vs_bases: tuple[tuple[int, int], ...]
    invisible: tuple[tuple[int, int], ...]
    maybe: tuple[tuple[int, int], ...]
    decomposable: tuple[tuple[int, int], ...]
    composing: tuple[tuple[int, int, int], ...]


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


def _nfc_qc(text: str) -> tuple[bytearray, bytearray]:
    """`(Yes, Maybe)` masks of NFC_Quick_Check: Yes is the default for unlisted code points; N and M are not Yes."""
    name = "DerivedNormalizationProps.txt"
    yes = bytearray(b"\x01") * CODE_POINTS
    maybe = bytearray(CODE_POINTS)
    for number, fields in records(name, text):
        if fields[1] != "NFC_QC":
            continue
        if len(fields) < 3 or fields[2] not in ("N", "M", "Y"):
            raise UcdError(f"{name}:{number}: unexpected NFC_QC value")
        if fields[2] != "Y":
            lo, hi = span(name, number, fields[0])
            yes[lo : hi + 1] = bytes(hi + 1 - lo)
            if fields[2] == "M":
                maybe[lo : hi + 1] = b"\x01" * (hi + 1 - lo)
    return yes, maybe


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


def _canonical_decompositions(text: str) -> dict[int, tuple[int, ...]]:
    """The canonical decompositions (untagged, field 5 of UnicodeData) of single code points."""
    name = "UnicodeData.txt"
    out: dict[int, tuple[int, ...]] = {}
    for number, fields in records(name, text, comments=False):
        if len(fields) < 6 or not fields[5] or fields[5].startswith("<"):
            continue
        cp = code_point(name, number, fields[0])
        try:
            out[cp] = tuple(int(part, 16) for part in fields[5].split())
        except ValueError as error:
            raise UcdError(
                f"{name}:{number}: a decomposition is not hexadecimal"
            ) from error
    return out


def _code_point_set(name: str, text: str) -> set[int]:
    """Every code point the file lists, one `XXXX` or `XXXX..YYYY` per data line (a `#` starts a comment)."""
    listed: set[int] = set()
    for number, raw in enumerate(text.splitlines(), start=1):
        body = raw.split("#", 1)[0].strip()
        if body:
            lo, hi = span(name, number, body)
            listed.update(range(lo, hi + 1))
    return listed


def _runs(data: bytes | bytearray) -> list[tuple[int, int, int]]:
    """Maximal runs of one non-zero byte value: `(lo, hi, value)`, sorted."""
    return [
        (match.start(), match.end() - 1, match.group(0)[0])
        for match in re.finditer(rb"(?s)([\x01-\xff])\1*", data)
    ]


def _full_first(cp: int, decomposition: dict[int, tuple[int, ...]]) -> int:
    """The first code point of the fully decomposed canonical decomposition of `cp` (`cp` if it has none)."""
    while cp in decomposition:
        cp = decomposition[cp][0]
    return cp


def _composing_rows(pairs: set[tuple[int, int]]) -> tuple[tuple[int, int, int], ...]:
    """`(a, b)` pairs as rows `(b, aLo, aHi)`: for one `b`, consecutive `a` values form one row."""
    by_second: dict[int, list[int]] = {}
    for a, b in pairs:
        by_second.setdefault(b, []).append(a)
    rows: list[tuple[int, int, int]] = []
    for b in sorted(by_second):
        run = sorted(by_second[b])
        lo = hi = run[0]
        for a in run[1:]:
            if a == hi + 1:
                hi = a
            else:
                rows.append((b, lo, hi))
                lo = hi = a
        rows.append((b, lo, hi))
    return tuple(rows)


def build_tables(files: dict[str, str]) -> Tables:
    """Derive every table from the pinned files' text."""
    allowed_category, invisible_category = _category_masks(
        files["DerivedGeneralCategory.txt"]
    )
    nfc_yes, nfc_maybe = _nfc_qc(files["DerivedNormalizationProps.txt"])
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
    maybe = bytes(
        int(bool(mark and category and not nchar and not di))
        for mark, category, nchar, di in zip(
            nfc_maybe, allowed_category, noncharacter, ignorable, strict=True
        )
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

    # #178: the Maybe rule's three tables.
    decomposition = _canonical_decompositions(files["UnicodeData.txt"])
    starter = bytearray(CODE_POINTS)
    for cp in decomposition:
        if not ccc[cp]:
            starter[cp] = 1
    lo, hi = HANGUL_SYLLABLES
    starter[lo : hi + 1] = b"\x01" * (hi + 1 - lo)
    decomposable = bytes(
        int(bool(is_starter and (ok or mark)))
        for is_starter, ok, mark in zip(starter, allowed, maybe, strict=True)
    )
    exclusions = _code_point_set(
        "CompositionExclusions.txt", files["CompositionExclusions.txt"]
    )
    full_exclusion = set(exclusions)
    for cp, parts in decomposition.items():
        if len(parts) == 1 or ccc[parts[0]]:
            full_exclusion.add(cp)
    primary = [
        (parts[0], parts[1], cp)
        for cp, parts in decomposition.items()
        if len(parts) == 2 and cp not in full_exclusion
    ]
    pairs = {(a, b) for a, b, _ in primary if not (decomposable[a] and ccc[b])}
    primary_seconds: dict[int, set[int]] = {}
    for a, b, _ in primary:
        primary_seconds.setdefault(b, set()).add(a)
    for cp in decomposition:
        if maybe[cp]:
            first = _full_first(cp, decomposition)
            for a in primary_seconds.get(first, ()):
                pairs.add((a, cp))

    return Tables(
        allowed=tuple((lo, hi) for lo, hi, _ in _runs(allowed)),
        ccc=tuple(_runs(ccc)),
        joining=tuple((lo, hi, JOINING_NAMES[code]) for lo, hi, code in _runs(joining)),
        emoji_vs_bases=tuple((lo, hi) for lo, hi, _ in _runs(emoji)),
        invisible=tuple((lo, hi) for lo, hi, _ in _runs(invisible)),
        maybe=tuple((lo, hi) for lo, hi, _ in _runs(maybe)),
        decomposable=tuple((lo, hi) for lo, hi, _ in _runs(decomposable)),
        composing=_composing_rows(pairs),
    )
