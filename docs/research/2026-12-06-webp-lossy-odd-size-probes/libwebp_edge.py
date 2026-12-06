# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow", "numpy"]
# ///
"""Second decoder (libwebp via Pillow) for the odd-size probes. Usage: uv run --no-project libwebp_edge.py <dir>

<dir> holds the files written by `odd_edge --write <dir>` (names `<pattern>-<rgb|rgba>-<w>x<h>.webp`).
Prints, per file, the decoded size and the max per-channel error of the interior, last column, last row
and corner, against the same generated pattern as src/lib.rs. Inputs are generated, never read from a corpus.
"""

import sys
from pathlib import Path

import numpy as np
import PIL
from PIL import Image, features


def pattern(name: str, w: int, h: int) -> np.ndarray:
    """Source pixels [h, w, 4] (r, g, b, a), mirroring Pattern::pixel in src/lib.rs."""
    y, x = np.mgrid[0:h, 0:w]
    if name == "red":
        return np.stack(
            [
                np.full((h, w), 255),
                np.zeros((h, w), int),
                np.zeros((h, w), int),
                np.full((h, w), 255),
            ],
            -1,
        )
    t = np.minimum((x + y) * 4, 255)
    a = (
        255 - (x * 127 // max(w - 1, 1))
        if name == "gradient-alpha"
        else np.full((h, w), 255)
    )
    return np.stack([t, 255 - t, 128 + t // 4, a], -1)


def main(d: Path) -> None:
    print(f"# Pillow {PIL.__version__}, libwebp {features.version('webp')}")
    for f in sorted(d.glob("*.webp")):
        name, _kind, size = f.stem.rsplit("-", 2)
        w, h = (int(v) for v in size.split("x"))
        im = Image.open(f)
        im.load()
        mode = im.mode  # what libwebp produced, before the comparison conversion
        # compare alpha only when libwebp produced it, as the Rust side does
        im = im.convert("RGBA" if "A" in mode else "RGB")
        got = np.asarray(im).astype(int)
        ch = got.shape[2]
        err = np.abs(got - pattern(name, w, h)[:, :, :ch]).max(axis=2)
        interior = err[: h - 1, : w - 1].max(initial=0)
        print(
            f"{f.stem}\tdecoded={im.size[0]}x{im.size[1]} mode={mode}\tinterior={interior}"
            f"\tlast_col={err[: h - 1, w - 1].max(initial=0)}\tlast_row={err[h - 1, : w - 1].max(initial=0)}"
            f"\tcorner={err[h - 1, w - 1]}"
        )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: libwebp_edge.py <dir>")
    main(Path(sys.argv[1]))
