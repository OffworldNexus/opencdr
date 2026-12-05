# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==13.0.0"]
# ///
"""WebP inputs (still and animated), written by Pillow 13.0.0 (pinned: the stdlib cannot write WebP).

Still: lossy at quality 20, 80 and 95, lossy with alpha, lossless RGB and RGBA, odd sizes, ICC sRGB / Display P3 /
Adobe RGB, EXIF orientation 6 with Unicode text, and the 16383 x 2 huge case. Animated: lossy frame counts 2, 5 and
16, lossless, lossy with alpha, two sub-rectangle sets, an odd canvas, a single-frame animation and EXIF.
"""

from __future__ import annotations

import struct
from io import BytesIO

import icc
from common import SYNTHETIC_TEXT, Item, synth
from exif import tiff_exif
from huge import HUGE_WEBP
from PIL import Image, ImageDraw

GEN = "gen/webp.py (pillow==13.0.0)"


def _save(img: Image.Image, **options: object) -> bytes:
    buf = BytesIO()
    img.save(buf, format="WEBP", **options)  # type: ignore[arg-type]
    return buf.getvalue()


def _image(width: int, height: int, mode: str = "RGB", noise: int = 16) -> Image.Image:
    return Image.frombytes(
        mode, (width, height), synth(width, height, len(mode), noise)
    )


def _moving(
    width: int, height: int, count: int, mode: str = "RGB", size: int = 6, step: int = 3
) -> list[Image.Image]:
    """A textured background with a small red square that moves, so most frames change one rectangle only."""
    base = _image(width, height, mode, noise=4)
    colour = (255, 0, 0, 255) if mode == "RGBA" else (255, 0, 0)
    frames = []
    for n in range(count):
        frame = base.copy()
        x0 = (n * step) % (width - size)
        y0 = (n * 2) % (height - size)
        ImageDraw.Draw(frame).rectangle(
            (x0, y0, x0 + size - 1, y0 + size - 1), fill=colour
        )
        frames.append(frame)
    return frames


def _riff_chunk(kind: bytes, payload: bytes) -> bytes:
    return (
        kind
        + struct.pack("<I", len(payload))
        + payload
        + (b"\x00" if len(payload) & 1 else b"")
    )


def _riff_chunks(data: bytes) -> list[tuple[bytes, bytes]]:
    chunks = []
    pos = 0
    while pos + 8 <= len(data):
        size = struct.unpack("<I", data[pos + 4 : pos + 8])[0]
        chunks.append((data[pos : pos + 4], data[pos + 8 : pos + 8 + size]))
        pos += 8 + size + (size & 1)
    return chunks


def _u24(value: int) -> bytes:
    return value.to_bytes(3, "little")


def _single_frame_animation(still: bytes, width: int, height: int) -> bytes:
    """A one-frame animation: VP8X with the animation flag, ANIM, and one ANMF around the still bitstream.

    Pillow writes a one-frame save as a still image, so the container is assembled here from the still's chunks.
    """
    frame = b"".join(
        _riff_chunk(k, p) for k, p in _riff_chunks(still[12:]) if k != b"VP8X"
    )
    vp8x = _riff_chunk(
        b"VP8X", b"\x02\x00\x00\x00" + _u24(width - 1) + _u24(height - 1)
    )
    anim = _riff_chunk(b"ANIM", b"\x00" * 4 + b"\x00\x00")
    anmf_body = (
        _u24(0)
        + _u24(0)
        + _u24(width - 1)
        + _u24(height - 1)
        + _u24(100)
        + b"\x00"
        + frame
    )
    body = b"WEBP" + vp8x + anim + _riff_chunk(b"ANMF", anmf_body)
    return b"RIFF" + struct.pack("<I", len(body)) + body


