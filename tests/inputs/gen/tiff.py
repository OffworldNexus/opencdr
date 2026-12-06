# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Stdlib TIFF writer for the generated set: baseline pages (raw, PackBits, LZW, Deflate; grey, RGB, palette,
16-bit grey, CMYK, orientation 6, ICC) and multi-page files (2, 3 and 8 pages, mixed sizes, 16-bit, CMYK, 1-bit,
ICC on a page).

Format: TIFF 6.0 (little-endian, one strip per page). Compression 1 none, 5 LZW (MSB-first, early change),
8 Deflate (zlib stream), 32773 PackBits. The huge file is the LZW baseline at 65500 x 2: its width is a LONG.
"""

from __future__ import annotations

import struct
import zlib
from collections.abc import Sequence

import gif
import icc
import lzw
import png
from common import Item, ramp, synth
from exif import PAYLOAD, Entry, Unit, long_, short, undefined, write_units
from huge import HUGE_TIFF

GEN = "gen/tiff.py (stdlib)"
NONE, LZW, DEFLATE, PACKBITS = 1, 5, 8, 32773
Page = tuple[tuple[Entry, ...], bytes]


def packbits(data: bytes) -> bytes:
    out = bytearray()
    i, n = 0, len(data)
    while i < n:
        run = 1
        while i + run < n and run < 128 and data[i + run] == data[i]:
            run += 1
        if run >= 2:
            out += bytes((257 - run, data[i]))
            i += run
            continue
        k = i
        while k < n and k - i < 128 and not (k + 1 < n and data[k + 1] == data[k]):
            k += 1
        out += bytes((k - i - 1,)) + data[i:k]
        i = k
    return bytes(out)


def _compress(data: bytes, comp: int) -> bytes:
    if comp == LZW:
        return lzw.encode(data, 8, msb=True, early=True)
    if comp == DEFLATE:
        return zlib.compress(data, 9)
    if comp == PACKBITS:
        return packbits(data)
    return data


def page(
    width: int,
    height: int,
    *,
    spp: int,
    bps: int,
    photometric: int,
    comp: int,
    strip: bytes,
    extra: Sequence[Entry] = (),
    multi: bool = False,
) -> Page:
    """The tags of one page (strip offsets are added by the writer) and its compressed strip."""
    entries = [
        long_(256, width),
        long_(257, height),
        short(258, *([bps] * spp)),
        short(259, comp),
        short(262, photometric),
        short(277, spp),
        long_(278, height),
        long_(279, len(strip)),
        short(284, 1),
        short(339, *([1] * spp)),
        *extra,
    ]
    if multi:
        entries.append(long_(254, 2))
    return tuple(sorted(entries, key=lambda e: e.tag)), strip


def tiff_file(pages: Sequence[Page]) -> bytes:
    units = [
        Unit(
            entries,
            links=((273, PAYLOAD),),
            payload=strip,
            next=i + 1 if i + 1 < len(pages) else None,
        )
        for i, (entries, strip) in enumerate(pages)
    ]
    return write_units(units)


def _colour_map(palette: Sequence[tuple[int, int, int]]) -> Entry:
    values = (
        [c[0] * 257 for c in palette]
        + [c[1] * 257 for c in palette]
        + [c[2] * 257 for c in palette]
    )
    return short(320, *values)


def _rgb_page(
    w: int, h: int, comp: int, extra: Sequence[Entry] = (), noise: int = 16
) -> Page:
    raw = synth(w, h, 3, noise=noise)
    return page(
        w,
        h,
        spp=3,
        bps=8,
        photometric=2,
        comp=comp,
        strip=_compress(raw, comp),
        extra=extra,
    )


def _grey_page(w: int, h: int, comp: int = NONE, *, multi: bool = False) -> Page:
    raw = synth(w, h, 1)
    return page(
        w,
        h,
        spp=1,
        bps=8,
        photometric=1,
        comp=comp,
        strip=_compress(raw, comp),
        multi=multi,
    )


def _bilevel_page(w: int, h: int, *, multi: bool = False) -> Page:
    idx = gif.indices(w, h, 2)
    strip = b"".join(png.pack(list(idx[y * w : (y + 1) * w]), 1) for y in range(h))
    return page(w, h, spp=1, bps=1, photometric=1, comp=NONE, strip=strip, multi=multi)


def _grey16_page(w: int, h: int, *, multi: bool = False) -> Page:
    values = [((x * 37 + y * 11) & 0xFF) * 257 for y in range(h) for x in range(w)]
    strip = struct.pack(f"<{len(values)}H", *values)
    return page(w, h, spp=1, bps=16, photometric=1, comp=NONE, strip=strip, multi=multi)


def _cmyk_page(w: int, h: int, *, multi: bool = False) -> Page:
    extra = (short(332, 1),)
    return page(
        w,
        h,
        spp=4,
        bps=8,
        photometric=5,
        comp=NONE,
        strip=synth(w, h, 4),
        extra=extra,
        multi=multi,
    )


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(Item(f"valid/tiff/{name}", data, "tiff", tuple(features), GEN))

    add(
        "raw-rgb8.tif",
        tiff_file([_rgb_page(64, 48, NONE)]),
        ("tiff", "raw", "rgb-8bit"),
    )
    add(
        "packbits-rgb8.tif",
        tiff_file([_rgb_page(64, 48, PACKBITS)]),
        ("tiff", "PackBits"),
    )
    huge_w, huge_h = HUGE_TIFF
    add(
        f"lzw-rgb8-huge-{huge_w}x{huge_h}.tif",
        tiff_file([_rgb_page(huge_w, huge_h, LZW, noise=0)]),
        ("tiff", "LZW", "rgb-8bit", "huge", f"{huge_w}x{huge_h}"),
    )
    add(
        "deflate-rgb8.tif",
        tiff_file([_rgb_page(64, 48, DEFLATE)]),
        ("tiff", "Deflate", "rgb-8bit"),
    )
    add("grey8.tif", tiff_file([_grey_page(64, 48)]), ("tiff", "grey", "8-bit"))
    add("rgb8.tif", tiff_file([_rgb_page(64, 48, NONE)]), ("tiff", "rgb", "8-bit"))
    pal = ramp(16)
    idx = gif.indices(64, 48, 16)
    strip = b"".join(png.pack(list(idx[y * 64 : (y + 1) * 64]), 4) for y in range(48))
    palette_page = page(
        64,
        48,
        spp=1,
        bps=4,
        photometric=3,
        comp=NONE,
        strip=strip,
        extra=(_colour_map(pal),),
    )
    add("palette-4bit.tif", tiff_file([palette_page]), ("tiff", "palette", "4-bit"))
    add("grey16.tif", tiff_file([_grey16_page(64, 48)]), ("tiff", "grey", "16-bit"))
    add("cmyk8.tif", tiff_file([_cmyk_page(64, 48)]), ("tiff", "CMYK", "8-bit"))
    orientation = (short(274, 6),)
    add(
        "orientation-6.tif",
        tiff_file([_rgb_page(64, 48, NONE, orientation)]),
        ("tiff", "orientation-6"),
    )
    icc_extra = (undefined(34675, icc.display_p3()),)
    add(
        "icc-display-p3.tif",
        tiff_file([_rgb_page(64, 48, NONE, icc_extra)]),
        ("tiff", "ICC", "Display P3"),
    )
    return out


def multipage_items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(
            Item(
                f"valid/tiff-multipage/{name}",
                data,
                "tiff-multipage",
                tuple(features),
                GEN,
            )
        )

    add(
        "pages-2.tif",
        tiff_file([_grey_page(32, 24, multi=True) for _ in range(2)]),
        ("tiff", "multi-page", "2-pages"),
    )
    add(
        "pages-3.tif",
        tiff_file([_grey_page(24, 16, multi=True) for _ in range(3)]),
        ("tiff", "multi-page", "3-pages"),
    )
    add(
        "pages-8.tif",
        tiff_file([_grey_page(16, 12, multi=True) for _ in range(8)]),
        ("tiff", "multi-page", "8-pages"),
    )
    sizes = ((40, 30), (16, 8), (24, 40))
    add(
        "mixed-sizes.tif",
        tiff_file([_grey_page(w, h, multi=True) for w, h in sizes]),
        ("tiff", "multi-page", "mixed-sizes"),
    )
    add(
        "lzw-pages.tif",
        tiff_file([_grey_page(32, 16, LZW, multi=True) for _ in range(3)]),
        ("tiff", "multi-page", "LZW"),
    )
    add(
        "deflate-pages.tif",
        tiff_file(
            [_rgb_page(32, 16, DEFLATE, extra=(long_(254, 2),)) for _ in range(3)]
        ),
        ("tiff", "multi-page", "Deflate"),
    )
    add(
        "grey16-pages.tif",
        tiff_file([_grey16_page(24, 12, multi=True) for _ in range(2)]),
        ("tiff", "multi-page", "16-bit-grey"),
    )
    add(
        "cmyk-pages.tif",
        tiff_file([_cmyk_page(20, 10, multi=True) for _ in range(2)]),
        ("tiff", "multi-page", "CMYK"),
    )
    add(
        "bilevel-1bit-page.tif",
        tiff_file([_bilevel_page(33, 9, multi=True) for _ in range(2)]),
        ("tiff", "multi-page", "1-bit"),
    )
    icc_page = _rgb_page(24, 16, NONE, (undefined(34675, icc.srgb()), long_(254, 2)))
    add(
        "icc-on-page.tif",
        tiff_file([icc_page, _grey_page(16, 8, multi=True)]),
        ("tiff", "multi-page", "ICC-on-page"),
    )
    return out
