"""Inert structural reproducers for named past CVEs of the M1 formats.

Every id below was read on NVD (services.nvd.nist.gov, 2026-12-05) before it was written here. Where
the public description gives the malformed field, the entry builds that field and says so
(`generator`); where only the bug class is public, it builds the same kind of lie and says so
(`structural-analogue`). No entry carries code, a working trigger heap layout, or a network target.
"""

from __future__ import annotations

from .apng import actl, fctl, fdat
from .bmp import bmp, info_header
from .core import Variant, be32, le16, le32, mk, zlib_stored, zlib_zero_run
from .gif import PALETTE2, comment, desc, frame, gce, gif, image_data, lsd, lzw_zero_run
from .hostile import gif_256
from .jpeg import EOI, SCAN, SOI, com, dht_pair, dqt, seg, sof, sos
from .png import assemble, chunk, gray_rows, idat, ihdr, img, tx
from .tifflib import (
    ASCII,
    BYTE,
    LONG,
    SHORT,
    ascii_,
    base_tags,
    exif_block,
    long,
    short,
    tiff,
)
from .webp import EXIF_FLAG, ck, lossless, riff, vp8x

NVD = "https://nvd.nist.gov/vuln/detail/"


def cve(
    cid: str,
    fmt: str,
    name: str,
    title: str,
    bug: str,
    expect: str,
    build,
    affected: str,
    note: str = "",
    fit: str = "",
    **kw,
) -> Variant:
    """`fit` explains a bug_class that is only the nearest entry in the skill's list."""
    repro = "structural-analogue" if note else "generator"
    title = f"{title} [bug_class is the nearest fit: {fit}]" if fit else title
    return mk(
        fmt,
        "cve",
        name,
        f"{cid}: {title}",
        bug,
        expect,
        build,
        slug=f"{cid}-{fmt}-{name}",
        id=cid,
        affected=affected,
        sources=(NVD + cid,),
        reproducer=repro,
        analogue_note=note,
        **kw,
    )


def _webp_complete_2328(c: bytes) -> bytes:
    lengths = [11] * 1768 + [
        12
    ] * 560  # Kraft sum exactly 1 over the 256+24+2^11 alphabet
    return riff(
        vp8x(EXIF_FLAG)
        + lossless(green_lengths=lengths, cache_bits=11, syms=[0] * 16)
        + ck(b"EXIF", exif_block(c))
    )


def _webp_oversub_2328(c: bytes) -> bytes:
    lengths = [11] * 2328  # Kraft sum 1.14
    return riff(
        vp8x(EXIF_FLAG)
        + lossless(green_lengths=lengths, cache_bits=11, syms=[0] * 16)
        + ck(b"EXIF", exif_block(c))
    )


def _jpeg_sos(c: bytes, ncomp: int) -> bytes:
    scan = sos(tuple((i + 1, 0) for i in range(ncomp)))
    return SOI + com(c) + dqt() + sof() + dht_pair() + scan + SCAN + EOI


def _png_row_factor(c: bytes) -> bytes:
    return img(ihdr(0xFFFFFFFF, 1, 8, 0), tx(c), idat())


def _apng_wide_frame(c: bytes) -> bytes:
    wide = zlib_stored(gray_rows(w=64, h=8))
    return img(
        ihdr(), tx(c), actl(2), fctl(0), idat(), fctl(1, w=64, h=8), fdat(2, wide)
    )


def _apng_big_canvas(c: bytes) -> bytes:
    return img(
        ihdr(30000, 30000), tx(c), actl(2), fctl(0, dispose=1), idat(), fctl(1), fdat(2)
    )


def _tiff_ycbcr_tiled(c: bytes) -> bytes:
    t = base_tags(c)
    for tag in (273, 278, 279):
        t.pop(tag)
    t.update(
        {
            262: short(262, 6),
            277: short(277, 3),
            322: long(322, 16),
            323: long(323, 16),
            324: (324, LONG, 1, None),
            325: long(325, 384),
            530: (530, SHORT, 2, le16(2) + le16(2)),
            258: (258, SHORT, 3, le16(8) * 3),
        }
    )
    return tiff(t, strips=bytes(384))


