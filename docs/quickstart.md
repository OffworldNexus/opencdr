# Quickstart

Disarm an image under a size and kind constraint with three commands, from the shell or from Python, Node or Rust.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    policy = Policy(allow={"image"}, max_dimensions=(2048, 2048))
    clean = disarm(Path("upload.bin").read_bytes(), policy)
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
    let clean = disarm(&std::fs::read("upload.bin").expect("readable"), &policy);
    ```

!!! warning "Nothing is released yet"
    Package names, commands, keys and the output format are the design target; treat them as illustrative until the first release settles them.

## What the commands do

`disarm` decodes `upload.bin` in a sandboxed decoder VM, streams intermediate representation (IR) frames through a strict verifier, and encodes a fresh image in a second VM. The image is lossy WebP unless your policy names another target. The output depends only on the verified IR and your policy; metadata is dropped unless you keep it, and EXIF orientation is applied. `budget` prints the memory and fuel a size needs before you run anything. Pipes work too: `cat upload.bin | opencdr disarm - --allow image --max-dimensions 2048x2048 > clean.webp`.

```mermaid
flowchart LR
  in["upload.bin"] --> dec["decoder VM"] -- "IR frames" --> ver{{"verifier"}}
  ver --> enc["encoder VM"] --> out["clean.webp: a fresh image"]
  ver -. "violation" .-> rej["Rejected(code)"]
```

## When the input breaks the constraint

A 4000×3000 photo against `--max-dimensions 2048x2048` is fitted by default: it is decoded at 2048×1536, never enlarged, and the result reports `fitted`. With `--oversize reject` it is refused instead. Messages name the code, the limit and the setting to change, and never echo input bytes. The `note[fitted]` line goes to stderr and its wording is illustrative; the first run exits `0`, the second `3`.

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048
note[fitted]: image is 4000x3000, written at 2048x1536
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048 --oversize reject
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: --oversize fit or a larger --max-dimensions
```

## Handling the outcome in code

Every disarm returns `Disarmed` (`bytes`, `format`, `encoder`, `width`, `height`, `frames`, `fitted`, `matched`, `metadata` with `external` only, and `background_applied`) or `Rejected` (`code`, `key`, `limit`; for `no-alternative-accepted`, `reasons`, one entry per alternative with `index`, `name`, `code`, `key` and `limit`). `matched` gives the alternative's position and `name`; a policy of one is alternative 1. `background_applied`, `matched` and `reasons` are working names, pending #128. Python and Node return a tagged object whose `status` is `"disarmed"` or `"rejected"`, and never raise; Rust returns `Result<Disarmed, Rejected>`. `code` is stable, `key` names the setting that changes the outcome (or none), and `limit` is its value (or none). There is no message string and no input bytes.

A policy can list several acceptable outcomes, most preferred first: `disarm` takes one policy or a list (Rust: `&Policy` or `&[Policy]`), and the first outcome that accepts the input wins. Multi-page and animated input are accepted or refused, never cut. The [policy page](policy.md) has the rules and an example.

=== "Python"

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    policy = Policy(allow={"image"}, max_dimensions=(2048, 2048))
    result = disarm(Path("upload.bin").read_bytes(), policy)
    if result.status == "rejected": print(result.code, result.key, result.limit)
    else: print("matched", result.matched.name)
    ```

=== "Node"

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const policy = { allow: ["image"], maxDimensions: [2048, 2048] };
    const result = await disarm(await readFile("upload.bin"), policy);
    if (result.status === "rejected") console.log(result.code, result.key, result.limit);
    else console.log("matched", result.matched.name);
    ```

=== "Rust"

    ```rust
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::new().allow(Kind::Image).max_dimensions(2048, 2048);
    match disarm(&std::fs::read("upload.bin").expect("readable"), &policy) {
        Ok(d) => { std::fs::write("clean.webp", &d.bytes).expect("writable"); println!("matched {}", d.matched.name) }
        Err(r) => eprintln!("{} {:?} {:?}", r.code, r.key, r.limit),
    }
    ```

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | Disarmed: the fresh image was written |
| 2 | Usage error: an unknown option name or value |
| 3 | Rejected: a limit was reached, or the input was refused |
| 4 | Internal error: a fault in the encoder or host core |

## Where next

- [Images guide](guides/images.md): accepted formats, output, metadata options, orientation, pages and animation.
- [Policy](policy.md): every key, its default, its rejection code, and the alternatives.
- [Resources](reference/resources.md): the memory and fuel each image size needs.
