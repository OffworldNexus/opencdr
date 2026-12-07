"""Story RES-5 (#33): the PNG constants are fitted by a real linear program and re-verified in integers.

Each test writes a small synthetic measurement (the jsonl `measure_png` prints: its first line is the contract, and every row
carries the model's basis and its bounds) and runs the real fit, `scripts/budgets_fit.py`, through `uv run` (its inline
dependencies are the pinned numpy and scipy). Nothing is mocked: the linear program, the rounding and the integer
verification are the script's own. The synthetic model is exact, so the fit must recover its constants, and a measurement
the contract cannot bound must fail loudly.

The fixture states the contract the way `measure_png` prints it (the tolerance, the constants and the layouts); the script
must read it from there, never from a copy of its own.
"""

from __future__ import annotations

import copy
import json
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FIT = REPO / "scripts" / "budgets_fit.py"
SCALE = 65536
TOLERANCE = {
    "ratio_permille": 1250,
    "memory_slack_bytes": 327680,
    "fit_target_permille": 1245,
}
LAYOUTS = [
    "rgb8",
    "rgba8",
    "gray8",
    "gray-alpha8",
    "rgb16",
    "rgba16",
    "gray16",
    "gray-alpha16",
]
CONSTANTS = [
    ("c_dec", "CDec"),
    ("k_band", "KBand"),
    ("k_bandin", "KBandIn"),
    ("k_acc", "KAcc"),
    ("k_in", "KIn"),
    ("k_adam", "KAdam"),
    ("c_ver", "CVer"),
    ("c_enc", "CEnc"),
    ("k_row", "KRow"),
    ("k_eband", "KEBand"),
    ("f0", "FZero"),
    ("f_row", "FRow"),
    ("f_fit", "FFit"),
    ("f_adam", "FAdam"),
    ("v0", "VZero"),
    ("v_f", "VFrame"),
    ("v_b", "VWindow"),
    ("e0", "EZero"),
    ("e_row", "ERow"),
]
ROWS = 12


def synthetic_row(index: int) -> dict:
    """One row whose measurements are an exact model of its basis, with integer real constants (no noise)."""
    # Features independent of each other and of the constant column (no affine relation between them), so the exact
    # model identifies its constants: a squared, a cubed, a linear, a periodic and a product sequence.
    band = 1000 + 3 * index * index
    band_in = 700 + index**3
    cw = 50 + 7 * index
    k_in = 20 + 9 * (index % 5)
    frames = 4 + index % 5
    window = 72 + 4096 + 8 * index
    height = 64 + 16 * index
    width = 32 + 8 * (index % 4)
    pixels = height * width
    ir_bytes = 100 + 7 * index
    return {
        "case": f"synthetic-{index:02d}",
        "ref_decode": True,
        "ref_encode": True,
        "fitted_width": width,
        "fitted_height": height,
        "width": width,
        "height": height,
        "decoder_memory": 4096 + 3 * band + 2 * band_in + 5 * cw + 7 * k_in,
        "encoder_memory": 8192 + 4 * cw + band,
        "verifier_memory": 1048576,
        "ir_bytes": ir_bytes,
        "verifier_fuel": 50 + 9 * frames + 11 * window,
        "decoder_fuel": 200 + 3 * height + 2 * pixels,
        "encoder_fuel": 300 + 5 * height + 4 * pixels,
        "basis": {
            "decoder_memory": {
                "fixed": 0,
                "cols": {
                    "c_dec": 1,
                    "k_band": band,
                    "k_bandin": band_in,
                    "k_acc": cw,
                    "k_in": k_in,
                },
            },
            "encoder_memory": {
                "fixed": 0,
                "cols": {"c_enc": 1, "k_row": cw, "k_eband": band},
            },
            "verifier_memory": {"fixed": 0, "cols": {"c_ver": 1}},
            "host_buffer": {"fixed": 524296, "cols": {}},
            "ir_bytes": {"fixed": ir_bytes, "cols": {}},
            "verifier_fuel": {
                "fixed": 0,
                "cols": {"v0": 1, "v_f": frames, "v_b": window},
            },
            "decoder_fuel": {
                "fixed": 0,
                "cols": {"f0": 1, "f_row": height, "DEC[rgb8][rgb8]": pixels},
            },
            "encoder_fuel": {
                "fixed": 0,
                "cols": {"e0": 1, "e_row": height, "ENC[rgb8][rgb8]": pixels},
            },
        },
    }


