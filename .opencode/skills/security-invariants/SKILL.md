---
name: Security invariants & CVE bar
description: MANDATORY security invariants for OpenCDR's two-VM pipeline (decoder VM, IR verifier, encoder VM), metadata handling, resource budgets, Rust discipline and CVE regressions.
---

# Security invariants & CVE bar

OpenCDR's promise is narrow and honest: **it decodes any file in a sandbox and rebuilds a fresh file from a deliberately dumb, verified intermediate representation, so the output depends only on what the verifier accepted.** It does not detect malware, and no page, comment or CLI message may claim it does or promise anything absolute.

```mermaid
flowchart LR
  z0["Z0 input bytes<br/>hostile"] --> h0["host: size cap + magic sniff only"]
  h0 --> z1["Z1 decoder VM<br/>assume compromised"]
  z1 -- "IR frames" --> z2{{"Z2 verifier<br/>the narrow trusted waist"}}
  z2 --> z3["Z3 encoder VM<br/>only ever sees verified IR"]
  z3 --> z4["Z4 output bytes"]
```

Every change must uphold these invariants:

## 1. The two-VM wall

1. **Separate instances, no shared memory.** Decoder and encoder are different WASM instances; the host moves IR frames between them and nothing else. A fresh instance per document; never reuse an instance across documents (state leaks) and never across the two roles.
2. **Zero capabilities.** The guest gets no WASI, filesystem, network, clock, randomness or environment. Its whole host surface is the minimal ABI in `ARCHITECTURE.md` (pull input, push IR, nothing more). A new import is an ADR and a `review-sec` sign-off.
3. **The verifier is the waist.** Every byte the encoder reads has passed the same strict, canonical verifier (skill `ir-contract`). The host parses untrusted input only for the size cap and a magic-number sniff that *selects* a decoder; the decoder re-validates everything.
4. **Typed outcomes.** Every run ends `Disarmed(output)` or `Rejected(code, detail)` with a stable code taxonomy (policy, malformed, limit, trap, verifier). A guest trap, fuel exhaustion, out-of-memory or deadline is a `Rejected` with the host healthy — never a host crash, hang or leak. Error text never carries input bytes, filenames or metadata values.
5. **Deterministic.** The same input and Policy give the same output bytes on every host and every run (no clocks, no randomness, no hash-map iteration order in output). Determinism is what makes cross-host conformance and supply-chain attestation possible.

## 2. Budgets are security

Memory ceiling, fuel/deadline, IR bytes, output bytes, dimension/pixel/page caps: all finite by default, all set **before** instantiation, on **every** host (skill `resource-budgets`). Decompression bombs, pixel floods and lying headers must hit a limit and produce `Rejected(limit)` quickly; they never reach an allocation.

## 3. Rust discipline

- `#![forbid(unsafe_code)]` in guest, IR and policy crates; any `unsafe` elsewhere needs a `// SAFETY:` proof and an ADR. `unsafe_op_in_unsafe_fn = "deny"` workspace-wide.
- No `unwrap`/`expect`/`panic!`/`todo!`/unchecked indexing on anything derived from input. Release builds keep `overflow-checks = true` and `panic = "abort"`: a panic is a trap (contained), but it is never the error-handling strategy; the typed path must be reachable.
- Dependencies: permissive licenses only (Apache-2.0, MIT, BSD-*, ISC, Zlib, Unicode-3.0, MPL-2.0 unmodified). **GPL/LGPL/AGPL are forbidden in shipped WASM** (static linking). C and C++ codecs are allowed in decoder guests (owner decision on #3), compiled reproducibly with the C toolchain at build time only, hash-pinned, with no imports of any kind (no WASI); encoders are memory-safe Rust only (owner decision on #112), because attacker-controlled pixels reach them and their output leaves the sandbox. `cargo deny` runs at the epic gate.

## 4. Metadata is opt-in, allow-listed, and never a passthrough

- **Default: nothing survives.** EXIF, XMP, IPTC, ICC, comments, text chunks, thumbnails, MakerNote, GPS, document info, embedded files, anything trailing the image data: dropped.
- **Orientation is always applied** (pixels rotated/mirrored), and the output carries the normalised orientation. This is correctness, not metadata.
- **Opt-in keeps only what matters**, from an allow-list the architect owns (camera make/model, lens, exposure settings, capture time, GPS position, … ), each field typed, range-checked, charset-limited and length-capped, parsed by one metadata parser (`opencdr-metadata`) that reads only the directories it needs.
- **Two modes:** `keep` (allow-listed fields written into the output by the encoder) and `external` (returned beside the output as typed data, e.g. JSON; the output file stays clean). Metadata travels through the IR as the same dumb, bounded frames as everything else.

## 5. Real-world CVE regression mandate

Every format ships corpus entries (skill `cve-corpus`) for the major past CVEs and bug classes of its media class; each is **rejected** or **disarmed** (output free of the malicious part, canary absent, budgets held) on every host. Fuzz targets guard the verifier and every parser; minimized crashes join `corpus/fuzz/` permanently. Fixtures are inert reproducers with canaries — never working exploits or real malware, never opened outside the harness.

## 6. Never leak, never panic

- No logging of input bytes, metadata values, filenames from input, or output content. Log lines stay <= 2048 bytes.
- Every message that names a limit names the limit's value and the exact setting that changes it, never the offending content.
