# OpenCDR — Architecture

This document records the decisions OpenCDR has accepted and the invariants every design keeps. The image decisions are in [ADR-0001](docs/decisions/ADR-0001-guest-abi.md) (guest ABI, verifier placement), [ADR-0002](docs/decisions/ADR-0002-image-ir.md) (image IR, encoders) and [ADR-0003](docs/decisions/ADR-0003-resource-model.md) (resource model); byte layouts are in [docs/design/images-ir.md](docs/design/images-ir.md). Where an owner answer supersedes an ADR default, this file states the owner's answer (§4). Q1 (Python packaging), Q4 (bidi-mark placement) and Q6 (per-operation length cap) remain open in `docs/design/images-ir.md` §11; Q2, Q3 and Q5 are superseded by the owner answers on #125 and amended into the ADRs by #128.

## 1. The pipeline

```mermaid
flowchart LR
  subgraph untrusted ["Z0–Z1 untrusted"]
    in["input bytes"] --> id["identify VM<br/>reads 256 bytes"]
    dec["decoder VM<br/>no capabilities"]
  end
  id -- "format id" --> gate{"host gate<br/>before any decoder"}
  gate -- "passes" --> dec
  dec -- "IR frames (one at a time)" --> ver{{"Z2 verifier<br/>shared WASM, pure step"}}
  ver -- "accepted frames" --> enc["Z3 encoder VM<br/>no capabilities"]
  enc --> out["Z4 output bytes"]
  gate -. "unknown-format, unsupported-format,<br/>kind-not-allowed, format-not-allowed" .-> rej["Rejected(code, key, limit)"]
  ver -. "violation" .-> rej
  pol["Policy + Limits"] -. "set before instantiation" .-> id
  pol -.-> dec
  pol -.-> enc
```

