"""BMP builders, truncation and lying-header families. More BMP families: bmp_more.py."""

from __future__ import annotations

import struct

from .core import Variant, le32, mk

OOB = "heap-out-of-bounds-read"
DIM = "dimension-integer-overflow"
CODE = "codec-state-confusion"
CC = "container-chunk-overflow"
PALETTE4 = bytes([0, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0])


def info_header(
    w=4, h=4, bpp=8, comp=0, size=0, clrused=4, clrimp=0, planes=1, hdr=40
) -> bytes:
    return struct.pack(
        "<IiiHHIIiiII", hdr, w, h, planes, bpp, comp, size, 2835, 2835, clrused, clrimp
    )


def file_header(total: int, offset: int, magic: bytes = b"BM") -> bytes:
    return magic + le32(total) + le32(0) + le32(offset)


def bmp(
    dib: bytes | None = None,
    palette: bytes = PALETTE4,
    gap: bytes = b"",
    pixels: bytes | None = None,
    size: int | None = None,
    offset: int | None = None,
    magic: bytes = b"BM",
) -> bytes:
    """File header, DIB header, palette, a gap (where metadata can hide), pixel array."""
    dib = info_header() if dib is None else dib
    pix = (
        bytes((x + y) % 4 for y in range(4) for x in range(4))
        if pixels is None
        else pixels
    )
    gap = gap + bytes(-len(gap) % 4)
    body = dib + palette + gap
    start = 14 + len(body)
    total = start + len(pix) if size is None else size
    return file_header(total, start if offset is None else offset, magic) + body + pix


def base_bmp(c: bytes) -> bytes:
    return bmp(gap=c)


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    return bmp(gap=payload)


def with_xmp(c: bytes, packet: bytes) -> bytes:
    return bmp(gap=packet)


def _trunc_rows() -> list[tuple[str, str, object]]:
    def cut(n: int):
        return lambda c: base_bmp(c)[:n]

    return [
        ("file-header-partial", "cut inside the 14-byte file header", cut(7)),
        ("file-header-only", "file header and nothing else", cut(14)),
        ("dib-size-partial", "cut inside the DIB header size field", cut(14 + 2)),
        ("dib-partial", "cut inside the DIB header", cut(14 + 20)),
        ("after-dib", "stops after the DIB header, palette missing", cut(14 + 40)),
        ("palette-partial", "cut inside the palette", cut(14 + 40 + 8)),
        (
            "after-palette-gap-partial",
            "cut inside the gap holding the canary",
            cut(14 + 40 + 16 + 10),
        ),
        ("pixels-missing", "all headers, no pixel array", lambda c: base_bmp(c)[:-16]),
        ("pixels-half", "half of the pixel array", lambda c: base_bmp(c)[:-8]),
        ("last-row-short", "last pixel row one byte short", lambda c: base_bmp(c)[:-1]),
    ]


