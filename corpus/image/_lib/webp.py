"""WebP (RIFF + VP8L) builders, truncation, lying-header and prefix-code families."""

from __future__ import annotations

from .core import BitWriter, Variant, canonical_codes, le16, le24, le32, mk
from .tifflib import exif_block

OOB = "heap-out-of-bounds-read"
DIM = "dimension-integer-overflow"
CODE = "codec-state-confusion"
CC = "container-chunk-overflow"
TABLE = "table-oversubscription"
EXIF_FLAG, XMP_FLAG, ANIM_FLAG, ALPHA_FLAG, ICC_FLAG = 0x08, 0x04, 0x02, 0x10, 0x20


def ck(
    fourcc: bytes, data: bytes, length: int | None = None, pad: bool = True
) -> bytes:
    n = len(data) if length is None else length
    return fourcc + le32(n) + data + (b"\0" if pad and len(data) % 2 else b"")


def riff(body: bytes, size: int | None = None) -> bytes:
    return b"RIFF" + le32(4 + len(body) if size is None else size) + b"WEBP" + body


def vp8x(flags: int = 0, w: int = 4, h: int = 4) -> bytes:
    return ck(b"VP8X", bytes([flags]) + bytes(3) + le24(w - 1) + le24(h - 1))


def _simple(w: BitWriter, sym: int) -> None:
    w.bits(1, 1), w.bits(0, 1), w.bits(1, 1), w.bits(sym, 8)


