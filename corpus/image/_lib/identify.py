"""Inert identify entries: JPEG 2000 (JP2 boxes and a raw codestream) and the vendor camera-RAW headers.

Each input is the smallest header that the identify guest's signature rules (design images-ir.md section 4.3)
name, then a few inert bytes: a canary where metadata would sit and nothing that a decoder could act on.
The files name their format and hold no decodable image, with one deliberate exception: cr2-precedence-over-valid-tiff carries a complete 8x8 TIFF page behind the CR2 marker, because the CR2 rule must win before TIFF is tried. Apart from that page, sizes and offsets are zero or point at the canary
itself. The expected outcome of every entry is a typed refusal before any decoder exists:
`unsupported-format` naming the format, or `unknown-format` for the near misses that must not match.
"""

from __future__ import annotations

import struct
from collections.abc import Callable

from .core import Variant, be16, be32, le16, le32, mk
from .identify_codes import typed_code
from .tifflib import (
    Tag,
    ascii_,
    base_tags,
    ifd_at,
    strip_data,
)

FAMILY = "identify"
BUG = "codec-state-confusion"
AFFECTED = "any pipeline that routes a file by its first bytes; here the identify guest, which refuses every entry of this family before a decoder is built"
Build = Callable[[bytes], bytes]


def entry(fmt: str, name: str, title: str, build: Build, **kw) -> Variant:
    kw.setdefault("affected", AFFECTED)
    typed = typed_code(f"class-{FAMILY}-{fmt}-{name}")
    if typed.keys() & kw.keys():
        raise ValueError(
            f"identify entry {name}: the typed code comes from identify_codes"
        )
    kw.update(typed)
    return mk(fmt, FAMILY, name, title, BUG, "rejected", build, **kw)


# ---- JPEG 2000 ------------------------------------------------------------------------------------------
JP2_SIGNATURE = b"\x00\x00\x00\x0cjP  \r\n\x87\n"
SOC, SIZ, COD, QCD, COM, SOT, SOD, EOC = (
    b"\xff\x4f",
    b"\xff\x51",
    b"\xff\x52",
    b"\xff\x5c",
    b"\xff\x64",
    b"\xff\x90",
    b"\xff\x93",
    b"\xff\xd9",
)


def box(kind: bytes, payload: bytes) -> bytes:
    return be32(8 + len(payload)) + kind + payload


def siz_segment() -> bytes:
    """SIZ for one 1x1 component of 8 bits; Lsiz is 38 + 3 per component."""
    body = be16(0) + be32(1) * 2 + be32(0) * 2 + be32(1) * 2 + be32(0) * 2
    body += be16(1) + bytes([7, 1, 1])
    return SIZ + be16(2 + len(body)) + body


def codestream(canary: bytes) -> bytes:
    """SOC, SIZ, COD, QCD, a COM holding the canary, one empty tile-part, EOC."""
    cod = COD + be16(12) + bytes([0, 0]) + be16(1) + bytes([0, 0, 4, 4, 0, 1])
    qcd = QCD + be16(4) + bytes([0x40, 0x40])
    com = COM + be16(4 + len(canary)) + be16(1) + canary
    tile_part = SOT + be16(10) + be16(0) + be32(14) + bytes([0, 1]) + SOD
    return SOC + siz_segment() + cod + qcd + com + tile_part + EOC


def jp2(brand: bytes, compatible: tuple[bytes, ...]) -> Build:
    def build(canary: bytes) -> bytes:
        ftyp = box(b"ftyp", brand + be32(0) + b"".join(compatible))
        ihdr = box(b"ihdr", be32(1) * 2 + be16(1) + bytes([7, 7, 0, 0]))
        colr = box(b"colr", bytes([1, 0, 0]) + be32(16))
        jp2h = box(b"jp2h", ihdr + colr)
        return (
            JP2_SIGNATURE
            + ftyp
            + jp2h
            + box(b"free", canary)
            + box(b"jp2c", codestream(canary))
        )

    return build


