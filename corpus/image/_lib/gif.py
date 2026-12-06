"""GIF builders, truncation and lying-header families. More GIF families: gif_more.py."""

from __future__ import annotations

from .core import BitWriter, Variant, le16, mk

OOB = "heap-out-of-bounds-read"
DIM = "dimension-integer-overflow"
CODE = "codec-state-confusion"
HEADER = b"GIF89a"
TRAILER = b"\x3b"
PALETTE2 = b"\x00\x00\x00\xff\xff\xff"


def lsd(w=4, h=4, packed=0x80, bg=0, aspect=0) -> bytes:
    return le16(w) + le16(h) + bytes([packed, bg, aspect])


def blocks(data: bytes, size: int = 255) -> bytes:
    out = b"".join(
        bytes([len(data[i : i + size])]) + data[i : i + size]
        for i in range(0, len(data), size)
    )
    return out + b"\0"


def comment(payload: bytes) -> bytes:
    return b"\x21\xfe" + blocks(payload)


def gce(delay=0, packed=0x00, transparent=0) -> bytes:
    return b"\x21\xf9\x04" + bytes([packed]) + le16(delay) + bytes([transparent, 0])


def desc(left=0, top=0, w=4, h=4, packed=0) -> bytes:
    return b"\x2c" + le16(left) + le16(top) + le16(w) + le16(h) + bytes([packed])


def lzw_literals(indices: bytes, mcs: int = 2, group: int = 2) -> bytes:
    """Literal-only LZW with a clear code every `group` codes, so the code width never changes."""
    clear = 1 << mcs
    width = mcs + 1
    w = BitWriter()
    w.bits(clear, width)
    for i, v in enumerate(indices):
        if i and i % group == 0:
            w.bits(clear, width)
        w.bits(v, width)
    w.bits(clear + 1, width)
    return w.finish()


def lzw_zero_run(n: int, mcs: int = 2) -> bytes:
    """LZW for n zero pixels: code j after the first covers j pixels, so ~sqrt(2n) codes per table cycle."""
    clear = 1 << mcs
    eoi = clear + 1
    w = BitWriter()
    width, k = mcs + 1, 0

    def emit(code: int) -> None:
        nonlocal width, k
        w.bits(code, width)
        k += 1
        if eoi + k >= (1 << width) and width < 12:
            width += 1

    def reset() -> None:
        nonlocal width, k
        w.bits(clear, width)
        width, k = mcs + 1, 0

    w.bits(clear, width)
    left = n
    while left > 0:
        emit(0)
        left -= 1
        j = 2
        while left >= j and eoi + k + 1 < 4094:
            emit(eoi + j - 1)
            left -= j
            j += 1
        while 0 < left < j and eoi + k + 1 < 4094:
            emit(0)
            left -= 1
        if left > 0:
            reset()
    w.bits(eoi, width)
    return w.finish()


def image_data(lzw: bytes, mcs: int = 2) -> bytes:
    return bytes([mcs]) + blocks(lzw)


