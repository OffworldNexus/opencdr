# /// script
# requires-python = ">=3.12"
# dependencies = [
#     "wasmtime==51.0.0",
# ]
# ///
"""Regression smoke test of the verifier module on ONE instance (#166, fix pass 2; #181).

    uv run --no-project scripts/verifier-smoke.py dist/verifier/verifier.wasm
    uv run --no-project scripts/verifier-smoke.py MODULE --survival   # measurement only
    uv run --no-project scripts/verifier-smoke.py MODULE --differential [N]   # opt-in, not in make verifier

Groups, run in order on the same instance (the host's one-instance-per-document use):
  (i)   a valid prefix (Begin, Header, then every FrameStart-shaped frame of length 8..=4096):
        no trap, code 0 only for the one valid length, state untouched by every refusal;
  (ii)  the golden gray8 2x1 stream is accepted (all steps 0, verify_end 0); replaying Begin on the
        finished state, a wrong magic, and a frame after End are refused (1), state untouched;
  (iii) hostile frame lengths (negative, 2^63-1, 0, 7, 4097, 524297 and the maximum 524296):
        1, no trap, state untouched;
  (iv)  300,000 refused step cycles over all window lengths: no trap (arena leak check);
  (v)   the metadata field mask (#181, ADR-0001 decision 6 as amended): under `keep` with mask 0b11,
        Meta 1 is accepted and Meta 13 refused with the state untouched; Meta 1 then Meta 13 is
        refused; under `none` with a non-zero mask, and under `keep` or `external` with a zero mask,
        Begin is refused, state untouched; `keep` with mask 1 and each of bytes 26..31 set on its own
        refuses Begin; Meta ids 0, 15 and 65535 are refused under the full mask, state untouched. Each
        refusal has a positive control on the same stream.
  (vi)  the fuel families (#179, the F3 gate of docs/design/ir-proofs.md section 6, 4,000,000 fuel per
        step): the largest text value (field 6, 1024 bytes) in one Meta step, for the families that
        exercise every table lookup (ASCII, 4-byte scalars at high code points, combining marks, joining
        controls, variation selectors on an emoji base), and a 4,096-byte frame refused by its length.
        Each prints its verdict and fuel. The F3 gate is enforced on the worst family, on the first call
        of a fresh instance (the module's initialisers build the range trees inside it), and on the
        largest call of the whole run.
  (vii) the transient arena (runtime/runtime.c): the transient high-water of the ASCII and the refused
        4,096-byte frames, each on a fresh instance, and the whole run's arena use (persistent top plus
        transient peak), read from the link map beside the module. Both are gated against the arena
        fractions of docs/design/ir-proofs.md section 6 (F5).
Exit 0 only if every group passes. `--survival` runs only (i) without failing on a trap and prints
how many distinct lengths survived before the first trap.

The window offsets are the `opencdr-ir` constants (WINDOW_STATE_AT = 32, WINDOW_FRAME_AT = 96,
WINDOW_BYTES = 4_192), mirrored here and in runtime/glue.c: params 0..31 (four u64 words; the fourth
carries `meta_fields` at offset 24, bits 14-15 zero, bytes 26-31 zero), state 32..95, frame 96.
Offsets 24 (meta_fields) and 32 (state) are pinned behaviourally by group (v): a mask read from the
wrong offset would accept Meta 13 or refuse Meta 1, and a state at the wrong offset would fail the
untouched-state checks.
"""

from __future__ import annotations

import os
import re
import struct
import sys
from pathlib import Path

from verifier_vectors import (
    DEFAULT_STREAMS,
    SEED,
    VECTORS,
    ReferenceUnavailable,
    expected_accept,
    fmt,
    load_reference,
    read_vectors,
    streams,
    write_vectors,
)

try:
    from wasmtime import Config, Engine, Instance, Module, Store, Trap
except (
    ImportError
) as err:  # uv resolves the pinned package; this message is for a bare interpreter
    print(
        f"verifier-smoke: the wasmtime package is not importable ({err}). Run this script with "
        "`uv run --no-project scripts/verifier-smoke.py MODULE` so uv installs the pinned "
        "wasmtime==51.0.0 (from its cache when offline). The smoke test does not skip.",
        file=sys.stderr,
    )
    raise SystemExit(1) from err

# ir_version, kind, max w, max h, cs, flags, max pixels, meta_fields (offset 24; bytes 26-31 zero)
PARAMS = (
    1,
    1,
    65535,
    65535,
    1,
    3 << 8,
    1 << 32,
    0,
)
PARAMS_FORMAT = "<HHIIHHQH6x"  # 2+2+4+4+2+2+8+2+6 = 32 bytes (PARAMS_BYTES)
PARAMS_BYTES = 32
STATE_AT = 32  # WINDOW_STATE_AT: the state follows the params
FRAME_AT = 96  # WINDOW_FRAME_AT: the frame follows the state (32 + 64)
WINDOW = 4096
MAX_FRAME = 8 + 524288  # 8 + BAND_BYTES (ADR-0004 decision 8)
ZERO_STATE = bytes(64)
PER_CALL_FUEL = 400_000_000  # a backstop against a hung step; a real step is below 1e6
CYCLES = 300_000
DISTINCT_LENGTHS = range(8, WINDOW + 1)  # 4089 lengths


