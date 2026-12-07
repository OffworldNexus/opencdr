"""Differential vectors of the verifier's Maybe rule (#178): the stream generator, the expected verdicts, the vector file.

Shared by `scripts/verifier-smoke.py`. It needs no wasm runtime. The expected verdict of a stream comes from the
in-tree UCD reference (`tools/tests/ucd_reference.py`, a UAX #15 normaliser over the pinned files): a stream is
accepted exactly when it is NFC-stable and is not the one documented refusal, a Maybe mark whose last starter is
decomposable (ADR-0004 decision 9). The streams are built so that every other rule holds by construction: context
code points only appear as whole valid tokens (a ZWJ after a virama, a ZWNJ between a joining pair, a variation
selector after an emoji base, a balanced isolate, the bidi marks), so a refusal is the Maybe rule's alone.

The default set is fixed (seed 1, `DEFAULT_STREAMS` streams) and committed as `scripts/verifier-vectors.json`, so
`make verifier` replays it without the UCD. `verifier-smoke.py --write-vectors PATH` regenerates it.
"""

from __future__ import annotations

import json
import random
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
FORMAT = "opencdr-verifier-vectors/1"
UNICODE = "18.0.0"
SEED = 1
DEFAULT_STREAMS = 3000
VECTORS = REPO / "scripts" / "verifier-vectors.json"

# Starters: plain, decomposable (e-acute, Hangul syllables, Bengali and Devanagari composers), joining letters.
STARTERS = (
    0x20,
    0x61,
    0x65,
    0xE9,
    0xAC00,
    0xAC01,
    0x1100,
    0x1161,
    0x11A8,
    0x0915,
    0x0928,
    0x09C7,
    0x0627,
    0x0628,
)
# Marks of the classes the rule reads (Maybe marks, and marks that block).
MARKS = (
    0x0301,
    0x0323,
    0x093C,
    0x09BE,
    0x0B3E,
    0x0C56,
    0x0D3E,
    0x0DCA,
    0x0316,
    0x0315,
    0x064E,
)
# The twelve Maybe code points of UCD 18.0.0 that have a canonical decomposition (ADR-0004 decision 9).
DECOMPOSED_MAYBE = (0x113C5, 0x113C7, 0x113C8, *range(0x16121, 0x16129), 0x16D68)
# Context tokens: each is valid on its own, so inserting it never makes a stream refused for another reason.
CONTEXT = (
    (0x200E,),  # LRM
    (0x200F,),  # RLM
    (0x061C,),  # ALM
    (0x094D, 0x200D),  # ZWJ after a virama
    (0x0628, 0x200C, 0x0627),  # ZWNJ between a beh and an alef
    (0x2764, 0xFE0F),  # VS16 after an emoji base
    (0x2764, 0xFE0E),  # VS15 after an emoji base
    (0x2066, 0x61, 0x2069),  # an isolate, balanced
)
TOKENS = tuple((c,) for c in STARTERS + MARKS + DECOMPOSED_MAYBE) + CONTEXT


def streams(count: int, seed: int = SEED) -> list[tuple[int, ...]]:
    """`count` streams of one to five tokens each, from one seeded generator (the same list for the same seed)."""
    rng = random.Random(seed)
    out: list[tuple[int, ...]] = []
    for _ in range(count):
        tokens = [rng.choice(TOKENS) for _ in range(rng.randint(1, 5))]
        out.append(tuple(cp for token in tokens for cp in token))
    return out


def fmt(cps: tuple[int, ...] | list[int]) -> str:
    """The code points as `U+XXXX`, for messages (never the bytes of a stream)."""
    return " ".join(f"U+{c:04X}" for c in cps)


def documented_refusal(cps: tuple[int, ...], ref) -> bool:
    """The one documented refusal of an NFC-stable text (ADR-0004 decision 9, ir-proofs.md section 3.1): a Maybe mark
    whose last starter is decomposable. The rule refuses it rather than decide the doubtful case."""
    for j, c in enumerate(cps):
        if ref.maybe[c] and ref.ccc[c] > 0:
            starters = [cps[k] for k in range(j - 1, -1, -1) if ref.ccc[cps[k]] == 0]
            if starters and ref.decomposable[starters[0]]:
                return True
    return False


def expected_accept(cps: tuple[int, ...], ref) -> bool:
    """The reference's verdict: accepted exactly when NFC-stable and not the documented refusal."""
    stable = ref.normaliser.nfc(list(cps)) == list(cps)
    return stable and not documented_refusal(cps, ref)


class ReferenceUnavailable(Exception):
    """The pinned UCD files are not in the cache and cannot be fetched or do not match their pins."""


def load_reference():
    """The in-tree UCD reference over the pinned files in the UCD cache (fetched on first use)."""
    sys.path.insert(0, str(REPO / "tools"))
    from gen_ucd_tables import cache_dir
    from ucd_tables.sources import UcdError, load_files

    from tests import ucd_reference

    try:
        return ucd_reference.build(load_files(cache_dir()))
    except UcdError as err:
        raise ReferenceUnavailable(str(err)) from err


def write_vectors(path: Path, rows: list[tuple[tuple[int, ...], bool]]) -> None:
    """Write the vector file: one stream per line, its code points and its expected verdict."""
    lines = [
        "{",
        f'  "format": "{FORMAT}",',
        f'  "unicode": "{UNICODE}",',
        f'  "seed": {SEED},',
        '  "expectation": "accept exactly when NFC-stable and not the documented refusal (ADR-0004 decision 9)",',
        f'  "count": {len(rows)},',
        '  "streams": [',
    ]
    for index, (cps, accept) in enumerate(rows):
        comma = "," if index + 1 < len(rows) else ""
        codes = ", ".join(f'"U+{c:04X}"' for c in cps)
        lines.append(
            f'    {{"cps": [{codes}], "accept": {"true" if accept else "false"}}}{comma}'
        )
    lines += ["  ]", "}", ""]
    path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def read_vectors(path: Path) -> list[tuple[tuple[int, ...], bool]]:
    """The committed vectors: (code points, expected accept). Raises `ValueError` on a file of another format."""
    doc = json.loads(path.read_text(encoding="utf-8"))
    if doc.get("format") != FORMAT:
        raise ValueError(f"{path.name} is not a {FORMAT} file")
    rows = []
    for row in doc["streams"]:
        cps = tuple(int(code.removeprefix("U+"), 16) for code in row["cps"])
        rows.append((cps, bool(row["accept"])))
    return rows
