# Notices for wild test inputs

Third-party files under `tests/inputs/wild/` are listed here with their origin, licence, licence text and attribution.
Each committed file's `origin`, `source_url`, `author` and `licence` are in the `provenance.toml` of its format
directory (`wild/<format>/provenance.toml`). Licence texts are under `licenses/`.

Every committed file is valid, inert and benign. Metadata was removed only by byte copying, and only where the dump
found it: the removed chunks are listed as `{chunk, bytes}` in `privacy_removed`, and their values are never stored.
Text chunks that are the suite's own credit lines or fixed test dates are kept and listed in `metadata_allowlist`
with a reason. Every committed file decodes with Pillow 13.0.0 to the same pixels as its upstream file, frame by frame.

Current counts: 286 committed, 2 rejected, 1 not committed (no grant stated for it), and 15 PngSuite files held back
(14 corrupt, 1 `exif`). See `docs/research/test-inputs.md`, "Result of the commit phase".

## PngSuite (Willem van Schaik)

- Origin: the suite's own page, http://www.schaik.com/pngsuite/ (the server has no working https). The archive
  `PngSuite-2017jul19.zip` is recorded at its https Wayback Machine capture, whose bytes equal the live download
  (sha256 `f9b919cbc2dbca6284941c50adbe23294e3d6fb1d005a06ef5686835c7d2de60`).