class Failure(Exception):
    """A smoke check did not hold."""


def frame(tag: int, body: bytes = b"") -> bytes:
    return struct.pack("<II", tag, len(body)) + body


BEGIN = bytes([1, 0, 0, 0, 8, 0, 0, 0]) + b"OCIR" + bytes([1, 0, 1, 0])
HEADER = frame(
    0x0101, struct.pack("<IIHHIIII", 2, 1, 3, 1, 1, 0, 0, 1)
)  # gray8 2x1, one frame, no metadata
START = frame(0x0103, bytes(4))
ROWS = frame(0x0104, bytes([0x10, 0x20]))
END = frame(0x0002)
GOLDEN = [BEGIN, HEADER, START, ROWS, END]

# Group (v): `keep` = mode 1 (flags bits 1-2 = 2), `external` = mode 2 (bits 1-2 = 4), layout 3 at 8.
GRAY8_FLAGS = 3 << 8
KEEP = 2
EXTERNAL = 4


def params_with(flags: int, mask: int) -> bytes:
    return struct.pack(
        PARAMS_FORMAT, 1, 1, 65535, 65535, 1, GRAY8_FLAGS | flags, 1 << 32, mask
    )


def header_with(meta_count: int) -> bytes:
    """A gray8 2x1 header declaring `meta_count` Meta frames (the first and only page)."""
    return frame(0x0101, struct.pack("<IIHHIIII", 2, 1, 3, 1, 1, 0, meta_count, 1))


FULL = 0x3FFF  # every field of the closed table (bits 0-13)

# The arena (mirrors runtime/runtime.c: OPENCDR_ARENA_BYTES and OPENCDR_PERSISTENT_BYTES; the transient region is
# the rest). Read by group (vii) only.
ARENA_BYTES = 640 * 1024
PERSISTENT_BYTES = 160 * 1024
TRANSIENT_BYTES = ARENA_BYTES - PERSISTENT_BYTES
TRANSIENT_GATE = (
    3 * TRANSIENT_BYTES // 4
)  # the transient peak of one frame, at most 75 % of its region
WHOLE_GATE = (
    ARENA_BYTES // 2
)  # persistent top plus transient peak, at most 50 % of the arena


def meta_text(field: int) -> bytes:
    """A Meta frame carrying the text value "A" under field id `field` (any id, valid or not)."""
    return frame(0x0102, struct.pack("<HH", field, 1) + b"A")


META1 = meta_text(1)  # camera make
META13 = frame(0x0102, struct.pack("<Hii", 13, 0, 0))  # GPS position, value 0 and 0


def params_bytes() -> bytes:
    return struct.pack(PARAMS_FORMAT, *PARAMS)


class Verifier:
    """One module instance; the host's view: params, state and window bytes at fixed offsets."""

    def __init__(self, path: str) -> None:
        self.path = path
        cfg = Config()
        cfg.consume_fuel = True
        self.engine = Engine(cfg)
        self.store = Store(self.engine)
        self.store.set_fuel(PER_CALL_FUEL)  # a store with consume_fuel starts with none
        self.instance = Instance(self.store, Module.from_file(self.engine, path), [])
        ex = self.instance.exports(self.store)
        self.mem = ex["memory"]
        self.base = ex["opencdr_window"](self.store)
        self.state_at = self.base + STATE_AT
        self.frame_at = self.base + FRAME_AT
        self._step = ex["opencdr_verify_step"]
        self._end = ex["opencdr_verify_end"]
        self.set_params(params_bytes())
        self.max_fuel = 0
        self.last_fuel = 0

    def set_params(self, data: bytes) -> None:
        expect(
            len(data) == PARAMS_BYTES,
            f"params are {len(data)} bytes, want {PARAMS_BYTES}",
        )
        self.mem.write(self.store, data, self.base)

    def _call(self, fn, *args) -> int:
        self.store.set_fuel(PER_CALL_FUEL)
        before = self.store.get_fuel()
        result = fn(self.store, *args)
        self.last_fuel = before - self.store.get_fuel()
        self.max_fuel = max(self.max_fuel, self.last_fuel)
        return result

    def state(self) -> bytes:
        return self.mem.read(self.store, self.state_at, self.state_at + 64)

    def set_state(self, data: bytes) -> None:
        self.mem.write(self.store, data, self.state_at)

    def set_window(self, data: bytes) -> None:
        self.mem.write(self.store, data[:WINDOW], self.frame_at)

    def step(self, data: bytes | None, length: int | None = None) -> int:
        """Write the frame's first min(len, 4096) bytes (when given), then call the step export."""
        if data is not None:
            self.set_window(data)
        n = len(data) if data is not None and length is None else length
        return self._call(self._step, n)

    def end(self) -> int:
        return self._call(self._end)


def expect(cond: bool, message: str) -> None:
    if not cond:
        raise Failure(message)


