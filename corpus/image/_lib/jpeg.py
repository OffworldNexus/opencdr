"""JPEG builders, truncation and lying-header families. More JPEG families: jpeg_more.py."""

from __future__ import annotations

from .core import Variant, be16, mk

OOB = "heap-out-of-bounds-read"
DIM = "dimension-integer-overflow"
SOI, EOI = b"\xff\xd8", b"\xff\xd9"
JFIF = b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"


def seg(marker: int, data: bytes, length: int | None = None) -> bytes:
    n = len(data) + 2 if length is None else length
    return b"\xff" + bytes([marker]) + be16(n) + data


def app0() -> bytes:
    return seg(0xE0, JFIF)


def com(payload: bytes) -> bytes:
    return seg(0xFE, payload)


def dqt() -> bytes:
    return seg(0xDB, b"\x00" + b"\x01" * 64)


def sof(w=32, h=32, marker=0xC0, prec=8, comps=((1, 0x11, 0),), ncomp=None) -> bytes:
    n = len(comps) if ncomp is None else ncomp
    body = bytes([prec]) + be16(h) + be16(w) + bytes([n])
    return seg(marker, body + b"".join(bytes(c) for c in comps))


def dht(tc_th=0x00, counts=(1,) + (0,) * 15, symbols=b"\x00") -> bytes:
    return seg(0xC4, bytes([tc_th]) + bytes(counts) + symbols)


def dht_pair() -> bytes:
    return dht(0x00) + dht(0x10)


def sos(comps=((1, 0x00),), ss=0, se=63, ahal=0) -> bytes:
    body = bytes([len(comps)]) + b"".join(bytes(c) for c in comps)
    return seg(0xDA, body + bytes([ss, se, ahal]))


SCAN = b"\x00\x00\x00\x00"  # 16 blocks, each DC category 0 ('0') and EOB ('0'): 32 zero bits


def base_jpeg(c: bytes) -> bytes:
    return SOI + app0() + com(c) + dqt() + sof() + dht_pair() + sos() + SCAN + EOI


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    return SOI + app0() + com(payload) + dqt() + sof() + dht_pair() + sos() + SCAN + EOI


def with_xmp(c: bytes, packet: bytes) -> bytes:
    app1 = seg(0xE1, b"http://ns.adobe.com/xap/1.0/\0" + packet)
    return SOI + app0() + app1 + dqt() + sof() + dht_pair() + sos() + SCAN + EOI


def _parts(c: bytes) -> dict[str, bytes]:
    return {
        "app0": app0(),
        "com": com(c),
        "dqt": dqt(),
        "sof": sof(),
        "dht": dht_pair(),
        "sos": sos(),
    }


def _trunc_rows() -> list[tuple[str, str, object]]:
    def upto(*names: str, tail: bytes = b""):
        return lambda c: SOI + b"".join(_parts(c)[n] for n in names) + tail

    return [
        ("soi-only", "SOI and nothing else", lambda c: SOI),
        ("ff-after-soi", "SOI then a lone 0xFF", lambda c: SOI + b"\xff"),
        (
            "marker-without-length",
            "SOI then APP0 marker without a length",
            lambda c: SOI + b"\xff\xe0",
        ),
        ("app0-data-partial", "cut inside APP0", lambda c: SOI + app0()[:10]),
        (
            "com-data-partial",
            "cut inside the COM payload",
            lambda c: SOI + app0() + com(c)[:12],
        ),
        ("after-com", "stops after COM", upto("app0", "com")),
        ("dqt-partial", "cut inside DQT", lambda c: SOI + app0() + com(c) + dqt()[:30]),
        (
            "sof-partial",
            "cut inside SOF0",
            lambda c: SOI + app0() + com(c) + dqt() + sof()[:9],
        ),
        ("after-sof-no-dht", "stops after SOF0", upto("app0", "com", "dqt", "sof")),
        (
            "dht-partial",
            "cut inside the first DHT",
            lambda c: SOI + app0() + com(c) + dqt() + sof() + dht()[:12],
        ),
        (
            "sos-header-partial",
            "cut inside the SOS header",
            lambda c: SOI + app0() + com(c) + dqt() + sof() + dht_pair() + sos()[:6],
        ),
        (
            "sos-no-scan-data",
            "SOS header and no entropy data",
            upto("app0", "com", "dqt", "sof", "dht", "sos"),
        ),
        (
            "scan-data-partial",
            "two of four entropy bytes",
            upto("app0", "com", "dqt", "sof", "dht", "sos", tail=SCAN[:2]),
        ),
        (
            "scan-complete-no-eoi",
            "all data, no EOI",
            upto("app0", "com", "dqt", "sof", "dht", "sos", tail=SCAN),
        ),
        (
            "eoi-partial",
            "EOI cut to its 0xFF",
            upto("app0", "com", "dqt", "sof", "dht", "sos", tail=SCAN + b"\xff"),
        ),
    ]


def variants() -> list[Variant]:
    return [
        mk("jpeg", "truncation", n, f"JPEG truncated: {t}", OOB, "either", b)
        for n, t, b in _trunc_rows()
    ]
