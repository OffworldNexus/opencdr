# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Pin and re-check the ICC allow-list candidates of profiles.toml (research tool, never shipped).

  uv run --no-project docs/research/icc-allowlist/icc_pin.py fetch DIR   # download, verify length + sha256
  uv run --no-project docs/research/icc-allowlist/icc_pin.py check DIR   # lcms2 check of every fetched file

`fetch` writes each profile to DIR/<id>.icc and fails on any length or SHA-256 mismatch. DIR must be new
or empty and outside the repository (exit 2 otherwise): the bytes are third-party files and are never
committed (their licences are in profiles.toml). Only `check` loads liblcms2 (ctypes). It converts the
primaries, white, a grey ramp and a 17^3 grid to double precision, compares the profile with its source
row, and fails when a number moves from profiles.toml, when an `admit` or `defer` entry breaks a threshold,
when a black point above zero is not marked needs_black_scaling, or when a `refuse` entry passes all of
them. A cached file that is missing is a PROBLEM. The product has no ICC parser (ADR-0002, #195).
"""

from __future__ import annotations

import base64
import ctypes as C
import functools
import hashlib
import io
import math
import sys
import tomllib
import urllib.request
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
UA = {"User-Agent": "curl/8.5"}
MAX_BYTES = 4_000_000
# Thresholds (research note, section 3): the colour module's error budget is 1 output code.
BRIGHT_CODES, DARK_CODES, WHITE_DE, PRIMARIES_DE, BLACK_Y = 1.0, 2.0, 0.1, 0.1, 0.02
TOL = {"codes": 0.05, "de": 0.005, "trc": 0.0005}


def load() -> list[dict]:
    with (HERE / "profiles.toml").open("rb") as fh:
        return tomllib.load(fh)["profile"]


def capped(data: bytes) -> bytes:
    """Refuse a payload over MAX_BYTES: a truncated read would hash as a different, shorter file."""
    if len(data) > MAX_BYTES:
        raise ValueError("payload over MAX_BYTES")
    return data


def fetch_one(p: dict) -> bytes:
    req = urllib.request.Request(p["url"], headers=UA)
    with urllib.request.urlopen(req, timeout=40) as r:
        data = capped(r.read(MAX_BYTES + 1))
    if p.get("encoding") == "base64":
        data = capped(base64.b64decode(data))
    if "zip_member" in p:
        with zipfile.ZipFile(io.BytesIO(data)) as z, z.open(p["zip_member"]) as fh:
            data = capped(fh.read(MAX_BYTES + 1))
    return data


def cmd_fetch(out: Path) -> int:
    if out.resolve().is_relative_to(REPO):
        print(
            f"{out} is inside the repository; fetch into a directory outside it",
            file=sys.stderr,
        )
        return 2
    out.mkdir(parents=True, exist_ok=True)
    if any(out.iterdir()):
        print(f"{out} is not empty", file=sys.stderr)
        return 2
    bad = 0
    for p in load():
        if p["status"] == "pending":
            print(f"SKIP   {p['id']}: pending, no bytes pinned")
            continue
        try:
            data = fetch_one(p)
        except Exception as exc:  # noqa: BLE001 - report every network or archive failure by name
            print(f"FAIL   {p['id']}: {type(exc).__name__}")
            bad += 1
            continue
        ok = (
            len(data) == p["length"] and hashlib.sha256(data).hexdigest() == p["sha256"]
        )
        print(f"{'OK    ' if ok else 'FAIL  '} {p['id']}: {len(data)} bytes")
        bad += not ok
        if ok:
            (out / f"{p['id']}.icc").write_bytes(data)
    return 1 if bad else 0


# ---- lcms2 through ctypes (loaded by `check` only) ---------------------------------------------------
VP = C.c_void_p
TYPE_RGB_DBL = (1 << 22) | (4 << 16) | (3 << 3)
TYPE_XYZ_DBL = (1 << 22) | (9 << 16) | (3 << 3)
RELCOL, NOOPT_NOCACHE, BPC = 1, 0x0100 | 0x0040, 0x2000
D50 = (0.9642, 1.0, 0.8249)
GRID = [
    (r / 16, g / 16, b / 16) for r in range(17) for g in range(17) for b in range(17)
]
RAMP = [i / 32 for i in range(33)]


class XYY(C.Structure):
    _fields_ = [("x", C.c_double), ("y", C.c_double), ("Y", C.c_double)]


class XYYTriple(C.Structure):
    _fields_ = [("R", XYY), ("G", XYY), ("B", XYY)]


@functools.cache
def lcms() -> C.CDLL:
    """liblcms2.so.2 with its signatures set, loaded on first use: `fetch` never needs it."""
    lib = C.CDLL("liblcms2.so.2")
    lib.cmsOpenProfileFromMem.restype = VP
    lib.cmsOpenProfileFromMem.argtypes = [C.c_char_p, C.c_uint32]
    lib.cmsCloseProfile.argtypes = [VP]
    lib.cmsCreateXYZProfile.restype = VP
    lib.cmsCreateTransform.restype = VP
    lib.cmsCreateTransform.argtypes = [
        VP,
        C.c_uint32,
        VP,
        C.c_uint32,
        C.c_uint32,
        C.c_uint32,
    ]
    lib.cmsDoTransform.argtypes = [VP, VP, VP, C.c_uint32]
    lib.cmsDeleteTransform.argtypes = [VP]
    lib.cmsBuildGamma.restype = VP
    lib.cmsBuildGamma.argtypes = [VP, C.c_double]
    lib.cmsBuildParametricToneCurve.restype = VP
    lib.cmsBuildParametricToneCurve.argtypes = [VP, C.c_int, C.POINTER(C.c_double)]
    lib.cmsCreateRGBProfile.restype = VP
    lib.cmsCreateRGBProfile.argtypes = [
        C.POINTER(XYY),
        C.POINTER(XYYTriple),
        C.POINTER(VP),
    ]
    lib.cmsGetEncodedCMMversion.restype = C.c_int
    return lib


def inv3(m):
    (a, b, c), (d, e, f), (g, h, i) = m
    det = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g)
    return [
        [(e * i - f * h) / det, (c * h - b * i) / det, (b * f - c * e) / det],
        [(f * g - d * i) / det, (a * i - c * g) / det, (c * d - a * f) / det],
        [(d * h - e * g) / det, (b * g - a * h) / det, (a * e - b * d) / det],
    ]


def mul(m, v):
    return [sum(m[r][c] * v[c] for c in range(3)) for r in range(3)]


def matmul(a, b):
    return [
        [sum(a[r][k] * b[k][c] for k in range(3)) for c in range(3)] for r in range(3)
    ]


BRADFORD = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
]
# Row definitions: primaries (xy), the transfer function as (eotf, inverse) and its lcms2 curve.
D65 = (0.3127, 0.3290)
PRIM = {
    "srgb": [(0.64, 0.33), (0.30, 0.60), (0.15, 0.06)],
    "display-p3": [(0.68, 0.32), (0.265, 0.69), (0.15, 0.06)],
    "adobe-rgb": [(0.64, 0.33), (0.21, 0.71), (0.15, 0.06)],
    "rec2020": [(0.708, 0.292), (0.170, 0.797), (0.131, 0.046)],
}
SRGB_PARAMS = [2.4, 1 / 1.055, 0.055 / 1.055, 1 / 12.92, 0.04045]
BT709_PARAMS = [1 / 0.45, 1 / 1.099, 0.099 / 1.099, 1 / 4.5, 0.081]
ROW_CURVE = {
    "srgb": ("param", SRGB_PARAMS),
    "display-p3": ("param", SRGB_PARAMS),
    "adobe-rgb": ("gamma", 563 / 256),
    "rec2020": ("param", BT709_PARAMS),
}


def xyz_of(xy):
    return (xy[0] / xy[1], 1.0, (1 - xy[0] - xy[1]) / xy[1])


def nominal(row: str):
    """Colorant XYZ (D50, Bradford) of a row's primaries, one list per channel."""
    cols = [xyz_of(p) for p in PRIM[row]]
    w = xyz_of(D65)
    m = [[cols[c][r] for c in range(3)] for r in range(3)]
    s = mul(inv3(m), w)
    d65 = [[m[r][c] * s[c] for c in range(3)] for r in range(3)]
    ms, md = mul(BRADFORD, w), mul(BRADFORD, D50)
    scale = [[md[i] / ms[i] if i == j else 0.0 for j in range(3)] for i in range(3)]
    adapt = matmul(inv3(BRADFORD), matmul(scale, BRADFORD))
    d50 = matmul(adapt, d65)
    return [[d50[r][c] for r in range(3)] for c in range(3)]


def lab(xyz):
    def f(t):
        return t ** (1 / 3) if t > 216 / 24389 else (24389 / 27 * t + 16) / 116

    fx, fy, fz = (f(xyz[i] / D50[i]) for i in range(3))
    return (116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz))


