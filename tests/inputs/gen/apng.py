# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Stdlib APNG writer for the generated set: 2, 5 and 8 frames, disposal 0 to 2, blend 0 and 1, a default image in
and out of the animation, a 13 x 7 canvas, 16-bit RGBA and a 1 x 1 canvas.

Format: PNG 3rd edition, the animation chunks (APNG 1.0): acTL (frame count, plays), fcTL (sequence, rectangle,
delay, dispose_op, blend_op), fdAT (sequence, compressed data). The first fcTL precedes IDAT when the default image is
part of the animation; otherwise IDAT is a hidden default image and every frame uses fcTL and fdAT.
"""

from __future__ import annotations

import struct
import zlib
from collections.abc import Sequence
from dataclasses import dataclass

import png
from common import Item
from png import Pixel

GEN = "gen/apng.py (stdlib)"


@dataclass(frozen=True, slots=True)
class Frame:
    rows: list[list[Pixel]]
    dispose: int = 0
    blend: int = 0


def _rotate(rows: list[list[Pixel]], shift: int) -> list[list[Pixel]]:
    return [[row[(x + shift) % len(row)] for x in range(len(row))] for row in rows]


def _frames(
    base: list[list[Pixel]],
    count: int,
    dispose: Sequence[int] = (0,),
    blend: Sequence[int] = (0,),
) -> list[Frame]:
    return [
        Frame(_rotate(base, n), dispose[n % len(dispose)], blend[n % len(blend)])
        for n in range(count)
    ]


def _fctl(seq: int, frame: Frame, width: int, height: int) -> bytes:
    body = struct.pack(
        ">IIIIIHHBB", seq, width, height, 0, 0, 1, 10, frame.dispose, frame.blend
    )
    return png.chunk(b"fcTL", body)


def apng_file(
    frames: Sequence[Frame], ctype: int, depth: int, *, default_in: bool
) -> bytes:
    width, height = len(frames[0].rows[0]), len(frames[0].rows)
    parts: list[bytes] = [png.chunk(b"acTL", struct.pack(">II", len(frames), 0))]
    seq = 0
    for index, frame in enumerate(frames):
        data = zlib.compress(png.scanlines(frame.rows, ctype, depth), 9)
        if index == 0 and default_in:
            parts.append(_fctl(seq, frame, width, height))
            seq += 1
            parts.append(png.chunk(b"IDAT", data))
            continue
        if index == 0:
            parts.append(
                png.chunk(b"IDAT", data)
            )  # a hidden default image, outside the animation
        parts.append(_fctl(seq, frame, width, height))
        seq += 1
        parts.append(png.chunk(b"fdAT", struct.pack(">I", seq) + data))
        seq += 1
    header = struct.pack(">IIBBBBB", width, height, depth, ctype, 0, 0, 0)
    return b"".join(
        [png.SIGNATURE, png.chunk(b"IHDR", header), *parts, png.chunk(b"IEND", b"")]
    )


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(Item(f"valid/apng/{name}", data, "apng", tuple(features), GEN))

    base = png.pixels(16, 12, 2, 8)
    add(
        "frames-2.png",
        apng_file(_frames(base, 2), 2, 8, default_in=True),
        ("apng", "2-frames", "default-image-in"),
    )
    add(
        "frames-5.png",
        apng_file(_frames(base, 5), 2, 8, default_in=True),
        ("apng", "5-frames"),
    )
    add(
        "frames-8.png",
        apng_file(_frames(base, 8), 2, 8, default_in=True),
        ("apng", "8-frames"),
    )
    add(
        "dispose-0-1-2.png",
        apng_file(_frames(base, 5, dispose=(0, 1, 2)), 2, 8, default_in=True),
        ("apng", "dispose-0", "dispose-1", "dispose-2"),
    )
    add(
        "blend-0-1.png",
        apng_file(_frames(base, 4, blend=(0, 1)), 2, 8, default_in=True),
        ("apng", "blend-0", "blend-1"),
    )
    add(
        "default-image-in.png",
        apng_file(_frames(base, 3), 2, 8, default_in=True),
        ("apng", "default-image-in"),
    )
    add(
        "default-image-out.png",
        apng_file(_frames(base, 3), 2, 8, default_in=False),
        ("apng", "default-image-out"),
    )
    canvas = png.pixels(13, 7, 6, 8)
    add(
        "canvas-13x7.png",
        apng_file(_frames(canvas, 3), 6, 8, default_in=True),
        ("apng", "13x7-canvas", "rgba-8bit"),
    )
    wide = png.pixels(12, 8, 6, 16)
    add(
        "rgba-16bit.png",
        apng_file(_frames(wide, 3), 6, 16, default_in=True),
        ("apng", "rgba-16bit"),
    )
    tiny = png.pixels(1, 1, 2, 8)
    add(
        "canvas-1x1.png",
        apng_file(_frames(tiny, 2), 2, 8, default_in=True),
        ("apng", "1x1-canvas"),
    )
    return out
