"""PNG builders, truncation and lying-header families. More PNG families: png_more.py."""

from __future__ import annotations

from .core import Variant, be32, crc32, mk, zlib_stored

SIG = b"\x89PNG\r\n\x1a\n"
MIB = 1024 * 1024
OOB = "heap-out-of-bounds-read"
DIM = "dimension-integer-overflow"
CHUNK = "container-chunk-overflow"


def chunk(
    t: bytes, d: bytes, crc: int | None = None, length: int | None = None
) -> bytes:
    n = len(d) if length is None else length
    return be32(n) + t + d + be32(crc32(t + d) if crc is None else crc)


def ihdr(w=8, h=8, depth=8, ctype=0, comp=0, filt=0, inter=0, **kw) -> bytes:
    return chunk(
        b"IHDR", be32(w) + be32(h) + bytes([depth, ctype, comp, filt, inter]), **kw
    )


def gray_rows(w: int = 8, h: int = 8, filt: int = 0) -> bytes:
    return b"".join(
        bytes([filt]) + bytes((x * 16 + y * 3) & 0xFF for x in range(w))
        for y in range(h)
    )


def text(key: bytes, value: bytes) -> bytes:
    return chunk(b"tEXt", key + b"\0" + value)


def itxt(key: bytes, value: bytes, lang: bytes = b"") -> bytes:
    return chunk(b"iTXt", key + b"\0\0\0" + lang + b"\0\0" + value)


IEND = chunk(b"IEND", b"")


def idat(data: bytes | None = None) -> bytes:
    return chunk(b"IDAT", zlib_stored(gray_rows() if data is None else data))


def assemble(*chunks: bytes) -> bytes:
    return SIG + b"".join(chunks)


def img(*chunks: bytes) -> bytes:
    """Chunks followed by IEND."""
    return assemble(*chunks, IEND)


def tx(c: bytes) -> bytes:
    return text(b"Comment", c)


def base_png(c: bytes) -> bytes:
    return img(ihdr(), tx(c), idat())


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    utf8 = any(k in slug for k in ("bidi", "utf8", "terminal"))
    meta = itxt(b"Description", payload) if utf8 else text(b"Description", payload)
    return img(ihdr(), meta, idat())


def with_xmp(c: bytes, packet: bytes) -> bytes:
    return img(ihdr(), itxt(b"XML:com.adobe.xmp", packet), idat())