def de76(a, b):
    return math.dist(lab(a), lab(b))


def srgb_eotf(v):
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def bt709_eotf(v):
    return v / 4.5 if v < 0.081 else ((v + 0.099) / 1.099) ** (1 / 0.45)


TRC_MODELS = {
    "srgb-parametric": srgb_eotf,
    "gamma-2.2": lambda v: v**2.2,
    "gamma-2.19921875": lambda v: v ** (563 / 256),
    "gamma-2.4": lambda v: v**2.4,
    "bt709-oetf-inverse": bt709_eotf,
    "gamma-1.8": lambda v: v**1.8,
    "linear": lambda v: v,
}


def run(h_in, h_out, in_type, out_type, pts, flags):
    lib = lcms()
    xf = lib.cmsCreateTransform(h_in, in_type, h_out, out_type, RELCOL, flags)
    if not xf:
        return None
    n = len(pts)
    src = (C.c_double * (3 * n))(*[c for p in pts for c in p])
    dst = (C.c_double * (3 * n))()
    lib.cmsDoTransform(xf, src, dst, n)
    lib.cmsDeleteTransform(xf)
    return [tuple(dst[3 * i : 3 * i + 3]) for i in range(n)]


def row_profile(row: str):
    lib = lcms()
    kind, arg = ROW_CURVE[row]
    if kind == "gamma":
        curve = lib.cmsBuildGamma(None, arg)
    else:
        curve = lib.cmsBuildParametricToneCurve(None, 4, (C.c_double * 5)(*arg))
    curves = (VP * 3)(curve, curve, curve)
    w = XYY(*D65, 1.0)
    tri = XYYTriple(*[XYY(*xy, 1.0) for xy in PRIM[row]])
    return lib.cmsCreateRGBProfile(C.byref(w), C.byref(tri), curves)


