"""JPEG families: Huffman tables, bombs and floods, marker structure, hostile APPn segments."""

from __future__ import annotations

from .core import Variant, be16, be32, le32, mk
from .jpeg import (
    EOI,
    OOB,
    SCAN,
    SOI,
    app0,
    base_jpeg,
    com,
    dht,
    dht_pair,
    dqt,
    seg,
    sof,
    sos,
)
from .tifflib import exif_block, long, tiff

CC = "container-chunk-overflow"
Z15 = (0,) * 15


def _with_dc(table: bytes):
    """Baseline image whose DC Huffman table is replaced by a hostile DHT."""
    return lambda c: (
        SOI + com(c) + dqt() + sof() + table + dht(0x10) + sos() + SCAN + EOI
    )


def _icc(c: bytes, size: int, tags: int, seq: int = 1, count: int = 1) -> bytes:
    head = be32(size) + bytes(4) + b"\x02\x10\x00\x00" + b"mntrRGB XYZ " + bytes(12)
    head += b"acsp" + bytes(88)
    return seg(0xE2, b"ICC_PROFILE\0" + bytes([seq, count]) + head + be32(tags) + c)


def _mpf(c: bytes) -> bytes:
    entry = be32(0x030000) + be32(0xFFFFFFFF) + be32(0x7FFFFFF0) + bytes(4)
    ifd = [long(0xB001, 2), (0xB002, 7, 32, entry * 2)]
    return seg(0xE2, b"MPF\0" + tiff(ifd, strips=b"", e="<") + c)


def _iptc(c: bytes) -> bytes:
    record = b"\x1c\x02\x78" + be16(len(c)) + c
    irb = b"8BIM\x04\x04\x00\x00" + be32(len(record)) + record
    return seg(0xED, b"Photoshop 3.0\0" + irb)


def _nested(depth: int, c: bytes) -> bytes:
    body = base_jpeg(c)
    for _ in range(depth):
        body = (
            SOI
            + seg(0xE1, b"Exif\0\0" + body)
            + dqt()
            + sof()
            + dht_pair()
            + sos()
            + SCAN
            + EOI
        )
    return body


def _prog_flood(c: bytes) -> bytes:
    scans = (sos(ss=0, se=0) + b"\x00") * 20000
    return SOI + com(c) + dqt() + sof(marker=0xC2) + dht_pair() + scans + EOI


def _tables() -> list[tuple[str, str, object]]:
    syms = bytes(range(256))
    return [
        (
            "dht-oversubscribed-len1",
            "three codes of length 1 (Kraft sum 1.5)",
            _with_dc(dht(0x00, (3,) + Z15, b"\x00\x01\x02")),
        ),
        (
            "dht-oversubscribed-len2",
            "five codes of length 2 (Kraft sum 1.25)",
            _with_dc(dht(0x00, (0, 5) + (0,) * 14, bytes(5))),
        ),
        (
            "dht-all-ones-code",
            "two codes of length 1, the all-ones code is reserved",
            _with_dc(dht(0x00, (2,) + Z15, b"\x00\x01")),
        ),
        (
            "dht-oversubscribed-len1-plus-255-len8",
            "one code of length 1 and 255 codes of length 8",
            _with_dc(dht(0x00, (1,) + (0,) * 6 + (255,) + (0,) * 8, syms)),
        ),
        (
            "dht-counts-sum-510",
            "code counts sum to 510 with 510 symbols",
            _with_dc(dht(0x00, (255, 255) + (0,) * 14, bytes(255) + bytes(255))),
        ),
        (
            "dht-incomplete-single-len8",
            "one code of length 8, nothing else (incomplete code)",
            _with_dc(dht(0x00, (0,) * 7 + (1,) + (0,) * 8, b"\x00")),
        ),
    ]


