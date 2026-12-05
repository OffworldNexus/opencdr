"""APNG builders and the animated-PNG hostile families (frame bombs, fcTL lies, sequence lies)."""

from __future__ import annotations

from .core import Variant, be16, be32, mk, zlib_stored, zlib_zero_run
from .png import (
    CHUNK,
    DIM,
    MIB,
    OOB,
    SIG,
    chunk,
    gray_rows,
    idat,
    ihdr,
    img,
    itxt,
    text,
    tx,
)


def actl(frames: int, plays: int = 0) -> bytes:
    return chunk(b"acTL", be32(frames) + be32(plays))


def fctl(seq, w=8, h=8, x=0, y=0, dn=1, dd=10, dispose=0, blend=0) -> bytes:
    body = be32(seq) + be32(w) + be32(h) + be32(x) + be32(y)
    return chunk(b"fcTL", body + be16(dn) + be16(dd) + bytes([dispose, blend]))


def fdat(seq: int, z: bytes | None = None) -> bytes:
    return chunk(b"fdAT", be32(seq) + (zlib_stored(gray_rows()) if z is None else z))


def two_frames(c: bytes, **kw) -> bytes:
    return img(ihdr(), tx(c), actl(2), fctl(0), idat(), fctl(1, **kw), fdat(2))


def base_apng(c: bytes) -> bytes:
    return two_frames(c)


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    utf8 = any(k in slug for k in ("bidi", "utf8", "terminal"))
    meta = itxt(b"Description", payload) if utf8 else text(b"Description", payload)
    return img(ihdr(), meta, actl(2), fctl(0), idat(), fctl(1), fdat(2))


def with_xmp(c: bytes, packet: bytes) -> bytes:
    meta = itxt(b"XML:com.adobe.xmp", packet)
    return img(ihdr(), meta, actl(2), fctl(0), idat(), fctl(1), fdat(2))


def _one_pixel_frames(n: int, c: bytes) -> bytes:
    z = zlib_stored(b"\x00\x80")
    parts = [ihdr(1, 1), tx(c), actl(n), fctl(0, 1, 1, dn=0), chunk(b"IDAT", z)]
    parts += [fctl(2 * i - 1, 1, 1, dn=0) + fdat(2 * i, z) for i in range(1, n)]
    return img(*parts)


