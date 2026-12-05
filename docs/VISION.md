# OpenCDR — Vision

Status: recorded from the owner's brief on 2026-12-05. Owner answers to §7 Q4, Q5, Q8 and Q9 come from [#2](https://github.com/OffworldNexus/opencdr/issues/2) (Q5 also [#66](https://github.com/OffworldNexus/opencdr/issues/66)); the licence, image-scaling and metadata-text decisions from [#3](https://github.com/OffworldNexus/opencdr/issues/3); the confusables pass-through from [#61](https://github.com/OffworldNexus/opencdr/issues/61); §7 Q1–Q4, Q6, Q7 and the M1 image answers from the epic [#9](https://github.com/OffworldNexus/opencdr/issues/9) brief, accepted as ADR-0001 to ADR-0003. Recorded under [#45](https://github.com/OffworldNexus/opencdr/issues/45). Guarded by `strategist`. Not published on the site.

## 1. What it is

OpenCDR is some WASM Rust code that runs in Python, Node or Rust-led WASM VMs and specialises in **disarming media content** — images, PDFs, audio, video — by decoding it and re-encoding it. The process is **memory-bound**, and the documentation says how many resources you need to decode an image of size X, a PDF of so many pages, and so on.

It does not detect malicious documents. It provides a safe way of decoding any document.

