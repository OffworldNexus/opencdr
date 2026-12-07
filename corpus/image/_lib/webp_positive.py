"""WebP positive-path entries: valid inputs that must come out Disarmed, never Rejected.

Nothing here is malformed. The input is a valid, inert 17x17 solid-red lossy WebP (VP8 in a VP8X
container) with the canary in an EXIF chunk that the default Policy drops. Odd is the point: both
axes are odd, so the 4:2:0 chroma planes are not an exact half of the luma planes and the last
column and row sit in a half-filled 2x2 block.
"""

from __future__ import annotations

from .core import Variant, mk
from .tifflib import exif_block
from .webp import EXIF_FLAG, _vp8, ck, riff, vp8x

ODD = "odd-dimension-edge-loss"

# The lossy bitstream of a 17x17 solid-red key frame (libwebp 1.6.0, quality 75, method 4), written
# out here so the generator needs no encoder: a VP8 bitstream has no stdlib producer, and lossless
# VP8L would not exercise the YUV 4:2:0 edge. The 10-byte frame header (tag, start code, size) is
# built by the shared `_vp8`; 26 is the first-partition size that its tag encodes.
VP8_FIRST_PARTITION = 26
VP8_17X17_RED_DATA = bytes.fromhex(
    "3e91429c4a25a3a2a1a80800b012096500c6aa800040"
    "511c0000feeea63ffec59cb605e3fffb9c0ffb9c0ffb9c0fe36ca427670a0000"
)
assert len(VP8_17X17_RED_DATA) == 54


def _odd_17x17(c: bytes) -> bytes:
    return riff(
        vp8x(EXIF_FLAG, 17, 17)
        + _vp8(w=17, h=17, first=VP8_FIRST_PARTITION, data=VP8_17X17_RED_DATA)
        + ck(b"EXIF", exif_block(c))
    )


def variants() -> list[Variant]:
    return [
        mk(
            "webp",
            "positive-path",
            "odd-dimension-edge",
            "WebP positive path: a valid 17x17 lossy image, odd on both axes, is Disarmed (not Rejected, not a crash)",
            ODD,
            "disarmed",
            _odd_17x17,
            slug="class-webp-odd-dimension-edge",
            affected="any encoder that rebuilds a lossy image from YUV 4:2:0 planes",
            policy=(("output_format", "webp"), ("lossless", False)),
        )
    ]
