# Research index

One entry per note: `- [YYYY-MM-DD-slug](YYYY-MM-DD-slug.md): one-line summary`. Excluded from the public site.
- [guest-abi](guest-abi.md): evidence on bare core WASM vs WASI vs component model across wasmtime (Rust, Python) and V8; hostile read/write arguments and hostile cabi_realloc on three hosts (one -1 refusal rule); fuel meters bulk memory per byte but after the op; lean wasmtime build without ittapi or option-ext (needs anyhow); the wasmtime-py wheel ships ittapi.
- [image-codecs](image-codecs.md): pure-Rust codec survey for PNG/JPEG/GIF/WebP/BMP/TIFF (decode and encode), licence availability, scaled/streaming decode, pure-Rust lossy WebP encoder exists but its lossy quality is open on real photos (7.5); WebP memory model checked on measured cases (4.1); libwebp CVE-2023-4863 fix present in the vendored C (6.1); decoders executed under wasmtime and V8 (5.1); RAW pointer.
- [node-cpu-budget](node-cpu-budget.md): measured overhead, determinism and time-to-stop of build-time fuel (B) vs worker deadline (A) on Node; bulk-op gap; owner decision needed.
- [raw-decoders](raw-decoders.md): NO LICENCE-CLEAN DECODER for vendor RAW (CR2/CR3/NEF/ARW/ORF/RW2/RAF/PEF/SRW); `irradiance` 0.2.7 (MIT OR Apache-2.0, no unsafe) covers DNG; 100 MB needs target-size row bands, and single-strip LJPEG needs an owned decoder.
