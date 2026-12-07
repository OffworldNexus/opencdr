# Quickstart

Disarm an image under a size and kind constraint with three commands, from the shell or from Python, Node or Rust.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.png --kind image --max-dimensions 2048x2048 --output-format png
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Engine, Policy
    engine = Engine()
    policy = Policy(kind="image", max_dimensions=(2048, 2048), output_format="png")
    clean = engine.disarm(Path("upload.bin").read_bytes(), policy)
    if clean.status == "disarmed":
        Path("clean.png").write_bytes(clean.bytes)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { Engine } from "opencdr";
    import { readFile, writeFile } from "node:fs/promises";
    const engine = new Engine();
    const clean = await engine.disarm(await readFile("upload.bin"), { kind: "image", maxDimensions: [2048, 2048], outputFormat: "png" });
    if (clean.status === "disarmed") await writeFile("clean.png", clean.bytes);
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{Format, Kind, Policy, disarm};
    let policy = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2048, 2048)
        .output_format(Format::Png)
        .build()?;
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Package names, commands, keys and the output format are the design target until the first release settles them.

!!! note "WebP arrives with its trust gate"
    The default output of an image is lossy WebP. It is offered once `webp-lossy` passes its trust gate. Until then this build writes PNG: pass `--output-format png` (`output_format="png"`, `outputFormat: "png"`, `.output_format(Format::Png)`). A request for WebP exits `3` and names PNG as the output that works.

## What the commands do

`disarm` decodes `upload.bin` in a sandboxed decoder VM, streams intermediate representation (IR) frames through a strict verifier, and encodes a fresh image in a second VM. The output depends only on the verified IR and your policy; metadata is dropped, and EXIF orientation is applied. `-o` refuses an existing file unless you pass `--force`, and writes through a temporary file that it renames into place. `budget` prints the memory and fuel a size needs before you run anything; the model behind it, and the defaults a policy gets, are on [Resources](reference/resources.md). Pipes work too: `cat upload.bin | opencdr disarm - --kind image --max-dimensions 2048x2048 --output-format png > clean.png`.

```mermaid
flowchart LR
  in["upload.bin"] --> dec["decoder VM"] -- "IR frames" --> ver{{"verifier"}}
  ver --> enc["encoder VM"] --> out["clean.png: a fresh image"]
  ver -. "violation" .-> rej["Rejected(code)"]
```

## When the input breaks the constraint

A 4000×3000 photo against `--max-dimensions 2048x2048` is fitted by default: it is decoded at 2048×1536, never enlarged, and the result reports `fitted`. With `--oversize reject` it is refused instead. Above a target's side limit, `--oversize fit` or another `--output-format` is the change. Messages name the code, the limit and the setting to change, and never echo input bytes. The `note[fitted]` line goes to stderr and its wording is illustrative; the first run exits `0`, the second `3`.

```console
$ opencdr disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048 --output-format png
note[fitted]: a page was fitted to its box; written at 2048x1536
$ opencdr disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048 --output-format png --oversize reject
error[dimensions-exceeded]: a page is larger than max_dimensions
  why: max_dimensions is 2048x2048
  change: --oversize fit, or a larger --max-dimensions
```

## Engines and cost

Keep one `Engine` per process and share it. Its first disarm compiles the embedded modules; the Python and Node hosts do that on a worker thread, never on the JavaScript thread. On the development machine a release build compiles them in about half a second (measured on the Python extension, three engines in one process: 0.82, 0.54 and 0.52 s); a debug build takes several seconds. `disarm()` builds an engine for each call, so it pays that cost every time. A loop over many documents needs one `Engine`, as the Python and Node examples above do not show for brevity.

## Handling the outcome in code

Every disarm returns `Disarmed` (`bytes`, `format`, `encoder`, `pages`, `matched` with its `position` and `name`, `fitted` and `background_applied` (reported by the decoder, not verified), and `metadata` only with `metadata = "external"`) or `Rejected` (`code`, `key`, `limit`, `allowed`, `input_format`, and `reasons` for `no-alternative-accepted`). Python and Node return a tagged object whose `status` is `"disarmed"` or `"rejected"`; Rust returns `Result<Disarmed, Box<Rejected>>`, and its methods (`code()`, `key()`, `limit()`) are reached through the box. Only a usage error raises (Python, Node) or fails `build()` (Rust), and it stops before any input is read. `disarm` takes one policy or a list of policies (Rust: `&Policy`, or a slice or array of policies such as `&[photo, scan]`); the [policy page](policy.md) has the alternatives rules, and [Rejections](reference/rejections.md) lists every code.

=== "Python"

    ```python
    from pathlib import Path
    from opencdr import Engine, Policy
    engine = Engine()
    policy = Policy(kind="image", max_dimensions=(2048, 2048), output_format="png")
    result = engine.disarm(Path("upload.bin").read_bytes(), policy)
    if result.status == "rejected": print(result.code, result.key, result.limit)
    else: print("matched", result.matched.position, result.matched.name)
    ```

=== "Node"

    ```js
    import { Engine } from "opencdr";
    import { readFile } from "node:fs/promises";
    const engine = new Engine();
    const policy = { kind: "image", maxDimensions: [2048, 2048], outputFormat: "png" };
    const result = await engine.disarm(await readFile("upload.bin"), policy);
    if (result.status === "rejected") console.log(result.code, result.key, result.limit);
    else console.log("matched", result.matched.position, result.matched.name);
    ```

=== "Rust"

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{Format, Kind, Policy, disarm};
    let policy = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2048, 2048)
        .output_format(Format::Png)
        .build()?;
    match disarm(&std::fs::read("upload.bin")?, &policy) {
        Ok(d) => println!("matched {} {}", d.matched.position(), d.matched.name()),
        Err(r) => eprintln!("{} {:?} {:?}", r.code(), r.key(), r.limit()),
    }
    ```

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | Disarmed: the fresh image was written |
| 1 | I/O error: the input or the output could not be read or written; nothing was replaced |
| 2 | Usage error: a bad key or value, a missing `kind`, or an option that does not apply to the output, naming the valid choices; stopped before any input is read. An existing `-o` file without `--force` is a usage error too |
| 3 | Rejected: a limit was reached, or the input was refused |
| 4 | Internal error: a fault in the encoder or host core |

## Where next

- [Images guide](guides/images.md): accepted formats, output, metadata options, orientation, kinds and pages.
- [Policy](policy.md): every key, its default, its rejection code, and the alternatives.
- [Rejections](reference/rejections.md): every code and exit status, with the change that fixes it.
- [Resources](reference/resources.md): the memory and fuel each image size needs.
