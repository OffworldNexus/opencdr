# Licence-clean valid image inputs for M1: generated and wild sets (phase 1 plan)
- Node: #57 (phase 1 of epic #54); owner decisions #80 and fix pass B1-B2, M3-M5, m7-m9 applied   - Author: researcher   - Date: 2026-12-05
- Scope: every M1 image format and feature. Camera RAW is out of M1 (owner, #66). Limits: 5 MiB per file, non-RAW total <= 200 MiB.
- No file bytes are committed in phase 1. Phase 2 (implementer) commits them through Git LFS.

## TL;DR
- **Two sets, both valid and benign.** Generated: **138 files, about 6.7 MB** (worst case), 10 format targets, each >= 10 files. Wild: **281 files, about 5.1 MB** (4.7 MB measured, 0.4 MB estimated): 165 accepted on explicit grants (E1; PngSuite 153 is provisional until the archive is read), 2 accepted on grants whose file bytes were not fetched (E1*), 114 pending a per-file check (E2). Total: **419 files, about 11.8 MB**.
- **Wild means valid, inert, benign, and not a reproducer.** Every wild file must decode cleanly with a mainstream decoder (phase 2 check). Corrupt, crash-class or exploit-shaped files go to the corpus (#58), never to wild.
- **Generator library (RESOLVED, Q1):** stdlib first; Pillow 13.0.0 (`MIT-CMU`, pinned in the PEP 723 header) only where the stdlib cannot write the format (JPEG, WebP).
- **Evidence levels.** E1: the source states an explicit grant that names the file or set, and names an author. E1*: the grant is read, but the file bytes are not. E2: a permissive repository licence only; the per-file author comes from git history at commit time. Unknown or all-rights-reserved is refused.
- **Refused for licence reasons:** libtiff test images (no licence sentence), giflib `pic/` (per-image origin unknown), ImageMagick tests (licence not on the list), exiftool `t/images` (GPL-3.0 repo), Kodak images (no licence), libjpeg-turbo `monkey12.jpg`, `monkey16.png`, `vgl_*`, `shira_bird8.bmp` (author not named), Pillow `Tests/images` in bulk, Commons karyotype and NASA poster (over 5 MiB), Commons X-Face GIF (identifiable person), Commons `CMYK-gl.jpg` (chain of title), any CC BY-SA file.
- **Not surveyed:** zune-jpeg test images; Commons animated files beyond the search listing (U4, U8).

## Developer Experience Implications
- "Any file in, something that fits your constraints out" needs one valid file per feature a developer will hit. The generated set covers the systematic cases; the wild set covers what real encoders emit.
- Huge-but-valid: `huge_solid_16384x16384.png` is 293,992 bytes. It is colour type 0 (grey, 8-bit): its decompressed image data is 268,451,840 bytes (256 MiB), or 1 GiB as RGBA8. It is bomb-shaped (about 913:1). The policy's limits must reject or stream it with a typed, explained result.

## 1. Probe facts (generated set; unreproduced until phase 2)
Probe scripts (`pillow-probe.py`, `pillow-probe2.py`, `stdlib-png-probe.py`, `icc-scan.py`, `wild-survey.py`) are scratch and not committed. Every "measured" number here stays unreproduced until phase 2 commits the generators and probes.
- Pillow 13.0.0 **can** save: CMYK JPEG (Adobe APP14), baseline and progressive JPEG; PNG grey, grey+alpha, RGBA and palette at 1/2/4/8 bits (`bits=`), `I;16` grey; APNG 8-bit with `acTL`/`fcTL` and disposal/blend lists; animated WebP lossy and lossless; still WebP with `ALPH`; 2-frame animated GIF; multi-page TIFF; TIFF raw, packbits, LZW, Deflate, CMYK; BMP 1/8/24/32 bpp; EXIF orientation read back as 6 in JPEG, PNG, TIFF, WebP; UTF-16LE XPTitle and UserComment (`UNICODE\0`) round-trip in JPEG; ICC sRGB and LAB embed.
- Pillow 13.0.0 **cannot**: interlaced PNG (`interlace=` ignored; the stdlib Adam7 writer was read back by Pillow pixel-for-pixel); 16-bit RGB PNG (`RGB;16B` unrecognised); interlaced GIF; per-frame GIF disposal list (`TypeError`); sides above 65500 (`Maximum supported image dimension is 65500`); Display P3 or Adobe RGB profiles (`ImageCms` builds only sRGB, LAB, XYZ). Pillow refuses to open images above 178,956,970 pixels (`DecompressionBombError`).
- Stdlib writer, verified: Adam7 RGB8 17x9 (interlace byte 1); RGB16 16x8 (Pillow mode `RGB`); grey 16384x16384 PNG at 293,992 bytes, IDAT length h x (w+1) = 268,451,840 verified by `zlib` alone; 65535x2 PNG at 209 bytes.
- Pillow huge-side sizes: JPEG 65500x8 17,005 B; GIF 65500x4 918 B; WebP 16383x2 lossy 544 B, lossless 44 B; BMP 65500x2 24-bit 393,054 B; TIFF 65500x2 LZW 986 B.
- Format facts (read 2026-12-05): GIF89a section 20 (interlace bit 0x40), section 23 (disposal 0 to 3), 16-bit logical screen, section 3 (licence and acknowledgement) https://www.w3.org/Graphics/GIF/spec-gif89a.txt . JPEG `get_sof` reads height and width as 16-bit (`INPUT_2BYTES`) https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/main/src/jdmarker.c . BMP `biWidth` and `biHeight` are `LONG` https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapinfoheader . TIFF `ImageWidth` is `int32u` (ExifTool) https://exiftool.org/TagNames/EXIF.html . WebP RIFF https://developers.google.com/speed/webp/docs/riff_container . PNG 3rd edition https://www.w3.org/TR/2025/REC-png-3-20250624/ .

## 2. Summary by family
### 2a. Generated set (138 files, stdlib first)
| Format target | Planned | Features (count per feature) | Generator | Decision |
|---|---|---|---|---|
| PNG | 31 | grey 1/2/4/8/16-bit (5); palette 1/2/4/8 (4); grey+alpha 8/16 (2); RGB 8/16 (2); RGBA 8/16 (2); tRNS (2); Adam7 RGB8, palette4, RGBA16 (3); odd sizes 1x1, 1x17, 17x1, 13x7 (4); ICC sRGB, Display P3, Adobe RGB (3); eXIf with orientation and Unicode (2); huge 16384x16384 grey and 65535x2 (2) | stdlib; Pillow for `L`, `LA`, `RGBA`, `P` | ACCEPT |
| JPEG | 22 | baseline 4:2:0 and 4:4:4 (2); grey (1); progressive 4:2:0 and grey (2); CMYK baseline and progressive with APP14 (2); EXIF orientation 1 to 8 (8); ICC sRGB, Display P3, Adobe RGB (3); odd sizes 1x1, 17x9 (2); Unicode EXIF (1); huge 65500x8 (1) | Pillow 13.0.0 pinned | ACCEPT |
| GIF | 10 | palette 2, 16, 256 colours (3); transparency (1); interlaced (1); local colour table (1); odd sizes 1x1, 13x7 (2); grey (1); huge 65500x4 (1) | stdlib with LZW | ACCEPT |
| WebP (still) | 13 | lossy RGB (1); lossy with alpha (1); lossless RGB and RGBA (2); lossy q20 and q95 (2); odd sizes 1x1, 17x9 (2); ICC (3); EXIF orientation 6 and Unicode (1); huge 16383x2 (1) | Pillow 13.0.0 pinned | ACCEPT |
| BMP | 11 | palette 1/4/8 bpp (3); 16-bit RGB555 and BI_BITFIELDS 565 (2); 24 bpp (1); 32 bpp BGRA (1); top-down (1); RLE8 and RLE4 (2); 1x1 (1) | stdlib | ACCEPT |
| TIFF (baseline) | 11 | raw, PackBits, LZW, Deflate (4); grey 8-bit (1); RGB (1); palette (1); grey 16-bit (1); CMYK (1); orientation 6 (1); ICC (1) | stdlib `gen/tiff.py` (`zlib` for Deflate) | ACCEPT |
| APNG | 10 | 2, 5, 8 frames (3); disposal 0/1/2 (1); blend 0/1 (1); default image in and out (2); odd canvas 13x7 (1); 16-bit RGBA (1); 1x1 canvas (1) | Pillow for 8-bit; stdlib for 16-bit | ACCEPT |
| GIF (animated) | 10 | 2 and 8 frames (2); per-frame disposal (2); transparency (1); local table per frame (1); interlaced frames (1); loop 0 and 3 (2); single frame (1) | stdlib | ACCEPT |
| WebP (animated) | 10 | lossy 2, 5, 16 frames (3); lossless 2 frames (1); lossy with alpha (1); sub-rectangle frames (2); odd canvas 17x9 (1); single frame (1); EXIF (1) | Pillow 13.0.0 pinned | ACCEPT |
| TIFF (multi-page) | 10 | 2, 3, 8 pages (3); mixed sizes (1); LZW and Deflate (2); 16-bit grey pages (1); CMYK pages (1); 1-bit page (1); ICC on a page (1) | stdlib `gen/tiff.py` | ACCEPT |
Generated totals: 31 + 22 + 10 + 13 + 11 + 11 + 10 + 10 + 10 + 10 = 138.

### 2b. Wild set (281 files)
| Family | Accepted, E1 (165 incl. provisional) | E1* (2) | Pending, E2 (114) | Dropped |
|---|---|---|---|---|
| PNG | PngSuite valid families, **153, provisional** (2011 family listing; archive not read; exif file dropped, section 4); Commons `Garibal_16.png` (1, grey) | none | libpng `contrib/testpngs/*.png` **top level only, 106 files, 66,162 B measured**; image-png `tests/animated/basic_f20.png` (1, APNG) | libpng `crashers/` (25), `badpal/` (9), `png-3/` (1): excluded (corpus or not valid); image-png `tests/bugfixes` (11, per-file review, not counted) |
| JPEG | Commons `CMYK_closeup.jpg`, `CMYK_under_a_microscope.jpg` (2) | none | none | monkey12.jpg (author not named); portrait_2.jpg (identifiable person); Pillow `Tests/images` bulk |
| GIF | none | none | none | image-gif samples (13) and regression (3): no per-file provenance (U5); giflib `pic/`; crashtest and stall (corpus) |
| WebP | none | none | image-webp animated: `random_lossless.webp`, `random_lossy.webp`, `dispose_background.webp`, `reset_animation.webp` (4); lossless palettes: `lossless_indexed_1bit_palette.webp`, `_2bit_`, `_4bit_` (3). Total 7 | `color_index.webp` (manually constructed to reproduce a decoder error, per tests/CREDITS.md: a reproducer, corpus); `tiny.webp` (from bug report #81, author unknown); gallery1/2 photographs (no provenance) |
| BMP | none | none | image crate `tests/images/bmp/images` (66): suite provenance unknown (U6) | libjpeg-turbo `shira_bird8.bmp`, `vgl_*.bmp` (author not named) |
| TIFF multi-page | none | none | image crate `tests/images/tiff/testsuite` (13 excluding mandrill) (U7) | libtiff `test/images` (no licence); `mandrill.tiff` (SIPI image, terms not read); Commons: none found |
| APNG/animated | none | none | image crate `png/apng` (8), `gif/anim` (9) (U8) | Commons animated search hits (per-file licences not read) |
| ICC | Compact-ICC `sRGB-v4`, `sRGB-v2-magic`, `DisplayP3Compat-v4`, `DisplayP3Compat-v2-micro`, `AdobeCompat-v4`, `AdobeCompat-v2` (6); libjpeg-turbo `test1.icc`, `test3.icc` (2); color.org `sRGB_v4_ICC_preference.icc` (1, unchanged) = **9** | color.org `sRGB2014.icc` (1; grant read, file not fetched); Pillow `Tests/icc/sRGB_IEC61966-2-1_black_scaled.icc` (1; grant read, file not fetched) | none | Pillow `sGrey-v2-nano.icc` (no quoted grant); LittleCMS `testbed/*.icc`; ImageMagick profiles; Apple and Adobe Display P3 and Adobe RGB files (EULA) |
Wild totals: 165 (E1, of which PngSuite 153 provisional) + 2 (E1*) + 114 (E2) = **281**.

Note on the 150 to 300 guide: 281 is inside the 300 ceiling. Trim candidates are the libpng top-level items if the per-file check finds duplicates.

## 3. Generator plan (phase 2, `tests/inputs/gen/`)
- `gen/png.py`, `gen/gif.py`, `gen/bmp.py`, `gen/tiff.py`, `gen/apng.py`, `gen/anim_gif.py`, `gen/huge.py`: stdlib only.
- `gen/jpeg.py`, `gen/webp.py`: `dependencies = ["pillow==13.0.0"]` in the PEP 723 header, run with `uv run --no-project`.
- `gen/synthetic.py`: the `synthetic = true` metadata fixtures (section 7). `gen/manifest.py`: writes one `provenance.toml` per format directory (`tests/inputs/valid/<format>/provenance.toml`).
- `tests/inputs/gen/README.md` carries the CompuServe GIF acknowledgement (Q3, resolved): "The Graphics Interchange Format(c) is the Copyright property of CompuServe Incorporated. GIF(sm) is a Service Mark property of CompuServe Incorporated." (GIF89a section 3, read 2026-12-05.)
- Rules: fixed seed (`random.Random(0)`), no network, no clock, synthetic metadata strings only.

## 4. Wild set: sources, evidence, decisions
Read 2026-12-05 unless stated. Repository licences come from the GitHub licence API and the LICENSE text.
| Source (file read) | Licence text, quoted | Covers | Evidence | Decision |
|---|---|---|---|---|
| PngSuite `http://www.schaik.com/pngsuite/PngSuite.LICENSE` | "Permission to use, copy, modify and distribute these images for any purpose and without fee is hereby granted." "(c) Willem van Schaik, 1996, 2011" | "these images" (the suite) | E1 for the suite; count provisional | **ACCEPT, provisional** until the archive is read at commit (U9). Families and estimated counts: basic `basn`/`basi` 30; odd sizes `s01`-`s40` 36; background `bg*` 8; transparency `t*` 13; gamma `g*` 18; filters `f*` 10; palettes `pp`/`ps` 6; ancillary `c*` 22 listed on the index page, excluding exif (`cs` 4, which repeats `cs3`; `cd` 4; `ccw` 1; `ch` 2; `cm` 3; `ct` 8), against the 2011 estimate of 20; chunk order `oi*` 8; zlib `z*` 4. Total 153 as estimated (155 with the c* group at 22). Provisional until the archive is read. Corrupt `x*` 14 go to corpus. |
| PngSuite `exif` file (c* group, PNG `eXIf`) | Notice years 1996 and 2011; the suite's own page is dated April 2011 but describes the `exif` chunk as "added to PNG in 2017" | the notice does not name 2017 | **E1*-doubtful** | **DROP** (Q10). The grant's words "these images" have no date limit, so it may cover the file, but the page dating conflicts with the notice. Not decided here. |
| PngSuite `ct*` (8 text files) and `cm*` (3 `tIME` files) | the same grant | the suite | E1 | **KEEP with a recorded allow-list** (section 7). The text chunks are expected to be the licensor's own published credit lines (the suite author's name and test-language strings), and `tIME` the suite's own dates. The chunk dump at commit must confirm this; `personal_data = false` only after that dump shows nothing else. Stripping them would remove the feature under test. |
| libpng `contrib/testpngs/*.png` (top level, 106 files, 66,162 B), `https://github.com/pnggroup/libpng` | PNG Reference Library License v2: "Permission is hereby granted to use, copy, modify, and distribute this software ... for any purpose, without fee". Notice: "Some files in the 'contrib' directory ... have other copyright owners". | the library, with contrib caveat | E2 | **PENDING** per-file owner check (U1). Excluded subdirectories: `crashers/` (25), `badpal/` (9), `png-3/` (1). |
| image-png `tests/animated/basic_f20.png`, `https://raw.githubusercontent.com/image-rs/image-png/master/LICENSE-APACHE` | Apache License 2.0 | the repository | E2 | PENDING (author from history, U10). |
| Commons `CMYK_closeup.jpg`, `CMYK_under_a_microscope.jpg`, `Garibal_16.png` (section 6) | CC0 per the file page template (`{{self\|cc-zero}}`, `{{self\|Cc-zero}}`); CC0 Universal legal code | the file | E1 (uploader-declared, recorded) | **ACCEPT** after the privacy steps (Q6 resolved). |
| Compact-ICC, `https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/license` (fetched 2026-12-05) | "CC0 1.0 Universal" (full legal code) | all six profiles, per the repository page: "released to the public domain under the Creative Commons CC0 license" | E1 | **ACCEPT** (6 files; the repository page names them). |
| libjpeg-turbo `testimages/LICENSE.txt`, `https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/main/testimages/LICENSE.txt` | "test1.icc and test3.icc are from Little CMS ... Copyright (c) 2023 Marti Maria Saguer" with the MIT permission text | `test1.icc`, `test3.icc` (names given) | E1 | **ACCEPT** (2). The whole LICENSE.txt is committed as `licenses/libjpeg-turbo-testimages.txt`. |
| color.org `https://www.color.org/srgbprofiles.xalter` (quoted again in Pillow's `Tests/icc/LICENSE.txt`) | "permission to use, copy and distribute this file for any purpose is hereby granted without fee, provided that the file is not changed including the ICC copyright notice tag" | `sRGB_v4_ICC_preference.icc` (named) | E1 | **ACCEPT** (byte-identical; notice committed). |
| Pillow `Tests/icc/LICENSE.txt`, `https://raw.githubusercontent.com/python-pillow/Pillow/main/Tests/icc/LICENSE.txt` (fetched 2026-12-05) | The same grant, which names `sRGB_v4_ICC_preference.icc` and `sRGB_IEC61966-2-1_black_scaled.icc`; `sGrey-v2-nano.icc` is not named | the two named files | E1* (licence read; file bytes not fetched, U12) | **ACCEPT** `black_scaled` on E1* (byte-identical once fetched; notice committed). `sGrey-v2-nano.icc`: **REJECT** (no grant). |
| color.org profile library, `https://www.color.org/profiles.xalter` | "may be copied, distributed, embedded, made, used, and sold without restriction ... Altered versions ... shall have the original identification and copyright information removed" (ICC licensing section, file not named) | ICC-owned profiles generally; `sRGB2014.icc` is the file the profile page names | **E1*** (the profile file was not fetched, U12) | **ACCEPT** `sRGB2014.icc` on E1*, identification kept; fetch and hash at commit. |
| libwebp `COPYING`, `https://github.com/webmproject/libwebp/blob/main/COPYING` | "Copyright (c) 2010, Google Inc." BSD-3 | the repository | E2 (no per-file provenance) | `test.webp` not counted (content provenance not established). |
| image-webp `tests/CREDITS.md` (`git show HEAD:tests/CREDITS.md`, read 2026-12-05) and `LICENSE-APACHE`, `LICENSE-MIT` | Apache-2.0 or MIT, repository; CREDITS.md describes each file's origin | the animated and palette files named above | E2 with the origin stated | **PENDING** (E2, 7 files): authors below; decode check and per-file licence confirmation at commit. `color_index.webp` and `tiny.webp` **DROPPED** (M3). |
| libjpeg-turbo `monkey12.jpg`, `monkey16.png`, `vgl_*`, `shira_bird8.bmp` | "Image copyright holders are not named" (LICENSE.txt); monkey and vgl embed sRGB2014 | the images | not met: author missing | **REJECT** (no author). |
| image-rs `image`, `image-gif`, `image-tiff`, other test trees | Apache-2.0 or MIT (repository) | files of unknown provenance | E2 not met for photos and suites | PENDING or REJECT per U3, U5 to U8. |
| giflib `pic/`; libtiff `test/images/`; ImageMagick tests; exiftool `t/images`; Pillow `Tests/images`; Kodak (`http://r0k.us/graphics/kodak/`) | giflib "= MIT" with no per-image origin; libtiff no sentence; ImageMagick licence not on the list; exiftool GPL-3.0; Kodak second-hand | not met | **REJECT** |
| NASA `https://www.nasa.gov/multimedia/guidelines/index.html`; NOAA `https://noaa.gov/office-education/outreach-communication/faq` | NASA: "generally are not subject to copyright"; third-party material must be cleared. NOAA: "Nearly all ... is in the public domain", with credit and "Not all content ... is NOAA-sourced" | not per item | NOT USED (none selected; the NASA poster is over 5 MiB) |
| Commons `Human_karyotype...png` (10,040,714 B); `TRAPPIST-1e...png` (11,558,285 B); `Extended_X-Face...gif` (identifiable person); `CMYK-gl.jpg` (chain of title); CC BY-SA files | per file | size, person, chain or licence | **REJECT** |

### image-webp authors (git history, `--diff-filter=A`, read 2026-12-05)
| File | Origin (CREDITS.md) | Author (first commit) | Commit |
|---|---|---|---|
| `animated/random_lossless.webp` | ImageMagick `convert ... +noise Random` (synthetic) | Jonathan Behrens | 944a249, 2023-12-17 |
| `animated/random_lossy.webp` | ImageMagick (synthetic) | Jonathan Behrens | 944a249, 2023-12-17 |
| `animated/dispose_background.webp` | Pillow script in CREDITS.md (synthetic) | Jay Hemnani | e3b5c8e, 2026-12-01 |
| `animated/reset_animation.webp` | webpmux from three cwebp PNGs (synthetic) | Sergey "Shnatsel" Davidoff | 293b0c2, 2026-12-01 |
| `regression/lossless_indexed_{1,2,4}bit_palette.webp` | "Manually created with GIMP" | Sergey "Shnatsel" Davidoff | 877cf7a, 2025-06-03 |

## 5. Size budget (feeds docs/testing/TEST-INPUTS-BUDGET.md)
Generated (bytes per pixel, Pillow 13.0.0 and stdlib, 512x384 noisy synthetic; upper bounds at planned sizes): PNG about 2.0 MB; JPEG 0.3; GIF 0.1; WebP still 0.3; BMP 0.6; TIFF baseline 0.6; APNG 1.3 (typical under 0.3); GIF animated 0.16; WebP animated 0.2; TIFF multi-page 1.1. **Generated total 6.7 MB (worst case).**

Wild, measured: libpng top level 66,162 B (106 files); Garibal 89,148 B; Commons CMYK 3,936,121 B (2,081,826 + 1,854,295); test1.icc 557,536 B; test3.icc 28,484 B; Compact-ICC six profiles 3,006 B (480 x 3 + 736 + 456 + 374). Sum 4,680,457 B (4.68 MB). Wild, estimated: PngSuite 153 files about 0.3 MB; image-webp 7 files about 0.03 MB; `sRGB_v4` and `black_scaled` and `sRGB2014` about 0.1 MB; `basic_f20.png` about 0.01 MB. Estimate 0.44 MB. **Wild total: 281 files, about 5.1 MB (4.7 MB measured, 0.4 MB estimated).**

**Total inputs: 419 files, about 11.8 MB** (6.7 + 5.1). Per-file limit 5 MiB holds (largest: `CMYK_closeup.jpg`, 2.08 MB). Far below the 100 MiB wild and 200 MiB non-RAW limits.

## 6. Manifest schema
One `provenance.toml` per format directory: `tests/inputs/valid/<format>/provenance.toml` for generated files and `tests/inputs/wild/<format>/provenance.toml` for wild files. Each stays under the 64 KiB plain-text cap (a single manifest for all 138 generated entries would be about 94 KiB, so the split is required). Text files stay plain git under the `.gitattributes` text resets: `tests/inputs/wild/NOTICE.md`, `tests/inputs/wild/licenses/<source>.txt`, and every `provenance.toml` (M5).

```toml
[[file]]
name = "wild/png/libpng/testpngs/rgb-alpha-16.png"   # path under tests/inputs/
class = "wild"                       # "generated" | "wild"  (reproducers never carry class "wild")
kind = "wild"
status = "accepted"                  # accepted | provisional | pending | rejected
sha256 = "<64 hex, at commit>"       # sha256 of the committed bytes
sha256_upstream = "<64 hex>"         # sha256 of the upstream file, or "" when generated
bytes = 1234
modified = false                     # false when byte-identical to upstream (for example unchanged color.org and Pillow profiles, and PngSuite files)
origin = "https://github.com/pnggroup/libpng/tree/libpng18/contrib/testpngs"
source_url = "https://github.com/pnggroup/libpng/blob/libpng18/contrib/testpngs/rgb-alpha-16.png"
author = "<per-file author from git history, at commit>"
fetched = "2026-12-05"
licence = "PNG Reference Library License v2"
licence_file = "wild/licenses/libpng.txt"
evidence = "E2"                      # E1 | E1* | E2 | generated
features = ["png", "rgb", "16-bit", "alpha"]
synthetic = false
personal_data = false
decoded_by = "png 0.18.1 (phase-2 decode check)"
privacy_removed = []                 # list of {chunk, bytes}, e.g. [{chunk = "tEXt", bytes = 42}]
metadata_allowlist = []              # chunks kept on purpose, with a reason, e.g. [{chunk = "tIME", reason = "PngSuite cm* test file"}]
generator = "none"                   # generated files: script path + pinned library, or "stdlib"

[[file]]                             # Commons example (manifest records uploader, revision and template)
name = "wild/jpeg/commons/CMYK_closeup.jpg"
class = "wild"
kind = "wild"
status = "accepted"
sha256 = "<64 hex, at commit>"
sha256_upstream = "<64 hex, at commit>"
bytes = 2081826
modified = true                      # privacy steps may remove metadata; pixels unchanged
origin = "https://commons.wikimedia.org/wiki/File:CMYK_closeup.jpg"
source_url = "https://commons.wikimedia.org/wiki/File:CMYK_closeup.jpg"
author = "Psiĥedelisto"              # uploader, from the file's imageinfo
upload_timestamp = "2018-02-24T09:51:27Z"
page_revid = 844026498               # file-page revision read 2026-12-05 (2024-01-22)
fetched = "2026-12-05"
licence = "CC0 1.0 Universal"
licence_template = "{{self|cc-zero}}"          # wikitext as read on the page
licence_file = "wild/licenses/cc0-1.0.txt"
evidence = "E1"
features = ["jpeg", "cmyk", "adobe-app14"]
synthetic = false
personal_data = false
decoded_by = "Pillow 13.0.0 (phase-2 decode check)"
privacy_removed = []                 # filled by the dump in phase 2
metadata_allowlist = []
generator = "none"
```

Rules: `status = "accepted"` needs `sha256`, `source_url`, `author`, `licence_file` and a passing decode check and privacy dump. `provisional` is counted but not committed until the source is read at commit. `pending` and `rejected` entries carry no bytes. No entry, no commit.

## 7. Privacy stripping and metadata allow-lists
`personal_data = true` when a file contains or may contain a person's name, an email address, GPS coordinates, the serial number of a device owned by a person, a MakerNote from a real camera, or an identifiable person's image. Every planned file must end at `false`.
1. **Dump** every third-party file before commit: PNG `tEXt`, `zTXt`, `iTXt`, `eXIf`, `iCCP`, `cICP`, `tIME`; JPEG APP1 (EXIF, XMP), APP13 (IPTC), COM and APPn; ICC `desc`, `cprt`, `dmnd`, `dmdd`; BMP and TIFF tag strings.
2. **Strip** what the dump flags and is not on the allow-list: PNG drops text chunks and `eXIf`; JPEG drops APP1, APP13, COM and APPn except APP0 (JFIF), APP2 (ICC), APP14 (Adobe). Byte-copying keeps pixels identical.
3. **Allow-list, do not strip,** where the metadata is the test content: PngSuite `ct*` text chunks (English, Finnish, Greek, Hindi, Japanese, compressed) and `cm*` `tIME` chunks are kept and listed in `metadata_allowlist` with the reason. The text chunks are expected to be the licensor's own published credit lines (the suite author's name and test strings); the chunk dump at commit confirms or refutes this. `personal_data = false` is set only after the dump shows nothing beyond that. Stripping them would remove the feature under test.
4. **Re-dump** the stripped file. Anything flagged and not allow-listed means the file is rejected.
5. **Record** `privacy_removed` as structured `{chunk, bytes}` entries. **Never store removed values** (no GPS, names or serials) in the repository.
6. **Synthetic fixtures** (`gen/synthetic.py`) carry deliberately fake GPS, a fake serial, a zeroed MakerNote and "SYNTHETIC: test value" comments, so the strip step can be tested. `synthetic = true`, `personal_data = false`.
7. **Identifiable people:** a file that shows a person is rejected, not stripped.

## 8. Wild files are valid and benign; package exclusion
- **Valid and benign.** Wild files are valid, inert and benign: no exploit, no crash trigger, no malware, no content that contacts the network. Anything corrupt (PngSuite `x*`, libpng `crashers/`, image-gif `crashtest/` and `stall/`, image-png `x_*` and `truncated/`) or crash-class goes to the corpus (#58), never wild.
- **Decode check.** Phase 2 decodes every wild file with the `decoded_by` decoder and requires a clean decode; failures move to the corpus or are rejected.
- **Not read by the CVE gate.** `make cve` reads only `corpus/`. Wild files are never read by the CVE gate, and wild files do not carry `class = "generated"` or corpus reproducer markers.
- **Distinguishable from reproducers.** `class = "wild"` in the manifest; generated files `class = "generated"`; corpus reproducers have their own `cve.toml` and never appear in either manifest. **`tools/manifest_check.py` (task #81)** checks the manifest against the tree. Scope: LFS media files only (images, profiles and other binaries under `tests/inputs/`). `README.md`, `NOTICE.md`, `licenses/*.txt`, `gen/*.py` and `*.toml` need no entry. Checks: every LFS media file has an entry with a matching `sha256`; every file has exactly one entry in exactly one manifest; each manifest sits at `valid/<format>/provenance.toml` or `wild/<format>/provenance.toml`, and each entry's `name` lies under that format directory; no entry points at a missing file; `class = "wild"` only under `tests/inputs/wild/`; `class = "generated"` never under `wild/`; `modified = false` implies `sha256 == sha256_upstream`.
- **Package exclusion.** Nothing under `tests/inputs/wild/` enters a published wheel, npm package or crate. Configuration when the packages exist: Rust crates `exclude = ["tests/inputs/**"]`; Python sdist and wheel excludes for `tests/inputs/**` in `pyproject.toml`; npm `files` allowlist in `package.json`, never a denylist.
- **Proof (phase 2 gate).** `cargo package --list` shows no path under `tests/inputs/`; `uv build` and a wheel content listing show none; `npm pack --dry-run` shows none. Run in CI; it is not a source-grep guard. No packages exist yet, so the gate is required but not yet implemented.

## 9. Open questions and unresolved items
Resolved by owner decisions: **Q1** (generator library, section 3), **Q3** (GIF acknowledgement), **Q5** (two manifests; superseded by one `provenance.toml` per format directory, section 6), **Q6** (Commons files accepted with privacy steps), **Q7** (per-item decisions, section 4).
Still open:
1. **Q2, huge-but-valid dimensions.** Pillow stops at 65500 per side. JPEG and GIF store 16-bit sides; BMP and TIFF store 32-bit sides. Recommend 65500 for JPEG, GIF, BMP, TIFF and 65535 for PNG (stdlib). Confirm.
2. **Q8, the huge-but-valid expectation.** The 16384x16384 grey PNG decompresses to 256 MiB, and 1 GiB as RGBA8 (about 913:1). Phase 2 must state the expected typed result per policy.
3. **Q9, synthetic-metadata fixtures.** Add 2 to 4 `synthetic = true` files to the generated plan? Not added: it changes the 138 total, the size table and the INDEX row.
4. **Q10, PngSuite `exif` file.** The notice years (1996, 2011) and the page's 2017 reference conflict. Keep or drop? Currently dropped.
Unresolved items (evidence still to read at commit time):
- **U1** libpng `contrib/testpngs` top level: per-file owner check (the contrib notice says some files have other owners).
- **U2** image-png `tests/bugfixes`: user-submitted files, per-file review (not counted).
- **U3** image crate `jpg/progressive` (3) and `jpg/iptc.jpg`, `exif-xmp-metadata.jpg` (2): provenance and privacy steps.
- **U4** zune-jpeg test images: not surveyed (GitHub rate limit in this pass).
- **U5** image-gif `tests/samples` (13) and `regression` (3): no per-file provenance.
- **U6** image crate `bmp/images` (66): suite provenance.
- **U7** image crate `tiff/testsuite` (13 excluding mandrill): provenance.
- **U8** animated sets (image crate `png/apng` 8, `gif/anim` 9; Commons animated): per-file licences not read.
- **U9** PngSuite: exact file count and sizes; the archive link is not retrievable, so the 153 is an estimate.
- **U10** per-file author for E2 entries beyond image-webp: read from git history at commit.
- **U12** `sRGB2014.icc` and `sRGB_IEC61966-2-1_black_scaled.icc`: file bytes not fetched; sha256 and size at commit.
- Resolved in this pass: **U11** (Compact-ICC `license` fetched: CC0 1.0 Universal).

## Unverified / Open
- Interlaced GIF, per-frame GIF disposal, 16-bit grey and CMYK TIFF, multi-page TIFF with mixed sizes, WebP sub-rectangle frames, and Display P3 / Adobe RGB byte-level correctness: planned, not yet produced.
- The `UserComment` `UNICODE` charset is written by Pillow and read back; the EXIF 3.x text (CIPA DC-008, linked from ExifTool) was not read.
- XPTitle UTF-16LE: convention, not checked against a Microsoft page here.
- Decode behaviour of the generated and wild files in OpenCDR guests: not tested (no cargo in this phase).

## Sources
- Pillow on PyPI, `https://pypi.org/project/pillow/` (read 2026-12-05): 13.0.0, `MIT-CMU`; Pillow `https://github.com/python-pillow/Pillow` `Tests/icc/LICENSE.txt` (raw, read 2026-12-05).
- ExifTool EXIF table `https://exiftool.org/TagNames/EXIF.html`; W3C PNG 3rd edition `https://www.w3.org/TR/2025/REC-png-3-20250624/`; GIF89a `https://www.w3.org/Graphics/GIF/spec-gif89a.txt`; WebP RIFF `https://developers.google.com/speed/webp/docs/riff_container`.
- libjpeg-turbo `src/jdmarker.c` (raw); `testimages/LICENSE.txt` (raw) and the listing `https://api.github.com/repos/libjpeg-turbo/libjpeg-turbo/contents/testimages` (sizes).
- Microsoft BITMAPINFOHEADER `https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapinfoheader`.
- PngSuite index `http://www.schaik.com/pngsuite/` (chunks page read: `ct*`, `cm*`, `exif`) and licence `http://www.schaik.com/pngsuite/PngSuite.LICENSE`.
- libpng LICENSE.md `https://raw.githubusercontent.com/pnggroup/libpng/libpng18/LICENSE.md`; `contrib/testpngs` top-level listing and sizes from a metadata-only clone of `https://github.com/pnggroup/libpng` (sparse checkout of that directory, scratch).
- image-png `https://raw.githubusercontent.com/image-rs/image-png/master/LICENSE-APACHE`; image-webp `tests/CREDITS.md`, first-add commits and the repository LICENSE files (metadata-only clone with history, scratch).
- Compact-ICC `https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/license` (CC0 1.0 Universal, read 2026-12-05) and `https://github.com/saucecontrol/Compact-ICC-Profiles` (repository page).
- Wikimedia Commons file metadata via the API: `https://commons.wikimedia.org/w/api.php?action=query&titles=File:CMYK_closeup.jpg|File:CMYK_under_a_microscope.jpg|File:Garibal_16.png&prop=imageinfo|revisions` (read 2026-12-05); file pages `https://commons.wikimedia.org/wiki/File:<name>`.
- color.org `https://www.color.org/srgbprofiles.xalter` and `https://www.color.org/profiles.xalter` (read 2026-12-05).
- NASA `https://www.nasa.gov/multimedia/guidelines/index.html`; NOAA `https://noaa.gov/office-education/outreach-communication/faq` (read 2026-12-05).
- libwebp `https://github.com/webmproject/libwebp/blob/main/COPYING`; giflib, libtiff, ImageMagick, exiftool and Kodak sources as cited in section 4.
- Repository: `CONTRIBUTING.md`, `corpus/README.md`, `tests/inputs/README.md`, `.gitattributes` (read 2026-12-05).

## Result of the commit phase (wild set, #57, final)

Committed: **286 wild files** (the plan said 281), 4,979,775 bytes in total (largest 2.08 MB). Together with the 138
generated files, the inputs are 424 files and 7,206,174 bytes. Decode rejects: none. Every committed file decodes with
Pillow 13.0.0 (ICC files also parse with LittleCMS). Every stripped file decodes to the same pixels as its upstream
file, frame by frame. The licence test is the allow-list in CONTRIBUTING.md and `tools/manifest_rules.py`, which now
includes two named grants (owner decision #80): `PngSuite Licence` and `ICC no-change grant`.

| Family | Planned | Committed | Not committed, and why |
|---|---|---|---|
| PNG, PngSuite (`PngSuite-2017jul19.zip`, grant `PngSuite Licence`) | 153 (estimate) | 161 | The archive has 176 PNG files (116,911 bytes). Not committed: 14 `x*` files (corrupt; corpus, #58) and `exif2c08.png` (dropped, Q10). No decode failures. |
| PNG, libpng `contrib/testpngs` top level | 106 | 104 | 2 rejected: `ch1n3p04.png`, `ch2n3p08.png` (Yuki Sekiguchi, 2025). No licence statement covers them, and the contrib notice says some contrib files have other owners. |
| PNG, image-png `basic_f20.png` (APNG) | 1 | 1 | |
| PNG, Commons `Garibal_16.png` | 1 | 1 | |
| JPEG, Commons CMYK (2) | 2 | 2 | |
| ICC, Compact-ICC (CC0) | 6 | 6 | |
| ICC, libjpeg-turbo `test1.icc`, `test3.icc` (MIT) | 2 | 2 | |
| ICC, `sRGB_v4_ICC_preference.icc` (`ICC no-change grant`) | 1 | 1 | Pillow's copy, unchanged. The color.org URLs tried returned 404, so the bytes are not checked against color.org. |
| ICC, Pillow `sRGB_IEC61966-2-1_black_scaled.icc` (`ICC no-change grant`, E1*) | 1 | 1 | Pillow's copy, unchanged. Its grant is quoted in Pillow's `Tests/icc/LICENSE.txt`. |
| ICC, color.org `sRGB2014.icc` (E1*) | 1 | 0 | The color.org pages read name no grant for this file. The profile-library terms are general and do not name it. An earlier "fetched" copy was an HTML error page, so it was never a profile. The hash recorded earlier is withdrawn. |
| WebP, image-webp animated and palette (E2) | 7 | 7 | |
| **Total** | **281** | **286** | 2 rejected, 1 not committed for licence reasons, 14 corrupt and 1 `exif` PngSuite file held back. Net: +8 PngSuite, -2 libpng, -1 sRGB2014. |

Metadata (byte copy only; removed chunks recorded as `{chunk, bytes}`, no values stored):
- libpng and `basic_f20.png`: 105 `tEXt` and 104 `iTXt` chunks removed. 105 files are modified (`modified = true`).
- PngSuite: nothing removed. Text chunks in 7 `ct*` files and `tIME` in 3 `cm*` files are kept and listed in
  `metadata_allowlist` with a reason. The dump showed only the suite's credit lines (Title, Author, Copyright,
  Description, Software, Disclaimer) and three fixed test dates. The `Author` line carries the suite author's published
  contact address, which is a credit line and is kept as published.
- No JPEG APP1, APP13 or COM segments, no EXIF or XMP in the WebP files, and no personal data in the ICC profile text.

Evidence levels: PngSuite E1 (explicit grant naming the images, author named); Commons, Compact-ICC and libjpeg-turbo
E1; `sRGB_v4` and `black_scaled` E1* (grant read; bytes from Pillow's copy); libpng and image-webp E2 (licence from the
repository; author from the commit that added each file).
