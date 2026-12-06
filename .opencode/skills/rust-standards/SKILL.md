---
name: Rust standards
description: Mandatory standards for Rust in OpenCDR (`crates/*`). Covers the guest/host crate split, forbid(unsafe), overflow-checked hostile-input handling, True Constructor IoC, <500 LOC cohesion, WASM builds, license rules, and `make fast-check` vs `make check`.
---

# Rust standards (OpenCDR)

Rust powers the IR and its verifier, the policy and limits, the per-format decoders and encoders (compiled to WASM), the metadata parser, the native host and the CLI (`crates/*`).

## 1. Design & architecture rules

1. **Pure, small crates; guests never see hosts.** Illustrative layout (the architect's ADR decides): `opencdr-ir` (frames, canonical codec, verifier), `opencdr-policy` (Policy, Limits, reject taxonomy, resource models), `opencdr-metadata` (allow-listed metadata parsing), per-format guest crates (`opencdr-image-decode`, `opencdr-image-encode`, `opencdr-pdf-*`, …), `opencdr-host` (wasmtime driver), `opencdr-cli`, `opencdr-test-guests` (the hostile guest). Decoders and encoders depend only on `opencdr-ir`/`-policy`/`-meta`, never on each other; guest dependency graphs never contain `wasmtime` or any I/O crate. Enforce with the graph, not with grep.
2. **True Constructor IoC & Zero Globals.** Read `std::env` **only** in a host's composition root (the CLI `main`, or a host binding's constructor), then pass typed dependencies (`Limits`, `Policy`, the engine) through constructors. **Zero** `static mut`, `OnceLock<Mutex<...>>` singletons, test-only env hooks, and single-implementation mock-ceremony traits. Inject concrete collaborators, channels or closures.
3. **Cohesion & workspace reuse.** Production files `<500` LOC, functions `<=6` args, nested `#[derive(Deserialize)]` configs for policy files (never a 30-field flat bag). Search sibling crates before writing a helper: extend the canonical owner (`opencdr-ir` owns frames and the verifier; `opencdr-policy` owns the reject taxonomy) instead of copying enums, readers or limit arithmetic.
4. **Hostile-input handling (everything reachable from input bytes, IR frames, a policy file or host arguments).**
   - `#![forbid(unsafe_code)]` in every guest, IR, policy and meta crate; `unsafe_op_in_unsafe_fn = "deny"` workspace-wide; any other `unsafe` needs `// SAFETY:` and an ADR.
   - **Zero `unwrap()`, `expect()`, `panic!()`, `todo!()` or unchecked `[i]`** outside `#[cfg(test)]`; typed `thiserror` errors mapped to the stable reject taxonomy; error text never interpolates input bytes.
   - Arithmetic on input-derived sizes uses `checked_*`/`try_from`; allocation uses `try_reserve` after the `Limits` check; loops and recursion carry a declared bound.
   - Release profile keeps `overflow-checks = true` and `panic = "abort"`, with `lto` and `opt-level = "s"` or `3` per measurement. A trap is containment, not error handling.
5. **Dependencies & licensing.** Apache-2.0-compatible licenses only (`Apache-2.0`, `MIT`, `BSD-*`, `ISC`, `Zlib`, `Unicode-3.0`, `MPL-2.0` unmodified; never GPL/LGPL/AGPL in shipped WASM). C and C++ codecs are allowed in decoder guests (owner decision on #3), compiled reproducibly with the C toolchain at build time only, hash-pinned, with no imports of any kind (no WASI). Choose each format's codec on merit (licence, scaled decode, memory, determinism), not by language; vet every new crate or C library in `docs/research/` (license, `unsafe` count, streaming, CVE history), and give a C codec the same CVE-corpus entries and fuzz target as any other. Encoders are the exception: they run on the trusted side and attacker-controlled pixels reach them, so encoders are memory-safe Rust only (owner decision on #112). `cargo deny check` (config in `deny.toml`) runs at the epic gate.
6. **WASM builds.** Guests build for a target without OS capabilities (`wasm32-unknown-unknown`, or `wasm32-wasip1`/`-wasip2` if the accepted ABI says so) through `make wasm`; artefacts are reproducible, never committed, and their hashes are recorded for release (`scripts/wasm.sh`, wired by the first guest epic). `rustup target add` is a documented setup step, not a hidden assumption.
7. **Determinism.** No clocks, randomness or hash-map iteration order may influence output bytes.

## 2. Verification

- **Leaf slice verification (single combined run):** `cargo fmt --all && make fast-check` (guard, fmt, clippy with warnings denied, rustdoc, tests, Python/Node host checks that exist, `make wiring` report).
- **Epic / release gate verification:** `make check` (adds `cargo deny`, docs, `make cve`, `make budgets --check`, `make e2e-hosts`, fuzz smoke).
- `cargo clippy --workspace --all-targets --locked -- -D warnings` is the lint bar; never weaken a lint to get green.