def _tiff_fp_predictor(c: bytes) -> bytes:
    t = base_tags(c)
    z = zlib_stored(bytes(8))
    t.update(
        {
            258: short(258, 1),
            259: short(259, 8),
            317: short(317, 3),
            279: long(279, len(z)),
            278: long(278, 8),
        }
    )
    return tiff(t, strips=z)


def _tiff_short_pair(c: bytes) -> bytes:
    t = base_tags(c)
    t[297] = (
        297,
        SHORT,
        0xFFFFFF00,
        bytes(8),
    )  # PageNumber is a SHORT pair; the count is a lie
    return tiff(t)


def _png_phantom_fctl(c: bytes, length: int) -> bytes:
    return assemble(
        ihdr(), tx(c), actl(1), chunk(b"fcTL", b"\0" * 26, length=length), idat()
    )


def _mvg(c: bytes) -> bytes:
    return (
        b"push graphic-context\nviewbox 0 0 64 64\nfill 'url(https://example.invalid/"
        + c
        + b".jpg)'\ndraw circle 32,32 32,8\npop graphic-context\n"
    )


AFF_PNG = "libpng before 1.5.21 and 1.6.x before 1.6.16"


def variants() -> list[Variant]:
    out = [
        cve(
            "CVE-2023-4863",
            "webp",
            "huffman-complete-2328-alphabet",
            "complete prefix code over the largest green alphabet (colour cache 11 bits), long codes forcing second-level tables",
            "heap-out-of-bounds-write",
            "either",
            _webp_complete_2328,
            "libwebp before 1.3.2; Chrome before 116.0.5845.187",
            note="Analogous: a VP8L normal prefix code over the 256+24+2^11 alphabet whose code lengths are complete and mostly above the 8-bit root table. Not analogous: the specific length histogram that makes BuildHuffmanTable exceed its precomputed second-level table size; a patched decoder decodes this file normally.",
        ),
        cve(
            "CVE-2023-4863",
            "webp",
            "huffman-oversubscribed-2328-alphabet",
            "oversubscribed prefix code (Kraft sum 1.14) over the same alphabet",
            "table-oversubscription",
            "rejected",
            _webp_oversub_2328,
            "libwebp before 1.3.2; Chrome before 116.0.5845.187",
            note="Analogous: the same alphabet and a code-length list that the table builder must refuse. Not analogous: the crafted valid histogram of the real exploit.",
        ),
        cve(
            "CVE-2004-0200",
            "jpeg",
            "com-length-1",
            "COM segment with length field 1 (length minus 2 underflows)",
            "heap-out-of-bounds-write",
            "rejected",
            lambda c: (
                SOI
                + seg(0xFE, c, length=1)
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
            "Microsoft GDI+ (GDIPlus.dll) JPEG parser",
        ),
        cve(
            "CVE-2004-0200",
            "jpeg",
            "com-length-0",
            "COM segment with length field 0",
            "heap-out-of-bounds-write",
            "rejected",
            lambda c: (
                SOI
                + seg(0xFE, c, length=0)
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
            "Microsoft GDI+ (GDIPlus.dll) JPEG parser",
        ),
        cve(
            "CVE-2012-2806",
            "jpeg",
            "sos-255-components",
            "SOS header declaring 255 components",
            "heap-out-of-bounds-write",
            "rejected",
            lambda c: _jpeg_sos(c, 255),
            "libjpeg-turbo 1.2.0",
        ),
        cve(
            "CVE-2014-9495",
            "png",
            "very-wide-interlaced",
            "Adam7 interlaced RGBA with width 2^30",
            "heap-out-of-bounds-write",
            "rejected",
            lambda c: img(ihdr(1 << 30, 1, 8, 6, 0, 0, 1), tx(c), idat()),
            AFF_PNG + " on 64-bit systems",
            note="Analogous: a very wide interlaced image whose row-size arithmetic is large. Not analogous: the exact width that overflowed png_combine_row, and the heap layout.",
        ),
        cve(
            "CVE-2015-0973",
            "png",
            "idat-large-width",
            "IDAT data for a 2^29-wide 16-bit RGBA image",
            "heap-out-of-bounds-write",
            "rejected",
            lambda c: img(
                ihdr(1 << 29, 1, 16, 6), tx(c), chunk(b"IDAT", zlib_zero_run(1 << 20))
            ),
            AFF_PNG,
            note="Analogous: a large width with real IDAT data behind it. Not analogous: the exact width and row buffer sizes of png_read_IDAT_data.",
        ),
        cve(
            "CVE-2015-8126",
            "png",
            "plte-256-entries-at-1-bit",
            "1-bit palette image with a 256-entry PLTE",
            "heap-out-of-bounds-write",
            "either",
            lambda c: img(
                ihdr(8, 8, 1, 3),
                chunk(b"PLTE", bytes(768)),
                tx(c),
                idat(bytes([0, 0]) * 8),
            ),
            "libpng before 1.0.64, 1.2.x before 1.2.54, 1.4.x before 1.4.17, 1.5.x before 1.5.24, 1.6.x before 1.6.19",
        ),
        cve(
            "CVE-2018-13785",
            "png",
            "row-factor-wraps-to-zero",
            "8-bit grey with width 0xFFFFFFFF so width*channels+1 wraps to 0",
            "dimension-integer-overflow",
            "rejected",
            _png_row_factor,
            "libpng 1.6.34",
            fit="divide-by-zero caused by an overflowed size",
            note="Analogous: IHDR chosen so a 32-bit row-size expression wraps to 0. Not analogous: libpng 1.6.34 may have accepted a width above 2^31-1 at that point; current decoders reject it earlier.",
        ),
        cve(
            "CVE-2017-6962",
            "apng",
            "chunk-length-plus-12-wraps",
            "chunk length 0xFFFFFFF4 so length+12 wraps to 0",
            "container-chunk-overflow",
            "rejected",
            lambda c: _png_phantom_fctl(c, 0xFFFFFFF4),
            "apng2gif 1.7",
        ),
        cve(
            "CVE-2017-6961",
            "apng",
            "chunk-length-huge-allocation",
            "chunk length 0x7FFFFFF0 driving an allocation",
            "container-chunk-overflow",
            "rejected",
            lambda c: _png_phantom_fctl(c, 0x7FFFFFF0),
            "apng2gif 1.7",
        ),
        cve(
            "CVE-2026-42169",
            "apng",
            "fctl-wider-than-ihdr",
            "fcTL width 64 inside an 8-wide IHDR, with matching frame data",
            "heap-out-of-bounds-write",
            "rejected",
            _apng_wide_frame,
            "GIMP APNG loader",
        ),
        cve(
            "CVE-2026-112399",
            "apng",
            "huge-canvas-small-first-frame-background-dispose",
            "30000x30000 canvas, 8x8 first frame, dispose-to-background",
            "pixel-flood",
            "either",
            _apng_big_canvas,
            "Pillow 8.1.0 until 13.0.0",
            max_memory_mb=64,
        ),
        cve(
            "CVE-2022-45198",
            "gif",
            "lzw-amplification-2pow28",
            "LZW stream amplifying to 2^28 pixels in a 16384x16384 frame",
            "decompression-bomb",
            "either",
            lambda c: gif(
                comment(c),
                desc(w=16384, h=16384) + image_data(lzw_zero_run(1 << 28)),
                screen=lsd(16384, 16384),
            ),
            "Pillow before 9.2.0",
        ),
        cve(
            "CVE-2015-7555",
            "gif",
            "screen-width-65535-over-small-frame",
            "logical screen width 65535 over a 4x4 frame",
            "heap-out-of-bounds-write",
            "either",
            lambda c: gif(comment(c), frame(), screen=lsd(65535, 4)),
            "giflib 5.1.1 (giffix)",
            note="Analogous: a crafted logical screen width. Not analogous: the exact width and frame geometry giffix mishandled.",
        ),
        cve(
            "CVE-2019-15133",
            "gif",
            "image-height-zero",
            "logical screen and image descriptor height 0",
            "dimension-integer-overflow",
            "rejected",
            lambda c: gif(
                comment(c), desc(w=4, h=0) + image_data(b"\x44\x01"), screen=lsd(4, 0)
            ),
            "GIFLIB before 2019-02-16",
            fit="divide-by-zero on a size field",
        ),
        cve(
            "CVE-2018-11490",
            "gif",
            "lzw-table-full-without-clear",
            "5000 LZW codes without a clear code (table index past 4095)",
            "heap-out-of-bounds-write",
            "either",
            lambda c: gif_256(c, 5000),
            "GIFLIB DGifDecompressLine (possibly 3.0.x), sam2p 0.49.4",
            note="Analogous: a code stream that keeps adding table entries after the 4096-entry table is full. Not analogous: the decoder-internal RunningCode state at the failing index.",
        ),
        cve(
            "CVE-2018-14498",
            "bmp",
            "palette-index-out-of-range",
            "8-bit BMP with 4 palette entries and pixel indices 200..215",
            "heap-out-of-bounds-read",
            "either",
            lambda c: bmp(info_header(clrused=4), gap=c, pixels=bytes(range(200, 216))),
            "libjpeg-turbo through 1.5.90, MozJPEG through 3.3.1 (rdbmp.c)",
        ),
        cve(
            "CVE-2018-1152",
            "bmp",
            "width-zero-24bpp",
            "24-bit BMP with width 0",
            "dimension-integer-overflow",
            "rejected",
            lambda c: bmp(
                info_header(0, 4, 24, clrused=0), palette=b"", gap=c, pixels=bytes(48)
            ),
            "libjpeg-turbo 1.5.90",
            fit="divide-by-zero on a size field",
            note="Analogous: a zero dimension in a crafted BMP. Not analogous: the exact field libjpeg-turbo divided by.",
        ),
        cve(
            "CVE-2006-3459",
            "tiff",
            "short-pair-count-0xffffff00",
            "SHORT-pair tag (PageNumber) with count 0xFFFFFF00",
            "container-chunk-overflow",
            "rejected",
            _tiff_short_pair,
            "libtiff before 3.8.2",
            fit="NVD names stack-based buffer overflows; the skill's list has no stack class, so a count field larger than its payload",
        ),
        cve(
            "CVE-2018-5784",
            "tiff",
            "entry-count-65535-and-ifd-loop",
            "IFD declaring 65535 entries, 10 present, next-IFD pointing at itself",
            "recursion-bomb",
            "rejected",
            lambda c: tiff(base_tags(c), declared_count=0xFFFF, next_ifd=8),
            "LibTIFF 4.0.9 and earlier",
        ),
        cve(
            "CVE-2016-3622",
            "tiff",
            "fp-predictor-with-1-bit-samples",
            "Predictor 3 (floating point) on 1-bit samples",
            "dimension-integer-overflow",
            "either",
            _tiff_fp_predictor,
            "LibTIFF 4.0.6 and earlier (tiff2rgba)",
            fit="divide-by-zero on a size field",
            note="Analogous: the floating-point predictor requested on sub-byte samples, the believed zero-divisor. Not analogous: NVD names fpAcc and a divide-by-zero without the field, so the trigger is unverified against the patch.",
        ),
        cve(
            "CVE-2021-25289",
            "tiff",
            "tiled-ycbcr-subsampled",
            "tiled YCbCr 4:2:0 image with 16x16 tiles over an 8x8 image",
            "heap-out-of-bounds-write",
            "either",
            _tiff_ycbcr_tiled,
            "Pillow before 8.1.1 (also CVE-2020-35654, before 8.1.0)",
            note="Analogous: a tiled YCbCr image whose tile geometry and subsampling disagree with the image. Not analogous: the exact RGBA-mode interpretation conflict with LibTIFF.",
        ),
        cve(
            "CVE-2016-3714",
            "png",
            "mvg-text-with-png-extension",
            "MVG drawing script saved under an image extension (content sniffing)",
            "script-or-action",
            "rejected",
            _mvg,
            "ImageMagick before 6.9.3-10 and 7.x before 7.0.1-1 (ImageTragick)",
            note="Analogous: a non-image text script delivered as an image, the vector the CVE used. Not analogous: it carries no shell metacharacter, no delegate command and only a reserved .invalid URL, so it cannot run anything.",
        ),
    ]
    _ = (ASCII, BYTE, ascii_, be32, le32, gce, PALETTE2, lzw_zero_run)
    return out
