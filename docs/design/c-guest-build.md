# C guest build recipe

Status: implemented for the probe (#124). Governs every C-backed decoder and encoder. Source of the pins:
[C codecs in WASM](../research/2026-12-05-c-codecs-wasm.md); rules: ADR-0001 decision 9.

```sh
make c-guest                          # build the probe twice, compare, check -> dist/c-guest/probe.wasm
bash scripts/c-guest.sh sources       # fetch and verify the pinned libjpeg-turbo and libwebp tarballs
cat dist/c-guest/manifest.txt         # sha256, imports, exports, flags and the SDK pin of the module
```

The probe is the recipe's regression: a decoder-role module that links the libc subset a codec uses and nothing
else. No C guest ships yet; `make c-guest` builds the probe only.

## Flow

```mermaid
flowchart LR
    A[pins and flag table<br/>scripts/c-guest.sh, scripts/wasi-sdk.sh] --> B[fetch wasi-sdk once<br/>SHA-256 checked once per run]
    B --> C1[build a: fresh unpack,<br/>copy sources, compile, link]
    B --> C2[build b: fresh unpack,<br/>copy sources, compile, link]
    C1 --> K1[shape check<br/>wasm_check.py --role c-decoder]
    C2 --> K2[shape check]
    K1 --> D{sha256 a = b?}
    K2 --> D
    D -- yes --> E[dist/c-guest/probe.wasm<br/>manifest.txt]
    D -- no --> F[fail: nothing kept]
```

`make rs-test` builds the probe when `dist/c-guest/.inputs.sha256` (a content hash of `scripts/c-guest.sh`,
`scripts/c-guest/`, `scripts/wasi-sdk.sh`, `scripts/pinned-fetch.sh` and the two checker modules) changed. The host test
`wall_2_c_probe_load_check` then loads the file through the real load check next to the real identify and verifier.

## Pins

| Artifact | Pin | sha256 | Source | Used by |
|---|---|---|---|---|
| wasi-sdk | 34.0 (clang `23.1.0-wasi-sdk`) | `b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4` | GitHub release, x86_64 Linux | every build (verifier and C guests) |
| libjpeg-turbo | 3.2.1 | `6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13` | GitHub tag archive | `sources`; the JPEG decoder (#28) |
| libwebp | 1.6.0 | `93a852c2b3efafee3723efd4636de855b46f9fe1efddd607e1f42f60fc8f2136` | GitHub tag archive | `sources`; the WebP decoder (#30) |

Every pinned download goes through one helper, `fetch_pinned` in `scripts/pinned-fetch.sh`: HTTPS only, a temporary
directory beside the destination, and a SHA-256 check that is fatal. The check runs once per run, on each call, also
on a cache hit. The SDK pin is shared with the verifier: `scripts/verifier-build.sh` sources `scripts/wasi-sdk.sh`,
so there is one pin, one fetch and one cache, `${XDG_CACHE_HOME:-$HOME/.cache}/opencdr/wasi-sdk`, outside the
repository. Changing a pin is a review item.

## Flags

One table in `scripts/c-guest.sh`; a guest adds none of its own.

| Setting | Value | Why |
|---|---|---|
| target | `wasm32-wasip1`, `--sysroot` from the SDK | the SDK's libc, no host headers |
| compile | `-O2 -DNDEBUG -ffunction-sections -fdata-sections -Wall -Wextra -Werror` | dead code goes; warnings fail |
| SIMD, atomics | `-mno-simd128 -mno-atomics` | no SIMD, no threads (the engine refuses both) |
| paths | `-ffile-prefix-map=<work>=c-guest`; sources copied into the work directory | no build path in the module; a cache path with `=` is refused |
| link | `-mexec-model=reactor -Wl,--no-entry -Wl,--gc-sections -Wl,--strip-all` | no `_start`; no names |
| memory | `--initial-memory=1048576 --max-memory=268435456` | the maximum (256 MiB) is declared here; see rule 9 |
| stack | `-z,stack-size=65536` | fixed |
| exports | `--export-if-defined=opencdr_decode` | the entry point the decoder ABI names |
| environment | `SOURCE_DATE_EPOCH=0`; fixed output name `probe.wasm` | a rename changed the bytes in the survey |

## Rules a C guest follows

1. **Imports are the role's, exactly.** A decoder imports `opencdr.read (i64,i64,i64)->i64` and
   `opencdr.write (i64,i64)->i64` (ADR-0001 decision 2), each once. The shape check refuses any other import, and the
   host's load check refuses it again.
2. **No WASI.** wasi-libc's stdio and environment members import `fd_write`, `clock_time_get` and others through
   unrelated objects. `scripts/c-guest/stubs.c` defines `stderr`, `stdout`, `getenv` (returns NULL) and the stdio
   calls (they fail). A defined symbol is never pulled from the archive. The probe calls `fwrite` on its refusal path,
   so the stub is linked; no other stdio function is referenced.
3. **What the probe demonstrates.** The link: these flags, `stubs.c` and the libc members the probe uses
   (`malloc`, `free`, `qsort`, `fwrite`) produce a module with the decoder ABI's imports and export and nothing else.
   What it does not demonstrate: runtime behaviour. It is never run, its refusal path is never taken, and it does not
   call `getenv`, so the `getenv` stub is shipped for the codecs that call it, not exercised by the probe.
4. **No clock, no randomness, no environment** in the guest. The stubs give none of them, and the probe imports none.
5. **No SIMD, threads, or exceptions.** C has no exceptions; the flags above keep SIMD and atomics out.
6. **Bulk memory is allowed.** A C build emits `memory.fill` and `memory.copy`; the decoder role allows them
   (`wall_2_a_decoder_may_use_bulk_memory_and_the_inventory_records_it`). The verifier and identify roles refuse them.
7. **Errors carry no input bytes.** A failure is a status code. The probe's one diagnostic is a fixed string.
8. **Fresh SDK per build, two builds compared.** Each of the two builds unpacks the verified archive into a new
   directory and compiles copies of the sources, so no object from one build reaches the other. The module is copied
   to `dist/c-guest` only when the two SHA-256 values match. The work directories are removed on exit.
9. **The memory maximum is declared, not checked.** The link line fixes the maximum at 256 MiB. The c-decoder shape
   check reads the memory's limits only for the one-memory and shared rules; it does not compare the maximum with any
   bound, and neither does the host's decoder load check (ADR-0001 decision 10). The host caps a run's memory with its
   own limits, not with this number.

## Checks

| Check | Where | What it proves |
|---|---|---|
| checker self-test | `wasm_check.py --self-test` before the build | the rules accept the decoder shape and refuse each fixture for the rule it names (`scripts/wasm_check_cdecoder.py`); the fixtures fail when that rule is off |
| shape check | `wasm_check.py --role c-decoder` on each build | the imports, exports, memory, table and start rules of the role |
| load check | `wall_2_c_probe_load_check` (`make rs-test`) | the real host loads the module next to the real identify and verifier. The C-specific refusals (WASI, two memories, start) are the checker's; the host's own refusals are `wall_2_load_check.rs` |
| reproducibility | two builds in one run | identical bytes for identical inputs on one machine |

The probe is never run through the pipeline. Cross-machine reproducibility is not claimed.

## Plugging in a real guest

The recipe builds one probe today: `build_once` and the `--role c-decoder` check are written for that one module. When
#28 lands, both are generalised to a guest list. A codec guest then adds:

1. its libraries to the `LIBRARIES` table (name, version, URL, SHA-256 from the research note), fetched by `sources`;
2. its own sources under `scripts/c-guest/<guest>/`, its module name and output path, and a row in the guest list;
3. a shape check of its `opencdr_decode` and imports under `--role c-decoder`, and a host test that loads it.

A guest adds no flag outside the flag table, no WASI import and no second link. Its CVE corpus entries and fuzz target
are required by the `cve-corpus` and `fuzz` gates, not by this recipe. The probe stays as the recipe's regression: if a
change breaks the shape, the probe fails first.

## Files

| Path | What |
|---|---|
| `scripts/c-guest.sh` | the recipe: library pins, the flag table, two builds, `sources` |
| `scripts/wasi-sdk.sh` | the SDK pin, fetch and unpack, shared with the verifier |
| `scripts/pinned-fetch.sh` | `fetch_pinned`: the one fetch-and-verify of the pinned downloads |
| `scripts/c-guest/probe.c`, `stubs.c` | the probe and its stdio and environment stubs |
| `scripts/wasm_check.py`, `scripts/wasm_check_cdecoder.py` | the checker and the c-decoder self-test fixtures |
| `crates/opencdr-host/tests/wall_2_c_probe_load_check.rs` | the load-check test |
| `dist/c-guest/` | output: `probe.wasm`, `manifest.txt`, `check.txt` (gitignored) |

The per-library builds of the survey (libjpeg-turbo, libwebp, the others) are not committed yet; they follow #28 and #30.
