# /// script
# requires-python = ">=3.12"
# dependencies = [
#     "wasmtime==51.0.0",
# ]
# ///
"""The measured keys of the fallback conditions F1-F6 (docs/design/ir-proofs.md section 6; ADR-0004 decision 7; #275 D2).

    make proofs-measure                       # the keys, one `key=value` line each
    uv run --no-project scripts/proofs-measure.py [--streams N] [--seed S]

Standard output is the measurement, and nothing else: one `key=value` line per key, `na` with a `_reason` line where a key
needs an artefact that does not exist yet. Most figures are read from dist/verifier/smoke.txt, the output of the smoke
groups of the same build (checked against the module's sha256 in dist/verifier/manifest.txt); the rest are measured here,
on the shipped module through its exports:

* F1  diff_unexplained: the verifier and the UCD reference disagree, on a fresh differential run (--streams, --seed) plus
      the committed vectors (read from smoke.txt). The reference judges the text predicate only (`diff_oracle`). A missing
      reference is not `na` with exit 0: the process exits 1 with the reason;
* F2  trusted_c_lines, leanh_functions, object_kinds: from runtime/ and the link map of the build;
* F3  wasm_bytes, max_step_fuel (the worst call of the fuel families, the first call and the first document), and
      ratio_vs_rust, which needs the Rust reference (#133): its `F3_status` says so;
* F4  oracle_present (0: the Rust reference differential is absent, #133), oracle_age_days (working days since 2026-12-05,
      the commit 3ef0ed3 of the plan, and calendar days), oracle_cases (the verifier's kernel-evaluated cases);
* F5  arena_bytes, hw_max (the whole high-water of the smoke run), hw_1k and hw_1m (the whole high-water after 2^10 and
      2^20 frames of a one-pixel animation, read from the arena words of the link map: the shipped module is not changed);
* F6  hostile_traps: the probes of `hostile_fields` (listed on their own key) must neither trap nor, where a refusal is the
      only right answer, be accepted (`hostile_accepted`).

Each rule that escalates or turns the gate red is printed as `Fn_status=`: `ok`, `red` (F1, F5, F6: the process exits 1),
`escalate` (F2, F3: the lead escalates; the process exits 0), or `measure-only` (F4: ADR-0004 decision 7; never red).
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import importlib.util
import re
import struct
import sys
from pathlib import Path

from wasmtime import Trap

REPO = Path(__file__).resolve().parents[1]
WASM = REPO / "dist/verifier/verifier.wasm"
SMOKE_TXT = REPO / "dist/verifier/smoke.txt"
MANIFEST = REPO / "dist/verifier/manifest.txt"
LINK_MAP = REPO / "dist/verifier/link.map"
RUNTIME = REPO / "proofs/runtime"
CASE_FILES = [
    REPO / "proofs/OpenCDR/IR/VerifierCases.lean",
    REPO / "proofs/OpenCDR/IR/VerifierMaskCases.lean",
    REPO / "proofs/OpenCDR/IR/VerifierMaybeCases.lean",
    REPO / "proofs/OpenCDR/IR/VerifierKillCases.lean",
]
CASE_PATTERN = re.compile(r"^(?:example|theorem)\b", re.MULTILINE)
ORACLE_START = datetime.date(
    2026, 12, 5
)  # the commit 3ef0ed3 (ir-proofs-t1t2-plan.md, section 3)
F2_LINE_LIMIT = 800  # ir-proofs.md section 6, F2
F3_WASM_LIMIT = 1_048_576  # F3: 1 MiB
F3_FUEL_LIMIT = 4_000_000  # F3: one step over 4,000,000 fuel
F5_FRACTION_LIMIT = 0.5  # F5: the whole high-water over 50 % of the arena
GROWTH_SMALL, GROWTH_LARGE = 2**10, 2**20
META_TAG = 0x0102
HOSTILE_U32 = (2**31, 2**32 - 1)
HOSTILE_U64 = (2**63, 2**64 - 1)


def number(text: str) -> int:
    return int(text.replace(",", ""))


def load_smoke():
    """The smoke script, loaded by path: its Verifier class, arena reader and reference (one implementation)."""
    if str(REPO / "scripts") not in sys.path:
        sys.path.insert(
            0, str(REPO / "scripts")
        )  # the smoke script imports its vectors module by name
    spec = importlib.util.spec_from_file_location(
        "verifier_smoke", REPO / "scripts/verifier-smoke.py"
    )
    if spec is None or spec.loader is None:
        raise SystemExit("proofs-measure: cannot load scripts/verifier-smoke.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def smoke_record() -> str:
    """The build's smoke output, refused unless it was written for the module now in dist/verifier."""
    if not SMOKE_TXT.is_file() or not MANIFEST.is_file():
        raise SystemExit(
            "proofs-measure: no dist/verifier/smoke.txt: build the verifier first (make verifier)"
        )
    digest = hashlib.sha256(WASM.read_bytes()).hexdigest()
    recorded = re.search(r"^sha256=([0-9a-f]{64})$", MANIFEST.read_text(), re.MULTILINE)
    if recorded is None or recorded.group(1) != digest:
        raise SystemExit(
            "proofs-measure: dist/verifier/smoke.txt does not belong to this module (the manifest's sha256 differs)"
        )
    return SMOKE_TXT.read_text()


