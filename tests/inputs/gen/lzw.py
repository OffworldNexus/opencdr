# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""LZW encoder shared by GIF (LSB-first, code width grows when the table reaches 2^width + 1) and TIFF
(MSB-first, "early change": the width grows when the table reaches 2^width).

The table is reset with a clear code before it reaches 4094 entries, so every code fits in 12 bits. The width rules
are checked by decoding the output with Pillow in the decode check; the huge files exceed the 4096-entry table
several times, so a wrong rule fails there.
"""

from __future__ import annotations

MAX_WIDTH = 12
TABLE_LIMIT = 4094


class _Bits:
    """A bit writer in either bit order."""

    def __init__(self, msb: bool) -> None:
        self.msb = msb
        self.acc = 0
        self.count = 0
        self.out = bytearray()

    def put(self, code: int, width: int) -> None:
        if self.msb:
            self.acc = (self.acc << width) | code
            self.count += width
            while self.count >= 8:
                self.count -= 8
                self.out.append((self.acc >> self.count) & 0xFF)
            self.acc &= (1 << self.count) - 1
        else:
            self.acc |= code << self.count
            self.count += width
            while self.count >= 8:
                self.out.append(self.acc & 0xFF)
                self.acc >>= 8
                self.count -= 8

    def finish(self) -> bytes:
        if self.count:
            if self.msb:
                self.out.append((self.acc << (8 - self.count)) & 0xFF)
            else:
                self.out.append(self.acc & 0xFF)
        self.count = 0
        self.acc = 0
        return bytes(self.out)


def _grow(width: int, nxt: int, early: bool) -> int:
    while width < MAX_WIDTH and (nxt >= (1 << width) if early else nxt > (1 << width)):
        width += 1
    return width


def encode(data: bytes, min_bits: int, *, msb: bool, early: bool) -> bytes:
    """LZW-encode `data` (symbols below 2^min_bits) with a leading clear code and a trailing end code."""
    clear = 1 << min_bits
    end = clear + 1
    start_width = min_bits + 1
    bits = _Bits(msb)
    table: dict[tuple[int, int], int] = {}
    width = start_width
    nxt = clear + 2
    bits.put(clear, width)
    if not data:
        bits.put(end, width)
        return bits.finish()
    word = data[0]
    for value in data[1:]:
        found = table.get((word, value))
        if found is not None:
            word = found
            continue
        bits.put(word, width)
        table[(word, value)] = nxt
        nxt += 1
        width = _grow(width, nxt, early)
        if nxt >= TABLE_LIMIT:
            bits.put(clear, width)
            table.clear()
            nxt = clear + 2
            width = start_width
        word = value
    bits.put(word, width)
    # The decoder adds one entry for the final code before it reads the end code.
    nxt += 1
    width = _grow(width, nxt, early)
    bits.put(end, width)
    return bits.finish()