The **host** (Rust, Python or Node) owns the VMs. After identification, and before any decoder is instantiated, its gate refuses in this order: `unknown-format`, `unsupported-format` (HEIC, HEIF and AVIF), `kind-not-allowed`, then `format-not-allowed` (a format outside the attempt's `input_formats`). It sets each VM's `max_memory` and `max_fuel` before instantiation, and carries IR frames across. Exactly one VM runs at a time: the decoder's `write` returns only after the encoder has consumed that frame, so the first failure is deterministic (lockstep, ADR-0001). The host returns `Disarmed(output, alternative)`, naming the policy alternative it applied, or one `Rejected(code, key, limit)` per alternative tried; it never interprets the document.

## 2. Trust zones

| Zone | What | Trust |
|---|---|---|
| Z0 | the input file | hostile |
| Z1 | identify VM and decoder VM (codec parsers, C codecs included) | **assumed compromised** as soon as it sees Z0 |
| Z2 | the verifier module plus the host's checked imports; the Rust reference in `opencdr-ir` is its differential oracle | the narrow trusted waist: small, canonical, fuzzed, mutation-tested |
| Z3 | encoder VM: memory-safe Rust; own code forbids `unsafe`, dependency tree inventoried under the encoder trust gate (ADR-0002 §7) | trusted to be correct, but only ever fed Z2-accepted IR |
| Z4 | the output file | rebuilt from scratch; depends only on verified IR |
| H | host core and WASM runtime (wasmtime, pinned) | trusted computing base |

## 3. The security argument (one paragraph — keep it true)

If the identify or decoder VM is fully compromised, all it can do to the rest of the system is emit a byte stream, refuse, or burn its own memory, fuel and time. A compromised identify guest can route the input only to a decoder that the host gate allows for that attempt (its `kind` and `input_formats`), which is in Z1 too. The verifier, run by the host on every frame, accepts only a closed, canonical, bounded grammar and refuses everything else; every frame crosses it before the encoder can read it. The encoder therefore receives *some* valid IR (arbitrary pixels within the declared size and layout, arbitrary metadata values within their ranges) and writes a fresh file from it, so the output depends only on what the verifier accepted. A valid IR cannot express a script, an action, a reference, an embedded file or a trailing payload, because no frame has a field that could carry one. A compromised decoder can also steer the choice among alternatives through its refusal statuses, but it cannot loosen any alternative's settings, so the worst outcome of a compromised decoder is still a wrong picture that stays within the declared limits; the worst outcome of a hostile input against a *working* decoder is a typed rejection. Denial of service is bounded by `max_memory`, `max_fuel`, the IR and output caps, the `max_time` backstop and a fresh VM per document.

**What this does not cover** (docs must say so plainly): bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder emitting a *convincing but wrong* picture (content integrity is not a goal); viewer bugs on valid but unusual output; decoder-chosen byte patterns inside pixel data (stored deflate blocks can carry them, so serve output with its real content type and `nosniff`); markup and look-alike characters in opted-in metadata (callers must escape them, §6); and `max_time`, a backstop with no bound if the ticker starves. Formats and features outside the defined safe subset are rejected, not decoded.

## 4. The IR: v1 frame set

The frame set is closed: `Begin`, `ImageHeader`, `Meta`, `FrameStart`, `Rows`, `End`. Anything else is a refusal, with no extension mechanism. Counts are declared before what they count, payload lengths derive from declared geometry (so one picture has one encoding, [design §4.4](docs/design/images-ir.md)), and there are no strings in the pixel path, no offsets, handles or references and no opaque blobs. A `Rows` frame is verified by tag and derived length; its samples carry no grammar. Any change to a frame, field or constant is a new `ir_version` and an ADR.

The layout (channels × depth × colour space) comes from a closed table generated in `opencdr-ir`. Gray, gray-alpha and 16-bit layouts change that table, hence a new `ir_version` and an ADR (ADR-0002 §8).

> **Owner answers on #125, amended into ADR-0002, ADR-0003 and `docs/design/images-ir.md` by #128.** This file states them: channels (`gray`, `gray-alpha`, `rgb`, `rgba`; default `auto`), `color_space` (sRGB default), `bit_depth` (8 default, or 16), `kind` (`image`, `pages` or `animation`, and later classes), `input_formats` (per alternative, default every format of the kind), `background` (`#RRGGBB`, or `reject`), no frame or page cap and no animation-wide pixel budget, and `max_pixels` bounding the pixels of one page (a still's single page included).

Nested content (embedded PDF images and fonts) is specified when M2 starts (ADR-0002 §9); each nested stream runs its own decoder, verifier and encoder pass, so no nested bytes reach an encoder.

**Policy alternatives.** A policy is an ordered list of alternatives, 1 to 8 with unique names; a list of one is a single policy. The host core tries them in list order (the developer orders them from the most specific kind to the least) and applies the first that accepts the input (kind, input formats, constraints, output format); fitting counts as accepting and is reported. `Disarmed` names the applied alternative (position and name). If none accepts, the result is one `Rejected` with a reason per alternative; with a list of one, that alternative's own rejection is returned, not `no-alternative-accepted`. Selection is host and policy logic outside the verifier: the verifier receives only the matched alternative's parameters.

Before any frame reaches the encoder, the verifier checks the declared layout against the policy's request, and each page's `width × height` against `max_pixels`. Declared page and frame counts are bounded only by `max_ir_bytes`, the host's cumulative byte cap; the verifier checks that the declared counts are met. Encoders never pre-size memory from a declared count. The layout fixes `C`, bytes per pixel (1 to 8). `BAND_BYTES` is 524,288, the smallest power of two that holds one row of the widest page in the deepest layout, so every layout keeps at least one row in a band (ADR-0004 decision 8).

## 5. Resources

Each format ships a resource model: plain data in `opencdr-policy`, one formula per quantity (decoder, verifier and encoder memory, host buffer, IR bytes, fuel per VM), each tagged `band`, `page` or `frame` with a reason. The generated page `docs/reference/resources.md` is the reference; a measurement test keeps `measured <= model <= 1.25 × measured`. Defaults come from a documented reference workload and are never typed in (ADR-0003 §1–§2, §10).

**Images are decoded at the target size.** The decoder reads the header and EXIF orientation, fits the oriented image to the output box (`oversize = "fit"`, the default: never upscale, aspect kept) and declares the fitted size before any row; scaling happens while decoding.

Whole-frame variants (tagged `frame`) are the exceptions: progressive JPEG, interlaced PNG and GIF, animation, lossy and lossless WebP, BMP RLE, TIFF with a full-height strip, and orientations 3–8. Their cost is a pixel budget: the generated page states the largest input each variant accepts at the configured `max_memory`. Exceeding it is `memory-exceeded`; input dimensions are never a reject reason by themselves.

Caps (`max_input_bytes` once, before identification; `max_ir_bytes` and `max_output_bytes` cumulative; `max_memory` and `max_fuel` per VM; `max_time` a wall-clock backstop) have their units and checks in [ADR-0003](docs/decisions/ADR-0003-resource-model.md) §5–§7.

Identify and verifier VMs have fixed budgets, and their modules contain no bulk-memory instructions (refused at load); other modules bound each operation by `max_memory`, and the generated page states the worst latency.

## 6. Metadata, orientation and colour

Default: nothing survives. EXIF orientation is always applied to the pixels. Opt-in metadata (`keep` writes it into the file, `external` returns it typed beside a clean file) comes from one allow-listing parser over a closed table of typed fields (design §4.6). Keys are table ids, never input strings, and numbers stay numbers.

**Metadata text** follows the predicate in [design §4.7](docs/design/images-ir.md) (valid NFC UTF-8, banned code-point categories, a small context set, direction-mark placement pending Q4); decoders **drop** a failing field and never repair it, and the verifier refuses the whole stream if one reaches it.

**Colour** is decided: `color_space` is a policy key (`srgb` default, `display-p3`), a row of a closed, generated `ColorSpace` table. The decoder converts and the encoder writes a colour description generated from that row; no ICC profile from the input passes through. A target that cannot hold the chosen channels or depth (for example 16-bit output in WebP) is refused with `output-not-available` naming the key.

**Confusables** ([#61](https://github.com/OffworldNexus/opencdr/issues/61)). Mixed-script and confusable text passes unchanged, by owner decision (no UTS #39 check, no script allow-list). The guarantee protects the machine and its decoders, not a person reading a name. It makes no claim about display spoofing, nor about HTML, SQL, shell or path injection downstream; opted-in text may carry such markup, so callers must escape their own output. The `ToUnicode` maps reserved in ADR-0002 §9 reach the encoder only as verifier-checked, bounded code-point frames under the same rules, specified with M2.

## 7. Formats

- **Images (M1):** PNG, JPEG, GIF, WebP, BMP and baseline TIFF, one decoder module per format. libjpeg-turbo and libwebp are C, compiled to WASM under the same licence and zero-capability rules as any guest.
- **Output:** lossy WebP by default, lossless WebP or PNG on request. Lossy WebP is a whole-picture encoder; the default is the encoder that passes its ADR-0002 §7 gates, otherwise a fallback. A fallback changes the output bytes, so `Disarmed.encoder` names whichever encoder ran. **TIFF:** the multi-page output of `kind = "pages"`; it ships only after its encoder passes the trust gate (ADR-0002 §6–§7).
- **Pages:** the `pages` kind (`kind = "pages"`): each page is fitted separately into a multi-page TIFF, the only multi-page output in M1; a multi-page input under another kind is `pages-not-allowed` (key `kind`). Each page opens with its own `ImageHeader` (ADR-0002 §1), and the TIFF encoder passes the encoder trust gate before it ships. Any other output returns `output-not-available` naming `output_format`.
- **Animation:** the `animation` kind (`kind = "animation"`), with no frame-count cap and no animation-wide pixel budget; an animated input under another kind is `animation-not-allowed` (key `kind`). It is bounded by fuel, `max_ir_bytes`, `max_output_bytes` and `max_memory` per VM. Each frame fits the output box; an output that cannot hold animation returns `output-not-available` naming `output_format`, never a silent first frame.
- **PDF (M2):** not implemented; specified when M2 starts. The design does not rasterize: page content goes into a safe vector, text and image subset, and fonts are regenerated from verified outlines.
- **Audio, video, containers (M3):** sample and frame IR with allow-listed container metadata; camera RAW (epic [#36](https://github.com/OffworldNexus/opencdr/issues/36)) moves into M3; other containers are settled at the M2 gate.

## 8. Hosts

Three hosts (Rust, Python, Node) expose the same `disarm(input, policy)`, the same typed results and budgets, and byte-identical output. Guests are bare core WASM modules with no WASI, and every import argument is a `u64` (ADR-0001). Imports are minimal: the decoder and encoder import `read` and `write`, the identify guest imports `read` alone, and the verifier imports nothing. One Rust host core (`opencdr-host`) owns the load check, checked imports, pump and result mapping; Node and Python bind it, and Node CPU is bounded by fuel like every other VM (ADR-0003 §6). The host never links a codec.

Each package (wheel, npm package, crate, CLI) ships a generated THIRD-PARTY notices file. No GPL, LGPL, AGPL or CDDL code is shipped or linked, even statically; MPL-2.0 is used only unmodified and flagged. C codecs compiled to WASM follow the same rule.

## 9. Testing and proof

Story-bound tests on the real pipeline; a **hostile guest** that plays a compromised decoder; the **CVE corpus** per media class with a generated coverage ledger; fuzzing of the verifier, every parser and every encoder fed valid IR; mutation testing of the verifier and policy crates; cross-host byte identity with identical fuel counts; the resource measurement test. See `TESTING_PLAN.md`, skills `testing` and `cve-corpus`, and the [image design](docs/design/images-ir.md) for byte layouts and the validation plan.
