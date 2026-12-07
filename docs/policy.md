# Policy

Every key a policy can set, once. A policy is an ordered list of alternatives; a single policy is a list of one, and each alternative names the `kind` of result it accepts.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.png --kind image --max-dimensions 2000x2000 --name photo \
        --or --kind pages --output-format tiff --max-output-bytes 4MiB --name scan
    ok[disarmed]: wrote 2000x1500 png, 100,917 bytes, to the output file
    note[matched]: alternative 1 (photo)
    note[fitted]: a page was fitted to its box; written at 2000x1500
    note[output]: default output format: png (webp is not offered in this build)
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Engine, Policy
    photo = Policy(name="photo", kind="image", max_dimensions=(2000, 2000))
    scan = Policy(name="scan", kind="pages", output_format="tiff", max_output_bytes="4MiB")
    result = Engine().disarm(Path("upload.bin").read_bytes(), [photo, scan])
    print(result.matched.name if result.status == "disarmed" else [(r.position, r.name, r.code) for r in result.reasons])
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { Engine } from "opencdr";
    import { readFile } from "node:fs/promises";
    const alternatives = [{ name: "photo", kind: "image", maxDimensions: [2000, 2000] }, { name: "scan", kind: "pages", outputFormat: "tiff", maxOutputBytes: "4MiB" }];
    const result = await new Engine().disarm(await readFile("upload.bin"), alternatives);
    if (result.status === "disarmed") console.log(result.matched.name);
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Format, Kind, Policy};
    let photo = Policy::builder().name("photo").kind(Kind::Image).max_dimensions(2000, 2000).build()?;
    let scan = Policy::builder().name("scan").kind(Kind::Pages).output_format(Format::Tiff).max_output_bytes(4 << 20).build()?;
    let d = disarm(&std::fs::read("upload.bin")?, &[photo, scan])?;
    println!("matched {}", d.matched.name());
    ```

!!! warning "Nothing is released yet"
    Keys, defaults and codes are the design target until the first release settles them.

## One key, one name everywhere

Each key has the same name on the CLI, in `policy.toml`, as a Python keyword (`snake_case`, the only spelling Python reads), as a Node option (`camelCase`, the only spelling Node reads) and as a Rust builder method ending in `.build()` (`Result<Policy, UsageError>`). Flags override the file. A usage error (an unknown key or value, a missing `kind`, duplicate names, more than 8 alternatives, `quality` set explicitly with `png`, `tiff` or `lossless` (or the TIFF that `kind = "pages"` implies), `lossless` with any output but `webp`, `max_output_bytes` above 4 GiB with a TIFF output, `keep` or `external` metadata without `metadata_groups`, `metadata_groups` with `metadata = "none"`, an empty or repeated group, `--or` with `--policy`) stops before any input is read, exits `2`, names the valid choices and is not a rejection. `Rejected` and `UsageError` implement `std::error::Error`, so `?` works in the Rust examples. Every cap is finite; frames and pages have no cap of their own.

| Key | CLI | Default | Values | Rejection code (key) |
|---|---|---|---|---|
| `name` | `--name photo` | the 1-based position | text, unique in the list | usage error on duplicates |
| `kind` | `--kind image` | none: required | `image` (one still), `pages` (every page, multi-page output), `animation` (every frame, animated output); a still under `animation` is written as a one-frame WebP or PNG, under `pages` as a one-page TIFF; more kinds later | `kind-not-allowed`, `pages-not-allowed`, `animation-not-allowed` (`kind`) |
| `input_formats` | `--input-formats png,jpeg` | every format the kind supports | `png`, `jpeg`, `gif`, `webp`, `bmp`, `tiff` | `format-not-allowed` (`input_formats`) |
| `max_dimensions` | `--max-dimensions 2000x2000` | generated | `WxH`, the box each page is fitted to; a page's frames share its size; never above the target's side limit (16,383 lossy WebP, 16,384 lossless WebP, 65,535 otherwise), so a larger box is fitted to that limit | `dimensions-exceeded` under `reject` (`limit` is the side that applied) |
| `max_pixels` | `--max-pixels 4000000` | generated | output pixels of one page | `pixels-exceeded` under `reject` |
| `oversize` | `--oversize fit` | `fit` | `fit`, `reject` | the two codes above |
| `channels` | `--channels rgba` | `auto` | `auto` (alpha if the source has it and the target holds it, else RGB; JPEG is RGB, alpha composited onto `background`), `gray`, `gray-alpha`, `rgb`, `rgba` | `output-not-available` (`gray`, `gray-alpha` with WebP; `rgba`, `gray-alpha` with JPEG) |
| `bit_depth` | `--bit-depth 16` | `8` | `8`, `16` | `output-not-available` (16 with WebP or JPEG; 16 with PNG or TIFF is offered only after its 16-bit decode test, TIFF also after its writer's gate; change: an offered output at 8 bits, `--bit-depth 8` where that output is offered) |
| `color_space` | `--color-space display-p3` | `srgb` | `srgb`, `display-p3` (enabled in 0.1.x); reserved: `adobe-rgb`, `rec2020`, `rec2100-pq`, `rec2100-hlg`, `linear-srgb`, `linear-rec2020` (usage error until enabled) | `output-not-available`; PQ or HLG input is `unsupported-color` whatever the target |
| `tone_mapping` | `--tone-mapping none` | `none` in 0.1.x (`bt2408` is the default once HDR is enabled) | `none` only in 0.1.x; `bt2408`, `reinhard` and `clip` are reserved in 0.1.x, and the error names `none` as the enabled value | usage error, exit 2, for `bt2408`, `reinhard` or `clip` (`valid: [none]`); no `tone_mapping_applied` is reported in 0.1.x |
| `background` | `--background #ffffff` | `#ffffff` | `#RRGGBB`, or `reject` | `alpha-not-allowed` under `reject` |
| `metadata` | `--metadata keep` | `none` | `none`, `keep`; `external` is refused in this release (`output-not-available`, `key: metadata`) | none |
| `metadata_groups` | `--metadata-groups camera,gps` | empty | comma list, each group once: `camera` (make, model), `lens` (model), `author` (artist, copyright, description), `capture-time` (time, UTC offset), `exposure` (exposure time, f-number, ISO, focal length), `gps` (position, altitude); `keep` writes only the named groups | usage error (`key: metadata_groups`): `keep` or `external` without groups, groups with `metadata = "none"`, an empty or repeated group |
| `output_format` | `--output-format png` | the first of `webp`, `png`, `jpeg`, `tiff` that this build offers and that holds the kind (this build offers `png`, so an image or animation is PNG; pages have none offered yet, so they keep `tiff`) | `webp` (lossy; animated for `animation`), `png`, `jpeg` (baseline, still only, 8-bit `gray` or `rgb`, no alpha, no animation, no pages), `tiff` (multi-page, in-house writer); each offered only once its encoder passes its trust gate. Lossy WebP is offered only once `webp-lossy` passes its trust gate; until the gate passes it is `output-not-available` | `output-not-available` (`key: output_format`, `allowed` empty until a gate passes; also when the output cannot hold the `kind`) |
| `lossless`, `quality` | `--lossless`, `--quality 85` | `false`, `70` (`75` for JPEG) | `lossless` selects lossless WebP (`image-webp`), offered only once that encoder passes its trust gate, else `output-not-available`; `quality` 1 to 100 applies to lossy WebP (offered only once `webp-lossy` passes its gate, `output-not-available` until then) and JPEG (IJG scale); scales are encoder-specific, so `Disarmed.encoder` names the encoder and its version | usage error: `quality` with `png`, `tiff` or `lossless` (the TIFF `kind = "pages"` implies included); `lossless` with any output but `webp` |
| `max_input_bytes`, `max_ir_bytes`, `max_output_bytes` | `--max-input-bytes`, `--max-ir-bytes`, `--max-output-bytes` | generated (see [Resources](reference/resources.md)) | size with unit; `max_ir_bytes` bounds pages and frames too; with a TIFF output (explicit, or implied by `kind = "pages"`) `max_output_bytes` above 4 GiB is a usage error, and a TIFF target applies at most 4 GiB − 1 MiB (4,293,918,720) | `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` (at the TIFF ceiling: another `output_format`) |
| `max_memory`, `max_fuel`, `max_time` | `--max-memory`, `--max-fuel`, `--max-time 10s` | generated from the model (see [Resources](reference/resources.md)); memory and fuel per VM, time per attempt | size with unit; `max_fuel` in CPU units, not seconds; `max_time` is a wall-clock backstop | `memory-exceeded`, `fuel-exceeded`, `time-exceeded` |