def prefix_walk(v: Verifier) -> None:
    """(i): every length 8..=4096 of a FrameStart-shaped frame after a valid Begin and Header."""
    v.set_state(ZERO_STATE)
    expect(v.step(BEGIN) == 0, "Begin of the valid prefix refused")
    expect(v.step(HEADER) == 0, "Header of the valid prefix refused")
    before = v.state()
    for length in DISTINCT_LENGTHS:
        if length == len(START):
            continue
        code = v.step(frame(0x0103, bytes(length - 8)))
        expect(
            code == 1,
            f"length {length}: FrameStart with body {length - 8} gave {code}, want 1",
        )
        expect(v.state() == before, f"length {length}: a refusal changed the state")
    expect(v.step(START) == 0, "the valid FrameStart (length 12) refused")


def survival(v: Verifier) -> tuple[int, int | None]:
    """Count the distinct lengths of (i) that complete without a trap; report the first trap."""
    v.set_state(ZERO_STATE)
    v.step(BEGIN)
    v.step(HEADER)
    survived = 0
    for length in DISTINCT_LENGTHS:
        try:
            v.step(frame(0x0103, bytes(length - 8)))
        except Trap:
            return survived, length
        survived += 1
    return survived, None


def golden(v: Verifier) -> None:
    """(ii): accept the golden stream; refuse replays, a wrong magic and a frame after End."""
    v.set_state(ZERO_STATE)
    expect(v.end() == 1, "verify_end accepted an empty stream")
    codes = [v.step(f) for f in GOLDEN]
    expect(codes == [0] * len(GOLDEN), f"golden stream codes {codes}, want all 0")
    expect(v.end() == 0, "verify_end refused the complete golden stream")
    done = v.state()
    expect(v.step(BEGIN) == 1, "a second Begin after End was accepted")
    expect(v.state() == done, "a refused Begin after End changed the state")
    v.set_state(ZERO_STATE)
    bad = bytearray(BEGIN)
    bad[8] = ord("X")
    expect(v.step(bytes(bad)) == 1, "a Begin with the wrong magic was accepted")
    expect(v.state() == ZERO_STATE, "a refused wrong-magic Begin changed the state")
    v.set_state(ZERO_STATE)
    for f in GOLDEN:
        v.step(f)
    expect(v.step(END) == 1, "a frame after End was accepted")
    expect(v.state() == done, "a refused frame after End changed the state")


def hostile(v: Verifier) -> None:
    """(iii): hostile lengths are refused without a trap, whatever the window holds."""
    v.set_state(ZERO_STATE)
    lengths = [
        -1,
        -(2**63),
        2**63 - 1,
        0,
        7,
        WINDOW + 1,
        100_000,
        MAX_FRAME,
        MAX_FRAME + 1,
    ]
    for length in lengths:
        v.set_window(bytes(WINDOW))
        code = v.step(None, length)
        expect(code == 1, f"hostile length {length} gave {code}, want 1")
        expect(v.state() == ZERO_STATE, f"hostile length {length} changed the state")


def cycles(v: Verifier) -> None:
    """(iv): refused steps over every window length, many times, on one instance."""
    v.set_state(ZERO_STATE)
    v.set_window(bytes(WINDOW))
    for i in range(CYCLES):
        length = 8 + (i * 7919) % (WINDOW - 8 + 1)
        code = v.step(None, length)
        expect(code == 1, f"cycle {i} length {length} gave {code}, want 1")
    expect(v.state() == ZERO_STATE, "refused cycles changed the state")
    expect(v.end() == 1, "verify_end accepted an empty stream after the cycles")


