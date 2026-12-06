# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Stdlib PNG encoder for the generated set: every colour type and bit depth, Adam7 interlace, and the chunks the
set exercises (tRNS, iCCP, eXIf). Output is deterministic: zlib level 9, filter types chosen by row index.

Spec: PNG 3rd edition, https://www.w3.org/TR/2025/REC-png-3-20250624/ (filters, interlace, chunk layout).
"""

from __future__ import annotations

import struct
import zlib
from collections.abc import Iterator, Sequence

import exif
import icc
from common import Item, ramp, rng

GEN = "gen/png.py (stdlib)"
SIGNATURE = b"\x89PNG\r\n\x1a\n"
CHANNELS = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}
ADAM7 = (
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
)
Pixel = tuple[int, ...]


def chunk(kind: bytes, data: bytes) -> bytes:
    """One chunk: length, type, data, and the CRC over type and data."""
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data))
    )


def palette_chunk(count: int) -> bytes:
    return chunk(b"PLTE", bytes(v for colour in ramp(count) for v in colour))


def iccp_chunk(name: str, profile: bytes) -> bytes:
    return chunk(
        b"iCCP", name.encode("latin-1") + b"\x00\x00" + zlib.compress(profile, 9)
    )


def exif_chunk(tiff: bytes) -> bytes:
    return chunk(b"eXIf", tiff)


def pixels(width: int, height: int, ctype: int, depth: int) -> list[list[Pixel]]:
    """Deterministic rows of pixels; every sample is scaled to `depth` bits. Palette rows hold indices."""
    r = rng()
    channels = CHANNELS[ctype]
    top = (1 << depth) - 1
    rows: list[list[Pixel]] = []
    for y in range(height):
        row: list[Pixel] = []
        for x in range(width):
            if ctype == 3:
                row.append(((x + 2 * y + r.randrange(2)) % (top + 1),))
            else:
                row.append(
                    tuple(
                        ((x * (c + 2) * 13 + y * (c + 3) * 5 + r.randrange(32)) & 0xFF)
                        * top
                        // 255
                        for c in range(channels)
                    )
                )
        rows.append(row)
    return rows


def pack(samples: Sequence[int], depth: int) -> bytes:
    """One scanline's samples: bits packed MSB first for depths 1, 2 and 4; bytes; big-endian words for 16."""
    if depth == 16:
        return struct.pack(f">{len(samples)}H", *samples)
    if depth == 8:
        return bytes(samples)
    per = 8 // depth
    out = bytearray((len(samples) + per - 1) // per)
    for i, value in enumerate(samples):
        out[i // per] |= value << (8 - depth * (i % per + 1))
    return bytes(out)


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def filter_row(ftype: int, raw: bytes, prev: bytes, bpp: int) -> bytes:
    """One filtered scanline with its filter-type byte (0 None, 1 Sub, 2 Up, 3 Average, 4 Paeth)."""
    out = bytearray(len(raw))
    for i, x in enumerate(raw):
        a = raw[i - bpp] if i >= bpp else 0
        b = prev[i]
        c = prev[i - bpp] if i >= bpp else 0
        if ftype == 1:
            predicted = a
        elif ftype == 2:
            predicted = b
        elif ftype == 3:
            predicted = (a + b) >> 1
        elif ftype == 4:
            predicted = _paeth(a, b, c)
        else:
            predicted = 0
        out[i] = (x - predicted) & 0xFF
    return bytes((ftype,)) + bytes(out)


def scanlines(rows: Sequence[Sequence[Pixel]], ctype: int, depth: int) -> bytes:
    """Filtered scanlines; the filter type cycles 0 to 4 by row index, so every filter is exercised."""
    bpp = max(1, CHANNELS[ctype] * depth // 8)
    out = bytearray()
    prev: bytes | None = None
    for n, row in enumerate(rows):
        raw = pack([v for px in row for v in px], depth)
        if prev is None:
            prev = bytes(len(raw))
        out += filter_row(n % 5, raw, prev, bpp)
        prev = raw
    return bytes(out)


def _passes(
    rows: Sequence[Sequence[Pixel]], width: int, height: int
) -> Iterator[list[list[Pixel]]]:
    """The Adam7 sub-images; a pass with no pixels is left out, as the spec requires."""
    for x0, y0, dx, dy in ADAM7:
        sub = [
            [rows[y][x] for x in range(x0, width, dx)] for y in range(y0, height, dy)
        ]
        if sub and sub[0]:
            yield sub


def assemble(
    width: int,
    height: int,
    ctype: int,
    depth: int,
    idat: bytes,
    *,
    interlace: bool = False,
    before: Sequence[bytes] = (),
    after: Sequence[bytes] = (),
) -> bytes:
    header = struct.pack(">IIBBBBB", width, height, depth, ctype, 0, 0, int(interlace))
    return b"".join(
        [
            SIGNATURE,
            chunk(b"IHDR", header),
            *before,
            chunk(b"IDAT", idat),
            *after,
            chunk(b"IEND", b""),
        ]
    )


def encode(
    rows: Sequence[Sequence[Pixel]],
    ctype: int,
    depth: int,
    *,
    interlace: bool = False,
    before: Sequence[bytes] = (),
) -> bytes:
    width, height = len(rows[0]), len(rows)
    if interlace:
        raw = b"".join(
            scanlines(sub, ctype, depth) for sub in _passes(rows, width, height)
        )
    else:
        raw = scanlines(rows, ctype, depth)
    return assemble(
        width,
        height,
        ctype,
        depth,
        zlib.compress(raw, 9),
        interlace=interlace,
        before=before,
    )


def still(width: int, height: int, ctype: int, depth: int, **options: object) -> bytes:
    return encode(pixels(width, height, ctype, depth), ctype, depth, **options)  # type: ignore[arg-type]


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(Item(f"valid/png/{name}", data, "png", tuple(features), GEN))

    for depth in (1, 2, 4, 8, 16):
        add(
            f"grey-{depth}bit.png",
            still(64, 48, 0, depth),
            ("png", "grey", f"{depth}-bit"),
        )
    for depth in (1, 2, 4, 8):
        before = (palette_chunk(1 << depth),)
        add(
            f"palette-{depth}bit.png",
            still(64, 48, 3, depth, before=before),
            ("png", "palette", f"{depth}-bit"),
        )
    add("grey-alpha-8bit.png", still(64, 48, 4, 8), ("png", "grey+alpha", "8-bit"))
    add("grey-alpha-16bit.png", still(64, 48, 4, 16), ("png", "grey+alpha", "16-bit"))
    add("rgb-8bit.png", still(64, 48, 2, 8), ("png", "rgb", "8-bit"))
    add("rgb-16bit.png", still(64, 48, 2, 16), ("png", "rgb", "16-bit"))
    add("rgba-8bit.png", still(64, 48, 6, 8), ("png", "rgba", "8-bit"))
    add("rgba-16bit.png", still(64, 48, 6, 16), ("png", "rgba", "16-bit"))
    trns_grey = chunk(b"tRNS", struct.pack(">H", 0x80))
    add(
        "trns-grey.png",
        still(64, 48, 0, 8, before=(trns_grey,)),
        ("png", "grey", "tRNS"),
    )
    trns_rgb = chunk(b"tRNS", struct.pack(">HHH", 0x10, 0x20, 0x30))
    add("trns-rgb.png", still(64, 48, 2, 8, before=(trns_rgb,)), ("png", "rgb", "tRNS"))
    add(
        "interlaced-rgb-8bit.png",
        still(17, 9, 2, 8, interlace=True),
        ("png", "rgb", "8-bit", "Adam7"),
    )
    add(
        "interlaced-palette-4bit.png",
        still(19, 13, 3, 4, interlace=True, before=(palette_chunk(16),)),
        ("png", "palette", "4-bit", "Adam7"),
    )
    add(
        "interlaced-rgba-16bit.png",
        still(13, 9, 6, 16, interlace=True),
        ("png", "rgba", "16-bit", "Adam7"),
    )
    add("odd-1x1.png", still(1, 1, 2, 8), ("png", "rgb", "8-bit", "1x1"))
    add("odd-1x17.png", still(1, 17, 0, 8), ("png", "grey", "8-bit", "1x17"))
    add("odd-17x1.png", still(17, 1, 2, 8), ("png", "rgb", "8-bit", "17x1"))
    add("odd-13x7.png", still(13, 7, 6, 8), ("png", "rgba", "8-bit", "13x7"))
    for name, label, profile in (
        ("icc-srgb.png", "OpenCDR sRGB", icc.srgb()),
        ("icc-display-p3.png", "OpenCDR Display P3", icc.display_p3()),
        ("icc-adobe-rgb.png", "OpenCDR Adobe RGB", icc.adobe_rgb()),
    ):
        before = (iccp_chunk(label, profile),)
        add(
            name,
            still(64, 48, 2, 8, before=before),
            ("png", "rgb", "8-bit", "iCCP", label),
        )
    add(
        "exif-orientation-6.png",
        still(64, 48, 2, 8, before=(exif_chunk(exif.tiff_exif(orientation=6)),)),
        ("png", "eXIf", "orientation-6"),
    )
    add(
        "exif-unicode.png",
        still(
            64, 48, 2, 8, before=(exif_chunk(exif.tiff_exif(text=exif.default_text())),)
        ),
        ("png", "eXIf", "UserComment", "UNICODE", "XPTitle"),
    )
    return out
