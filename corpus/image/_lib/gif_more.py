"""GIF families: LZW and frame bombs, floods, block structure."""

from __future__ import annotations

from .core import Variant, le16, mk
from .gif import (
    HEADER,
    TRAILER,
    blocks,
    comment,
    desc,
    frame,
    gce,
    gif,
    image_data,
    lsd,
    lzw_literals,
    lzw_zero_run,
    pixels,
)

CC = "container-chunk-overflow"
LOOP = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"
BOMB = "decompression-bomb"
SIDE = 32768


def _bombs() -> list[tuple[str, str, str, object]]:
    return [
        (
            "lzw-zero-1gpix",
            "LZW stream expanding to 2^30 pixels from under 1 MB, dimensions agree",
            BOMB,
            lambda c: gif(
                comment(c),
                desc(w=SIDE, h=SIDE) + image_data(lzw_zero_run(SIDE * SIDE)),
                screen=lsd(SIDE, SIDE),
            ),
        ),
        (
            "lzw-zero-past-frame",
            "4x4 frame whose LZW stream expands to 2^28 pixels",
            BOMB,
            lambda c: gif(comment(c), desc() + image_data(lzw_zero_run(1 << 28))),
        ),
        (
            "frame-flood-100000",
            "100000 one-pixel frames",
            BOMB,
            lambda c: gif(
                comment(c), *[frame(1, 1, idx=b"\x00")] * 100000, screen=lsd(1, 1)
            ),
        ),
        (
            "frame-canvas-flood-1000",
            "1000 frames each declaring a 65535x65535 area",
            "pixel-flood",
            lambda c: gif(
                comment(c),
                *[desc(w=65535, h=65535) + image_data(lzw_literals(b""))] * 1000,
                screen=lsd(65535, 65535),
            ),
        ),
        (
            "comment-flood-10000",
            "10000 comment extensions",
            "recursion-bomb",
            lambda c: gif(comment(c) * 10000, gce(), frame()),
        ),
        (
            "extension-flood-100000",
            "100000 graphic control extensions before one frame",
            "recursion-bomb",
            lambda c: gif(comment(c), gce() * 100000, frame()),
        ),
        (
            "local-palette-flood-500",
            "500 frames each with a 256-colour local table",
            BOMB,
            lambda c: gif(
                comment(c),
                *[desc(packed=0x87) + bytes(768) + image_data(lzw_literals(pixels()))]
                * 500,
            ),
        ),
        (
            "infinite-loop-zero-delay",
            "NETSCAPE loop count 0 (forever) with delay-0 frames",
            BOMB,
            lambda c: gif(
                comment(c), LOOP, gce(delay=0), frame(), gce(delay=0), frame()
            ),
        ),
    ]


def _structure() -> list[tuple[str, str, object]]:
    return [
        (
            "signature-twice",
            "a second GIF89a signature after the first frame",
            lambda c: gif(comment(c), frame(), HEADER, lsd(1, 1), frame()),
        ),
        (
            "trailer-twice",
            "two trailer bytes",
            lambda c: gif(comment(c), gce(), frame(), end=TRAILER * 2),
        ),
        (
            "trailer-inside-lzw-data",
            "0x3B inside LZW sub-block data",
            lambda c: gif(comment(c), desc() + image_data(b"\x44\x3b\x3b\x01")),
        ),
        (
            "dangling-gce-at-end",
            "graphic control extension with no image after it",
            lambda c: gif(comment(c), frame(), gce()),
        ),
        (
            "frame-before-extensions",
            "image data before the extension that describes it",
            lambda c: gif(frame(), gce(), comment(c)),
        ),
        (
            "netscape-extension-twice",
            "two NETSCAPE loop extensions",
            lambda c: gif(comment(c), LOOP, LOOP, gce(), frame()),
        ),
        (
            "descriptor-repeated",
            "image descriptor repeated with no data between",
            lambda c: gif(comment(c), desc() * 3, frame()),
        ),
        (
            "subblock-chain-100000",
            "extension with 100000 one-byte sub-blocks",
            lambda c: gif(comment(c), b"\x21\xfe" + b"\x01a" * 100000 + b"\0", frame()),
        ),
        (
            "image-in-comment",
            "a complete GIF embedded in a comment extension",
            lambda c: gif(
                b"\x21\xfe" + blocks(gif(comment(c), frame())), gce(), frame()
            ),
        ),
        (
            "plain-text-grid-zero",
            "plain text extension with a zero cell size",
            lambda c: gif(
                b"\x21\x01\x0c" + le16(0) * 4 + bytes([0, 0, 0, 0]) + blocks(c), frame()
            ),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk("gif", "bomb", n, f"GIF bomb: {t}", bug, "either", b)
        for n, t, bug, b in _bombs()
    ]
    out += [
        mk("gif", "block-structure", n, f"GIF block structure: {t}", CC, "either", b)
        for n, t, b in _structure()
    ]
    return out
