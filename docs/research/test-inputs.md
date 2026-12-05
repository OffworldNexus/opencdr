# Licence-clean valid image inputs for M1 (phase 1 plan)
- Node: #57 (phase 1 of epic #54)   - Author: researcher   - Date: 2026-12-05
- Scope: every M1 image format and feature. Camera RAW is out of M1 (owner, #66): no RAW candidate, no RAW licence check, no RAW stand-in, no 128 MiB sizing. Limits: 5 MiB per file, non-RAW total <= 200 MiB.
- No file bytes are committed in phase 1. Phase 2 (implementer) commits them through Git LFS.

## TL;DR
- **Plan: 138 generated files across 10 format targets** (every target >= 10 files), plus 23 third-party files where a generator cannot give real-world variety (section 2). The plan is not final until the CONDITIONAL items below are decided.
- **Generators:** stdlib first (`zlib`, `struct`) for PNG, GIF, BMP, TIFF, APNG and animated GIF. **Pillow 13.0.0** (PyPI, licence `MIT-CMU`) only where the stdlib cannot write the format: JPEG (CMYK, progressive, subsampling) and WebP (still and animated). Measured gaps in Pillow are listed in section 1.
- **Generator library (RESOLVED):** generators are stdlib first; a library (Pillow 13.0.0 etc.) is allowed where the stdlib cannot write the format, pinned exactly in the PEP 723 header. `CONTRIBUTING.md`, `corpus/README.md` and `tests/inputs/README.md` say so. The committed bytes plus sha256 remain the source of truth.
- **ICC:** Pillow's `ImageCms.createProfile` builds only `sRGB` and `LAB`, so it cannot make Display P3 or Adobe RGB. Use the Compact-ICC profiles for all three (CONDITIONAL, Q7). Rejected: the color.org sRGB v4 file (its "file is not changed" condition is an ND-style restriction) and the Apple/ICC Display P3 and Adobe's own Adobe RGB files.
- **Licence, by group (no group is plainly clean except the BSD and MIT items):**
  - Generated files: Apache-2.0 (repo). Plain.
  - Plain permissive with licence text: `shira_bird8.bmp` (BSD-3 "other images" grant); `test1.icc` and `test3.icc` (MIT, Little CMS, Copyright 2023 Marti Maria Saguer).
  - **CONDITIONAL (owner Q6/Q7):** PngSuite (custom grant, not on the owner's list); `monkey12.jpg` and `monkey16.png` (they embed sRGB2014, whose custom grant has an identification condition); Compact-ICC profiles (CC0 declared by the author; Adobe-compatible ones built from published chromaticities); the three Commons CC0 files (uploader-declared CC0).
  - Not used: NASA and NOAA (CONDITIONAL, none selected); color.org sRGB2014 (CONDITIONAL, same grant as monkey12).
- **Size:** about 6.7 MB worst case for generated files and about 6.1 MB for third-party files; far below the 200 MiB cap (section 5).

## Developer Experience Implications
- The DX goal is "any file in, something that fits your constraints out". The test set must show that goal for every format, so each format target has a valid file for every feature a developer will hit: bit depth, colour type, interlace, orientation, ICC, metadata, animation.
- Huge-but-valid files set a DX default. `huge_solid_16384x16384.png` is 293,992 bytes on disk. Its colour type is 0 (grey, 8-bit), so the decompressed image data is 268,451,840 bytes (256 MiB). Expanded to RGBA8, the same image is 16384 x 16384 x 4 = 1 GiB. It is bomb-shaped (about 913:1 from file to decompressed data). A developer should not have to know the decoder's internals: the policy's dimension and memory limits must reject or stream it with a typed, explained result. The file exists to test that.
- Metadata fixtures in generated files carry only synthetic strings (`テスト`, `🙂`, ASCII test labels). For third-party files, the claim is established by a metadata dump before commit (section 4), not assumed.

## 1. What the generators can produce (probes, Pillow 13.0.0 and stdlib)
Probe scripts (`pillow-probe.py`, `pillow-probe2.py`, `stdlib-png-probe.py`, `icc-scan.py`) live in the session scratch directory and are not committed. Every "measured" number in this section is unreproduced until phase 2 commits the generators and probes. Nothing was written into the worktree.

Pillow 13.0.0 **can** save (verified by reading the file back or by bytes):
- CMYK JPEG (mode `CMYK`, Adobe APP14 marker present); baseline `SOF0` and progressive `SOF2` JPEG.
- PNG grey, grey+alpha, RGBA, palette at bit depths 1/2/4/8 (`bits=`, IHDR depth verified); `I;16` grey PNG (16-bit).
- APNG 8-bit with `acTL`/`fcTL`, and per-frame `disposal=[0,1,2]` and `blend=[0,1,0]` lists (3 frames).
- Animated WebP lossy (`ANIM`, `ANMF`, `VP8 `) and lossless (`VP8L`) with 2 frames; still WebP lossy with `ALPH`.
- Animated GIF, 2 frames, basic options.
- Multi-page TIFF (3 pages); TIFF `raw`, `packbits`, `tiff_lzw`, `tiff_deflate`; CMYK TIFF.
- BMP at 1, 8, 24 and 32 bits per pixel.
- EXIF orientation tag 274 written and read back as 6 in JPEG, PNG, TIFF and WebP.
- UTF-16LE strings in XPTitle (0x9C9B) and UserComment (0x9286, `UNICODE\0` prefix) round-trip in JPEG.
- ICC embed and read-back for `ImageCms.createProfile("sRGB")` (588 bytes) and `"LAB"` (572 bytes) in PNG.

Pillow 13.0.0 **cannot** (measured):
- Interlaced PNG: the `interlace=True` keyword is ignored; the IHDR interlace byte stays 0. Our stdlib Adam7 writer was checked: Pillow reads it back pixel-for-pixel (17x9 RGB, interlace byte 1).
- 16-bit RGB or RGBA PNG: `RGB;16B` raises `ValueError: unrecognized image mode`. Our stdlib writer produces 16-bit RGB (depth 16, colour type 2) that Pillow reads as `RGB`.
- Interlaced GIF: the `interlace=True` keyword is ignored (interlace flag stays 0).
- Per-frame GIF disposal list: `disposal=[0,1,2]` raises `TypeError` in the GIF writer.
- Side length above 65500: `Maximum supported image dimension is 65500 pixels`. Pillow's cap, not the format's, is the limit here (section 7, Q2).
- Display P3 and Adobe RGB profiles: `ImageCms` public names are `createProfile`, `profileToProfile`, `buildTransform...` and the `getProfile*` readers; no RGB-primaries builder.
- Pillow refuses to open images above 178,956,970 pixels (`DecompressionBombError`). Tests that open the 16384 x 16384 file need `Image.MAX_IMAGE_PIXELS` handled explicitly, or should check the stream with `zlib` only.

Stdlib-only writer checks (probe):
- Adam7 RGB8 17x9: pixels equal on Pillow readback; interlace byte 1.
- RGB16 16x8: Pillow mode `RGB`, IHDR depth 16, colour type 2.
- Solid grey 16384 x 16384 PNG (colour type 0): 293,992 bytes; decompressed IDAT length verified as h x (w + 1) = 268,451,840 bytes, without opening it in Pillow.
- Solid grey 65535 x 2 PNG: 209 bytes; stream length verified.
- Pillow huge-side limits: JPEG 65500 x 8 = 17,005 bytes; GIF 65500 x 4 = 918 bytes; WebP 16383 x 2 lossy = 544 bytes, lossless = 44 bytes; BMP 65500 x 2 at 24 bits = 393,054 bytes; TIFF 65500 x 2 LZW = 986 bytes.

Format facts used by the plan (read 2026-12-05):
- GIF89a, section 20 (Image Descriptor): interlace is bit 0x40 of the packed field; section 23: disposal method 0 to 3 per frame; logical screen width and height are 16-bit unsigned fields; section 3: the licence clause (open question Q3). Source: https://www.w3.org/Graphics/GIF/spec-gif89a.txt
- JPEG: libjpeg-turbo `src/jdmarker.c` `get_sof` reads image height and width with `INPUT_2BYTES`, so both are 16-bit fields. Source: https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/main/src/jdmarker.c
- BMP, Microsoft "BITMAPINFOHEADER": `biWidth` and `biHeight` are `LONG` (32-bit). Source: https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapinfoheader . Microsoft "Bitmap Header Types" (dated 2018-05-31, updated 2025-03-11): 1, 4 and 8 bpp need a colour table; `BI_BITFIELDS` masks follow the header; RLE bitmaps cannot be top-down. Source: https://learn.microsoft.com/en-us/windows/win32/gdi/bitmap-header-types
- TIFF: ExifTool's EXIF table lists ImageWidth and ImageHeight as `int32u`, so both are 32-bit. Source: https://exiftool.org/TagNames/EXIF.html
- WebP container: `VP8X` flags for ICC (I), alpha (L), EXIF (E), animation (A); `ICCP`, `ANIM`, `ANMF`, `ALPH`, `EXIF` chunks; `ANMF` frame offsets are stored as value times 2. Source: https://developers.google.com/speed/webp/docs/riff_container
- PNG 3rd edition (W3C Recommendation, 2025-06-24): bit depths 1 to 16 (Abstract), Adam7 pass extraction (section 8), APNG (section 4.9, sequence numbers 4.9.2), `eXIf` chunk (11.3.4.5), `iCCP` (11.3.2.3). Source: https://www.w3.org/TR/2025/REC-png-3-20250624/
- EXIF tags (ExifTool EXIF table): Orientation 0x0112 values 1 to 8 (1 normal, 2 mirror horizontal, 3 rotate 180, 4 mirror vertical, 5 mirror horizontal and rotate 270 CW, 6 rotate 90 CW, 7 mirror horizontal and rotate 90 CW, 8 rotate 270 CW); UserComment 0x9286 type undefined; XPTitle 0x9C9B and XPComment 0x9C9C type int8u, used by Windows Explorer. The UTF-16LE encoding of the XP tags is the Windows convention, not checked against a Microsoft page in this pass.

## 2. Summary by family (plan)
Feature counts per format target. Every feature in the brief maps to at least one planned file.

| Format target | Planned files | Features (count per feature) | Source type | Library / pin or source, licence | Decision |
|---|---|---|---|---|---|
| PNG | 31 | grey 1/2/4/8/16-bit (5); palette 1/2/4/8-bit (4); grey+alpha 8/16 (2); RGB 8/16 (2); RGBA 8/16 (2); tRNS grey and palette (2); Adam7 interlaced RGB8, palette4, RGBA16 (3); odd sizes 1x1, 1x17, 17x1, 13x7 (4); ICC sRGB, Display P3, Adobe RGB (3); eXIf with orientation and Unicode strings (2); huge-but-valid 16384x16384 grey solid and 65535x2 (2) | generator | stdlib writer (`zlib`, `struct`) for Adam7, 16-bit and huge files; Pillow 13.0.0 for `L`, `LA`, `RGBA`, `P` | ACCEPT (generated) |
| JPEG | 22 | baseline 4:2:0 and 4:4:4 (2); grey (1); progressive 4:2:0 and grey (2); CMYK baseline and progressive with APP14 (2); EXIF orientation 1 to 8 (8); ICC sRGB, Display P3, Adobe RGB (3); odd sizes 1x1 and 17x9 (2); Unicode EXIF (1); huge-but-valid 65500x8 (1) | generator | Pillow 13.0.0 (`subsampling`, `progressive`, CMYK, `exif`, `icc_profile`); interlaced JPEG is progressive | ACCEPT (generated; Pillow, pinned) |
| GIF | 10 | palette 2, 16 and 256 colours (3); transparency (1); interlaced (1); local colour table (1); odd sizes 1x1 and 13x7 (2); grey (1); huge-but-valid 65500x4 (1) | generator | stdlib writer with an LZW encoder (interlace bit 0x40, GIF89a section 20); Pillow cannot interlace | ACCEPT (generated, stdlib) |
| WebP (still) | 13 | lossy RGB (1); lossy with alpha (1); lossless RGB and RGBA (2); lossy quality 20 and 95 (2); odd sizes 1x1 and 17x9 (2); ICC sRGB, Display P3, Adobe RGB (3); EXIF orientation 6 and Unicode EXIF (1); huge-but-valid 16383x2 (1) | generator | Pillow 13.0.0 (bundled libwebp; `VP8 `, `VP8L`, `ALPH` verified); RIFF container checked against the spec | ACCEPT (generated, Pillow, pinned) |
| BMP | 11 | palette 1, 4 and 8 bpp (3); 16-bit RGB555 and `BI_BITFIELDS` 565 (2); 24 bpp (1); 32 bpp BGRA (1); top-down (1); RLE8 and RLE4 (2); 1x1 (1) | generator | stdlib writer per Microsoft header rules; Pillow writes only 1, 8, 24, 32 bpp, no RLE | ACCEPT (generated, stdlib) |
| TIFF (baseline) | 11 | raw, PackBits, LZW, Deflate (4); grey 8-bit (1); RGB 8-bit (1); palette (1); grey 16-bit (1); CMYK (1); orientation 6 (1); ICC sRGB (1) | generator | stdlib writer `gen/tiff.py` (`zlib` for Deflate; PackBits and LZW by hand; IFD written directly). Pillow is a read-back check only, not a generator | ACCEPT (generated, stdlib) |
| APNG | 10 | 2, 5 and 8 frames (3); disposal 0/1/2 (1); blend 0/1 (1); default image included and not included (2); odd canvas 13x7 (1); 16-bit RGBA (1, stdlib); 1x1 canvas (1) | generator | Pillow 13.0.0 for 8-bit (`acTL`, `fcTL`, disposal and blend verified); stdlib for 16-bit | ACCEPT (generated) |
| GIF (animated) | 10 | 2 and 8 frames (2); per-frame disposal (2 files); transparency (1); local colour table per frame (1); interlaced frames (1); loop count 0 and 3 (2); single frame (1) | generator | stdlib writer (per-frame disposal is not possible in Pillow 13.0.0, section 1) | ACCEPT (generated, stdlib) |
| WebP (animated) | 10 | lossy 2, 5 and 16 frames (3); lossless 2 frames (1); lossy with alpha (1); sub-rectangle frames (2); odd canvas 17x9 (1); single frame (1); EXIF in an animated file (1) | generator | Pillow 13.0.0 (`ANIM`, `ANMF`, `VP8 `, `VP8L` verified); per-frame blend and dispose flags are chosen by the encoder, not forced | ACCEPT (generated, Pillow, pinned) |
| TIFF (multi-page) | 10 | 2, 3 and 8 pages (3); mixed page sizes (1); LZW and Deflate (2); 16-bit grey pages (1); CMYK pages (1); 1-bit page (1); ICC on a page (1) | generator | stdlib writer `gen/tiff.py` (IFD chain written directly) | ACCEPT (generated, stdlib) |
| Third-party (23 committed) | 23 | PngSuite, about 12 valid files: interlaced, odd sizes, palette, transparency, gamma, filters, zlib levels (CONDITIONAL, Q7); `shira_bird8.bmp` (BSD-3); `test1.icc`, `test3.icc` (MIT); `monkey12.jpg`, `monkey16.png` (JPEG and 16-bit PNG; CONDITIONAL, embedded sRGB2014, Q7); Commons CC0 CMYK JPEG x2 and grey PNG (CONDITIONAL, Q6); Compact-ICC sRGB, Display P3, Adobe RGB-compatible profiles (CONDITIONAL, Q7) | CC0/PD or permissive with licence text, or CONDITIONAL | See the source tables below | CONDITIONAL, except the plain BSD and MIT items |

Totals: 138 generated files in 10 targets (31 + 22 + 10 + 13 + 11 + 11 + 10 + 10 + 10 + 10). Third-party: 23 candidates committed in phase 2; the three `vgl_*` images are not among them (section 4).

### Source review: third-party images (read 2026-12-05)
| Source (URL) | Licence, quoted | Verdict |
|---|---|---|
| PngSuite, Willem van Schaik (`http://www.schaik.com/pngsuite/PngSuite.LICENSE`) | "Permission to use, copy, modify and distribute these images for any purpose and without fee is hereby granted." and "(c) Willem van Schaik, 1996, 2011" | CONDITIONAL (Q7): a custom grant with no SPDX id, not on the owner's list. Commit the text beside the files. Valid families only; the `x*` corrupt set belongs to the corpus (`cve-corpus`). Size per file not measured (assumed <= 0.1 MB). |
| libjpeg-turbo `testimages/LICENSE.txt` (`https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/main/testimages/LICENSE.txt`, read 2026-12-05) | Three clauses, all committed beside the files as one text: (1) "test1.icc and test3.icc are from Little CMS ... Copyright (c) 2023 Marti Maria Saguer" under the MIT permission text; (2) "sRGB2014.icc, which is embedded in monkey12.jpg, monkey16.png, and vgl_5674_0098.png ... may be copied, distributed, embedded, made, used, and sold without restriction. Altered versions of this profile shall have the original identification and copyright information removed"; (3) "testorig* and testimg* ... IJG License"; "Other images are provided under the terms of the Modified (3-clause) BSD License." | See the rows below. |
| libjpeg-turbo `shira_bird8.bmp` (BSD "other images", 82,998 B) | BSD-3 grant above | ACCEPT with the licence text (plain). |
| libjpeg-turbo `test1.icc` (557,536 B) and `test3.icc` (28,484 B) | Little CMS MIT, Copyright 2023 Marti Maria Saguer (fact, from LICENSE.txt). Both profiles describe themselves as "Test profile, not suitable for real use" (byte scan). | ACCEPT with the MIT notice (plain). |
| libjpeg-turbo `monkey12.jpg` (32,831 B) and `monkey16.png` (194,438 B) | BSD "other images" grant, but both embed sRGB2014, whose grant carries an identification condition (above). Byte scan: monkey12.jpg is extended-sequential JPEG (SOF1), 149 x 227, 3 components, with embedded sRGB2014. monkey16.png is 149 x 227, 16-bit RGB, with embedded sRGB2014 and three `tEXt` date chunks (`date:create`, `date:modify`, `date:timestamp`). | CONDITIONAL (Q7). Phase 2 strips or keeps the date `tEXt` chunks after the metadata dump (section 4), and records the choice in `origin`. |
| libjpeg-turbo `vgl_5674_0098.png`, `vgl_6434_0018a.bmp`, `vgl_6548_0026a.bmp` (96,714 B together) | BSD "other images" grant; the PNG embeds sRGB2014. Byte scan: no EXIF, XMP or text chunks; 120x96 8-bit RGB PNG; 119x96 and 128x95 24-bpp BMP. | DROPPED. Their pixel content and upstream origin are not documented, so a metadata dump cannot show that no identifiable person appears in the image. The owner glance that would settle it is a person opening the files, which the policy forbids for inert fixtures in any case. The generated set already covers 24-bpp BMP and 8-bit RGB PNG. |
| libjpeg-turbo `testorig.*`, `testimg*` | "IJG License" | REJECT: IJG is not on the owner's list. |
| libjpeg-turbo `sRGB2014.icc` (standalone, color.org `profiles.xalter`) | "may be copied, distributed, embedded, made, used, and sold without restriction ... Altered versions ... shall have the original identification and copyright information removed" (color.org, read 2026-12-05) | CONDITIONAL, not used: a custom grant with an identification condition. |
| color.org `sRGB_v4_ICC_preference.icc` (`https://www.color.org/srgbprofiles.xalter`) | "permission to use, copy and distribute this file for any purpose is hereby granted without fee, provided that the file is not changed including the ICC copyright notice tag" (read 2026-12-05) | REJECT: "the file is not changed" is an ND-style condition. Compact-ICC is primary anyway. |
| libwebp `examples/test.webp` | repo COPYING (BSD-3); no per-image licence or origin | NOT USED: origin undocumented; generated inputs cover WebP. |
| giflib `pic/` (8 GIFs) | repo COPYING "= MIT LICENSE"; per-image origin unknown; mirror listing not retrievable | NOT USED: per-image licence unclear. |
| libtiff `test/images/` (~45 files) | no licence sentence in `test/images/README.txt`; root LICENSE.md "without fee" grant | REJECT: unclear per-file licence; one file may come from GDAL test data (unverified). |
| ImageMagick `tests/` | ImageMagick License, "freely download and use ... for ... commercial purposes" | REJECT: not on the owner's list; no per-image provenance. |
| Kodak Lossless True Colour suite (`http://r0k.us/graphics/kodak/`) | second-hand "released ... for unrestricted usage" | REJECT: no licence text from Kodak. |
| NASA Images and Media Usage Guidelines (`https://www.nasa.gov/multimedia/guidelines/index.html`, read 2026-12-05) | "NASA content ... generally are not subject to copyright in the United States." Third-party images: "Those wishing to use copyright protected material of third parties must contact the copyright holder directly." Identifiable persons: "using the media for commercial purposes may infringe that person's right of privacy or publicity". | CONDITIONAL, none selected: per item only, and never a blanket source. |
| NOAA Education and Outreach FAQ (`https://noaa.gov/office-education/outreach-communication/faq`, read 2026-12-05) | "Nearly all of NOAA content, including images, videos, data products, educational materials, and more, is in the public domain" and "Not all content on a NOAA website is NOAA-sourced ... If the source does not list NOAA or a NOAA program, you will need to reach out to the source for permission." Credit is requested. | CONDITIONAL, none selected: public domain only where NOAA is the source, with a credit. |
| Openverse API (`https://api.openverse.org/v1/images/?license=cc0&q=test&page_size=3`) | licence field `cc0` on each result | Not a source: the licence filter works, `filetype=gif` did not filter, and each item still needs its source page checked. |
| Wikimedia Commons, `https://commons.wikimedia.org/wiki/Commons:Licensing` | accepts CC BY-SA too | Policy only: filter each file (table below). |

Commons candidates (Commons API, read 2026-12-05):
| File | Size | Licence on page | Verdict |
|---|---|---|---|
| `CMYK_closeup.jpg` (1600x1200, no person) | 2,081,826 B | `{{self\|cc-zero}}`, own work | CONDITIONAL (Q6): uploader declaration only; colour space not verified; EXIF to check for GPS and serial |
| `CMYK_under_a_microscope.jpg` (1600x1200) | 1,854,295 B | CC0 (extmetadata), own work | CONDITIONAL (Q6): same checks |
| `Garibal_16.png` (359x660, grey category, drawing) | 89,148 B | `{{self\|Cc-zero}}`, own work | CONDITIONAL (Q6): a grey candidate; pixel mode not verified |
| `Human_karyotype_with_bands_and_sub-bands.png` (9684x16008) | 10,040,714 B | `{{cc-zero}}` | REJECT: over the 5 MiB per-file limit |
| `TRAPPIST-1e_Const_CMYK_Print.png` (5440x7840) | 11,558,285 B | `{{PD-USGov-NASA}}` | REJECT: over 5 MiB; NASA per-item caveat |
| `Extended_X-Face_Header_Sampling.gif` (96x144, animated) | 16,319 B | cc-zero; self-drawn depiction of the uploader | REJECT: depicts an identifiable person |
| `CMYK-gl.jpg` (1417x1535) | not recorded | `{{self\|PD-self}}`, derivative of `Cmyk.jpg` | REJECT: chain of title unverified |
| Multi-page TIFF, progressive-only JPEG, EXIF-rotated JPEG | n/a | Commons search `filetype:multipage` returned 0 | NOT FOUND: generated instead |

Rejected example for the record: `CMYK_rəngayırması.jpg` is CC BY-SA 4.0 and is rejected under our rule.

### ICC profiles (read 2026-12-05)
| Profile | Source and licence (quoted) | Verdict |
|---|---|---|
| sRGB | Compact-ICC `sRGB-v4.icc` (480 B). The repository page (`https://github.com/saucecontrol/Compact-ICC-Profiles`) says "All profiles in this collection are released to the public domain under the Creative Commons CC0 license" and lists CC0-1.0 as the licence. The raw LICENSE URL returned 404 on `main` and `master`, so the file was not read directly. | CONDITIONAL (Q7): author's CC0 declaration. Primary. |
| sRGB | color.org `sRGB_v4_ICC_preference.icc`: "provided that the file is not changed including the ICC copyright notice tag" | REJECT (ND-style condition). |
| Display P3 | Compact-ICC `DisplayP3Compat-v4.icc` (CC0 declared; the repository explains it uses the sRGB TRC). Prefer this over the Max-Correctness variant (negative Z, which the README says ICC disallows). | CONDITIONAL (Q7). Primary. |
| Display P3 | color.org registry `displayp3`: no licence text; ICC terms forbid distribution "for any public or commercial purpose" | REJECT. |
| Adobe RGB (1998) | Compact-ICC `AdobeCompat-v4.icc`: CC0 declared; "The primary colorants and whitepoint values in these profiles were adapted from the published x,y chromaticity coordinates". Label it "compatible with Adobe RGB (1998)". | CONDITIONAL (Q7). Primary. |
| Adobe RGB (1998) | Adobe's own ICC download: EULA "No other distribution of the Software is allowed; including ... bundled with any application software" | REJECT. |
| LittleCMS (`mm2/Little-CMS`) | MIT, "Permission is hereby granted, free of charge" | ACCEPT as a generator or dependency only. Its `testbed/*.icc` files have no licence: REJECT. |
| Pillow | "open source MIT-CMU License"; wheel ships `LCMS2.txt`; no profiles under `src/PIL` | ACCEPT as test tooling (MIT-CMU is not on the owner's named list; note it). |
| ICC.1:2022 spec | "All rights reserved"; ToS forbids reproduction for commercial purposes | Redistribution REJECT; implementing the format is the owner's call. |

Facts used for a fallback generator (not needed if the Compact-ICC files are accepted): Display P3 primaries R (0.68, 0.32), G (0.265, 0.69), B (0.15, 0.06), white D65 (0.3127, 0.3290), from the ICC registry; Adobe RGB (1998) R (0.64, 0.33), G (0.21, 0.71), B (0.15, 0.06), gamma 2.19921875, from Adobe's PDF (white point not re-checked). Pillow's `ImageCms.createProfile` builds only `sRGB`, `LAB` and `XYZ`; LittleCMS has `cmsCreateRGBProfile` but Pillow does not expose it.

## 3. Generator plan (phase 2, `tests/inputs/gen/`)
Files (one generator per family; each writes its own bytes and records sha256 into the manifest):
- `gen/png.py`: stdlib PNG writer. Chunks: `IHDR`, `PLTE`, `tRNS`, `IDAT` (streamed through `zlib.compressobj`), `IEND`, plus `iCCP`, `eXIf`, `iTXt`. Adam7 pass extraction. Depends on nothing but the standard library.
- `gen/gif.py`: stdlib GIF89a writer with an LZW encoder, the interlace flag, the graphic control extension (per-frame disposal, transparency) and the NETSCAPE loop extension.
- `gen/bmp.py`: stdlib BMP writer (`BITMAPINFOHEADER`, `BI_BITFIELDS`, RLE8 and RLE4 encoders, top-down).
- `gen/tiff.py`: stdlib baseline and multi-page TIFF. `zlib` for Deflate; PackBits and LZW written by hand; 16-bit, CMYK and the IFD chain written directly. No Pillow.
- `gen/apng.py` and `gen/anim_gif.py`: stdlib APNG chunks (`acTL`, `fcTL`, `fdAT`) and animated GIF.
- `gen/jpeg.py` and `gen/webp.py`: Pillow 13.0.0 pinned in PEP 723 (`dependencies = ["pillow==13.0.0"]`), run with `uv run --no-project`. Lossy WebP animation via Pillow `save_all`.
- `gen/huge.py`: the huge-but-valid set (16384x16384 grey PNG, 65535x2 PNG, 65500x8 JPEG, 65500x4 GIF, 16383x2 WebP, 65500x2 TIFF), with `zlib` streaming where Pillow cannot.
- `gen/synthetic.py`: the `synthetic = true` metadata fixtures (section 4).
- `gen/manifest.py`: writes `tests/inputs/provenance.toml` (section 4) from the generated bytes.
- Third-party bytes are committed, not generated: `tests/inputs/icc/` (the Compact-ICC profiles and their licence text), `tests/inputs/licenses/` (libjpeg-turbo `testimages/LICENSE.txt` in full, the PngSuite grant, the Compact-ICC licence). Generated PNG, JPEG and WebP files embed the profiles through the generators.

Rules every generator follows: fixed seed (`random.Random(0)`), no network, no clock (no timestamps in metadata), and synthetic metadata strings only. Phase 2 must show each generator's output decodes with Pillow (or with a reader named in the manifest) and matches its declared features.

## 4. Manifest rules and metadata (phase 2)
Recap of the rules in `CONTRIBUTING.md` ("Test inputs and Git LFS") and `tests/inputs/README.md`, extended for this set:
- One manifest: `tests/inputs/provenance.toml` with one `[[file]]` table per input. Fields: `name` (path under `tests/inputs/`), `sha256`, `bytes`, `origin` (`generated` or the source URL, plus any stripping), `retrieved` (the date the source page was read, or the generation date), `licence` (`Apache-2.0` for generated, else the SPDX identifier or the licence name), `licence_file` (`LICENSE` for generated; else the committed licence text under `tests/inputs/licenses/`), `status` (`plain` or `CONDITIONAL`, with the Q number), `generator` (script path plus pinned library, or `stdlib`), `features` (list from section 2), `synthetic` (true or false), `personal_data` (false for every planned file).
- **`personal_data`** is true when a file contains or may contain: a person's name, an email address, GPS coordinates, the serial number of a device owned by a person, a MakerNote from a real camera, or an image of an identifiable person (face, name tag). Every planned file must be `false`.
- **Generated files:** `personal_data = false` is true by construction. The generators write no such fields.
- **Third-party files:** a metadata dump before commit, not an assumption. The dump lists, for each file: PNG `tEXt`, `zTXt` and `iTXt` keys and values, `eXIf` fields, and `iCCP`/`cICP` names; JPEG APPn and COM segments, EXIF fields, XMP packet, and IPTC (APP13); ICC `desc`, `cprt`, `dmnd`, `dmdd` text. Any match is stripped (recorded in `origin`) or the file is dropped. Stripping a CC0 or permissive file is allowed; the licence text stays committed.
- **`synthetic = true` fixture class** (`gen/synthetic.py`): generated files that carry deliberately fake metadata, so that stripping can be tested: an EXIF GPS block with fixed made-up coordinates, a fake serial number, a MakerNote block of zeros with a clear marker, and comment text that says it is synthetic (`SYNTHETIC: test value`). `personal_data` stays `false`, because the values are not personal data. Their purpose is to check that the metadata stripping works.
- Sha256 is the source of truth. Regeneration is for generator changes only; a Pillow upgrade can change JPEG and WebP bytes, which then needs a new manifest entry, not a silent overwrite.
- Verification: `uv run --no-project tools/lfs_check.py tests/inputs` (existing), plus a phase-2 test that reads each file and checks `sha256` and `bytes` against the manifest. No source-grep guard.
- Every `tests/inputs/**` binary is LFS-tracked by `.gitattributes` (routing by pattern); only the listed text types stay plain git, at most 64 KiB each (Q4).

## 5. Size budget (feeds task #59)
Bytes per pixel measured on a 512x384 noisy synthetic RGB image (Pillow 13.0.0, worst case for compression): PNG 1.67; JPEG q85 0.17; JPEG progressive q85 0.155; WebP lossy q80 0.080; WebP lossless 1.56; TIFF LZW 3.35; BMP 24 bpp 3.00; GIF 256 colours 0.48. Upper bounds below use these values at the planned sizes.

| Target | Files | Planned max size | Upper bound per family (MB, decimal) |
|---|---|---|---|
| PNG | 31 | <= 128x128 (29 files, about 0.8 MB); 2 photo-like 512x512 (0.9 MB); huge 16384x16384 (0.29 MB, measured) | 0.8 + 0.9 + 0.3 = about 2.0 |
| JPEG | 22 | <= 128x128; 2 photo-like 512x512; huge 65500x8 (0.017 MB) | about 0.3 |
| GIF | 10 | <= 128x128; huge 65500x4 (0.001 MB) | about 0.1 |
| WebP (still) | 13 | lossless at 256x256 (0.1 MB); lossy at 512x512 (0.02 MB) | about 0.3 |
| BMP | 11 | <= 128x128 uncompressed | about 0.6 |
| TIFF (baseline) | 11 | <= 128x128 LZW | about 0.6 |
| APNG | 10 | <= 64x64, <= 8 frames (worst case RGBA, 0.13 MB each) | about 1.3 (typical under 0.3) |
| GIF (animated) | 10 | <= 64x64, <= 8 frames (0.48 B/px x 4096 px x 8 frames = 0.016 MB each) | about 0.16 |
| WebP (animated) | 10 | <= 64x64, <= 16 frames | about 0.2 |
| TIFF (multi-page) | 10 | <= 64x64, <= 8 pages (0.11 MB each worst case) | about 1.1 |
| **Generated total** | **138** | | **about 6.7 (worst case)** |
| Third-party | 23 | PngSuite about 12 files, not measured (assumed <= 0.1 MB each, <= 1.2 MB); libjpeg-turbo and test profiles 0.90 MB (measured, GitHub API sizes: monkey12.jpg 32,831 B, monkey16.png 194,438 B, shira_bird8.bmp 82,998 B, test1.icc 557,536 B, test3.icc 28,484 B); Commons CC0 4.03 MB (measured, Commons API sizes); Compact-ICC 3 x 0.00048 MB | about 6.1 (PngSuite part unverified) |

Total budget: generated about 6.7 MB worst case, plus third-party about 6.1 MB, about 12.8 MB in all. Far below the 200 MiB non-RAW limit. Per-file limit 5 MiB holds for every planned file. These are estimates from synthetic probes, not measurements of the final files; phase 2 records the real `bytes` in the manifest.

## 6. Recommendations
1. Adopt the 138-file generated plan (section 2). Start with PNG (stdlib, verified by probe); GIF comes next (stdlib LZW encoder, not yet written), then JPEG and WebP.
2. Generator library, RESOLVED (section 7, Q1): stdlib first; a library (Pillow 13.0.0, `MIT-CMU`, etc.) only where the stdlib cannot write the format, pinned exactly in the PEP 723 header.
3. Use the Compact-ICC profiles for sRGB, Display P3 and Adobe RGB-compatible, committed with their licence text, CONDITIONAL until Q7 is decided. Do not commit the color.org sRGB v4 file (its "not changed" condition) or the Apple/ICC Display P3 file or Adobe's own Adobe RGB file.
4. Keep every test input LFS-tracked. `.gitattributes` and `CONTRIBUTING.md` now say so (the #56 pass), with text as the only plain-git exception.
5. Phase 2 probes the unverified rows first: 16-bit grey and CMYK TIFF, interlaced GIF, WebP sub-rectangle frames, and Display P3 profile round-trip. It also runs the metadata dump on every third-party file before commit.

## 7. Open questions for the owner
1. **Q1, generator library. RESOLVED.** Lead decision (issue #57, which allows Pillow or another pinned library for test tooling): generators are stdlib first; a library (Pillow 13.0.0 etc.) is allowed where the stdlib cannot write the format, pinned exactly in the PEP 723 header. `CONTRIBUTING.md`, `corpus/README.md` and `tests/inputs/README.md` say so.
2. **Q2, huge-but-valid dimensions.** Pillow stops at 65500 per side. The format limits differ: JPEG and GIF store each side in 16 bits (65535 maximum, verified in `jdmarker.c` and the GIF89a screen descriptor); BMP (`biWidth` is `LONG`) and TIFF (`ImageWidth` is `int32u`) store them in 32 bits, so there the limit is Pillow's, not the format's. Recommend 65500 for JPEG, GIF, BMP and TIFF, and 65535 for PNG (stdlib). Confirm.
3. **Q3, GIF89a acknowledgement.** GIF89a section 3 grants a royalty-free licence to use GIF in software, and asks software to acknowledge CompuServe's ownership. The generator is test tooling and is not shipped. Recommend one acknowledgement line in `tests/inputs/gen/README.md`. Confirm whether that is enough.
4. **Q4, LFS for small files.** Resolved in the #56 pass: `.gitattributes` routes everything under `corpus/` and `tests/inputs/` to LFS except the listed text types, and CONTRIBUTING.md now says so. No small binary is plain git. Owner may still reverse this.
5. **Q5, manifest location.** One `tests/inputs/provenance.toml` (recommended) or one manifest per family directory.
6. **Q6, real-world photos and metadata. CONDITIONAL.** The three Commons files (two CMYK JPEG photos, one grey drawing) are uploader-declared CC0 only. Before commit, run the metadata dump (section 4) and strip any GPS, serial number or identifiable person; record the stripping in `origin`. Owner confirms whether these real photos are wanted at all.
7. **Q7, third-party licence confirmations. CONDITIONAL.** (a) PngSuite's custom grant (not on the owner's list): counts as permissive? Default: accept with its text committed. (b) `shira_bird8.bmp` (BSD-3) and `test1.icc`, `test3.icc` (MIT, Little CMS): plain, accept. (c) `monkey12.jpg` and `monkey16.png` embed sRGB2014, whose grant carries an identification condition: keep them CONDITIONAL, or drop them. (d) Compact-ICC profiles (CC0 declared by the author; the Adobe-compatible ones are built from published chromaticities): accept as primary, CONDITIONAL. (e) Rejected: color.org sRGB v4 ("not changed" condition), the Apple/ICC Display P3 file, Adobe's own Adobe RGB file, and the ImageMagick profile.
8. **Q8, the huge-but-valid expectation.** The 16384x16384 grey PNG decompresses to 256 MiB, and to 1 GiB if expanded to RGBA8. It is bomb-shaped (293,992 B to 268 MB, about 913:1). Phase 2 must state the expected result per policy (typed rejection or streaming), so the file is not a silent crash test.
9. **Q9, synthetic-metadata fixtures.** Should 2 to 4 `synthetic = true` files (JPEG with fake GPS and serial and a MakerNote block; PNG with a comment-only `iTXt` and a fake `eXIf` GPS block) join the planned set? Not added here, because adding them changes the 138 total, the size table and the INDEX row, which this pass does not touch. If yes, the phase-2 owner brief updates those three numbers together.

## Unverified / Open
- Interlaced GIF, per-frame GIF disposal, 16-bit grey and CMYK TIFF, multi-page TIFF with mixed sizes, WebP sub-rectangle frames, and Display P3 / Adobe RGB byte-level correctness: planned, not yet produced.
- The `UserComment` `UNICODE` charset is written by Pillow and read back; the EXIF 3.x text (CIPA DC-008, linked from ExifTool) was not read.
- XPTitle UTF-16LE: convention, not checked against a Microsoft page here.
- Decode behaviour of the generated files in OpenCDR guests: not tested (no cargo in this phase).

## Sources
- Pillow on PyPI, `https://pypi.org/project/pillow/`, read 2026-12-05: latest release 13.0.0, released 2026-10-16, licence expression `MIT-CMU`, Python >= 3.11.
- Pillow 13.0.0 source, `PIL/JpegImagePlugin.py` (`subsampling`), `PIL/PngImagePlugin.py` (`interlace` read-only, `icc_profile`, `exif`), `PIL/WebPImagePlugin.py`; read from the uv cache on 2026-12-05.
- Probe scripts (not committed): `pillow-probe.py`, `pillow-probe2.py`, `stdlib-png-probe.py`, `icc-scan.py` (byte scan of downloaded files, read-only).
- ExifTool, EXIF tag table, `https://exiftool.org/TagNames/EXIF.html`, read 2026-12-05.
- W3C, PNG Specification (Third Edition), W3C Recommendation 2025-06-24, `https://www.w3.org/TR/2025/REC-png-3-20250624/`, read 2026-12-05.
- CompuServe, GIF89a specification, `https://www.w3.org/Graphics/GIF/spec-gif89a.txt` (document dated 1990-07-31), read 2026-12-05.
- libjpeg-turbo `src/jdmarker.c`, `https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/main/src/jdmarker.c`, read 2026-12-05.
- Microsoft Learn, "BITMAPINFOHEADER", `https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapinfoheader`, read 2026-12-05; "Bitmap Header Types", `https://learn.microsoft.com/en-us/windows/win32/gdi/bitmap-header-types`, read 2026-12-05.
- Google, WebP Container Specification, `https://developers.google.com/speed/webp/docs/riff_container`, read 2026-12-05.
- Repository: `CONTRIBUTING.md` ("Test inputs and Git LFS"), `tests/inputs/README.md`, `.gitattributes` (`corpus/**` and `tests/inputs/**` LFS rules), read 2026-12-05.
- Image sources: PngSuite `http://www.schaik.com/pngsuite/PngSuite.LICENSE` (read 2026-12-05); libjpeg-turbo `https://raw.githubusercontent.com/libjpeg-turbo/libjpeg-turbo/main/testimages/LICENSE.txt` (read 2026-12-05), `https://github.com/libjpeg-turbo/libjpeg-turbo/tree/main/testimages`, and `https://api.github.com/repos/libjpeg-turbo/libjpeg-turbo/contents/testimages` for sizes; libwebp `https://github.com/webmproject/libwebp/blob/main/COPYING`; giflib `https://sourceforge.net/p/giflib/code/ci/master/tree/COPYING`; libtiff `https://gitlab.com/libtiff/libtiff`; ImageMagick `https://github.com/ImageMagick/ImageMagick/blob/main/LICENSE`; Wikimedia Commons `https://commons.wikimedia.org/wiki/Commons:Licensing`, the Commons API, and the file pages `https://commons.wikimedia.org/wiki/File:<name>` for the files in section 2; NASA `https://www.nasa.gov/multimedia/guidelines/index.html`; NOAA `https://noaa.gov/office-education/outreach-communication/faq`; Kodak `http://r0k.us/graphics/kodak/`; Openverse `https://api.openverse.org/v1/images/?license=cc0&q=test&page_size=3`.
- ICC: Compact-ICC `https://github.com/saucecontrol/Compact-ICC-Profiles` (repository page read 2026-12-05); color.org `https://www.color.org/srgbprofiles.xalter` and `https://www.color.org/profiles.xalter` (read 2026-12-05); `https://registry.color.org/rgb-registry/displayp3`; Adobe EULA `https://www.adobe.com/support/downloads/iccprofiles/icc_eula_win_end.html`; LittleCMS `https://github.com/mm2/Little-CMS/blob/master/LICENSE`; Pillow `https://github.com/python-pillow/Pillow`; ICC.1:2022 `https://media.color.org/icc1-2022.pdf` (read for terms only); Adobe RGB (1998) `https://www.adobe.com/digitalimag/pdfs/AdobeRGB1998.pdf`.
