"""JPEG lying-header family: hostile SOF, SOS, DHT, DQT and segment-length fields."""

from __future__ import annotations

from .core import Variant, be16, mk
from .jpeg import (
    DIM,
    EOI,
    OOB,
    SCAN,
    SOI,
    app0,
    com,
    dht,
    dht_pair,
    dqt,
    seg,
    sof,
    sos,
)


def _lying_rows() -> list[tuple[str, str, str, str, object]]:
    def jpg(*mid: bytes):
        return lambda c: (
            SOI
            + app0()
            + com(c)
            + dqt()
            + b"".join(mid)
            + dht_pair()
            + sos()
            + SCAN
            + EOI
        )

    def scan_of(*comps, w=32, h=32):
        return lambda c: (
            SOI
            + com(c)
            + dqt()
            + sof(w, h, comps=comps)
            + dht_pair()
            + sos(((1, 0),))
            + SCAN
            + EOI
        )

    return [
        ("sof-width-zero", "SOF width 0", DIM, "rejected", jpg(sof(0, 32))),
        (
            "sof-height-zero-no-dnl",
            "SOF height 0 and no DNL marker",
            DIM,
            "rejected",
            jpg(sof(32, 0)),
        ),
        ("sof-both-zero", "SOF 0x0", DIM, "rejected", jpg(sof(0, 0))),
        (
            "sof-one-by-one-with-32x32-scan",
            "SOF 1x1 over 32x32 worth of entropy data",
            DIM,
            "either",
            jpg(sof(1, 1)),
        ),
        (
            "sof-65535x65535-gray",
            "SOF 65535x65535 grey over a 4-byte scan",
            "pixel-flood",
            "rejected",
            jpg(sof(65535, 65535)),
        ),
        (
            "sof-65535x65535-rgb-444-sampling-4x4",
            "SOF 65535x65535, 3 components at 4x4 sampling",
            "pixel-flood",
            "rejected",
            scan_of((1, 0x44, 0), (2, 0x44, 0), (3, 0x44, 0), w=65535, h=65535),
        ),
        ("sof-width-65535-height-1", "SOF 65535x1", DIM, "either", jpg(sof(65535, 1))),
        (
            "sof-precision-12",
            "SOF0 with 12-bit precision",
            OOB,
            "rejected",
            jpg(sof(prec=12)),
        ),
        ("sof-precision-0", "SOF0 with precision 0", OOB, "rejected", jpg(sof(prec=0))),
        (
            "sof-precision-16",
            "SOF0 with precision 16",
            OOB,
            "rejected",
            jpg(sof(prec=16)),
        ),
        (
            "sof-components-zero",
            "SOF with 0 components",
            OOB,
            "rejected",
            jpg(sof(comps=(), ncomp=0)),
        ),
        (
            "sof-components-255-declared",
            "SOF declares 255 components, 1 present",
            "heap-out-of-bounds-write",
            "rejected",
            jpg(sof(ncomp=255)),
        ),
        (
            "sof-components-four",
            "SOF with 4 components, SOS with 1",
            OOB,
            "either",
            scan_of((1, 0x11, 0), (2, 0x11, 0), (3, 0x11, 0), (4, 0x11, 0)),
        ),
        (
            "sof-sampling-zero",
            "sampling factors 0x0",
            OOB,
            "rejected",
            jpg(sof(comps=((1, 0x00, 0),))),
        ),
        (
            "sof-sampling-15x15",
            "sampling factors 15x15",
            OOB,
            "rejected",
            jpg(sof(comps=((1, 0xFF, 0),))),
        ),
        (
            "sof-sampling-5x5",
            "sampling factors 5x5",
            OOB,
            "rejected",
            jpg(sof(comps=((1, 0x55, 0),))),
        ),
        (
            "sof-quant-selector-9",
            "quantisation table selector 9",
            OOB,
            "rejected",
            jpg(sof(comps=((1, 0x11, 9),))),
        ),
        (
            "sof-duplicate-component-ids",
            "three components with the same id",
            OOB,
            "rejected",
            scan_of((1, 0x11, 0), (1, 0x11, 0), (1, 0x11, 0)),
        ),
        (
            "segment-length-0xffff",
            "APP1 length 0xFFFF with a few bytes present",
            "container-chunk-overflow",
            "rejected",
            lambda c: (
                SOI
                + seg(0xE1, c, length=0xFFFF)
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "segment-length-1",
            "APP1 length 1",
            "container-chunk-overflow",
            "rejected",
            lambda c: (
                SOI
                + seg(0xE1, c, length=1)
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "dqt-length-short",
            "DQT length 3 over a 65-byte table",
            "container-chunk-overflow",
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + seg(0xDB, b"\x00" + b"\x01" * 64, length=3)
                + sof()
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "dht-counts-exceed-payload",
            "DHT code counts sum 255, one symbol present",
            OOB,
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht(0x00, (255,) + (0,) * 15)
                + dht(0x10)
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "dht-class-3",
            "DHT table class 3",
            OOB,
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht(0x30)
                + dht(0x10)
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "dht-table-id-7",
            "DHT table id 7",
            OOB,
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht(0x07)
                + dht(0x10)
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "sos-components-zero",
            "SOS with 0 components",
            OOB,
            "rejected",
            lambda c: SOI + com(c) + dqt() + sof() + dht_pair() + sos(()) + SCAN + EOI,
        ),
        (
            "sos-components-five",
            "SOS with 5 components",
            "heap-out-of-bounds-write",
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + sos(((1, 0),) * 5)
                + SCAN
                + EOI
            ),
        ),
        (
            "sos-unknown-component-id",
            "SOS names component 77",
            OOB,
            "rejected",
            lambda c: (
                SOI + com(c) + dqt() + sof() + dht_pair() + sos(((77, 0),)) + SCAN + EOI
            ),
        ),
        (
            "sos-undefined-huffman-table",
            "SOS selects Huffman tables 3/3 that were never defined",
            OOB,
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + sos(((1, 0x33),))
                + SCAN
                + EOI
            ),
        ),
        (
            "sos-spectral-selection-reversed",
            "Ss=63, Se=0 in a baseline scan",
            OOB,
            "rejected",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + sos(ss=63, se=0)
                + SCAN
                + EOI
            ),
        ),
        (
            "sos-successive-approximation-15",
            "Ah/Al = 0xFF in a baseline scan",
            OOB,
            "rejected",
            lambda c: (
                SOI + com(c) + dqt() + sof() + dht_pair() + sos(ahal=0xFF) + SCAN + EOI
            ),
        ),
        (
            "sof9-arithmetic-coding",
            "SOF9 arithmetic-coded frame",
            "codec-state-confusion",
            "either",
            lambda c: SOI + com(c) + dqt() + sof(marker=0xC9) + sos() + SCAN + EOI,
        ),
        (
            "sof3-lossless",
            "SOF3 lossless frame",
            "codec-state-confusion",
            "either",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof(marker=0xC3)
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "sof5-hierarchical",
            "SOF5 differential frame",
            "codec-state-confusion",
            "either",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof(marker=0xC5)
                + dht_pair()
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "dri-interval-one-without-rst",
            "DRI interval 1, no RSTn markers in the scan",
            "codec-state-confusion",
            "either",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + seg(0xDD, be16(1))
                + sos()
                + SCAN
                + EOI
            ),
        ),
        (
            "scan-unstuffed-ff",
            "0xFF followed by 0x12 in entropy data",
            "codec-state-confusion",
            "either",
            lambda c: (
                SOI
                + com(c)
                + dqt()
                + sof()
                + dht_pair()
                + sos()
                + b"\x00\xff\x12\x00"
                + EOI
            ),
        ),
    ]


def variants() -> list[Variant]:
    return [
        mk("jpeg", "lying-header", n, f"JPEG lying structure: {t}", bug, ex, b)
        for n, t, bug, ex, b in _lying_rows()
    ]
