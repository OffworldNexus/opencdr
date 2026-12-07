"""Shared primitives for the generic hostile-image corpus: bit packing, deflate, the Variant record.

Everything here is stdlib only and deterministic. No network, no randomness, no clock. The only
"payload" is a per-entry ASCII canary derived from the entry slug.
"""

from __future__ import annotations

import hashlib
import struct
import zlib
from collections.abc import Callable
from dataclasses import dataclass


def be16(v: int) -> bytes:
    return struct.pack(">H", v & 0xFFFF)


def be32(v: int) -> bytes:
    return struct.pack(">I", v & 0xFFFFFFFF)


def le16(v: int) -> bytes:
    return struct.pack("<H", v & 0xFFFF)


def le32(v: int) -> bytes:
    return struct.pack("<I", v & 0xFFFFFFFF)


def le24(v: int) -> bytes:
    return struct.pack("<I", v & 0xFFFFFF)[:3]


def crc32(data: bytes) -> int:
    return zlib.crc32(data) & 0xFFFFFFFF


def canary_for(slug: str) -> bytes:
    """A unique ASCII marker per entry, short enough for any text field."""
    return (
        b"OPENCDR-CANARY-"
        + hashlib.sha256(slug.encode()).hexdigest()[:8].upper().encode()
    )


