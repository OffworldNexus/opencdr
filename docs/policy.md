# Policy

Every key a policy can set, once. A policy is an ordered list of alternatives; a single policy is a list of one.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean --allow image --max-dimensions 2000x2000 --name photo \
        --or --allow image --pages all --output-format tiff --max-output-bytes 4MiB --name scan
    note[matched]: alternative 1 (photo)
    $ echo $?
    0
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    photo = Policy(name="photo", allow={"image"}, max_dimensions=(2000, 2000))
    scan = Policy(name="scan", allow={"image"}, pages="all", output_format="tiff", max_output_bytes="4MiB")
    result = disarm(Path("upload.bin").read_bytes(), [photo, scan])
    print(result.matched.name if result.status == "disarmed" else [(r.position, r.name, r.code) for r in result.reasons])
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const alternatives = [{ name: "photo", allow: ["image"], maxDimensions: [2000, 2000] }, { name: "scan", allow: ["image"], pages: "all", outputFormat: "tiff", maxOutputBytes: "4MiB" }];
    const result = await disarm(await readFile("upload.bin"), alternatives);
    if (result.status === "disarmed") console.log(result.matched.name);
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Format, Kind, Pages, Policy};
    let photo = Policy::builder().name("photo").allow(Kind::Image).max_dimensions(2000, 2000).build()?;
    let scan = Policy::builder().name("scan").allow(Kind::Image).pages(Pages::All).output_format(Format::Tiff).max_output_bytes(4 << 20).build()?;
    let d = disarm(&std::fs::read("upload.bin")?, &[photo, scan])?;
    println!("matched {}", d.matched.name);
    ```

!!! warning "Nothing is released yet"
    Keys, defaults and codes are the design target until the first release settles them.

## One key, one name everywhere

Each key has the same name on the CLI, in `policy.toml`, as a Python keyword (`snake_case`), as a Node option (`camelCase`) and as a Rust builder method ending in `.build()`, which returns `Result<Policy, UsageError>`. Flags override the file. A usage error (an unknown key or value, duplicate names, more than 8 alternatives, `quality` with `png`, `tiff` or `lossless`, `--or` with `--policy`) stops before any input is read, exits `2`, names the valid choices and is not a rejection. `Rejected` and `UsageError` implement `std::error::Error`, so `?` works in the Rust examples. Every cap is finite; frames and pages have no cap of their own.

| Key | CLI | Default | Values | Rejection code |
|---|---|---|---|---|
| `name` | `--name photo` | the 1-based position | text, unique in the list | usage error on duplicates |
| `allow` | `--allow image` | none: every input is refused | `image` | `kind-not-allowed` |
| `max_dimensions` | `--max-dimensions 2000x2000` | generated | `WxH`, the box each page is fitted to | `dimensions-exceeded` under `reject` |
| `max_pixels` | `--max-pixels 4000000` | generated | output pixels of one page | `pixels-exceeded` under `reject` |
| `oversize` | `--oversize fit` | `fit` | `fit`, `reject` | the two codes above |
| `pages` | `--pages all` | `reject` | `reject`; `all` keeps every page, each fitted separately | `pages-not-allowed`; `output-not-available` naming `pages` |
| `animation` | `--animation keep` | `reject` | `reject`; `keep` keeps every frame, fitted to the box | `animation-not-allowed`; `output-not-available` naming `animation` |
| `channels` | `--channels rgba` | `auto` | `auto` (alpha if the source has it, else RGB), `gray`, `gray-alpha`, `rgb`, `rgba` | `output-not-available` (gray with WebP) |
| `bit_depth` | `--bit-depth 16` | `8` | `8`, `16` | `output-not-available` (16 with WebP) |
| `color_space` | `--color-space display-p3` | `srgb` | `srgb`, `display-p3`; reserved: `adobe-rgb`, `rec2020`, `rec2100-pq`, `rec2100-hlg`, `linear-srgb`, `linear-rec2020` (usage error until enabled) | `output-not-available` |
| `tone_mapping` | `--tone-mapping none` | `none` | `none` only; HDR input is refused in this release | `output-not-available` (HDR source, SDR target) |
| `background` | `--background #ffffff` | `#ffffff` | `#RRGGBB`, or `reject` | `alpha-not-allowed` under `reject` |
| `metadata` | `--metadata keep` | `none` | `none`, `keep`, `external` (CLI: with `--metadata-out <file>`) | none |
| `output_format` | `--output-format png` | `webp` (lossy) | `webp`, `png`, `tiff` | `output-not-available` |
| `lossless`, `quality` | `--lossless`, `--quality 85` | `false`, `70` | `lossless` selects lossless WebP; `quality` (1 to 100) is lossy WebP only | usage error with `png` or `tiff` (`lossless`), or with `png`, `tiff` or `lossless` (`quality`) |
| `max_input_bytes`, `max_ir_bytes`, `max_output_bytes` | `--max-input-bytes`, `--max-ir-bytes`, `--max-output-bytes` | generated | size with unit; `max_ir_bytes` bounds pages and frames too | `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` |
| `max_memory`, `max_fuel` | `--max-memory`, `--max-fuel` | generated, per VM | size with unit; `max_fuel` in CPU units, not seconds | `memory-exceeded`, `fuel-exceeded` |
| `max_time` | `--max-time 10s` | generated | wall-clock backstop, per attempt | `time-exceeded` |

## Alternatives in order

Alternatives are tried in order, most preferred first. Each may carry a `name` (default: its 1-based `position`); a list holds 1 to 8 with unique names. Each attempt is a separate pipeline with its own limits, and `max_time` restarts per attempt, so put the cheapest alternative first. The first attempt that ends `Disarmed` wins, and `matched` gives its `position` and `name`. An attempt can refuse after decoding or encoding, for example on output bytes. Fitting counts as accepting: a fitted image is `Disarmed` with `fitted` set. If every attempt refuses, the rejection is `no-alternative-accepted`, with one `reasons` entry per alternative, each with its own change; a list of one returns its own rejection unchanged. On the CLI, flags before the first `--or` form alternative 1, `--or` starts the next, and `--name` names the alternative it sits in. In `policy.toml`, top-level keys without a table are a list of one, each `[[alternative]]` table is one alternative, and the two forms cannot be mixed in one file.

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
allow = ["image"]
max_dimensions = "2000x2000"

[[alternative]]
name = "scan"
allow = ["image"]
pages = "all"
output_format = "tiff"
max_output_bytes = "4MiB"
```

The same `scan` command on `bundle.tif`, a three-page TIFF whose multi-page output needs more than 4 MiB, is refused by both alternatives. Until TIFF output ships, `scan` refuses with `output-not-available` instead.

```console
$ opencdr disarm bundle.tif -o clean --allow image --max-dimensions 2000x2000 --name photo --or --allow image --pages all --output-format tiff --max-output-bytes 4MiB --name scan
error[no-alternative-accepted]: none of the 2 alternatives accepts this input
  1 photo: pages-not-allowed: the input has several pages, pages = reject
    change: --pages all with --output-format tiff, once TIFF output ships
  2 scan: output-bytes-exceeded: the output would exceed 4MiB, max_output_bytes = 4MiB
    change: raise --max-output-bytes on alternative 2 (scan)
```

## Where next

- [Images guide](guides/images.md): what these keys do to a photo, fit or reject, and pages and animation.
- [Rejections](reference/rejections.md): every exit status and code, with the change that fixes it.
