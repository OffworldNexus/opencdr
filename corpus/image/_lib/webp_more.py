"""WebP families: animation bombs, nesting, duplicated and misplaced chunks."""

from __future__ import annotations

from .core import Variant, le16, le24, le32, mk
from .tifflib import exif_block
from .webp import ANIM_FLAG, CC, DIM, EXIF_FLAG, ck, lossless, riff, vp8x

BOMB = "decompression-bomb"
LOOP = "recursion-bomb"


def anim(bg: int = 0, loops: int = 0) -> bytes:
    return ck(b"ANIM", le32(bg) + le16(loops))


def anmf(x=0, y=0, w=4, h=4, dur=100, flags=0, frame: bytes | None = None) -> bytes:
    head = (
        le24(x // 2)
        + le24(y // 2)
        + le24(w - 1)
        + le24(h - 1)
        + le24(dur)
        + bytes([flags])
    )
    return ck(b"ANMF", head + (lossless() if frame is None else frame))


def animated(
    c: bytes,
    *frames: bytes,
    canvas=(4, 4),
    flags: int = ANIM_FLAG,
    head: bytes | None = None,
) -> bytes:
    return riff(
        vp8x(flags, *canvas)
        + (anim() if head is None else head)
        + b"".join(frames)
        + ck(b"EXIF", exif_block(c))
    )


def _nested_anmf(depth: int) -> bytes:
    inner = lossless()
    for _ in range(depth):
        inner = anmf(frame=inner)
    return inner


def _riff_nest(c: bytes, depth: int) -> bytes:
    inner = riff(vp8x(EXIF_FLAG) + lossless() + ck(b"EXIF", exif_block(c)))
    for _ in range(depth):
        inner = riff(inner)
    return inner


def _bombs() -> list[tuple[str, str, str, object]]:
    one = lossless(w=1, h=1)
    big = lossless(w=16384, h=16384)
    return [
        (
            "anim-frames-flood-100000",
            "100000 one-pixel ANMF frames",
            BOMB,
            lambda c: animated(c, *[anmf(w=1, h=1, dur=0, frame=one)] * 100000),
        ),
        (
            "anim-full-canvas-frames-1000",
            "1000 frames each decoding 16384x16384 ARGB",
            "pixel-flood",
            lambda c: animated(
                c, *[anmf(w=16384, h=16384, frame=big)] * 1000, canvas=(16384, 16384)
            ),
        ),
        (
            "anim-loop-forever-zero-duration",
            "loop count 0 and zero-duration frames",
            BOMB,
            lambda c: animated(c, anmf(dur=0), anmf(dur=0), head=anim(0, 0)),
        ),
        (
            "anmf-nested-depth-64",
            "ANMF holding an ANMF holding an ANMF, 64 levels",
            LOOP,
            lambda c: animated(c, anmf(frame=_nested_anmf(64))),
        ),
        (
            "riff-nested-depth-64",
            "a RIFF/WEBP file inside a RIFF/WEBP chunk, 64 levels",
            LOOP,
            lambda c: _riff_nest(c, 64),
        ),
        (
            "exif-chunk-flood-20000",
            "20000 EXIF chunks carrying the canary",
            LOOP,
            lambda c: riff(vp8x(EXIF_FLAG) + lossless() + ck(b"EXIF", c) * 20000),
        ),
        (
            "exif-ifd-loop",
            "Exif IFD whose Exif pointer and next-IFD point back to IFD0",
            LOOP,
            lambda c: riff(
                vp8x(EXIF_FLAG) + lossless() + ck(b"EXIF", exif_block(c, looping=True))
            ),
        ),
        (
            "iccp-1mib",
            "1 MiB ICCP chunk",
            BOMB,
            lambda c: riff(vp8x(0x20) + ck(b"ICCP", c + bytes(1 << 20)) + lossless()),
        ),
    ]


def _structure() -> list[tuple[str, str, object]]:
    return [
        (
            "duplicate-vp8l",
            "two VP8L image chunks",
            lambda c: riff(
                vp8x() + lossless() + lossless(w=1, h=1) + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "duplicate-vp8x",
            "two VP8X chunks with different canvases",
            lambda c: riff(
                vp8x(EXIF_FLAG)
                + vp8x(EXIF_FLAG, 16383, 16383)
                + lossless()
                + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "vp8x-after-image",
            "VP8X after the image chunk",
            lambda c: riff(lossless() + vp8x(EXIF_FLAG) + ck(b"EXIF", exif_block(c))),
        ),
        (
            "anim-flag-without-anim-chunk",
            "animation flag set, no ANIM chunk",
            lambda c: riff(vp8x(ANIM_FLAG) + lossless() + ck(b"EXIF", exif_block(c))),
        ),
        ("anim-without-frames", "ANIM chunk and no ANMF chunk", lambda c: animated(c)),
        (
            "anmf-offset-beyond-canvas",
            "ANMF offset 2^25 on a 4x4 canvas",
            lambda c: animated(c, anmf(x=1 << 25, y=1 << 25)),
        ),
        (
            "anmf-size-exceeds-canvas",
            "ANMF 16384x16384 on a 4x4 canvas",
            lambda c: animated(
                c, anmf(w=16384, h=16384, frame=lossless(w=16384, h=16384))
            ),
        ),
        (
            "anmf-duration-max",
            "ANMF duration 2^24-1",
            lambda c: animated(c, anmf(dur=(1 << 24) - 1)),
        ),
        (
            "anmf-frame-size-differs-from-image",
            "ANMF says 4x4, VP8L says 1x1",
            lambda c: animated(c, anmf(frame=lossless(w=1, h=1))),
        ),
        (
            "anmf-without-animation-flag",
            "ANMF chunk in a file without the animation flag",
            lambda c: riff(vp8x(EXIF_FLAG) + anmf() + ck(b"EXIF", exif_block(c))),
        ),
        (
            "unknown-chunk-huge-size",
            "unknown chunk after the image declaring 0x7FFFFFF0 bytes",
            lambda c: riff(
                vp8x(EXIF_FLAG) + lossless() + ck(b"ZZZZ", c, length=0x7FFFFFF0)
            ),
        ),
        (
            "canvas-width-height-product-2pow48",
            "canvas 2^24 x 2^24 in an animation",
            lambda c: animated(c, anmf(), canvas=(1 << 24, 1 << 24)),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk("webp", "bomb", n, f"WebP bomb: {t}", bug, "either", b)
        for n, t, bug, b in _bombs()
    ]
    out += [
        mk(
            "webp",
            "chunk-structure",
            n,
            f"WebP chunk structure: {t}",
            CC if "canvas" not in n else DIM,
            "either",
            b,
        )
        for n, t, b in _structure()
    ]
    return out
