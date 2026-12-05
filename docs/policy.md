# Policy

Every key a policy can set, once. A policy is an ordered list of alternatives; a single policy is a list of one.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean --allow image --max-dimensions 2000x2000 --name photo --or --allow image --pages all --output-format tiff --max-output-bytes 4MiB --name scan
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
    print(result.matched.name if result.status == "disarmed" else [(r.index, r.name, r.code) for r in result.reasons])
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
    use opencdr::{disarm, Format, Kind, Pages, Policy};
    let photo = Policy::new().name("photo").allow(Kind::Image).max_dimensions(2000, 2000);
    let scan = Policy::new().name("scan").allow(Kind::Image).pages(Pages::All).output_format(Format::Tiff).max_output_bytes(4 << 20);
    match disarm(&std::fs::read("upload.bin").expect("readable"), &[photo, scan]) {
        Ok(d) => println!("matched {}", d.matched.name),
        Err(r) => eprintln!("{}", r.code),
    }
    ```

!!! warning "Nothing is released yet"
    Keys, defaults, codes and alternatives are the design target. `--or`, `--name`, `[[alternative]]`, `name`, `matched`, `reasons`, `pages`, `channels`, `color_space`, `bit_depth` and `background` are working names pending ADR amendment #128 and may still change; greyscale and 16-bit output arrive with #128 too.

## One key, one name everywhere

Each key has the same name on the CLI, in `policy.toml`, as a Python keyword (`snake_case`), as a Node option (`camelCase`) and as a Rust builder method. Flags override the file. An unknown key or value is a usage error (exit `2`) that names the valid ones. Two keys conflict only when both are set explicitly. Every cap is finite; frames and pages have no cap of their own and are bounded by fuel, memory, IR and output bytes.

| Key | CLI | Default | Values | Rejection code |
|---|---|---|---|---|
| `allow` | `--allow image` | none: every input is refused | `image` | `kind-not-allowed` |
| `max_dimensions` | `--max-dimensions 2000x2000` | generated | `WIDTHxHEIGHT`, the box each still image or frame is fitted to | `dimensions-exceeded` under `reject` |
| `max_pixels` | `--max-pixels 4000000` | generated | output pixels of a still image | `pixels-exceeded` under `reject` |
| `oversize` | `--oversize fit` | `fit` | `fit` (downscale, keep aspect ratio, never upscale), `reject` | the two codes above |
| `animation` | `--animation keep` | `reject` | `reject`; `keep` writes animated WebP (default output) or animated PNG (`--output-format png`) | `animation-not-allowed`; `output-not-available` naming `animation` (TIFF output) |
| `pages` | `--pages all` | `reject` | `reject`; `all` fits each page into a multi-page TIFF, the only multi-page output in M1 | `pages-not-allowed`; `output-not-available` naming `pages` |
| `channels` | `--channels rgba` | `auto` | `auto` (alpha only if the source has it), `gray`, `gray-alpha`, `rgb`, `rgba` | `output-not-available` |
| `color_space` | `--color-space display-p3` | `srgb` | `srgb`, `display-p3` | `output-not-available` when the output cannot carry the space |
| `bit_depth` | `--bit-depth 16` | `8` | `8`, `16` (PNG and TIFF only) | `output-not-available` |
| `background` | `--background #ffffff` | white | `#RRGGBB`, used where the output has no alpha | none |
| `metadata` | `--metadata keep` | `none` | `none`, `keep`, `external` (CLI: `--metadata-out <file>`) | none |
| `output_format` | `--output-format png` | `webp` (lossy) | `webp`, `png`, `tiff` | `output-not-available` |
| `lossless`, `quality` | `--lossless`, `--quality 85` | `false`, `70` | `lossless` selects lossless WebP; `quality` (1 to 100) applies to lossy WebP only | usage error: `lossless` with `png` or `tiff`; `quality` with `png`, `tiff` or `lossless` |
| `max_input_bytes`, `max_ir_bytes`, `max_output_bytes` | `--max-output-bytes 4MiB` | generated | size with unit | `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` |
| `max_memory`, `max_fuel` | `--max-memory 256MiB` | generated, per VM | size with unit; `max_fuel` in CPU units, not seconds | `memory-exceeded`, `fuel-exceeded` |
| `max_time` | `--max-time 10s` | generated | wall-clock backstop per document | `time-exceeded` |

