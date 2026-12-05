# Research index

One entry per note: `- [YYYY-MM-DD-slug](YYYY-MM-DD-slug.md): one-line summary`. Excluded from the public site.
- [guest-abi](guest-abi.md): evidence on bare core WASM vs WASI vs component model across wasmtime (Rust, Python) and V8; licence audit of the wasmtime tree.
- [image-codecs](image-codecs.md): pure-Rust codec survey for PNG/JPEG/GIF/WebP/BMP/TIFF (decode and encode), licence availability, scaled/streaming decode, pure-Rust lossy WebP encoder exists, RAW pointer.
- [node-cpu-budget](node-cpu-budget.md): measured overhead, determinism and time-to-stop of build-time fuel (B) vs worker deadline (A) on Node; bulk-op gap; owner decision needed.
- [raw-decoders](raw-decoders.md): NO LICENCE-CLEAN DECODER for vendor RAW (CR2/CR3/NEF/ARW/ORF/RW2/RAF/PEF/SRW); `irradiance` 0.2.7 (MIT OR Apache-2.0, no unsafe) covers DNG; 100 MB needs target-size row bands, and single-strip LJPEG needs an owned decoder.
- [test-inputs](test-inputs.md): licence-clean valid image input plan for M1 (138 generated files across 10 format targets, Pillow 13.0.0 vs stdlib probes, 23 third-party files with licence verdicts; PngSuite, Compact-ICC, Commons CC0 and embedded sRGB2014 are CONDITIONAL, pending owner; ~6.7 MB generated plus ~6.1 MB third-party budget); RAW out of M1.