def _rows() -> list[tuple[str, str, str, str, object]]:
    """(name, title, bug_class, expect, build)"""
    z = lambda c: tx(c)
    return [
        (
            "truncated-in-actl",
            "cut inside acTL",
            OOB,
            "either",
            lambda c: two_frames(c)[: len(SIG) + 25 + len(tx(c)) + 14],
        ),
        (
            "truncated-in-first-fctl",
            "cut inside the first fcTL",
            OOB,
            "either",
            lambda c: SIG + ihdr() + tx(c) + actl(2) + fctl(0)[:20],
        ),
        (
            "truncated-after-default-frame",
            "default image complete, second frame absent, no IEND",
            OOB,
            "either",
            lambda c: SIG + ihdr() + tx(c) + actl(2) + fctl(0) + idat(),
        ),
        (
            "truncated-in-fdat",
            "cut inside the second frame's fdAT",
            OOB,
            "either",
            lambda c: (
                SIG
                + ihdr()
                + tx(c)
                + actl(2)
                + fctl(0)
                + idat()
                + fctl(1)
                + fdat(2)[:30]
            ),
        ),
        (
            "truncated-no-iend",
            "all frames present, no IEND",
            OOB,
            "either",
            lambda c: (
                SIG + ihdr() + tx(c) + actl(2) + fctl(0) + idat() + fctl(1) + fdat(2)
            ),
        ),
        (
            "frames-declared-100000-present-2",
            "acTL declares 100000 frames, two exist",
            "decompression-bomb",
            "either",
            lambda c: img(
                ihdr(), tx(c), actl(100000), fctl(0), idat(), fctl(1), fdat(2)
            ),
        ),
        (
            "frames-declared-zero",
            "acTL declares 0 frames",
            DIM,
            "either",
            lambda c: img(ihdr(), tx(c), actl(0), fctl(0), idat()),
        ),
        (
            "frames-declared-u32-max",
            "acTL declares 0xFFFFFFFF frames",
            DIM,
            "either",
            lambda c: img(
                ihdr(), tx(c), actl(0xFFFFFFFF), fctl(0), idat(), fctl(1), fdat(2)
            ),
        ),
        (
            "plays-u32-max-zero-delay",
            "0xFFFFFFFF plays, delay 0/0",
            "decompression-bomb",
            "either",
            lambda c: img(
                ihdr(),
                tx(c),
                actl(2, 0xFFFFFFFF),
                fctl(0, dn=0, dd=0),
                idat(),
                fctl(1, dn=0, dd=0),
                fdat(2),
            ),
        ),
        (
            "frames-declared-1-present-2",
            "acTL declares 1 frame, two exist",
            OOB,
            "either",
            lambda c: img(ihdr(), tx(c), actl(1), fctl(0), idat(), fctl(1), fdat(2)),
        ),
        (
            "fctl-zero-size",
            "fcTL width and height 0",
            DIM,
            "rejected",
            lambda c: two_frames(c, w=0, h=0),
        ),
        (
            "fctl-size-u32-max",
            "fcTL width and height 0xFFFFFFFF",
            DIM,
            "rejected",
            lambda c: two_frames(c, w=0xFFFFFFFF, h=0xFFFFFFFF),
        ),
        (
            "fctl-offset-wraps-u32",
            "fcTL x offset 0xFFFFFFFC with width 8",
            DIM,
            "rejected",
            lambda c: two_frames(c, x=0xFFFFFFFC),
        ),
        (
            "fctl-offset-beyond-canvas",
            "fcTL offset 100000,100000 on an 8x8 canvas",
            OOB,
            "rejected",
            lambda c: two_frames(c, x=100000, y=100000),
        ),
        (
            "fctl-sequence-out-of-order",
            "sequence numbers 0, 7, 3",
            CHUNK,
            "rejected",
            lambda c: img(ihdr(), tx(c), actl(2), fctl(0), idat(), fctl(7), fdat(3)),
        ),
        (
            "fctl-sequence-duplicate",
            "sequence number 1 used twice",
            CHUNK,
            "rejected",
            lambda c: img(ihdr(), tx(c), actl(2), fctl(0), idat(), fctl(1), fdat(1)),
        ),
        (
            "fdat-before-fctl",
            "fdAT with no fcTL before it",
            CHUNK,
            "rejected",
            lambda c: img(ihdr(), tx(c), actl(2), fctl(0), idat(), fdat(1)),
        ),
        (
            "dispose-op-7",
            "fcTL dispose_op 7",
            "codec-state-confusion",
            "rejected",
            lambda c: two_frames(c, dispose=7),
        ),
        (
            "blend-op-9",
            "fcTL blend_op 9",
            "codec-state-confusion",
            "rejected",
            lambda c: two_frames(c, blend=9),
        ),
        (
            "delay-denominator-zero",
            "fcTL delay denominator 0",
            "codec-state-confusion",
            "either",
            lambda c: two_frames(c, dn=65535, dd=0),
        ),
        (
            "fdat-length-2",
            "fdAT shorter than its sequence number",
            CHUNK,
            "rejected",
            lambda c: img(
                ihdr(),
                tx(c),
                actl(2),
                fctl(0),
                idat(),
                fctl(1),
                chunk(b"fdAT", b"\0\0"),
            ),
        ),
        (
            "fdat-fewer-rows",
            "frame data with 3 of 8 rows",
            OOB,
            "either",
            lambda c: img(
                ihdr(),
                tx(c),
                actl(2),
                fctl(0),
                idat(),
                fctl(1),
                fdat(2, zlib_stored(gray_rows(h=3))),
            ),
        ),
        (
            "frames-flood-20000-real",
            "20000 real 1x1 frames",
            "decompression-bomb",
            "either",
            lambda c: _one_pixel_frames(20000, c),
        ),
        (
            "frames-flood-full-canvas-1000",
            "1000 frames each declaring a 65535x65535 canvas",
            "pixel-flood",
            "either",
            lambda c: img(
                ihdr(65535, 65535),
                tx(c),
                actl(1000),
                fctl(0, 65535, 65535),
                idat(),
                *[fctl(2 * i - 1, 65535, 65535) + fdat(2 * i) for i in range(1, 1000)],
            ),
        ),
        (
            "fdat-256mib-zeros",
            "second frame inflates to 256 MiB",
            "decompression-bomb",
            "either",
            lambda c: img(
                ihdr(),
                tx(c),
                actl(2),
                fctl(0),
                idat(),
                fctl(1),
                fdat(2, zlib_zero_run(256 * MIB)),
            ),
        ),
        (
            "duplicate-actl",
            "two acTL chunks",
            CHUNK,
            "either",
            lambda c: img(
                ihdr(), tx(c), actl(2), actl(9), fctl(0), idat(), fctl(1), fdat(2)
            ),
        ),
        (
            "actl-after-idat",
            "acTL after the default image data",
            CHUNK,
            "either",
            lambda c: img(ihdr(), tx(c), fctl(0), idat(), actl(2), fctl(1), fdat(2)),
        ),
        (
            "two-fctl-in-a-row",
            "fcTL followed by another fcTL with no data",
            CHUNK,
            "either",
            lambda c: img(ihdr(), tx(c), actl(2), fctl(0), fctl(1), idat(), fdat(2)),
        ),
        (
            "idat-after-fdat",
            "IDAT after an fdAT",
            CHUNK,
            "rejected",
            lambda c: img(
                ihdr(), tx(c), actl(2), fctl(0), idat(), fctl(1), fdat(2), idat()
            ),
        ),
        (
            "default-image-not-in-animation",
            "IDAT before any fcTL, frames after",
            CHUNK,
            "either",
            lambda c: img(ihdr(), tx(c), actl(1), idat(), fctl(0), fdat(1)),
        ),
        (
            "chunk-after-iend",
            "tEXt with the canary after IEND",
            CHUNK,
            "either",
            lambda c: img(ihdr(), actl(2), fctl(0), idat(), fctl(1), fdat(2)) + z(c),
        ),
    ]


def variants() -> list[Variant]:
    return [
        mk("apng", "animation", n, f"APNG: {t}", bug, ex, b)
        for n, t, bug, ex, b in _rows()
    ]