def masks(v: Verifier) -> None:
    """(v): the metadata field mask (#181): the mask is an upper bound per field, and the mode and the
    mask must agree. Every refusal is paired with a positive control on the same stream under a mask
    that admits it, so a format error cannot pass as a refusal. Each refusal leaves the state
    untouched. In each check, `== 0` means accepted and `== 1` means refused."""
    # Begin is refused when the mode and the mask disagree, or a reserved bit is set.
    for params, what in [
        (params_with(0, 1), "mode none with mask 1"),
        (params_with(KEEP, 0), "keep with mask 0"),
        (params_with(EXTERNAL, 0), "external with mask 0"),
        (params_with(KEEP, 1 << 14), "keep with bit 14 set"),
    ]:
        v.set_state(ZERO_STATE)
        v.set_params(params)
        expect(v.step(BEGIN) == 1, f"Begin accepted under {what}")
        expect(v.state() == ZERO_STATE, f"refused Begin under {what} changed the state")

    # Positive control for the byte checks below: the unmodified keep/mask-1 params are accepted.
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, 1))
    expect(v.step(BEGIN) == 0, "Begin refused under keep with mask 1 (control)")
    # Each of bytes 26..31 set on its own (the reserved bytes after meta_fields): Begin is refused.
    for k in range(26, 32):
        params = bytearray(params_with(KEEP, 1))
        params[k] = 1
        v.set_state(ZERO_STATE)
        v.set_params(bytes(params))
        expect(v.step(BEGIN) == 1, f"Begin accepted with byte {k} set")
        expect(
            v.state() == ZERO_STATE,
            f"refused Begin with byte {k} set changed the state",
        )

    # Meta ids outside the closed table (0, 15, 65535) are refused under the full mask, state
    # unchanged. Field 1 under the same stream is the positive control.
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, FULL))
    expect(
        v.step(BEGIN) == 0, "Begin refused under keep with the full mask (id control)"
    )
    expect(
        v.step(header_with(1)) == 0, "a header declaring one Meta refused (id control)"
    )
    expect(v.step(meta_text(1)) == 0, "Meta 1 refused under the full mask (id control)")
    for field in (0, 15, 65535):
        v.set_state(ZERO_STATE)
        v.set_params(params_with(KEEP, FULL))
        expect(v.step(BEGIN) == 0, f"Begin refused before Meta {field}")
        expect(
            v.step(header_with(1)) == 0,
            f"a header declaring one Meta refused before Meta {field}",
        )
        before = v.state()
        expect(
            v.step(meta_text(field)) == 1, f"Meta {field} accepted under the full mask"
        )
        expect(v.state() == before, f"a refused Meta {field} changed the state")

    # keep with mask 0b11: field 1 is accepted, field 13 is refused, and the refusal leaves no trace.
    # Positive control first: under the full mask field 13 is accepted on this same stream.
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, FULL))
    expect(v.step(BEGIN) == 0, "Begin refused under keep with the full mask (control)")
    expect(v.step(header_with(1)) == 0, "a header declaring one Meta refused (control)")
    expect(
        v.step(META13) == 0, "Meta 13 refused under the full mask (positive control)"
    )
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, 0b11))
    expect(v.step(BEGIN) == 0, "Begin refused under keep with mask 0b11")
    expect(
        v.step(header_with(1)) == 0,
        "a header declaring one Meta refused under mask 0b11",
    )
    before = v.state()
    expect(v.step(META13) == 1, "Meta 13 refused under mask 0b11")
    expect(v.state() == before, "a refused Meta 13 changed the state")
    expect(v.step(META1) == 0, "Meta 1 refused under mask 0b11")
    expect(
        [v.step(START), v.step(ROWS), v.step(END)] == [0, 0, 0],
        "the stream after the accepted Meta 1 was refused",
    )
    expect(v.end() == 0, "verify_end refused the complete masked stream")

    # Meta 1 then Meta 13 under mask 0b11: the first is accepted, the second refused, state unchanged.
    # Positive control first: under the full mask both are accepted on this same stream.
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, FULL))
    expect(v.step(BEGIN) == 0, "Begin refused under the full mask (second run control)")
    expect(
        v.step(header_with(2)) == 0,
        "a header declaring two Meta frames refused (control)",
    )
    expect(
        v.step(META1) == 0, "Meta 1 refused under the full mask (second run control)"
    )
    expect(
        v.step(META13) == 0,
        "Meta 13 refused after Meta 1 under the full mask (control)",
    )
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, 0b11))
    expect(v.step(BEGIN) == 0, "Begin refused under keep with mask 0b11 (second run)")
    expect(v.step(header_with(2)) == 0, "a header declaring two Meta frames refused")
    expect(v.step(META1) == 0, "Meta 1 refused under mask 0b11 (second run)")
    before = v.state()
    expect(v.step(META13) == 1, "Meta 13 refused after Meta 1 under mask 0b11")
    expect(v.state() == before, "a refused Meta 13 after Meta 1 changed the state")


# --- (vi): fuel families (#179, the F3 gate: 4,000,000 fuel per step, docs/design/ir-proofs.md §6) ---

# The F3 gate (#245), enforced: no step may spend more than FUEL_GATE, and neither may the first call of a fresh
# instance, which runs the module's initialisers (the balanced range trees are built there) and is the first call
# of every document.
FUEL_GATE = 4_000_000
MAX_TEXT = 1024  # field 6's cap (metaKind in proofs/OpenCDR/IR/Verifier/Meta.lean)


def text_frame(field: int, text: bytes) -> bytes:
    """A Meta text frame: tag, len, id, the text's byte length, the text. Its length is 12 + n bytes."""
    return frame(0x0102, struct.pack("<HH", field, len(text)) + text)


