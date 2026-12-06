# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Little-endian TIFF structures: EXIF blocks (JPEG APP1, PNG eXIf, WebP EXIF) and TIFF pages, from one layout.

Metadata is synthetic: orientation values and invented text only. No GPS, serial number, MakerNote or name.
Spec: TIFF 6.0 (IFD layout), EXIF 2.3 (Exif sub-IFD pointer 0x8769, UserComment 0x9286 with the UNICODE code).
"""

from __future__ import annotations

import struct
from collections.abc import Sequence
from dataclasses import dataclass

from common import SYNTHETIC_TEXT

EXIF_HEADER = b"Exif\x00\x00"
PAYLOAD = -1  # a link target meaning "the payload of this unit"


@dataclass(frozen=True, slots=True)
class Entry:
    """One IFD entry with its little-endian payload already encoded."""

    tag: int
    kind: int
    count: int
    data: bytes


@dataclass(frozen=True, slots=True)
class Unit:
    """One IFD plus what follows it: `links` are LONG pointers (tag, target unit or PAYLOAD), `next` chains pages."""

    entries: tuple[Entry, ...]
    links: tuple[tuple[int, int], ...] = ()
    payload: bytes = b""
    next: int | None = None


def short(tag: int, *values: int) -> Entry:
    return Entry(tag, 3, len(values), struct.pack(f"<{len(values)}H", *values))


def long_(tag: int, *values: int) -> Entry:
    return Entry(tag, 4, len(values), struct.pack(f"<{len(values)}I", *values))


def byte_(tag: int, raw: bytes) -> Entry:
    return Entry(tag, 1, len(raw), raw)


def undefined(tag: int, raw: bytes) -> Entry:
    return Entry(tag, 7, len(raw), raw)


def ascii_(tag: int, text: str) -> Entry:
    raw = text.encode("ascii") + b"\x00"
    return Entry(tag, 2, len(raw), raw)


def _even(size: int) -> int:
    return size + (size & 1)


def write_units(units: Sequence[Unit]) -> bytes:
    """A little-endian TIFF file: header, then each unit's IFD, its out-of-line values and its payload, in order."""
    offsets: list[int] = []
    pos = 8
    for unit in units:
        offsets.append(pos)
        count = len(unit.entries) + len(unit.links)
        pos += 6 + 12 * count
        pos += sum(_even(len(e.data)) for e in unit.entries if len(e.data) > 4)
        pos += _even(len(unit.payload))
    buf = bytearray(b"II*\x00" + struct.pack("<I", 8))
    for index, unit in enumerate(units):
        if len(buf) != offsets[index]:
            raise ValueError("layout drift")
        count = len(unit.entries) + len(unit.links)
        ext_at = offsets[index] + 6 + 12 * count
        payload_at = ext_at + sum(
            _even(len(e.data)) for e in unit.entries if len(e.data) > 4
        )
        links = [
            long_(tag, payload_at if target == PAYLOAD else offsets[target])
            for tag, target in unit.links
        ]
        entries = sorted([*unit.entries, *links], key=lambda e: e.tag)
        directory = bytearray(struct.pack("<H", len(entries)))
        blobs = bytearray()
        for entry in entries:
            if len(entry.data) <= 4:
                value = entry.data.ljust(4, b"\x00")
            else:
                value = struct.pack("<I", ext_at + len(blobs))
                blobs += entry.data + (b"\x00" if len(entry.data) % 2 else b"")
            directory += struct.pack("<HHI", entry.tag, entry.kind, entry.count) + value
        next_at = offsets[unit.next] if unit.next is not None else 0
        directory += struct.pack("<I", next_at)
        buf += directory + blobs + unit.payload
        buf += b"\x00" if len(unit.payload) % 2 else b""
    return bytes(buf)


def user_comment(text: str) -> Entry:
    """EXIF UserComment (0x9286) in the UNICODE character code: 8 bytes of code, then UTF-16LE."""
    return undefined(0x9286, b"UNICODE\x00" + text.encode("utf-16-le"))


def tiff_exif(*, orientation: int | None = None, text: str | None = None) -> bytes:
    """A TIFF/EXIF block: IFD0 with optional Orientation and XPTitle, plus an Exif sub-IFD with UserComment."""
    ifd0: list[Entry] = []
    if orientation is not None:
        ifd0.append(short(0x0112, orientation))
    if text is None:
        return write_units([Unit(tuple(ifd0))])
    ifd0.append(byte_(0x9C9B, text.encode("utf-16-le") + b"\x00\x00"))
    sub = (undefined(0xA000, b"0230"), user_comment(text))
    return write_units([Unit(tuple(ifd0), links=((0x8769, 1),)), Unit(sub)])


def default_text() -> str:
    """The synthetic string the Unicode metadata fixtures carry."""
    return SYNTHETIC_TEXT
