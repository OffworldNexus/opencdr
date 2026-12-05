# Research index

One entry per note: `- [YYYY-MM-DD-slug](YYYY-MM-DD-slug.md): one-line summary`. Excluded from the public site.
- [guest-abi](guest-abi.md): evidence on bare core WASM vs WASI vs component model across wasmtime (Rust, Python) and V8; licence audit of the wasmtime tree.
- [image-codecs](image-codecs.md): pure-Rust codec survey for PNG/JPEG/GIF/WebP/BMP/TIFF (decode and encode), licence availability, scaled/streaming decode, pure-Rust lossy WebP encoder exists, RAW pointer.
- [lean-ir-proofs](lean-ir-proofs.md): proof link to the IR verifier: pure Lean → C → wasm (primary; feasible with caveats: 7,151-byte module, 0 imports, 16/16 differential, 8 kernel examples, fuel measured) vs Charon/Aeneas (fallback; pinned pair translates the toy, Mathlib 7 GB) vs hand model (last resort); owner choices, Lean subset, Unicode allow-list; spike in `lean-ir-proofs-spike/`.
- [node-cpu-budget](node-cpu-budget.md): measured overhead, determinism and time-to-stop of build-time fuel (B) vs worker deadline (A) on Node; bulk-op gap; owner decision needed.
- [raw-decoders](raw-decoders.md): NO LICENCE-CLEAN DECODER for vendor RAW (CR2/CR3/NEF/ARW/ORF/RW2/RAF/PEF/SRW); `irradiance` 0.2.7 (MIT OR Apache-2.0, no unsafe) covers DNG; 100 MB needs target-size row bands, and single-strip LJPEG needs an owned decoder.
