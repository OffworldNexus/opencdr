# OpenCDR — Architecture

Seed specification derived from the owner's brief (`docs/VISION.md` §2). It records decisions the owner has made and the invariants every design must keep. Everything marked **open** is an owner question in `docs/VISION.md` §7; `architect` fills the rest through `docs/design/` and ADRs, and `strategist` accepts them.

## 1. The pipeline

```mermaid
flowchart LR
  subgraph untrusted ["Z0–Z1 untrusted"]
    in["input bytes"] --> dec["decoder VM<br/>no capabilities"]
  end
  dec -- "IR frames (streamed)" --> ver{{"Z2 verifier<br/>strict · canonical · bounded"}}
  ver -- "accepted frames" --> enc["Z3 encoder VM<br/>no capabilities"]
  enc --> out["Z4 output bytes"]
  ver -. "violation" .-> rej["Rejected(code)"]
  pol["Policy + Limits"] -. "set before instantiation" .-> dec
  pol -.-> enc
```

The **host** (Rust, Python or Node) owns the VMs. It sets the memory ceiling and CPU budget **before** instantiation, feeds input to the decoder on demand, carries IR frames across, and returns `Disarmed(output)` or `Rejected(code, detail)`. It never interprets the document.

## 2. Trust zones

| Zone | What | Trust |
|---|---|---|
| Z0 | the input file | hostile |
| Z1 | decoder VM (codec parsers) | **assumed compromised** as soon as it sees Z0 |
| Z2 | the IR verifier | the narrow trusted waist: small, `forbid(unsafe)`, canonical, fuzzed, mutation-tested |
| Z3 | encoder VM | trusted to be correct, but only ever fed Z2-accepted IR |
| Z4 | the output file | rebuilt from scratch; depends only on verified IR |
| H | host + WASM runtime | trusted computing base (wasmtime, V8, our host code) |

## 3. The security argument (one paragraph — keep it true)

If the decoder VM is fully compromised, the only thing it can do to the rest of the system is emit a byte stream. The verifier parses that stream with a closed, canonical, bounded grammar and discards everything that is not a valid IR frame sequence. The encoder therefore receives *some* valid IR — arbitrary pixels, arbitrary vector paths, arbitrary samples, within the declared limits — and writes a fresh file from it. A valid IR cannot express a script, an action, a reference, an embedded file or a trailing payload, because no frame has a field that could carry one. The worst outcome of a compromised decoder is therefore a harmless-but-wrong picture; the worst outcome of a hostile input against a *working* decoder is a typed rejection. Denial of service is bounded by the memory ceiling, the CPU budget, the IR and output caps, and a fresh VM per document.

**What this does not cover** (and docs must say so plainly): bugs in the verifier or the encoder, in the WASM runtime, or in the host glue; a decoder emitting a *convincing but wrong* picture (content integrity is not a goal); and any file whose safe subset has not been defined (those are rejected).

## 4. The IR (principles; the frame set is open design)