def first(pattern: str, text: str, what: str) -> re.Match[str]:
    found = re.search(pattern, text, re.MULTILINE)
    if found is None:
        raise SystemExit(f"proofs-measure: smoke.txt has no line for {what}")
    return found


def working_days(start: datetime.date, end: datetime.date) -> int:
    """Monday to Friday days after `start`, up to and including `end`."""
    days = 0
    day = start
    while day < end:
        day += datetime.timedelta(days=1)
        if day.weekday() < 5:
            days += 1
    return days


def case_count() -> int:
    return sum(len(CASE_PATTERN.findall(path.read_text())) for path in CASE_FILES)


def f1_lines(smoke, record: str, streams: int, seed: int) -> tuple[str, str]:
    """(text, status): status is `ok`, `red` (a disagreement) or `unavailable` (the reference cannot be loaded)."""
    committed = int(
        first(
            r"^vectors: \d+ streams replayed.*?(\d+) disagree",
            record,
            "the committed vectors",
        ).group(1)
    )
    try:
        reference = smoke.load_reference()
    except smoke.ReferenceUnavailable as err:
        return (
            f"diff_unexplained=na\ndiff_unexplained_reason={err}\nF1_status=unavailable",
            "unavailable",
        )
    v = smoke.Verifier(str(WASM))
    fresh = 0
    for cps in smoke.streams(streams, seed):
        if smoke.judge(v, smoke.utf8(cps)) != smoke.expected_accept(cps, reference):
            fresh += 1
    total = committed + fresh
    status = "ok" if total == 0 else "red"
    text = "\n".join(
        [
            f"diff_unexplained={total}",
            f"diff_committed_vectors={committed}",
            f"diff_fresh={fresh}",
            f"diff_streams={streams}",
            f"diff_seed={seed}",
            "diff_oracle=ucd-python-reference scope=text-predicate-only",
            f"F1_status={status}",
        ]
    )
    return text, status


def f2_lines() -> str:
    lines = 0
    for name in ("runtime.c", "glue.c"):
        lines += sum(
            1 for line in (RUNTIME / name).read_text().splitlines() if line.strip()
        )
    link = LINK_MAP.read_text() if LINK_MAP.is_file() else ""
    # The link map's symbol rows: `-  <offset>  <size>  <name>` under the In column (the object's own symbols).
    functions = sorted(
        set(
            re.findall(
                r"^\s+-\s+[0-9a-f]+\s+[0-9a-f]+\s+(lean_\w+)\s*$", link, re.MULTILINE
            )
        )
    )
    kinds = [
        s
        for s in (
            "lean_alloc_object",
            "lean_alloc_small_object_core",
            "lean_free_object",
        )
        if s in functions
    ]
    status = "ok" if lines <= F2_LINE_LIMIT else "escalate"
    return "\n".join(
        [
            f"trusted_c_lines={lines}",
            f"leanh_functions={len(functions)}",
            f"object_kinds={len(kinds)}",
            f"object_kinds_present={','.join(kinds)}",
            f"F2_status={status}",
        ]
    )