def _anim(frames: list[Image.Image], **options: object) -> bytes:
    buf = BytesIO()
    frames[0].save(
        buf,
        format="WEBP",
        save_all=True,
        append_images=frames[1:],
        duration=100,
        loop=0,
        **options,  # type: ignore[arg-type]
    )
    return buf.getvalue()


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: tuple[str, ...]) -> None:
        out.append(Item(f"valid/webp/{name}", data, "webp", features, GEN))

    add("lossy-q80.webp", _save(_image(64, 48), quality=80), ("webp", "lossy", "q80"))
    add("lossy-q20.webp", _save(_image(64, 48), quality=20), ("webp", "lossy", "q20"))
    add("lossy-q95.webp", _save(_image(64, 48), quality=95), ("webp", "lossy", "q95"))
    add(
        "lossy-alpha.webp",
        _save(_image(64, 48, "RGBA"), quality=80),
        ("webp", "lossy", "alpha"),
    )
    add(
        "lossless-rgb.webp",
        _save(_image(64, 48), lossless=True),
        ("webp", "lossless", "rgb"),
    )
    add(
        "lossless-rgba.webp",
        _save(_image(64, 48, "RGBA"), lossless=True),
        ("webp", "lossless", "rgba"),
    )
    add("odd-1x1.webp", _save(_image(1, 1), quality=80), ("webp", "lossy", "1x1"))
    add("odd-17x9.webp", _save(_image(17, 9), quality=80), ("webp", "lossy", "17x9"))
    for label, profile in (
        ("srgb", icc.srgb()),
        ("display-p3", icc.display_p3()),
        ("adobe-rgb", icc.adobe_rgb()),
    ):
        add(
            f"icc-{label}.webp",
            _save(_image(64, 48), quality=80, icc_profile=profile),
            ("webp", "icc", label),
        )
    exif_block = tiff_exif(orientation=6, text=SYNTHETIC_TEXT)
    add(
        "exif-orientation-6-unicode.webp",
        _save(_image(64, 48), quality=80, exif=exif_block),
        ("webp", "exif", "orientation-6", "UserComment", "UNICODE", "XPTitle"),
    )
    huge_w, huge_h = HUGE_WEBP
    add(
        f"huge-{huge_w}x{huge_h}.webp",
        _save(_image(huge_w, huge_h, noise=0), quality=80),
        ("webp", "lossy", "huge", f"{huge_w}x{huge_h}"),
    )
    return out


def anim_items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: tuple[str, ...]) -> None:
        out.append(Item(f"valid/webp-anim/{name}", data, "webp-anim", features, GEN))

    add(
        "anim-lossy-2frames.webp",
        _anim(_moving(64, 48, 2), quality=80),
        ("webp-anim", "lossy", "2-frames"),
    )
    add(
        "anim-lossy-5frames.webp",
        _anim(_moving(64, 48, 5), quality=80),
        ("webp-anim", "lossy", "5-frames"),
    )
    add(
        "anim-lossy-16frames.webp",
        _anim(_moving(32, 24, 16), quality=60),
        ("webp-anim", "lossy", "16-frames"),
    )
    add(
        "anim-lossless-2frames.webp",
        _anim(_moving(64, 48, 2), lossless=True),
        ("webp-anim", "lossless", "2-frames"),
    )
    add(
        "anim-lossy-alpha.webp",
        _anim(_moving(64, 48, 3, "RGBA"), quality=80),
        ("webp-anim", "lossy", "alpha"),
    )
    add(
        "anim-subrect-1.webp",
        _anim(_moving(64, 48, 6, step=5), quality=80),
        ("webp-anim", "sub-rectangle", "lossy"),
    )
    add(
        "anim-subrect-2.webp",
        _anim(_moving(64, 48, 4, step=7), lossless=True),
        ("webp-anim", "sub-rectangle", "lossless"),
    )
    add(
        "anim-odd-canvas-17x9.webp",
        _anim(_moving(17, 9, 3, size=3, step=2), quality=80),
        ("webp-anim", "17x9-canvas"),
    )
    still = _save(_image(64, 48), quality=80)
    add(
        "anim-single-frame.webp",
        _single_frame_animation(still, 64, 48),
        ("webp-anim", "single-frame"),
    )
    add(
        "anim-exif.webp",
        _anim(_moving(64, 48, 2), quality=80, exif=tiff_exif(orientation=6)),
        ("webp-anim", "exif", "orientation-6"),
    )
    return out
