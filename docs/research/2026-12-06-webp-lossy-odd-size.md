# webp-lossy 0.2.0 at odd sizes: edge-pixel probe, the C3 odd-dimension rule and a corpus row proposal
- Node: #219 (from #207; follows [image-webp lossy upstream](2026-12-06-image-webp-lossy-upstream.md) D5) - Author: researcher - Date: 2026-12-06

## TL;DR
- **No odd-size defect found in `webp-lossy` 0.2.0** at quality 75, method 4, native x86_64, on smooth generated patterns (70 files: 14 sizes × 5 combinations, including 17×17, 16×17 and 1×2). The largest edge error is 9 of 255, the largest interior error 12. The green edge of `image-webp` lossy (D5: red decodes as `[0,79,0]`) does not occur. Two decoders (image-webp's and libwebp through Pillow) give identical per-region maxima on all 70 files.
- **Why it holds, by reading:** `rgb_to_yuv420` (`src/yuv.rs:28–66`) sizes chroma as `div_ceil(2)` and clamps the second row and column of each 2×2 block to the last one (`y1 = (2r+1).min(height-1)`, `x1 = (2c+1).min(width-1)`), so an unpaired edge pixel is averaged with itself. `image-webp`'s `chunks_exact` drops it.
- **Rule C3 gets an odd-dimension rule** (§C3 below): admitted for `webp-lossy` and lossless `image-webp` (lossless: image-webp's decoder only), refused for `image-webp` lossy if it were ever revived (D5; a pad cannot fix it, because the output size must equal the IR size).
- **The C4 PSNR floor cannot see an edge**, so the edge gets its own test. It is committed and passes: `cargo test` in the probe crate (4 tests, below). Its oracle is shown to catch D5 on the real `image-webp` lossy encoder, not only on a synthetic zeroed buffer.
- **Corpus row proposal** (§Corpus): one planned row, one entry, `expect = "disarmed"`. The corpus oracle has no pixel check, so the entry guards the positive path only; the edge-pixel evidence is the encoder test. Whether to add a pixel check to the oracle is an owner question (§Owner questions, filed as a `kind:human` issue by the lead).
- **Lossy WebP is still not a default until #215 is decided**, and nothing here changes #209.

## Developer Experience Implications
- **What the developer says:** "encode this 17×17 image as lossy WebP". Odd sizes are everyday (crops, thumbnails). The result must be a 17×17 image whose last row and column look like the rest, or a typed `Rejected`. For `webp-lossy` the first holds, so **no word is needed**: the policy does not mention odd sizes.
- **Fewest words:** none. No `max_dimensions` or padding key; the host does not round sizes.
- **Safest default:** admit odd sizes for `webp-lossy`, guarded by the edge-pixel test on every version change (C7). The lossy fallback does not ship (ADR-0002 §7); if it were ever revived, the host refuses odd dimensions for it with the ADR-0002 §6 `output-not-available` shape (`key: output_format`, `allowed` without lossy WebP, a detail such as "lossy WebP needs even width and height; this image is 17×17"), and never pads.

## Method
- **Crates.** `webp-lossy` 0.2.0 (`default-features = false`: no `simd`, no `vp8l`; alpha is stored uncompressed), and `image-webp` 0.2.5 used as decoder 1 and, for the control test, as the defective encoder. All pinned with `=` in the probe crate (`docs/research/2026-12-06-webp-lossy-odd-size-probes/Cargo.toml`); no `Cargo.lock` is committed, as in the neighbouring probe directories. Built in a scratch copy with `nice -n 19 cargo build --release -j2`, one cargo writer at a time (`--offline` was used because the crates were cached). No timing was measured.
- **Inputs are generated** (never read from a file): `red` (255,0,0); `gradient` (4 levels per pixel step along x+y, capped at 255; chosen gentle because a steeper gradient made 2×2 chroma averaging at 1×2 look like an edge error); `gradient-alpha` (the same colours, alpha ramping 255 to 128 across x). Quality 75, default config.
- **Sizes:** 16×16 and 18×18 (even controls), 17×17, 16×17, 17×16, 1×2, 2×1, 1×1, 3×5, 33×17, 31×31, 15×15, and 16383×1 and 1×16383 (the trust note's widest probe: a height or width of 1 is odd). RGB and RGBA input; 14 sizes × 5 pattern and channel combinations = 70 files.
- **Oracles.** (1) image-webp 0.2.5's decoder; (2) libwebp through Pillow (`libwebp_edge.py`, PEP 723, `uv run --no-project`). Both report the maximum per-channel error against the generated source for four regions: interior (neither last column nor last row), last column, last row, corner. Alpha is compared when the decode has an alpha channel.
- **Profiles.** `cargo test` runs the debug profile and the probe crate sets `overflow-checks = true` in its release profile, so both ran with overflow checks on (`results.txt` is the output of `run.sh` on the checked release build, the command in §Commands). No size panicked.

## Results
Max per-channel error (of 255), image-webp decoder; libwebp gives the same numbers on every row:

| Source | Size | interior | last col | last row | corner |
|---|---|---|---|---|---|
| red RGB | 16×16 (control) | 1 | 1 | 1 | 1 |
| red RGB | 17×17 | 1 | 1 | 1 | 1 |
| red RGB | 16×17 | 1 | 1 | 1 | 1 |
| red RGB | 17×16 | 1 | 1 | 1 | 1 |
| red RGB | 1×2 | 0 | 1 | 0 | 1 |
| gradient RGB | 16×16 (control) | 8 | 7 | 7 | 9 |
| gradient RGB | 17×17 | 11 | 8 | 8 | 4 |
| gradient RGB | 16×17 | 8 | 7 | 5 | 8 |
| gradient RGB | 1×2 | 0 | 3 | 0 | 2 |
| gradient + alpha RGBA | 17×17 | 11 | 8 | 8 | 4 |
| gradient + alpha RGBA | 2×1 | 0 | 0 | 3 | 2 |
| gradient RGB | 16383×1 | 0 | 0 | 4 | 0 |

The full 70 rows are in the committed `results.txt`. `image-webp` lossy on solid red 17×17, same oracle, for contrast (from [the upstream note](2026-12-06-image-webp-lossy-upstream.md), D5): last column, last row and corner decode as `[0,79,0]` or `[0,120,0]`, an error of 120 to 255.

**Observations**
- **Decoded sizes are exact** (17×17, 16×17, 1×2, 16383×1, 1×16383, and the rest).
- **An RGBA source whose alpha is all 255 decodes as RGB** (3 channels in both decoders; libwebp reports mode `RGB`). Alpha is part of the maximum on the ramp pattern (compressed alpha needs `vp8l`, which is off here); no row exceeds 12.
- **Every edge error is at most 9** (the 16×16 gradient corner, an even control); the largest interior error is 12 (3×5). A picture one pixel wide or high has no interior, so its edge errors (up to 4) have nothing to be compared with. A zeroed edge would read 100 or more.
- **The 16383×1 `last_row` of 4** is the whole single row (a 1-high image has no interior); 4 is ordinary lossy error.

## C3: the odd-dimension rule (also applied in the trust note)
- **webp-lossy and lossless image-webp: odd width or height is admitted.** No padding, no rounding, no refusal. The condition is the edge-pixel test below, run on every pinned version (C7): today as `cargo test` in this probe crate, and in the encoder crate's gate once that crate exists. It is evidence, not proof (native x86_64, quality 75, method 4, smooth generated patterns).
- **image-webp lossy (only if the fallback is ever revived): an odd width or height is refused**, in the `output-not-available` shape (§Developer Experience Implications). Padding to an even size is not an option: the output size must equal the verified IR size, and the VP8 header stores the true size.
- **Lossless WebP:** no YUV step; measured exact round trip at all nine odd and even sizes tried, RGB and RGBA (image-webp's own decoder only; libwebp not run for lossless).
- **The test** (C4): a round trip at odd and even sizes on each axis, comparing the last column, the last row and the corner with the source, not only a PSNR. Sizes, at least: 17×17, 16×17, 17×16, 1×2, 2×1, 1×1, 3×5, 33×17, 31×31.

## Corpus row proposal (for `cve-lab`; nothing is written under `corpus/` here)
The trust note's `webp/width-above-16383-truncation/` stays owned by #205. The new row is a bug class, not a CVE; the entry is a positive-path guard.

| Field | Proposal |
|---|---|
| Ledger row | Ref `W21`, WebP, `class-webp-odd-dimension-edge`, status `planned`, `variants: webp`, Source cell: the [WebP container spec](https://developers.google.com/speed/webp/docs/riff_container) (the row is a bug class, not a CVE). The bug class `odd-dimension-edge-loss` is a one-line addition by `cve-lab` (cve-corpus skill: an ADR-free change); none of the listed classes fits |
| Entry | `corpus/image/class-webp-odd-dimension-edge/` or `…-webp/`, whichever of the two directory rules `cve-lab` confirms (`CVE-COVERAGE.md` says one directory per variant; existing entries such as `class-bomb-webp-iccp-1mib` carry no suffix); `cve.toml`, `gen.py`, `input.webp` (`format = "webp"` needs a `.webp` file) |
| Input | a valid inert 17×17 WebP (solid red, a canary in a metadata chunk the default policy drops), generated deterministically |
| `[policy]` | `output_format = "webp"`, `lossless = false` (the default; the flat `[policy]` table added in #226) |
| `expect` | `disarmed`; `must_not_contain` the canary |
| What it proves | once the outcome oracle is wired (it is NOT WIRED today): an odd-sized image is `Disarmed`, not `Rejected` and not a crash, canary absent, budgets held |
| What it cannot prove | edge pixels: the oracle has no pixel check |

The edge evidence is therefore the encoder test, not the corpus (native x86_64, quality 75, method 4, smooth generated patterns; not a proof).

## Owner questions
One question, non-blocking; it gates none of #219, #220 or #209. The lead files it as a `kind:human`, `human:decision` issue.
1. **Does the corpus oracle get an optional pixel check** (for example a `max_edge_error` key), so a corpus entry could assert D5-class defects? Option A (recommended): no; keep the corpus as an outcome oracle and the pixel evidence in the encoder crate's test. Option B: add the key; cost is a schema change, a Pillow comparison in `make cve` and a generator that also writes expected pixels. Waits: nothing.

## Unverified / Open questions
- **Not run:** a wasm32 build of the probe (the shipped artefact runs under V8 and wasmtime; only native x86_64 was run here). The edge test belongs in the encoder crate's gate on the wasm32 artefact too, under C9's runtime-identity comparison.
- **Lossless WebP edges:** image-webp's decoder only; libwebp not run.
- **`image-webp` lossy at even sizes that are not a multiple of 16** (18×18, say) was not run; the only even control there is 16×16. The refusal rule for that encoder is stated for odd sizes only.
- **Versions of the oracles:** Pillow 13.0.0 and libwebp 1.6.0 (printed on the `#` line that opens decoder 2's rows in `results.txt`); a later libwebp may differ in the last bit of rounding, not in the edge behaviour tested.
- **Other qualities and `method` values:** only quality 75, method 4 (defaults). The `target_size` and `target_psnr` search paths were not run.
- **webp-lossy `AnimationEncoder` and the in-house muxer at odd sizes:** not run (the muxer uses stills; offsets are rounded to even there, `x/2`, `y/2`, see the trust note's Animated WebP section).
- **Sizes above 16383 on webp-lossy** are refused by `check_size`; that is the trust note's matrix, not repeated.
- **A hostile pixel pattern at the edge** (checkers, noise): the probe patterns are smooth. Chroma averaging at an edge of noise is lossy by design; no claim is made about it.
- **Upstream `webp-lossy` repository issues** for odd sizes: not searched.

## Commands
`<scratch>` is any empty directory outside the repository; one cargo writer at a time; no `Cargo.lock` or `target/` is written into the repository. Run from the repository root. The first build downloads the pinned crates (add `--offline` once they are cached); `uv` fetches Pillow and numpy for `libwebp_edge.py`.
```
cp -r docs/research/2026-12-06-webp-lossy-odd-size-probes <scratch>/build
cd <scratch>/build
CARGO_TARGET_DIR=<scratch>/target nice -n 19 cargo build --release -j2
CARGO_TARGET_DIR=<scratch>/target-test nice -n 19 cargo test -j2
bash run.sh <scratch>/target/release <scratch>/out > results.txt   # compare with the committed results.txt
```
The four tests: `every_edge_pixel_is_close_to_the_source_at_odd_and_even_sizes` (webp-lossy; each edge region ≤ max(interior error, 4) + 8, interior ≤ 40; a zeroed edge is 100 or more), `a_zeroed_last_row_and_column_would_be_caught` (synthetic), `the_check_catches_image_webp_lossy_at_odd_sizes_and_not_at_even_ones` (the real defect), `image_webp_lossless_is_exact_at_odd_and_even_sizes`. Result: 4 passed.

## Sources
- `webp-lossy` 0.2.0 source from the crates.io registry cache: `src/yuv.rs:1–66`, `src/lib.rs:145–260` (`Config`), `:340–440` (`Picture`, `Output`)
- `image-webp` 0.2.5: as in [the upstream note](2026-12-06-image-webp-lossy-upstream.md)
- Trust note: [2026-12-06-encoder-trust-gate](2026-12-06-encoder-trust-gate.md) (C3, C4, C7, the Animated WebP section)
- CVE corpus skill (manifest keys, the oracle) and `docs/testing/CVE-COVERAGE.md` (curated WebP rows W01–W20)
- Tracker (read-only): #207, #209, #215, #205, #219
