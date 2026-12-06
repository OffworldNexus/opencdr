# libjpeg-turbo encoder wasm trap: not reproduced
- Node: #107 (epic #98) - Author: researcher - Date: 2026-12-06

## TL;DR
- **Not isolated; the original trap is still unexplained.** A probe guest that differs from the note's guest ran 160 cases with no trap: 80 cases per build (10 modes × 4 images × 2 sizes), two builds (`-O2`, `-O0 -g`), each on wasmtime 51.0.0 and V8.
- **Encode and decode equal native in all 160 cases** (sha256 of the JPEG; FNV-1a of the decoded pixels). This is not a claim about the note's guest.
- **No library defect observed:** `-Wcast-function-type-strict` gave 0 warnings across the 101 library objects.
- **#75 must not treat the trap as resolved.** The probe differs from the note's guest in the import path, the stubs and the callbacks (next section).
- Sources are committed in `docs/research/2026-12-06-libjpeg-turbo-encoder-trap-probes/` (354 lines, over the ~250 budget; the runs used these files from the repo).

## How the probe differs from the note's guest
The note's encoder reports 0 imports ([C codecs](2026-12-05-c-codecs-wasm.md) line 153). The probe's first link had 7 WASI imports, so it needed stubs:
1. **Imports:** `environ_get`, `environ_sizes_get` (from `getenv` in `jmemmgr.c`), `proc_exit` (from `exit`), and `clock_time_get`, `fd_close`, `fd_seek`, `fd_write` (wasi-libc's `__wasilibc_real.c.obj`, pulled through `clock_gettime.o`, `writev.o`, `lseek.o`, `__wasilibc_fd_renumber.o`).
2. **Stubs (probe only):** stdio, `exit`, `getenv` (returns NULL, instead of the note's `-DNO_GETENV` rebuild), and five `__wasi_*` wrappers. Linked with `--allow-multiple-definition`.
3. **Callbacks:** the probe's `error_exit` records `msg_code` and traps; `output_message` is a no-op; the destination is `jpeg_mem_dest`. The note's guest is not in the repo, so its callbacks are unknown.

## Steps and definitions
Defined once, used by `build.sh`:
- `SDK`: wasi-sdk 34.0, extracted; compiler `$SDK/bin/clang --target=wasm32-wasip1 --sysroot=$SDK/share/wasi-sysroot` (clang 23.1.0-wasi-sdk). Host cmake 3.31.6, cc (Debian 14.2.0).
- `SRC`: `libjpeg-turbo-3.2.1`, extracted. `CFLAGS_WASM="-O2 -DNDEBUG -ffunction-sections -fdata-sections"`; debug build `-O0 -g`.
- Library: `mkdir build && cd build && cmake -G "Unix Makefiles" -DCMAKE_TOOLCHAIN_FILE=$SDK/share/cmake/wasi-sdk-p1.cmake -DWASI_SDK_PREFIX=$SDK -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_FLAGS="$CFLAGS_WASM" -DWITH_SIMD=0 -DENABLE_STATIC=1 -DENABLE_SHARED=0 -DWITH_TURBOJPEG=0 -DWITH_TOOLS=0 -DWITH_TESTS=0 -DWITH_ARITH_DEC=1 -DWITH_ARITH_ENC=1 $SRC && make -j2 jpeg-static`.
- Guest: `$CC $CFLAGS_WASM -I$SRC/src -I<build> -c guest.c`, `$CC $CFLAGS_WASM -c stubs.c`, then `$CC $CFLAGS_WASM -mexec-model=reactor guest.o stubs.o libjpeg.a -o jpeg_guest.wasm -Wl,--no-entry -Wl,--gc-sections -Wl,--max-memory=268435456 -Wl,--allow-multiple-definition -Wl,--export-if-defined=guest_encode …`.
- Native reference: `cc -O2`, the same `guest.c` (its `main` is compiled off-wasm), libjpeg with `WITH_SIMD=0`.
- Pins (from [C codecs](2026-12-05-c-codecs-wasm.md) lines 322-323): wasi-sdk 34.0 `b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4`; libjpeg-turbo 3.2.1 `6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13`.
- Trust on first use: the tarballs are checked against these pins only; no upstream signature was checked. The build ran wasi-sdk clang, cmake and make unsandboxed on this host.
- Stubs by name: `__wasi_clock_time_get`, `__wasi_fd_write`, `__wasi_fd_seek`, `__wasi_fd_close`, `__wasi_fd_renumber` (all return ENOSYS). `exit` is `noreturn` and traps. The `--allow-multiple-definition` flag is probe-only; the shipped recipe is `-DNO_GETENV`, no stdio, `--wrap` for the rest.
- Oracle: each module must have an empty import list (`WebAssembly.Module.imports` on V8, `module.imports` on wasmtime) and is instantiated with an empty import object, one fresh instance per case. Only V8 and wasmtime ran the wasm.

Commands, in the order run (`build.sh` in the probe directory, `WORK` a scratch directory):
1. `build.sh fetch` (both pins `OK` under `sha256sum -c`); `extract` ran in the first pass.
2. `build.sh native` (native reference); `build.sh guest O2 lib-O2 …` (759,064 B). The O2 library `build-lib-O2` came from the first pass with the same flags plus `-fdebug-prefix-map`, not via `build.sh lib`.
3. `build.sh lib O0 "-O0 -g -ffunction-sections -fdata-sections"`, then `build.sh guest O0 O0 "-O0 -g"`.
4. `build.sh lib warn "-O2 -DNDEBUG -Wcast-function-type-strict -Wincompatible-function-pointer-types …"`: 0 warnings in 101 objects (the flag is in `flags.make`). The guest and stubs compile gave 2 warnings, both `-Wbuiltin-requires-header` on the stub declarations of `fprintf` and `fwrite`; they are harmless.
5. `uv run --no-project run_wasmtime.py <guest.wasm> native-enc results-<build>.tsv <work>` for O2 and O0 (wasmtime 51.0.0 and `node run_v8.mjs` in one run).

Result: 80 of 80 cases equal for O2 and for O0 (both encode and decode). The first run of the harness showed 50 decode DIFFs; the cause was the harness printing wasmtime's signed `i32` as hex, fixed with a mask. Results are from the fixed harness only.

Coverage (`results-O2.tsv`, `results-O0.tsv`, full sha256): modes 0, 1, 2 (progressive), 4 (arithmetic), 8 (grayscale), 16 (float DCT), 32 (IFAST), 64 (restart 1), 128 (luma 1×1), 256 (no JFIF); images 0 gradient, 1 xorshift32 noise (seed 0x2545F491), 2 random saturated 0/255, 3 alternating 0/255; sizes 64² and 512². Mode 128 is not a full 4:4:4 test. Mode 264 was checked in the earlier guest only.

Full hashes at 512² for the noise image (the table is copied from the TSV by script):

| mode | image | size | sha256 native | sha256 wasmtime 51.0.0 | sha256 V8 |
|---|---|---|---|---|---|
| 0 | noise | 512 | d3601009ece93edde63997740f1a0399930f3bc30689f0ac9611cd1044b620b1 | d3601009ece93edde63997740f1a0399930f3bc30689f0ac9611cd1044b620b1 | d3601009ece93edde63997740f1a0399930f3bc30689f0ac9611cd1044b620b1 |
| 1 | noise | 512 | f7e0214619360f08f356b36372f0bbeb5d4b118156b537d13a868e0b9d56f1bd | f7e0214619360f08f356b36372f0bbeb5d4b118156b537d13a868e0b9d56f1bd | f7e0214619360f08f356b36372f0bbeb5d4b118156b537d13a868e0b9d56f1bd |
| 2 | noise | 512 | 942925f2467a47cd59986d2b1016044cdbcf8d0ba9a281e441bda5ad1ad9b131 | 942925f2467a47cd59986d2b1016044cdbcf8d0ba9a281e441bda5ad1ad9b131 | 942925f2467a47cd59986d2b1016044cdbcf8d0ba9a281e441bda5ad1ad9b131 |
| 4 | noise | 512 | c18dad76043c7ff2b3fbb815528069b9a6d174e61448610bff4a5e62a424c01b | c18dad76043c7ff2b3fbb815528069b9a6d174e61448610bff4a5e62a424c01b | c18dad76043c7ff2b3fbb815528069b9a6d174e61448610bff4a5e62a424c01b |
| 8 | noise | 512 | d819fbda0c9acb332c58998bdf1bb00e8519d6eacdefd509294e84f3425c93f0 | d819fbda0c9acb332c58998bdf1bb00e8519d6eacdefd509294e84f3425c93f0 | d819fbda0c9acb332c58998bdf1bb00e8519d6eacdefd509294e84f3425c93f0 |
| 16 | noise | 512 | b7f4b099927a15a44f61e35ee71b258db4303ac16f04a4e1ab3f3248ff7cc532 | b7f4b099927a15a44f61e35ee71b258db4303ac16f04a4e1ab3f3248ff7cc532 | b7f4b099927a15a44f61e35ee71b258db4303ac16f04a4e1ab3f3248ff7cc532 |
| 32 | noise | 512 | cb110e5376ad52904f52401966f3f7466ae17737006e67205847d23db70c0995 | cb110e5376ad52904f52401966f3f7466ae17737006e67205847d23db70c0995 | cb110e5376ad52904f52401966f3f7466ae17737006e67205847d23db70c0995 |
| 64 | noise | 512 | b44db490681096322519f7782274493d869a151c3fa4e14cef189431e603c567 | b44db490681096322519f7782274493d869a151c3fa4e14cef189431e603c567 | b44db490681096322519f7782274493d869a151c3fa4e14cef189431e603c567 |
| 128 | noise | 512 | ba06b90bca29e3ad69d6205b4c2658bcffeedb829bf5254c0a6327f63499d1b8 | ba06b90bca29e3ad69d6205b4c2658bcffeedb829bf5254c0a6327f63499d1b8 | ba06b90bca29e3ad69d6205b4c2658bcffeedb829bf5254c0a6327f63499d1b8 |
| 256 | noise | 512 | 20334d0314e30c4e0963728f5b6dc79b7ea1ec17bc14b1aa8e6c4f7add82dd67 | 20334d0314e30c4e0963728f5b6dc79b7ea1ec17bc14b1aa8e6c4f7add82dd67 | 20334d0314e30c4e0963728f5b6dc79b7ea1ec17bc14b1aa8e6c4f7add82dd67 |

## Not observed (replaces "excluded")
- A trap in `jpeg_start_compress`, or anywhere else, in any of the 160 cases.
- Any native/wasm difference in encode or decode in these cases.
- A function-pointer prototype cast flagged by `-Wcast-function-type-strict` in the library.
- In the earlier guest only (not the matrix): baseline encodes from 1×1 to 4096² (4096² is 8,422,763 B). That guest had no decode export.

## Decoder control (actionable)
- The probe's decode path (`guest_decode_self`) assigns only `error_exit` and `output_message` (`guest.c` lines 31-32). The source-manager callbacks are set by libjpeg's `jpeg_mem_src`, not by the probe.
- The decoder guest is not in this repository: `grep -rl 'jpeg_read_header\|jpeg_mem_src\|jpeg_stdio_src' crates hosts` finds 0 files. When it lands, run `grep -rn 'error_exit\|output_message\|emit_message\|format_message\|reset_error_mgr\|init_source\|fill_input_buffer\|skip_input_data\|resync_to_restart\|term_source\|progress_monitor\|init_destination\|empty_output_buffer\|term_destination' <decoder-guest-src>`, build it with `-O0 -g` (the probe's `-O0 -g` wasm keeps the `name` section), and run the trap check on V8 and wasmtime, printing names on any trap.
- This is a correctness control, not a security control: a mismatched indirect call traps, which would show up as a false `Rejected`. The [C codecs](2026-12-05-c-codecs-wasm.md) note already ran the libjpeg decoder: 65535² refused at the header with JERR 41 (line 151; open item 1, line 357), and decode equal at four scales, baseline and progressive, on native, wasmtime and V8 (line 151). The 21/21 decode-case total is in line 9.

## Concrete Recommendations for OpenCDR
1. Do not ship a libjpeg-turbo encoder guest until the note's own guest is replayed; the original open item (line 359) stays open.
2. Any shipped libjpeg guest: `-DNO_GETENV`, no stdio or `exit` import, the zero-import check on instantiation, and this matrix (modes × images × sizes, native against wasmtime and V8) as its regression oracle.
3. Run the decoder grep and `-O0 -g` build above before the next decoder pass.

## Owner-level question (#3 against #112)
AGENTS.md Core principle 8 allows C and C++ codecs compiled to WASM (owner decision on #3). The `rust-standards` and `security-invariants` skills keep encoders memory-safe Rust only (owner decision on #112). For encoders these conflict. Which governs: (a) C encoders allowed, with the corpus and fuzz conditions; or (b) encoders Rust only, with C allowed for decoders? Recommendation: (b) until the libjpeg-turbo encoder trap is explained and a guest that matches the shipped recipe passes this matrix.

## Unverified
- The note's own encoder guest and its 0-import build (line 153); the probe is not that build.
- The shipped recipe itself (`-DNO_GETENV`, `--wrap`): not built here; the probe's stubs were used.
- Licences: libjpeg-turbo (IJG, BSD-3, zlib) per [C codecs](2026-12-05-c-codecs-wasm.md) line 124; wasi-libc per line 134; the wasi-sdk 34.0 and compiler-rt notices are unverified (line 135).
- Tarballs: trust on first use (no upstream signature). Reproducibility on a second machine: not run.
- Fuel metering, memory caps and trap stacks under wasmtime: not exercised (no trap occurred).

## Developer Experience Implications
- The public encoder surface does not change: policy keys stay `quality` and `optimise`; the mode flags stay inside the guest.
- Byte-equal output to native on the tested images lets a C encoder hide behind the same policy keys, with one pinned hash per configuration.

## Sources
- [C codecs](2026-12-05-c-codecs-wasm.md): lines 9, 124, 134, 135, 151, 153, 322-323, 357, 359.
- `AGENTS.md`, Core principle 8 (worktree copy).
- Probe sources and results: `docs/research/2026-12-06-libjpeg-turbo-encoder-trap-probes/` (`guest.c`, `stubs.c`, `build.sh`, `run_v8.mjs`, `run_wasmtime.py`, `results-O2.tsv`, `results-O0.tsv`).
