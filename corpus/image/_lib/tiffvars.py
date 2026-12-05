"""TIFF families: truncation, lying tags, IFD loops and floods, strip bombs."""

from __future__ import annotations

from .core import Variant, le16, le32, mk, zlib_zero_run
from .tifflib import (
    ASCII,
    BYTE,
    DESCRIPTION,
    EXIF_IFD,
    STRIP_OFFSETS,
    SUBIFDS,
    XMP_TAG,
    ascii_,
    base_tags,
    long,
    short,
    tiff,
)

OOB = "heap-out-of-bounds-read"
DIM = "dimension-integer-overflow"
CODE = "codec-state-confusion"
CC = "container-chunk-overflow"
LOOP = "recursion-bomb"
BOMB = "decompression-bomb"
IFD_END = 8 + 2 + 12 * 10 + 4


def base_tiff(c: bytes) -> bytes:
    return tiff(base_tags(c))


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    return tiff(base_tags(c, desc=payload))


def with_xmp(c: bytes, packet: bytes) -> bytes:
    tags = base_tags(c)
    tags[XMP_TAG] = (XMP_TAG, BYTE, len(packet), packet)
    return tiff(tags)


def mod(*changes, drop=(), **kw):
    """Base TIFF with some tags replaced or dropped, and tiff() arguments passed through."""

    def build(c: bytes) -> bytes:
        tags = base_tags(c)
        for t in changes:
            tags[t[0]] = t
        for tag in drop:
            tags.pop(tag, None)
        return tiff(tags, **kw)

    return build


def _trunc_rows() -> list[tuple[str, str, object]]:
    def cut(n: int):
        return lambda c: base_tiff(c)[:n]

    return [
        ("header-partial", "cut inside the 8-byte header", cut(4)),
        ("header-only", "header pointing to an IFD that is not there", cut(8)),
        ("ifd-count-partial", "cut inside the IFD entry count", cut(9)),
        ("ifd-entries-partial", "cut inside the IFD entries", cut(8 + 2 + 50)),
        (
            "ifd-next-offset-missing",
            "IFD entries complete, next-IFD offset missing",
            cut(IFD_END - 4),
        ),
        (
            "values-partial",
            "cut inside the out-of-line values (ImageDescription)",
            cut(IFD_END + 10),
        ),
        ("strip-missing", "all tags, no strip data", lambda c: base_tiff(c)[:-64]),
        ("strip-half", "half of the strip data", lambda c: base_tiff(c)[:-32]),
        (
            "strip-one-byte-short",
            "strip data one byte short",
            lambda c: base_tiff(c)[:-1],
        ),
    ]


