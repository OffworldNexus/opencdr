"""Batch oracle of the JPEG writer tests: an independent reader (Pillow, libjpeg-turbo) checks every JPEG the tests wrote.

Run by the Rust tests as `uv run --no-project --with pillow --with numpy jpeg_readers.py <manifest>`. The manifest is
tab-separated, one `J` line per file:

    J<TAB><jpeg path><TAB><expected raw path><TAB><width><TAB><height><TAB><channels 1|3><TAB><PSNR floor, dB><TAB><edge limit>

The raw file holds the source samples, row by row (gray or RGB, 8 bits). Each file must decode to the exact size and mode,
its PSNR against the source must reach the floor, and the edge lines must match the source: the mean absolute error of the
last column and of the last row must not exceed the edge limit, and neither may the corner pixel's error exceed twice it.
The edges are checked on purpose: a PSNR floor cannot see one wrong row or column, and an odd or partial MCU edge is where
a wrong size or a dropped row shows.

Prints `OK files=<n> pages=<n>` and exits 0 when every check passes; otherwise it prints each failure and exits 1. An empty
manifest is a failure, never a pass.
"""

import io
import math
import sys

import numpy as np
from PIL import Image


def check(line_number, fields):
    """The failures of one file, as a list of messages (empty when the file passes)."""
    if len(fields) != 8 or fields[0] != "J":
        return [
            f"line {line_number}: a manifest line must be J, six fields and a limit"
        ]
    _, jpeg_path, raw_path, width, height, channels, floor, edge = fields
    width, height, channels = int(width), int(height), int(channels)
    floor, edge = float(floor), float(edge)
    failures = []
    with open(jpeg_path, "rb") as handle:
        data = handle.read()
    try:
        image = Image.open(io.BytesIO(data))
        mode = "L" if channels == 1 else "RGB"
        if image.format != "JPEG":
            failures.append(f"{jpeg_path}: decoded as {image.format}, not JPEG")
            return failures
        if image.size != (width, height):
            failures.append(
                f"{jpeg_path}: decoded {image.size}, expected {(width, height)}"
            )
            return failures
        if image.mode != mode:
            failures.append(f"{jpeg_path}: decoded mode {image.mode}, expected {mode}")
            return failures
        image.load()
        got = np.asarray(image, dtype=np.int32)
    except (OSError, ValueError) as error:
        failures.append(f"{jpeg_path}: Pillow refused the file: {type(error).__name__}")
        return failures
    with open(raw_path, "rb") as handle:
        raw = np.frombuffer(handle.read(), dtype=np.uint8)
    shape = (height, width) if channels == 1 else (height, width, 3)
    if raw.size != math.prod(shape):
        failures.append(
            f"{raw_path}: holds {raw.size} samples, expected {math.prod(shape)}"
        )
        return failures
    want = raw.reshape(shape).astype(np.int32)
    mse = float(np.mean((got - want) ** 2))
    psnr = math.inf if mse == 0 else 10 * math.log10(255 * 255 / mse)
    if psnr < floor:
        failures.append(
            f"{jpeg_path}: PSNR {psnr:.2f} dB is below the floor {floor:.2f} dB"
        )
    diff = np.abs(got - want)
    last_column = float(np.mean(diff[:, -1]))
    last_row = float(np.mean(diff[-1, :]))
    corner = float(np.max(diff[-1, -1]))
    if last_column > edge or last_row > edge or corner > 2 * edge:
        failures.append(
            f"{jpeg_path}: edge error last column {last_column:.2f}, last row {last_row:.2f}, "
            f"corner {corner:.0f} (limit {edge:.2f}, corner {2 * edge:.2f})"
        )
    return failures


def main(argv):
    if len(argv) != 2:
        print("usage: jpeg_readers.py <manifest>", file=sys.stderr)
        return 2
    with open(argv[1], "r", encoding="utf-8") as handle:
        lines = [line.rstrip("\n") for line in handle if line.strip()]
    if not lines:
        print("FAIL: the manifest holds no file")
        return 1
    failures = []
    for number, line in enumerate(lines, start=1):
        failures.extend(check(number, line.split("\t")))
    for failure in failures:
        print(f"FAIL: {failure}")
    if failures:
        return 1
    print(f"OK files={len(lines)} pages={len(lines)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
