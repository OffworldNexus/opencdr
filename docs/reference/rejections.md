# Rejections

Every outcome that is not `Disarmed`: its code, its exit status and the change that fixes it. A usage error stops before any input is read; a rejection is a verdict about the input or a limit.

!!! warning "Nothing is released yet"
    Codes, exit statuses and keys are the design target until the first release settles them.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm photo.heic -o clean --allow image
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
    result = disarm(Path("photo.heic").read_bytes(), Policy(allow={"image"}))
    if result.status == "rejected": print(result.code, result.input_format)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const result = await disarm(await readFile("photo.heic"), { allow: ["image"] });
    if (result.status === "rejected") console.log(result.code, result.inputFormat);
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().allow(Kind::Image).build()?;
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
| 2 | Usage error: a bad key or value, duplicate names, `quality` with `png`, `tiff` or `lossless`, or `--or` with `--policy`; names the valid choices and stops before any input is read |
| 3 | `Rejected`: every code below except `internal-error` |
| 4 | `internal-error` |

## Shape

A `Rejected` carries `code`; `key`, the setting that changes it (or none); `limit`, its value (or none); `allowed`, for `output-not-available`, the targets that can hold the request; `input_format`, set after identification (for example `heic`); and `reasons`, only for `no-alternative-accepted`: one `position`, `name`, `code`, `key`, `limit` and `allowed` per alternative. It never repeats input bytes.

## Codes

Until TIFF output ships, `--output-format tiff` and `--pages all` are `output-not-available` with `allowed` empty.

| Code | Means | Change |
|---|---|---|
| `kind-not-allowed` | the identified kind is not in `allow` | `--allow <kind>` |
| `unknown-format` | identification matched no format it knows | an input from the supported list |
| `unsupported-format` | recognised, but OpenCDR has no decoder for it: HEIC, HEIF, AVIF (`input_format` names it) | none in OpenCDR: the sender must send JPEG or PNG |
| `unsupported-input` | a supported format using a feature outside the safe subset (for example JPEG inside TIFF) | the supported list for that format |
| `malformed-input` | a recognised format with broken structure | none: the file is broken |
| `dimensions-exceeded`, `pixels-exceeded` | a page over its cap under `oversize = reject` | `--oversize fit` or a larger cap |
| `pages-not-allowed` | multi-page input under `pages = reject` | `--pages all` with `--output-format tiff` |
| `animation-not-allowed` | animated input under `animation = reject` | `--animation keep` |
| `alpha-not-allowed` | the source has alpha, `channels` has none, and `background = reject` | `--background #RRGGBB` or `--channels rgba` |
| `input-bytes-exceeded`, `ir-bytes-exceeded`, `output-bytes-exceeded` | a byte cap | a larger value of that key |
| `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | a per-VM memory or CPU cap, or the per-attempt time | a larger `max_memory`, `max_fuel` or `max_time` |
| `output-not-available` | the target cannot hold the request; `key` names the setting | the key, or one of the `allowed` `--output-format` values; empty: none in this release |
| `no-alternative-accepted` | every alternative of a list refused | one `change` line per alternative, under its `reasons` entry |
| `invalid-ir` | the verifier refused the decoder's output | report the input's format and size |
| `internal-error` (exit 4) | a fault in the encoder or host core | report the input's format and size |

## Where next

- [Policy](../policy.md): every key, the alternatives and the `policy.toml` form.
- [Images guide](../guides/images.md): what fit, reject, pages and animation do to a photo.
- [Quickstart](../quickstart.md): the three commands on every surface.