def fuel_families() -> list[tuple[str, bytes, bool]]:
    """Frames whose text takes the linear table scans the longest, each with its expected verdict (True: accepted).
    Each text is at most MAX_TEXT bytes, so each frame is one the Lean grammar can accept (12 + n <= 1036 bytes);
    the refused 4,096-byte frame is the one it does not."""
    emoji = "".join(
        chr(0x1F600 + i % 80) for i in range(256)
    ).encode()  # 4-byte scalars, 1024 bytes
    cjk_b = "".join(
        chr(0x20000 + i) for i in range(256)
    ).encode()  # CJK ext B, 4-byte scalars
    cjk_g = "".join(
        chr(0x30000 + i) for i in range(256)
    ).encode()  # CJK ext G: highest table index
    marks = (
        "a" + "̖" * 511
    ).encode()  # one base, 511 marks of one class (ccc 220), 1023 bytes, accepted
    # The longest run of Maybe marks: 511 U+0301 after a space. No composite of a space and U+0301 exists, so the
    # rule admits each mark (the second and later ones are blocked by the first, which has the same class).
    maybe = (" " + "́" * 511).encode()  # 1023 bytes, accepted
    zwnj = (
        "ب\u200c" * 203 + "ب"
    ).encode()  # beh ZWNJ ... beh: joins both sides (1017 bytes)
    vs16 = ("❤️" * 170).encode()  # emoji base with VS16, 170 pairs (1020 bytes)
    spaces = (
        b" " * MAX_TEXT
    )  # 1,024 U+0020: the cheapest scalar, each one walks the allowed table
    hangul = "".join(
        chr(0xAC00 + i) for i in range(341)
    ).encode()  # 341 syllables, 1023 bytes, decomposable
    isolate_block = (
        "\u2066" * 4 + "a" + "\u2069" * 4
    ).encode()  # depth-4 isolates: 25 bytes
    isolates = isolate_block * 40  # 40 blocks, 1000 bytes
    # BEH, 500 FATHA (joining type T, ccc 30), ZWNJ, ALEF: the ZWNJ looks through the whole T run on both sides.
    t_run = ("ب" + "َ" * 500 + "\u200c" + "ا").encode()  # 1007 bytes
    # U+00E9 then U+0323: a decomposable starter followed by a Maybe mark, the one documented refusal.
    control = "\u00e9\u0323".encode()  # 4 bytes, refused
    padded = bytes(4096 - 8 - 4 - MAX_TEXT)
    refused = frame(0x0102, struct.pack("<HH", 6, MAX_TEXT) + emoji[:MAX_TEXT] + padded)
    ascii = (
        b"a" * MAX_TEXT
    )  # 1,024 one-byte scalars: every code point walks every lookup
    return [
        ("1,024 one-byte scalars (ASCII 'a', field 6)", text_frame(6, ascii), True),
        ("4-byte scalars U+1F600..1F64F (emoji)", text_frame(6, emoji), True),
        ("4-byte scalars U+20000.. (CJK ext B)", text_frame(6, cjk_b), True),
        ("4-byte scalars U+30000.. (CJK ext G)", text_frame(6, cjk_g), True),
        ("combining marks U+0316 (ccc scans)", text_frame(6, marks), True),
        ("combining marks U+0301 (longest Maybe run)", text_frame(6, maybe), True),
        ("ZWNJ joining controls (U+0628 U+200C)", text_frame(6, zwnj), True),
        ("VS16 variation selectors (U+2764 U+FE0F)", text_frame(6, vs16), True),
        ("1,024 U+0020 spaces", text_frame(6, spaces), True),
        (
            "Hangul syllable run (341 decomposable syllables)",
            text_frame(6, hangul),
            True,
        ),
        ("depth-4 isolates (40 blocks)", text_frame(6, isolates), True),
        ("longest T run (BEH, 500 FATHA, ZWNJ, ALEF)", text_frame(6, t_run), True),
        (
            "U+00E9 then U+0323 (documented refusal, control, 4 bytes)",
            text_frame(6, control),
            False,
        ),
        ("4096-byte frame, text length 1024 (refused)", refused, False),
    ]


def init_fuel(path: str) -> int:
    """(vi): the first call of a fresh instance (Begin): the module's initialisers run inside it."""
    fresh = Verifier(path)
    fresh.set_params(params_with(KEEP, FULL))
    fresh.set_state(ZERO_STATE)
    expect(fresh.step(BEGIN) == 0, "fresh instance: Begin refused")
    return fresh.last_fuel


def first_document_step(path: str, data: bytes) -> int:
    """(vi): the Meta step that opens a document on a fresh instance (Begin, the header, then the frame). It is not
    the warm step of `fuel`: it pays whatever the instance does on its first document, so it is gated on its own."""
    fresh = Verifier(path)
    fresh.set_params(params_with(KEEP, FULL))
    fresh.set_state(ZERO_STATE)
    expect(fresh.step(BEGIN) == 0, "first document: Begin refused")
    expect(fresh.step(header_with(1)) == 0, "first document: header refused")
    fresh.step(data)
    return fresh.last_fuel