def row_codes(h, row: str, flags: int) -> tuple[float, float]:
    """Max error in 8-bit codes (bright, dark) of profile -> nominal row. Fails closed: (inf, inf)
    when the row profile or the transform cannot be built.

    Bright: every channel at least 16/255. Dark: any channel below 16/255, the saturated gamut edges included.
    """
    lib = lcms()
    dst = row_profile(row)
    if not dst:
        return math.inf, math.inf
    out = run(h, dst, TYPE_RGB_DBL, TYPE_RGB_DBL, GRID, flags)
    lib.cmsCloseProfile(dst)
    if out is None:
        return math.inf, math.inf
    bright = dark = 0.0
    for p, q in zip(GRID, out, strict=True):
        err = max(abs(q[i] - p[i]) for i in range(3))
        if min(p) >= 16 / 255:
            bright = max(bright, err)
        else:
            dark = max(dark, err)
    return bright * 255, dark * 255


def measure(data: bytes, row: str) -> dict:
    lib = lcms()
    h = lib.cmsOpenProfileFromMem(data, len(data))
    if not h:
        return {"opens": False}
    xyz = lib.cmsCreateXYZProfile()
    pts = [(1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1), (0, 0, 0)]
    prim = run(h, xyz, TYPE_RGB_DBL, TYPE_XYZ_DBL, pts, NOOPT_NOCACHE)
    ramp = run(
        h, xyz, TYPE_RGB_DBL, TYPE_XYZ_DBL, [(t, t, t) for t in RAMP], NOOPT_NOCACHE
    )
    if prim is None or ramp is None:
        return {"opens": True, "transform": False}
    white, black = prim[3], prim[4]

    def scale(v):
        return tuple((v[i] - black[i]) / (D50[i] - black[i]) * D50[i] for i in range(3))

    nom = nominal(row)
    fits = {
        n: max(abs(scale(r)[1] - fn(t)) for r, t in zip(ramp, RAMP, strict=True))
        for n, fn in TRC_MODELS.items()
    }
    trc = min(fits, key=fits.get)
    bright, dark = row_codes(h, row, NOOPT_NOCACHE | BPC)
    nobpc_bright, _ = row_codes(h, row, NOOPT_NOCACHE)
    lib.cmsCloseProfile(h)
    lib.cmsCloseProfile(xyz)
    return {
        "opens": True,
        "primaries_de76": max(de76(scale(prim[i]), nom[i]) for i in range(3)),
        "white_de76": de76(white, D50),
        "black_y": black[1],
        "trc": trc,
        "trc_max_abs_err": fits[trc],
        "bright_codes": bright,
        "dark_codes": dark,
        "no_bpc_bright_codes": nobpc_bright,
    }


