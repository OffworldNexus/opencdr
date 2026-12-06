# Lessons

Non-obvious traps and their fixes, appended by `expert` and `researcher`. Read before touching the area. Newest last.

## Seeded at bootstrap

- **First crate:** Cargo rejects `members = ["crates/*"]` while `crates/` is empty, so the workspace starts with `members = []`. The epic that creates the first crate switches it to `["crates/*"]`, commits `Cargo.lock` (the Makefile uses `--locked`) and adds `[lints] workspace = true` to each crate. Each crate also inherits every `[workspace.package]` field (`version`, `edition`, `rust-version`, `license`, `repository`, `publish`), otherwise Cargo warns about unused fields.
- **Gates that are not wired:** `make cve`, `budgets`, `e2e-hosts`, `fuzz` and `wasm` print `NOT WIRED` until `scripts/<name>.sh` exists; `make wiring` fails while any is missing. A wired gate must fail when it ran zero tests.
- **Corpus files are never opened by hand:** only `make cve` and the fuzz targets touch them (AGENTS.md rule 9).
- **No `python`/`python3`/`pip`:** use `uv run --no-project` and `uvx --offline`.

## Encoder trust gate (#123)

- **`image-webp` encoders assert, they do not return errors.** `WebPEncoder::encode` asserts the buffer length (`src/lossy/encoder.rs:631`, `src/lossless/encoder/mod.rs:167`) and panics for lossy quality above 100 (`src/lossy/encoder.rs:755`). Its lossy path has no 16384-pixel check and writes the VP8 width modulo 2^14 without any error (16385 becomes 1). The host must check length, dimensions and quality before every call.
- **`png`'s default compression is `flate2`, not `fdeflate`.** `Compression::Balanced` maps to `DeflateCompression::Level` (`src/common.rs:404–416`); `fdeflate` runs only for Fast and Fastest. A tree review that looks for `fdeflate` alone misses the default path.
- **On wasm32 a `Vec` above `isize::MAX` (2^31 − 1) is a capacity panic, not an out-of-memory.** A 2 GiB `Vec::with_capacity` in a guest aborts with `RuntimeError: unreachable`, which looks like an allocation failure. Keep wasm32 out-of-memory tests under 2^31 bytes.
- **PNG 16-bit samples are big-endian; the IR's are little-endian.** ADR-0002 §2 stores 16-bit samples little-endian, and `png` writes the bytes it is given (`src/encoder.rs:742`). A host that passes IR bytes gets byte-swapped PNG samples with no abort and no error. Only an exact Pillow decode catches it, so an abort matrix alone does not.
- **Count unsafe on the call path, not per file.** flate2's Balanced write path reaches three unsafe sites: `mem.rs:388` (`compress_vec`), `mem.rs:647`/`:655` (`set_len`), and `ffi/mod.rs:9` (`initialize_buffer`, reached through the `DeflateBackend` default `compress_uninit` at `ffi/mod.rs:57`, because the miniz backend overrides only `compress`, `ffi/miniz_oxide.rs:166`). A per-file count overstates or misstates reach; read the call chain.

## TIFF encoder trust gate (#147)

- **`tiff` 0.11.3 `write_strip` never compresses.** Only `write_data` calls `set_compression` (`encoder/mod.rs:811`); strips written through `write_strip` go out raw under the Deflate tag (`Compression = 8`), with no error. tifffile, Pillow and libtiff all reject those files. Deflate with `tiff` means whole-page buffering.
- **`tiff` checks pixels, not samples.** `write_data` tests `data.len() < width*height` (`mod.rs:801`), so a multi-channel buffer with one element per pixel passes the check and panics inside the strip slice (`mod.rs:816`). Check `width*height*channels` in the caller.
- **A classic TIFF value of four bytes or less is stored inline, packed.** Writing an offset for a two-SHORT array (count × size ≤ 4) makes readers take the offset as data: tifffile reads `BitsPerSample = (1710, 0)`, libtiff says `Cannot handle different values per sample`. Only values larger than four bytes go out of line.
- **`flate2`'s zlib writer runs unsafe code even with the rust backend**, at three sites reached on every write: `src/mem.rs:388` (`compress_vec`, reached from `zio.rs:66-72`), `src/mem.rs:655` (`set_len` in the unsafe fn at `:647`), and `src/ffi/mod.rs:9` (`initialize_buffer`, reached through the default `compress_uninit` at `ffi/mod.rs:32-38`, because the miniz backend implements only `compress`, `ffi/miniz_oxide.rs:166`). A `forbid(unsafe_code)` Deflate path calls `miniz_oxide::deflate::compress_to_vec_zlib` directly (`miniz_oxide` 0.9.1, `forbid`).
- **`tiff` always depends on `half`, which depends on `zerocopy` (`derive`, `simd`).** No `tiff` feature removes them, so an encoder-only build still compiles 744 lines that mention `unsafe` in `zerocopy`.
- **cargo-geiger 0.14.0 does not expand `macro_rules!` and ignores `cfg`.** `tiff`'s two unsafe blocks, inside a macro instantiated ten times, count as 0/0 in geiger; `flate2`'s C backend counts although it is not compiled. Read the `cfg` gates and grep alongside any geiger figure.
- **Long `cargo install` jobs started as `( … ) &` died silently** in two sessions at the same crate, with no `EXIT` line. Start them with `setsid -f bash -c '…; echo EXIT $? >> log'` and wait for `EXIT`.
- **Pillow is not an exactness oracle for 16-bit RGB or RGBA TIFF** (it reads 8-bit values) and cannot open 16-bit gray-alpha. Verify those layouts with tifffile and libtiff (ImageMagick's `RGBA:` raw export; ImageMagick has no raw map for gray-alpha).
- **`cargo geiger --forbid-only` judges the whole package.** A binary in the same package as a `#![forbid(unsafe_code)]` library makes the package report `?`. Put the library in its own crate for the gate, and read each `?` row before trusting a green count.

## Encoder trust gate ADR (#209)

- **The encoder guest's sink is append-only.** Its `write` import has no seek, so a container writer that patches offsets afterwards (the TIFF prototype's IFD chain, a RIFF size) runs only against a seekable test sink. In the guest, write each TIFF page's IFD before its strips and hold only that page's compressed strips. A RIFF writer holds its output until `End`.
- **Picking a fast compressor in `png` does not remove `flate2`.** `png` 0.18.1's header writer compresses `iCCP` (`encoder.rs:674–696`) and compressed text (`text_metadata.rs:318–360`) with `flate2` whatever compression is set, and it picks the stream compressor at run time. Only an encoder that does not link `png`'s `Encoder` is free of `flate2` by construction; #209 therefore writes PNG in-house over `miniz_oxide`.
- **Pillow is not a 16-bit PNG oracle beyond gray.** Like 16-bit TIFF, Pillow reduces 16-bit gray-alpha, RGB and RGBA PNG to 8 bits. Check those layouts with a reader that keeps 16 bits.
- **Check a gate note's output allow-list against the ADR's output decisions.** The #123 and #147 allow-lists left out the generated colour description and the `keep` EXIF that ADR-0002 decisions 5 and 6 require, which would have failed every Display P3 or `keep` output.