def _normal(w: BitWriter, lengths: list[int]) -> None:
    """A normal prefix code whose code-length code gives every length 0..15 a 4-bit code."""
    w.bits(0, 1)
    w.bits(19 - 4, 4)
    order = [17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
    for sym in order:
        w.bits(4 if sym < 16 else 0, 3)
    w.bits(0, 1)  # max_symbol = alphabet size
    for ln in lengths:
        w.code(ln, 4)


def vp8l(
    w: int = 4,
    h: int = 4,
    argb=(255, 0, 128, 0),
    green_lengths: list[int] | None = None,
    cache_bits: int = 0,
    syms: list[int] | None = None,
    transforms: tuple[int, ...] = (),
    version: int = 0,
    signature: int = 0x2F,
) -> bytes:
    """A VP8L stream. Without green_lengths every code is a one-symbol code: zero bits per pixel."""
    bw = BitWriter()
    bw.bits(w - 1, 14), bw.bits(h - 1, 14), bw.bits(1, 1), bw.bits(version, 3)
    for t in transforms:
        bw.bits(1, 1), bw.bits(t, 2)
    bw.bits(0, 1)  # no more transforms
    if cache_bits:
        bw.bits(1, 1), bw.bits(cache_bits, 4)
    else:
        bw.bits(0, 1)
    bw.bits(0, 1)  # no meta prefix image
    a, r, g, b = argb
    if green_lengths is None:
        _simple(bw, g)
    else:
        _normal(bw, green_lengths)
    for sym in (r, b, a, 0):
        _simple(bw, sym)
    if green_lengths is not None:
        codes = canonical_codes(green_lengths)
        for s in syms if syms is not None else [0] * (w * h):
            if s in codes:
                bw.code(*codes[s])
    return bytes([signature]) + bw.finish()


def lossless(c: bytes | None = None, **kw) -> bytes:
    return ck(b"VP8L", vp8l(**kw))


def base_webp(c: bytes) -> bytes:
    return riff(vp8x(EXIF_FLAG) + lossless() + ck(b"EXIF", exif_block(c)))


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    return riff(vp8x(EXIF_FLAG) + lossless() + ck(b"EXIF", exif_block(c, payload)))


def with_xmp(c: bytes, packet: bytes) -> bytes:
    return riff(vp8x(XMP_FLAG) + lossless() + ck(b"XMP ", packet))


def _vp8(w=4, h=4, first=0, start=b"\x9d\x01\x2a", data=b"\x00" * 8) -> bytes:
    tag = (0 | (0 << 1) | (1 << 4) | (first << 5)).to_bytes(3, "little")
    return ck(b"VP8 ", tag + start + le16(w) + le16(h) + data)


def _trunc_rows() -> list[tuple[str, str, object]]:
    def cut(n: int):
        return lambda c: base_webp(c)[:n]

    vx = len(vp8x())
    ll = len(lossless())
    return [
        ("riff-partial", "cut inside the RIFF tag", cut(6)),
        ("riff-header-only", "RIFF header and nothing else", cut(12)),
        ("chunk-header-partial", "cut inside the first chunk header", cut(12 + 5)),
        ("vp8x-partial", "cut inside VP8X", cut(12 + 8 + 4)),
        ("after-vp8x", "stops after VP8X", cut(12 + vx)),
        (
            "vp8l-signature-only",
            "VP8L chunk holding only the 0x2f byte",
            lambda c: riff(vp8x() + ck(b"VP8L", b"\x2f")),
        ),
        (
            "vp8l-header-partial",
            "VP8L cut inside its 5-byte header",
            cut(12 + vx + 8 + 3),
        ),
        (
            "vp8l-data-partial",
            "VP8L cut inside the prefix codes",
            cut(12 + vx + ll - 4),
        ),
        ("exif-partial", "cut inside the EXIF chunk", cut(12 + vx + ll + 8 + 6)),
        (
            "no-final-pad-byte",
            "odd chunk without its pad byte",
            lambda c: riff(vp8x() + ck(b"VP8L", vp8l() + b"\0", pad=False))[:-1],
        ),
        (
            "riff-size-exceeds-file",
            "RIFF size claims 1 MiB, file is 100 bytes",
            lambda c: riff(vp8x() + lossless(), size=1 << 20),
        ),
    ]


def _lying_rows() -> list[tuple[str, str, str, str, object]]:
    plain = lambda **kw: (
        lambda c: riff(vp8x() + lossless(**kw) + ck(b"EXIF", exif_block(c)))
    )
    return [
        (
            "vp8l-16384x16384",
            "VP8L 16384x16384 from a few dozen bytes (1 GiB of ARGB)",
            "pixel-flood",
            "either",
            lambda c: riff(
                vp8x(EXIF_FLAG, 16384, 16384)
                + lossless(w=16384, h=16384)
                + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "vp8l-width-1-height-16384",
            "VP8L 1x16384",
            DIM,
            "either",
            plain(w=1, h=16384),
        ),
        (
            "vp8x-canvas-2pow24-square",
            "VP8X canvas 16777216x16777216 over a 4x4 image",
            DIM,
            "rejected",
            lambda c: riff(
                vp8x(EXIF_FLAG, 1 << 24, 1 << 24)
                + lossless()
                + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "vp8x-canvas-smaller-than-image",
            "VP8X canvas 1x1, VP8L 4x4",
            DIM,
            "rejected",
            lambda c: riff(
                vp8x(EXIF_FLAG, 1, 1) + lossless() + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "vp8x-canvas-larger-than-image",
            "VP8X canvas 16383x16383, VP8L 4x4",
            DIM,
            "either",
            lambda c: riff(
                vp8x(EXIF_FLAG, 16383, 16383) + lossless() + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "vp8x-reserved-bits-set",
            "VP8X reserved flag bits and bytes set",
            CC,
            "either",
            lambda c: riff(
                ck(b"VP8X", b"\xff\xff\xff\xff" + le24(3) + le24(3))
                + lossless()
                + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "riff-size-zero",
            "RIFF size 0",
            CC,
            "rejected",
            lambda c: riff(vp8x() + lossless() + ck(b"EXIF", exif_block(c)), size=0),
        ),
        (
            "riff-size-u32-max",
            "RIFF size 0xFFFFFFFF",
            CC,
            "rejected",
            lambda c: riff(
                vp8x() + lossless() + ck(b"EXIF", exif_block(c)), size=0xFFFFFFFF
            ),
        ),
        (
            "riff-size-odd",
            "RIFF size odd",
            CC,
            "either",
            lambda c: riff(
                vp8x() + lossless() + ck(b"EXIF", exif_block(c)),
                size=4 + len(vp8x() + lossless()) + 1,
            ),
        ),
        (
            "riff-size-below-chunks",
            "RIFF size smaller than the first chunk",
            CC,
            "rejected",
            lambda c: riff(vp8x() + lossless() + ck(b"EXIF", exif_block(c)), size=14),
        ),
        (
            "chunk-size-u32-max",
            "VP8L chunk size 0xFFFFFFFF",
            CC,
            "rejected",
            lambda c: riff(vp8x() + ck(b"VP8L", vp8l(), length=0xFFFFFFFF)),
        ),
        (
            "chunk-size-plus-8-wraps",
            "VP8L chunk size 0xFFFFFFF8 (size+8 wraps a 32-bit add)",
            CC,
            "rejected",
            lambda c: riff(vp8x() + ck(b"VP8L", vp8l(), length=0xFFFFFFF8)),
        ),
        (
            "chunk-size-zero",
            "VP8L chunk of size 0",
            CC,
            "rejected",
            lambda c: riff(vp8x() + ck(b"VP8L", b"")),
        ),
        (
            "chunk-size-odd-no-pad",
            "odd chunk size without padding, another chunk after it",
            CC,
            "either",
            lambda c: riff(
                vp8x()
                + ck(b"VP8L", vp8l() + b"\0", pad=False)
                + ck(b"EXIF", exif_block(c))
            ),
        ),
        (
            "first-chunk-is-exif",
            "EXIF chunk before any image chunk",
            CC,
            "rejected",
            lambda c: riff(ck(b"EXIF", exif_block(c)) + lossless()),
        ),
        (
            "vp8l-signature-0x2e",
            "VP8L signature byte 0x2e",
            CODE,
            "rejected",
            plain(signature=0x2E),
        ),
        ("vp8l-version-1", "VP8L version bits 1", CODE, "rejected", plain(version=1)),
        (
            "vp8l-same-transform-twice",
            "subtract-green transform applied twice",
            CODE,
            "rejected",
            plain(transforms=(2, 2)),
        ),
        (
            "vp8l-cache-bits-12",
            "colour cache of 12 bits (limit is 11)",
            CODE,
            "rejected",
            plain(cache_bits=12),
        ),
        (
            "vp8-width-zero",
            "lossy VP8 frame with width 0",
            DIM,
            "rejected",
            lambda c: riff(_vp8(w=0, h=4)),
        ),
        (
            "vp8-16383x16383-no-data",
            "lossy VP8 frame 16383x16383 with 8 bytes of data",
            "pixel-flood",
            "either",
            lambda c: riff(_vp8(w=16383, h=16383)),
        ),
        (
            "vp8-bad-start-code",
            "lossy VP8 key frame with a wrong start code",
            CODE,
            "rejected",
            lambda c: riff(_vp8(start=b"\x00\x00\x00")),
        ),
        (
            "vp8-first-partition-exceeds-chunk",
            "first partition size 0x7FFFF in an 8-byte chunk",
            OOB,
            "rejected",
            lambda c: riff(_vp8(first=0x7FFFF)),
        ),
        (
            "alph-without-vp8",
            "ALPH chunk with no lossy image after it",
            CC,
            "either",
            lambda c: riff(vp8x(ALPHA_FLAG) + ck(b"ALPH", b"\x00" * 8) + lossless()),
        ),
        (
            "flags-say-icc-no-iccp",
            "VP8X flags announce ICCP, EXIF and XMP; none present",
            CC,
            "either",
            lambda c: riff(
                vp8x(ICC_FLAG | EXIF_FLAG | XMP_FLAG) + lossless() + ck(b"NOTE", c)
            ),
        ),
    ]


def _table_rows() -> list[tuple[str, str, object]]:
    def green(lengths: list[int], **kw):
        return lambda c: riff(
            vp8x() + lossless(green_lengths=lengths, **kw) + ck(b"EXIF", exif_block(c))
        )

    n = 280
    return [
        (
            "green-oversubscribed-len1",
            "three codes of length 1 in the green alphabet",
            green([1, 1, 1] + [0] * (n - 3)),
        ),
        (
            "green-oversubscribed-len2",
            "five codes of length 2",
            green([2] * 5 + [0] * (n - 5)),
        ),
        (
            "green-incomplete-two-len2",
            "two codes of length 2 (Kraft sum 0.5)",
            green([2, 2] + [0] * (n - 2)),
        ),
        ("green-all-lengths-zero", "no symbol has a code", green([0] * n)),
        (
            "green-all-lengths-15",
            "every symbol has a 15-bit code (Kraft sum far above 1)",
            green([15] * n),
        ),
        (
            "green-complete-deep-chain",
            "complete code with lengths 1..14 and two of 15 (second-level tables)",
            green(list(range(1, 15)) + [15, 15] + [0] * (n - 16), syms=[0] * 16),
        ),
        (
            "green-alphabet-with-cache-2328-all-len12",
            "2328-symbol alphabet (cache 11 bits), every length 12",
            green([12] * 2328, cache_bits=11, syms=[0] * 16),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk("webp", "truncation", n, f"WebP truncated: {t}", OOB, "either", b)
        for n, t, b in _trunc_rows()
    ]
    out += [
        mk("webp", "lying-header", n, f"WebP lying structure: {t}", bug, ex, b)
        for n, t, bug, ex, b in _lying_rows()
    ]
    out += [
        mk(
            "webp",
            "prefix-code",
            n,
            f"WebP VP8L prefix code: {t}",
            TABLE,
            "rejected",
            b,
        )
        for n, t, b in _table_rows()
    ]
    return out
