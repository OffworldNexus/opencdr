# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Writes the fixed inputs of `make e2e-hosts` into the directory it is given (standard library only, deterministic).

Each file is a real PNG or a real refused format, built byte by byte: a gray and a 16-bit RGBA picture, a 4000x3000
picture that is fitted to a box, and the hostile inputs (a truncated PNG, HEIC `ftyp` bytes, no bytes at all, an
animated PNG and a PNG with an ICC profile). Nothing here is executed, opened by a viewer or sent anywhere.
"""

from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

SIGNATURE = b"\x89PNG\r\n\x1a\n"


def chunk(kind: bytes, data: bytes) -> bytes:
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


def png(
    width: int,
    height: int,
    color_type: int,
    bit_depth: int,
    rows: list[bytes],
    extra: list[bytes] = (),
) -> bytes:
    header = struct.pack(">IIBBBBB", width, height, bit_depth, color_type, 0, 0, 0)
    raw = b"".join(b"\x00" + row for row in rows)
    out = SIGNATURE + chunk(b"IHDR", header) + b"".join(extra)
    return out + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")


def gray_rows(width: int, height: int) -> list[bytes]:
    return [bytes((x * 7 + y * 3) % 256 for x in range(width)) for y in range(height)]


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: inputs.py <directory>", file=sys.stderr)
        return 2
    target = Path(sys.argv[1])
    target.mkdir(parents=True, exist_ok=True)
    gray8 = png(16, 16, 0, 8, gray_rows(16, 16))
    # Sixteen-bit RGBA: four samples of two bytes per pixel, each sample a repeated byte of the pattern.
    rgba16_rows = [
        b"".join(
            bytes([value, value])
            for x in range(8)
            for c in range(4)
            for value in [(x * 7 + y * 3 + c * 11) % 256]
        )
        for y in range(8)
    ]
    rgba16 = png(8, 8, 6, 16, rgba16_rows)
    big_row = bytes(x % 256 for x in range(4000))
    big = png(4000, 3000, 0, 8, [big_row] * 3000)
    # Eight-bit RGBA with a varying alpha channel, 12 by 10: the alpha twin of the RGB base.
    rgba8_rows = [
        bytes((x * 5 + y * 9 + c * 37) % 256 for x in range(12) for c in range(4))
        for y in range(10)
    ]
    rgba8 = png(12, 10, 6, 8, rgba8_rows)
    # Eight-bit RGB, 33 by 17: neither side a multiple of the 16-pixel macroblock.
    odd_rows = [
        bytes((x * 3 + y * 7 + c * 61) % 256 for x in range(33) for c in range(3))
        for y in range(17)
    ]
    odd = png(33, 17, 2, 8, odd_rows)
    files = {
        "gray8.png": gray8,
        "rgba16.png": rgba16,
        "rgba8.png": rgba8,
        "odd.png": odd,
        "big.png": big,
        "truncated.png": gray8[:-40],
        "photo.heic": b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic"
        + b"\x00" * 64,
        "empty.bin": b"",
        "anim.png": png(
            8,
            8,
            0,
            8,
            gray_rows(8, 8),
            [chunk(b"acTL", b"\x00\x00\x00\x02\x00\x00\x00\x00")],
        ),
        "iccp.png": png(
            8,
            8,
            0,
            8,
            gray_rows(8, 8),
            [chunk(b"iCCP", b"profile\x00\x00" + b"\x01" * 64)],
        ),
    }
    for name, data in files.items():
        (target / name).write_bytes(data)
    print(f"inputs: {len(files)} files in {target}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