def f3_lines(record: str) -> str:
    wasm = WASM.stat().st_size
    worst = number(
        first(r"worst call: .* = ([\d,]+)$", record, "the worst call").group(1)
    )
    first_call = number(
        first(
            r"first call of a fresh instance.*fuel=([\d,]+)", record, "the first call"
        ).group(1)
    )
    ok = wasm <= F3_WASM_LIMIT and worst <= F3_FUEL_LIMIT
    status = "ok (ratio_vs_rust not measured, #133)" if ok else "escalate"
    return "\n".join(
        [
            f"wasm_bytes={wasm}",
            f"max_step_fuel={worst}",
            f"first_call_fuel={first_call}",
            "ratio_vs_rust=na",
            "ratio_vs_rust_reason=needs the Rust reference (#133), which does not exist yet",
            f"F3_status={status}",
        ]
    )


def f4_lines(record: str) -> str:
    vectors = first(
        r"^vectors: (\d+) streams replayed.*?(\d+) disagree",
        record,
        "the committed vectors",
    )
    today = datetime.date.today()
    return "\n".join(
        [
            "oracle_present=0",
            "oracle_reason=the Rust reference differential (#133) does not exist yet",
            f"oracle_vectors_replayed={vectors.group(1)}",
            f"oracle_vectors_disagree={vectors.group(2)}",
            f"oracle_age_days={working_days(ORACLE_START, today)}",
            f"oracle_age_calendar_days={(today - ORACLE_START).days}",
            f"oracle_cases={case_count()}",
            "F4_status=measure-only",
        ]
    )


def whole_high_water(smoke, v) -> int:
    symbols = smoke.arena_symbols(str(WASM))
    persist = smoke.read_u32(v, symbols["g_persist_top"])
    transient = smoke.read_u32(v, symbols["g_transient_peak"]) - smoke.PERSISTENT_BYTES
    return persist + transient


def growth(smoke, frames: int) -> int:
    """The whole high-water after `frames` frames of a one-pixel gray8 animation: one FrameStart and one Rows each."""
    v = smoke.Verifier(str(WASM))
    v.set_params(
        smoke.params_with(1, 0)
    )  # animation (flag bit 0) over gray8, no metadata
    header = smoke.frame(0x0101, struct.pack("<IIHHIIII", 1, 1, 3, 1, frames, 0, 0, 1))
    steps = [smoke.BEGIN, header]
    for _ in range(frames):
        steps += [smoke.START, smoke.frame(0x0104, b"\x10")]
    steps.append(smoke.END)
    for data in steps:
        if v.step(data) != 0:
            raise SystemExit(
                f"proofs-measure: the growth document was refused at a {len(data)}-byte frame; the probe is wrong"
            )
    if v.end() != 0:
        raise SystemExit(
            "proofs-measure: the growth document did not finish; the probe is wrong"
        )
    return whole_high_water(smoke, v)


def f5_lines(smoke, record: str) -> tuple[str, bool]:
    whole = first(
        r"whole high-water ([\d,]+) of ([\d,]+) bytes", record, "the arena high-water"
    )
    hw_max, arena = number(whole.group(1)), number(whole.group(2))
    small = growth(smoke, GROWTH_SMALL)
    large = growth(smoke, GROWTH_LARGE)
    ok = large <= small and hw_max <= F5_FRACTION_LIMIT * arena
    return (
        "\n".join(
            [
                f"arena_bytes={arena}",
                f"hw_max={hw_max}",
                f"hw_1k={small}",
                f"hw_1m={large}",
                f"hw_growth={large - small}",
                f"F5_status={'ok' if ok else 'red'}",
            ]
        ),
        ok,
    )


def signed64(value: int) -> int:
    """A u64 as the i64 the export takes: the same bits (2^64 - 1 is -1, 2^63 is -2^63)."""
    return value - 2**64 if value >= 2**63 else value


def run_probe(
    smoke, params: bytes, steps: list[tuple[bytes | None, int | None]]
) -> tuple[int, int]:
    """Runs the steps on one fresh instance: (1 if the binding trapped, the last step's code)."""
    v = smoke.Verifier(str(WASM))
    v.set_params(params)
    code = 0
    try:
        for data, length in steps:
            code = v.step(data, length)
    except Trap:
        return 1, code
    return 0, code


