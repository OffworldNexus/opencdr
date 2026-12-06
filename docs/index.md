# OpenCDR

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
    from opencdr import Policy, disarm
    policy = Policy(kind="image", max_dimensions=(2048, 2048))
    result = disarm(Path("upload.bin").read_bytes(), policy)
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const result = await disarm(await readFile("upload.bin"), { kind: "image", maxDimensions: [2048, 2048] });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().kind(Kind::Image).max_dimensions(2048, 2048).build()?;
    let result = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! note "Pre-alpha: nothing is released yet"
    This page states the design target. The [quickstart](quickstart.md), the [policy reference](policy.md) and the [images guide](guides/images.md) describe the design target for the first image release (M1, 0.1.x). Names, flags and outputs stay open until that release ships.

Memory-bounded content disarm and reconstruction for images, PDFs, audio and video, as WASM you can drive from Python, Node or Rust.

OpenCDR decodes a file inside a sandboxed VM, streams a deliberately dumb intermediate representation through a strict verifier into a second VM, and writes a **brand-new file** from the verified IR and your policy. It does not detect malicious documents. It gives you a safe way of decoding any document, with limits you choose and resource needs the documentation states.

## Why

Media parsers have a long history of memory-corruption and remote-code-execution bugs. Their formats are large, old and nested, and the same bug classes keep coming back: an arithmetic overflow in a size calculation, a header that declares more data than the file holds, a small file that inflates to gigabytes, a file that is also a script or an archive, metadata that carries terminal escapes or hidden characters, and an external reference fetched during parsing.

OpenCDR decodes and rebuilds from a verified intermediate representation. The decoder runs in a sandboxed VM with no capabilities, the verifier accepts only a closed, bounded grammar, and a second VM writes a fresh file from the accepted frames alone. An attack that works through the decoder must also pass the verifier, which makes exploitation substantially harder. Normalising odd or legacy formats into predictable output is a side benefit, not the purpose.

**What this does not cover:** bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder that emits a convincing but wrong picture; byte patterns a decoder can place inside pixel data (serve output with its real content type and `nosniff`); look-alike characters in opted-in metadata (escape them when you display them); the `max_time` limit, a backstop that bounds nothing if the host's ticker is starved; viewer bugs on unusual valid output.

```mermaid
flowchart LR
  in["any file"] --> dec["decoder VM (no capabilities)"]
  dec -- "IR frames" --> ver{{"verifier (strict, canonical, bounded)"}}
  ver --> enc["encoder VM (verified IR only)"]
  enc --> out["a fresh file that fits your constraints"]
  ver -. "violation" .-> rej["typed rejection"]
```

## Where next

- [Quickstart](quickstart.md): three commands, and the same disarm call in Python, Node and Rust.
- [Policy](policy.md): every key, its safest default, its rejection code and its exit status.
- [Images guide](guides/images.md): planned input formats, the WebP default output and the metadata options.
- [Resources](reference/resources.md): memory, fuel and intermediate-data formulas for images (draft, not yet measured).