def fuel(v: Verifier) -> None:
    """(vi): one Meta step per family on the same instance; the verdict and the step's fuel. Enforces the F3
    gate on the worst step, on the first call of a fresh instance, and on the first document's worst step."""
    init = init_fuel(v.path)
    print(
        f"fuel: first call of a fresh instance (module initialisers, range trees): fuel={init}"
    )
    v.set_params(params_with(KEEP, FULL))
    print("fuel: baseline, refused 16-byte frame, fuel=", end="")
    v.set_state(ZERO_STATE)
    v.step(bytes(16))
    print(v.last_fuel)
    worst_name, worst, worst_data = "", 0, b""
    for name, data, accepted in fuel_families():
        v.set_state(ZERO_STATE)
        expect(v.step(BEGIN) == 0, f"fuel family {name}: Begin refused")
        expect(v.step(header_with(1)) == 0, f"fuel family {name}: header refused")
        code = v.step(data)
        expect(
            (code == 0) == accepted,
            f"fuel family {name}: expected {'accepted' if accepted else 'refused'}, got code {code}",
        )
        verdict = "accepted" if code == 0 else "refused"
        print(f"fuel: {name}: frame={len(data)} bytes {verdict} fuel={v.last_fuel}")
        if v.last_fuel > worst:
            worst_name, worst, worst_data = name, v.last_fuel, data
    first_doc = first_document_step(v.path, worst_data)
    print(f"fuel: worst family: {worst_name} fuel={worst} F3 gate={FUEL_GATE}")
    print(
        f"fuel: worst family, first step of a fresh instance (the first document): fuel={first_doc}"
    )
    print(
        f"fuel: worst call: max(first call {init}, worst family {worst}, first document {first_doc}) = "
        f"{max(init, worst, first_doc)}"
    )
    expect(
        first_doc <= FUEL_GATE,
        f"F3 gate exceeded: the first document's worst step ({worst_name}) spent {first_doc:,} fuel on a fresh "
        f"instance, above the {FUEL_GATE:,} limit. Make the first Meta step cheaper, or escalate per "
        "docs/design/ir-proofs.md section 6 (F3) before changing FUEL_GATE.",
    )
    expect(
        worst <= FUEL_GATE,
        f"F3 gate exceeded: the worst Meta step ({worst_name}) spent {worst:,} fuel, above the "
        f"{FUEL_GATE:,} limit. Make the Meta step cheaper, or escalate per docs/design/ir-proofs.md "
        "section 6 (F3) before changing FUEL_GATE.",
    )
    expect(
        init <= FUEL_GATE,
        "F3 gate exceeded: the first call of a fresh instance (module initialisers and range trees) "
        f"spent {init:,} fuel, above the {FUEL_GATE:,} limit. Make the module initialisation cheaper, or "
        "escalate per docs/design/ir-proofs.md section 6 (F3) before changing FUEL_GATE.",
    )


def arena_symbols(path: str) -> dict[str, int]:
    """The linear-memory addresses of the runtime's arena words, from the link map beside the module."""
    link_map = os.path.join(os.path.dirname(os.path.abspath(path)), "link.map")
    if not os.path.exists(link_map):
        raise Failure(
            f"the arena check needs {link_map} beside the module (the build writes it)"
        )
    wanted = {"g_persist_top", "g_transient_peak"}
    found: dict[str, int] = {}
    with open(link_map, encoding="utf-8") as fh:
        for line in fh:
            tokens = line.split()
            if (
                len(tokens) == 4
                and tokens[3] in wanted
                and re.fullmatch(r"[0-9a-f]+", tokens[0])
            ):
                found[tokens[3]] = int(tokens[0], 16)
    missing = wanted - found.keys()
    expect(not missing, f"the link map does not name {sorted(missing)}")
    return found


def read_u32(v: Verifier, at: int) -> int:
    return struct.unpack("<I", v.mem.read(v.store, at, at + 4))[0]


def transient_used(path: str, data: bytes) -> int:
    """(vii): the transient bytes one frame's calls use, on a fresh instance (its own high-water)."""
    symbols = arena_symbols(path)
    fresh = Verifier(path)
    fresh.set_params(params_with(KEEP, FULL))
    fresh.set_state(ZERO_STATE)
    expect(fresh.step(BEGIN) == 0, "transient check: Begin refused")
    expect(fresh.step(header_with(1)) == 0, "transient check: header refused")
    fresh.step(data)
    return read_u32(fresh, symbols["g_transient_peak"]) - PERSISTENT_BYTES


def transient(v: Verifier) -> None:
    """(vii): the transient high-water of the two largest frames, and the whole run's arena use."""
    symbols = arena_symbols(v.path)
    named: dict[str, bytes | None] = {
        "1,024 one-byte scalars (ASCII 'a', field 6)": None,
        "4096-byte frame, text length 1024 (refused)": None,
    }
    for name, data, _ in fuel_families():
        if name in named:
            named[name] = data
    expect(
        all(data is not None for data in named.values()),
        "transient check: a named family is missing",
    )
    for name, data in named.items():
        used = transient_used(v.path, data)
        print(
            f"transient: {name}: transient peak {used:,} bytes of {TRANSIENT_BYTES:,}"
        )
        expect(
            used <= TRANSIENT_GATE,
            f"arena gate exceeded: the transient peak of {name} is {used:,} bytes, above the "
            f"{TRANSIENT_GATE:,} limit (75 % of the transient region). Reduce the per-frame copies, or "
            "escalate per docs/design/ir-proofs.md section 6 (F5) before changing the arena size.",
        )
    persist = read_u32(v, symbols["g_persist_top"])
    peak = read_u32(v, symbols["g_transient_peak"]) - PERSISTENT_BYTES
    whole = persist + peak
    print(
        f"arena: persistent top {persist:,} bytes; transient peak over the run {peak:,} bytes of "
        f"{TRANSIENT_BYTES:,}; whole high-water {whole:,} of {ARENA_BYTES:,} bytes "
        f"({100 * whole / ARENA_BYTES:.1f} %)"
    )
    expect(
        whole <= WHOLE_GATE,
        f"arena gate exceeded: the whole high-water of the run is {whole:,} bytes, above the "
        f"{WHOLE_GATE:,} limit (50 % of the arena). Reduce the persistent trees or the per-frame "
        "copies, or escalate per docs/design/ir-proofs.md section 6 (F5) before changing the arena size.",
    )