def hostile_probes(
    smoke,
) -> list[tuple[str, bytes, list[tuple[bytes | None, int | None]], bool]]:
    """(field, params, steps, must_refuse). A must-refuse probe is a refusal test as well: its last code must be non-zero."""
    base = smoke.params_bytes()
    keep = smoke.params_with(smoke.KEEP, smoke.FULL)
    probes: list[tuple[str, bytes, list[tuple[bytes | None, int | None]], bool]] = []
    header_fields = (
        ("width", 0),
        ("height", 4),
        ("frame_count", 12),
        ("loop_count", 16),
        ("meta_count", 20),
        ("page_count", 24),
    )
    for value in HOSTILE_U32:
        for name, at in header_fields:
            body = bytearray(struct.pack("<IIHHIIII", 2, 1, 3, 1, 1, 0, 0, 1))
            body[at : at + 4] = struct.pack("<I", value)
            probes.append(
                (
                    f"header.{name}",
                    base,
                    [(smoke.BEGIN, None), (smoke.frame(0x0101, bytes(body)), None)],
                    False,
                )
            )
        for name, at in (("max_width", 4), ("max_height", 8)):
            params = bytearray(base)
            params[at : at + 4] = struct.pack("<I", value)
            probes.append(
                (
                    f"params.{name}",
                    bytes(params),
                    [(smoke.BEGIN, None), (smoke.HEADER, None)],
                    False,
                )
            )
    for value in HOSTILE_U64:
        for name, at in (("max_pixels", 16), ("meta_fields", 24)):
            params = bytearray(base)
            params[at : at + 8] = struct.pack("<Q", value)
            probes.append(
                (
                    f"params.{name}",
                    bytes(params),
                    [(smoke.BEGIN, None), (smoke.HEADER, None)],
                    False,
                )
            )
    for value in HOSTILE_U32 + HOSTILE_U64:
        probes.append((f"step.len={value}", base, [(None, signed64(value))], True))
    meta_body = smoke.META1[
        8:
    ]  # the text value `A` under field 1, behind its frame header
    hostile_meta = struct.pack("<II", META_TAG, 2**32 - 1) + meta_body
    probes.append(
        (
            "meta.byte_len",
            keep,
            [(smoke.BEGIN, None), (smoke.header_with(1), None), (hostile_meta, None)],
            True,
        )
    )
    return probes


def f6_lines(smoke) -> tuple[str, bool]:
    probes = hostile_probes(smoke)
    traps = accepted = 0
    fields = []
    for field, params, steps, must_refuse in probes:
        trapped, code = run_probe(smoke, params, steps)
        traps += trapped
        if must_refuse and not trapped and code == 0:
            accepted += 1
        fields.append(field)
    ok = traps == 0 and accepted == 0
    return (
        "\n".join(
            [
                f"hostile_probes={len(probes)}",
                f"hostile_traps={traps}",
                f"hostile_accepted={accepted}",
                f"hostile_fields={','.join(dict.fromkeys(fields))}",
                f"F6_status={'ok' if ok else 'red'}",
            ]
        ),
        ok,
    )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        description="The measured keys of F1-F6 (ir-proofs.md section 6)."
    )
    parser.add_argument(
        "--streams",
        type=int,
        default=20_000,
        help="differential streams for F1 (default 20,000)",
    )
    parser.add_argument(
        "--seed",
        type=int,
        default=int(datetime.date.today().strftime("%Y%m%d")),
        help="F1 seed (default: today, YYYYMMDD)",
    )
    args = parser.parse_args(argv)
    if args.streams < 1:
        parser.error("--streams needs 1 or more")
    smoke = load_smoke()
    record = smoke_record()
    f1_text, f1_status = f1_lines(smoke, record, args.streams, args.seed)
    f5_text, f5_ok = f5_lines(smoke, record)
    f6_text, f6_ok = f6_lines(smoke)
    digest = hashlib.sha256(WASM.read_bytes()).hexdigest()
    print(f"module_sha256={digest}")
    print(f1_text)
    print(f2_lines())
    print(f3_lines(record))
    print(f4_lines(record))
    print(f5_text)
    print(f6_text)
    failed = []
    if f1_status == "unavailable":
        failed.append(
            "F1 cannot be measured: the UCD reference is unavailable (its reason is on the diff_unexplained_reason line)"
        )
    elif f1_status == "red":
        failed.append(
            "F1 red: the verifier and the reference disagree (diff_unexplained > 0)"
        )
    if not f5_ok:
        failed.append(
            "F5 red: the arena high-water grows with frame count, or passes 50 % of the arena"
        )
    if not f6_ok:
        failed.append(
            "F6 red: a hostile probe trapped or was accepted (hostile_traps or hostile_accepted > 0)"
        )
    for reason in failed:
        print(f"proofs-measure: {reason}", file=sys.stderr)
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
