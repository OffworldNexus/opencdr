# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==13.0.0"]
# ///
"""JPEG inputs, written by Pillow 13.0.0 (pinned: the stdlib cannot write JPEG, and the pin keeps the bytes stable).

Covers baseline and progressive JPEG with 4:2:0 and 4:4:4 subsampling, greyscale, CMYK with the Adobe APP14 marker,
EXIF orientation 1 to 8, ICC sRGB / Display P3 / Adobe RGB, odd sizes, a Unicode EXIF block, and the 65500 x 8 huge case.
"""

from __future__ import annotations

from io import BytesIO

import icc
from common import SYNTHETIC_TEXT, Item, synth
from exif import EXIF_HEADER, tiff_exif
from huge import HUGE_JPEG
from PIL import Image

GEN = "gen/jpeg.py (pillow==13.0.0)"
QUALITY = 85


def _save(img: Image.Image, **options: object) -> bytes:
    buf = BytesIO()
    img.save(buf, format="JPEG", quality=QUALITY, **options)  # type: ignore[arg-type]
    return buf.getvalue()


def _rgb(width: int, height: int, noise: int = 16) -> Image.Image:
    return Image.frombytes("RGB", (width, height), synth(width, height, 3, noise))


def _grey(width: int, height: int) -> Image.Image:
    return Image.frombytes("L", (width, height), synth(width, height, 1))


def _cmyk(width: int, height: int) -> Image.Image:
    return Image.frombytes("CMYK", (width, height), synth(width, height, 4))


def _exif(tiff: bytes) -> bytes:
    return EXIF_HEADER + tiff


def items() -> list[Item]:
    out: list[Item] = []

    def add(name: str, data: bytes, features: tuple[str, ...]) -> None:
        out.append(Item(f"valid/jpeg/{name}", data, "jpeg", features, GEN))

    add(
        "baseline-420.jpg",
        _save(_rgb(64, 48), subsampling="4:2:0"),
        ("jpeg", "baseline", "4:2:0"),
    )
    add(
        "baseline-444.jpg",
        _save(_rgb(64, 48), subsampling="4:4:4"),
        ("jpeg", "baseline", "4:4:4"),
    )
    add("grey.jpg", _save(_grey(64, 48)), ("jpeg", "grey"))
    add(
        "progressive-420.jpg",
        _save(_rgb(64, 48), subsampling="4:2:0", progressive=True),
        ("jpeg", "progressive", "4:2:0"),
    )
    add(
        "progressive-grey.jpg",
        _save(_grey(64, 48), progressive=True),
        ("jpeg", "progressive", "grey"),
    )
    add(
        "cmyk-baseline.jpg",
        _save(_cmyk(64, 48)),
        ("jpeg", "CMYK", "baseline", "adobe-app14"),
    )
    add(
        "cmyk-progressive.jpg",
        _save(_cmyk(64, 48), progressive=True),
        ("jpeg", "CMYK", "progressive", "adobe-app14"),
    )
    for n in range(1, 9):
        add(
            f"exif-orientation-{n}.jpg",
            _save(_rgb(64, 48), exif=_exif(tiff_exif(orientation=n))),
            ("jpeg", "exif", f"orientation-{n}"),
        )
    for label, profile in (
        ("srgb", icc.srgb()),
        ("display-p3", icc.display_p3()),
        ("adobe-rgb", icc.adobe_rgb()),
    ):
        add(
            f"icc-{label}.jpg",
            _save(_rgb(64, 48), icc_profile=profile),
            ("jpeg", "icc", label),
        )
    add("odd-1x1.jpg", _save(_rgb(1, 1)), ("jpeg", "1x1"))
    add("odd-17x9.jpg", _save(_rgb(17, 9)), ("jpeg", "17x9"))
    add(
        "exif-unicode.jpg",
        _save(_rgb(64, 48), exif=_exif(tiff_exif(text=SYNTHETIC_TEXT))),
        ("jpeg", "exif", "UserComment", "UNICODE", "XPTitle"),
    )
    huge_w, huge_h = HUGE_JPEG
    add(
        f"huge-{huge_w}x{huge_h}.jpg",
        _save(_rgb(huge_w, huge_h, noise=0)),
        ("jpeg", "huge", f"{huge_w}x{huge_h}"),
    )
    return out