REPO = Path(__file__).resolve().parents[1]
# The text caps of the closed table (ADR-0002 decision 5; metaKind in proofs/OpenCDR/IR/Verifier/Meta.lean): fields 1-3
# at 64 bytes, 4-5 at 256, 6 at 1024. One field of each cap is checked at its boundary.
TEXT_CAPS = ((1, 64), (4, 256), (6, 1024))
DEFAULT_DIFFERENTIAL = (
    200_000  # the default N of --differential: about three minutes, opt-in
)
USAGE = """usage: verifier-smoke.py MODULE [--survival | --differential [N] | --write-vectors PATH]

  (no option)           the smoke groups (i)-(viii) on MODULE; (viii) replays scripts/verifier-vectors.json
                        (3,000 streams, seed 1) and needs no UCD
  --survival            measurement only: the distinct frame lengths before the first trap
  --differential [N]    opt-in: N random streams (default 200,000; N >= 1; seed 1, or --seed) judged by the UCD reference;
                        the pinned UCD files are fetched into the cache on first use (exit 3 if they cannot be)
  --write-vectors PATH  regenerate the vectors into PATH (3,000 streams, seed 1), after checking the verifier
                        agrees with the reference on every one (exit 1 if it does not)
  -h, --help            this text

exit: 0 ok; 1 a check failed; 2 a usage error; 3 the UCD reference is unavailable"""


class UsageError(Exception):
    pass


def judge(v: Verifier, text: bytes) -> bool:
    """Whether the verifier accepts `text` as one Meta text field on a fresh document."""
    v.set_state(ZERO_STATE)
    v.set_params(params_with(KEEP, FULL))
    expect(v.step(BEGIN) == 0, "Begin refused")
    expect(v.step(header_with(1)) == 0, "header refused")
    return v.step(text_frame(6, text)) == 0


def utf8(cps: tuple[int, ...]) -> bytes:
    return "".join(chr(c) for c in cps).encode("utf-8")


def caps(v: Verifier) -> None:
    """(vb): a text of exactly its cap is accepted, one byte more is refused, and a refused frame leaves the state
    untouched. One field of each cap: 1 (64), 4 (256), 6 (1024)."""
    v.set_params(params_with(KEEP, FULL))
    for field, cap in TEXT_CAPS:
        for length, accepted in ((cap, True), (cap + 1, False)):
            v.set_state(ZERO_STATE)
            expect(v.step(BEGIN) == 0, f"caps: Begin refused (field {field})")
            expect(v.step(header_with(1)) == 0, f"caps: header refused (field {field})")
            before = v.state()
            code = v.step(text_frame(field, b"a" * length))
            verdict = "accepted" if code == 0 else "refused"
            expect(
                (code == 0) == accepted,
                f"caps: field {field} text of {length} bytes was {verdict}; the cap is {cap} bytes",
            )
            if not accepted:
                expect(
                    v.state() == before,
                    f"caps: refused field {field} text of {length} bytes changed the state",
                )


def vectors(v: Verifier) -> None:
    """(viii): the committed differential vectors. Each stream's verdict is the reference's: accepted exactly when it is
    NFC-stable and not the documented refusal (ADR-0004 decision 9). Replayed without the UCD."""
    if not VECTORS.is_file():
        raise Failure(
            f"{VECTORS.name} is missing: regenerate it with --write-vectors (see --help)"
        )
    try:
        rows = read_vectors(VECTORS)
    except (ValueError, KeyError, TypeError) as err:
        raise Failure(f"{VECTORS.name} is unreadable ({type(err).__name__})") from err
    disagree = [(cps, accept) for cps, accept in rows if judge(v, utf8(cps)) != accept]
    for cps, accept in disagree[:10]:
        print(
            f"verifier-smoke: FAIL (viii) {fmt(cps)}: the reference expects "
            f"{'accept' if accept else 'refuse'}; check the Maybe rule (proofs/OpenCDR/IR/Verifier/Predicate.lean "
            "and Maybe.lean) against Text.lean",
            file=sys.stderr,
        )
    expect(
        not disagree,
        f"{len(disagree)} of {len(rows)} vectors disagree with the verifier",
    )
    accepted = sum(1 for _, accept in rows if accept)
    print(
        f"vectors: {len(rows)} streams replayed, {accepted} accepted, {len(rows) - accepted} refused, 0 disagree"
    )


