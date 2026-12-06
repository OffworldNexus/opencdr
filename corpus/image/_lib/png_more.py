"""PNG families: hostile deflate, bombs and floods, chunk structure, text-chunk structure."""

from __future__ import annotations

from .core import Variant, be16, be32, mk, zlib_stored, zlib_zero_run
from .hostile import (
    deflate_distance_too_far,
    deflate_hlit_288,
    deflate_nlen_mismatch,
    deflate_oversubscribed,
    deflate_reserved_block,
    deflate_wrap,
)
from .png import (
    CHUNK,
    IEND,
    MIB,
    OOB,
    assemble,
    chunk,
    gray_rows,
    idat,
    ihdr,
    img,
    text,
    tx,
)
from .tifflib import exif_block


def _wrap(c: bytes, z: bytes) -> bytes:
    return img(ihdr(), tx(c), chunk(b"IDAT", z))


def _deflate_rows() -> list[tuple[str, str, str, object]]:
    return [
        (
            "oversubscribed-code-length-code",
            "dynamic block whose code-length code has Kraft sum 1.5",
            "table-oversubscription",
            deflate_oversubscribed,
        ),
        (
            "hlit-288",
            "dynamic block declaring 288 literal/length codes",
            "table-oversubscription",
            deflate_hlit_288,
        ),
        (
            "reserved-block-type",
            "deflate block type 3",
            "codec-state-confusion",
            deflate_reserved_block,
        ),
        (
            "stored-nlen-mismatch",
            "stored block with LEN/NLEN mismatch",
            "codec-state-confusion",
            deflate_nlen_mismatch,
        ),
        (
            "distance-beyond-history",
            "match distance 5 with 1 byte of history",
            OOB,
            deflate_distance_too_far,
        ),
    ]


def _bomb_rows() -> list[tuple[str, str, str, object]]:
    n = 32768 * 32769
    return [
        (
            "idat-1gib-zeros",
            "1 GiB of zero rows from about 1 MB, dimensions agree",
            "decompression-bomb",
            lambda c: img(ihdr(32768, 32768), tx(c), chunk(b"IDAT", zlib_zero_run(n))),
        ),
        (
            "idat-expands-past-header",
            "1x1 header, IDAT inflates to 256 MiB",
            "decompression-bomb",
            lambda c: img(ihdr(1, 1), tx(c), chunk(b"IDAT", zlib_zero_run(256 * MIB))),
        ),
        (
            "iccp-512mib",
            "iCCP profile inflating to 512 MiB",
            "decompression-bomb",
            lambda c: img(
                ihdr(),
                tx(c),
                chunk(b"iCCP", b"icc\0\0" + zlib_zero_run(512 * MIB)),
                idat(),
            ),
        ),
        (
            "ztxt-256mib",
            "zTXt inflating to 256 MiB",
            "decompression-bomb",
            lambda c: img(
                ihdr(),
                tx(c),
                chunk(b"zTXt", b"Comment\0\0" + zlib_zero_run(256 * MIB)),
                idat(),
            ),
        ),
        (
            "flood-100000x100000-short-stream",
            "100000x100000 grey (10 GB) declared, 64 MiB of rows present",
            "pixel-flood",
            lambda c: img(
                ihdr(100000, 100000), tx(c), chunk(b"IDAT", zlib_zero_run(64 * MIB))
            ),
        ),
        (
            "flood-interlaced-65535",
            "Adam7 65535x65535 over 8x8 worth of data",
            "pixel-flood",
            lambda c: img(ihdr(65535, 65535, 8, 0, 0, 0, 1), tx(c), idat()),
        ),
        (
            "idat-empty-chunk-flood-50000",
            "50000 empty IDAT chunks before the real one",
            "recursion-bomb",
            lambda c: (
                assemble(ihdr(), tx(c)) + chunk(b"IDAT", b"") * 50000 + idat() + IEND
            ),
        ),
        (
            "text-chunk-flood-20000",
            "20000 tEXt chunks carrying the canary",
            "recursion-bomb",
            lambda c: (
                assemble(ihdr())
                + b"".join(text(b"k%d" % i, c) for i in range(20000))
                + idat()
                + IEND
            ),
        ),
        (
            "text-chunk-1mib",
            "one 1 MiB tEXt chunk",
            "decompression-bomb",
            lambda c: img(ihdr(), text(b"Comment", c + b" " + b"A" * MIB), idat()),
        ),
    ]