def _lying_rows() -> list[tuple[str, str, str, str, object]]:
    s = short
    return [
        ("width-zero", "ImageWidth 0", DIM, "rejected", mod(long(256, 0))),
        ("height-zero", "ImageLength 0", DIM, "rejected", mod(long(257, 0))),
        (
            "width-u32-max",
            "ImageWidth 0xFFFFFFFF",
            DIM,
            "rejected",
            mod(long(256, 0xFFFFFFFF)),
        ),
        (
            "height-u32-max",
            "ImageLength 0xFFFFFFFF",
            DIM,
            "rejected",
            mod(long(257, 0xFFFFFFFF)),
        ),
        (
            "area-wraps-u32",
            "65536x65536 at 8 bits (area wraps a 32-bit multiply)",
            DIM,
            "rejected",
            mod(long(256, 65536), long(257, 65536), long(278, 65536)),
        ),
        (
            "dims-65535-tiny-strip",
            "65535x65535 over a 64-byte strip",
            "pixel-flood",
            "rejected",
            mod(long(256, 65535), long(257, 65535), long(278, 65535)),
        ),
        ("bits-per-sample-0", "BitsPerSample 0", OOB, "rejected", mod(s(258, 0))),
        ("bits-per-sample-17", "BitsPerSample 17", OOB, "rejected", mod(s(258, 17))),
        (
            "bits-per-sample-65535",
            "BitsPerSample 65535",
            OOB,
            "rejected",
            mod(s(258, 65535)),
        ),
        ("samples-per-pixel-0", "SamplesPerPixel 0", DIM, "rejected", mod(s(277, 0))),
        (
            "samples-per-pixel-65535",
            "SamplesPerPixel 65535",
            DIM,
            "rejected",
            mod(s(277, 65535)),
        ),
        (
            "compression-0xffff",
            "unknown Compression 0xFFFF",
            CODE,
            "rejected",
            mod(s(259, 0xFFFF)),
        ),
        (
            "photometric-99",
            "PhotometricInterpretation 99",
            CODE,
            "rejected",
            mod(s(262, 99)),
        ),
        ("planar-config-9", "PlanarConfiguration 9", CODE, "rejected", mod(s(284, 9))),
        ("orientation-99", "Orientation 99", CODE, "either", mod(s(274, 99))),
        ("rows-per-strip-0", "RowsPerStrip 0", DIM, "rejected", mod(long(278, 0))),
        (
            "rows-per-strip-u32-max",
            "RowsPerStrip 0xFFFFFFFF",
            DIM,
            "either",
            mod(long(278, 0xFFFFFFFF)),
        ),
        (
            "strip-offset-past-eof",
            "StripOffsets 0x7FFFFFF0",
            OOB,
            "rejected",
            mod(long(STRIP_OFFSETS, 0x7FFFFFF0)),
        ),
        (
            "strip-byte-count-u32-max",
            "StripByteCounts 0xFFFFFFFF",
            OOB,
            "rejected",
            mod(long(279, 0xFFFFFFFF)),
        ),
        (
            "strip-offset-plus-count-wraps",
            "offset 0xFFFFFFF0 plus count 0x20 wraps a 32-bit add",
            OOB,
            "rejected",
            mod(long(STRIP_OFFSETS, 0xFFFFFFF0), long(279, 0x20)),
        ),
        (
            "strip-byte-count-zero",
            "StripByteCounts 0",
            OOB,
            "rejected",
            mod(long(279, 0)),
        ),
        (
            "ifd-offset-past-file",
            "header IFD offset 0x7FFFFFF0",
            OOB,
            "rejected",
            mod(ifd_offset=0x7FFFFFF0),
        ),
        ("ifd-offset-zero", "header IFD offset 0", CC, "rejected", mod(ifd_offset=0)),
        (
            "ifd-offset-inside-header",
            "header IFD offset 4",
            CC,
            "rejected",
            mod(ifd_offset=4),
        ),
        (
            "ifd-offset-u32-max",
            "header IFD offset 0xFFFFFFFF",
            OOB,
            "rejected",
            mod(ifd_offset=0xFFFFFFFF),
        ),
        (
            "ifd-entry-count-0xffff",
            "IFD declares 65535 entries, 10 exist (entry count never checked against the file)",
            "heap-out-of-bounds-read",
            "rejected",
            mod(declared_count=0xFFFF),
        ),
        (
            "ifd-entry-count-zero",
            "IFD declares 0 entries",
            CC,
            "rejected",
            mod(declared_count=0),
        ),
        (
            "tag-count-u32-max",
            "ImageDescription count 0xFFFFFFFF",
            OOB,
            "rejected",
            mod((DESCRIPTION, ASCII, 0xFFFFFFFF, b"x" * 24)),
        ),
        (
            "tag-offset-past-file",
            "ImageDescription whose out-of-line offset is beyond the file",
            OOB,
            "rejected",
            lambda c: _desc_offset_past(c),
        ),
        (
            "tag-type-99",
            "tag with field type 99",
            CODE,
            "either",
            mod((DESCRIPTION, 99, 1, b"\0\0\0\0")),
        ),
        (
            "tag-type-0",
            "tag with field type 0",
            CODE,
            "either",
            mod((DESCRIPTION, 0, 1, b"\0\0\0\0")),
        ),
        (
            "tile-and-strip-both",
            "tile tags next to strip tags, tile size 0",
            CODE,
            "rejected",
            mod(long(322, 0), long(323, 0), long(324, 8), long(325, 64)),
        ),
        (
            "tile-count-huge",
            "tiles 1x1 over a 65535x65535 image with one offset",
            "pixel-flood",
            "rejected",
            mod(
                long(256, 65535),
                long(257, 65535),
                long(322, 1),
                long(323, 1),
                long(324, 8),
                long(325, 64),
            ),
        ),
        (
            "ycbcr-subsampling-0-0",
            "YCbCr with subsampling 0,0",
            DIM,
            "rejected",
            mod(s(262, 6), (530, 3, 2, le16(0) + le16(0)), s(277, 3)),
        ),
        (
            "subifd-pointer-past-file",
            "SubIFDs pointer 0x7FFFFFF0",
            OOB,
            "rejected",
            mod(long(SUBIFDS, 0x7FFFFFF0)),
        ),
        (
            "bigtiff-offset-size-lie",
            "BigTIFF header with a 2^60 IFD offset",
            OOB,
            "rejected",
            lambda c: (
                b"II+\0" + le16(8) + le16(0) + le32(0xFFFFFFF0) + le32(0x0FFFFFFF) + c
            ),
        ),
        (
            "magic-43-with-classic-body",
            "BigTIFF magic over a classic TIFF body",
            CODE,
            "rejected",
            lambda c: b"II+\0" + base_tiff(c)[4:],
        ),
    ]


