# Policy

Every key a policy can set, once. Leave a key out and it takes its default.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048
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
    clean = disarm(Path("upload.bin").read_bytes(), Policy(allow={"image"}, max_dimensions=(2048, 2048)))
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { allow: ["image"], maxDimensions: [2048, 2048] });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::new().allow(Kind::Image).max_dimensions(2048, 2048);
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Keys, defaults and codes are the design target. `pages`, `channels`, `color_space`, `bit_depth` and `background` are working names and may still change; layouts beyond 8-bit RGB/RGBA and `tiff` output arrive with #128.

## One key, one name everywhere

Each key has the same name and meaning on the CLI, in `policy.toml`, as a Python keyword (`snake_case`), as a Node option (`camelCase`) and as a Rust builder method. Flags override the file. An unknown key or value is a usage error (exit `2`) that names the valid ones. Two keys conflict only when both are set explicitly; defaults never conflict. Every cap is finite.

| Key | CLI | Default | Values | Rejection code |
|---|---|---|---|---|
| `allow` | `--allow image` | none: every input is refused | `image` | `kind-not-allowed` |
| `max_dimensions` | `--max-dimensions 2048x2048` | generated | `WIDTHxHEIGHT`, the box each still or frame is fitted to | `dimensions-exceeded` under `reject` |
| `max_pixels` | `--max-pixels 4194304` | generated | output pixels of a still image | `pixels-exceeded` under `reject` |
| `oversize` | `--oversize fit` | `fit` | `fit` (downscale, keep aspect ratio, never upscale), `reject` | the two codes above |
| `animation` | `--animation keep` | `reject` | `reject`; `keep` fits every frame, with no frame cap | `animation-not-allowed` |
| `pages` | `--pages all` | `single` | `single` (first page); `all` (each page fitted; TIFF output only) | `output-not-available` |
| `channels` | `--channels rgba` | `auto` | `auto` (alpha only if the source has it), `gray`, `gray-alpha`, `rgb`, `rgba` | `output-not-available` |
| `color_space` | `--color-space display-p3` | `srgb` | `srgb`, `display-p3` | `output-not-available` when the output cannot carry the space |
| `bit_depth` | `--bit-depth 16` | `8` | `8`, `16` (PNG and TIFF only) | `output-not-available` |
| `background` | `--background #ffffff` | white | `#RRGGBB`, used where the output has no alpha | none |
| `metadata` | `--metadata keep` | `none` | `none`, `keep`, `external` (CLI: `--metadata-out <file>`) | none |
| `output_format` | `--output-format png` | `webp` (lossy) | `webp`, `png`, `tiff` | `output-not-available` |
| `lossless` | `--lossless` | `false` | `true` selects lossless WebP | usage error with `png` or `tiff` |
| `quality` | `--quality 85` | `70` | `1` to `100`, lossy WebP only | usage error with `png`, `tiff` or `lossless` |
| `max_input_bytes` | `--max-input-bytes 64MiB` | generated | size with unit | `input-bytes-exceeded` |
| `max_ir_bytes` | `--max-ir-bytes 512MiB` | generated | size with unit | `ir-bytes-exceeded` |
| `max_output_bytes` | `--max-output-bytes 64MiB` | generated | size with unit | `output-bytes-exceeded` |
| `max_memory` | `--max-memory 256MiB` | generated, per VM | size with unit | `memory-exceeded` |
| `max_fuel` | `--max-fuel <units>` | generated, per VM | CPU units, not seconds | `fuel-exceeded` |
| `max_time` | `--max-time 10s` | generated | wall-clock backstop per document | `time-exceeded` |

## Refuse instead of fit

Too large is fitted by default ([Images](guides/images.md)). Set `--oversize reject` to refuse it instead:

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048 --oversize reject
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: --oversize fit or a larger --max-dimensions
$ echo $?
3
```

## Where the keys apply

```mermaid
flowchart LR
  in["input"] --> dec["decoder VM"] --> ver{{"verifier"}} --> enc["encoder VM"] --> out["Disarmed: a fresh file"]
  pol["policy keys"] -.-> dec
  pol -.-> enc
  dec -. "Rejected(code, key, limit)" .-> rej["Rejected"]
  ver -. "invalid-ir" .-> rej
```

## Rejections and exit status

Exit `0` is `Disarmed`, `2` a usage error, `3` a rejection and `4` an `internal-error`. A `Rejected` carries its code, the `key` that changes it and its `limit`; it never repeats input bytes. A combination the output cannot hold, such as 16-bit depth with WebP (WebP is 8-bit; PNG and TIFF hold 16), is `output-not-available` naming the key.

| Code | Means | Change |
|---|---|---|
| `kind-not-allowed` | the identified kind is not in `allow` | `--allow <kind>` |
| `unknown-format` | no supported format matched | an input from the supported list |
| `unsupported-input` | a recognised format, outside the safe subset | the supported list for that format |
| `malformed-input` | a recognised format with broken structure | none: the file is broken |
| `dimensions-exceeded`, `pixels-exceeded` | over the cap under `oversize = reject` | `--oversize fit` or a larger cap |
| `animation-not-allowed` | animated input, `animation = reject` | `--animation keep` |
| `output-not-available` | the output format cannot hold the request | the key it names |
| `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` | a size cap | a larger value of that key |
| `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | a per-VM memory, CPU or time cap | a larger `max_memory`, `max_fuel` or `max_time` |
| `invalid-ir` | the verifier refused what the decoder emitted | report the input's format and size |
| `internal-error` | a fault in the encoder or host core | report the input's format and size |

Setting `quality` with `png`, `tiff` or `lossless` is a usage error (exit `2`) that names the conflict.

## Where next

- [Images guide](guides/images.md): what these keys do to a photo, fit or reject.
- [Quickstart](quickstart.md): the three commands on every surface, and the result each returns.
- [Resources](reference/resources.md): what memory and fuel each image size costs.