def jp2_variants() -> list[Variant]:
    names = {
        "jp2": (b"jp2 ", (b"jp2 ",), "JP2 (brand jp2)"),
        "jpx": (b"jpx ", (b"jp2 ", b"jpx "), "JPX (brand jpx)"),
        "jpm": (b"jpm ", (b"jp2 ", b"jpm "), "JPM (brand jpm)"),
        "jph": (
            b"jph ",
            (b"jp2 ", b"jph "),
            "JPH (brand jph, High-Throughput JPEG 2000)",
        ),
    }
    out = [
        entry(
            "jp2",
            f"signature-box-{key}",
            f"{label}: signature box, ftyp, header boxes, a free box with the canary and an empty codestream; named jpeg2000, refused",
            jp2(brand, compat),
        )
        for key, (brand, compat, label) in names.items()
    ]
    out += [
        entry(
            "jp2",
            "signature-box-only",
            "the 12-byte JP2 signature box and nothing else; still named jpeg2000, refused",
            lambda c: JP2_SIGNATURE,
        ),
        entry(
            "jp2",
            "signature-box-truncated-11-bytes",
            "the JP2 signature box cut one byte short; no signature, unknown-format",
            lambda c: JP2_SIGNATURE[:11],
        ),
        entry(
            "jp2",
            "jp2-brand-in-ftyp-at-offset-4",
            "an ISO box file whose ftyp (not a JP2 signature box) names the brand jp2; matches no rule, unknown-format",
            lambda c: box(b"ftyp", b"jp2 " + be32(0) + b"jp2 ") + box(b"free", c),
        ),
        entry(
            "j2k",
            "codestream-soc-siz",
            "raw JPEG 2000 codestream: SOC then SIZ, a COM with the canary, an empty tile-part and EOC; named jpeg2000, refused",
            codestream,
        ),
        entry(
            "j2k",
            "codestream-soc-then-eoc",
            "SOC followed by EOC instead of SIZ; matches no rule, unknown-format",
            lambda c: SOC + EOC + c,
        ),
        entry(
            "j2k",
            "codestream-cod-before-siz",
            "SOC followed by COD where SIZ must come first; matches no rule, unknown-format",
            lambda c: SOC + COD + be16(12) + bytes(10) + c,
        ),
    ]
    return out


# ---- TIFF-shaped RAW headers (CR2, ORF, RW2) --------------------------------------------------------------
def text_tags(make: bytes, canary: bytes) -> list[Tag]:
    return [ascii_(271, make), ascii_(270, canary)]


def cr2_header() -> bytes:
    """TIFF header with `CR` 2.0 at offset 8 and a RAW IFD offset of 0; IFD0 follows at 16."""
    return b"II*\0" + le32(16) + b"CR\x02\x00" + le32(0)


def cr2(canary: bytes) -> bytes:
    """CR2 header, then IFD0 at 16 with Make and a description."""
    return cr2_header() + ifd_at(16, text_tags(b"Canon", canary), "<")


def cr2_over_valid_tiff(canary: bytes) -> bytes:
    """The same CR2 header over IFD0 that describes a complete 8x8 grey TIFF page: a TIFF decoder would take it."""
    tags = list(base_tags(canary).values())
    return cr2_header() + ifd_at(16, tags, "<", strip_data())


def orf(magic: bytes, e: str) -> Build:
    def build(canary: bytes) -> bytes:
        return (
            magic
            + struct.pack(e + "I", 8)
            + ifd_at(8, text_tags(b"OLYMPUS", canary), e)
        )

    return build


def rw2(canary: bytes) -> bytes:
    """`II` 0x0055, the first IFD at 24 behind a 16-byte `Panasonic` banner."""
    banner = b"Panasonic\0".ljust(16, b"\0")
    return (
        b"IIU\0" + le32(24) + banner + ifd_at(24, text_tags(b"Panasonic", canary), "<")
    )


# ---- the other vendor RAW containers --------------------------------------------------------------------
def crw(canary: bytes) -> bytes:
    """CIFF: `II`, header length 26, `HEAPCCDR`, version 1.2, then a heap with one string record."""
    header = b"II" + le32(26) + b"HEAPCCDR" + le32(0x00010002) + bytes(8)
    data = canary + b"\0"
    table = le16(1) + le16(0x0805) + le32(len(data)) + le32(0)
    return header + data + table + le32(len(data))


def raf(canary: bytes) -> bytes:
    """`FUJIFILMCCD-RAW `, version, camera id, model, directory version, reserved bytes, six zero offsets."""
    head = (
        b"FUJIFILMCCD-RAW "
        + b"0201"
        + b"OPENCDR0"
        + b"INERT FIXTURE".ljust(32, b"\0")
        + b"0100"
    )
    return head + bytes(20) + be32(0) * 6 + canary + b"\0"


