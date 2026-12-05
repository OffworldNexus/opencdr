# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Stdlib GIF89a writer for the generated set: still images with 2, 16 and 256 colours, transparency, interlace,
local colour tables, greys, and the huge 65500 x 4 case.

Format: GIF89a (CompuServe). Logical screen descriptor, global and local colour tables, graphic control extension
(disposal and transparency), image descriptor (interlace bit 0x40), LZW data in sub-blocks, and the NETSCAPE 2.0
loop extension. The CompuServe acknowledgement is in tests/inputs/gen/README.md.
"""

from __future__ import annotations

import struct
from collections.abc import Sequence
from dataclasses import dataclass

import lzw
from common import Item, ramp, rng
from huge import HUGE_GIF

GEN = "gen/gif.py (stdlib)"
Colour = tuple[int, int, int]


@dataclass(frozen=True, slots=True)
class Frame:
    """One image: its rectangle, its palette indices (row-major) and the controls that apply to it."""

    indices: bytes
    width: int
    height: int
    left: int = 0
    top: int = 0
    palette: tuple[Colour, ...] | None = (
        None  # a local colour table; None uses the global one
    )
    interlace: bool = False
    delay: int = 0  # hundredths of a second
    disposal: int = 0  # 0 to 3, graphic control extension
    transparent: int | None = None


def indices(width: int, height: int, count: int) -> bytes:
    """Deterministic palette indices below `count`, with a diagonal structure and seeded jitter."""
    r = rng()
    return bytes(
        (x * 3 + y * 5 + r.randrange(2)) % count
        for y in range(height)
        for x in range(width)
    )


def _table(colours: Sequence[Colour]) -> tuple[bytes, int, int]:
    """(table bytes padded to a power of two, size field, LZW minimum code size)."""
    bits = max(1, (len(colours) - 1).bit_length())
    padded = list(colours) + [(0, 0, 0)] * ((1 << bits) - len(colours))
    return bytes(v for colour in padded for v in colour), bits - 1, max(2, bits)


def _sub_blocks(data: bytes) -> bytes:
    out = bytearray()
    for start in range(0, len(data), 255):
        block = data[start : start + 255]
        out += bytes((len(block),)) + block
    return bytes(out) + b"\x00"


def _interlace_order(height: int) -> list[int]:
    return [
        y
        for start, step in ((0, 8), (4, 8), (2, 4), (1, 2))
        for y in range(start, height, step)
    ]


def _frame(
    frame: Frame, global_palette: Sequence[Colour] | None, animated: bool
) -> bytes:
    active = frame.palette if frame.palette is not None else global_palette
    if active is None:
        raise ValueError("a frame needs a colour table")
    out = bytearray()
    if animated or frame.delay or frame.disposal or frame.transparent is not None:
        flags = (frame.disposal << 2) | (1 if frame.transparent is not None else 0)
        out += b"\x21\xf9\x04" + bytes((flags,))
        out += struct.pack("<H", frame.delay) + bytes((frame.transparent or 0, 0))
    packed = 0x40 if frame.interlace else 0
    local = b""
    if frame.palette is not None:
        table, size, _ = _table(frame.palette)
        packed |= 0x80 | size
        local = table
    out += b"\x2c" + struct.pack(
        "<HHHH", frame.left, frame.top, frame.width, frame.height
    )
    out += bytes((packed,)) + local
    _, _, min_bits = _table(active)
    data = frame.indices
    if frame.interlace:
        w = frame.width
        data = b"".join(
            data[y * w : (y + 1) * w] for y in _interlace_order(frame.height)
        )
    out += bytes((min_bits,)) + _sub_blocks(
        lzw.encode(data, min_bits, msb=False, early=False)
    )
    return bytes(out)


def gif_file(
    width: int,
    height: int,
    frames: Sequence[Frame],
    *,
    palette: Sequence[Colour] | None = None,
    loop: int | None = None,
) -> bytes:
    """A GIF89a file. `loop` adds the NETSCAPE 2.0 extension (an animation); None writes a still."""
    out = bytearray(b"GIF89a")
    table = b""
    packed = 0
    if palette is not None:
        table, size, _ = _table(palette)
        packed = 0x80 | (7 << 4) | size
    out += struct.pack("<HHBBB", width, height, packed, 0, 0) + table
    if loop is not None:
        out += b"\x21\xff\x0bNETSCAPE2.0\x03\x01" + struct.pack("<H", loop) + b"\x00"
    for frame in frames:
        out += _frame(frame, palette, animated=loop is not None)
    return bytes(out) + b";"


def still_items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(Item(f"valid/gif/{name}", data, "gif", tuple(features), GEN))

    def one(w: int, h: int, count: int, **frame: object) -> bytes:
        return gif_file(
            w, h, [Frame(indices(w, h, count), w, h, **frame)], palette=ramp(count)
        )  # type: ignore[arg-type]

    add("palette-2colours.gif", one(64, 48, 2), ("gif", "palette", "2-colours"))
    add("palette-16colours.gif", one(64, 48, 16), ("gif", "palette", "16-colours"))
    add("palette-256colours.gif", one(64, 48, 256), ("gif", "palette", "256-colours"))
    add("transparency.gif", one(64, 48, 4, transparent=2), ("gif", "transparency"))
    add("interlaced.gif", one(64, 48, 4, interlace=True), ("gif", "interlaced"))
    local = Frame(indices(64, 48, 8), 64, 48, palette=ramp(8))
    add(
        "local-colour-table.gif",
        gif_file(64, 48, [local]),
        ("gif", "local-colour-table"),
    )
    add("odd-1x1.gif", one(1, 1, 2), ("gif", "1x1"))
    add("odd-13x7.gif", one(13, 7, 4), ("gif", "13x7"))
    grey = tuple((i * 17,) * 3 for i in range(16))
    grey_frame = Frame(indices(64, 48, 16), 64, 48)
    add(
        "grey.gif",
        gif_file(64, 48, [grey_frame], palette=grey),
        ("gif", "grey", "16-levels"),
    )
    huge_w, huge_h = HUGE_GIF
    huge = bytes(((x >> 6) + y) & 3 for y in range(huge_h) for x in range(huge_w))
    huge_frame = Frame(huge, huge_w, huge_h)
    add(
        "huge-65500x4.gif",
        gif_file(huge_w, huge_h, [huge_frame], palette=ramp(4)),
        ("gif", "huge", "65500x4"),
    )
    return out


def items() -> list[Item]:
    return still_items()