**Licence.** OpenCDR is Apache-2.0 and must be usable inside closed-source commercial projects; this is a first-class design goal ([#3](https://github.com/OffworldNexus/opencdr/issues/3)). Nothing copyleft (GPL, LGPL, AGPL, CDDL) is shipped or linked, not even statically. MPL-2.0 code is allowed only unmodified and flagged. Every package (wheel, npm package, crate, CLI) carries a generated THIRD-PARTY notices file.

## 2. The owner's brief (every line here is "asked" — the curator's source of truth)

| # | Asked |
|---|---|
| O1 | WASM Rust code runnable from Python, Node and Rust-led WASM VMs. |
| O2 | Disarms images, PDFs, audio and video by decoding and re-encoding. |
| O3 | Memory-bound; docs state the resources needed to decode an image of size X, a PDF of N pages, etc. The more streaming and the less dependent on input size, the better. |
| O4 | Architecture: decode in one VM, stream an intermediate representation into another VM, encode there. |
| O5 | The IR is as dumb and safe as possible, so the encoder's inputs can be guaranteed harmless. |
| O6 | DX first: any file in, something that fits your constraints out (e.g. images no bigger than given dimensions; allow PDFs or not). |
| O7 | PDFs: avoid rasterization. Execute the PDF's drawing code into a safe subset and use that as the IR. |
| O8 | Milestones in order: images, then PDF, then the rest. |
| O9 | Every format ships tests against all past major CVEs of its media class: a malicious document is either rejected or rendered without the malicious part. No claim to detect malicious documents. |
| O10 | EXIF is opt-in and keeps only what matters (camera, GPS, …). An option returns it externally. |
| O11 | Images are rendered with the EXIF orientation applied. |
| O12 | An autonomous agentic setup (this harness) builds the project. |

## 3. DX target (illustrative: names are settled by `architect` and the owner)

```console
$ uv tool install opencdr
$ opencdr disarm upload.bin -o clean.webp --kind image --max-dimensions 2048x2048
$ opencdr budget image 4000x3000          # what this input costs in memory and fuel
```

A Python, a Node and a Rust developer each write the same three lines (`disarm(input, policy)`) and get the same bytes and the same typed rejections. Defaults are the safest ones; every rejection says what, why, and which setting changes it. See skill `dx-first`.

## 4. Architecture in one sentence

`input → decoder VM → IR frames → verifier → encoder VM → output`, with no capabilities in the guests and one strict, shared verifier as the only way across. Images are decoded at the target size: the decoder scales while it decodes, so no output needs a full-size decode followed by a resize, except the documented whole-frame exceptions (`ARCHITECTURE.md` §5). Details and the security argument: `ARCHITECTURE.md`.

## 5. Milestones and exit criteria

### M1 — Images (0.1.x)
- The image formats PNG, JPEG, GIF, WebP, BMP and baseline TIFF disarm on the CLI and on the Rust, Python and Node hosts, producing byte-identical output. The default output is lossy WebP at quality 70; PNG and lossless WebP on request (ADR-0002). C decoders are allowed in the decoder VM; encoders are memory-safe Rust only.
- Policy: allowed kinds, max dimensions/pixels, `oversize` (`fit`, the default: downscale, aspect kept; or `reject`), animation opt-in with no frame cap (`max_pixels` bounds each page or picture; animation is bounded by fuel and the output and IR byte caps, with no animation-wide pixel budget), colour space from a closed set (sRGB default), metadata none/keep/external, orientation always applied.
- Images are decoded at the target size, except the documented whole-frame exceptions: progressive JPEG, interlaced PNG, animation, WebP and the other variants ADR-0003 lists, each stated as a pixel budget under `max_memory`.
- Resampling is integer-only and deterministic, so output is byte-identical on every host; the verifier checks only declared (fitted) dimensions against Policy and Limits (ADR-0002, ADR-0003).
- Metadata text (metadata only) is valid NFC UTF-8 from pinned NFC-stable code-point ranges, with no control, private-use, unassigned, noncharacter or other invisible/format code points and no bidi embeddings or overrides; bidi marks, paired isolates and context-checked joiners are allowed. The shared verifier enforces it (ADR-0002). Mixed-script and confusable text passes through by owner decision ([#61](https://github.com/OffworldNexus/opencdr/issues/61)): the guarantee protects the machine, not the people reading it.
- Every format has a resource model; the generated resource page is true (measurement test), streaming where the codec allows.
- CVE corpus: 100 % of the researcher-curated major-CVE and bug-class list for images, rejected or disarmed on every host; hostile-guest and fuzz suites green.
- Quickstart and per-host docs; packages build for PyPI, npm and crates.io, and every package ships its THIRD-PARTY notices file.

### M2 — PDF (0.2.x)
- PDF content is *executed into a safe subset* (page geometry, vector paths, clipping, colours, text as generated fonts per §7 Q8) and written back as a fresh PDF; no rasterization.
- A PDF is a nested format: embedded images and fonts go through the same pipelines ([#2](https://github.com/OffworldNexus/opencdr/issues/2)). *Architect proposal, pending ADR:* each embedded stream runs its own decoder → verifier → encoder pass; nested bytes never reach an encoder directly; nesting depth, count and total bytes are bounded by `Limits`.
- Fonts are a media class of their own: font in, safe font out. Input font bytes never reach the encoder; only verified outlines do, and output fonts carry a `ToUnicode` map.
- Form fields are flattened into page content. JavaScript, actions, launch/URI actions, annotations, links, embedded files, XFA/AcroForm scripting, encryption tricks, remote resources and incremental-update history do not survive.
- Page-streamed resource model (O(page)), page count caps, bombs (object streams, page trees, xref loops, filter chains) rejected by limits.
- Fidelity measured against a reference renderer within a recorded tolerance; PDF CVE corpus 100 %.

### M3 — Audio, video and the rest (0.3.x)
- Audio and video re-encoded from verified sample/frame IR (reusing the image IR for video frames); container metadata allow-listed; duration, size and stream-count limits.
- Camera RAW input (epic [#36](https://github.com/OffworldNexus/opencdr/issues/36)), out of the M1 exit gate. Copyleft decoders (LibRaw, LGPL or CDDL crates) are out.
- Other containers (archives, office formats) scoped by `strategist` at the M2 gate: either a defined safe subset, or an explicit "rejected".

## 6. Non-goals

Detecting or classifying malware; preserving every feature or byte of the input; viewing or editing documents; executing document scripts (never); keeping a decoder alive across documents; formats whose safe subset nobody can define (they are rejected, with a typed reason).

## 7. Open design questions (the bootstrap script files these as one `kind:human` batch)

Each has a recommendation; nothing blocks on them except the work that depends on the answer. Decided questions keep a one-line record of the owner's answer; the others stay open.

1. **Guest ABI.** (A) bare core-WASM modules, no WASI, host-driven pull-input / push-IR through a tiny export/import set; (B) WASI reactor; (C) component model + WIT. *Recommendation: A* — the fewest capabilities and the same modules on wasmtime (Rust, Python) and V8 (Node); revisit components when all three hosts support them equally. **Decided (#9): A**, one build, no WASI (ADR-0001).
2. **Where the IR verifier lives.** (A) one shared WASM module every host pumps through; (B) a native implementation per host; (C) a re-implementation per language. *Recommendation: A* — one implementation, conformance by construction, hosts stay ~200 lines. **Decided (#9): A**, pure Lean preferred; the shipped language is settled at #86.
3. **CPU budget on Node** (V8 has no fuel). (A) worker thread + deadline + terminate; (B) a build-time metering pass that injects fuel counters into the guest modules, on every host; (C) a native wasmtime addon for Node. *Recommendation: B if a research probe shows acceptable overhead (deterministic, identical `Rejected(fuel)` on all hosts), otherwise A.* **Decided (#9): C**, the same wasmtime core and fuel on every host (ADR-0003).
4. **Image output encodings.** Decided ([#2](https://github.com/OffworldNexus/opencdr/issues/2)): WebP is the default; other targets are chosen explicitly, with the same key and flag on every host, and the selectable set is pending ADR #22. Lossy WebP at quality 70 is the default (#9); the set is WebP and PNG (ADR-0002).
5. **M1 image format scope.** Decided ([#2](https://github.com/OffworldNexus/opencdr/issues/2), [#66](https://github.com/OffworldNexus/opencdr/issues/66)): PNG, JPEG, GIF, WebP, BMP and baseline TIFF; camera RAW is M3 (epic [#36](https://github.com/OffworldNexus/opencdr/issues/36)), out of the M1 exit gate; HEIC/AVIF, JPEG 2000 and SVG are not in M1. Animation follows Q6.
6. **Animation (GIF, animated WebP, APNG).** (A) keep frames within `max_frames`; (B) first frame only unless opted in; (C) reject. **Decided (#9):** opt-in, no `max_frames`; `max_pixels` bounds each page or picture, and animation is bounded by fuel and the output and IR byte caps (no animation-wide pixel budget).
7. **Colour profiles.** (A) convert to sRGB in the decoder and carry no profile in the IR; (B) keep an allow-listed ICC subset; (C) drop the profile without converting. **Decided (#9):** A over a closed colour-space set, sRGB by default.
8. **PDF text and fonts.** Decided ([#2](https://github.com/OffworldNexus/opencdr/issues/2)): option B, a font generated from verified outlines with a `ToUnicode` map; input font bytes never reach the encoder. M2 only; `ToUnicode` and other page text are bounded, verifier-checked code-point frames (`ARCHITECTURE.md` §6).
9. **PDF interactivity.** Decided ([#2](https://github.com/OffworldNexus/opencdr/issues/2)): option C. Form fields are flattened into page content; everything else interactive is dropped, links included, with no opt-in later. M2 only.
10. **Policy surface.** Flags for the common 80 % plus `--policy policy.toml` for everything, with identical keys everywhere and a typed `Policy` in each library. *Recommendation: as stated.*

## 8. Owner actions that no agent takes

Create the GitHub repository `OffworldNexus/opencdr` and set `origin`; confirm the package names `opencdr` on PyPI, npm and crates.io are available (unverified); validate `TESTING_PLAN.md`; answer §7; merge release PRs.
