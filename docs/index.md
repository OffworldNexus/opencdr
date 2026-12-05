# OpenCDR

Memory-bounded content disarm and reconstruction for images, PDFs, audio and video, as WASM you can drive from Python, Node or Rust.

!!! note "Pre-alpha: nothing is released yet"
    This page states the design target. The [quickstart](quickstart.md), the [policy reference](policy.md) and the [images guide](guides/images.md) describe the design target for the first image release (M1, 0.1.x). Names, flags and outputs stay open until that release ships.

OpenCDR decodes a file inside a sandboxed VM, streams a deliberately dumb intermediate representation through a strict verifier into a second VM, and writes a **brand-new file** from that representation. The output depends only on what the verifier accepted.

```mermaid
flowchart LR
  in["any file"] --> dec["decoder VM"]
  dec -- "IR frames" --> ver{{"verifier"}}
  ver --> enc["encoder VM"]
  enc --> out["a file that fits your constraints"]
  ver -. "violation" .-> rej["typed rejection"]
```

OpenCDR does not detect malicious documents. It gives you a safe way of decoding any document, with limits you choose and resource needs the documentation states.

## Where next

- [Quickstart](quickstart.md): three commands, and the same disarm call in Python, Node and Rust.
- [Policy](policy.md): every key, its safest default, its rejection code and its exit status.
- [Images guide](guides/images.md): planned input formats, the WebP default output and the metadata options.
- [Resources](reference/resources.md): memory, fuel and intermediate-data formulas for images (draft, not yet measured).