def _lying_rows() -> list[tuple[str, str, str, str, object]]:
    def dib(**kw):
        return lambda c: bmp(info_header(**kw), gap=c)

    return [
        (
            "file-size-zero",
            "file size field 0",
            CC,
            "either",
            lambda c: bmp(gap=c, size=0),
        ),
        (
            "file-size-u32-max",
            "file size field 0xFFFFFFFF",
            CC,
            "either",
            lambda c: bmp(gap=c, size=0xFFFFFFFF),
        ),
        (
            "pixel-offset-zero",
            "pixel array offset 0",
            CC,
            "rejected",
            lambda c: bmp(gap=c, offset=0),
        ),
        (
            "pixel-offset-inside-header",
            "pixel array offset 10, inside the file header",
            CC,
            "rejected",
            lambda c: bmp(gap=c, offset=10),
        ),
        (
            "pixel-offset-past-file",
            "pixel array offset beyond the end of the file",
            OOB,
            "rejected",
            lambda c: bmp(gap=c, offset=0x7FFFFFF0),
        ),
        (
            "pixel-offset-u32-max",
            "pixel array offset 0xFFFFFFFF",
            OOB,
            "rejected",
            lambda c: bmp(gap=c, offset=0xFFFFFFFF),
        ),
        ("dib-size-zero", "DIB header size 0", CC, "rejected", dib(hdr=0)),
        ("dib-size-one", "DIB header size 1", CC, "rejected", dib(hdr=1)),
        (
            "dib-size-u32-max",
            "DIB header size 0xFFFFFFFF",
            CC,
            "rejected",
            dib(hdr=0xFFFFFFFF),
        ),
        ("dib-size-41", "DIB header size 41", CC, "rejected", dib(hdr=41)),
        ("width-zero", "width 0", DIM, "rejected", dib(w=0)),
        ("height-zero", "height 0", DIM, "rejected", dib(h=0)),
        ("width-negative", "width -1", DIM, "rejected", dib(w=-1)),
        ("width-int-min", "width -2^31", DIM, "rejected", dib(w=-(2**31))),
        (
            "height-int-min",
            "height -2^31 (abs overflows)",
            DIM,
            "rejected",
            dib(h=-(2**31)),
        ),
        ("width-int-max", "width 2^31-1", DIM, "rejected", dib(w=2**31 - 1)),
        ("height-int-max", "height 2^31-1", DIM, "rejected", dib(h=2**31 - 1)),
        (
            "area-wraps-u32-32bpp",
            "65536x65536 at 32 bpp (row bytes * height wraps)",
            DIM,
            "rejected",
            dib(w=65536, h=65536, bpp=32, clrused=0),
        ),
        (
            "row-bytes-wrap-24bpp",
            "width 0x55555556 at 24 bpp wraps the row size",
            DIM,
            "rejected",
            dib(w=0x55555556, h=1, bpp=24, clrused=0),
        ),
        ("bpp-zero", "0 bits per pixel", OOB, "rejected", dib(bpp=0)),
        ("bpp-3", "3 bits per pixel", OOB, "rejected", dib(bpp=3)),
        ("bpp-33", "33 bits per pixel", OOB, "rejected", dib(bpp=33)),
        ("bpp-65535", "65535 bits per pixel", OOB, "rejected", dib(bpp=65535)),
        ("planes-zero", "planes 0", CODE, "rejected", dib(planes=0)),
        ("planes-2", "planes 2", CODE, "rejected", dib(planes=2)),
        ("compression-99", "unknown compression 99", CODE, "rejected", dib(comp=99)),
        (
            "colours-used-300-of-8bpp",
            "palette count 300 at 8 bpp",
            OOB,
            "rejected",
            dib(clrused=300),
        ),
        (
            "colours-used-u32-max",
            "palette count 0xFFFFFFFF",
            OOB,
            "rejected",
            dib(clrused=0xFFFFFFFF),
        ),
        (
            "colours-used-256-palette-missing",
            "256 colours declared, 4 present (palette overlaps the pixels)",
            OOB,
            "rejected",
            dib(clrused=256),
        ),
        (
            "colours-used-0-at-24bpp-with-palette",
            "24 bpp with a stray palette count",
            CODE,
            "either",
            dib(bpp=24, clrused=4),
        ),
        (
            "image-size-u32-max",
            "image size field 0xFFFFFFFF",
            OOB,
            "either",
            dib(size=0xFFFFFFFF),
        ),
        (
            "image-size-smaller-than-pixels",
            "image size 1 with 16 pixel bytes",
            OOB,
            "either",
            dib(size=1),
        ),
        (
            "rle8-compression-with-4bpp",
            "RLE8 compression flag on a 4 bpp image",
            CODE,
            "rejected",
            dib(bpp=4, comp=1),
        ),
        (
            "rle4-compression-with-8bpp",
            "RLE4 compression flag on an 8 bpp image",
            CODE,
            "rejected",
            dib(bpp=8, comp=2),
        ),
        (
            "bitfields-masks-zero",
            "BI_BITFIELDS with all masks 0 at 32 bpp",
            CODE,
            "rejected",
            lambda c: bmp(
                info_header(bpp=32, comp=3, clrused=0),
                palette=bytes(12),
                gap=c,
                pixels=bytes(64),
            ),
        ),
        (
            "bitfields-masks-overlap",
            "BI_BITFIELDS with every mask 0xFFFFFFFF",
            CODE,
            "rejected",
            lambda c: bmp(
                info_header(bpp=32, comp=3, clrused=0),
                palette=le32(0xFFFFFFFF) * 3,
                gap=c,
                pixels=bytes(64),
            ),
        ),
        (
            "bi-png-with-garbage",
            "BI_PNG compression over bytes that are not a PNG",
            CODE,
            "rejected",
            lambda c: bmp(
                info_header(bpp=0, comp=5, clrused=0),
                palette=b"",
                gap=c,
                pixels=b"not a png " * 4,
            ),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk("bmp", "truncation", n, f"BMP truncated: {t}", OOB, "either", b)
        for n, t, b in _trunc_rows()
    ]
    out += [
        mk("bmp", "lying-header", n, f"BMP lying structure: {t}", bug, ex, b)
        for n, t, bug, ex, b in _lying_rows()
    ]
    return out