def _desc_offset_past(c: bytes) -> bytes:
    data = bytearray(tiff(base_tags(c)))
    for i in range(10, 10 + 12 * 10, 12):
        if data[i : i + 2] == le16(DESCRIPTION):
            data[i + 8 : i + 12] = le32(0x7FFFFFF0)
    return bytes(data)


SIDE = 16384


def _deflate_bomb(c: bytes) -> bytes:
    z = zlib_zero_run(SIDE * SIDE)
    tags = base_tags(c)
    tags.update(
        {
            256: long(256, SIDE),
            257: long(257, SIDE),
            278: long(278, SIDE),
            259: short(259, 8),
            279: long(279, len(z)),
        }
    )
    return tiff(tags, strips=z)


def _packbits_bomb(c: bytes) -> bytes:
    rows = 4096
    data = (b"\x81\x00" * (SIDE // 128)) * rows
    tags = base_tags(c)
    tags.update(
        {
            256: long(256, SIDE),
            257: long(257, rows),
            278: long(278, rows),
            259: short(259, 32773),
            279: long(279, len(data)),
        }
    )
    return tiff(tags, strips=data)


def _chain(c: bytes, n: int) -> bytes:
    first = len(tiff(base_tags(c)))
    chain = b"".join(
        le16(0) + le32(first + 6 * (i + 1) if i + 1 < n else 0) for i in range(n)
    )
    return tiff(base_tags(c), next_ifd=first, tail=chain)


def _bombs() -> list[tuple[str, str, str, object]]:
    return [
        (
            "deflate-strip-256mib",
            "Deflate strip inflating to 256 MiB from about 260 KB",
            BOMB,
            _deflate_bomb,
        ),
        (
            "packbits-strip-64mib",
            "PackBits strip of 128-pixel runs expanding to 64 MiB",
            BOMB,
            _packbits_bomb,
        ),
        (
            "flood-100000x100000-short-strip",
            "100000x100000 grey declared, 64 bytes present",
            "pixel-flood",
            mod(long(256, 100000), long(257, 100000), long(278, 100000)),
        ),
        (
            "ifd-chain-flood-100000",
            "100000 chained empty IFDs",
            LOOP,
            lambda c: _chain(c, 100000),
        ),
        (
            "ifd-entries-65535-real",
            "an IFD with 65535 real entries",
            LOOP,
            lambda c: tiff(
                [short(256 + (i % 100), 8) for i in range(65534)]
                + [ascii_(DESCRIPTION, c)]
            ),
        ),
        (
            "ifd-next-self",
            "next-IFD offset pointing at IFD0 itself",
            LOOP,
            mod(next_ifd=8),
        ),
        (
            "ifd-two-cycle",
            "IFD0 and IFD1 pointing at each other",
            LOOP,
            lambda c: _two_cycle(c),
        ),
        ("subifds-self", "SubIFDs pointer back to IFD0", LOOP, mod(long(SUBIFDS, 8))),
        (
            "exif-ifd-self",
            "Exif IFD pointer back to IFD0",
            LOOP,
            mod(long(EXIF_IFD, 8)),
        ),
    ]


def _two_cycle(c: bytes) -> bytes:
    first = len(tiff(base_tags(c)))
    return tiff(base_tags(c), next_ifd=first, tail=le16(0) + le32(8))


def variants() -> list[Variant]:
    out = [
        mk("tiff", "truncation", n, f"TIFF truncated: {t}", OOB, "either", b)
        for n, t, b in _trunc_rows()
    ]
    out += [
        mk("tiff", "lying-header", n, f"TIFF lying structure: {t}", bug, ex, b)
        for n, t, bug, ex, b in _lying_rows()
    ]
    out += [
        mk("tiff", "bomb", n, f"TIFF bomb: {t}", bug, "either", b)
        for n, t, bug, b in _bombs()
    ]
    return out