def differential(v: Verifier, count: int, out: Path | None, seed: int = SEED) -> int:
    """Judges `count` streams (seed 1) by the reference and the verifier. With `out`, writes them as the vectors, but
    only when the verifier agrees with the reference on every one."""
    try:
        ref = load_reference()
    except ReferenceUnavailable as err:
        print(
            f"verifier-smoke: the UCD reference is unavailable: {err}", file=sys.stderr
        )
        return 3
    rows: list[tuple[tuple[int, ...], bool]] = []
    disagree: list[tuple[tuple[int, ...], bool]] = []
    documented = 0
    for cps in streams(count, seed):
        accept = expected_accept(cps, ref)
        if not accept and ref.normaliser.nfc(list(cps)) == list(cps):
            documented += 1
        rows.append((cps, accept))
        if judge(v, utf8(cps)) != accept:
            disagree.append((cps, accept))
    for cps, accept in disagree[:10]:
        print(
            f"verifier-smoke: FAIL {fmt(cps)}: the reference expects {'accept' if accept else 'refuse'}, "
            "the verifier disagrees; check the Maybe rule (Predicate.lean, Maybe.lean) against Text.lean",
            file=sys.stderr,
        )
    accepted = sum(1 for _, accept in rows if accept)
    print(
        f"differential: {count} streams, seed {seed}: {accepted} accepted, {count - accepted} refused "
        f"({documented} of them the documented refusal), {len(disagree)} disagree"
    )
    if disagree:
        return 1
    if out is not None:
        write_vectors(out, rows)
        print(f"differential: wrote {len(rows)} vectors to {out}")
    return 0


def main(argv: list[str]) -> int:
    if any(arg in ("-h", "--help") for arg in argv[1:]):
        print(USAGE)
        return 0
    mode, number, out, seed = "smoke", None, None, SEED
    positional: list[str] = []
    args = argv[1:]
    try:
        index = 0
        while index < len(args):
            arg = args[index]
            if arg == "--survival":
                mode = "survival"
            elif arg == "--differential":
                value = args[index + 1] if index + 1 < len(args) else ""
                if value.isdigit():
                    if int(value) < 1:
                        raise UsageError(
                            "--differential needs a number of streams, 1 or more"
                        )
                    mode, number = "differential", int(value)
                    index += 1
                else:
                    mode, number = "differential", DEFAULT_DIFFERENTIAL
            elif arg == "--write-vectors":
                if index + 1 >= len(args):
                    raise UsageError("--write-vectors needs a path")
                mode, out = "write", Path(args[index + 1])
                index += 1
            elif arg == "--seed":
                value = args[index + 1] if index + 1 < len(args) else ""
                if not value.isdigit():
                    raise UsageError(
                        "--seed needs a non-negative number (the differential's seed)"
                    )
                seed = int(value)
                index += 1
            elif arg.startswith("-"):
                raise UsageError(f"unknown option: {arg}")
            else:
                positional.append(arg)
            index += 1
        if len(positional) != 1:
            raise UsageError("one MODULE is required")
        if not os.path.isfile(positional[0]):
            raise UsageError(f"no such module file: {positional[0]}")
    except UsageError as err:
        print(f"verifier-smoke: {err}", file=sys.stderr)
        print(USAGE, file=sys.stderr)
        return 2
    v = Verifier(positional[0])
    if mode == "write":
        return differential(v, DEFAULT_STREAMS, out)
    if mode == "differential":
        return differential(v, number, None, seed)
    if mode == "survival":
        count, trapped = survival(v)
        total = len(DISTINCT_LENGTHS)
        print(
            f"survival: {count} of {total} distinct frame lengths before the first trap"
        )
        print(
            f"survival_first_trap_length={trapped if trapped is not None else 'none'}"
        )
        return 0
    groups = [
        ("(i) prefix walk, lengths 8..=4096", prefix_walk),
        ("(ii) golden stream and refusals", golden),
        ("(iii) hostile frame lengths", hostile),
        (f"(iv) {CYCLES} refused cycles", cycles),
        ("(v) metadata field mask (#181)", masks),
        ("(vb) text caps: fields 1, 4, 6 at 64, 256, 1024 bytes", caps),
        ("(vi) fuel families (#179, F3 gate)", fuel),
        ("(vii) transient arena and whole high-water (F5)", transient),
        ("(viii) committed differential vectors (seed 1)", vectors),
    ]
    for name, fn in groups:
        try:
            fn(v)
        except Trap as err:
            print(f"verifier-smoke: FAIL {name}: trap: {err}", file=sys.stderr)
            return 1
        except Failure as err:
            print(f"verifier-smoke: FAIL {name}: {err}", file=sys.stderr)
            return 1
        print(f"verifier-smoke: ok {name}")
    # The F3 gate over the whole run: the largest fuel of any call on this instance (the first call, which
    # runs the module's initialisers, included), not only the families printed above.
    if v.max_fuel > FUEL_GATE:
        print(
            f"verifier-smoke: FAIL F3 gate: F3 gate exceeded: the largest call of the smoke run spent "
            f"{v.max_fuel:,} fuel, above the {FUEL_GATE:,} limit. Make the Meta step cheaper, or escalate per "
            "docs/design/ir-proofs.md section 6 (F3) before changing FUEL_GATE.",
            file=sys.stderr,
        )
        return 1
    print(f"verifier-smoke: OK max_fuel_per_call={v.max_fuel}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
