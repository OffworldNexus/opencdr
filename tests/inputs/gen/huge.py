# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Huge-but-valid inputs: the PNG pair here, and the huge dimension of every other format (decision Q2).

Dimensions (Q2 in docs/research/test-inputs.md): JPEG 65500 x 8, GIF 65500 x 4, WebP 16383 x 2, PNG 16384 x 16384
grey and 65535 x 2. The BMP 24-bit file and the TIFF LZW file are the huge ones of their formats: they are the
feature files that carry the huge dimension, so each format keeps its file count. The other modules import these
constants so the dimensions live in one place.
"""

from __future__ import annotations

import zlib

import png
from common import Item

GEN = "gen/huge.py (stdlib)"
GREY_SIDE = 16384
HUGE_PNG_STRIP = (65535, 2)
HUGE_JPEG = (65500, 8)
HUGE_GIF = (65500, 4)
HUGE_WEBP = (16383, 2)
HUGE_BMP = (65500, 2)
HUGE_TIFF = (65500, 2)


def grey_square(side: int) -> bytes:
    """An 8-bit grey PNG, filter 0 on every row. The value changes every 128 rows, so the stream stays small."""
    packer = zlib.compressobj(9)
    parts = []
    for y in range(side):
        value = ((y >> 7) * 37) & 0xFF
        parts.append(packer.compress(b"\x00" + bytes((value,)) * side))
    parts.append(packer.flush())
    return png.assemble(side, side, 0, 8, b"".join(parts))


def items() -> list[Item]:
    strip_w, strip_h = HUGE_PNG_STRIP
    strip = png.encode(png.pixels(strip_w, strip_h, 2, 8), 2, 8)
    return [
        Item(
            f"valid/png/huge-grey-{GREY_SIDE}x{GREY_SIDE}.png",
            grey_square(GREY_SIDE),
            "png",
            ("png", "grey", "8-bit", "huge", "decompresses-to-256MiB"),
            GEN,
            decoder="Pillow 13.0.0 (decode check with the pixel-count limit lifted)",
        ),
        Item(
            f"valid/png/huge-rgb-{strip_w}x{strip_h}.png",
            strip,
            "png",
            ("png", "rgb", "8-bit", "huge", "width-above-65500"),
            GEN,
        ),
    ]