def pixels(n: int = 16) -> bytes:
    return bytes((i * 7 + i // 4) % 2 for i in range(n))


def frame(w=4, h=4, mcs=2, idx: bytes | None = None, **kw) -> bytes:
    idx = pixels(w * h) if idx is None else idx
    return desc(w=w, h=h, **kw) + image_data(lzw_literals(idx, mcs), mcs)


def gif(
    *parts: bytes,
    head: bytes = HEADER,
    screen: bytes | None = None,
    table: bytes = PALETTE2,
    end: bytes = TRAILER,
) -> bytes:
    return head + (lsd() if screen is None else screen) + table + b"".join(parts) + end


def base_gif(c: bytes) -> bytes:
    return gif(comment(c), gce(), frame())


def with_text(c: bytes, payload: bytes, slug: str) -> bytes:
    return gif(comment(payload), gce(), frame())


def with_xmp(c: bytes, packet: bytes) -> bytes:
    app = b"\x21\xff\x0bXMP DataXMP" + blocks(packet)
    return gif(app, gce(), frame())


def _trunc_rows() -> list[tuple[str, str, object]]:
    def at(label: str):
        def build(c: bytes) -> bytes:
            full = base_gif(c)
            marks = {
                "gct": 6 + 7 + 6,
                "comment": 6 + 7 + 6 + len(comment(c)),
                "gce": 6 + 7 + 6 + len(comment(c)) + 8,
                "desc": 6 + 7 + 6 + len(comment(c)) + 8 + 10,
                "mcs": 6 + 7 + 6 + len(comment(c)) + 8 + 11,
            }
            return full[: marks[label]]

        return build

    return [
        ("header-partial", "cut inside the signature", lambda c: HEADER[:3]),
        ("header-only", "signature and nothing else", lambda c: HEADER),
        (
            "lsd-partial",
            "cut inside the logical screen descriptor",
            lambda c: HEADER + lsd()[:4],
        ),
        (
            "lsd-only",
            "no colour table although the flag says one follows",
            lambda c: HEADER + lsd(),
        ),
        (
            "gct-partial",
            "cut inside the global colour table",
            lambda c: HEADER + lsd() + PALETTE2[:4],
        ),
        ("after-gct", "stops after the global colour table", at("gct")),
        (
            "comment-partial",
            "cut inside the comment extension",
            lambda c: base_gif(c)[: 6 + 7 + 6 + 10],
        ),
        ("after-comment", "stops after the comment", at("comment")),
        (
            "gce-partial",
            "cut inside the graphic control extension",
            lambda c: base_gif(c)[: 6 + 7 + 6 + len(comment(c)) + 4],
        ),
        (
            "descriptor-partial",
            "cut inside the image descriptor",
            lambda c: base_gif(c)[: 6 + 7 + 6 + len(comment(c)) + 8 + 5],
        ),
        ("after-descriptor", "image descriptor and no image data", at("desc")),
        ("min-code-size-only", "LZW minimum code size and nothing else", at("mcs")),
        (
            "lzw-subblock-partial",
            "sub-block declares 5 bytes, 2 present",
            lambda c: gif(
                comment(c), gce(), desc(), bytes([2, 5, 0x44, 0x01]), end=b""
            ),
        ),
        (
            "lzw-no-terminator",
            "sub-block complete, no zero terminator, no trailer",
            lambda c: gif(
                comment(c),
                gce(),
                desc() + image_data(lzw_literals(pixels()))[:-1],
                end=b"",
            ),
        ),
        (
            "no-trailer",
            "complete image, trailer byte missing",
            lambda c: gif(comment(c), gce(), frame(), end=b""),
        ),
    ]


def _lying_rows() -> list[tuple[str, str, str, str, object]]:
    c0 = lambda c: comment(c)
    return [
        (
            "screen-width-zero",
            "logical screen width 0",
            DIM,
            "rejected",
            lambda c: gif(c0(c), frame(), screen=lsd(0, 4)),
        ),
        (
            "screen-height-zero",
            "logical screen height 0",
            DIM,
            "rejected",
            lambda c: gif(c0(c), frame(), screen=lsd(4, 0)),
        ),
        (
            "screen-65535x65535",
            "logical screen 65535x65535 over a 4x4 frame",
            "pixel-flood",
            "either",
            lambda c: gif(c0(c), frame(), screen=lsd(65535, 65535)),
        ),
        (
            "frame-65535x65535-in-4x4-screen",
            "frame 65535x65535 inside a 4x4 screen",
            "pixel-flood",
            "either",
            lambda c: gif(
                c0(c), desc(w=65535, h=65535) + image_data(lzw_literals(pixels()))
            ),
        ),
        (
            "frame-wider-than-screen",
            "frame 9x4 inside a 4x4 screen",
            DIM,
            "either",
            lambda c: gif(c0(c), frame(w=9, h=4)),
        ),
        (
            "frame-offset-65535",
            "frame offset 65535,65535",
            OOB,
            "either",
            lambda c: gif(c0(c), frame(left=65535, top=65535)),
        ),
        (
            "frame-width-zero",
            "frame width 0",
            DIM,
            "rejected",
            lambda c: gif(c0(c), desc(w=0, h=4) + image_data(lzw_literals(pixels()))),
        ),
        (
            "frame-height-zero",
            "frame height 0",
            DIM,
            "rejected",
            lambda c: gif(c0(c), desc(w=4, h=0) + image_data(lzw_literals(pixels()))),
        ),
        (
            "colour-table-256-flag-no-bytes",
            "global table flag says 256 colours, 2 present",
            OOB,
            "rejected",
            lambda c: gif(c0(c), frame(), screen=lsd(packed=0x87)),
        ),
        (
            "local-table-flag-no-bytes",
            "local table flag says 256 colours, none present",
            OOB,
            "rejected",
            lambda c: gif(
                c0(c), desc(packed=0x87) + image_data(lzw_literals(pixels()))
            ),
        ),
        (
            "no-colour-table-at-all",
            "no global and no local table",
            OOB,
            "either",
            lambda c: gif(c0(c), frame(), screen=lsd(packed=0x00), table=b""),
        ),
        (
            "min-code-size-0",
            "LZW minimum code size 0",
            CODE,
            "rejected",
            lambda c: gif(c0(c), desc() + image_data(lzw_literals(pixels(), 2), 0)),
        ),
        (
            "min-code-size-1",
            "LZW minimum code size 1",
            CODE,
            "rejected",
            lambda c: gif(c0(c), desc() + image_data(lzw_literals(pixels(), 2), 1)),
        ),
        (
            "min-code-size-13",
            "LZW minimum code size 13",
            CODE,
            "rejected",
            lambda c: gif(c0(c), desc() + image_data(lzw_literals(pixels(), 2), 13)),
        ),
        (
            "min-code-size-255",
            "LZW minimum code size 255",
            CODE,
            "rejected",
            lambda c: gif(c0(c), desc() + image_data(lzw_literals(pixels(), 2), 255)),
        ),
        (
            "indices-beyond-palette",
            "pixel indices up to 255 over a 2-colour table",
            OOB,
            "either",
            lambda c: gif(c0(c), frame(mcs=8, idx=bytes(range(240, 256)))),
        ),
        (
            "transparent-index-beyond-palette",
            "transparent index 200 over a 2-colour table",
            OOB,
            "either",
            lambda c: gif(c0(c), gce(transparent=200, packed=0x01), frame()),
        ),
        (
            "lzw-first-code-not-clear",
            "stream does not start with a clear code",
            CODE,
            "either",
            lambda c: gif(c0(c), desc() + image_data(b"\x44\x01")),
        ),
        (
            "lzw-code-beyond-table",
            "a code beyond the next free table slot, right after a literal",
            CODE,
            "rejected",
            lambda c: gif(c0(c), desc() + image_data(_beyond_table())),
        ),
        (
            "lzw-early-eoi",
            "end code after 3 of 16 pixels",
            OOB,
            "either",
            lambda c: gif(c0(c), desc() + image_data(lzw_literals(pixels(3)))),
        ),
        (
            "lzw-too-many-pixels",
            "stream holds 64 pixels for a 4x4 frame",
            OOB,
            "either",
            lambda c: gif(c0(c), desc() + image_data(lzw_literals(pixels(64)))),
        ),
        (
            "subblock-length-over-file",
            "sub-block declares 255 bytes, 3 present",
            OOB,
            "rejected",
            lambda c: gif(c0(c), desc() + bytes([2, 255, 0x44, 0x01]), end=b""),
        ),
        (
            "gce-block-size-255",
            "graphic control extension with block size 255",
            OOB,
            "rejected",
            lambda c: gif(c0(c), b"\x21\xf9\xff" + bytes(8) + b"\0", frame()),
        ),
        (
            "app-extension-size-0",
            "application extension with block size 0",
            OOB,
            "either",
            lambda c: gif(c0(c), b"\x21\xff\x00" + b"\0", frame()),
        ),
        (
            "plain-text-extension-lie",
            "plain text extension with a 65535x65535 grid",
            OOB,
            "either",
            lambda c: gif(
                c0(c),
                b"\x21\x01\x0c"
                + le16(0)
                + le16(0)
                + le16(65535)
                + le16(65535)
                + bytes([8, 8, 0, 0])
                + blocks(c),
                frame(),
            ),
        ),
        (
            "unknown-extension-label",
            "extension label 0x77",
            OOB,
            "either",
            lambda c: gif(c0(c), b"\x21\x77" + blocks(c), frame()),
        ),
        (
            "disposal-method-7",
            "graphic control disposal method 7",
            CODE,
            "either",
            lambda c: gif(c0(c), gce(packed=0x1C), frame()),
        ),
        (
            "interlaced-one-row",
            "interlace flag on a one-row frame",
            CODE,
            "either",
            lambda c: gif(c0(c), frame(w=4, h=1, packed=0x40), screen=lsd(4, 1)),
        ),
        (
            "signature-gif99z",
            "version GIF99z",
            CODE,
            "either",
            lambda c: gif(c0(c), frame(), head=b"GIF99z"),
        ),
        (
            "signature-gif87a-with-extensions",
            "GIF87a signature with extension blocks",
            CODE,
            "either",
            lambda c: gif(c0(c), gce(), frame(), head=b"GIF87a"),
        ),
        (
            "signature-truncated-gif8",
            "signature GIF8 then the screen descriptor",
            CODE,
            "rejected",
            lambda c: gif(c0(c), frame(), head=b"GIF8"),
        ),
    ]


def _beyond_table() -> bytes:
    w = BitWriter()
    w.bits(4, 3)  # clear
    w.bits(1, 3)  # literal
    w.bits(7, 3)  # a code the table cannot hold yet
    w.bits(5, 3)  # end
    return w.finish()


def variants() -> list[Variant]:
    out = [
        mk("gif", "truncation", n, f"GIF truncated: {t}", OOB, "either", b)
        for n, t, b in _trunc_rows()
    ]
    out += [
        mk("gif", "lying-header", n, f"GIF lying structure: {t}", bug, ex, b)
        for n, t, bug, ex, b in _lying_rows()
    ]
    return out
