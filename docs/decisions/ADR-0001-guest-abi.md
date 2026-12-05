# ADR-0001: Guest ABI, verifier placement and input identification

- Status: Accepted (amended by #128, #152; strategist, 2026-12-05)
- Date: 2026-12-05 (accepted); amended 2026-12-05 (#128, #152)
- Issue: #21 (epic #9); amendment #128 (owner answers on #125, #116)
- Design: [images-ir.md](../design/images-ir.md) §4.1–§4.3, §4.9, §5
- Inputs: [guest-abi.md](../research/guest-abi.md), [node-cpu-budget.md](../research/node-cpu-budget.md), [2026-12-05-c-codecs-wasm.md](../research/2026-12-05-c-codecs-wasm.md), `lean-ir-proofs.md` (branch `83-lean-ir-proofs`); owner decisions OD-2, OD-3, OD-4, OD-10, OD-14 of the epic brief; ADR-0004 decision 8

## Decision

1. **One WASM build, bare core modules, no WASI** (OD-2), on native wasmtime pinned to one exact version everywhere. **One Rust host core** (`opencdr-host`) owns the load check, the checked imports, the pump, the limits, the alternatives loop (decision 11) and the result mapping. `Host::new(HostConfig)` is its only constructor: it builds the engine, compiles the hash-pinned modules once, and owns the epoch ticker (joined on drop). The Rust crate and CLI call it directly; Node holds a `Host` in an N-API class; Python holds one in a native extension class (pending owner question Q1 of the design, default: this shape). The convenience `disarm()` builds a `Host` per call; nothing is created at import.
2. **Two imports, module `opencdr`, every argument a `u64`** (OD-10):

   | Import | Signature | Decoder | Encoder | Identify |
   |---|---|---|---|---|
   | `read(offset, ptr, len)` | `(i64, i64, i64) -> i64` | input at `offset` | verified IR stream at `offset`, monotonic | input `[0, 64)` |
   | `write(ptr, len)` | `(i64, i64) -> i64` | one IR frame per call | output bytes, appended | not imported |

3. **Exports**: `memory` (one, 32-bit, non-shared) and one entry point per role: `opencdr_identify(input_len: i64) -> i32`, `opencdr_decode(input_len: i64, max_width: i32, max_height: i32, max_pixels: i64, options: i64) -> i32`, `opencdr_encode(quality: i32, options: i64) -> i32`. The low 16 bits of the decoder's `options` are the verifier's `flags` (layout code, pages, animation, alpha optional, metadata); bits 16–31 carry the colour-space code (as wide as `VerifierParams.color_space`), and the higher bits `oversize`, the background colour and its strict mode. Return values, option bits, short reads and closed status sets are the guest contract of the design (§4.2). Decoders and encoders run to completion and keep no state between calls.
4. **The checked import**, one implementation: ranges in `u64` with checked arithmetic against `memory.len()` read at this call (`ptr + len`, and `offset + len` for `read`); role caps (`max_ir_frame_bytes`, `max_ir_bytes`, `max_output_bytes`, the identify prefix, the encoder window); a saturating fuel debit `fuel_per_import_call + fuel_per_import_byte × n` (per-call term non-zero); then one copy into or out of one host buffer. A refusal returns `-1`, fixes the attempt's typed `Rejected`, sets the store's fuel to zero and poisons the instance: every later import traps, no export is called again. The cumulative `max_ir_bytes` check here is the only IR-byte total: it bounds every declared page and frame count, honest or not.
5. **Lockstep pump**: exactly one VM runs at a time; the decoder's `write` returns only after the encoder has consumed the frame. The first failure in data order is the outcome, so outcomes are deterministic, and the host holds one frame (`8 + BAND_BYTES` = 524,296 bytes) that both the verifier and the encoder read. Guards close the handoff on every exit: a decoder that returns `0` without `End` is `invalid-ir` (a non-zero status keeps its own code) and the encoder's pending `read` traps unclassified; an encoder that ends first keeps its own outcome and the decoder's next `write` is refused. Every wait is bounded by the attempt's deadline. Threads with rendezvous or wasmtime fibers implement it, with identical behaviour.
6. **Verifier placement** (OD-3): one shared verifier **module**, zero imports, fixed memory (`<= 1 MiB`), fresh per pipeline run, and **a pure step function**: exports `memory`, `opencdr_window() -> i32`, `opencdr_verify_step(frame_len: i64) -> i32`, `opencdr_verify_end() -> i32`. The window holds `VerifierParams` (24 bytes; `flags` carry the policy's layout code and the pages, animation, alpha-optional and metadata bits), the verifier's state (64 bytes, round-tripped and never interpreted by the host) and the first `min(frame_len, 4096)` frame bytes. Only a literal `0` accepts; any other return or an unrecorded trap is `invalid-ir` (the verifier's own fuel and deadline exhaustion are host records, decision 8), handled like an import refusal: the decoder's `write` returns `-1` and poisons, and the frame never reaches the encoder. The state layout is fixed in the design (40 of 64 bytes used); a 2²⁰-frame stress test of constant memory is a slice-1 gate. This export set holds whatever the language; ADR-0004 ships it in Lean. It supersedes `ir-contract` rule 9's location: the shipped verifier is the module, and the Rust reference in `opencdr-ir` is the differential oracle with the fuzz and mutation gates.
7. **Input identification** (OD-14, #116): a capability-free **identify guest** (`no_std`, no bulk instructions) reads at most 64 bytes and returns a format id; the host core maps it through the generated format table, in this order: `0` or an id outside the table is `unknown-format`; an id whose row has no decoder is **`unsupported-format`**, naming the format; a kind outside `allow` is `kind-not-allowed`; all before any decoder exists. The formats without a decoder are HEIC, HEIF, AVIF, vendor-magic camera RAW (CR2, CRW, CR3, ORF, RW2, RAF, MRW, X3F), JPEG 2000 and SVG, recognised by signature, best effort, over the same 64-byte prefix in three precedence groups: offset-0 magic numbers, then the ISOBMFF `ftyp` brands, then SVG's text prologue as a bounded token scan with no XML parsing (design §4.3). Recognition only names the refusal and is never trusted otherwise. A miss is `unknown-format` (an SVG whose prologue runs past the prefix included). A TIFF-based RAW without a vendor magic (DNG, NEF, ARW, PEF, SRW, …) is not a miss: it is identified as TIFF and goes through the TIFF decoder's safe subset, so it is not refused by name. `unsupported-format` (recognised, no decoder at all; remedy: send a JPEG or PNG copy, no OpenCDR setting changes this) is distinct from `unsupported-input` (a decoder exists, and the file uses a feature outside its safe subset, such as JPEG-in-TIFF; remedy: none but another file), so a caller can branch on the code. The verifier re-checks the kind in `Begin`. The host never interprets the document. A compromised identify guest can only route the input to another decoder of an allowed kind, or to a refusal.
8. **Outcome classification**: the first failure in data order; at one point of that order, the host's own records first (fuel, epoch, limiter refused growth, import refusal), then the verifier (`invalid-ir`), then the guest status, mapped through the attempt's policy by one status-to-code table in `opencdr-policy` that every host uses (design §4.2): a refused multi-page or animated input is `pages-not-allowed` or `animation-not-allowed` when that key is `reject`, else `output-not-available` naming the key. An unrecorded trap is `malformed-input` (identify, decoder), `invalid-ir` (verifier) or `internal-error` (encoder). Nothing is read from guest memory to classify, and no runtime error text is forwarded.
9. **C-backed decoders** (OD-4): a Rust glue `cdylib` (exports, fit, resampling, conversions, IR writer) plus the C codec as a pinned wasi-sdk static library without SIMD, threads or exception handling. One heap: C `malloc` family over the Rust allocator (size header, 16-byte alignment, overflow-checked `calloc`/`realloc`, NULL on failure); stack first; stdio stubs fail, `getenv` returns null, no clock; `unsafe` only in the glue's FFI module with `// SAFETY:` proofs. CI fails the build unless the module has exactly the role's imports, one memory and no start function.
10. **Load check** in `Host::new`: imports equal the role's set; exports and signatures present; one non-shared 32-bit memory; at most one table; no start function; the engine refuses every proposal the design does not enable; no bulk instruction in the verifier and identify modules.
11. **Alternatives live in the host core, outside the verifier and the IR** (#125). A policy is an ordered list of 1 to 8 alternatives (more is a usage error; owner decision, Q10); one policy is a list of one. Each attempt is a complete, separate pipeline run (fresh decoder, verifier and encoder VMs, and host frame and output buffers allocated fresh, so nothing of a refused attempt reaches the next) with its own `VerifierParams` and budgets; the verifier never knows alternatives exist. The first attempt that ends `Disarmed` wins and the result carries `matched {position, name}` (`position` 1-based); when every alternative refuses, one `no-alternative-accepted` lists each refusal in order (a list of one returns its own rejection). Before running an alternative's decoder, the host refuses it without a VM when its outcome is already known: (a) from the policy and the input length: `output-not-available` for a depth, channels or colour space its target cannot hold, `input-bytes-exceeded`; (b) from the identify run, which takes no policy and so runs once per document, lazily, under its constant budgets: `unknown-format`, `unsupported-format`, `kind-not-allowed`; (c) from a refusal status an earlier attempt's decoder returned (multi-page or animated input), which skips a later alternative whose own permission would refuse the same input, with the code that alternative's policy maps it to. **For an honest decoder a skip never changes the winner**: it never accepts, and a skipped alternative would have refused that input anyway. A compromised decoder that lies with a refusal status can steer to a later alternative, which equals refusing its own attempt, and cannot loosen any alternative's parameters. A skipped alternative's reason is derived (it names an earlier fact and its own key), so it can differ from the reason a full run would have hit first. Selection is deterministic. Worst case: one identify run plus N full pipeline runs, one after another, so peak memory is the largest alternative's, not the sum (ADR-0003 decision 11).

```mermaid
flowchart LR
  in["input"] --> pre{"alternative i:<br/>refusal already known?"}
  pre -- yes --> next["reason i; next alternative"]
  pre -- no --> id["identify VM (once)"] --> dec["decoder VM"] -- "write: one frame" --> chk["checked import<br/>one host copy"] --> ver{{"verifier step<br/>params of alternative i"}}
  ver -- "0" --> enc["encoder VM"] -- write --> out["Disarmed(matched i)"]
  chk -. "-1, poison" .-> next
  ver -. "≠ 0, trap" .-> next
  next -. "none left" .-> rej["Rejected"]
```

## Open probes (not claimed covered)

Shared memory, memory64, a stale buffer after `memory.grow`, zero length with `ptr` beyond memory, and the verifier called inside the decoder's import under fuel and epoch. The load check and decision 4 address each by construction; a hostile-guest probe per case must still pass on every host before M1.

## Amendments

**2026-12-05, #128** (owner answers on #125 and #116; ADR-0004 decision 8):

- Decision 3: the decoder's `options` carry the verifier's `flags` in their low 16 bits, the colour-space code in bits 16–31 (it was at bits 8–15, which now carry the layout code), plus the background colour and its strict mode; the status set gains "multi-page input refused", "alpha refused", "done, background applied" and "HDR source needs tone mapping" (design §4.2).
- Decision 4: the host's cumulative `max_ir_bytes` check is named as the only bound on declared counts.
- Decision 5: the host frame is `8 + 524_288` bytes; supersedes `8 + 262_144`.
- Decision 6: `VerifierParams` stays 24 bytes; `flags` gain bit 3 (pages), bit 4 (alpha optional) and bits 8–15 (layout code); the state uses 40 of its 64 bytes (page count and pages done join).
- Decision 7: `unsupported-format` for recognised formats with no decoder (HEIC, HEIF, AVIF), checked before `kind-not-allowed`; supersedes "`0` or an unknown id is `unknown-format`" as the only identification refusal.
- Decision 8: the policy-dependent mapping of the pages and animation statuses, in one table in `opencdr-policy`.
- Decision 11 is new: ordered alternatives (at most 8, owner decision Q10), fresh host buffers per attempt, prechecks, the skip invariant, worst case.

**2026-12-05, #152:**

- Decision 7 extended: six no-decoder formats (vendor-magic camera RAW, JPEG 2000 and SVG join HEIC, HEIF and AVIF), the identify precedence groups, the SVG prologue rule, and TIFF-based RAW routed to the TIFF decoder. The prefix stays 64 bytes; no other decision changes.

## Rejected alternatives

- **WASI reactor or component model**: more capabilities; on Node the shim grants env, stdio and clocks (`guest-abi.md` F5); a copy per call for components.
- **i32 arguments**: three runtimes read negative values three ways (F10); `u64` removes the class.
- **Separate `read` and `read_at`**: positional reads cover both; BMP bottom-up and TIFF strips stream.
- **Return `-1` and let the guest continue normally**: it could probe which addresses are in range.
- **Host-side magic sniff, or "the decoder reports the kind"**: the first interprets the document in the host; the second runs every allowed decoder on the input.
- **A push-driven encoder, or a verifier holding state across calls**: guest-global state; a stateful Lean verifier needs effects its proof subset forbids.
- **Pipelined decoder and encoder**: the first failure would depend on scheduling, and the host would hold two or three frames.
- **Python glue over a C-API `libwasmtime`**: a second implementation of the host core, the divergence F10 measured.
- **Alternatives inside one run** (the verifier holds several parameter sets, or the decoder picks one): the decoder would choose the policy, and a compromised one would pick the loosest.
- **A probe decoder run that reports the input's features to the host**: a new channel from the compromised zone into the host and a second decoder VM on every document; the refusal statuses already carry the facts that skip alternatives.
- **Reuse `unsupported-input` for HEIC/HEIF/AVIF**: one code would carry two remedies, and the CLI `change:` line could not tell them apart.

## Consequences

Guest authors implement one export against two imports, using `opencdr-guest`; hosts are bindings over one core; documents run one VM at a time and in parallel with each other; the attempts of a list of alternatives run one after another. Each binding is a native package per platform. Modules that keep bulk instructions are bounded per operation by `max_memory` (ADR-0003).