## Alternatives in order

Alternatives are tried in preference order, and each may carry a `name` (default: its position). The first alternative whose outcome accepts it (fitting counts as accepting; the result then reports `fitted`) is applied, and `Disarmed` carries `matched` with its position and name. An alternative can still refuse after decoding or encoding, for example on output bytes. If none accepts, the rejection is `no-alternative-accepted`, with one reason per alternative in `reasons`; a list of one returns its own rejection unwrapped. `disarm` takes one policy or a list of policies (Rust: `&Policy` or `&[Policy]`). In `policy.toml` each alternative is an `[[alternative]]` table, and top-level keys without a table are a list of one; the `scan` table sets `max_output_bytes = "4MiB"`. A three-page TIFF whose multi-page output needs more than 4 MiB is refused by both (example below).

```mermaid
flowchart LR
  in["input"] --> a1{"alternative 1 outcome:<br/>accepts it?"}
  a1 -- "yes" --> ok["Disarmed(matched)"]
  a1 -- "no, refused on decode, encode or output" --> a2{"alternative 2 outcome:<br/>accepts it?"}
  a2 -- "yes" --> ok
  a2 -- "no" --> none["Rejected(no-alternative-accepted)<br/>one reason per alternative"]
```

```console
$ opencdr disarm bundle.tif -o clean --allow image --max-dimensions 2000x2000 --name photo --or --allow image --pages all --output-format tiff --max-output-bytes 4MiB --name scan
error[no-alternative-accepted]: none of the 2 alternatives accepts this input
  1 photo: pages-not-allowed: the input has 3 pages, pages = reject
  2 scan: output-bytes-exceeded: the output would exceed 4MiB, max_output_bytes = 4MiB
  change: raise --max-output-bytes on alternative 2 (scan)
```

## Rejections and exit status

Exit `0` is `Disarmed` (with `matched`), `2` a usage error, `3` a rejection (every code except `internal-error`, including `no-alternative-accepted`) and `4` an `internal-error`. A `Rejected` carries its code, the `key` that changes it and its `limit`; `no-alternative-accepted` also carries `reasons`, one entry per alternative with its `index`, `name`, `code`, `key` and `limit`. It never repeats input bytes. A combination the output cannot hold, such as 16-bit depth with WebP (WebP is 8-bit; PNG and TIFF hold 16), is `output-not-available` naming the key.

| Code | Means | Change |
|---|---|---|
| `kind-not-allowed` | the identified kind is not in `allow` | `--allow <kind>` |
| `unknown-format`, `unsupported-input`, `malformed-input` | no format matched, a recognised one is outside the safe subset, or its structure is broken | the supported list; a broken file has no fix |
| `pages-not-allowed` | a multi-page input under `pages = reject` | `--pages all` |
| `dimensions-exceeded`, `pixels-exceeded` | over the cap under `oversize = reject` | `--oversize fit` or a larger cap |
| `animation-not-allowed` | animated input under `animation = reject` | `--animation keep` |
| `output-not-available` | the output cannot hold the request | the key it names |
| `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` | a size cap | a larger value of that key |
| `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | a per-VM memory, CPU or time cap | a larger `max_memory`, `max_fuel` or `max_time` |
| `no-alternative-accepted` | no alternative accepted the input | one reason per alternative, as above |
| `invalid-ir` (exit 3) | the verifier refused the decoder's output | report the input's format and size |
| `internal-error` (exit 4) | a fault in the encoder or host core | report the input's format and size |

## Where next

- [Images guide](guides/images.md): what these keys do to a photo, fit or reject, and pages and animation.
- [Quickstart](quickstart.md): the three commands on every surface, and the result each returns.
- [Resources](reference/resources.md): what memory and fuel each image size costs.