## Alternatives in order

Alternatives are tried in order, most specific first: a still goes to the first alternative that can hold it, so `kind = "image"` comes before `kind = "pages"`. Each may carry a `name` (default: its 1-based `position`); a list holds 1 to 8 with unique names. Each attempt is a separate pipeline with its own limits, and `max_time` restarts per attempt. Order is by specificity, never by cost: a still fits `image`, `animation` and `pages`, so `kind = "image"` goes first; an `animation` alternative placed earlier takes every still. The first attempt that ends `Disarmed` wins, and `matched` gives its `position` and `name`. An attempt can refuse after decoding or encoding, for example on output bytes. Fitting counts as accepting: a fitted image is `Disarmed` with `fitted` set. If every attempt refuses, the rejection is `no-alternative-accepted`, with one `reasons` entry per alternative, each with its own change; a list of one returns its own rejection unchanged. On the CLI, flags before the first `--or` form alternative 1, `--or` starts the next, and `--name` names the alternative it sits in. In `policy.toml`, top-level keys without a table are a list of one, each `[[alternative]]` table is one alternative, and the two forms cannot be mixed in one file.

```mermaid
flowchart LR
  a1{"input: alternative 1 outcome,<br/>accepts it?"}
  a1 -- "yes" --> ok["Disarmed(matched)"]
  a1 -- "no: refused on decode, encode or output" --> a2{"alternative 2 outcome:<br/>accepts it?"}
  a2 -- "yes" --> ok
  a2 -- "no" --> none["Rejected(no-alternative-accepted)<br/>one reason per alternative"]
```

```toml
[[alternative]]
name = "photo"
kind = "image"
max_dimensions = "2000x2000"
input_formats = ["png", "jpeg", "gif", "webp", "bmp"]   # TIFF is refused: format-not-allowed

[[alternative]]
name = "scan"
kind = "pages"
output_format = "tiff"
max_output_bytes = "4MiB"
```

The same `scan` command on `bundle.tif`, a three-page TIFF, is refused by both alternatives. The in-house TIFF writer has not passed its trust gate, so `scan` is `output-not-available` in this release.

```console
$ opencdr disarm bundle.tif -o clean --kind image --max-dimensions 2000x2000 --name photo --or --kind pages --output-format tiff --max-output-bytes 4MiB --name scan
error[no-alternative-accepted]: none of the 2 alternatives accepts this input
  1 photo: pages-not-allowed: the input has several pages, kind = image
    change: kind = "pages" with a multi-page output (TIFF, once its writer passes its gate)
  2 scan: output-not-available: output_format tiff is not available in this release
    change: none in this release: the in-house TIFF writer has not passed its trust gate
```

## Where next

- [Images guide](guides/images.md): what these keys do to a photo, fit or reject, and kinds.
- [Rejections](reference/rejections.md): every exit status and code, with the change that fixes it.
