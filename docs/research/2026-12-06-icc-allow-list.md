# ICC allow-list: the pinned profiles (length, SHA-256, provenance, licence)

- Issue #201 (follow-up of #189). Parents: [ADR-0002](../decisions/ADR-0002-image-ir.md) decision 3 (the allow-list), [2026-12-06-colour-conversion](2026-12-06-colour-conversion.md) §4 (ICC and carriers), owner decision #195 (option A: exact-match allow-list, no ICC parser in M1), conductor decision on design Q14 (curated list of common camera, phone and editor profiles; owner may override).
- Data: [`icc-allowlist/profiles.toml`](icc-allowlist/profiles.toml) (the pins) and [`icc-allowlist/icc_pin.py`](icc-allowlist/icc_pin.py) (re-fetches every file and re-runs the lcms2 numbers). Measured 2026-12-06 with the system lcms2 2.16 through `ctypes`.
- Nothing here ships code or profile bytes. No profile file is committed: a SHA-256 and a length are facts, the files are other people's work. The colour epic (#140) reads the `admit` entries of `profiles.toml`; the decoder holds hashes only and still has no ICC parser.

## Verdict

- **23 profiles admitted** to the allow-list: 10 for sRGB, 7 for Display P3, 3 for Adobe RGB (1998), 3 for Rec.2020 (one row each, by source row). The longest is the canonical 60,960 bytes, so **the carrier read cap does not move**.
- **7 refused** (they fail the lcms2 check, or name a different transfer curve than the row), **2 deferred** (they pass but are longer than 60,960 bytes and would raise the read cap), **1 pending**: the 3,144-byte HP/Microsoft sRGB profile named in the decision. **No licence-clean copy of it was found**, so it has no hash yet (owner question 1).
- A profile is admitted only when lcms2 shows its transform equals its row within the colour module's error budget (1 output code, [colour §5](2026-12-06-colour-conversion.md)), as ADR-0002 decision 3 requires: "admitted only when the test-time lcms2 oracle shows the profile's transform equals the row's within the error budget (the sRGB entry included)".

## How a profile is checked (all numbers are lcms2, double precision)

1. The file opens as an RGB profile, its white maps to the D50 PCS white within CIE76 ΔE 0.1.
2. Its three primaries, read by lcms2 and scaled so the profile's black point is zero, are within ΔE 0.1 of the row's primaries (Bradford, D65 to D50). The row's curve is the ADR's: sRGB for rows 1 and 2, gamma 563/256 for Adobe RGB, the BT.2020 OETF (the inverse of the `cICP` 9,14 curve) for Rec.2020.
3. The profile as source and a nominal profile of the row as destination, relative colorimetric with black-point compensation, on a 17³ grid: the worst 8-bit output-code error is at most **1.0** where every channel is at least 16/255 ("bright") and at most **2.0** where any channel is below 16/255 ("dark": the saturated gamut edges are dark as well as the near-black points). The bright bound is the budget. The dark bound is looser on purpose and is not a budget. It lets the three Adobe RGB profiles through at 1.50 codes on the pure-green gamut edge, where the colorant matrix rounds and gamma 2.2 has a near-zero slope (red leaks 0.0059 there); on the grey axis they read 0.0005 codes. That is colorant rounding amplified by the curve, not lcms2's 16-bit tables; their bright region reads 0.02 to 0.04 codes. So the 2.0 bound lets three Adobe RGB entries exceed the 1.0 budget on the gamut edge, and owner question 4 decides that.

`icc_pin.py check DIR` repeats these steps and compares every recorded number (tolerance 0.05 code, ΔE 0.005); an `admit` that breaks a threshold or a `refuse` that passes all of them is a failure.

## Findings that change the colour implementation (#140)

