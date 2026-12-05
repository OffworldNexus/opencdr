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
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    The package names, command names, `Policy` keywords and output format are the design target. Treat them as illustrative until the first release settles them. The library tabs show the disarm call; `budget` is CLI-only for now.

## What the commands do

`disarm` decodes `upload.bin` in a sandboxed decoder VM, streams intermediate representation (IR) frames through a strict verifier, and encodes a fresh image in a second VM. The image is WebP unless your policy names another target. The output depends only on the verified IR and your policy. Metadata is dropped unless you ask to keep it, and EXIF orientation is applied to the pixels.

```mermaid
flowchart LR
  in["upload.bin"] --> dec["decoder VM"]
  dec -- "IR frames" --> ver{{"verifier"}}
  pol["policy: image, max 2048x2048"] -.-> ver
  ver --> enc["encoder VM"]
  enc --> out["clean.webp: a fresh WebP image"]
```

| Setting | What it constrains |
|---|---|
| `--allow image` | The kinds you accept; anything else is rejected with `kind-not-allowed` |
| `--max-dimensions 2048x2048` | The largest width and height you accept |
| `-o clean.webp` | Where the fresh image is written; the extension does not pick the format |

Pipes work too: `-` reads standard input, and standard output carries only image bytes.

```console
$ cat upload.bin | opencdr disarm - --allow image --max-dimensions 2048x2048 > clean.webp
```

`budget` prints the memory and fuel a size needs before you run anything, from the same vocabulary as the policy.

## When the input breaks the constraint

A 4000×3000 photo against `--max-dimensions 2048x2048`:

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: raise --max-dimensions to 4000x3000 or more, or add --oversize fit
```

The message names the code, the limit and the setting to change, and never echoes input bytes. Downscaling instead (`--oversize fit`) is a policy choice, never a silent default.

## Handling the outcome in code

Every disarm ends in `Disarmed` (the fresh image) or `Rejected`, which carries a stable `code` and a `detail`. Illustratively, Python and Node raise `Rejected`, and Rust returns it on the `Err` side.

```python
from opencdr import Rejected
try:
    clean = disarm(Path("upload.bin").read_bytes(), policy)
except Rejected as r:
    print(r.code, r.detail)
```

```js
import { Rejected } from "opencdr";
try { clean = await disarm(await readFile("upload.bin"), policy); }
catch (e) { if (e instanceof Rejected) console.error(e.code, e.detail); }
```

```rust
match disarm(&std::fs::read("upload.bin")?, &policy) {
    Ok(clean) => std::fs::write("clean.webp", clean)?,
    Err(r) => eprintln!("{}: {}", r.code, r.detail),
}
```

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | Disarmed: the fresh image was written |
| 2 | Usage error: an unknown option name or value |
| 3 | Rejected: a limit was reached, or the input was refused |

## Where next

- [Images guide](guides/images.md): accepted formats, output, metadata options and orientation.
- [Policy](policy.md): every key, its safest default, its rejection code and its exit status.
- [Resources](reference/resources.md): the memory and fuel each image size needs.
