# Rejections

Every outcome that is not `Disarmed`: its code, its key, its exit status and the change that fixes it. A usage error stops before any input is read; a rejection is a verdict about the input or a limit.

!!! warning "Nothing is released yet"
    Codes, exit statuses and keys are the design target until the first release settles them.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm photo.heic -o clean --kind image
    error[unsupported-format]: the input is HEIC, which OpenCDR recognises but does not decode
      change: none in OpenCDR; the sender must send JPEG or PNG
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
        println!("{} {:?}", r.code, r.input_format);
    }
    ```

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
| 2 | Usage error: a bad key or value, a missing `kind`, duplicate names, `quality` or `lossless` set with an output they do not apply to (`png`, `tiff`, or the TIFF `kind = "pages"` implies), or `--or` with `--policy`; names the valid choices and stops before any input is read |
| 3 | `Rejected`: every code below except `internal-error` |
| 4 | `internal-error` |

## Shape

A `Rejected` carries `code`; `key`, the setting that changes it (`none` as a key means no setting changes the outcome); `limit`, its value (or none); `allowed`, for `output-not-available`, the targets that can hold the request; `input_format`, set after identification (for example `heic`); and `reasons`, only for `no-alternative-accepted`: one `position`, `name`, `code`, `key`, `limit`, `allowed` and `change` per alternative. It never repeats input bytes.

## Codes

Until TIFF output ships, `kind = "pages"` is `output-not-available` with `allowed` empty.

| Code | Key | Means | Change |
|---|---|---|---|
| `kind-not-allowed` | `kind` | the identified class differs from the alternative's kind, for example a PDF against `kind = "image"` | a `kind` that matches the input, or a later alternative with it |
| `format-not-allowed` | `input_formats` | the format is not in the alternative's `input_formats` | add it to `input_formats` (`--input-formats`) |
| `unknown-format` | none | identification matched no format it knows | an input from the supported list |
| `unsupported-format` | none (`input_format` names it) | recognised, but OpenCDR has no decoder: HEIC, HEIF, AVIF | none in OpenCDR: the sender must send JPEG or PNG |
| `unsupported-input` | none | a supported format using a feature outside the safe subset (for example JPEG inside TIFF) | the supported list for that format |
| `malformed-input` | none | a recognised format with broken structure | none: the file is broken |
| `pages-not-allowed` | `kind` | several pages, and the kind is not `pages` | `kind = "pages"` with a multi-page output |
| `animation-not-allowed` | `kind` | animated input, and the kind is not `animation` | `kind = "animation"` |
| `dimensions-exceeded`, `pixels-exceeded` | `max_dimensions`, `max_pixels` | a page over its cap under `oversize = reject` | `--oversize fit` or a larger cap |
| `alpha-not-allowed` | `background` | the source has alpha, `channels` has none, and `background = reject` | `--background #RRGGBB` or `--channels rgba` |
| `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` | that cap | a byte cap | a larger value of that key |
| `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | `max_memory`, `max_fuel`, `max_time` | a per-VM memory or CPU cap, or the per-attempt time | a larger value of that key |
| `output-not-available` | `output_format`, or the setting named | the target cannot hold the request | the key, or one of the `allowed` values; empty: none in this release |
| `no-alternative-accepted` | none | every alternative of a list refused | one `change` line per alternative, under its `reasons` entry |
| `invalid-ir` | none | the verifier refused the decoder's output | report the input's format and size |
| `internal-error` (exit 4) | none | a fault in the encoder or host core | report the input's format and size |

## Where next

- [Policy](../policy.md): every key, the alternatives and the `policy.toml` form.
- [Images guide](../guides/images.md): what fit, reject, kinds and pages do to a photo.
- [Quickstart](../quickstart.md): the three commands on every surface.
