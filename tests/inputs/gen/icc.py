# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Self-made ICC v2 matrix/TRC profiles for the generated set: sRGB, Display P3 and Adobe RGB (1998).

Pillow's ImageCms builds only sRGB, LAB and XYZ profiles, so the colorants are computed here from the published
primaries and white points (CIE xy). They are adapted from D65 to the D50 profile connection space with the Bradford
transform, then written as rXYZ/gXYZ/bXYZ with rTRC/gTRC/bTRC. The bytes are our own; no third-party profile is copied.
"""

from __future__ import annotations

import struct

D50 = (0.96422, 1.0, 0.82521)
D65 = (0.95047, 1.0, 1.08883)
D65_XY = (0.3127, 0.3290)
BRADFORD = (
    (0.8951, 0.2664, -0.1614),
    (-0.7502, 1.7135, 0.0367),
    (0.0389, -0.0685, 1.0296),
)
SRGB_PRIMARIES = ((0.640, 0.330), (0.300, 0.600), (0.150, 0.060))
P3_PRIMARIES = ((0.680, 0.320), (0.265, 0.690), (0.150, 0.060))
ADOBE_PRIMARIES = ((0.640, 0.330), (0.210, 0.710), (0.150, 0.060))
ADOBE_GAMMA = (
    563 / 256
)  # Adobe RGB (1998) uses gamma 2 + 51/256, stored as u8Fixed8 563/256
Matrix = tuple[tuple[float, float, float], ...]


def _mul(a: Matrix, b: Matrix) -> Matrix:
    return tuple(
        tuple(sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3))
        for i in range(3)
    )


def _apply(m: Matrix, v: tuple[float, ...]) -> tuple[float, float, float]:
    return tuple(sum(m[i][k] * v[k] for k in range(3)) for i in range(3))  # type: ignore[return-value]


def _inv(m: Matrix) -> Matrix:
    (a, b, c), (d, e, f), (g, h, i) = m
    det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    adj = (
        (e * i - f * h, c * h - b * i, b * f - c * e),
        (f * g - d * i, a * i - c * g, c * d - a * f),
        (d * h - e * g, b * g - a * h, a * e - b * d),
    )
    return tuple(tuple(x / det for x in row) for row in adj)


def _xyz(x: float, y: float) -> tuple[float, float, float]:
    return (x / y, 1.0, (1.0 - x - y) / y)


def _rgb_to_xyz(primaries: tuple[tuple[float, float], ...]) -> Matrix:
    """RGB to XYZ (D65 white) from the primaries: the columns are scaled so that R = G = B = 1 maps to white."""
    cols = [_xyz(x, y) for x, y in primaries]
    p: Matrix = tuple(tuple(cols[j][i] for j in range(3)) for i in range(3))
    scale = _apply(_inv(p), _xyz(*D65_XY))
    return tuple(tuple(p[i][j] * scale[j] for j in range(3)) for i in range(3))


def _to_d50(m: Matrix) -> Matrix:
    src = _apply(BRADFORD, D65)
    dst = _apply(BRADFORD, D50)
    diag: Matrix = tuple(
        tuple(dst[i] / src[i] if i == j else 0.0 for j in range(3)) for i in range(3)
    )
    adapt = _mul(_inv(BRADFORD), _mul(diag, BRADFORD))
    return _mul(adapt, m)


def _s15(value: float) -> bytes:
    return struct.pack(">i", round(value * 65536))


def _xyz_tag(value: tuple[float, ...]) -> bytes:
    return b"XYZ " + b"\x00" * 4 + b"".join(_s15(v) for v in value)


def _curv_tag(trc: float | list[int]) -> bytes:
    if isinstance(trc, float):
        return (
            b"curv"
            + b"\x00" * 4
            + struct.pack(">I", 1)
            + struct.pack(">H", round(trc * 256))
        )
    body = b"".join(struct.pack(">H", v) for v in trc)
    return b"curv" + b"\x00" * 4 + struct.pack(">I", len(trc)) + body


def _desc_tag(text: str) -> bytes:
    raw = text.encode("ascii") + b"\x00"
    # Unicode language and count, script code and count, and the 67-byte script buffer: all empty.
    return b"desc" + b"\x00" * 4 + struct.pack(">I", len(raw)) + raw + b"\x00" * 78


def _text_tag(text: str) -> bytes:
    return b"text" + b"\x00" * 4 + text.encode("ascii") + b"\x00"


def _header(size: int) -> bytes:
    head = (
        struct.pack(
            ">I4sI4s4s4s", size, b"\x00" * 4, 0x02100000, b"mntr", b"RGB ", b"XYZ "
        )
        + struct.pack(">6H", 2000, 1, 1, 0, 0, 0)
        + b"acsp"
        + b"\x00" * 4  # platform
        + b"\x00" * 4  # flags
        + b"\x00" * 4  # manufacturer
        + b"\x00" * 4  # model
        + b"\x00" * 8  # attributes
        + struct.pack(">I", 0)  # perceptual rendering intent
        + b"".join(_s15(v) for v in D50)  # PCS illuminant
        + b"\x00" * 4  # creator
        + b"\x00" * 16  # profile ID (not computed)
        + b"\x00" * 28  # reserved
    )
    if len(head) != 128:
        raise ValueError("ICC header must be 128 bytes")
    return head


def _profile(
    description: str, primaries: tuple[tuple[float, float], ...], trc
) -> bytes:
    d50 = _to_d50(_rgb_to_xyz(primaries))
    columns = [tuple(d50[i][j] for i in range(3)) for j in range(3)]
    tags = [
        (b"desc", _desc_tag(description)),
        (
            b"cprt",
            _text_tag("Self-made for OpenCDR test inputs; no third-party content"),
        ),
        (b"wtpt", _xyz_tag(D50)),
        (b"rXYZ", _xyz_tag(columns[0])),
        (b"gXYZ", _xyz_tag(columns[1])),
        (b"bXYZ", _xyz_tag(columns[2])),
        (b"rTRC", _curv_tag(trc)),
        (b"gTRC", _curv_tag(trc)),
        (b"bTRC", _curv_tag(trc)),
    ]
    table_at = 128 + 4 + 12 * len(tags)
    index = bytearray(struct.pack(">I", len(tags)))
    body = bytearray()
    for signature, data in tags:
        index += signature + struct.pack(">II", table_at + len(body), len(data))
        body += data + b"\x00" * ((-len(data)) % 4)
    total = table_at + len(body)
    return _header(total) + bytes(index) + bytes(body)


def _srgb_table() -> list[int]:
    """The sRGB decoding curve as 1024 u16 samples."""
    entries = []
    for i in range(1024):
        x = i / 1023
        y = x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4
        entries.append(round(y * 65535))
    return entries


def srgb() -> bytes:
    return _profile("OpenCDR synthetic sRGB profile", SRGB_PRIMARIES, _srgb_table())


def display_p3() -> bytes:
    return _profile("OpenCDR synthetic Display P3 profile", P3_PRIMARIES, _srgb_table())


def adobe_rgb() -> bytes:
    return _profile("OpenCDR synthetic Adobe RGB profile", ADOBE_PRIMARIES, ADOBE_GAMMA)
