"""Entries that close the bug-class matrix: table overflow for GIF, TIFF and APNG, APNG chunk floods."""

from __future__ import annotations

from .apng import actl, fctl
from .core import Variant, be32, mk
from .hostile import (
    deflate_hlit_288,
    deflate_oversubscribed,
    deflate_wrap,
    gif_256,
)
from .png import chunk, idat, ihdr, img, tx
from .tifflib import base_tags, long, short, tiff

TABLE = "table-oversubscription"


def _apng_deflate(c: bytes) -> bytes:
    z = deflate_wrap(deflate_oversubscribed)
    return img(
        ihdr(), tx(c), actl(2), fctl(0), idat(), fctl(1), chunk(b"fdAT", be32(2) + z)
    )


def _tiff_deflate(build):
    def make(c: bytes) -> bytes:
        z = deflate_wrap(build)
        tags = base_tags(c)
        tags.update({259: short(259, 8), 279: long(279, len(z))})
        return tiff(tags, strips=z)

    return make


def variants() -> list[Variant]:
    return [
        mk(
            "gif",
            "lzw-table",
            "codes-exceed-table-capacity",
            "GIF LZW: 4200 codes without a clear code, past the 4096-entry table",
            TABLE,
            "either",
            lambda c: gif_256(c, 4200),
        ),
        mk(
            "apng",
            "animation",
            "fdat-deflate-oversubscribed",
            "APNG fdAT whose deflate code-length code has Kraft sum 1.5",
            TABLE,
            "rejected",
            _apng_deflate,
        ),
        mk(
            "apng",
            "animation",
            "fctl-chain-20000-without-data",
            "APNG: 20000 fcTL chunks with no frame data",
            "recursion-bomb",
            "either",
            lambda c: img(
                ihdr(),
                tx(c),
                actl(20000),
                fctl(0),
                idat(),
                *[fctl(i) for i in range(1, 20000)],
            ),
        ),
        mk(
            "tiff",
            "deflate",
            "oversubscribed-code-length-code",
            "TIFF Deflate strip whose code-length code has Kraft sum 1.5",
            TABLE,
            "rejected",
            _tiff_deflate(deflate_oversubscribed),
        ),
        mk(
            "tiff",
            "deflate",
            "hlit-288",
            "TIFF Deflate strip declaring 288 literal/length codes",
            TABLE,
            "rejected",
            _tiff_deflate(deflate_hlit_288),
        ),
    ]