def _bombs() -> list[tuple[str, str, str, object]]:
    return [
        (
            "progressive-scan-flood-20000",
            "20000 SOS scans in a progressive frame",
            "recursion-bomb",
            _prog_flood,
        ),
        (
            "comment-flood-1mib",
            "sixteen 64 KiB COM segments",
            "decompression-bomb",
            lambda c: (
                SOI
                + b"".join(com(c + b"A" * 65000) for _ in range(16))
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "app15-flood-100000",
            "100000 empty APP15 segments",
            "recursion-bomb",
            lambda c: (
                SOI
                + com(c)
                + seg(0xEF, b"") * 100000
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "rst-marker-flood-100000",
            "100000 restart markers inside the scan, DRI=1",
            "recursion-bomb",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + seg(0xDD, be16(1))
                + sos()
                + b"".join(b"\xff" + bytes([0xD0 + i % 8]) for i in range(100000))
                + EOI
            ),
        ),
        (
            "ff-fill-flood-100000",
            "100000 0xFF fill bytes before the next marker",
            "recursion-bomb",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + b"\xff" * 100000
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "dqt-redefinition-flood-5000",
            "5000 DQT redefinitions",
            "recursion-bomb",
            lambda c: (
                SOI + com(c) + dqt() * 5000 + sof() + dht_pair() + sos() + SCAN + EOI
            ),
        ),
    ]


def _structure() -> list[tuple[str, str, str, object]]:
    tail = lambda c: dqt() + sof() + dht_pair() + sos() + SCAN + EOI
    return [
        (
            "duplicate-soi",
            "two SOI markers",
            CC,
            lambda c: SOI + SOI + com(c) + tail(c),
        ),
        (
            "eoi-before-sos",
            "EOI before the scan",
            CC,
            lambda c: (
                SOI + com(c) + dqt() + sof() + dht_pair() + EOI + sos() + SCAN + EOI
            ),
        ),
        (
            "sof-after-scan-different-dims",
            "a second SOF with other dimensions after the scan",
            CC,
            lambda c: base_jpeg(c)[:-2] + sof(w=1, h=1) + EOI,
        ),
        (
            "duplicate-sof-different-dims",
            "two SOF0 segments with different dimensions",
            CC,
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof(w=8, h=8)
                + sof(w=65535, h=65535)
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "second-scan-after-baseline",
            "extra SOS after a complete baseline scan",
            CC,
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "sos-before-sof",
            "scan before any frame header",
            CC,
            lambda c: SOI + com(c) + dqt() + dht_pair() + sos() + SCAN + sof() + EOI,
        ),
        ("no-soi", "starts at APP0", CC, lambda c: app0() + com(c) + tail(c)),
        (
            "nested-jpeg-in-app1-depth-32",
            "APP1 holds a full JPEG whose APP1 holds a full JPEG, 32 levels",
            "recursion-bomb",
            lambda c: _nested(32, c),
        ),
        (
            "exif-ifd-loop",
            "APP1 Exif IFD whose Exif pointer and next-IFD point back to IFD0",
            "recursion-bomb",
            lambda c: (
                SOI + seg(0xE1, b"Exif\0\0" + exif_block(c, looping=True)) + tail(c)
            ),
        ),
        (
            "exif-entry-count-0xffff",
            "Exif IFD declaring 65535 entries",
            OOB,
            lambda c: (
                SOI
                + seg(0xE1, b"Exif\0\0" + tiff([], strips=c, declared_count=0xFFFF))
                + tail(c)
            ),
        ),
        (
            "exif-ifd-offset-past-end",
            "Exif header pointing its IFD beyond the segment",
            OOB,
            lambda c: (
                SOI + seg(0xE1, b"Exif\0\0II*\0" + le32(0x7FFFFFF0) + c) + tail(c)
            ),
        ),
        (
            "icc-profile-size-u32-max",
            "ICC profile header declares 0xFFFFFFFF bytes",
            OOB,
            lambda c: SOI + _icc(c, 0xFFFFFFFF, 1) + tail(c),
        ),
        (
            "icc-tag-count-u32-max",
            "ICC tag count 0xFFFFFFFF with no tag table",
            OOB,
            lambda c: SOI + _icc(c, 160, 0xFFFFFFFF) + tail(c),
        ),
        (
            "icc-chunk-sequence-lie",
            "ICC chunk 5 of 2",
            CC,
            lambda c: SOI + _icc(c, 160, 0, seq=5, count=2) + tail(c),
        ),
        (
            "mpf-offset-beyond-file",
            "MPF index pointing to a second image at 0x7FFFFFF0",
            OOB,
            lambda c: SOI + _mpf(c) + tail(c),
        ),
        (
            "jfif-thumbnail-255x255-no-data",
            "JFIF thumbnail 255x255 with no pixels",
            OOB,
            lambda c: (
                SOI
                + seg(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\xff\xff" + c)
                + tail(c)
            ),
        ),
        (
            "adobe-transform-9",
            "Adobe APP14 transform 9 on a grey frame",
            "codec-state-confusion",
            lambda c: (
                SOI + seg(0xEE, b"Adobe\0\x00\x64\x00\x00\x00\x00\x09" + c) + tail(c)
            ),
        ),
        (
            "iptc-caption-canary",
            "IPTC caption in a Photoshop resource block",
            "active-content-in-metadata",
            lambda c: SOI + _iptc(c) + tail(c),
        ),
    ]


def variants() -> list[Variant]:
    out = [
        mk(
            "jpeg",
            "huffman-table",
            n,
            f"JPEG Huffman table: {t}",
            "table-oversubscription",
            "rejected",
            b,
        )
        for n, t, b in _tables()
    ]
    out += [
        mk("jpeg", "bomb", n, f"JPEG bomb: {t}", bug, "either", b)
        for n, t, bug, b in _bombs()
    ]
    out += [
        mk(
            "jpeg",
            "segment-structure",
            n,
            f"JPEG segment structure: {t}",
            bug,
            "either",
            b,
        )
        for n, t, bug, b in _structure()
    ]
    return out
