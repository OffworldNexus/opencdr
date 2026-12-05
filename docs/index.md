# OpenCDR

Memory-bounded content disarm and reconstruction for images, PDFs, audio and video, as WASM you can drive from Python, Node or Rust.

!!! note "Pre-alpha: nothing is released yet"
    This page states the design target. The quickstart, the per-format guides and the resource tables appear here as each milestone ships (images first, then PDF, then the rest).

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
