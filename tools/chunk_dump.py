# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Print the structure of a PNG, JPEG, WebP or ICC file: chunk, marker, RIFF and tag names with byte lengths.

Used for the privacy dump of wild inputs (CONTRIBUTING.md, "Add a wild file", step 3). It never prints a value, a
keyword, a text, a comment or an identifier from the file: only structure names and sizes. Reads are bounded by
MAX_BYTES, and every length is checked against the end of the file before it is trusted.

Run: `uv run --no-project tools/chunk_dump.py <file>`
Exit codes: 0 printed; 2 usage error, unreadable or too large file, or a file that is not a recognised format or is
malformed. Errors name the kind of problem and an offset, never file bytes.
"""

from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

MAX_BYTES = 64 * 1024 * 1024
EXIT_OK = 0
EXIT_USAGE = 2
USAGE = "usage: chunk_dump.py <file>   (prints names and byte lengths only; never values or text)"
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
JPEG_NAMES = {0xC4: "DHT", 0xDA: "SOS", 0xDB: "DQT", 0xDD: "DRI", 0xFE: "COM"}


class DumpError(Exception):
    """A structural problem. The message names the kind of problem and an offset, never file content."""


def _name(raw: bytes, where: int) -> str:
    if not all(0x20 <= b <= 0x7E for b in raw):
        raise DumpError(f"non-ASCII name at offset {where}")
    return raw.decode("ascii").replace(" ", "_")


def _png(data: bytes) -> list[str]:
    lines = ["format png"]
    pos = len(PNG_SIGNATURE)
    while True:
        if pos + 12 > len(data):
            raise DumpError(f"PNG chunk header truncated at offset {pos}")
        (length,) = struct.unpack_from(">I", data, pos)
        end = pos + 12 + length
        if end > len(data):
            raise DumpError(f"PNG chunk at offset {pos} runs past the end of the file")
        kind = _name(data[pos + 4 : pos + 8], pos)
        if not kind.isalpha():
            raise DumpError(f"invalid PNG chunk type at offset {pos}")
        (stored,) = struct.unpack_from(">I", data, end - 4)
        flag = "" if zlib.crc32(data[pos + 4 : end - 4]) == stored else " crc-mismatch"
        lines.append(f"chunk {kind} {length}{flag}")
        pos = end
        if kind == "IEND":
            break
    if pos != len(data):
        lines.append(f"trailing {len(data) - pos} bytes after IEND")
    return lines


def _jpeg_marker_name(marker: int) -> str:
    if 0xE0 <= marker <= 0xEF:
        return f"APP{marker - 0xE0}"
    if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
        return f"SOF{marker - 0xC0}"
    return JPEG_NAMES.get(marker, f"0x{marker:02X}")


def _jpeg(data: bytes) -> list[str]:
    lines = ["format jpeg"]
    pos = 2
    while pos < len(data):
        if data[pos] != 0xFF:
            raise DumpError(f"marker expected at offset {pos}")
        while pos < len(data) and data[pos] == 0xFF:
            pos += 1
        if pos >= len(data):
            break
        marker = data[pos]
        pos += 1
        if marker == 0xD9:
            lines.append("marker EOI 0")
            return lines
        if marker == 0x00 or 0xD0 <= marker <= 0xD7 or marker == 0x01:
            continue  # stuffed byte, restart marker or TEM: no length field
        if pos + 2 > len(data):
            raise DumpError(f"JPEG segment header truncated at offset {pos}")
        (length,) = struct.unpack_from(">H", data, pos)
        if length < 2 or pos + length > len(data):
            raise DumpError(f"JPEG segment at offset {pos} has an invalid length")
        name = _jpeg_marker_name(marker)
        lines.append(f"marker {name} {length - 2}")
        pos += length
        if (
            marker == 0xDA
        ):  # SOS: the entropy-coded scan follows, up to the next real marker
            start = pos
            while pos + 1 < len(data) and not (
                data[pos] == 0xFF
                and data[pos + 1] not in (0x00, 0xFF)
                and not 0xD0 <= data[pos + 1] <= 0xD7
            ):
                pos += 1
            lines.append(f"scan {pos - start}")
    raise DumpError("JPEG file ends without an EOI marker")


def _webp(data: bytes) -> list[str]:
    (riff_size,) = struct.unpack_from("<I", data, 4)
    if 8 + riff_size > len(data):
        raise DumpError("WebP RIFF size runs past the end of the file")
    lines = ["format webp"]
    pos, end = 12, 8 + riff_size
    while pos + 8 <= end:
        name = _name(data[pos : pos + 4], pos)
        (size,) = struct.unpack_from("<I", data, pos + 4)
        if pos + 8 + size > end:
            raise DumpError(f"WebP chunk at offset {pos} runs past the RIFF end")
        lines.append(f"riff {name} {size}")
        pos += 8 + size + (size & 1)
    return lines


def _icc(data: bytes) -> list[str]:
    (profile_size,) = struct.unpack_from(">I", data, 0)
    (count,) = struct.unpack_from(">I", data, 128)
    if 132 + 12 * count > len(data):
        raise DumpError("ICC tag table runs past the end of the file")
    lines = ["format icc", f"profile {profile_size}"]
    for i in range(count):
        at = 132 + 12 * i
        sig = _name(data[at : at + 4], at)
        offset, size = struct.unpack_from(">II", data, at + 4)
        if offset + size > len(data):
            raise DumpError(f"ICC tag at offset {at} points past the end of the file")
        lines.append(f"tag {sig} {size}")
    return lines


def dump(data: bytes) -> list[str]:
    if data.startswith(PNG_SIGNATURE):
        return _png(data)
    if data.startswith(b"\xff\xd8"):
        return _jpeg(data)
    if len(data) >= 12 and data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return _webp(data)
    if len(data) >= 132 and data[36:40] == b"acsp":
        return _icc(data)
    raise DumpError("not a recognised PNG, JPEG, WebP or ICC file")


def main(argv: list[str]) -> int:
    args = argv[1:]
    if args in (["-h"], ["--help"]):
        print(USAGE)
        return EXIT_OK
    if len(args) != 1:
        print(USAGE, file=sys.stderr)
        return EXIT_USAGE
    path = Path(args[0])
    try:
        if path.stat().st_size > MAX_BYTES:
            print(
                "chunk_dump: file is larger than the 64 MiB read limit", file=sys.stderr
            )
            return EXIT_USAGE
        with path.open("rb") as handle:
            data = handle.read(MAX_BYTES + 1)
    except OSError as error:
        print(
            f"chunk_dump: cannot read the file: {error.strerror or 'unknown error'}",
            file=sys.stderr,
        )
        return EXIT_USAGE
    try:
        lines = dump(data)
    except (DumpError, struct.error) as error:
        message = str(error) if isinstance(error, DumpError) else "truncated structure"
        print(f"chunk_dump: {message}", file=sys.stderr)
        return EXIT_USAGE
    print("\n".join(lines))
    return EXIT_OK


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