Closed versioned grammar; fixed-width fields; bounded counts declared before payloads; payload lengths derived from declared geometry; no strings in the pixel path; no offsets, handles or references; canonical encoding; band/page/block granularity so receivers keep bounded state; one verifier used identically by every host and by the encoder's own input check. *Architect proposal, pending ADR (reading of the owner's "same pipelines" answer, [#2](https://github.com/OffworldNexus/opencdr/issues/2)):* nested streams (a PDF's embedded images and fonts) each get their own decoder → verifier → encoder run, so no nested bytes reach an encoder directly. The frame set must fit this grammar without relaxing it. The rules and the change process are in skill `ir-contract`.

## 5. Resources

Each format has a resource model (decoder memory, encoder memory, host buffer, IR bytes, fuel) as formulas of the input's declared features, tagged `band`, `page` or `frame` with the reason. The reference page `docs/reference/resources.md` is generated from the models; a measurement test (real VMs, size ladder, hostile headers) keeps `measured <= model <= 1.25 × measured`. `Limits` carries finite defaults derived from a documented reference workload. Skill `resource-budgets`.

**Images are decoded at the target size** (owner decision, [#3](https://github.com/OffworldNexus/opencdr/issues/3)). The decoder scales while it decodes, so no output needs a full-size decode followed by a resize, except the whole-frame exceptions: progressive JPEG (the coefficient plane is kept at any scale), interlaced PNG, animation, WebP (`image-webp` decodes whole frames and has no scaling in the surveyed crate; `docs/research/image-codecs.md` §4) and any non-streaming crate.

*Architect proposal, pending ADR:* for streaming codecs, memory scales with the target plus one input row width. Whole-frame exceptions cost O(input pixels), so `Limits` needs a max input width and a max input pixel count. Resampling is integer-only and deterministic, so output is byte-identical on every host. The verifier checks only the declared (already fitted) dimensions against `Policy` and `Limits`, never anything derived from the input. Fit versus reject is a Policy choice: `oversize` defaults to `reject` (`docs/policy.md`).

## 6. Metadata, orientation and colour

Default: nothing survives. EXIF orientation is always applied to the pixels. Opt-in metadata is parsed by a single allow-listing parser (camera, lens, exposure, capture time, GPS, …), typed and range-checked, and either written into the output (`keep`) or returned beside it (`external`). Colour handling is **open** (`docs/VISION.md` §7 Q7).

**Metadata text** ([#3](https://github.com/OffworldNexus/opencdr/issues/3)). Any metadata text OpenCDR outputs, in the file or as typed data, is valid NFC-normalised UTF-8 with no control, bidi, invisible/format, private-use, unassigned or noncharacter code points. The shared verifier enforces it identically on every host. Keys are never input strings: only allow-listed typed fields are emitted. The guarantee covers metadata only. Other input-derived text the IR may carry (`ToUnicode` maps, flattened form values, page text) must be verifier-checked, bounded code-point frames under the same code-point rules; the IR ADR decides their shape. The verifier spec pins the Unicode version, and string fields have declared length caps.

**Confusables** ([#61](https://github.com/OffworldNexus/opencdr/issues/61)). Mixed-script and confusable text passes through unchanged, by owner decision: no UTS #39 check and no script allow-list. The guarantee protects the machine and its decoders, not a person reading a name. It makes no claim about display spoofing, nor about HTML, SQL, shell or path injection downstream; callers must escape their own output.

## 7. Formats

- **Images (M1):** decoders emit row/band IR at the target size (§5); the encoder writes the output encoding. The M1 scope is PNG, JPEG, GIF, WebP, BMP and baseline TIFF, with WebP the default output encoding ([#2](https://github.com/OffworldNexus/opencdr/issues/2), `docs/VISION.md` §7 Q4, Q5). Still open: lossy or lossless WebP as the default (`docs/research/image-codecs.md` §7), the selectable target set (ADR #22), and animation (Q6).
- **PDF (M2):** no rasterization. The decoder executes page content into a safe vector/text/image subset; the encoder writes a new PDF. Fonts are generated from verified outlines with a `ToUnicode` map, never the input's font bytes, and are a media class of their own (Q8). Form fields are flattened and everything else interactive is dropped (Q9). Nested streams each run their own decoder → verifier → encoder pass (§4; architect proposal, pending ADR).
- **Audio, video, containers (M3):** sample/frame IR with allow-listed container metadata; camera RAW input (epic [#36](https://github.com/OffworldNexus/opencdr/issues/36)) is out of M1 and in M3; scope for other containers settled at the M2 gate.

## 8. Hosts

Three hosts (Rust, Python, Node) expose the same `disarm(input, policy)`, the same typed results and the same budgets, and produce byte-identical output. Guest ABI, verifier placement and the Node CPU budget are **open** (Q1–Q3). The host never links a codec. Each package (wheel, npm package, crate, CLI) ships a generated THIRD-PARTY notices file. No GPL, LGPL, AGPL or CDDL code is shipped or linked, even statically; MPL-2.0 is used only unmodified and flagged.

## 9. Testing and proof

Story-bound tests against the real pipeline; a **hostile guest** that plays a compromised decoder; the **CVE corpus** per media class with a generated coverage ledger; fuzzing of the verifier and every parser; mutation testing of the verifier and policy crates; cross-host conformance; the resource measurement test. See `TESTING_PLAN.md` and skills `testing`, `cve-corpus`.
