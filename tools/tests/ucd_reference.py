"""An independent reading of the pinned UCD, for the exhaustive cross-check (ir-proofs.md §4, §3.1, IMG-4).

It shares only the input text with `tools/gen_ucd_tables.py`, and it takes a different route to each
answer: General Category comes from the `UnicodeData.txt` rows (First/Last pairs as spans, every unlisted
code point `Cn`) where the generator reads `DerivedGeneralCategory.txt`; each property is a set of code
points, filled one code point at a time, where the generator fills masks span by span; and the answers
are plain per-code-point arrays. `tables_exhaustive.py` compares both readings over every code point.

The `Maybe` sets of #178 are derived here by a small UAX #15 normaliser (decompose, reorder, compose) over
the pinned files, with the composition exclusions read from `CompositionExclusions.txt`. The generator derives
them from the decomposition table and the exclusions directly; the normaliser route is the independent one.
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

CODE_POINTS = 0x110000
# General categories that never enter `allowed` (Cn: unassigned, which UnicodeData does not list).
EXCLUDED_CATEGORIES = frozenset({"Cc", "Cf", "Cs", "Co", "Cn", "Zl", "Zp"})
# The categories of the invisible set; Default_Ignorable_Code_Point is added from its own file.
INVISIBLE_CATEGORIES = frozenset({"Cc", "Cf", "Zl", "Zp"})
JOINING_CODES = {"U": 0, "L": 1, "R": 2, "D": 3, "C": 4, "T": 5}
EMOJI_SELECTORS = frozenset({"FE0E", "FE0F"})

# Hangul syllables (Unicode §3.12): algorithmic, never in UnicodeData's decomposition rows.
S_BASE, L_BASE, V_BASE, T_BASE = 0xAC00, 0x1100, 0x1161, 0x11A7
L_COUNT, V_COUNT, T_COUNT = 19, 21, 28
N_COUNT = V_COUNT * T_COUNT
S_COUNT = L_COUNT * N_COUNT


@dataclass(frozen=True)
class Reference:
    """One byte per code point for each answer (`bytes` of length `CODE_POINTS`)."""

    allowed: bytes
    ccc: bytes
    joining: bytes
    emoji_bases: bytes
    invisible: bytes
    noncharacter: bytes
    maybe: bytes
    decomposable: bytes
    # #178: `(a, b)` pairs that compose under NFC, after the decomposable-first rule and with the decomposition-led
    # pairs; `primary` maps each primary composite pair to its composite (for the cross-check).
    composing: frozenset[tuple[int, int]]
    primary: dict[tuple[int, int], int]
    primary_all: dict[tuple[int, int], int]
    decomposition_led: frozenset[tuple[int, int]]
    # The normaliser itself: `nfc(cps)` is the oracle of the verifier's differential (`verifier-smoke.py`).
    normaliser: Normaliser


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


class Normaliser:
    """UAX #15 over the pinned decompositions: canonical decomposition, reordering, and canonical composition."""

    def __init__(
        self,
        decomposition: dict[int, tuple[int, ...]],
        ccc: dict[int, int],
        exclusions: set[int],
    ) -> None:
        self.decomposition = decomposition
        self.ccc = ccc
        # Full_Composition_Exclusion: the listed exclusions, singletons and non-starter decompositions.
        excluded = set(exclusions)
        for cp, parts in decomposition.items():
            if len(parts) == 1 or ccc.get(parts[0], 0):
                excluded.add(cp)
        self.primary: dict[tuple[int, int], int] = {
            parts: cp
            for cp, parts in decomposition.items()
            if len(parts) == 2 and cp not in excluded
        }

    def _decompose_one(self, cp: int, out: list[int]) -> None:
        if S_BASE <= cp < S_BASE + S_COUNT:
            index = cp - S_BASE
            out.append(L_BASE + index // N_COUNT)
            out.append(V_BASE + (index % N_COUNT) // T_COUNT)
            if index % T_COUNT:
                out.append(T_BASE + index % T_COUNT)
        elif cp in self.decomposition:
            for part in self.decomposition[cp]:
                self._decompose_one(part, out)
        else:
            out.append(cp)

    def decompose(self, cps: Iterable[int]) -> list[int]:
        out: list[int] = []
        for cp in cps:
            self._decompose_one(cp, out)
        return out

    def reorder(self, cps: list[int]) -> list[int]:
        """Stable sort of every run of non-starters by combining class (canonical ordering)."""
        out = list(cps)
        i = 0
        while i < len(out):
            if not self.ccc.get(out[i], 0):
                i += 1
                continue
            j = i
            while j < len(out) and self.ccc.get(out[j], 0):
                j += 1
            out[i:j] = sorted(out[i:j], key=lambda cp: self.ccc.get(cp, 0))
            i = j
        return out

    def _composite(self, first: int, second: int) -> int | None:
        if L_BASE <= first < L_BASE + L_COUNT and V_BASE <= second < V_BASE + V_COUNT:
            return S_BASE + ((first - L_BASE) * V_COUNT + (second - V_BASE)) * T_COUNT
        if (
            S_BASE <= first < S_BASE + S_COUNT
            and (first - S_BASE) % T_COUNT == 0
            and T_BASE < second < T_BASE + T_COUNT
        ):
            return first + (second - T_BASE)
        return self.primary.get((first, second))

    def compose(self, cps: list[int]) -> list[int]:
        out: list[int] = []
        starter: int | None = None
        for cp in cps:
            cc = self.ccc.get(cp, 0)
            if starter is not None:
                last = len(out) - 1
                last_cc = self.ccc.get(out[last], 0) if last > starter else 0
                blocked = last > starter and (last_cc == 0 or last_cc >= cc)
                composite = None if blocked else self._composite(out[starter], cp)
                if composite is not None:
                    out[starter] = composite
                    continue
            if cc == 0:
                starter = len(out)
            out.append(cp)
        return out

    def nfc(self, cps: Iterable[int]) -> list[int]:
        return self.compose(self.reorder(self.decompose(cps)))


def _nfc_qc(text: str) -> tuple[set[int], set[int]]:
    """The code points with NFC_QC `N` and with `M`, from DerivedNormalizationProps.txt."""
    no: set[int] = set()
    maybe: set[int] = set()
    for fields in _data_rows(text):
        if fields[1] == "NFC_QC" and fields[2] in ("N", "M"):
            (maybe if fields[2] == "M" else no).update(_span(fields[0]))
    return no, maybe


def build(files: dict[str, str]) -> Reference:
    """Read the pinned files' text into one answer per code point, and the #178 pair set."""
    category: dict[int, str] = {}
    ccc_map: dict[int, int] = {}
    decomposition: dict[int, tuple[int, ...]] = {}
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
            ccc_map[each] = int(fields[3])
        if len(fields) > 5 and fields[5] and not fields[5].startswith("<"):
            decomposition[point] = tuple(int(part, 16) for part in fields[5].split())
    ccc = bytearray(CODE_POINTS)
    for point, value in ccc_map.items():
        ccc[point] = value

    nfc_not_yes, nfc_maybe = _nfc_qc(files["DerivedNormalizationProps.txt"])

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

    exclusions: set[int] = set()
    for fields in _data_rows(files["CompositionExclusions.txt"]):
        exclusions.update(_span(fields[0]))

    allowed = bytearray(CODE_POINTS)
    invisible = bytearray(CODE_POINTS)
    nonchar = bytearray(CODE_POINTS)
    maybe = bytearray(CODE_POINTS)
    for point in range(CODE_POINTS):
        cat = category.get(point, "Cn")
        if point in noncharacters:
            nonchar[point] = 1
        if point in ignorable or cat in INVISIBLE_CATEGORIES:
            invisible[point] = 1
        base_ok = (
            cat not in EXCLUDED_CATEGORIES
            and point not in noncharacters
            and point not in ignorable
        )
        if base_ok and point not in nfc_not_yes and point not in nfc_maybe:
            allowed[point] = 1
        if base_ok and point in nfc_maybe:
            maybe[point] = 1

    normaliser = Normaliser(decomposition, ccc_map, exclusions)
    decomposable = bytearray(CODE_POINTS)
    for point in range(CODE_POINTS):
        starter_or_hangul = (
            ccc_map.get(point, 0) == 0 and normaliser.decompose([point]) != [point]
        ) or S_BASE <= point < S_BASE + S_COUNT
        if starter_or_hangul and (allowed[point] or maybe[point]):
            decomposable[point] = 1

    composing = set()
    kept_primary: dict[tuple[int, int], int] = {}
    for (first, second), composite in normaliser.primary.items():
        if decomposable[first] and ccc[second]:
            continue
        kept_primary[(first, second)] = composite
        composing.add((first, second))
    led = set()
    for point in range(CODE_POINTS):
        if point in decomposition and maybe[point]:
            head = normaliser.decompose([point])[0]
            for first, second in normaliser.primary:
                if second == head:
                    led.add((first, point))
    composing |= led

    return Reference(
        allowed=bytes(allowed),
        ccc=bytes(ccc),
        joining=bytes(joining),
        emoji_bases=bytes(emoji),
        invisible=bytes(invisible),
        noncharacter=bytes(nonchar),
        maybe=bytes(maybe),
        decomposable=bytes(decomposable),
        composing=frozenset(composing),
        primary=kept_primary,
        primary_all=dict(normaliser.primary),
        decomposition_led=frozenset(led),
        normaliser=normaliser,
    )