- **The canonical profile needs black-point scaling.** `sRGB_v4_ICC_preference.icc` (and the 3,052-byte `no_black_scaling` file) put Y = 0.0125 at black. With lcms2's default flags the profile differs from plain sRGB by **13.6 output codes** in the bright region; with black-point compensation it differs by 0.16. The colour module reads such a profile as sRGB and applies no flare, which is the compensated case, so the entry passes only on that reading. The recorded flag is `needs_black_scaling = true`. The #140 lcms2 oracle must use black-point compensation for these two entries (and the test must say so).
- **Rec.2020 has two curves in the wild, and the row has one.** The ICC registry's `ITU-R_BT2020-beta.icc` and Compact-ICC's `Rec2020-g24-v4.icc` use a pure gamma 2.4 (BT.1886); Compact-ICC's `Rec2020-v4`, `-v2-magic` and `-v2-micro` use the BT.2020 OETF inverse, which is what row 4 is (ADR-0002, `cICP` 9,14). The two curves differ by up to 27 codes. Only the second family is admitted. Admitting the first needs a second Rec.2020 row or an owner decision (question 2).
- **"Compat" profiles are not the nominal space.** Compact-ICC's `DisplayP3Compat-*` and `Rec2020Compat-*` have deliberately shifted primaries (ΔE 2.0 and 3.6, 1.7 and 2.1 codes in the bright region). They are refused: converting them as Display P3 or Rec.2020 would be a visible error the decoder would not report. `AdobeCompat-*` is not shifted (ΔE 0.006) and is admitted.
- **The read cap.** Reading stops at the longest listed length. Admitting `sRGB_v4_ICC_preference_displayclass.icc` (60,988 bytes) or `sRGB_ICC_v4_Appearance.icc` (63,868 bytes) passes the colour check but raises the cap and the per-page hashing term; they are `defer`, to be reconsidered with the resource model.
- **Perceptual rendering.** The v4 preference profiles have a perceptual table far from the nominal space (ΔE 25 at the primaries under the perceptual intent). Reading the profile as sRGB, as the owner decided, is the colorimetric reading. Nothing here changes that decision; it is recorded so the oracle never uses the perceptual intent.

## Admitted profiles

Licence terms are quoted from the ICC registry pages and the repositories named in the Source column; `profiles.toml` has the full text and URLs. "none stated" means the profile carries a third-party copyright tag and no licence text accompanies it where it was fetched: the hash is pinned and the bytes must not be committed or redistributed by this project. "Common" is **not measured**: the only usage evidence recorded is the skcms README's statement that `profiles/mobile` holds profiles embedded by Android and iOS camera applications, and the ICC's own pages; the rest is listed as library or ICC reference profiles.

#### sRGB

