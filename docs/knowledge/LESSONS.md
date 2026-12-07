# Lessons

Non-obvious traps and their fixes, appended by `expert` and `researcher`. Read before touching the area. Newest last.

## Seeded at bootstrap

- **First crate:** Cargo rejects `members = ["crates/*"]` while `crates/` is empty, so the workspace starts with `members = []`. The epic that creates the first crate switches it to `["crates/*"]`, commits `Cargo.lock` (the Makefile uses `--locked`) and adds `[lints] workspace = true` to each crate. Each crate also inherits every `[workspace.package]` field (`version`, `edition`, `rust-version`, `license`, `repository`, `publish`), otherwise Cargo warns about unused fields.
- **Gates that are not wired:** `make cve`, `budgets`, `e2e-hosts`, `fuzz` and `wasm` print `NOT WIRED` until `scripts/<name>.sh` exists; `make wiring` fails while any is missing. A wired gate must fail when it ran zero tests.
- **Corpus files are never opened by hand:** only `make cve` and the fuzz targets touch them (AGENTS.md rule 9).
- **No `python`/`python3`/`pip`:** use `uv run --no-project` and `uvx --offline`.
- **wasmtime 51 flags for memory types (#99):** `wasm_threads` defaults on but `Config::shared_memory` defaults off, so a shared import compiles yet the host cannot create its `SharedMemory`; `wasm_memory64` defaults off. In wasmtime-py 51.0.0 these are setter properties (`cfg.wasm_threads = True`) and `MemoryType.is_64` / `is_shared` are properties, not methods; `SharedMemory` fails to link (`TypeError` from the ctypes pointer type), so shared memory cannot be run from Python yet.
- **V8 accepts shared, i64 and module-defined memory with no flag (#99):** `WebAssembly.Module.imports` never lists a memory the module defines, so the host's own i32 memory only refuses imports; a section scan before instantiation is the only guard for a defined memory. A host that builds memory from the guest's declared type is exposed.
- **wasmtime 51 public check for defined memory (#99):** `Module::resources_required().num_memories` counts memories the module defines (imports excluded), so a Rust host needs no binary scan for that case.
- **jpeg-decoder: native and wasm32 run different code (#100):** with `default-features = false`, native builds spawn a `std` thread per component when the output width is above 128 (`decoder.rs:252` compares the width with itself) and use the SSSE3 IDCT; wasm32 is hard-wired to the scalar immediate worker. Native 64-bit runs of a hostile header race (ABORT or `Err` on the same input), so they neither predict nor reproduce the wasm32 result; a 32-bit native build with the immediate worker matches it.
- **Wasm traps hide their kind and depend on scan length (#100):** with `panic = "abort"`, a panic, an allocation refusal and an index error all surface as `TRAP(UnreachableCodeReached)`. With overflow checks off, a JPEG wrap traps only after one MCU row of scan bytes (a 4-byte scan returns `Err`); with checks on it traps before the scan is read, so a hostile test with a short scan returns `Err` on the unchecked build and passes for the wrong reason.
- **wasm32 C guests: check imports before the first run (#107):** wasi-libc pulls clock, fd and exit imports in through unrelated members (`getenv` in `jmemmgr.c`, `clock_gettime.o`, `writev.o`, `lseek.o`); stubs with `--allow-multiple-definition` removed all 7 in a probe, which is not the shipped recipe.
- **Copy hashes by script, not by hand (#107):** a hand-typed hash showed a false DIFF on a byte-identical pair, and wasmtime's signed `i32` printed as hex gave 50 false decode DIFFs; regenerate result tables from the TSV.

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

## Hostile guest arguments and shared memory (#197)

- **A blocked `memory.atomic.wait32` is stopped by V8 but not by the two wasmtime mechanisms tried (epoch, fuel).** Both stopped an ordinary loop in the same probe, yet a wait with timeout -1 ran until `timeout` killed it (Rust: defined memory in all three modes, imported memory with epoch and with fuel, one run each; wasmtime-py: defined memory). V8 stopped it with `Worker.terminate()` or a `vm` timeout. Neither epoch nor fuel bounds the wait on wasmtime, so refuse shared memory at `Config`.
- **wasmtime-py 51.0.0 cannot link a `SharedMemory` import.** `wasmtime/_sharedmemory.py:78` wraps an existing pointer in `ctypes.pointer` again, so `Linker.define` and `Instance()` raise `TypeError: ... LP_LP_wasmtime_sharedmemory`. Issue bytecodealliance/wasmtime-py#318 is open and no newer release exists; the binding also has no defined-memory accessor, so a Python host cannot see a module-defined memory.

## Image encoder probes (#207)

- **Probe encoders at odd and even sizes on each axis.** A width sweep at height 1 makes every row odd, so pixel checks mean nothing for the even rows.
- **Test panics in both the release profile and an overflow-checked build.** Cargo's release default has overflow checks off, so a panic that appears only in a checked build can be a silent wrap for downstream users.

## Encoder trust gate ADR (#209)

- **The encoder guest's sink is append-only.** Its `write` import has no seek, so a container writer that patches offsets afterwards (the TIFF prototype's IFD chain, a RIFF size) runs only against a seekable test sink. In the guest, write each TIFF page's IFD before its strips and hold only that page's compressed strips. A RIFF writer holds its output until `End`.
- **Picking a fast compressor in `png` does not remove `flate2`.** `png` 0.18.1's header writer compresses `iCCP` (`encoder.rs:674–696`) and compressed text (`text_metadata.rs:318–360`) with `flate2` whatever compression is set, and it picks the stream compressor at run time. Only an encoder that does not link `png`'s `Encoder` is free of `flate2` by construction; #209 therefore writes PNG in-house over `miniz_oxide`.
- **Pillow is not a 16-bit PNG oracle beyond gray.** Like 16-bit TIFF, Pillow reduces 16-bit gray-alpha, RGB and RGBA PNG to 8 bits. Check those layouts with a reader that keeps 16 bits.
- **Check a gate note's output allow-list against the ADR's output decisions.** The #123 and #147 allow-lists left out the generated colour description and the `keep` EXIF that ADR-0002 decisions 5 and 6 require, which would have failed every Display P3 or `keep` output.

## Host tests need the verifier module (#239)

- **`cargo test` alone fails on a fresh checkout.** The host tests load `dist/verifier/verifier.wasm` (built from the generated `Tables.v1`) through `opencdr-testkit`. `make rs-test`, and so `make fast-check` and `make check`, depend on that file, so it is built with Lean and the pinned wasi-sdk when it is missing or older than its inputs. `make rs-test-light` skips `opencdr-host` and prints that it did.
- **CI caches the module in two keys.** `verifier-tools` (`~/.elan`, `~/.cache/opencdr`) restores by prefix. `verifier-output` (`dist/verifier`, `proofs/.lake`) is exact-key only: a restored file gets a fresh mtime, so a prefix match would let make skip a rebuild of stale sources. elan is installed only when `lake` is absent, from the v4.5.0 release pinned by SHA-256.
- **The guest test modules are built once, outside the tests, into `dist/guests`.** `make rs-test` (and `make guests`) runs `scripts/wasm.sh`, whose one table holds the flags of every module; it builds each module and copies it to a fixed path, then checks `identify.wasm`; a stamp over the sources, `Cargo.lock` and `scripts/wasm.sh` decides when it runs again. Tests read those files and never build. A nested cargo build inside a test waits on the outer run's target-directory lock forever, and an inherited `CARGO_ENCODED_RUSTFLAGS` outranks `RUSTFLAGS` without any error, so the one build tool removes it.
- **Staleness and link-map names.** Restored caches and fresh checkouts have arbitrary mtimes, so the verifier module follows a content stamp (`dist/verifier/.inputs.sha256`), never file timestamps. A link-map object name must be anchored (`/<name>.o:(`): an unanchored `[^/ ()]+\.o` matched the mktemp directory `build.oXXXXXX` as a phantom object and failed CI.

## Embedded modules, the public crate and the CLI (#169)

- **Make expands a rule's prerequisites when it reads the rule.** `rs-lint: $(MODULES_BUILT)` written above the line that defines `MODULES_BUILT` silently depends on nothing, so a fresh checkout compiles without its embedded modules. Define the variable above every Rust target that uses it.
- **`Policy::builder().metadata_groups(empty)` is a usage error** ("names no group"). A rebuilt policy (the interim budgets are filled that way) must pass the groups only when there are some; the rebuild's error was mapped to `internal-error`, so every default-budget run exited 4 until the test that compares the rebuilt and explicit policies caught it.
- **`toml` 1.x gates `Table` and `Value` behind `serde`.** `default-features = false, features = ["parse"]` alone fails with "no `Table` in the root"; the `serde` feature is enabled for the value tree only (no derive).
- **`channels = auto` keeps RGB for a grey input** (alpha only when the source has it). A test that compares a grey source with the output must expand each sample to three equal channels.

## Host bindings and the cross-host gate (#170)

- **One value path, one parser.** A binding maps its native values to `PolicyValue` mechanically and calls `Policy::from_values`, which spells each value as the CLI's text and calls `from_pairs`. A key or value rule written in a binding would drift from the CLI; the e2e gate exists to catch that, and it only works because the parser is shared.
- **Engine construction is the cost, not disarm.** In the debug addon, `Engine::new` compiles the four modules in about 8 s; a disarm of a small PNG takes about 3 ms. A Node test file that built an engine per call ran for four minutes. Tests share one engine; the convenience `disarm()` is for the quickstart and the comparison that needs it.
- **`pytest` from the repository root collects `tools/tests`.** The project's `testpaths` only apply when pytest starts inside the project, so the Makefile passes `hosts/python/tests` explicitly.
- **Unused `#[napi]` functions are dead code in the test build.** A `check_policy` export with no caller failed `clippy -D warnings` under `--all-targets`; the Node host validates at disarm, so the function went.
- **`unsafe_code` is `deny`, not `forbid`, in the two native crates.** pyo3 and napi macros expand to exported `unsafe` symbols; the crates write none of their own.
- **The rejection text is shared, so the bindings say CLI flags.** `Rejected::render()` names `--max-dimensions` and `--oversize fit` on every host, which keeps the rejection byte-identical across the CLI and the bindings. The `key` field carries the snake_case setting for each host to map; a binding-spelled change line would need a per-host text table.

## C guest recipe (#124)

- **A C stub must match the SDK's declaration of `stdio` objects.** wasi-sdk 34 declares `extern FILE *const stderr` and `stdout`; a stub written `FILE *stderr = NULL` fails with "redefinition with a different type". Define them with the header's `const`.

## Rust reference verifier (#133)

- **`max_pixels = 0` is refused at different frames by the two verifiers.** `VerifierParams::from_bytes` refuses it at the first step, while `Spec.lean` admits the params and refuses the first header; the verdict agrees and only the refusal index differs, so the differential must compare verdicts before indices.
- **Follow the spec's refusal index, not the wire owner's (#133 pass 2).** The shipped module and `Spec.lean` admit a zero side and a zero `max_pixels` as params, and both refuse at the first header. The reference now reads the params as the spec does (`RefParams`), and the vectors name frame 1. Pass 1's expectation of frame 0 came from `VerifierParams::from_bytes` and was wrong; the zero-width vector is renamed to match.
- **A differential needs a negative control before it is trusted (#133 pass 2).** Refusing `max_pixels = 0` in the reference (the pass-1 behaviour) failed the zero-pixel vector and seed 1, stream 22, at frame 0. A green differential that was never shown red proves nothing.
- **cargo-mutants exits 2 on any missed mutant.** The gate reads `mutants.out/outcomes.json` and judges the ratio (`scripts/mutants-gate.sh`), so a non-zero cargo-mutants status is not the verdict.
