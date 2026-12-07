# C guest build recipe

Status: implemented for the probe (#124) and the JPEG decoder's archive (#28, slice 2a). Governs every C-backed guest. Pins: [C codecs in WASM](../research/2026-12-05-c-codecs-wasm.md); rules: ADR-0001 decision 9.

```sh
make c-guest                          # build the probe and the archives twice, compare, check -> dist/c-guest
bash scripts/c-guest.sh sources       # fetch and verify the pinned libjpeg-turbo and libwebp tarballs
cat dist/c-guest/manifest.txt         # sha256, imports, archives and their undefined symbols, flags, the SDK pin
```

The probe is the regression of the link. libjpeg-turbo is the first real library, built as the archive `libopencdr_jpeg.a`.

## Flow

```mermaid
flowchart LR
    A[pins and tables<br/>scripts/c-guest.sh, scripts/wasi-sdk.sh] --> B[fetch wasi-sdk and the tarballs once<br/>SHA-256 checked each run]
    B --> C1[build a: fresh SDK, fresh unpack,<br/>probe and archives compiled]
    B --> C2[build b: the same]
    C1 --> K1[shape check, archive symbol allow-list]
    C2 --> K2[shape check, archive symbol allow-list]
    K1 --> D{sha256 a = b?}
    K2 --> D
    D -- yes --> E[dist/c-guest: probe.wasm, libopencdr_jpeg.a,<br/>manifest.txt]
    D -- no --> F[fail: nothing kept]
```

`make rs-test` and `make guests` rebuild when the content hash `dist/c-guest/.inputs.sha256` changes. The probe and the
archives are one grouped Make target, so one run makes all of them. A guest that links an archive is built after it, and
its package is cleaned first (rule 8).

## Pins

| Artifact | Pin | sha256 | Source | Used by |
|---|---|---|---|---|
| wasi-sdk | 34.0 (clang `23.1.0-wasi-sdk`) | `b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4` | GitHub release, x86_64 Linux | every build (verifier and C guests) |
| libjpeg-turbo | 3.2.1 | `6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13` | GitHub tag archive | the JPEG decoder's archive (#28) |
| libwebp | 1.6.0 | `93a852c2b3efafee3723efd4636de855b46f9fe1efddd607e1f42f60fc8f2136` | GitHub tag archive | the WebP decoder (#30), not yet built |

Every pinned download goes through `fetch_pinned` (`scripts/pinned-fetch.sh`): HTTPS only, and a fatal SHA-256 check on every
call, cache hit included. The cache is `${XDG_CACHE_HOME:-$HOME/.cache}/opencdr`. A pin change is a review item.

## The tables

- `scripts/c-guest.sh`, `LIBRARIES`: name, version, URL, SHA-256. `sources` fetches them.
- `scripts/c-guest.sh`, `ARCHIVES`: archive, library, `scripts/c-guest/<dir>`, `-D` defines, warning relaxations (upstream
  sources only), the undefined symbols allowed. Each build unpacks its library afresh, compiles `<dir>/sources.txt` and
  `<dir>/shim.c`, and packs the objects with `llvm-ar` in deterministic mode.
- `scripts/wasm.sh`, `GUESTS`: name, package, features, RUSTFLAGS, an archive column (the file under `dist/c-guest` the module
  links, empty for none) and a role column (the shape check, empty for none). The build adds `-C link-arg=` for the archive by
  absolute path and cleans the package first, because cargo does not track the archive.

**Rule change (#28).** A library now adds its own `-D` defines and narrow warning relaxations, as the row's two columns; nothing else.

## Flags

| Setting | Value | Why |
|---|---|---|
| target | `wasm32-wasip1`, `--sysroot` from the SDK | the SDK's libc, no host headers |
| compile | `-O2 -DNDEBUG -ffunction-sections -fdata-sections -Wall -Wextra -Werror` | dead code goes; warnings fail |
| SIMD, atomics | `-mno-simd128 -mno-atomics` | no SIMD, no threads (the engine refuses both) |
| paths | `-ffile-prefix-map=<work>=c-guest`; sources copied into the work directory | no build path in the module; a cache path with `=` is refused |
| link | `-mexec-model=reactor -Wl,--no-entry -Wl,--gc-sections -Wl,--strip-all` | no `_start`; no names |
| memory | `--initial-memory=1048576 --max-memory=268435456` (probe) | the probe's maximum is declared here; see rule 8 |
| stack | `-z,stack-size=65536` (probe); 256 KiB in `wasm.sh` for the decoder | fixed |
| exports | `--export-if-defined=opencdr_decode` | the entry point the decoder ABI names |
| environment | `SOURCE_DATE_EPOCH=0`; fixed output names | a rename changed the bytes in the survey |

## Rules a C guest follows

1. **Imports are the role's, exactly.** A decoder imports `opencdr.read (i64,i64,i64)->i64` and `opencdr.write (i64,i64)->i64`
   (ADR-0001 decision 2), each once. A linker drops an import nothing calls, so the decoder keeps `write` referenced
   (`keep_write_import` in `entry.rs`). The shape check refuses any other import, and the host's load check refuses it too.
2. **No WASI.** `scripts/c-guest/stubs.c` defines `stderr`, `stdout`, `getenv` (NULL) and the stdio calls (they fail), so
   wasi-libc's stdio members never link. A defined symbol is never pulled from the archive.
3. **The probe demonstrates the link, not behaviour.** It is never run. No clock, no randomness, no environment in a guest.
4. **No SIMD, threads or exceptions.** libjpeg is built with `WITH_SIMD=0`, `WITH_ARITH_DEC` off and no TurboJPEG.
5. **Bulk memory is allowed** (`memory.fill`, `memory.copy`); the decoder role allows them, the verifier and identify refuse them.
6. **Errors carry no input bytes.** A failure is a status code. A libjpeg fatal error is stored in `err->msg_code` by ERREXIT,
   and `error_exit` traps; the host maps the trap to malformed-input. Messages are never formatted (`format_message` writes an
   empty string), and the shim keeps no error state of its own.
7. **Fresh SDK and library per build, two builds compared.** Each archive's and each module's SHA-256 must match; nothing is
   copied otherwise.
8. **The memory maximum is declared, not checked** (probe 256 MiB, decoder 1 GiB); the host caps each run (ADR-0001 decision 10).
9. **A changed archive relinks its module.** The archive's SHA-256 is part of `wasm.sh --inputs-sha256`, so the Makefile stamp
   moves, and the package is cleaned before the link, so cargo compiles and links it again.
10. **Undefined symbols are on the row's allow-list.** An archive that imports a name outside its allow-list (a libc call the
    shim does not own, such as `printf` or `fopen`) fails the build. `__indirect_function_table` and `__stack_pointer` are
    linker-provided, not imports. `malloc` and `opencdr_jpeg_read` must be present, so an empty list cannot pass.
11. **Only the decoder's sources, with stated exceptions.** The JPEG list (`scripts/c-guest/jpeg/sources.txt`) leaves out stdio
    (`jdatasrc.c`, `jerror.c`), arithmetic coding and every encoder. The 12- and 16-bit wrappers stay in: libjpeg 3.x picks the
    precision at run time, so the 8-bit build refers to them, and the shim refuses any file whose precision is not 8 before that
    code can run. Lossless files are compiled in (`D_LOSSLESS_SUPPORTED` is set in `jmorecfg.h`); slice 2b refuses them.
12. **The shim owns the managers; Rust sees one opaque codec.** `scripts/c-guest/jpeg/shim.c` replaces the error manager and
    the source manager. Rust holds one pointer and calls wrappers (`opencdr_jpeg_*`); no struct layout crosses over. The source
    manager pulls input through `opencdr_jpeg_read`, defined in Rust, 4 KiB at a time.

## Checks

| Check | Where | What it proves |
|---|---|---|
| checker self-test, shape check | `wasm_check.py --self-test`; `--role` on each module | the role's rules and their fixtures (`scripts/wasm_check_cdecoder.py`) |
| archive symbols | `build_archive` in `scripts/c-guest.sh` | every undefined symbol is on the row's allow-list; `malloc` and `opencdr_jpeg_read` are present |
| load check | `wall_2_c_probe_load_check`, `wall_2_jpeg_decoder_load_check` (`make rs-test`) | the real host loads the module next to the real identify and verifier |
| header path | `img_6_jpeg_decoder_wasm`, `wall_2_jpeg_decoder_load_check` (`make rs-test`) | a truncated header and a non-JPEG body trap to malformed-input; a readable header reaches libjpeg (slice 2a) |

The probe is never run through the pipeline. Cross-machine reproducibility is not claimed.

## Adding a library (libwebp, #30)

A new library adds exactly three things; `LIBRARIES` already pins libwebp.

1. An `ARCHIVES` row in `scripts/c-guest.sh`.
2. A `scripts/c-guest/<dir>/` with its `sources.txt`, its config headers and its `shim.c`.
3. A `GUESTS` row in `scripts/wasm.sh` that names the archive, and a role if the module has a shape check.

Nothing else changes: the tables drive the build, the stamp and the checks.

## Files

| Path | What |
|---|---|
| `scripts/c-guest.sh` | the recipe: the library, archive and flag tables, two builds, `sources` |
| `scripts/wasi-sdk.sh`, `scripts/pinned-fetch.sh` | the SDK pin and the one fetch-and-verify helper |
| `scripts/c-guest/probe.c`, `stubs.c` | the probe and its stdio and environment stubs |
| `scripts/c-guest/jpeg/` | libjpeg-turbo 3.2.1's source list, the hand-written config headers, the shim |
| `scripts/wasm.sh`, `scripts/wasm_check.py`, `scripts/wasm_check_cdecoder.py` | the `GUESTS` table, the checker and its c-decoder fixtures |
| `crates/opencdr-guest-jpeg/src/decode/` | the decoder: `ffi.rs` (the one `unsafe` carve-out), `codec.rs`, `heap.rs`, `request.rs`, `error.rs` |
| `dist/c-guest/` | output: `probe.wasm`, `libopencdr_jpeg.a`, `manifest.txt`, `check.txt` (gitignored) |
