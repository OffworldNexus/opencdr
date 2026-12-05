---
status: Accepted
owner: architect
issue: "#9 (tasks #21, #22, #23)"
---
# Images: guest ABI, IR v1 and resource model

The technical design behind [ADR-0001](../decisions/ADR-0001-guest-abi.md) (guest ABI), [ADR-0002](../decisions/ADR-0002-image-ir.md) (image IR) and [ADR-0003](../decisions/ADR-0003-resource-model.md) (resource model). The ADRs record the decisions; this page carries the byte layouts, the rules and the plan. Owner decisions are cited as **OD-n** (numbering of the epic #9 brief); open owner questions as **Q-n** (§11).

## 1. Developer experience target

The policy a user types for "images no bigger than 2048×2048, no PDFs, EXIF off":

```console
$ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048
$ opencdr disarm --allow image < upload.bin > clean.webp            # a pipe; binary never goes to a TTY
$ opencdr disarm anim.gif -o clean.webp --allow image               # exit 3
error[animation-not-allowed]: the input is animated; animation = reject
  change: add --animation keep
```

=== "Python"

    ```python
    from opencdr import Policy, disarm
    result = disarm(data, Policy(allow={"image"}, max_dimensions=(2048, 2048)))
    if result.status == "rejected": print(result.code, result.key, result.limit)
    ```

=== "Node"

    ```js
    const result = await disarm(data, { allow: ["image"], maxDimensions: [2048, 2048] });
    if (result.status === "rejected") console.log(result.code, result.key, result.limit);
    ```

=== "Rust"

    ```rust
    match disarm(&data, &Policy::new().allow(Kind::Image).max_dimensions(2048, 2048)) {
        Ok(d) => std::fs::write("clean.webp", d.bytes)?,
        Err(r) => eprintln!("{} {:?} {:?}", r.code, r.key, r.limit),
    }
    ```

EXIF is off because `metadata` defaults to `none`; PDFs are refused because `allow` names only `image`. A 4000×3000 photo comes out 2048×1536 (`oversize` defaults to `fit`, OD-6), and the result says so.

**The result** is the same shape on every host: Rust `Result<Disarmed, Rejected>`, Python and Node a tagged object (`status: "disarmed" | "rejected"`), never a bare exception or a message string.

| Type | Fields |
|---|---|
| `Disarmed` | `bytes`, `format`, `encoder` (id and version, e.g. `webp-lossy 0.2.0`), `width`, `height`, `frames`, `fitted` (bool), `metadata` (typed fields, only with `metadata = "external"`) |
| `Rejected` | `code` (stable), `key` (the setting that changes it, or none), `limit` (its value, or none) |

**Policy keys** (OD-12): identical on the CLI, in `policy.toml`, Python (`snake_case`), Node (`camelCase`) and Rust (builder methods), parsed once by `opencdr-policy` (`Policy::from_toml`, `Policy::from_pairs`); bindings never translate key by key. Flags override the file; an unknown key or value is `error[usage]`, exit `2`, naming the valid ones. A key conflicts with another only when both are set explicitly; defaults never conflict.

| Key | CLI flag | Default | Values | Rejection it can cause |
|---|---|---|---|---|
| `allow` | `--allow` | none | `image` | `kind-not-allowed` |
| `max_dimensions` | `--max-dimensions` | generated | `WxH`, the output box | `dimensions-exceeded` (only with `oversize = "reject"`) |
| `max_pixels` | `--max-pixels` | generated | output pixels summed over all frames | `pixels-exceeded` |
| `oversize` | `--oversize` | `fit` | `fit`, `reject` | `dimensions-exceeded`, `pixels-exceeded` |
| `animation` | `--animation` | `reject` | `reject`, `keep` | `animation-not-allowed` |
| `metadata` | `--metadata` | `none` | `none`, `keep`, `external` (CLI: `--metadata-out meta.json`; stdout never carries metadata) | none |
| `color_space` | `--color-space` | `srgb` | `srgb`, `display-p3` | none |
| `output_format` | `--output-format` | `webp` | `webp`, `png` | `output-not-available` |
| `quality` | `--quality` | `70` | `1`–`100`; lossy WebP only | usage error if set explicitly with `png` or `lossless` |
| `lossless` | `--lossless` | `false` | WebP only | usage error if set explicitly with `png` |
| `max_input_bytes` | `--max-input-bytes` | generated | size with unit | `input-bytes-exceeded` |
| `max_ir_bytes` | `--max-ir-bytes` | generated from `max_pixels` | size with unit | `ir-bytes-exceeded` |
| `max_output_bytes` | `--max-output-bytes` | generated | size with unit | `output-bytes-exceeded` |
| `max_memory` | `--max-memory` | generated, **per VM** | size with unit | `memory-exceeded` |
| `max_fuel` | `--max-fuel` | generated, per VM | CPU units, not seconds | `fuel-exceeded` |
| `max_time` | `--max-time` | generated | wall-clock backstop per document | `time-exceeded` |

```toml
# policy.toml
allow = ["image"]
max_dimensions = "2048x2048"
oversize = "fit"
animation = "reject"
metadata = "none"
output_format = "webp"
quality = 70
max_memory = "256MiB"
```

There is no `max_frames` (OD-7). Defaults are generated from the resource model (§6), never typed in. A process needs at most `4 × max_memory + max_input_bytes + max_output_bytes + 8 + 262_144` bytes per document in flight (four VMs: identify, decoder, verifier, encoder; the verifier and identify VMs are far smaller). `opencdr budget image 4000x3000 --format jpeg [--policy policy.toml]` prints per-VM memory, fuel, IR bytes and a measured seconds estimate from the same model as the generated page `docs/reference/resources.md`.

**Rejections** say what, why and what to change, never input bytes or wasmtime's error text:

| Code | Means | `change:` line |
|---|---|---|
| `kind-not-allowed` | identified kind not in `allow` | `add --allow <kind>` |
| `unknown-format` | the identify guest matched no supported format | the supported list |
| `unsupported-input` | recognised format, feature outside the safe subset (e.g. JPEG-in-TIFF) | the supported list for that format |
| `malformed-input` | recognised format, broken structure | none: the file is broken |
| `dimensions-exceeded`, `pixels-exceeded` | output over the cap under `oversize = "reject"` | `--oversize fit` or a larger cap |
| `animation-not-allowed` | animated input, `animation = "reject"` | `--animation keep` |
| `*-bytes-exceeded`, `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | a resource cap | the key and a larger value |
| `output-not-available` | the target cannot hold this image | another `--output-format` |
| `invalid-ir` | the verifier refused the decoder's output | report the input's format and size |
| `internal-error` | a fault in the encoder or host core | report the input's format and size |

CLI exits: `0` disarmed, `2` usage, `3` rejected (every code but `internal-error`), `4` internal-error. `--version`, `help`, `NO_COLOR` and per-stream TTY rules as in the charter.

## 2. Goals and non-goals

Goals: the smallest guest ABI that runs one set of WASM modules on all hosts (OD-2); an IR that holds only what WebP and PNG output needs; decode at target size (OD-6); a verifier contract a pure-Lean implementation can meet (OD-3); resource formulas the measurement test can hold to. Non-goals: 16-bit samples (Q2), HEIC/AVIF, PDF and fonts (reserved, §4.8), content integrity, detecting anything.

## 3. Requirements

- **R1** Every guest imports at most `opencdr.read` and `opencdr.write`, exactly as §4.2; the host refuses any module with another import, a shared or 64-bit memory, more than one memory, or a start function.
- **R2** Every import argument is a `u64`; the host checks every range in `u64` without overflow before any write, copy, fuel debit or cursor change, and refuses with `-1`.
- **R3** After a refusal the document's outcome is fixed and the instance is poisoned.
- **R4** The identify guest names the format; the host refuses `unknown-format` or `kind-not-allowed` before any decoder is instantiated.
- **R5** Every frame crosses the verifier before the encoder can read it; the encoder reads the host's copy, never decoder memory.
- **R6** The IR v1 frame set and rules are exactly §4.4–§4.7.
- **R7** Output dimensions never exceed `max_dimensions`; output pixels over all frames never exceed `max_pixels`; both are verifier rules.
- **R8** Resampling is integer-only; outcome and output bytes are identical on Rust, Python, Node and the CLI, and across runs.
- **R9** Metadata text satisfies §4.7 on every output path (file and typed return).
- **R10** Every VM (identify, decoder, verifier, encoder) runs under its memory cap, fuel budget and the document deadline; each exhaustion is its own typed rejection, identical in shape on every host.
- **R11** Every format ships a resource model (§6) holding `measured <= model <= 1.25 × measured`.
- **R12** No input byte, metadata value, file name or runtime error text appears in a rejection.

## 4. Architecture

### 4.1 Pipeline, lockstep and composition root

```mermaid
sequenceDiagram
  participant H as host core
  participant I as identify VM
  participant D as decoder VM
  participant V as verifier VM
  participant E as encoder VM
  H->>I: opencdr_identify(input_len)
  I-->>H: format id (or 0)
  Note over H: format table → kind → allow?
  H->>D: opencdr_decode(input_len, box, max_pixels, options)
  loop one frame at a time (lockstep)
    D->>H: write(ptr, len)
    H->>V: window = params | state | frame prefix; opencdr_verify_step(len)
    V-->>H: 0 and the next state
    H->>E: resumes E's pending read with this frame
    E->>H: write(output bytes) … then read(next offset)
    H-->>D: write returns len
  end
  H->>V: opencdr_verify_end()
  H-->>H: Disarmed iff all four conditions of §4.2 hold
```

**Lockstep.** Exactly one VM runs at any time. The decoder's `write` returns only after the encoder has consumed that frame and asked for the next one (or returned). The order of every event is therefore fixed by the data, so the outcome and the first failure are deterministic, and the host holds exactly one frame: the verifier's input and the encoder's window are the same host copy. Decoder and encoder each run to completion on their own stack; lockstep is implemented with two threads and rendezvous handoffs, or with wasmtime fibers (observable behaviour identical; the implementer chooses).

**Close rule.** A guard on each side closes the handoff on every exit (return, trap, refusal, poison). The first failure is the outcome; the other side is woken and its result discarded. If the decoder returns `0` without `End`, the host records **peer closed before End** (`invalid-ir`; a non-zero decoder status, or a failure recorded earlier, keeps its own code) and the encoder's pending `read` traps without being classified (it never sees `0`, which would encode a truncated stream). If the encoder ends first, its own status or record is the outcome (`output-not-available`, `output-bytes-exceeded`, `internal-error`) and the decoder's next `write` returns `-1` and poisons without adding a record. Every wait is bounded by the document deadline (`max_time`), which also covers host-side blocking that the epoch cannot interrupt.

**Composition root.** `opencdr_host::Host::new(HostConfig)` is the only constructor: it builds the wasmtime `Engine` (§6.1), compiles the hash-pinned modules once, runs the load check, and starts the epoch ticker thread, joined in `Drop`. `Host::disarm(&self, input, &Policy)` creates fresh stores and instances per document. The Rust crate and CLI call it directly; the Node addon holds a `Host` in a class instance and runs `disarm` off the JS thread; the Python extension holds it in a `#[pyclass]` and releases the GIL (Q1). The convenience `disarm(data, policy)` on every host constructs a `Host` for that call and drops it (documented cost: module compilation); services construct one `Host` and reuse it. Nothing is created at import: no `OnceLock`, no static engine, no import-time ticker. Only the CLI `main` and binding constructors read the environment.

### 4.2 Guest ABI v1

Module `opencdr`; `u64` arguments are `i64` reinterpreted as unsigned.

| Import | Signature | Decoder | Encoder | Identify |
|---|---|---|---|---|
| `read(offset, ptr, len)` | `(i64, i64, i64) -> i64` | input bytes at `offset` | the verified IR stream at `offset` | input bytes, only `[0, 64)` |
| `write(ptr, len)` | `(i64, i64) -> i64` | exactly one IR frame | output bytes, appended | not imported |

| Export | Signature | Role |
|---|---|---|
| `memory` | one 32-bit, non-shared memory | every guest |
| `opencdr_identify(input_len)` | `(i64) -> i32` | identify: a format id, `0` = unknown |
| `opencdr_decode(input_len, max_width, max_height, max_pixels, options)` | `(i64, i32, i32, i64, i64) -> i32` | decoder status |
| `opencdr_encode(quality, options)` | `(i32, i64) -> i32` | encoder status |

**Guest contract.**

| Call | Returns | Notes |
|---|---|---|
| `read` | bytes copied, `0 <= n <= len`; short counts are normal; `0` = end of input (decoder, identify) or end of the IR stream after `End` (encoder) | the guest owns the buffer at `ptr`; nothing is allocated for it by the host |
| `write` | `len` on success | decoder: one complete frame per call; encoder: any chunk |
| either | `-1` = refused | the guest should return at once; the outcome is already fixed and later imports trap |
| decoder status | `0` done; `1` malformed-input; `2` unsupported-input; `3` dimensions-exceeded; `4` pixels-exceeded; `5` animation-not-allowed; `6` internal-error (unknown option bit) | |
| encoder status | `0` done; `1` output-not-available; `6` internal-error | |
| identify | a format id from the generated table, else `0` | the host refuses an id outside the table as `unknown-format` |

`options` (decoder): bit 0 animation kept; bits 1–2 metadata (`0` none, `1` keep, `2` external); bit 3 oversize reject; bits 8–15 colour space id. Encoder: bit 0 lossless; bit 1 write metadata. Every other bit is zero.

**The checked import**, one implementation in the host core, in this order:

1. Ranges in `u64`, checked arithmetic: `ptr + len <= memory.len()`, re-reading the memory length at this call (never cached across a call or a `memory.grow`); a zero `len` with `ptr > memory.len()` is refused. `read` also checks `offset + len` without overflow; an `offset >= input_len` (decoder, identify) copies nothing and returns `0`.
2. Role caps: identify `offset + len <= 64`; decoder `write`: `len >= 8`, `len <= max_ir_frame_bytes`, cumulative `<= max_ir_bytes`; encoder `write`: cumulative `<= max_output_bytes`; encoder `read`: `offset` inside the current frame window.
3. Fuel debit from the caller's store: `fuel_per_import_call + fuel_per_import_byte × n`, saturating, with `fuel_per_import_call > 0` so empty calls are not free; too little fuel traps (`fuel-exceeded`).
4. Copy into, or out of, one host buffer. For decoder `write`: the verifier reads the first `min(len, 4096)` bytes of that buffer, and the encoder reads the same buffer; decoder memory is never read twice.
5. Return the count.

A refusal in step 1 or 2 records the typed reason, returns `-1`, sets the store's fuel to `0` (the guest traps at its next fuel check), and poisons the instance: every later import traps and no export is called again (OD-10). A guest that returns status `0` after a refusal is still `Rejected`.

**Disarmed** iff the decoder returned `0`, the encoder returned `0`, `opencdr_verify_end` returned `0`, and no refusal was recorded. Otherwise the outcome is the first recorded failure in lockstep (data) order; at one point of that order, the host's own records (fuel trap, epoch trap, limiter refused growth, import refusal), then the verifier's code (`invalid-ir`), then the guest status. A trap with no host record maps to `malformed-input` (identify, decoder), `invalid-ir` (verifier: an input-triggered trap is not a fault of trusted code) or `internal-error` (encoder). The host never reads a code from guest memory and never forwards a runtime error's text.

**Encoder read window.** The encoder reads the verified IR as one byte stream by absolute offset. The current frame is `[s, e)`: `offset < s` is refused (no rewind); `offset == e` blocks for the next accepted frame (lockstep handoff); reads are clipped at `e`; `0` after `End`.

**Verifier module** (OD-3; any language, pure Lean preferred). Zero imports; one memory whose minimum equals its maximum (`<= 1 MiB`); no state between calls: it is a pure step function, and the host round-trips its state record.

| Export | Signature | Meaning |
|---|---|---|
| `opencdr_window()` | `() -> i32` | offset of the window `params (24) | state (64) | frame (4096)`; the host checks it fits the memory once per instance |
| `opencdr_verify_step(frame_len)` | `(i64) -> i32` | reads params, state and `min(frame_len, 4096)` frame bytes, never beyond; on `0` writes the next state |
| `opencdr_verify_end()` | `() -> i32` | `0` iff the state is complete (`End` seen, every declared count met) |

`VerifierParams` v1 (24 bytes, owned by `opencdr-ir`): `ir_version u16`, `kind u16`, `max_width u32`, `max_height u32`, `color_space u16`, `flags u16` (bit 0 animation kept, bits 1–2 metadata), `max_pixels u64`; every step re-checks them (`ir_version = 1`, sides `<= 65_535`, flags known). The initial state is 64 zero bytes; the host never interprets it. Text rules need no state across calls, because a `Meta` frame is always seen whole. State v1 (32 bytes used, the rest zero):

| Field | Type | Field | Type |
|---|---|---|---|
| `phase` (expect Begin, ImageHeader, Meta, FrameStart, Rows, End; done) | `u8` | `layout` | `u8` |
| `last_meta_field` | `u16` | `width`, `height` | `u32` each |
| `frame_count`, `frames_done` | `u32` each | `meta_count`, `meta_done` | `u32` each |
| `rows_done` (current frame) | `u32` | | |

Only a literal `0` accepts; any other code or an unrecorded trap is `invalid-ir`; fuel and deadline exhaustion of the verifier store are host records (`fuel-exceeded`, `time-exceeded`) like any VM's. The verifier gets a fresh instance per document, a constant fuel budget per call and the document deadline. Every quantity the verifier converts to an unbounded integer is below 2³¹ (sides, band bytes, text lengths); totals stay `u64` and are only compared (`lean-ir-proofs.md`, wasm32 bignum trap). Per-call heap use must return to its starting point; that relies on runtime frees the Lean spike did not measure, so a 2²⁰-frame stress test asserting a constant high-water mark is a slice-1 gate.

**Load check** (in `Host::new`): imports equal the role's set; exports present with these signatures; one memory, not shared, 32-bit; at most one table; no start function; the engine refuses every proposal not enabled in §6.1; the verifier and identify modules contain no bulk-memory or table-bulk instruction (ADR-0003); the check records every other module's bulk-instruction inventory for the resource page. Modules are hash-pinned in a table compiled into the host core (role, format, sha256, ABI version).

### 4.3 Identification, decoders and C-backed guests

**Identify guest** (`opencdr-identify`, `no_std`, built for `wasm32v1-none`, `forbid(unsafe)`): reads at most 64 bytes, matches magic numbers, returns a format id. The host maps ids to kinds through the generated format table in `opencdr-policy`; `0` or an id outside the table is `unknown-format`, a kind outside `allow` is `kind-not-allowed`, both before any decoder exists. So no parser of a disallowed **kind** runs while the identify guest is honest. A compromised identify guest can route the input to any decoder of an allowed kind; that decoder is in Z1 anyway and refuses or emits harmless IR. Short magic numbers (BMP, TIFF) only cause refusals downstream. The verifier re-checks the kind in `Begin`.

**One decoder module per format**: PNG, JPEG, GIF, WebP, BMP, TIFF. Animated decoders count frames in a pre-scan over positional reads (GIF blocks, APNG `acTL` cross-checked against `fcTL` chunks, WebP `ANMF` chunks) before emitting `ImageHeader`; the pre-scan is part of `fuel_decode`.

**C-backed guest layout** (libjpeg-turbo, libwebp; OD-4):

```mermaid
flowchart TB
  subgraph mod["decoder module: one .wasm, no import beyond the ABI"]
    glue["Rust glue (cdylib, no_std + alloc)<br/>exports · fit · resampling · colour · IR writer"]
    alloc["one heap: Rust allocator behind C malloc / calloc / realloc / free"]
    c["C codec static library (wasi-sdk pinned, -mno-bulk-memory, no SIMD, no threads, no EH)"]
    stubs["stubs: stdio fails, getenv = NULL, no clock"]
    glue --> c --> alloc
    c --> stubs
  end
  mod -- "read / write only" --> host["host"]
```

- C `malloc` stores the size in a 16-byte header and returns 16-byte-aligned memory; `calloc` and `realloc` use `checked_mul` and `checked_add` and return `NULL` on overflow; `malloc(0)` returns a unique minimal block. Growth goes through `memory.grow` under the store limit; codec-internal caps stay unlimited (libjpeg `max_memory_to_use = 0`), so the host can attribute `memory-exceeded`.
- Header checks before allocation in the glue (libwebp has no dimension check: `WebPGetFeatures` first).
- libjpeg's `error_exit` executes `unreachable`; the host maps the trap.
- Stack first in the link (`--stack-first`), so a stack overflow traps instead of corrupting the heap.
- The only `unsafe` is the glue's FFI module, with `// SAFETY:` proofs. CI fails the build unless the module has exactly the role's imports, one memory, no start function, and no SIMD, atomics or exception instruction. Bulk-memory instructions are avoided where the toolchain allows (`-mno-bulk-memory`, glue-provided `memcpy`/`memset` instead of wasi-libc's); otherwise the memory cap bounds them (ADR-0003).

### 4.4 IR v1 wire format

!!! note "Pending the ADR amendment for #125/#128"
    Layouts become channels {gray, gray+alpha, RGB, RGBA} × depth {8, 16} chosen by policy, and `C` below reads bytes per pixel. `max_pixels` bounds each picture, not the total over frames. Pages get a `page_count` slot. The amendment rewrites this section; the Lean spec (`proofs/`, ADR-0004) already has these shapes.

Little-endian. Each frame is `tag u32`, `body_len u32` (with `8 + body_len` = the `write` length), then the body. Counts are declared before what they count:

```text
stream    = Begin ImageHeader Meta{meta_count} Frame{frame_count} End
Frame     = FrameStart Rows{ceil(H / band_rows)}
band_rows = max(1, floor(BAND_BYTES / (W × C)))
```

| Tag | Frame | Body | Rules |
|---|---|---|---|
| `0x0001` | `Begin` | `magic u32 = "OCIR"`, `ir_version u16 = 1`, `kind u16 = 1` (image) | first, once; kind = expected kind |
| `0x0101` | `ImageHeader` | `width u32`, `height u32`, `layout u16`, `color_space u16`, `frame_count u32`, `loop_count u32`, `meta_count u32` (24 bytes) | below |
| `0x0102` | `Meta` | `field u16` + the field's value (§4.6) | fields strictly ascending, each once |
| `0x0103` | `FrameStart` | `delay_ms u32` | `0` for a still, `<= 655_350` |
| `0x0104` | `Rows` | `band_rows_i × W × C` sample bytes, nothing else | length derived; any byte is a valid sample |
| `0x0002` | `End` | empty | last |

`ImageHeader`: `1 <= width <= max_width <= 65_535`, same for height; these are the **fitted, oriented output** dimensions. `layout` `1` = RGB8 (`C = 3`), `2` = RGBA8 (`C = 4`, straight alpha). `color_space` = the policy's. `frame_count >= 1`, `> 1` only if animation is kept, and `frame_count × width × height <= max_pixels` (`u64`, checked). `loop_count = 0` for a still, else `<= 65_535` (`0` = forever). `meta_count = 0` when metadata is `none`, else `<= 14`.

Constants: `BAND_BYTES = 262_144` (`524_288` = 2¹⁹ for the ADR amendment for #125/#128, fixed by ADR-0004 decision 8; 16-bit samples little-endian); `CONTROL_WINDOW = 4096` (every frame other than `Rows` is at most this long and is seen whole); `max_ir_frame_bytes = 8 + BAND_BYTES`. Every band holds at least one row because `MAX_SIDE × bytes per pixel <= BAND_BYTES` for every layout (a kernel-checked fact of the spec in `proofs/`). Band height is derived, so one picture has exactly one IR encoding.

**Rows are judged by header and length.** The verifier accepts a `Rows` frame from its tag and its length against the derived band size; its samples carry no grammar, so the verifier never parses them (at most the first 4096 bytes sit in its window). This is sound because the host passes the encoder the very buffer whose length the verifier judged, and takes the length from the import argument.

**Colour space** (OD-8): a row of the closed, generated `ColorSpace` table in `opencdr-ir` (`1` sRGB, `2` Display P3), never an ICC profile or a string. The decoder converts (component: follow-up survey, permissive and memory-safe preferred, runs in the decoder VM); the encoder writes a description generated in-repo from the table. HEIC/AVIF need new rows (wide gamut, PQ/HLG) and auxiliary-image frames (alpha planes, gain maps): IR changes by ADR, never format-specific frames.

**Animation** (OD-7): the decoder composes disposal and blending on its canvas and emits full canvases at the fitted size; the encoder never composes. Under `fit`, frames fit the box and the whole animation fits `max_pixels` (per-frame budget `floor(max_pixels / frame_count)`, pending Q3). The encoder returns `output-not-available` if its format cannot animate (both M1 targets can).

### 4.5 Decode at target size and resampling

The decoder reads the header and the EXIF orientation, fits the oriented size, and declares it in `ImageHeader` before any row (OD-6). Fit (integer only, `opencdr-pixels`): never upscale; if `w × bh >= h × bw` then `out_w = bw`, `out_h = max(1, (h × bw + w / 2) / w)`, else symmetrically; then the largest `out_w` (binary search, same rounding) whose area fits the per-frame budget. Under `oversize = "reject"` the decoder returns status `3` or `4`; a courtesy, since the verifier bounds the output either way.

Scaling happens while decoding: libjpeg-turbo DCT scaling to the smallest `M/8 >= target`, libwebp scaled output, then one integer area-average resampler streaming input rows into `out_w` accumulators (exact rational coverage, `u64`, alpha-weighted, round half up). Orientations 3–8 (1 and 2 stream row by row) need the fitted frame before the first row: `C × P` in the decoder (§6).

### 4.6 Metadata frames

Opt-in only; the decoder parses the allow-listed directories (`opencdr-meta`) and converts legacy charsets to UTF-8 (OD-9). Keys are ids from this closed table in `opencdr-ir`, never input strings; numbers stay numbers.

| Id | Field | Type and range |
|---|---|---|
| 1 | `camera_make` | text, `<= 64` bytes |
| 2 | `camera_model` | text, `<= 64` |
| 3 | `lens_model` | text, `<= 64` |
| 4 | `artist` | text, `<= 256` |
| 5 | `copyright` | text, `<= 256` |
| 6 | `description` | text, `<= 1024` |
| 7 | `capture_time` | `year u16` 1–9999, `month u8`, `day u8` (valid for the month), `hour u8` 0–23, `minute u8` 0–59, `second u8` 0–59 |
| 8 | `capture_utc_offset` | `i16` minutes, −720 to 840, multiple of 15 |
| 9 | `exposure_time` | rational `u32/u32`, both `>= 1`, reduced |
| 10 | `f_number` | rational, as 9 |
| 11 | `iso` | `u32`, 1 to 16,777,215 |
| 12 | `focal_length` | rational, as 9 |
| 13 | `gps_position` | `lat_e7 i32` ±900,000,000, `lon_e7 i32` ±1,800,000,000 |
| 14 | `gps_altitude_mm` | `i32`, ±1,000,000,000 |

Text is `byte_len u16` (1 to the cap) then the bytes. A reduced rational has `gcd(num, den) = 1`. An honest decoder runs each value through the same `opencdr-ir` predicate before emitting it and **drops** a field that fails (never repairs it), so a quirky EXIF string loses that field, not the document. `keep` writes fields into the output (WebP `EXIF`, PNG `eXIf`, generated from typed values by `opencdr-meta`); `external` returns them typed beside a clean file, from the same verified frames.

### 4.7 The metadata text predicate (OD-9)

Pinned to one Unicode version (the research pinned 18.0.0) and generated by a `uv` script into committed literal range tables in `opencdr-ir`, each UCD file's SHA-256 recorded, cross-checked by an independent library (U2 method of `lean-ir-proofs.md`).

1. **UTF-8**: shortest form; no surrogates; nothing above U+10FFFF; no truncated sequence.
2. **Allowed code points**: assigned; `NFC_Quick_Check = Yes` (a `Maybe` code point is admitted only where it cannot compose, so the field stays NFC: Q7, ADR-0004 decision 9, pending the #125/#128 amendment); General Category not `Cc`, `Cf`, `Cs`, `Co`, `Cn`, `Zl`, `Zp`; not `Noncharacter_Code_Point`; not `Default_Ignorable_Code_Point`; except the context set of rule 4.
3. **NFC**: canonical ordering holds (adjacent `a, b` with `ccc(b) != 0` have `ccc(a) <= ccc(b)`). With rule 2 this is the UAX #15 quick check answering YES, so the string is NFC without running normalisation.
4. **Context set** (amended by ADR-0004 decision 9, proposed): LRM, RLM, ALM anywhere (Q4 default). LRI, RLI, FSI each open an isolate closed by a PDI in the same string, depth `<= 4`; a stray PDI or an open isolate is refused. ZWJ only directly after a virama (`ccc = 9`, RFC 5892 A.2). ZWNJ after a virama, or between joining contexts per RFC 5892 A.1 (`(L|D) T* ZWNJ T* (R|D)`, pinned `DerivedJoiningType.txt`). Variation selectors: only U+FE0E and U+FE0F, directly after a base listed in the pinned `emoji-variation-sequences.txt`; every other selector (VS1–VS14, U+E0100–E01EF, Mongolian FVS) is refused.
5. **Hard deny**, whatever the tables say: every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of the pinned UCD outside the context set, surrogates, noncharacters. With rule 4, every accepted text leaves the bidi explicit-embedding state around it unchanged (theorem T5 of ADR-0004, proved).
6. **Length**: declared before the bytes, `>= 1`, `<=` the field's cap.

Rejected alternative: the U2 list of `lean-ir-proofs.md` (no marks, no spaces other than U+0020, no bidi controls at all): simpler to prove, but it refuses the paired isolates and joiners OD-9 allows and most Indic text. Mixed-script and confusable text passes (#61); the guarantee protects the machine, not a reader.

### 4.8 Reserved, not implemented (OD-13)

Recorded so M2 extends IR v1 without relaxing it. Each item is a future ADR.

- **Nested content.** An embedded stream (a PDF's image or font) leaves the parent decoder through a host-routed channel that never feeds an encoder, and runs its own identify → decoder → verifier → encoder pass in fresh VMs. The parent IR names a child by position only (the k-th child frame is the k-th child run), with the child's kind and its own limits carved from the parent's; never bytes, offsets or ids. Depth and count are fixed constants. The parent encoder receives the child's verified result, never its input bytes.
- **Fonts and glyphs.** Fixed-width outline frames: a font header (`glyph_count`, `units_per_em`) declared first, then per glyph an advance, a contour count and a point count before fixed-width points. No font name, hinting program or table blob.
- **Text-to-glyph map (`ToUnicode`).** One entry per glyph in glyph order (position, not id), each a bounded count of `u32` scalars under the §4.7 code-point rules. No strings in the pixel path.

### 4.9 Crates and dependency edges

| Crate | Owns | Depends on |
|---|---|---|
| `opencdr-ir` | frames, constants, `VerifierParams`, `ColorSpace`, `MetaField`, predicate tables, the Rust reference verifier | nothing |
| `opencdr-policy` | `Policy`, `Limits`, codes, format table, resource models, defaults | `opencdr-ir` |
| `opencdr-guest` | ABI wrappers, IR writer and stream reader | `opencdr-ir` |
| `opencdr-pixels` | fit, resampler, orientation, colour conversion | `opencdr-ir` |
| `opencdr-meta` | allow-list readers (decoders) and EXIF/`eXIf` writers (encoders) | `opencdr-ir` |
| guests: `opencdr-identify`, `opencdr-dec-*`, `opencdr-enc-*`, `opencdr-test-guests` | one module each | `opencdr-guest`, `opencdr-ir`, and `opencdr-pixels` / `opencdr-meta` as needed; never a host crate, never each other |
| `opencdr-verifier` | the shipped verifier module (Lean, ADR-0004) | `opencdr-ir` tables only |
| `opencdr-host`, `opencdr` (public crate), `opencdr-cli`, Node and Python bindings | engine, load check, pump, results | `opencdr-policy`, `opencdr-ir` |

`cargo tree` edges are a slice-1 gate. This shape supersedes `ir-contract` rule 9's "the verifier lives in `opencdr-ir`": the shipped verifier is the module; the Rust reference in `opencdr-ir` keeps `forbid(unsafe)`, the fuzz target and the ≥ 85 % mutation gate, and is the differential oracle. The Lean module's gate is `make proofs` (ADR-0004 decision 6).

## 5. Security

**If the decoder is fully compromised, the worst thing the encoder can be asked to write is** an 8-bit RGB or RGBA picture in the policy's colour space, at most `max_dimensions` per frame and `max_pixels` over all frames, with arbitrary sample values (the total over frames is replaced by a per-picture cap, pending the #125/#128 amendment), at most `frame_count` frames with delays up to 655 s and a loop count up to 65,535; and, only when the caller opted into metadata, at most 14 typed fields from a fixed table whose numbers are range-checked and whose text satisfies the pinned predicate of §4.7. The encoder reads only bytes the verifier either checked or classified as samples of a band whose length it derived, from the host's single copy. A compromised identify guest can only route the input to another decoder of an allowed kind; a compromised decoder can also refuse, burn its own memory, fuel and time, or make one refused import call.

**Trust boundaries.** Z1: identify and decoder VMs. Z2: the verifier module plus the host's checked imports. Z3: the encoder VM (memory-safe Rust, OD-4). H: host core and wasmtime.

**Impossible in the output** (no frame can carry them): input-chosen EXIF, MakerNote, XMP (XXE), IPTC, ICC, comment, `tEXt`/`iTXt`/`zTXt` and thumbnail structure (the encoder writes only EXIF and colour descriptions it generates from typed values); trailing data, foreign chunks and appended archives (GIFAR, PNG+ZIP, JPEG+HTML as separate structures); input-chosen Huffman tables, chunk layouts or LZW codes; bidi embeddings and overrides in metadata (Trojan Source, CVE-2021-42574, for overrides); default-ignorable and format characters other than the context set of §4.7.

**Bounded, not impossible**: decompression bombs (the 28-byte VP8L file decoding to 2 GiB, PNG zlib bombs, TIFF `StripByteCounts` 2³¹−1) end as `memory-exceeded` or `fuel-exceeded`; pixel floods and lying headers (65535², 16383²) end the same way or are fitted; decoder memory-corruption CVEs (libwebp CVE-2023-4863, libjpeg-turbo CVE-2020-35538 and CVE-2023-2804, giflib CVE-2018-11490 class) are contained by the decoder VM and reduced to some valid IR or a rejection; endless frames by the declared counts, `max_ir_bytes` and fuel.

**Not covered** (documented): bugs in the verifier, the encoder, wasmtime or the host core; a convincing but wrong picture; decoder-chosen byte patterns surviving inside the encoded pixel stream (stored or weakly compressed deflate blocks can carry them, so callers serve output with its real content type and `nosniff`); blank, confusable and context characters in opted-in metadata; downstream viewers' bugs on valid but unusual output (e.g. 65535×1). Memory-safe encoders remove the memory-corruption class of CVE-2023-1999, not logic errors; well-formed output is a test obligation (round-trip with an independent decoder, encoder fuzzing from valid IR).

**Encoder trust gate** (Z3 is where a bug writes attacker-influenced bytes): before an encoder ships, a `cargo geiger` inventory of its whole tree (e.g. `crc32fast` and `simd-adler32` under `png` contain `unsafe`), a vendored source review of the exact pinned versions, no `build.rs` that fetches or generates code, a recorded maintainer, and an ADR for each `unsafe`-bearing dependency that stays.

**Open hostile-argument probes** (not claimed covered, OD-10): shared memory, memory64, a stale buffer after `memory.grow`, zero length with `ptr` beyond memory, and the verifier called inside the decoder's import under fuel and epoch. The load check and §4.2 address each by construction; each probe must still run on every host.

## 6. Resource model

Formulas, tags and caps are in [ADR-0003](../decisions/ADR-0003-resource-model.md). Changes against `image-resources-draft.md`: `F` is bounded by `max_pixels` (`F × P <= max_pixels`), not `max_frames`; the host buffer is one constant frame (`8 + BAND_BYTES`), not `r × W × C`; the verifier's memory is a constant; decoders gain the resampler term `k_acc × W`, the orientation term `C × P` and a colour-conversion term; WebP decode uses libwebp (OD-4); **the default lossy WebP encoder moves from `band` to `frame (out)`**, because the pure-Rust encoders take the whole picture. The draft's open items resolve as: D1 whole-frame variants accepted under the memory budget, stated as pixel budgets; D2 lossy default; D3 native fuel on every host; D4 positional reads; D5 non-interlaced still GIF streams; D6 measured; D7 PNG target; D8 `max_pixels` replaces `max_frames`; D9 epoch backstop.

### 6.1 Engine configuration (identical on every host)

`consume_fuel(true)` with `operator_cost` weights from the measurement; `epoch_interruption(true)` (backstop, OD-11); `StoreLimits`: `memory_size = max_memory` (verifier and identify: their fixed sizes), `table_elements = 65_536`, one instance, one memory, one table; NaN canonicalisation on; threads, memory64, multi-memory, SIMD, relaxed SIMD, exceptions, GC, tail calls and the component model off; WASI absent from the build (OD-2). Bulk memory and reference types stay enabled for Rust `std` guests. The wasmtime version is pinned exactly and identical on every host, because fuel counts depend on it.

## 7. Alternatives considered

- **A richer IR** (ICC passthrough, 16-bit samples, sub-rectangle animation frames, palettes): each adds bytes or rules WebP and PNG output do not need, and each is a field a compromised decoder could fill.
- **A native verifier per host**: three implementations; `guest-abi.md` F10 shows naive hosts diverge on 20 trivial cases (OD-3).
- **A stateful verifier instance across calls**: needs mutable state in Lean (`IO.Ref` is outside the verifier subset) or glue-held heap objects; a pure step function with a host-held state record is simpler to prove and keeps memory constant.
- **Pipelined decoder and encoder** (one-slot channel, both running): faster on one document, but the first failure depends on scheduling and the host holds two or three frames. Lockstep is deterministic; parallelism comes from running documents side by side.
- **Host-side magic sniff**: the host would interpret the document (OD-14).
- **Decoder reports the kind, no identify step**: every allowed decoder would have to see the input first.
- **Encoder as a push-driven state machine**: guest-global state across calls.
- **Buffering all IR, then encoding**: O(IR bytes) host memory.

## 8. Lab-first validation plan

- **Hostile guest** (`opencdr-test-guests`), every host, allowed and hostile path in each test, zero input bytes in rejection text:
  - ABI: the 20 F10 cases with `u64` arguments; `len` near 2⁶⁴; `offset + len` overflow; `write` with `len = 0` and `len = 8` (`Rows`); a refusal followed by more calls (trap); a refusal on the last import followed by status `0` (still `Rejected`); the decoder never writes (`invalid-ir`); the decoder returns `0` without `End` (`invalid-ir`); the encoder returns `output-not-available` while the decoder still writes (`output-not-available`); the verifier store runs out of fuel (`fuel-exceeded`); the open probes of §5; a module importing `environ_get`, `fd_write` or `clock_time_get` (refused at load, one test each).
  - Verifier: unknown tag, wrong version, repeated header, counts that do not multiply out, `frame_count × W × H` overflow, band length off by one, `Rows` before `FrameStart`, `Meta` out of order or repeated, each text rule broken, trailing frame after `End`, missing `End`, a control frame over 4096 bytes, each `u32` field set to 2³¹ and 2³²−1 (no trap, `invalid-ir`), a dirty window tail, a verifier store out of fuel, 2²⁰ control frames (constant high-water mark).
  - Determinism: a guest that fails on both sides of one frame, 1,000 runs, identical outcome.
- **Corpus** (via `cve-lab`, inert, with each decoder's slice): CVE-2023-4863; the 28-byte VP8L bomb; 16383² and 65535² headers per format; progressive JPEG coefficient planes at 65500² and scan-script bombs; PNG zlib bomb (16384² grey), Adam7, palette index out of range; TIFF `StripByteCounts` 2³¹−1, strip, tile and IFD offsets and IFD loops; BMP RLE deltas, negative heights, bitfield masks; giflib CVE-2018-11490 class; GIF and APNG frame rectangles outside the canvas; animated WebP `ANMF` geometry; 100,000 one-pixel GIF frames; animated input without opt-in; orientations 5–8 at the pixel budget; polyglots PNG+ZIP and JPEG+HTML; pixels carrying ZIP and HTML markers (expect a valid file decoding to the same pixels); malicious ICC profile; EXIF text overlong UTF-8, non-NFC, bidi overrides, an isolate left open, isolate depth 5, ZWJ without a virama, ZWNJ between two right-joining letters, VS16 after a non-emoji base, VS1 after a CJK ideograph, an IVS selector, a Mongolian FVS (expect `Disarmed`, field dropped).
- **Fuzz**: the verifier (stream and step), identify, every decoder, every encoder fed by valid IR.
- **Conformance**: the Lean and Rust verifiers differential-tested (OD-3), plus `make proofs` (ADR-0004 decision 6: theorems with the standard axioms, the verifier-subset audit, kernel cases, artifact checks, mutants); cross-host byte identity on the image ladder; the resource measurement (§6).

**Proposed `TESTING_PLAN.md` changes** (pure stories, for the human gate): IMG-2 "images that are too large are fitted by default, and the result says so; refusing them is a setting"; IMG-5 "animated images are refused unless animation is kept; a kept animation fits the total pixel budget" (total budget pending the #125/#128 amendment); IMG-8 "lossy WebP by default, lossless WebP or PNG on request, the same choice on every host"; IMG-9 "colours come out in the requested colour space, sRGB by default"; IMG-4 gains "a metadata field that is not clean text is dropped, never rewritten".

## 9. Vertical implementation slices

Each is blocked on the `TESTING_PLAN.md` validation above, ships with its decoders' corpus entries and fuzz targets, and is verified with `make fast-check`.

1. **Walking skeleton: PNG in, PNG out, Rust host and CLI.** `opencdr-ir` with the **whole** v1 grammar, `Meta` rules and predicate tables included (the accepted set never changes under `ir_version = 1`); the verifier module behind §4.2's exports (from the Rust reference until #86 lands); `opencdr-policy`, `opencdr-guest`, `opencdr-pixels` (fit, resampler, orientation); identify guest; PNG decoder and encoder; `opencdr-host` (lockstep, close rule, load check); CLI with pipes and exit codes; hostile guest; `cargo tree` edge gate. Defaults provisional until slice 2's budgets. Stories IMG-1 (PNG), IMG-2, IMG-3, IMG-6, WALL-1–4, HOST-3, RES-3, CVE-3 (verifier).
2. **Default output and the C-backed decoders.** WebP encoders (lossy default behind the encoder trust gate, lossless), JPEG and WebP decoders (C-backed, toolchain and import gate), colour conversion, resource models and `make budgets` with generated defaults, the coverage ledger. Stories IMG-1, IMG-8, IMG-9, RES-1, RES-2, RES-4, CVE-1 and CVE-2 for these formats.
3. **GIF, BMP, TIFF, animation and metadata.** The three Rust decoders, canvas composition and pre-scans, APNG and animated WebP output, `opencdr-meta` readers and writers, `external` metadata. Stories IMG-1, IMG-4, IMG-5, IMG-7, CVE-1 for these formats.
4. **Three hosts.** Python extension and Node addon over `Host`, deny tests, cross-host byte identity, hash-pinned modules, THIRD-PARTY notices. Stories HOST-1, HOST-2, DX-1, DX-2.

## 10. Review resolution

| Finding | Resolution |
|---|---|
| arch B1, sec 3: deadlock on early exit | §4.1 close rule: guards close the handoff on every exit, encoder `read` without `End` traps, waits bounded by the deadline |
| arch B2: outcome depends on scheduling | lockstep (§4.1): one VM runs at a time, first failure in data order; 1,000-run test (§8) |
| arch 3, sec 3: two or three frames in the host | lockstep makes the verifier's input and the encoder's window one host copy; step 4 of §4.2 forbids a second read of decoder memory |
| arch B4: stateful verifier not shown implementable | the verifier is a pure step function; the host round-trips a 64-byte state; fresh instance per document; 2²⁰-frame stress test |
| arch 5: verifier traps reported as `internal-error` | a non-resource verifier trap is `invalid-ir`; hostile `u32` ≥ 2³¹ cases added |
| arch 6, sec 6: predicate gaps | §4.7 states its relation to U2 as a rejected alternative, adds the ZWNJ joining branch, names the selector ranges and files, states the `NFC_QC = Maybe` exclusion; decoders drop failing fields; artifact check is a gate |
| arch 7: frame count unknown up front | counting pre-scan in animated decoders, charged to `fuel_decode`; ADR-0002 marks Q3 pending |
| arch 8: table ownership cycle, metadata writers | §4.9: `opencdr-ir` owns the shared tables; `opencdr-meta` writes; `ir-contract` rule 9 superseded as stated |
| arch 9: composition root | `Host::new` (§4.1) |
| arch 10, 11: slice order and size | the full grammar is in slice 1; corpus and fuzz travel with each decoder; WALL and HOST-3 in slice 1; CVE-2 in slice 2. Splitting slice 2 further was declined: the brief asks for 3–4 slices; slice 2 stays one gate with two decoders |
| arch 12: `ir_bytes` constant, encoder class change | ADR-0003 uses 56 bytes; §6 states the class change |
| sec 1, 7; DX 2: overclaims | §5 rewritten: input-chosen structure impossible, decoder-chosen byte patterns in pixels and context characters not covered, CVE-2023-4863 moved to bounded, CVE-2023-1999 limited to memory corruption |
| sec 2: verifier store limits, acceptance rule, dirty window, params | §4.2 verifier paragraph |
| sec 4: checked-import gaps | §4.2 steps 1–3 and refusal paragraph (fuel set to 0, non-zero per-call debit, saturating arithmetic) |
| sec 5: per-op cap left open | ADR-0003: the verifier and identify modules carry no bulk instruction (load check); C-backed modules avoid them where the toolchain allows; every other module is bounded by the memory cap, with the worst latency on the generated page; Q6 for a tighter cap |
| sec 8: identify trust | §4.3 says "per kind, while identify is honest"; R10 names every VM |
| sec 9: C guest `unsafe` boundary | §4.3 allocator, overflow, stack-first and CI rules |
| sec 10: encoder dependency trust | §5 encoder trust gate |
| sec 11, arch 2: test gaps | §8 lists |
| DX B1: no typed result | §1 result table and per-host branches; `fitted` and `encoder` fields |
| DX 3, 4: CLI craft and messages | §1 pipe example, `--metadata-out`, exit codes, per-code `change:` table, code definitions |
| DX 5: `quality` default vs `png` | only explicit settings conflict |
| DX 6: memory naming and `budget` | per-VM wording, process total formula, `opencdr budget` specified |
| DX 7: guest contract | §4.2 guest contract table; ADR-0001 no longer says "one function" |
| DX 8: `policy.toml` | sample and parsing rules in §1 |
| DX 9: owner questions inside ADRs | moved to §11; ADRs mark the affected decisions "pending Q-n" with the default |
| DX 10: diary and missing colour term | dispositions and the crate snapshot moved here (§6, §11); colour term added to ADR-0003 |
| DX 11: published pages contradict the design | follow-ups for `policy.md`, `guides/images.md`, `reference/resources.md` (outside this task's paths) |
| DX 12: fallback encoder changes output | `Disarmed.encoder`; a fallback is a documented output change |
| re-check arch N1: verifier fuel classified twice | verifier fuel and deadline are host records like any VM's |
| re-check arch N2: closed handoff untyped | "peer closed before End" → `invalid-ir`; an encoder that ends first keeps its outcome; both in §8 |
| re-check arch N3: 64-byte state unspecified | state v1 table (32 bytes); the heap claim is a slice-1 stress gate |
| re-check arch N4: import-time default `Host` | convenience `disarm()` builds a `Host` per call; nothing at import |
| re-check DX: MAJORs 3–12 unconfirmed | each mapped in this table; the CLI sidecar beyond `--metadata-out` and the published pages are follow-ups |

## 11. Open owner questions

Each has a default the design uses until answered; none blocks slice 1 except Q1 for slice 4.

Pending the ADR amendment for #125/#128: Q2 and Q3 are settled by the owner (16-bit layouts chosen by policy; `max_pixels` per picture, no total over frames). Until the amendment lands, the 8-bit and total-budget wording in §1, §3, §5, §8, ADR-0002 decisions 2 and 4 and the decisions index describes the superseded shape.

- **Q1 Python packaging.** (a) a native extension embedding `opencdr-host` and a statically linked lean wasmtime (**recommended**: one host implementation, identical rejections by construction); (b) a lean `libwasmtime` shared library driven by Python code that re-implements the host rules.
- **Q2 16-bit samples.** (a) IR v1 is 8-bit only, 16-bit PNG and TIFF reduced deterministically (**recommended**); (b) add `RGB16`/`RGBA16` now for lossless PNG fidelity.
- **Q3 Animation under `fit`.** (a) frames shrink so the whole animation fits `max_pixels` (**recommended**); (b) frames fit the box only, and a total over `max_pixels` is `pixels-exceeded`.
- **Q4 Bidi marks.** (a) LRM, RLM, ALM open no scope and are allowed anywhere (**recommended**, the default in the spec: they are not explicit formatting characters, so theorem T5 holds with them); (b) only inside an isolate.
- **Q5 Multi-page TIFF.** (a) first page only, the drop documented (**recommended** for M1); (b) pages as frames under `animation = "keep"`; (c) refused unless a new key allows pages.
- **Q7 Text with `NFC_Quick_Check = Maybe` code points** (found at #86; **resolved** by the strategist in ADR-0004 decision 9: option (b), extended to `ccc > 0` marks after a starter without a decomposition, which covers the nukta and al-lakuna). Rule 2 refuses all of them, which drops ordinary Bengali (U+09BE), Tamil (U+0BBE), Malayalam (U+0D3E), Oriya, Kannada and Telugu vowel and length signs, Sinhala al-lakuna (U+0DCA, a virama, so Sinhala ZWJ conjuncts never pass), the Devanagari nukta (U+093C) and Hangul conjoining jamo. (a) keep, documented, field dropped; (b) admit a `Maybe` code point of `ccc = 0` when no primary composite exists for (previous code point, it), which is exact for those characters and needs one pair table and Hangul arithmetic (**recommended**); (c) a full NFC check in the verifier.
- **Q6 Per-operation length cap for modules that keep bulk instructions** (Rust `std` guests, possibly C-backed ones). (a) the memory cap (**recommended**; one operation moves at most `max_memory`, about 30 ms at 256 MiB measured); (b) a 1 MiB cap by rebuilding Rust `std` without bulk memory (nightly-only today) or moving to `no_std` codecs.

`webp-lossy` maturity (OD-5 check, no change proposed): licence MIT OR Apache-2.0; `forbid(unsafe)` in its own code (dependency tree to be inventoried by the trust gate); within 0.2 dB of libwebp on three photos; published 2026-12-02 with 41 tests; wasm determinism, large-size memory and fuzzing unmeasured. The default ships only through the gates of ADR-0002; otherwise `image-webp` lossy is the default.