def passes(m: dict) -> bool:
    return bool(
        m.get("opens")
        and m.get("bright_codes", 99) <= BRIGHT_CODES
        and m.get("dark_codes", 99) <= DARK_CODES
        and m.get("white_de76", 99) <= WHITE_DE
        and m.get("primaries_de76", 99) <= PRIMARIES_DE
        and m.get("black_y", 99) <= BLACK_Y
    )


def cmd_check(src: Path) -> int:
    print(f"lcms2 {lcms().cmsGetEncodedCMMversion()}")
    problems = 0
    for p in load():
        if p["status"] == "pending":
            continue
        path = src / f"{p['id']}.icc"
        if not path.is_file():
            print(f"PROBLEM {p['id']}: no cached file; run fetch first")
            problems += 1
            continue
        data = path.read_bytes()
        if len(data) != p["length"] or hashlib.sha256(data).hexdigest() != p["sha256"]:
            # lcms2 has a history of parser CVEs: only a file that equals its pin is ever opened.
            print(f"PROBLEM {p['id']}: file differs from its pin, not opened")
            problems += 1
            continue
        m = measure(data, p["row"])
        rec = p["lcms2"]
        drift = [
            k
            for k, tol in (
                ("primaries_de76", "de"),
                ("white_de76", "de"),
                ("bright_codes", "codes"),
                ("dark_codes", "codes"),
                ("no_bpc_bright_codes", "codes"),
                ("trc_max_abs_err", "trc"),
            )
            if abs(m.get(k, 1e9) - rec[k]) > TOL[tol]
        ] + (["trc"] if m.get("trc") != p["trc"] else [])
        unflagged = m.get("black_y", 0.0) > 0 and not p.get("needs_black_scaling")
        ok = passes(m)
        want = p["status"] != "refuse"
        verdict = "ok" if ok == want and not drift and not unflagged else "PROBLEM"
        problems += verdict != "ok"
        print(
            f"{verdict:7} {p['status']:6} {p['row']:10} {p['id']:36} bright={m.get('bright_codes', 0):7.3f} "
            f"dark={m.get('dark_codes', 0):7.3f} dE={m.get('primaries_de76', 0):6.3f}"
            + (f" drift={drift}" if drift else "")
            + (
                " black point above zero but needs_black_scaling is not set"
                if unflagged
                else ""
            )
        )
    print(f"{problems} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in ("fetch", "check"):
        print(__doc__.split("\n\n")[0], file=sys.stderr)
        sys.exit(2)
    target = Path(sys.argv[2])
    sys.exit(cmd_fetch(target) if sys.argv[1] == "fetch" else cmd_check(target))
