# Test input generators

These scripts write every generated file under `tests/inputs/valid/`, plus one manifest per format directory,
`tests/inputs/valid/<format>/provenance.toml`.
Run them from the repository root:

```sh
uv run --no-project tests/inputs/gen/build.py
```

`build.py` writes 138 files (about 2.2 MB) and stops before writing anything if a per-format count differs from the
plan in `docs/research/test-inputs.md`, section 2a.

## Rules

- **Deterministic.** `random.Random(0)` is the only randomness. Nothing reads the clock, the environment or the network
  while generating, so a second run gives identical bytes and the manifest holds the same sha256 values.
- **Synthetic content only.** Pixels are computed gradients and seeded jitter. Metadata strings are invented
  (`SYNTHETIC: test value`, Unicode text, emoji). No file carries a name, place, device, serial number or GPS value.
- **Stdlib first.** `png.py`, `gif.py`, `bmp.py`, `tiff.py`, `apng.py`, `anim_gif.py`, `huge.py`, `lzw.py`, `exif.py`,
  `icc.py`, `manifest.py` and `common.py` import only the standard library.
- **One pinned library.** `jpeg.py` and `webp.py` use Pillow 13.0.0 (`MIT-CMU`), because the stdlib cannot write JPEG or
  WebP. The exact pin keeps the output bytes stable; `build.py` carries the same pin in its PEP 723 header.

## Modules

| Module | Writes |
|---|---|
| `build.py` | Entry point: collects every module, checks the counts, writes the files and the per-format manifests |
| `png.py` | `valid/png/` (31 files with `huge.py`): all colour types and depths, tRNS, Adam7, iCCP, eXIf |
| `huge.py` | The huge PNG pair, and the huge dimensions shared by the other modules |
| `gif.py` | `valid/gif/` (10 still GIFs) through `lzw.py` |
| `anim_gif.py` | `valid/gif-anim/` (10): frames, disposal, transparency, local tables, interlace, loop counts |
| `bmp.py` | `valid/bmp/` (11): palettes, 16-bit, 24 and 32 bpp, top-down, RLE4 and RLE8, 1 x 1 |
| `tiff.py` | `valid/tiff/` (11) and `valid/tiff-multipage/` (10) |
| `apng.py` | `valid/apng/` (10): frame counts, disposal, blend, default image in and out, 16-bit |
| `jpeg.py` | `valid/jpeg/` (22) through Pillow |
| `webp.py` | `valid/webp/` (13) and `valid/webp-anim/` (10) through Pillow; the one-frame animation is assembled here |
| `lzw.py`, `exif.py`, `icc.py` | Shared: the LZW encoder, the TIFF/EXIF writer, the ICC profile builder |
| `manifest.py` | Renders one `provenance.toml` per format directory, one `[[file]]` per file, schema section 6 |
| `common.py` | The seed, the `Item` record and the synthetic samples |

## Choices worth knowing

- **ICC profiles.** Pillow's `ImageCms` builds only sRGB, LAB and XYZ profiles. `icc.py` builds the sRGB, Display P3 and
  Adobe RGB profiles itself: matrix/TRC ICC v2, colorants from the published primaries and white points, adapted to D50
  with the Bradford transform. The bytes are self-made; no third-party profile is copied.
- **Huge files.** JPEG 65500 x 8, GIF 65500 x 4, WebP 16383 x 2, PNG 16384 x 16384 grey and 65535 x 2. The
  BMP 24-bit file (65500 x 2) and the TIFF LZW file (65500 x 2) are the huge files of their formats, so each format
  keeps the planned count. The 16384 x 16384 grey PNG decompresses to 256 MiB; Pillow needs its pixel-count limit lifted
  to open it.
- **APNG default image out.** `acTL` says 3 frames and the hidden default image has no `fcTL` before it. Pillow counts
  the hidden default as a fourth frame; the file itself follows the APNG layout.
- **Animated WebP, one frame.** Pillow writes a one-frame save as a still image, so the animation container is
  assembled from the still's bitstream.

## Acknowledgement

The GIF files follow the GIF89a format. As GIF89a section 3 requires, the format's acknowledgement is:

> The Graphics Interchange Format(c) is the Copyright property of CompuServe Incorporated. GIF(sm) is a Service Mark
> property of CompuServe Incorporated.

Source: https://www.w3.org/Graphics/GIF/spec-gif89a.txt (read 2026-12-05).

## Not produced

- Camera RAW, HEIC and AVIF: out of scope for this set.
- Synthetic metadata fixtures: none yet. The count stays at 138 (see `docs/research/test-inputs.md`, section 2a).
  `synthetic = true` in a manifest entry marks only synthetic-metadata fixtures, and no entry carries it today.
