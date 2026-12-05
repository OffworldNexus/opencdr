# Policy

Every key a policy can set, once. Leave a key out and it takes its safest default.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048 --oversize fit
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    policy = Policy(allow={"image"}, max_dimensions=(2048, 2048), oversize="fit")
    clean = disarm(Path("upload.bin").read_bytes(), policy)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { allow: ["image"], maxDimensions: [2048, 2048], oversize: "fit" });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    use opencdr::{disarm, Kind, Oversize, Policy};
    let policy = Policy::new().allow(Kind::Image).max_dimensions(2048, 2048).oversize(Oversize::Fit);
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Key names, defaults, values and codes are the design target. Treat them as illustrative until the first release settles them.

## One key, four spellings

Names and meaning are identical on every surface. Each host uses its native value type: Rust takes bytes and a `Duration`, Python and Node take strings such as `"256MiB"`. `max_ir_bytes` and `max_output_bytes` are spelled like `max_input_bytes`.

| Key | CLI | Python | Node | Rust |
|---|---|---|---|---|
| Accepted kinds | `--allow image` | `allow={"image"}` | `allow: ["image"]` | `.allow(Kind::Image)` |
| Width and height | `--max-dimensions 2048x2048` | `max_dimensions=(2048, 2048)` | `maxDimensions: [2048, 2048]` | `.max_dimensions(2048, 2048)` |
| Pixel count | `--max-pixels 4194304` | `max_pixels=4194304` | `maxPixels: 4194304` | `.max_pixels(4194304)` |
| Too big: refuse or fit | `--oversize fit` | `oversize="fit"` | `oversize: "fit"` | `.oversize(Oversize::Fit)` |
| Frames in animations | `--max-frames 1` | `max_frames=1` | `maxFrames: 1` | `.max_frames(1)` |
| Metadata | `--metadata keep` | `metadata="keep"` | `metadata: "keep"` | `.metadata(Metadata::Keep)` |
| Input bytes | `--max-input-bytes 64MiB` | `max_input_bytes="64MiB"` | `maxInputBytes: "64MiB"` | `.max_input_bytes(64 << 20)` |
| Memory, per VM | `--max-memory 256MiB` | `max_memory="256MiB"` | `maxMemory: "256MiB"` | `.max_memory(256 << 20)` |
| Time | `--max-time 10s` | `max_time="10s"` | `maxTime: "10s"` | `.max_time(Duration::from_secs(10))` |
| Output format | `--output-format png` | `output_format="png"` | `outputFormat: "png"` | `.output_format(Format::Png)` |

## Defaults and rejection codes

| Key | Safest default | Values | Rejection code |
|---|---|---|---|
| `allow` | none: every input is rejected | `image` | `kind-not-allowed` |
| `max_dimensions` | finite | `WIDTHxHEIGHT`, positive integers | `dimensions-exceeded` |
| `max_pixels` | finite | positive integer | `pixels-exceeded` |
| `oversize` | `reject` | `reject`, or `fit` (downscale, keep aspect ratio) | the cap's code, under `reject` only |
| `max_frames` | finite | frame count | `frames-exceeded` |
| `metadata` | `none` | `none`, `keep`, `external` | none; an unknown value is a usage error |
| `max_input_bytes` | finite | size with unit | `input-bytes-exceeded` |
| `max_ir_bytes` | finite, from the resource model | size with unit | `ir-bytes-exceeded` |
| `max_output_bytes` | finite | size with unit | `output-bytes-exceeded` |
| `max_memory` | finite, from the resource model; per VM | size with unit | `memory-exceeded` |
| `max_time` | finite | duration with unit | `time-exceeded` |
| `output_format` | `webp` | a target name; the selectable set is pending | `output-not-available` |

Every cap is finite; there is no unlimited value. To allow more, give a larger one. `oversize` applies to the dimension and pixel caps. `max_time` is one key with one rejection code on every host; how Node meters it is pending.

```mermaid
flowchart LR
  pol["policy keys"] --> dec["decode: kind, dimensions, memory, time"]
  dec --> ver["verify: IR bytes, frames"]
  ver --> enc["encode: output bytes, output_format"]
  enc --> ok["Disarmed"]
  dec -. "cap reached" .-> rej["Rejected(code)"]
  ver -. "cap reached" .-> rej
  enc -. "cap reached" .-> rej
```

`output_format` picks the target. The file extension does not: `-o clean.png` still writes WebP. Which targets can be chosen, and whether WebP output is lossy or lossless, is pending; `png` is illustrative.

## Exit status and refusals

| Code | Exit | Raised when |
|---|---|---|
| `usage` | 2 | an unknown option name or value; the valid values are listed |
| any key code above | 3 | a cap was reached, or the input was refused |
| `unknown-format`, `malformed-input` | 3 | the file is not a supported kind, or its structure is broken |
| `invalid-ir` | 3 | the verifier refused what the decoder emitted; no policy key sets it |
| (Disarmed) | 0 | the fresh file was written |

An unknown value names the valid ones and exits `2`:

```console
$ opencdr disarm upload.bin -o clean.webp --metadata keep-all
error[usage]: unknown metadata value "keep-all", valid values: none, keep, external
```

A rejection names the code, the limit and its value, and the setting to change. It never repeats bytes from the file:

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: raise --max-dimensions to 4000x3000 or more, or add --oversize fit
```

## Where next

- [Images guide](guides/images.md): what these keys do to a photo, fit or reject.
- [Quickstart](quickstart.md): the three commands on every surface.
