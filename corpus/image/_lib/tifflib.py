"""Minimal TIFF writer (also the Exif block builder for PNG, JPEG and WebP entries).

`ifd_at` owns the IFD layout: entries sorted by tag, out-of-line values after the entry table, a
strip-offset sentinel (raw None) that points at the strip data, and a next-IFD word of 0 unless told
otherwise. `tiff` adds the header and the explicit lies (header offset, entry count, next IFD) around it.
"""

from __future__ import annotations

import struct

Tag = tuple[
    int, int, int, bytes | None
]  # tag, type, count, raw value bytes (None = strip offset)

BYTE, ASCII, SHORT, LONG, RATIONAL = 1, 2, 3, 4, 5
DESCRIPTION, XMP_TAG, SUBIFDS, EXIF_IFD, STRIP_OFFSETS = 270, 700, 330, 34665, 273


def short(tag: int, v: int, e: str = "<") -> Tag:
    return (tag, SHORT, 1, struct.pack(e + "H", v & 0xFFFF))


def long(tag: int, v: int, e: str = "<") -> Tag:
    return (tag, LONG, 1, struct.pack(e + "I", v & 0xFFFFFFFF))


def ascii_(tag: int, text: bytes) -> Tag:
    return (tag, ASCII, len(text) + 1, text + b"\0")


def base_tags(canary: bytes, desc: bytes | None = None, e: str = "<") -> dict[int, Tag]:
    """An 8x8 grayscale, uncompressed, single-strip image. Mutate the dict to build hostile variants."""
    tags = [
        long(256, 8, e),
        long(257, 8, e),
        short(258, 8, e),
        short(259, 1, e),
        short(262, 1, e),
        ascii_(DESCRIPTION, canary if desc is None else desc),
        (STRIP_OFFSETS, LONG, 1, None),
        short(277, 1, e),
        long(278, 8, e),
        long(279, 64, e),
    ]
    return {t[0]: t for t in tags}


def strip_data() -> bytes:
    return bytes((x * 16 + y * 3) & 0xFF for y in range(8) for x in range(8))


def ifd_at(
    at: int,
    tags: list[Tag],
    e: str = "<",
    strips: bytes = b"",
    *,
    next_ifd: int = 0,
    declared_count: int | None = None,
    sort: bool = True,
) -> bytes:
    """One IFD placed at file offset `at`, its out-of-line values, then the strip data.

    `next_ifd` and `declared_count` are the lies `tiff` exposes; the defaults are the honest values.
    `sort=False` keeps the caller's entry order, which `tiff` does for lists (committed bytes depend on it).
    """
    ordered = sorted(tags) if sort else list(tags)
    n = len(ordered)
    vstart = at + 2 + 12 * n + 4
    values = bytearray()
    cells: list[bytes | None] = []
    for _tag, _typ, _cnt, raw in ordered:
        if raw is not None and len(raw) > 4:
            cells.append(struct.pack(e + "I", vstart + len(values)))
            values += raw + (b"\0" if len(raw) % 2 else b"")
        else:
            cells.append(None if raw is None else raw.ljust(4, b"\0"))
    strip_at = vstart + len(values)
    out = struct.pack(e + "H", n if declared_count is None else declared_count)
    for (tag, typ, cnt, _raw), cell in zip(ordered, cells, strict=True):
        cell = struct.pack(e + "I", strip_at) if cell is None else cell
        out += struct.pack(e + "HHI", tag, typ, cnt) + cell
    return out + struct.pack(e + "I", next_ifd) + bytes(values) + strips


def tiff(
    tags: dict[int, Tag] | list[Tag],
    strips: bytes | None = None,
    e: str = "<",
    next_ifd: int = 0,
    declared_count: int | None = None,
    ifd_offset: int = 8,
    tail: bytes = b"",
) -> bytes:
    """Header at 0, IFD at 8 (see `ifd_at`), then strip data. Each lie is an explicit argument."""
    items = sorted(tags.values()) if isinstance(tags, dict) else list(tags)
    data = strip_data() if strips is None else strips
    ifd = ifd_at(
        8,
        items,
        e,
        data,
        next_ifd=next_ifd,
        declared_count=declared_count,
        sort=False,
    )
    magic = b"II*\0" if e == "<" else b"MM\0*"
    return magic + struct.pack(e + "I", ifd_offset) + ifd + tail


def exif_block(
    canary: bytes, payload: bytes | None = None, looping: bool = False
) -> bytes:
    """A TIFF structure for Exif (APP1 / eXIf / EXIF chunk): ImageDescription, optional IFD loops."""
    tags = [ascii_(DESCRIPTION, canary if payload is None else payload)]
    if looping:
        tags.append(long(EXIF_IFD, 8))  # Exif sub-IFD pointer back to IFD0
    return tiff(tags, strips=b"", next_ifd=8 if looping else 0)
