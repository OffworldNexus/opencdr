# Rejections

Every outcome that is not `Disarmed`: its code, its key, its exit status and the change that fixes it. A usage error stops before any input is read; a rejection is a verdict about the input or a limit.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm photo.heic -o clean --kind image
    error[unsupported-format]: the input is heic, which OpenCDR recognises but does not read yet
      change: ask the sender for a JPEG or PNG copy; on an iPhone, choose "Most Compatible"; no OpenCDR setting changes this
    $ echo $?
    3
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    result = disarm(Path("photo.heic").read_bytes(), Policy(kind="image"))
    if result.status == "rejected": print(result.code, result.input_format)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const result = await disarm(await readFile("photo.heic"), { kind: "image" });
    if (result.status === "rejected") console.log(result.code, result.inputFormat);
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().kind(Kind::Image).build()?;
    if let Err(r) = disarm(&std::fs::read("photo.heic")?, &policy) {
        println!("{} {:?}", r.code(), r.input_format());
    }
    ```

!!! warning "Nothing is released yet"
    Codes, exit statuses and keys are the design target until the first release settles them.

```mermaid
flowchart LR
  req["disarm request"] --> use["usage error: exit 2<br/>no input read"]
  req --> run["attempts"]
  run -- "Disarmed" --> ok["exit 0"]
  run -- "refused" --> rej["Rejected: exit 3"]
  run -- "internal fault" --> int["internal-error: exit 4"]
```

## Exit status

| Exit | Meaning |
|---|---|
| 0 | `Disarmed`: the fresh file was written |
| 1 | `I/O error`: the input or the output could not be read or written, a missing or unreadable input file or `--policy` file included (`error[io]`); nothing was replaced |
| 2 | Usage error: a bad key or value, an existing `-o` file without `--force`, a missing `kind`, duplicate names, `quality` set explicitly with `png`, `tiff` or `lossless` (the TIFF `kind = "pages"` implies included), `lossless` with any output but `webp`, `max_output_bytes` above 4 GiB with a TIFF output, `keep` or `external` metadata without `metadata_groups` (or groups with `none`), an empty or repeated group, or `--or` with `--policy`; names the valid choices and stops before any input is read |
| 3 | `Rejected`: every code below except `internal-error` |
| 4 | `internal-error` |

```console
$ opencdr disarm upload.bin -o clean.png --kind image --quality 85 --output-format png
error[usage]: quality: quality applies to lossy WebP and JPEG, not this output; valid: webp (lossy), jpeg
$ echo $?
2
```

## Shape

A `Rejected` carries `code`; `key`, the setting that changes it (`none` as a key means no setting changes the outcome); `limit`, its value (or none); `allowed`, for `output-not-available`, the values that would succeed (`output_format` targets; `tone_mapping` accepts only `none` in 0.1.x, so its reserved values are usage errors, not rejections); `input_format`, set after identification (for example `heic`); and `reasons`, only for `no-alternative-accepted`: one `position`, `name`, `code`, `key`, `limit`, `allowed` and `change` per alternative. It never repeats input bytes.

## Codes

Until the in-house TIFF writer passes its trust gate, `kind = "pages"` is `output-not-available` with `allowed` empty.

| Code | Key | Means | Change |
|---|---|---|---|
| `kind-not-allowed` | `kind` | the identified class differs from the alternative's kind, for example a PDF against `kind = "image"` | a `kind` that matches the input, or a later alternative with it |
| `format-not-allowed` | `input_formats` | the format is not in the alternative's `input_formats` | add it to `input_formats` (`--input-formats`) |
| `unknown-format` | none | identification matched no format it knows | an input from the supported list |
| `unsupported-format` | none (`input_format` names it) | recognised, but OpenCDR has no decoder: HEIC, HEIF, AVIF | none in OpenCDR: the sender must send JPEG or PNG |
| `unsupported-format` | none (`input_format: raw`) | camera RAW found by the TIFF decoder's RAW markers (DNG, NEF, ARW…, `input_format: raw`); vendor-magic RAW (CR2, CRW, CR3, ORF, RW2, RAF, MRW, X3F) is named by its own format | a JPEG or PNG export of the photo; RAW is not accepted in any format |
| `unsupported-input` | none | a supported format using a feature outside the safe subset (for example JPEG inside TIFF) | the supported list for that format |
| `unsupported-color` | none | the input declares a colour description OpenCDR does not convert: an ICC profile off the allow-list, a `cICP` tuple outside the accept table, other `gAMA` or `cHRM`, a BMP calibrated or linked profile; in 0.1.x also PQ (`cICP` 9/16) or HLG (9/18) input, which is refused whatever the target; a gain-map (Ultra HDR) JPEG is read as its SDR base image, not refused; fixed text, never profile bytes or names | re-export as sRGB; PQ or HLG input is refused in 0.1.x |
| `malformed-input` | none | a recognised format with broken structure | none: the file is broken |
| `memory-type-refused` | none | a guest module declares a memory the host refuses (shared, 64-bit or module-defined), refused at instantiation on every host before the guest runs; not caused by the input bytes; a typed `Rejected` (exit 3) | none; report the OpenCDR version |
| `pages-not-allowed` | `kind` | several pages, and the kind is not `pages` | `kind = "pages"` with a multi-page output (TIFF, once its writer passes its gate) |
| `animation-not-allowed` | `kind` | animated input, and the kind is not `animation` | `kind = "animation"` |
| `dimensions-exceeded`, `pixels-exceeded` | `max_dimensions`, `max_pixels` | a page over its box under `oversize = reject`; `limit` is the side that applied, and the reason names its source when it is a target's side limit (e.g. "lossy WebP side limit") | when no target side limit applied: `--oversize fit`, or a larger `--max-dimensions` (`--max-pixels` for `pixels-exceeded`); when one did: `--oversize fit` or another `--output-format`, never a larger box |
| `alpha-not-allowed` | `background` | the source has alpha, `channels` has none, and `background = reject` | `--background #RRGGBB` or `--channels rgba` |
| `input-bytes-exceeded`, `ir-bytes-exceeded` | that cap | a byte cap | a larger value of that key |
| `output-bytes-exceeded` | `max_output_bytes` | the output is over its cap; at a TIFF target's classic ceiling (4,293,918,720 bytes) the reason says so, and `limit` is that value | a larger `max_output_bytes`; a TIFF output takes at most 4 GiB − 1 MiB, so at the ceiling, another `output_format` |
| `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | `max_memory`, `max_fuel`, `max_time` | a per-VM memory or CPU cap, or the per-attempt time | a larger value of that key |
| `output-not-available` | `output_format`, or the setting named | the target cannot hold the request; `allowed` lists the values that would succeed, empty until a trust gate passes | the key, or one of the `allowed` values; with `allowed` empty: none in this release |
| `no-alternative-accepted` | none | every alternative of a list refused | one `change` line per alternative, under its `reasons` entry |
| `invalid-ir` | none | the verifier refused the decoder's output | report the input's format and size |
| `internal-error` (exit 4) | none | a fault in the encoder or host core | report the input's format and size |

## Where next

- [Policy](../policy.md): every key, the alternatives and the `policy.toml` form.
- [Images guide](../guides/images.md): what fit, reject, kinds and pages do to a photo.
- [Quickstart](../quickstart.md): the three commands on every surface.