def _trunc_rows() -> list[tuple[str, str, object]]:
    def head(c: bytes) -> bytes:
        return SIG + ihdr() + tx(c)

    zl = zlib_stored(gray_rows())
    return [
        ("signature-partial", "cut inside the 8-byte signature", lambda c: SIG[:4]),
        ("signature-only", "signature and nothing else", lambda c: SIG),
        (
            "ihdr-length-partial",
            "cut inside the first chunk length",
            lambda c: SIG + ihdr()[:2],
        ),
        ("ihdr-data-partial", "cut inside IHDR data", lambda c: SIG + ihdr()[:14]),
        ("ihdr-only", "stops right after IHDR", lambda c: SIG + ihdr()),
        (
            "text-data-partial",
            "cut inside the tEXt payload",
            lambda c: SIG + ihdr() + tx(c)[:18],
        ),
        (
            "idat-header-partial",
            "cut inside the IDAT chunk header",
            lambda c: head(c) + idat()[:6],
        ),
        (
            "idat-data-partial",
            "cut inside the IDAT data",
            lambda c: head(c) + idat()[: 8 + len(zl) // 2],
        ),
        ("idat-crc-missing", "IDAT without its CRC", lambda c: head(c) + idat()[:-4]),
        ("idat-complete-no-iend", "all data, no IEND", lambda c: head(c) + idat()),
        ("iend-partial", "cut inside IEND", lambda c: head(c) + idat() + IEND[:6]),
        (
            "iend-crc-missing",
            "IEND without its CRC",
            lambda c: head(c) + idat() + IEND[:-4],
        ),
        (
            "zlib-header-only",
            "intact chunk holding only the zlib header",
            lambda c: head(c) + chunk(b"IDAT", zl[:2]) + IEND,
        ),
        (
            "zlib-cut-mid-block",
            "intact chunk, zlib stream cut mid-block",
            lambda c: head(c) + chunk(b"IDAT", zl[: len(zl) // 2]) + IEND,
        ),
        (
            "idat-empty",
            "zero-length IDAT",
            lambda c: head(c) + chunk(b"IDAT", b"") + IEND,
        ),
        ("idat-missing", "no IDAT at all", lambda c: head(c) + IEND),
        (
            "rows-missing",
            "complete zlib stream with 3 of 8 rows",
            lambda c: img(ihdr(), tx(c), idat(gray_rows(h=3))),
        ),
    ]


def _lying_rows() -> list[tuple[str, str, str, str, object]]:
    pal = chunk(b"PLTE", bytes(6))
    return [
        (
            "width-zero",
            "IHDR width 0",
            DIM,
            "rejected",
            lambda c: img(ihdr(0, 8), tx(c), idat()),
        ),
        (
            "height-zero",
            "IHDR height 0",
            DIM,
            "rejected",
            lambda c: img(ihdr(8, 0), tx(c), idat()),
        ),
        (
            "both-zero",
            "IHDR 0x0",
            DIM,
            "rejected",
            lambda c: img(ihdr(0, 0), tx(c), idat()),
        ),
        (
            "one-by-one-with-64-bytes",
            "IHDR 1x1, IDAT holds 8x8 rows",
            DIM,
            "either",
            lambda c: img(ihdr(1, 1), tx(c), idat()),
        ),
        (
            "dims-65535-tiny-data",
            "IHDR 65535x65535 over 8x8 worth of data",
            "pixel-flood",
            "either",
            lambda c: img(ihdr(65535, 65535), tx(c), idat()),
        ),
        (
            "width-2pow31",
            "IHDR width 2^31, above the 2^31-1 limit",
            DIM,
            "rejected",
            lambda c: img(ihdr(0x80000000, 1), tx(c), idat()),
        ),
        (
            "height-2pow31",
            "IHDR height 2^31",
            DIM,
            "rejected",
            lambda c: img(ihdr(1, 0x80000000), tx(c), idat()),
        ),
        (
            "width-u32-max",
            "IHDR width 0xFFFFFFFF",
            DIM,
            "rejected",
            lambda c: img(ihdr(0xFFFFFFFF, 1), tx(c), idat()),
        ),
        (
            "width-2pow31-minus-1",
            "IHDR width 2^31-1, the largest value the spec allows, far beyond any Policy limit",
            DIM,
            "rejected",
            lambda c: img(ihdr(0x7FFFFFFF, 1), tx(c), idat()),
        ),
        (
            "rgb-row-bytes-wrap-u32",
            "width*3 wraps a 32-bit multiply to 2",
            DIM,
            "rejected",
            lambda c: img(ihdr(0x55555556, 1, 8, 2), tx(c), idat()),
        ),
        (
            "rgba-row-bytes-wrap-u32",
            "width*4 wraps a 32-bit multiply to 4",
            DIM,
            "rejected",
            lambda c: img(ihdr(0x40000001, 1, 8, 6), tx(c), idat()),
        ),
        (
            "area-wraps-u32",
            "width*height = 2^32 wraps to 0",
            DIM,
            "rejected",
            lambda c: img(ihdr(65536, 65536), tx(c), idat()),
        ),
        (
            "area-wraps-u64",
            "width*height*8 overflows 64 bits",
            DIM,
            "rejected",
            lambda c: img(ihdr(0x7FFFFFFF, 0x7FFFFFFF, 16, 6), tx(c), idat()),
        ),
        (
            "depth-invalid",
            "bit depth 3",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 3, 0), tx(c), idat()),
        ),
        (
            "depth16-with-palette",
            "bit depth 16 with colour type 3",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 16, 3), tx(c), idat()),
        ),
        (
            "colour-type-1",
            "colour type 1",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 8, 1), tx(c), idat()),
        ),
        (
            "colour-type-5",
            "colour type 5",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 8, 5), tx(c), idat()),
        ),
        (
            "compression-method-1",
            "compression method 1",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 8, 0, 1), tx(c), idat()),
        ),
        (
            "filter-method-1",
            "filter method 1",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 8, 0, 0, 1), tx(c), idat()),
        ),
        (
            "interlace-method-2",
            "interlace method 2",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 8, 0, 0, 0, 2), tx(c), idat()),
        ),
        (
            "palette-image-without-plte",
            "colour type 3 and no PLTE",
            OOB,
            "rejected",
            lambda c: img(ihdr(8, 8, 8, 3), tx(c), idat(bytes(72))),
        ),
        (
            "plte-257-entries",
            "PLTE with 257 entries",
            OOB,
            "rejected",
            lambda c: img(
                ihdr(8, 8, 8, 3), chunk(b"PLTE", bytes(771)), tx(c), idat(bytes(72))
            ),
        ),
        (
            "plte-length-not-multiple-of-3",
            "PLTE length 4",
            OOB,
            "rejected",
            lambda c: img(
                ihdr(8, 8, 8, 3), chunk(b"PLTE", bytes(4)), tx(c), idat(bytes(72))
            ),
        ),
        (
            "plte-in-greyscale",
            "PLTE in a greyscale image",
            OOB,
            "either",
            lambda c: img(ihdr(), chunk(b"PLTE", bytes(12)), tx(c), idat()),
        ),
        (
            "plte-beyond-bit-depth",
            "200 palette entries for 4-bit pixels",
            OOB,
            "rejected",
            lambda c: img(
                ihdr(8, 8, 4, 3), chunk(b"PLTE", bytes(600)), tx(c), idat(bytes(40))
            ),
        ),
        (
            "trns-longer-than-palette",
            "tRNS has 200 entries, palette 2",
            OOB,
            "rejected",
            lambda c: img(
                ihdr(8, 8, 8, 3),
                pal,
                chunk(b"tRNS", bytes(200)),
                tx(c),
                idat(bytes(72)),
            ),
        ),
        (
            "idat-index-beyond-palette",
            "pixel indices 255 over a 2-entry palette",
            OOB,
            "either",
            lambda c: img(
                ihdr(8, 8, 8, 3), pal, tx(c), idat((b"\0" + b"\xff" * 8) * 8)
            ),
        ),
        (
            "idat-length-exceeds-file",
            "IDAT length 2^31-1, 8 bytes follow",
            CHUNK,
            "rejected",
            lambda c: assemble(
                ihdr(), tx(c), chunk(b"IDAT", b"x" * 8, length=0x7FFFFFFF)
            ),
        ),
        (
            "chunk-length-u32-max",
            "chunk length 0xFFFFFFFF",
            CHUNK,
            "rejected",
            lambda c: assemble(
                ihdr(), tx(c), chunk(b"IDAT", b"x" * 8, length=0xFFFFFFFF)
            ),
        ),
        (
            "chunk-length-plus-12-wraps",
            "chunk length + 12 wraps a 32-bit add",
            CHUNK,
            "rejected",
            lambda c: assemble(
                ihdr(), tx(c), chunk(b"IDAT", b"x" * 8, length=0xFFFFFFF8)
            ),
        ),
        (
            "ihdr-length-12",
            "IHDR with 12 data bytes",
            CHUNK,
            "rejected",
            lambda c: img(
                chunk(b"IHDR", be32(8) + be32(8) + bytes([8, 0, 0, 0, 0, 1, 2, 3, 4])),
                tx(c),
                idat(),
            ),
        ),
        (
            "ihdr-length-5",
            "IHDR with 5 data bytes",
            CHUNK,
            "rejected",
            lambda c: img(chunk(b"IHDR", be32(8) + b"\x08"), tx(c), idat()),
        ),
        (
            "ihdr-crc-wrong",
            "wrong IHDR CRC",
            CHUNK,
            "rejected",
            lambda c: img(ihdr(crc=0), tx(c), idat()),
        ),
        (
            "idat-crc-wrong",
            "wrong IDAT CRC",
            CHUNK,
            "rejected",
            lambda c: img(
                ihdr(), tx(c), chunk(b"IDAT", zlib_stored(gray_rows()), crc=0)
            ),
        ),
        (
            "zlib-header-check-bits",
            "zlib FCHECK wrong",
            "codec-state-confusion",
            "rejected",
            lambda c: img(
                ihdr(),
                tx(c),
                chunk(b"IDAT", b"\x78\x00" + zlib_stored(gray_rows())[2:]),
            ),
        ),
        (
            "zlib-preset-dictionary",
            "zlib header sets FDICT",
            "codec-state-confusion",
            "rejected",
            lambda c: img(
                ihdr(),
                tx(c),
                chunk(b"IDAT", b"\x78\x20" + be32(0) + zlib_stored(gray_rows())[2:]),
            ),
        ),
        (
            "zlib-adler-wrong",
            "wrong adler32 trailer",
            "codec-state-confusion",
            "either",
            lambda c: img(
                ihdr(), tx(c), chunk(b"IDAT", zlib_stored(gray_rows())[:-4] + be32(0))
            ),
        ),
        (
            "filter-type-7",
            "scanline filter byte 7",
            OOB,
            "rejected",
            lambda c: img(ihdr(), tx(c), idat(gray_rows(filt=7))),
        ),
        (
            "filter-type-255",
            "scanline filter byte 255",
            OOB,
            "rejected",
            lambda c: img(ihdr(), tx(c), idat(gray_rows(filt=255))),
        ),
        (
            "idat-extra-rows",
            "16 rows of data for an 8-row image",
            OOB,
            "either",
            lambda c: img(ihdr(), tx(c), idat(gray_rows(h=16))),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk("png", "truncation", n, f"PNG truncated: {why}", OOB, "either", b)
        for n, why, b in _trunc_rows()
    ]
    out += [
        mk("png", "lying-header", n, f"PNG lying structure: {t}", bug, ex, b)
        for n, t, bug, ex, b in _lying_rows()
    ]
    return out