def bounds_of(row: dict) -> dict:
    """The bounds the measurement states for a row: what `measure_png` prints for it, per quantity."""
    memory = {
        "ratio_permille": TOLERANCE["ratio_permille"],
        "slack": TOLERANCE["memory_slack_bytes"],
    }
    bounded = {"ratio_permille": TOLERANCE["ratio_permille"], "slack": 0}
    unbounded = {"ratio_permille": None, "slack": 0}
    return {
        "decoder_memory": memory,
        "encoder_memory": memory,
        "verifier_memory": bounded,
        "ir_bytes": {**bounded, "exact": True},
        "verifier_fuel": bounded,
        "decoder_fuel": bounded if row["ref_decode"] else unbounded,
        "encoder_fuel": bounded if row["ref_encode"] else unbounded,
    }


def write_measurement(
    directory: Path, rows: list[dict], layouts: list[str] = LAYOUTS
) -> Path:
    """The jsonl: the contract as its first line, then one row per line, each with its bounds."""
    meta = {
        "tolerance": TOLERANCE,
        "constant_scale": SCALE,
        "constants": [
            {"symbol": symbol, "variant": variant} for symbol, variant in CONSTANTS
        ],
        "layouts": layouts,
        "ladder": {"rows": len(rows)},
    }
    lines = [json.dumps(meta)] + [
        json.dumps({**row, "bounds": bounds_of(row)}) for row in rows
    ]
    path = directory / "measurements.jsonl"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


def run_fit(measurement: Path, out: Path) -> subprocess.CompletedProcess[str]:
    """The real script, through its own inline dependencies."""
    return subprocess.run(
        ["uv", "run", "--no-project", str(FIT), str(measurement), "--out", str(out)],
        capture_output=True,
        text=True,
        check=False,
    )


def scalar(text: str, variant: str) -> int:
    """The stored value of one scalar constant in the generated file."""
    found = re.search(rf"\(Constant::{variant}, (\d+)\)", text)
    if found is None:
        raise AssertionError(f"{variant} is not in the generated file")
    return int(found.group(1))


def decode_table(text: str) -> list[list[int]]:
    """The generated decoder table, `[input layout][output layout]`."""
    block = text.split("pub const DECODE: Table = [", 1)[1].split("];", 1)[0]
    return [
        [int(value) for value in line.strip().strip("[],").split(",")]
        for line in block.splitlines()
        if line.strip()
    ]