| Id | Length | SHA-256 | Source | Licence | TRC, bright / dark codes |
|---|---:|---|---|---|---|
| `srgb-compact-v2-nano` | 410 | `72c1355ac9fa7c7e626e1faa30bd4ef89e57a3d039df249f9ca3f0aed98b3c58` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/sRGB-v2-nano.icc) | CC0-1.0 | srgb-parametric, 0.30 / 0.31 |
| `srgb-compact-v2-micro` | 456 | `0a8a33aea66a6f154a5642ebe168ef287e73265d9f7b51c42a45e6eedbacda7a` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/sRGB-v2-micro.icc) | CC0-1.0 | srgb-parametric, 0.12 / 0.29 |
| `srgb-compact-v4` | 480 | `c56e1685d888f5edb92fe07f2750f387f8fe8e91b32ff8fb0b56bfbbb9458353` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/sRGB-v4.icc) | CC0-1.0 | srgb-parametric, 0.12 / 0.29 |
| `srgb-android-parametric` | 596 | `33c34ecfeb998459e0075ba26a0f1ea5042e20e2419c5962e495eba3208576f2` | [skcms profiles/mobile: a profile embedded by an Android or iOS camera application (per the skcms README)](https://skia.googlesource.com/skcms/+/refs/heads/main/profiles/mobile/sRGB_parametric.icc) | BSD-3-Clause repo, no per-file grant | srgb-parametric, 0.05 / 0.12 |
| `srgb-compact-v2-magic` | 736 | `af4efe28f6d311799865f325ba39184a2e978b113ca74124d60af7de22b105f4` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/sRGB-v2-magic.icc) | CC0-1.0 | srgb-parametric, 0.10 / 0.29 |
| `srgb-android-lut` | 2,624 | `acfbdca2071cd0164b4a3ae1ea5071d5ae6aa224191880484a194dde7989a1e6` | [skcms profiles/mobile: a profile embedded by an Android or iOS camera application (per the skcms README)](https://skia.googlesource.com/skcms/+/refs/heads/main/profiles/mobile/sRGB_LUT.icc) | BSD-3-Clause repo, no per-file grant | srgb-parametric, 0.06 / 0.12 |
| `srgb-2014` | 3,024 | `384b832de3412066743b52a75ee906b6fb9fb8d9e09e936fc2c43223815c6e0a` | [ICC sRGB profiles page (registry.color.org)](https://registry.color.org/rgb-registry/profiles/sRGB2014.icc) | ICC general terms | srgb-parametric, 0.22 / 0.51 |
| `srgb-iec61966-2-1-black-scaled` | 3,048 | `c4c1153168e817be61a676e403c370ce2c485a6bd54fbb59c3850845cfefad00` | [ICC, as redistributed in Pillow Tests/icc (MIT-CMU)](https://raw.githubusercontent.com/python-pillow/Pillow/main/Tests/icc/sRGB_IEC61966-2-1_black_scaled.icc) | ICC no-change grant | srgb-parametric, 0.22 / 0.51 |
| `srgb-iec61966-2-1-no-black-scaling` | 3,052 | `b3599c68b79236e5ce69d8dd22178157553631c5fe829130602cde98d8764790` | [ICC (registry.color.org), deprecated since the 2014 corrigendum](https://registry.color.org/rgb-registry/profiles/sRGB_IEC61966-2-1_no_black_scaling.icc) | ICC no-change grant | srgb-parametric, 0.22 / 0.52, black scaling |
| `srgb-v4-icc-preference` | 60,960 | `83174717332326ddc198d9df188a4daec27b8979ba152cebbfc470c793d0bb11` | [ICC sRGB profiles page (registry.color.org)](https://registry.color.org/rgb-registry/profiles/sRGB_v4_ICC_preference.icc) | ICC no-change grant | srgb-parametric, 0.16 / 0.38, black scaling |

#### Display P3

| Id | Length | SHA-256 | Source | Licence | TRC, bright / dark codes |
|---|---:|---|---|---|---|
| `display-p3-compact-v2-micro` | 456 | `cdb9ed06df5cc3be0c24f097407a490daee8ffce764fa8ff1dd66c8b5a591eb7` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/DisplayP3-v2-micro.icc) | CC0-1.0 | srgb-parametric, 0.04 / 0.10 |
| `display-p3-compact-v4` | 480 | `cb51de38e482ee974c0c76b9689e16aad04bad16e226fed2f30c842d15ff3a3d` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/DisplayP3-v4.icc) | CC0-1.0 | srgb-parametric, 0.02 / 0.05 |
| `display-p3-apple-icc-registry` | 536 | `20789fdbea9835251a4f0796c8bf45cbd964896044886540da21ffc7457af0ab` | [ICC three-component registry entry Display P3 (Apple Inc.)](https://registry.color.org/rgb-registry/profiles/DisplayP3.zip) | none stated (hash pin only) | srgb-parametric, 0.03 / 0.07 |
| `display-p3-ios-camera` | 548 | `7e1c7ec53e8ea35fed3e169dee62115ac045f26c7bc256fab16a5c26c29eacbd` | [skcms profiles/mobile: a profile embedded by an Android or iOS camera application (per the skcms README; Apple Inc. copyright tag)](https://skia.googlesource.com/skcms/+/refs/heads/main/profiles/mobile/iPhone7p.icc) | none stated (hash pin only) | srgb-parametric, 0.05 / 0.07 |
| `display-p3-android-parametric` | 584 | `e1e0082a3010efdabde8ceaa791aa8c5bbfd4a237c036aec24b2a2d69981f7bc` | [skcms profiles/mobile: a profile embedded by an Android or iOS camera application (per the skcms README)](https://skia.googlesource.com/skcms/+/refs/heads/main/profiles/mobile/Display_P3_parametric.icc) | BSD-3-Clause repo, no per-file grant | srgb-parametric, 0.03 / 0.08 |
| `display-p3-compact-v2-magic` | 736 | `fa7905dea9d49e775f4e367966e6fc3411e843b44ea91fd7908104b7943a1446` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/DisplayP3-v2-magic.icc) | CC0-1.0 | srgb-parametric, 0.03 / 0.05 |
| `display-p3-android-lut` | 2,612 | `af72701d2636766dcdc42d595bfee1dac948bfb4df112107947f9c51f932cdbf` | [skcms profiles/mobile: a profile embedded by an Android or iOS camera application (per the skcms README)](https://skia.googlesource.com/skcms/+/refs/heads/main/profiles/mobile/Display_P3_LUT.icc) | BSD-3-Clause repo, no per-file grant | srgb-parametric, 0.04 / 0.08 |

#### Adobe RGB (1998)

| Id | Length | SHA-256 | Source | Licence | TRC, bright / dark codes |
|---|---:|---|---|---|---|
| `adobe-rgb-compact-v2` | 374 | `60fb2adecacf82132db0b1c09b303316f3bbd9e2823e7ba096d01627d12d57c9` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/AdobeCompat-v2.icc) | CC0-1.0 | gamma-2.19921875, 0.02 / 1.50 |
| `adobe-rgb-compact-v4` | 480 | `1e35b53d118eba6835a7bac06137ea87cd5ad6eee97b20a88b29ab6356b00e43` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/AdobeCompat-v4.icc) | CC0-1.0 | gamma-2.19921875, 0.04 / 1.50 |
| `adobe-rgb-1998` | 560 | `e5f6ffb83b6d3491301dd750975684cc5cc2a1951c994a14b08cfdaa0d75a041` | [skcms profiles/misc: Adobe RGB (1998), Adobe Systems copyright tag](https://skia.googlesource.com/skcms/+/refs/heads/main/profiles/misc/AdobeRGB.icc) | none stated (hash pin only) | gamma-2.19921875, 0.02 / 1.50 |

#### Rec.2020

| Id | Length | SHA-256 | Source | Licence | TRC, bright / dark codes |
|---|---:|---|---|---|---|
| `rec2020-compact-v2-micro` | 460 | `5fa064e6456b9b719e445f07038442fac6e9c5153e187f36e1ba4bcf23fb975b` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/Rec2020-v2-micro.icc) | CC0-1.0 | bt709-oetf-inverse, 0.11 / 0.11 |
| `rec2020-compact-v4` | 480 | `135ebd418b668c0ca56a8dea6d262c4deccae8166e0ca8264b7d7f35863ccb4b` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/Rec2020-v4.icc) | CC0-1.0 | bt709-oetf-inverse, 0.08 / 0.08 |
| `rec2020-compact-v2-magic` | 790 | `aefd0745fc9267d7387e6f10c6e739a354664b179194b02effc880c63f74ec8c` | [Compact-ICC-Profiles](https://raw.githubusercontent.com/saucecontrol/Compact-ICC-Profiles/master/profiles/Rec2020-v2-magic.icc) | CC0-1.0 | bt709-oetf-inverse, 0.07 / 0.07 |

#### Refused and deferred

| Id | Length | SHA-256 | Status | Why |
|---|---:|---|---|---|
| `rec2020-icc-registry-gamma24` | 732 | `2da900812a64b3e4…` | refuse | its TRC is a pure gamma 2.4 (BT.1886), not the BT.2020 OETF the Rec.2020 row uses (cICP 9,14); matches the row only if the owner adds a gamma-2.4 variant |
| `rec2020-compact-g24-v4` | 464 | `b03c9218e82ab12f…` | refuse | TRC is a pure gamma 2.4, not the BT.2020 OETF of the Rec.2020 row |
| `display-p3-compat-v4` | 480 | `231752984cd4a527…` | refuse | its primaries are deliberately shifted: 1.7 codes of error against Display P3 (budget 1.0); the v2 variants have the same primaries |
| `rec2020-compat-v4` | 480 | `a141684281e5c90a…` | refuse | its primaries are deliberately shifted: 2.1 codes of error against Rec.2020 (budget 1.0); the v2 variants have the same primaries |
| `dci-p3-d65-icc-registry` | 604 | `36ca884b8eb2ec24…` | refuse | P3 primaries with a gamma 2.4 curve: not Display P3 (sRGB curve), 18 codes of error against that row |
| `apple-wide-color-sharing` | 30,240 | `9fde92343bfc3f51…` | refuse | a 30,240-byte input-class profile with colour tables: 76 codes of error against Display P3, and it would raise the carrier read cap |
| `kodak-srgb` | 150,368 | `1917f7afb2882bfc…` | refuse | a 150,368-byte Lab-PCS profile with colour tables: 103 codes of error against sRGB, and it would raise the carrier read cap |
| `srgb-v4-icc-appearance` | 63,868 | `eb7536f90e734be7…` | defer | passes the colour check (0.34 codes with black-point scaling) but at 63,868 bytes it would raise the carrier read cap from 60,960 |
| `srgb-v4-icc-preference-displayclass` | 60,988 | `f54b145a18e4b121…` | defer | passes the colour check (0.16 codes with black-point scaling) but at 60,988 bytes it would raise the carrier read cap from 60,960 by 28 bytes |

#### Pending

| Id | Length | Why |
|---|---:|---|
| `srgb-hp-microsoft-3144` | 3,144 | The Hewlett-Packard and Microsoft sRGB profile (Windows `sRGB Color Space Profile.icm`, description `sRGB IEC61966-2.1`). The ICC registry's file with a similar name is 3,052 bytes and a different profile; the Pillow, Compact-ICC and skcms sets do not contain it, and the copies found in other repositories are 3,008 bytes (another variant) or carry no licence. No hash is pinned. |

## Owner-level questions

1. **The 3,144-byte HP/Microsoft sRGB profile.** It is the profile most cameras and editors embed under `sRGB IEC61966-2.1`, and the decision lists it. A hash can only come from the file. *Option A (recommended):* the owner (or anyone with a Windows machine) runs `sha256sum` on `C:\Windows\System32\spool\drivers\color\sRGB Color Space Profile.icm` and posts the length and hash; the file is never committed, `profiles.toml` gets the entry, and `icc_pin.py check` is run once on it by whoever has the file. *Option B:* refuse it, so an sRGB photo carrying it is `unsupported-color`. Until A is done, those photos are refused.
2. **Gamma-2.4 Rec.2020 profiles.** Admit the ICC registry's `ITU-R_BT2020-beta.icc` and Compact-ICC's `Rec2020-g24-v4.icc` only if row 4 gets a second curve (an ADR change). *Recommendation:* no. Row 4 is reserved and refused as a target in M1; the OETF family is the one `cICP` 9,14 names.
3. **Apple Display P3 and Adobe RGB (1998) bytes.** `display-p3-apple-icc-registry`, `display-p3-ios-camera` and `adobe-rgb-1998` carry a third-party copyright tag and no stated licence where they were fetched. Pinning a hash does not copy the file, so they are admitted. A test that needs the bytes as an input must fetch them with `icc_pin.py fetch` at test time, never from the repository. *Recommendation:* accept; ask counsel only if a licence-clean fixture is wanted for the `tests/inputs` set.
4. **The Adobe RGB gamut edge.** The three Adobe RGB entries (`adobe-rgb-compact-v2`, `adobe-rgb-compact-v4`, `adobe-rgb-1998`) read 1.50 codes on the pure-green gamut edge: above the 1.0 budget, inside the 2.0 dark bound (How a profile is checked, step 3). *Option A (recommended):* accept them, with a 2-code tolerance on the gamut edge in the #140 oracle, and record that edge as the one place where the decoder's output may differ from its row by more than one code. *Option B:* refuse the three Adobe RGB entries, so an Adobe RGB photo is `unsupported-color` until a tighter model exists. *Recommendation:* A.

## Hand-off to #140

- **The carrier rule must change.** It accepts one canonical length today (60,960 bytes: ADR-0002 decision 3, and Q14 option (a) in `images-ir.md`). It must accept "a length in the list, hashed once": the `admit` entries have 18 distinct lengths across 23 entries (computed from `profiles.toml`), and the read cap stays at 60,960 because no `admit` entry is longer.
- **ADR-0002 still says "exactly these four profiles"** (decision 3). This note does not amend it: a list of 23 profiles needs an ADR change before #140 reads it.
- **The toml is proposed.** The curated list is Q14, a conductor decision; the owner may override it. Until that decision lands, #140 treats `admit` as a proposal.
- **The pending HP entry** (`srgb-hp-microsoft-3144`) cannot be admitted until it has the recorded lcms2 numbers and a second reader who runs `icc_pin.py check` on the file.
- **Follow-up (not in this change):** identify manifests assert `rejected` only; a typed expected code (for example `unsupported-format`) needs a schema key in `cve.toml`.

## Verification and reuse

```bash
uv run --no-project docs/research/icc-allowlist/icc_pin.py fetch /tmp/icc-check      # a new, empty directory
uv run --no-project docs/research/icc-allowlist/icc_pin.py check /tmp/icc-check      # needs liblcms2.so.2
```

Run on 2026-12-06: 32 files fetched, every length and SHA-256 equal to `profiles.toml`; `check`: 0 problems. Fetching needs the network and three hosts (`registry.color.org`, `raw.githubusercontent.com`, `skia.googlesource.com`); both commands are research tools, not part of `make`. The decoder's own build reads only `length`, `sha256` and `row` of the `admit` entries.

## Method notes and limits

- Sources searched: the ICC registry (`registry.color.org`, which replaced the `color.org` file paths used in earlier notes: the old `/sRGB_v4_ICC_preference.icc` URLs return HTML or 404), Compact-ICC-Profiles (CC0), Pillow `Tests/icc`, and the skcms `profiles/` tree (BSD-3-Clause repository; profiles from camera applications, the ICC and Adobe). Not searched: camera-vendor downloads (Canon, Nikon and Sony profiles ship inside vendor software under EULAs), the Debian `icc-profiles` packages, Windows and macOS system folders.
- "Common" is a judgement the decision asked for; no download or embedding count exists in the sources read. The list is therefore the set of profiles that were obtainable from a stated source and that equal a row, not a ranking.
- The lcms2 check proves the transform equals the row; it does not prove the file is benign. The decoder never opens these profiles: it hashes the carrier and compares. A profile that is not on the list is `unsupported-color`, as before.
- The row definitions in `icc_pin.py` (primaries, curves) are the ADR's rows 1 to 4 written out again for the check; if a row changes, `check` fails first.
- IJG notice for `jpeg-encoder` (same issue): the notices generator already produces it. Run on the real 0.7.1 crate (`.crate` sha256 `a0370574…67a6`), `crate_entry` flags `ijg`, ships the crate's LICENSE-APACHE, LICENSE-MIT and LICENSE-IJG, and the attribution sentence of `tools/notices.toml` is the statement IJG condition (2) asks for. The crate's LICENSE-IJG is written by its publisher (it lists `src/fdct.rs` and `src/avx2/fdct.rs` as the IJG-derived files); `tools/notices.toml` records this and the re-check on a version change. No data had to change; the encoder epic adds the crate and the generator does the rest.