class BitWriter:
    """LSB-first bit packing (deflate, WebP lossless, GIF LZW)."""

    def __init__(self) -> None:
        self.buf = bytearray()
        self.acc = 0
        self.n = 0

    def bits(self, value: int, count: int) -> None:
        self.acc |= (value & ((1 << count) - 1)) << self.n
        self.n += count
        while self.n >= 8:
            self.buf.append(self.acc & 0xFF)
            self.acc >>= 8
            self.n -= 8

    def zeros(self, count: int) -> None:
        """count zero bits, in bulk once byte aligned."""
        while count and self.n:
            self.bits(0, 1)
            count -= 1
        self.buf.extend(bytes(count // 8))
        if count % 8:
            self.bits(0, count % 8)

    def code(self, code: int, length: int) -> None:
        """A Huffman code: packed most significant bit first."""
        for i in range(length - 1, -1, -1):
            self.bits((code >> i) & 1, 1)

    def finish(self, pad_bit: int = 0) -> bytes:
        if self.n:
            fill = 8 - self.n
            self.bits(((1 << fill) - 1) if pad_bit else 0, fill)
        return bytes(self.buf)


def canonical_codes(lengths: list[int]) -> dict[int, tuple[int, int]]:
    """Canonical prefix codes (symbol -> (code, length)); assumes a sane length list."""
    out: dict[int, tuple[int, int]] = {}
    code = 0
    max_len = max(lengths, default=0)
    for length in range(1, max_len + 1):
        for sym, ln in enumerate(lengths):
            if ln == length:
                out[sym] = (code, length)
                code += 1
        code <<= 1
    return out


def zlib_stored(data: bytes) -> bytes:
    """A valid zlib stream of stored blocks (no compressor, so the bytes never depend on a zlib build)."""
    out = bytearray(b"\x78\x01")
    pos = 0
    while True:
        blk = data[pos : pos + 65535]
        pos += len(blk)
        final = 1 if pos >= len(data) else 0
        out += bytes([final]) + le16(len(blk)) + le16(len(blk) ^ 0xFFFF) + blk
        if final:
            break
    return bytes(out) + be32(zlib.adler32(data))


def deflate_zero_run(n: int) -> bytes:
    """Raw deflate of n zero bytes in one dynamic block: ~1032:1, hand-built, 2 bits per 258 bytes.

    Literal 0 and end-of-block get 2-bit codes, length 258 gets a 1-bit code, two 1-bit distance
    codes make the distance tree complete. One literal run, then 258-byte matches at distance 1.
    """
    if n < 1:
        raise ValueError("n must be positive")
    lit = (n - 1) % 258 + 1
    matches = (n - lit) // 258
    w = BitWriter()
    w.bits(1, 1)  # BFINAL
    w.bits(2, 2)  # dynamic Huffman
    w.bits(29, 5)  # HLIT: 286 literal/length codes
    w.bits(1, 5)  # HDIST: 2 distance codes
    w.bits(14, 4)  # HCLEN: 18 code-length codes
    # code-length alphabet lengths in the order 16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1
    cl_lengths = {18: 1, 2: 2, 1: 2}
    for sym in (16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1):
        w.bits(cl_lengths.get(sym, 0), 3)
    cl_code = {18: (0, 1), 1: (2, 2), 2: (3, 2)}  # canonical: 18 -> 0, 1 -> 10, 2 -> 11

    def cl(sym: int, extra: int = 0, extra_bits: int = 0) -> None:
        w.code(*cl_code[sym])
        if extra_bits:
            w.bits(extra, extra_bits)

    cl(2)  # literal 0: length 2
    cl(18, 138 - 11, 7)  # symbols 1..138
    cl(18, 117 - 11, 7)  # symbols 139..255
    cl(2)  # end of block: length 2
    cl(18, 28 - 11, 7)  # symbols 257..284
    cl(1)  # symbol 285: length 1
    cl(1)  # distance 0: length 1
    cl(1)  # distance 1: length 1
    for _ in range(lit):
        w.code(2, 2)  # literal 0 -> '10'
    w.zeros(2 * matches)  # each match: length 258 -> '0', distance 1 -> '0'
    w.code(3, 2)  # end of block -> '11'
    return w.finish()


def zlib_zero_run(n: int) -> bytes:
    """zlib stream that inflates to n zero bytes (adler32 in closed form: a=1, b=n mod 65521)."""
    return b"\x78\xda" + deflate_zero_run(n) + be32(((n % 65521) << 16) | 1)


def zip_stub(canary: bytes) -> bytes:
    """A tiny well-formed ZIP: one stored entry named after the canary, content the canary."""
    name = canary + b".txt"
    crc = crc32(canary)
    local = b"PK\x03\x04" + le16(20) + le16(0) + le16(0) + le16(0) + le16(0x21)
    local += (
        le32(crc) + le32(len(canary)) + le32(len(canary)) + le16(len(name)) + le16(0)
    )
    local += name + canary
    central = (
        b"PK\x01\x02" + le16(20) + le16(20) + le16(0) + le16(0) + le16(0) + le16(0x21)
    )
    central += le32(crc) + le32(len(canary)) + le32(len(canary)) + le16(len(name))
    central += le16(0) + le16(0) + le16(0) + le16(0) + le32(0) + le32(0) + name
    eocd = b"PK\x05\x06" + le16(0) + le16(0) + le16(1) + le16(1)
    eocd += le32(len(central)) + le32(len(local)) + le16(0)
    return local + central + eocd


def pdf_stub(canary: bytes) -> bytes:
    """A skeletal PDF: header, empty catalog, the canary in a comment. No action, no script."""
    return (
        b"%PDF-1.4\n%" + canary + b"\n1 0 obj\n<< /Type /Catalog >>\nendobj\n"
        b"trailer\n<< /Root 1 0 R >>\n%%EOF\n"
    )


def html_stub(canary: bytes) -> bytes:
    return b"<html><body><script>/* " + canary + b" */</script></body></html>\n"


def sh_stub(canary: bytes) -> bytes:
    return b"#!/bin/sh\n# inert comment only: " + canary + b"\n"


# Strings that must not survive into any output when the matching payload was embedded.
POLYGLOT_MARKERS = ("%PDF-", "PK\u0003\u0004", "<html>", "#!/bin/sh")


@dataclass(frozen=True)
class Variant:
    """One corpus entry: a directory with cve.toml, gen.py and one materialised input file."""

    slug: str
    fmt: str
    ext: str
    family: str
    title: str
    bug_class: str
    expect: str
    build: Callable[[bytes], bytes]
    id: str = ""
    affected: str = "any decoder of this format"
    sources: tuple[str, ...] = ()
    reproducer: str = "generator"
    analogue_note: str = ""
    extra_forbidden: tuple[str, ...] = ()
    max_memory_mb: int = 64
    policy: tuple[
        tuple[str, str | int | bool], ...
    ] = ()  # the optional flat [policy] table
    expect_code: str = (
        ""  # identify entries only: the typed refusal (identify_codes.py)
    )
    expect_input_format: str = ""  # with expect_code = "unsupported-format"

    @property
    def entry_id(self) -> str:
        return self.id or self.slug

    def data(self) -> bytes:
        return self.build(canary_for(self.slug))


SPEC = {
    "png": "https://www.w3.org/TR/png-3/",
    "apng": "https://wiki.mozilla.org/APNG_Specification",
    "jpeg": "https://www.w3.org/Graphics/JPEG/itu-t81.pdf",
    "gif": "https://www.w3.org/Graphics/GIF/spec-gif89a.txt",
    "webp": "https://developers.google.com/speed/webp/docs/riff_container",
    "bmp": "https://learn.microsoft.com/en-us/windows/win32/gdi/bitmap-storage",
    "tiff": "https://download.osgeo.org/libtiff/doc/TIFF6.pdf",
    # Formats that are only identified and refused (the `identify` family); vendor RAW has no public
    # specification, so the source is the reverse-engineered tag documentation that names the header.
    "jp2": "https://www.itu.int/rec/T-REC-T.800",
    "j2k": "https://www.itu.int/rec/T-REC-T.800",
    "cr2": "https://exiftool.org/TagNames/Canon.html",
    "cr3": "https://github.com/lclevy/canon_cr3",
    "crw": "https://exiftool.org/canon_raw.html",
    "orf": "https://exiftool.org/TagNames/Olympus.html",
    "rw2": "https://exiftool.org/TagNames/PanasonicRaw.html",
    "raf": "https://exiftool.org/TagNames/FujiFilm.html",
    "mrw": "https://exiftool.org/TagNames/MinoltaRaw.html",
    "x3f": "https://exiftool.org/TagNames/Sigma.html",
    "svg": "https://www.w3.org/TR/SVG11/",
}
EXT = {
    "png": "png",
    "apng": "apng",
    "jpeg": "jpg",
    "gif": "gif",
    "webp": "webp",
    "bmp": "bmp",
    "tiff": "tif",
    "jp2": "jp2",
    "j2k": "j2k",
    "cr2": "cr2",
    "cr3": "cr3",
    "crw": "crw",
    "orf": "orf",
    "rw2": "rw2",
    "raf": "raf",
    "mrw": "mrw",
    "x3f": "x3f",
    "svg": "svg",
}


def mk(
    fmt: str, family: str, name: str, title: str, bug: str, expect: str, build, **kw
) -> Variant:
    """Variant factory: slug `class-<family>-<fmt>-<name>`, spec source and extension filled in."""
    slug = kw.pop("slug", f"class-{family}-{fmt}-{name}")
    kw.setdefault("sources", (SPEC[fmt],))
    return Variant(slug, fmt, EXT[fmt], family, title, bug, expect, build, **kw)