def _structure_rows() -> list[tuple[str, str, str, object]]:
    plte = chunk(b"PLTE", bytes(6))
    return [
        (
            "duplicate-ihdr",
            "second IHDR with other dimensions",
            CHUNK,
            lambda c: img(ihdr(), ihdr(1, 1), tx(c), idat()),
        ),
        (
            "duplicate-iend",
            "two IEND chunks",
            CHUNK,
            lambda c: img(ihdr(), tx(c), idat()) + IEND,
        ),
        (
            "idat-after-iend",
            "IDAT after IEND",
            CHUNK,
            lambda c: img(ihdr(), tx(c), idat()) + idat(),
        ),
        (
            "chunk-after-iend",
            "tEXt carrying the canary after IEND",
            CHUNK,
            lambda c: img(ihdr(), idat()) + tx(c),
        ),
        (
            "plte-after-idat",
            "PLTE after IDAT",
            CHUNK,
            lambda c: img(ihdr(), tx(c), idat(), plte),
        ),
        (
            "duplicate-plte",
            "two PLTE chunks",
            CHUNK,
            lambda c: img(
                ihdr(8, 8, 8, 3), plte, chunk(b"PLTE", bytes(9)), tx(c), idat(bytes(72))
            ),
        ),
        (
            "ihdr-not-first",
            "tEXt before IHDR",
            CHUNK,
            lambda c: img(tx(c), ihdr(), idat()),
        ),
        (
            "idat-not-contiguous",
            "IDAT split by a tEXt chunk",
            CHUNK,
            lambda c: img(
                ihdr(),
                chunk(b"IDAT", zlib_stored(gray_rows())[:20]),
                tx(c),
                chunk(b"IDAT", zlib_stored(gray_rows())[20:]),
            ),
        ),
        (
            "unknown-critical-chunk",
            "unknown critical chunk",
            CHUNK,
            lambda c: img(ihdr(), chunk(b"XXXX", c), idat()),
        ),
        (
            "unknown-ancillary-chunk",
            "unknown ancillary chunk holding the canary",
            CHUNK,
            lambda c: img(ihdr(), chunk(b"xxXX", c), idat()),
        ),
        (
            "chunk-type-with-digits",
            "chunk type with non-letters",
            CHUNK,
            lambda c: img(ihdr(), chunk(b"a1b2", c), idat()),
        ),
        (
            "exif-ifd-loop",
            "eXIf IFD whose Exif pointer and next-IFD point back to IFD0",
            "recursion-bomb",
            lambda c: img(ihdr(), chunk(b"eXIf", exif_block(c, looping=True)), idat()),
        ),
        (
            "exif-ifd-offset-past-end",
            "eXIf with an IFD offset beyond the chunk",
            OOB,
            lambda c: img(ihdr(), chunk(b"eXIf", b"MM\0*\x7f\xff\xff\xff" + c), idat()),
        ),
        (
            "sbit-gama-chrm-lie",
            "sBIT above the bit depth, gamma 0, zero chromaticities",
            OOB,
            lambda c: img(
                ihdr(),
                chunk(b"sBIT", bytes([200])),
                chunk(b"gAMA", be32(0)),
                chunk(b"cHRM", bytes(32)),
                tx(c),
                idat(),
            ),
        ),
        (
            "phys-time-lie",
            "pHYs and tIME with impossible values",
            OOB,
            lambda c: img(
                ihdr(),
                chunk(b"pHYs", be32(0xFFFFFFFF) + be32(0) + b"\x07"),
                chunk(b"tIME", be16(65535) + bytes([13, 32, 25, 61, 61])),
                tx(c),
                idat(),
            ),
        ),
    ]


def _keyword_rows() -> list[tuple[str, str, object]]:
    return [
        (
            "text-keyword-nul-split",
            "payload with several NUL separators",
            lambda c: img(ihdr(), chunk(b"tEXt", b"Key\0Second\0" + c), idat()),
        ),
        (
            "text-keyword-80-bytes",
            "keyword longer than 79 bytes",
            lambda c: img(ihdr(), chunk(b"tEXt", b"K" * 80 + b"\0" + c), idat()),
        ),
        (
            "text-keyword-empty",
            "empty keyword",
            lambda c: img(ihdr(), chunk(b"tEXt", b"\0" + c), idat()),
        ),
        (
            "text-keyword-control-chars",
            "keyword of control characters",
            lambda c: img(ihdr(), chunk(b"tEXt", b"\x07\x1b\x7f\0" + c), idat()),
        ),
        (
            "itxt-bad-compression-method",
            "iTXt with compression method 7",
            lambda c: img(ihdr(), chunk(b"iTXt", b"k\0\x01\x07\0\0" + c), idat()),
        ),
        (
            "text-without-separator",
            "tEXt with no NUL separator",
            lambda c: img(ihdr(), chunk(b"tEXt", c), idat()),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk(
            "png",
            "deflate",
            n,
            f"PNG hostile deflate: {t}",
            bug,
            "rejected",
            lambda c, f=f: _wrap(c, deflate_wrap(f)),
        )
        for n, t, bug, f in _deflate_rows()
    ]
    out += [
        mk("png", "bomb", n, f"PNG bomb: {t}", bug, "either", b, max_memory_mb=64)
        for n, t, bug, b in _bomb_rows()
    ]
    out += [
        mk("png", "chunk-structure", n, f"PNG chunk structure: {t}", bug, "either", b)
        for n, t, bug, b in _structure_rows()
    ]
    out += [
        mk(
            "png",
            "metadata-structure",
            n,
            f"PNG text chunk: {t}",
            "active-content-in-metadata",
            "either",
            b,
        )
        for n, t, b in _keyword_rows()
    ]
    return out
