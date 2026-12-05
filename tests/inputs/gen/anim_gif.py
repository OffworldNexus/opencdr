# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Animated GIF inputs (stdlib, built on gif.py): frame counts 1, 2, 3, 4, 5 and 8; per-frame disposal; transparency;
a local colour table per frame; interlaced frames; NETSCAPE loop counts 0 and 3; sub-rectangle frames.

A square moves across a plain background. Frames that are sub-rectangles carry only the square, positioned by
their left and top offsets, as GIF frames do in practice.
"""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import replace

from common import Item, ramp
from gif import Colour, Frame, gif_file

GEN = "gen/anim_gif.py (stdlib)"
WIDTH, HEIGHT = 48, 32


def _square(
    count: int, *, size: int = 8, step: int = 4, sub: bool = False, **controls: object
) -> list[Frame]:
    frames = []
    for n in range(count):
        x0 = (n * step) % (WIDTH - size)
        y0 = (n * 3) % (HEIGHT - size)
        if sub:
            frames.append(
                Frame(b"\x01" * (size * size), size, size, left=x0, top=y0, **controls)
            )  # type: ignore[arg-type]
            continue
        grid = bytearray(WIDTH * HEIGHT)
        for y in range(y0, y0 + size):
            grid[y * WIDTH + x0 : y * WIDTH + x0 + size] = b"\x01" * size
        frames.append(Frame(bytes(grid), WIDTH, HEIGHT, **controls))  # type: ignore[arg-type]
    return frames


def _cycle(frames: Sequence[Frame], field: str, values: Sequence[int]) -> list[Frame]:
    return [
        replace(frame, **{field: values[i % len(values)]})
        for i, frame in enumerate(frames)
    ]


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: Sequence[str]) -> None:
        out.append(
            Item(f"valid/gif-anim/{name}", data, "gif-anim", tuple(features), GEN)
        )

    palette = ramp(4)
    add(
        "anim-2frames-loop0.gif",
        gif_file(WIDTH, HEIGHT, _square(2, delay=10), palette=palette, loop=0),
        ("gif-anim", "2-frames", "loop-0"),
    )
    add(
        "anim-8frames-loop0.gif",
        gif_file(WIDTH, HEIGHT, _square(8, sub=True, delay=5), palette=palette, loop=0),
        ("gif-anim", "8-frames", "sub-rectangle", "loop-0"),
    )
    cycled = _cycle(_square(4, sub=True, delay=8), "disposal", (0, 1, 2, 3))
    add(
        "anim-dispose-0-1-2-3.gif",
        gif_file(WIDTH, HEIGHT, cycled, palette=palette, loop=0),
        ("gif-anim", "dispose-0", "dispose-1", "dispose-2", "dispose-3"),
    )
    restore = _square(3, delay=8, disposal=2, transparent=0)
    add(
        "anim-dispose-restore-background.gif",
        gif_file(WIDTH, HEIGHT, restore, palette=palette, loop=0),
        ("gif-anim", "dispose-2", "transparency"),
    )
    add(
        "anim-transparency.gif",
        gif_file(
            WIDTH,
            HEIGHT,
            _square(3, delay=8, disposal=1, transparent=1),
            palette=palette,
            loop=0,
        ),
        ("gif-anim", "transparency", "dispose-1"),
    )
    local: list[Frame] = []
    for n, frame in enumerate(_square(3, delay=8)):
        rotated: tuple[Colour, ...] = tuple(ramp(4)[(i + n) % 4] for i in range(4))
        local.append(replace(frame, palette=rotated))
    add(
        "anim-local-table-per-frame.gif",
        gif_file(WIDTH, HEIGHT, local, loop=0),
        ("gif-anim", "local-colour-table-per-frame"),
    )
    add(
        "anim-interlaced-frames.gif",
        gif_file(
            WIDTH, HEIGHT, _square(3, delay=8, interlace=True), palette=palette, loop=0
        ),
        ("gif-anim", "interlaced-frames"),
    )
    add(
        "anim-loop-3.gif",
        gif_file(WIDTH, HEIGHT, _square(3, delay=8), palette=palette, loop=3),
        ("gif-anim", "loop-3"),
    )
    add(
        "anim-loop-0-3frames.gif",
        gif_file(WIDTH, HEIGHT, _square(3, sub=True, delay=8), palette=palette, loop=0),
        ("gif-anim", "loop-0", "sub-rectangle", "3-frames"),
    )
    add(
        "anim-single-frame.gif",
        gif_file(WIDTH, HEIGHT, _square(1, delay=10), palette=palette, loop=0),
        ("gif-anim", "single-frame"),
    )
    return out
