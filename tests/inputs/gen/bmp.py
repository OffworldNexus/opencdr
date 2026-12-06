# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Stdlib BMP writer for the generated set: 1, 4 and 8 bpp palettes, 16 bpp (RGB555 and BI_BITFIELDS 565),
24 and 32 bpp, a top-down 24 bpp file, RLE8 and RLE4, and a 1 x 1 file.

Format: BITMAPFILEHEADER and BITMAPINFOHEADER (Microsoft, wingdi.h). Rows are padded to 4 bytes and stored
bottom-up unless the height is negative. The 65500 x 2 24-bit file is the huge case: its width is a 32-bit LONG.
"""

from __future__ import annotations

import struct
from collections.abc import Sequence

import gif
import png
from common import Item, ramp, synth
from huge import HUGE_BMP

GEN = "gen/bmp.py (stdlib)"
BI_RGB, BI_RLE8, BI_RLE4, BI_BITFIELDS = 0, 1, 2, 3
RGB565 = (0xF800, 0x07E0, 0x001F)


def _stride(width: int, bpp: int) -> int:
    return ((width * bpp + 31) // 32) * 4


def bmp_file(
    width: int,
    height: int,
    bpp: int,
    rows: Sequence[bytes],
    *,
    comp: int = BI_RGB,
    palette: Sequence[tuple[int, int, int]] = (),
    masks: Sequence[int] = (),
    top_down: bool = False,
    body: bytes | None = None,
) -> bytes:
    """A BMP file. `rows` are packed pixel rows, top row first; `body` replaces the pixel array (RLE)."""
    if body is None:
        stride = _stride(width, bpp)
        ordered = list(rows) if top_down else list(reversed(rows))
        body = b"".join(row.ljust(stride, b"\x00") for row in ordered)
    head_height = -height if top_down else height
    dib = struct.pack(
        "<IiiHHIIiiII",
        40,
        width,
        head_height,
        1,
        bpp,
        comp,
        len(body),
        0,
        0,
        len(palette),
        0,
    )
    extra = b"".join(struct.pack("<I", mask) for mask in masks)
    colours = b"".join(bytes((b, g, r, 0)) for r, g, b in palette)
    offset = 14 + len(dib) + len(extra) + len(colours)
    file_head = b"BM" + struct.pack("<IHHI", offset + len(body), 0, 0, offset)
    return file_head + dib + extra + colours + body


def _bgr(src: bytes) -> bytes:
    out = bytearray(len(src))
    out[0::3] = src[2::3]
    out[1::3] = src[1::3]
    out[2::3] = src[0::3]
    return bytes(out)


def _bgrx(src: bytes) -> bytes:
    out = bytearray(len(src))
    out[0::4] = src[2::4]
    out[1::4] = src[1::4]
    out[2::4] = src[0::4]
    out[3::4] = src[3::4]
    return bytes(out)


def _rows16(src: bytes, width: int, height: int, pack_pixel) -> list[bytes]:  # type: ignore[no-untyped-def]
    rows = []
    for y in range(height):
        row = bytearray()
        for x in range(width):
            p = (y * width + x) * 3
            row += struct.pack("<H", pack_pixel(src[p], src[p + 1], src[p + 2]))
        rows.append(bytes(row))
    return rows


def _nibbles(values: Sequence[int]) -> bytes:
    n = len(values)
    return bytes(
        (values[i] << 4) | (values[i + 1] if i + 1 < n else 0) for i in range(0, n, 2)
    )


def rle8_row(values: Sequence[int]) -> bytes:
    """One RLE8 row: encoded runs, absolute runs of three or more, then the end-of-line code."""
    out = bytearray()
    i, n = 0, len(values)
    while i < n:
        run = 1
        while i + run < n and run < 255 and values[i + run] == values[i]:
            run += 1
        if run >= 2:
            out += bytes((run, values[i]))
            i += run
            continue
        k = i
        while k < n and k - i < 255 and not (k + 1 < n and values[k + 1] == values[k]):
            k += 1
        lit = values[i:k]
        if len(lit) >= 3:
            out += (
                bytes((0, len(lit))) + bytes(lit) + (b"\x00" if len(lit) % 2 else b"")
            )
        else:
            for v in lit:
                out += bytes((1, v))
        i = k
    return bytes(out) + b"\x00\x00"


def rle4_row(values: Sequence[int]) -> bytes:
    """One RLE4 row: encoded pairs (count, two nibbles), absolute runs of three or more, end-of-line."""
    out = bytearray()
    i, n = 0, len(values)
    while i < n:
        run = 1
        while i + run < n and run < 255 and values[i + run] == values[i]:
            run += 1
        if run >= 2:
            out += bytes((run, (values[i] << 4) | values[i]))
            i += run
            continue
        k = i
        while k < n and k - i < 255 and not (k + 1 < n and values[k + 1] == values[k]):
            k += 1
        lit = values[i:k]
        if len(lit) >= 3:
            packed = _nibbles(lit)
            out += bytes((0, len(lit))) + packed + (b"\x00" if len(packed) % 2 else b"")
        else:
            for v in lit:
                out += bytes((1, v << 4))
        i = k
    return bytes(out) + b"\x00\x00"


def _rle_body(rows: Sequence[Sequence[int]], encoder) -> bytes:  # type: ignore[no-untyped-def]
    # RLE rows are stored bottom-up; the end-of-bitmap code closes the array.
    return b"".join(encoder(row) for row in reversed(rows)) + b"\x00\x01"


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(Item(f"valid/bmp/{name}", data, "bmp", tuple(features), GEN))

    for bpp, (w, h) in ((1, (17, 9)), (4, (13, 7)), (8, (24, 16))):
        count = 1 << bpp
        idx = gif.indices(w, h, count)
        rows = [png.pack(list(idx[y * w : (y + 1) * w]), bpp) for y in range(h)]
        add(
            f"palette-{bpp}bpp.bmp",
            bmp_file(w, h, bpp, rows, palette=ramp(count)),
            ("bmp", "palette", f"{bpp}-bpp"),
        )
    src = synth(16, 8, 3)
    rgb555 = _rows16(
        src, 16, 8, lambda r, g, b: (r >> 3) << 10 | (g >> 3) << 5 | (b >> 3)
    )
    add("rgb555-16bpp.bmp", bmp_file(16, 8, 16, rgb555), ("bmp", "16-bpp", "RGB555"))
    rgb565 = _rows16(
        src, 16, 8, lambda r, g, b: (r >> 3) << 11 | (g >> 2) << 5 | (b >> 3)
    )
    add(
        "bitfields-565-16bpp.bmp",
        bmp_file(16, 8, 16, rgb565, comp=BI_BITFIELDS, masks=RGB565),
        ("bmp", "16-bpp", "BI_BITFIELDS", "565"),
    )
    huge_w, huge_h = HUGE_BMP
    huge_bgr = _bgr(synth(huge_w, huge_h, 3, noise=0))
    stride = huge_w * 3
    huge_rows = [huge_bgr[y * stride : (y + 1) * stride] for y in range(huge_h)]
    add(
        f"rgb-24bpp-huge-{huge_w}x{huge_h}.bmp",
        bmp_file(huge_w, huge_h, 24, huge_rows),
        ("bmp", "24-bpp", "huge", f"{huge_w}x{huge_h}"),
    )
    bgra = _bgrx(synth(12, 6, 4))
    add(
        "bgra-32bpp.bmp",
        bmp_file(12, 6, 32, [bgra[y * 48 : (y + 1) * 48] for y in range(6)]),
        ("bmp", "32-bpp"),
    )
    td = _bgr(synth(20, 10, 3))
    td_rows = [td[y * 60 : (y + 1) * 60] for y in range(10)]
    add(
        "top-down-24bpp.bmp",
        bmp_file(20, 10, 24, td_rows, top_down=True),
        ("bmp", "24-bpp", "top-down"),
    )
    rle_idx = gif.indices(16, 8, 16)
    rle_rows = [list(rle_idx[y * 16 : (y + 1) * 16]) for y in range(8)]
    rle8 = _rle_body(rle_rows, rle8_row)
    add(
        "rle8.bmp",
        bmp_file(16, 8, 8, [], comp=BI_RLE8, palette=ramp(16), body=rle8),
        ("bmp", "RLE8"),
    )
    rle4 = _rle_body(rle_rows, rle4_row)
    add(
        "rle4.bmp",
        bmp_file(16, 8, 4, [], comp=BI_RLE4, palette=ramp(16), body=rle4),
        ("bmp", "RLE4"),
    )
    one = _bgr(synth(1, 1, 3))
    add("odd-1x1-24bpp.bmp", bmp_file(1, 1, 24, [one]), ("bmp", "24-bpp", "1x1"))
    return out
