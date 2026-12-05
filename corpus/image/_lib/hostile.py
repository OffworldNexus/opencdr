"""Shared hostile-stream builders: crafted deflate blocks and an LZW stream that overfills its table.

Used by the PNG, APNG and TIFF deflate entries and the GIF LZW entries and CVE reproducers.
"""

from __future__ import annotations

from .core import BitWriter, be32
from .gif import comment, desc, gif, image_data, lsd


def deflate_wrap(build) -> bytes:
    w = BitWriter()
    build(w)
    return b"\x78\x01" + w.finish() + be32(1)


def deflate_oversubscribed(w: BitWriter) -> None:
    w.bits(1, 1), w.bits(2, 2), w.bits(0, 5), w.bits(0, 5), w.bits(0, 4)
    for ln in (1, 1, 1, 0):  # code-length codes 16, 17, 18: three codes of length 1
        w.bits(ln, 3)


def deflate_hlit_288(w: BitWriter) -> None:
    w.bits(1, 1), w.bits(2, 2), w.bits(31, 5), w.bits(0, 5), w.bits(0, 4)
    w.bits(0, 12)


def deflate_reserved_block(w: BitWriter) -> None:
    w.bits(1, 1), w.bits(3, 2)
    w.bits(0, 16)


def deflate_nlen_mismatch(w: BitWriter) -> None:
    w.bits(1, 1), w.bits(0, 2), w.bits(0, 5)
    w.bits(5, 16), w.bits(0, 16)
    w.bits(0x4141414141, 40)


def deflate_distance_too_far(w: BitWriter) -> None:
    w.bits(1, 1), w.bits(1, 2)  # fixed Huffman
    w.code(0x30 + 65, 8)  # literal 'A'
    w.code(1, 7)  # length 3
    w.code(4, 5), w.bits(0, 1)  # distance 5 with one byte of history
    w.code(0, 7)  # end of block


def lzw_no_clear(n: int, mcs: int = 8) -> bytes:
    """n literal codes and no clear code: the table fills and the decoder must stop adding entries."""
    clear = 1 << mcs
    width = mcs + 1
    w = BitWriter()
    w.bits(clear, width)
    for k, i in enumerate(range(n), 1):
        w.bits(i % 256, width)
        if clear + 1 + k >= (1 << width) and width < 12:
            width += 1
    w.bits(clear + 1, width)
    return w.finish()


def gif_256(c: bytes, n: int) -> bytes:
    side = 100
    body = desc(w=side, h=n // side) + image_data(lzw_no_clear(n), 8)
    return gif(
        comment(c), body, screen=lsd(side, n // side, packed=0xF7), table=bytes(768)
    )
