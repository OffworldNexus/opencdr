# /// script
# requires-python = ">=3.12"
# dependencies = [
#     "wasmtime==51.0.0",
# ]
# ///
"""Regression smoke test of the verifier module on ONE instance (#166, fix pass 2).

    uv run --no-project scripts/verifier-smoke.py dist/verifier/verifier.placeholder.wasm
    uv run --no-project scripts/verifier-smoke.py MODULE --survival   # measurement only

Groups, run in order on the same instance (the host's one-instance-per-document use):
  (i)   a valid prefix (Begin, Header, then every FrameStart-shaped frame of length 8..=4096):
        no trap, code 0 only for the one valid length, state untouched by every refusal;
  (ii)  the golden gray8 2x1 stream is accepted (all steps 0, verify_end 0); replaying Begin on the
        finished state, a wrong magic, and a frame after End are refused (1), state untouched;
  (iii) hostile frame lengths (negative, 2^63-1, 0, 7, 4097, 524297 and the maximum 524296):
        1, no trap, state untouched;
  (iv)  300,000 refused step cycles over all window lengths: no trap (arena leak check).
Exit 0 only if every group passes. `--survival` runs only (i) without failing on a trap and prints
how many distinct lengths survived before the first trap.
"""

from __future__ import annotations

import struct
import sys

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

PARAMS = (
    1,
    1,
    65535,
    65535,
    1,
    3 << 8,
    1 << 32,
)  # ir_version, kind, max w, max h, cs, flags, pixels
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
)  # gray8 2x1, one frame
START = frame(0x0103, bytes(4))
ROWS = frame(0x0104, bytes([0x10, 0x20]))
END = frame(0x0002)
GOLDEN = [BEGIN, HEADER, START, ROWS, END]


def params_bytes() -> bytes:
    return struct.pack("<HHIIHHQ", *PARAMS)


class Verifier:
    """One module instance; the host's view: params, state and window bytes at fixed offsets."""

    def __init__(self, path: str) -> None:
        cfg = Config()
        cfg.consume_fuel = True
        self.engine = Engine(cfg)
        self.store = Store(self.engine)
        self.store.set_fuel(PER_CALL_FUEL)  # a store with consume_fuel starts with none
        self.instance = Instance(self.store, Module.from_file(self.engine, path), [])
        ex = self.instance.exports(self.store)
        self.mem = ex["memory"]
        base = ex["opencdr_window"](self.store)
        self.state_at = base + 24
        self.frame_at = base + 88
        self._step = ex["opencdr_verify_step"]
        self._end = ex["opencdr_verify_end"]
        self.mem.write(self.store, params_bytes(), base)
        self.max_fuel = 0

    def _call(self, fn, *args) -> int:
        self.store.set_fuel(PER_CALL_FUEL)
        before = self.store.get_fuel()
        result = fn(self.store, *args)
        self.max_fuel = max(self.max_fuel, before - self.store.get_fuel())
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


def main(argv: list[str]) -> int:
    survival_only = "--survival" in argv
    args = [a for a in argv[1:] if a != "--survival"]
    if len(args) != 1:
        print("usage: verifier-smoke.py MODULE [--survival]", file=sys.stderr)
        return 2
    v = Verifier(args[0])
    if survival_only:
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
    print(f"verifier-smoke: OK max_fuel_per_call={v.max_fuel}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