def mrw(canary: bytes) -> bytes:
    """`\\0MRM`, the data offset, then a PRD block and a padding block holding the canary."""
    prd = b"\0PRD" + be32(24) + b"27730001" + bytes(16)
    pad = b"\0PAD" + be32(len(canary)) + canary
    blocks = prd + pad
    return b"\0MRM" + be32(len(blocks)) + blocks


def x3f(canary: bytes) -> bytes:
    """`FOVb`, version 2.3, a zero identifier, a 1x1 size, the canary as data and an empty directory."""
    header = (
        b"FOVb" + le32(0x00020003) + bytes(16) + le32(0) + le32(1) + le32(1) + le32(0)
    )
    directory_at = len(header) + len(canary)
    directory = b"SECd" + le32(0x00020001) + le32(0)
    return header + canary + directory + le32(directory_at)


# ---- Canon CR3 (ISO base media file format) ----------------------------------------------------------------
def cr3(major: bytes, compatible: tuple[bytes, ...]) -> Build:
    def build(canary: bytes) -> bytes:
        ftyp = box(b"ftyp", major + be32(1) + b"".join(compatible))
        return ftyp + box(b"moov", box(b"free", canary))

    return build


def raw_variants() -> list[Variant]:
    return [
        entry(
            "cr2",
            "tiff-header-cr-marker",
            "CR2: TIFF header with `CR` 2.0 at offset 8 and a small IFD0; named cr2, refused",
            cr2,
        ),
        entry(
            "cr2",
            "precedence-over-valid-tiff",
            "CR2 marker over an IFD0 that is a complete 8x8 grey TIFF page: cr2 is tested before TIFF, so refused as cr2 and never decoded as TIFF",
            cr2_over_valid_tiff,
        ),
        entry(
            "crw",
            "ciff-heapccdr",
            "CRW: CIFF header with HEAPCCDR at offset 6 and a one-record heap; named crw, refused",
            crw,
        ),
        entry(
            "cr3",
            "ftyp-crx-major",
            "CR3: ftyp with major brand crx and a free box holding the canary; named cr3, refused",
            cr3(b"crx ", (b"crx ", b"isom")),
        ),
        entry(
            "cr3",
            "ftyp-crx-compatible-only",
            "CR3: major brand isom with crx among the compatible brands (brands are read as a set); named cr3, refused",
            cr3(b"isom", (b"isom", b"crx ")),
        ),
        entry(
            "cr3",
            "ftyp-crx-and-mif1",
            "CR3 whose compatible brands also name mif1: cr3 is tested before heif, so named cr3",
            cr3(b"crx ", (b"mif1", b"crx ")),
        ),
        entry(
            "orf",
            "iiro-little-endian",
            "ORF: `IIRO` header and a small IFD; named orf, refused",
            orf(b"IIRO", "<"),
        ),
        entry(
            "orf",
            "iirs-little-endian",
            "ORF: `IIRS` header (later Olympus bodies) and a small IFD; named orf, refused",
            orf(b"IIRS", "<"),
        ),
        entry(
            "orf",
            "mmor-big-endian",
            "ORF: big-endian `MMOR` header and a small IFD; named orf, refused",
            orf(b"MMOR", ">"),
        ),
        entry(
            "rw2",
            "iiu-panasonic-banner",
            "RW2: `II` 0x0055 header, a Panasonic banner and a small IFD at offset 24; named rw2, refused",
            rw2,
        ),
        entry(
            "raf",
            "fujifilm-ccd-raw",
            "RAF: `FUJIFILMCCD-RAW ` header with zero offsets and the canary behind it; named raf, refused",
            raf,
        ),
        entry(
            "mrw",
            "mrm-prd-block",
            "MRW: `\\0MRM` header with a PRD block and a padding block holding the canary; named mrw, refused",
            mrw,
        ),
        entry(
            "x3f",
            "fovb-empty-directory",
            "X3F: `FOVb` header with the canary as data and an empty directory; named x3f, refused",
            x3f,
        ),
    ]


def variants() -> list[Variant]:
    return jp2_variants() + raw_variants()