- Licence: `PngSuite Licence` (the grant "Permission to use, copy, modify and distribute these images for any purpose
  and without fee is hereby granted", (c) Willem van Schaik, 1996, 2011). Text in `licenses/PngSuite.txt`, copied from
  `PngSuite.LICENSE`.
- Files: 161, in `wild/png-pngsuite-core/` (57: basic, background, palette, suggested palette, interlace order, zlib,
  logo), `wild/png-pngsuite-features/` (43: transparency, gamma, filter) and `wild/png-pngsuite-sizes-chunks/` (61:
  odd sizes and ancillary chunks). Excluded from the archive: 14 `x*` files (corrupt; they belong in the corpus, #58) and
  `exif2c08.png` (dropped).
- Metadata: committed byte for byte. Text chunks in 7 `ct*` files (credit lines and test strings) and `tIME` in 3 `cm*`
  files (fixed test dates) are kept and listed in `metadata_allowlist`. The `ct*` reason also states that the `Author`
  line includes the author's published contact address, which is kept as published.
- Attribution: the suite author, Willem van Schaik, as named in the grant and in the text chunks.

## libpng `contrib/testpngs` (top level)

- Origin: https://github.com/pnggroup/libpng/tree/libpng18/contrib/testpngs
- Licence: PNG Reference Library License v2, text in `licenses/libpng.txt` (the repository's `LICENSE.md`).
- Files: 104, in two directories. `wild/png-libpng-gray/` holds 48 grey and grey-alpha files;
  `wild/png-libpng-colour/` holds 56 palette, RGB and RGBA files.
- Changes to these 104 files: the removal of their `tEXt` and `iTXt` chunks. Each file is marked `modified = true` in its
  manifest entry, because libpng's licence asks that altered versions be plainly marked as such. Pixels are unchanged.
- Attribution: the author of each file is the git author of the commit that added it: John Bowler (2015). The
  generator `makepngs.sh` in the same directory states that it is released under the libpng licence; its copyright
  line names John Cunningham Bowler.
- Owner check: `LICENSE.md` says some files in `contrib/` have other copyright owners under other licences. The two
  top-level files `ch1n3p04.png` and `ch2n3p08.png`, added by Yuki Sekiguchi in 2025, have no licence statement that
  covers them, so they are rejected (not committed).
- Not from this directory: `crashers/` (crash-class), `badpal/` (invalid palettes) and `png-3/` (outside the plan).

## image-rs/image-png (`tests/animated`)

- Origin: https://github.com/image-rs/image-png/tree/master/tests/animated
- Licence: Apache-2.0, text in `licenses/image-png-LICENSE-APACHE.txt`. The repository also offers MIT (not copied).
- Files: 1, `wild/png/basic_f20.png` (APNG). Author: Andreas Molzer (commit "Add an APNG test folder", 2020-05-31).
  One `tEXt` chunk removed.

## Wikimedia Commons (CC0)

- Licence: CC0 1.0 Universal, text in `licenses/cc0-1.0.txt`. Each file's own licence template declares it
  (`{{self|cc-zero}}` or `{{self|Cc-zero}}`).
- Files: 3. `wild/jpeg/CMYK_closeup.jpg` and `wild/jpeg/CMYK_under_a_microscope.jpg` (uploader Psiĥedelisto, revisions
  844026498 and 844026551); `wild/png/Garibal_16.png` (uploader Ja1961~commonswiki, revision 1261986374). Each download's
  sha1 equals the one the Commons API reports.
- Metadata: no JPEG APP1, APP13 or COM segments and no PNG text chunks, so all three are committed byte for byte
  (`modified = false`).
- Person check: the two JPEGs are macro photographs of printed halftone dots; `Garibal_16.png` is a technical drawing of
  a sailboat. None shows a person.

## color.org and Pillow ICC profiles (`ICC no-change grant`)

- Grant: the color.org terms, quoted in Pillow's `Tests/icc/LICENSE.txt`: "permission to use, copy and distribute this
  file for any purpose is hereby granted without fee, provided that the file is not changed including the ICC copyright
  notice tag". Text in `licenses/ICC-no-change-grant.txt`, copied byte for byte from Pillow's file. The color.org page
  that states the grant for `sRGB_v4_ICC_preference.icc` is https://www.color.org/srgbprofiles.xalter (read 2026-12-05).
- Files, both unchanged (`modified = false`; sha256 equal to the upstream bytes):
  - `wild/icc/sRGB_v4_ICC_preference.icc` (60,960 bytes), from Pillow's `Tests/icc/sRGB_v4_ICC_preference.icc`
    (https://github.com/python-pillow/Pillow/blob/main/Tests/icc/sRGB_v4_ICC_preference.icc, fetched 2026-12-05).
    Checked on 2026-12-05 and not reachable at color.org: https://www.color.org/sRGB_v4_ICC_preference.icc returns an
    HTML page, and https://www.color.org/profiles/sRGB_v4_ICC_preference.icc, https://color.org/profiles/sRGB_v4_ICC_preference.icc
    and https://www.color.org/icc_profiles/sRGB_v4_ICC_preference.icc return 404. The bytes are therefore not checked
    against color.org. Evidence: E1* (grant read on the color.org page; bytes from Pillow's copy).
  - `wild/icc/sRGB_IEC61966-2-1_black_scaled.icc` (3,048 bytes), from Pillow's `Tests/icc/` (fetched 2026-12-05).
    Checked on 2026-12-05: https://www.color.org/black_scaled_2009_srgb returns 404, so the grant is read from Pillow's
    `Tests/icc/LICENSE.txt` (https://raw.githubusercontent.com/python-pillow/Pillow/main/Tests/icc/LICENSE.txt). Evidence:
    E1* (grant quoted by Pillow; bytes from Pillow's copy).
- Author: the International Color Consortium.
- Not committed: `sRGB2014.icc`. The color.org pages read on 2026-12-05 (https://www.color.org/srgbprofiles.xalter and
  https://www.color.org/profiles.xalter) name no grant for this file. The profile-library terms on the second page are
  general and do not mention it.

## saucecontrol/Compact-ICC-Profiles

- Origin: https://github.com/saucecontrol/Compact-ICC-Profiles
- Licence: CC0 1.0 Universal, text in `licenses/cc0-1.0.txt` (the repository's `license` file).
- Files: 6, in `wild/icc/`: `sRGB-v4`, `sRGB-v2-magic`, `DisplayP3Compat-v4`, `DisplayP3Compat-v2-micro`,
  `AdobeCompat-v4` and `AdobeCompat-v2` (`.icc`). Committed unchanged. The profile text is only the profile name and
  "CC0". Author recorded as `saucecontrol`, the repository owner's handle.

## libjpeg-turbo `testimages` (`test1.icc`, `test3.icc`)

- Origin: https://github.com/libjpeg-turbo/libjpeg-turbo/tree/main/testimages
- Licence: MIT, Little CMS (Copyright (c) 2023 Marti Maria Saguer). Text in `licenses/libjpeg-turbo-testimages.txt`,
  which is the directory's `LICENSE.txt`. That file also carries libjpeg-turbo's notice about other test images, which
  are not committed.
- Files: 2, `wild/icc/libjpeg-turbo-test1.icc` (557,536 bytes) and `libjpeg-turbo-test3.icc` (28,484 bytes). Committed
  unchanged. Profile text: "Test profile, not suitable for real use".

## image-rs/image-webp (`tests/images/animated`, `tests/images/regression`)

- Origin: https://github.com/image-rs/image-webp/tree/main/tests/images
- Licence: Apache-2.0, text in `licenses/image-webp-LICENSE-APACHE.txt`. The repository also offers MIT (not copied).
- Files: 7, in `wild/webp/`. Animated: `random_lossless.webp` and `random_lossy.webp` (Jonathan Behrens, 2023-12-17),
  `dispose_background.webp` (Jay Hemnani, 2026-12-01) and `reset_animation.webp` (Sergey "Shnatsel" Davidoff,
  2026-12-01). Palette: `lossless_indexed_{1,2,4}bit_palette.webp` (Sergey "Shnatsel" Davidoff, 2025-06-03). Authors
  are the git authors of each file's add commit. Origins are as `tests/CREDITS.md` describes them (ImageMagick, a
  Pillow script, webpmux, GIMP). No metadata chunks; all committed unchanged.

## Not committed

- **color.org `sRGB2014.icc`**: see the ICC section. No grant is stated for this file on the pages read.
- **libpng `contrib/testpngs/ch1n3p04.png` and `ch2n3p08.png`**: rejected. See the libpng section.
- **libpng `crashers/`, `badpal/`, `png-3/`**: not committed (crash-class, invalid palettes, outside the plan).
- **PngSuite `x*` (14 files) and `exif2c08.png`**: not committed. The `x*` files are corrupt and belong in the corpus.
- **image-webp `color_index.webp`** (a reproducer for a decoder error; belongs in corpus) and **`tiny.webp`** (author
  unknown): dropped, as the plan says.
- **Decode rejects**: none. Every committed file decoded with Pillow 13.0.0.
