# Quickstart

Disarm an image under a size and kind constraint with three commands, from the shell or from Python, Node or Rust.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --kind image --max-dimensions 2048x2048
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    policy = Policy(kind="image", max_dimensions=(2048, 2048))
    clean = disarm(Path("upload.bin").read_bytes(), policy)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { kind: "image", maxDimensions: [2048, 2048] });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().kind(Kind::Image).max_dimensions(2048, 2048).build()?;
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Package names, commands, keys and the output format are the design target until the first release settles them. Lossy WebP is offered only once `webp-lossy` passes its trust gate; until the gate passes it is `output-not-available`.

## What the commands do

`disarm` decodes `upload.bin` in a sandboxed decoder VM, streams intermediate representation (IR) frames through a strict verifier, and encodes a fresh image in a second VM. The image is lossy WebP by default. Lossy WebP is offered only once `webp-lossy` passes its trust gate; until the gate passes it is `output-not-available`. The output depends only on the verified IR and your policy; metadata is dropped unless you keep named groups, and EXIF orientation is applied. `budget` prints the memory and fuel a size needs before you run anything. Pipes work too: `cat upload.bin | opencdr disarm - --kind image --max-dimensions 2048x2048 > clean.webp`.

```mermaid
flowchart LR
  in["upload.bin"] --> dec["decoder VM"] -- "IR frames" --> ver{{"verifier"}}
  ver --> enc["encoder VM"] --> out["clean.webp: a fresh image"]
  ver -. "violation" .-> rej["Rejected(code)"]
```

## When the input breaks the constraint

A 4000×3000 photo against `--max-dimensions 2048x2048` is fitted by default: it is decoded at 2048×1536, never enlarged, and the result reports `fitted`. With `--oversize reject` it is refused instead. Above a target's side limit, `--oversize fit` or another `--output-format` is the change. Messages name the code, the limit and the setting to change, and never echo input bytes. The `note[fitted]` line goes to stderr and its wording is illustrative; the first run exits `0`, the second `3`.

```console
$ opencdr disarm photo.png -o clean.webp --kind image --max-dimensions 2048x2048
note[fitted]: image is 4000x3000, written at 2048x1536
$ opencdr disarm photo.png -o clean.webp --kind image --max-dimensions 2048x2048 --oversize reject
error[dimensions-exceeded]: image is 4000x3000, max_dimensions = 2048x2048 allows at most that
  change: --oversize fit or a larger --max-dimensions
```

## Handling the outcome in code

Every disarm returns `Disarmed` (`bytes`, `format`, `encoder`, `pages`, `matched` with its `position` and `name`, `fitted` and `background_applied` (reported by the decoder, not verified), and `metadata` only with `metadata = "external"`) or `Rejected` (`code`, `key`, `limit`, `allowed`, `input_format`, and `reasons` for `no-alternative-accepted`). Python and Node return a tagged object whose `status` is `"disarmed"` or `"rejected"`; Rust returns `Result<Disarmed, Rejected>`. Only a usage error raises (Python, Node) or fails `build()` (Rust), and it stops before any input is read. `disarm` takes one policy or a list of policies (Rust: `&Policy` or `&[Policy]`); the [policy page](policy.md) has the alternatives rules, and [Rejections](reference/rejections.md) lists every code.

=== "Python"

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    policy = Policy(kind="image", max_dimensions=(2048, 2048))
    result = disarm(Path("upload.bin").read_bytes(), policy)
    if result.status == "rejected": print(result.code, result.key, result.limit)
    else: print("matched", result.matched.position, result.matched.name)
    ```

=== "Node"

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const policy = { kind: "image", maxDimensions: [2048, 2048] };
    const result = await disarm(await readFile("upload.bin"), policy);
    if (result.status === "rejected") console.log(result.code, result.key, result.limit);
    else console.log("matched", result.matched.position, result.matched.name);
    ```

=== "Rust"

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().kind(Kind::Image).max_dimensions(2048, 2048).build()?;
    match disarm(&std::fs::read("upload.bin")?, &policy) {
        Ok(d) => println!("matched {} {}", d.matched.position, d.matched.name),
        Err(r) => eprintln!("{} {:?} {:?}", r.code, r.key, r.limit),
    }
    ```

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | Disarmed: the fresh image was written |
| 2 | Usage error: a bad key or value, a missing `kind`, or an option that does not apply to the output, naming the valid choices; stopped before any input is read |
| 3 | Rejected: a limit was reached, or the input was refused |
| 4 | Internal error: a fault in the encoder or host core |

## Where next

- [Images guide](guides/images.md): accepted formats, output, metadata options, orientation, kinds and pages.
- [Policy](policy.md): every key, its default, its rejection code, and the alternatives.
- [Rejections](reference/rejections.md): every code and exit status, with the change that fixes it.
- [Resources](reference/resources.md): the memory and fuel each image size needs.
