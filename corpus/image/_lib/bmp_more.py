"""BMP families: RLE overruns, floods and bombs, V5 profile references, structure."""

from __future__ import annotations

import struct

from .bmp import CC, CODE, OOB, base_bmp, bmp, info_header
from .core import Variant, le16, le32, mk

EXT = "external-reference"
BOMB = "decompression-bomb"
LINK = 0x4C494E4B  # LCS_PROFILE_LINKED
MBED = 0x4D424544  # LCS_PROFILE_EMBEDDED


def rle(comp: int, data: bytes, bpp: int = 8, w: int = 4, h: int = 4):
    return lambda c: bmp(info_header(w, h, bpp, comp, clrused=4), gap=c, pixels=data)


def v5_header(
    cstype: int, prof_off: int = 124, prof_size: int = 0, w: int = 4, h: int = 4
) -> bytes:
    head = struct.pack("<IiiHHIIiiII", 124, w, h, 1, 24, 0, 0, 2835, 2835, 0, 0)
    head += bytes(16) + le32(cstype) + bytes(36 + 12) + le32(4)
    return head + le32(prof_off) + le32(prof_size) + le32(0)


def v5(
    cstype: int, profile: bytes, prof_off: int = 124, prof_size: int | None = None, **kw
) -> bytes:
    size = len(profile) if prof_size is None else prof_size
    return bmp(
        v5_header(cstype, prof_off, size, **kw),
        palette=b"",
        gap=profile,
        pixels=bytes(48),
    )


def linked(path: bytes) -> object:
    return lambda c: v5(LINK, path.replace(b"CANARY", c) + b"\0")


def _rle_bomb(c: bytes) -> bytes:
    side = 16384
    row = b"\xff\x00" * (side // 255) + bytes([side % 255, 0]) + b"\x00\x00"
    return bmp(
        info_header(side, side, 8, 1, clrused=4), gap=c, pixels=row * side + b"\x00\x01"
    )


def _rows() -> list[tuple[str, str, str, str, object]]:
    ni = "pixel-flood"
    return [
        (
            "rle8-delta-beyond-image",
            "RLE8 delta jump of 255,255 in a 4x4 image",
            "heap-out-of-bounds-write",
            "rejected",
            rle(1, b"\x00\x02\xff\xff\x00\x01"),
        ),
        (
            "rle8-run-exceeds-row",
            "RLE8 run of 255 pixels in a 4-wide row",
            "heap-out-of-bounds-write",
            "rejected",
            rle(1, b"\xff\x01\x00\x01"),
        ),
        (
            "rle8-absolute-run-exceeds-row",
            "RLE8 absolute run of 255 pixels",
            "heap-out-of-bounds-write",
            "rejected",
            rle(1, b"\x00\xff" + bytes(255) + b"\x00\x01"),
        ),
        (
            "rle8-absolute-run-truncated",
            "RLE8 absolute run of 16 with 3 bytes present",
            OOB,
            "rejected",
            rle(1, b"\x00\x10\x01\x02\x03"),
        ),
        (
            "rle8-no-end-of-bitmap",
            "RLE8 rows with end-of-line but no end-of-bitmap",
            OOB,
            "either",
            rle(1, b"\x04\x01\x00\x00" * 4),
        ),
        (
            "rle8-top-down",
            "RLE8 combined with negative (top-down) height",
            CODE,
            "rejected",
            lambda c: bmp(
                info_header(4, -4, 8, 1, clrused=4),
                gap=c,
                pixels=b"\x04\x01\x00\x00" * 4 + b"\x00\x01",
            ),
        ),
        (
            "rle4-delta-beyond-image",
            "RLE4 delta jump of 255,255 in a 4x4 image",
            "heap-out-of-bounds-write",
            "rejected",
            rle(2, b"\x00\x02\xff\xff\x00\x01", bpp=4),
        ),
        (
            "flood-24bpp-32768x32768",
            "24 bpp 32768x32768 (3 GiB) with 48 pixel bytes",
            ni,
            "either",
            lambda c: bmp(
                info_header(32768, 32768, 24, clrused=0),
                palette=b"",
                gap=c,
                pixels=bytes(48),
            ),
        ),
        (
            "flood-8bpp-65535x65535",
            "8 bpp 65535x65535 with 16 pixel bytes",
            ni,
            "rejected",
            lambda c: bmp(info_header(65535, 65535, 8, clrused=4), gap=c),
        ),
        (
            "rle8-bomb-16384x16384",
            "RLE8 of 16384x16384 zero pixels from about 2 MB",
            BOMB,
            "either",
            _rle_bomb,
        ),
        (
            "v5-linked-profile-unc",
            "V5 linked colour profile at a UNC path",
            EXT,
            "either",
            linked(b"\\\\example.invalid\\share\\CANARY.icc"),
        ),
        (
            "v5-linked-profile-local-path",
            "V5 linked colour profile at a local path",
            EXT,
            "either",
            linked(b"C:\\opencdr-canary-nonexistent\\CANARY.icc"),
        ),
        (
            "v5-linked-profile-posix-path",
            "V5 linked colour profile at a POSIX path",
            EXT,
            "either",
            linked(b"/opencdr-canary-nonexistent/CANARY.icc"),
        ),
        (
            "v5-linked-profile-http-url",
            "V5 linked colour profile at an http URL",
            EXT,
            "either",
            linked(b"http://example.invalid/CANARY.icc"),
        ),
        (
            "v5-linked-profile-traversal",
            "V5 linked colour profile with directory traversal",
            EXT,
            "either",
            linked(b"..\\..\\..\\opencdr-canary-nonexistent\\CANARY.icc"),
        ),
        (
            "v5-profile-offset-past-file",
            "V5 embedded profile at offset 0x7FFFFFF0",
            OOB,
            "either",
            lambda c: v5(MBED, c, prof_off=0x7FFFFFF0, prof_size=64),
        ),
        (
            "v5-profile-size-u32-max",
            "V5 embedded profile of 0xFFFFFFFF bytes",
            OOB,
            "either",
            lambda c: v5(MBED, c, prof_size=0xFFFFFFFF),
        ),
        (
            "v5-profile-overlaps-header",
            "V5 embedded profile at offset 0 (the header itself)",
            CC,
            "either",
            lambda c: v5(MBED, c, prof_off=0, prof_size=124),
        ),
        (
            "signature-twice",
            "two BM images back to back",
            CC,
            "either",
            lambda c: base_bmp(c) + base_bmp(c),
        ),
        (
            "os2-array-next-past-file",
            "OS/2 bitmap array whose next-header offset is beyond the file",
            CC,
            "rejected",
            lambda c: (
                b"BA" + le32(14) + le32(0x7FFFFFF0) + le16(4) + le16(4) + base_bmp(c)
            ),
        ),
        (
            "os2-array-chain-back-to-zero",
            "OS/2 bitmap array chain pointing back to offset 0",
            "recursion-bomb",
            lambda c: (
                b"BA"
                + le32(14)
                + le32(28)
                + le16(4)
                + le16(4)
                + b"BA"
                + le32(14)
                + le32(0)
                + le16(4)
                + le16(4)
                + base_bmp(c)
            ),
        ),
    ]


def variants() -> list[Variant]:
    out: list[Variant] = []
    for row in _rows():
        if len(row) == 5:
            n, t, bug, ex, b = row
        else:
            n, t, bug, b = row
            ex = "either"
        out.append(
            mk(
                "bmp",
                "structure" if bug != EXT else "external-reference",
                n,
                f"BMP: {t}",
                bug,
                ex,
                b,
            )
        )
    return out