class BudgetsFitTest(unittest.TestCase):
    def test_recovers_the_constants_of_an_exact_model(self) -> None:
        """Story RES-5: an exact synthetic model is fitted back to its constants, within one unit at the scale."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            measurement = write_measurement(
                root, [synthetic_row(i) for i in range(ROWS)]
            )
            out = root / "png_measured.rs"
            result = run_fit(measurement, out)
            self.assertEqual(result.returncode, 0, result.stderr)
            text = out.read_text(encoding="utf-8")
            self.assertIn("pub const MEASURED: bool = true;", text)
            for variant, real in (
                ("CDec", 4096),
                ("KBand", 3),
                ("KBandIn", 2),
                ("CEnc", 8192),
                ("CVer", 1048576),
                ("VWindow", 11),
            ):
                self.assertLessEqual(
                    abs(scalar(text, variant) - real * SCALE), 1, variant
                )
            self.assertLessEqual(
                abs(decode_table(text)[0][0] - 2 * SCALE), 1, "DEC[rgb8][rgb8]"
            )
            self.assertIn(f"rows: {ROWS},", text)

    def test_the_same_measurement_gives_the_same_bytes(self) -> None:
        """Story RES-5: the generated file is deterministic: two runs on one measurement write identical bytes."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            measurement = write_measurement(
                root, [synthetic_row(i) for i in range(ROWS)]
            )
            first, second = root / "first.rs", root / "second.rs"
            self.assertEqual(run_fit(measurement, first).returncode, 0)
            self.assertEqual(run_fit(measurement, second).returncode, 0)
            self.assertEqual(first.read_bytes(), second.read_bytes())

    def test_the_layout_order_comes_from_the_measurement(self) -> None:
        """Story RES-5: the rate table's index order is the one the contract states, not the script's own list."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            reversed_layouts = list(reversed(LAYOUTS))
            measurement = write_measurement(
                root, [synthetic_row(i) for i in range(ROWS)], reversed_layouts
            )
            out = root / "reversed.rs"
            result = run_fit(measurement, out)
            self.assertEqual(result.returncode, 0, result.stderr)
            table = decode_table(out.read_text(encoding="utf-8"))
            self.assertLessEqual(
                abs(table[7][7] - 2 * SCALE),
                1,
                "rgb8 is the eighth layout of the reversed contract",
            )

    def test_a_noisy_memory_stays_sound_and_bounded(self) -> None:
        """Story RES-5: a decoder measurement 10% under its model is still bounded and sound after rounding."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            rows = [synthetic_row(i) for i in range(ROWS)]
            for row in rows:
                row["decoder_memory"] = row["decoder_memory"] * 9 // 10
            result = run_fit(write_measurement(root, rows), root / "noisy.rs")
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_a_ratio_the_contract_cannot_bound_fails_loudly(self) -> None:
        """Story RES-5: two rows with one feature vector, measured ten-fold apart, cannot both be bounded.

        The fit fails, names the quantity, and writes nothing.
        """
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            rows = [synthetic_row(i) for i in range(ROWS)]
            twin = copy.deepcopy(rows[0])
            twin["case"] = "synthetic-twin"
            rows[0]["decoder_memory"] = 1_000_000
            twin["decoder_memory"] = 10_000_000
            out = root / "must_not_exist.rs"
            result = run_fit(write_measurement(root, rows + [twin]), out)
            self.assertEqual(result.returncode, 1)
            self.assertIn("decoder_memory", result.stderr)
            self.assertFalse(out.exists(), "a failed fit writes nothing")

    def test_a_row_without_its_bounds_is_an_error(self) -> None:
        """Story RES-5: the bounds are the measurement's; a row that lacks them is not a measurement the fit reads."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            measurement = write_measurement(
                root, [synthetic_row(i) for i in range(ROWS)]
            )
            lines = measurement.read_text(encoding="utf-8").splitlines()
            row = json.loads(lines[1])
            del row["bounds"]
            lines[1] = json.dumps(row)
            measurement.write_text("\n".join(lines) + "\n", encoding="utf-8")
            out = root / "unbounded.rs"
            result = run_fit(measurement, out)
            self.assertEqual(result.returncode, 1)
            self.assertIn("carries no bounds", result.stderr)
            self.assertFalse(out.exists(), "a failed fit writes nothing")

    def test_a_refused_row_is_an_error(self) -> None:
        """Story RES-5: a row the host refused is not a measurement: the fit fails and names the case."""
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            measurement = write_measurement(
                root, [synthetic_row(i) for i in range(ROWS)]
            )
            refused = {
                "case": "synthetic-refused",
                "rejected": "error[memory-exceeded]",
            }
            measurement.write_text(
                measurement.read_text(encoding="utf-8") + json.dumps(refused) + "\n",
                encoding="utf-8",
            )
            result = run_fit(measurement, root / "refused.rs")
            self.assertEqual(result.returncode, 1)
            self.assertIn("synthetic-refused", result.stderr)


if __name__ == "__main__":
    unittest.main()
