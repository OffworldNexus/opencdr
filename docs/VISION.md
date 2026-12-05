# OpenCDR — Vision

Status: recorded from the owner's brief on 2026-12-05. Guarded by `strategist`. Not published on the site.

## 1. What it is

OpenCDR is some WASM Rust code that runs in Python, Node or Rust-led WASM VMs and specialises in **disarming media content** — images, PDFs, audio, video — by decoding it and re-encoding it. The process is **memory-bound**, and the documentation says how many resources you need to decode an image of size X, a PDF of so many pages, and so on.

It does not detect malicious documents. It provides a safe way of decoding any document.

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
$ opencdr disarm upload.bin -o clean.bin --allow image --max-dimensions 2048x2048
$ opencdr budget image 4000x3000          # what this input costs in memory and fuel
```

A Python, a Node and a Rust developer each write the same three lines (`disarm(input, policy)`) and get the same bytes and the same typed rejections. Defaults are the safest ones; every rejection says what, why, and which setting changes it. See skill `dx-first`.

## 4. Architecture in one sentence

`input → decoder VM → IR frames → verifier → encoder VM → output`, with no capabilities in the guests and one strict, shared verifier as the only way across. Details and the security argument: `ARCHITECTURE.md`.

## 5. Milestones and exit criteria

### M1 — Images (0.1.x)
- The agreed image formats disarm on the CLI and on the Rust, Python and Node hosts, producing byte-identical output.
- Policy: allowed kinds, max dimensions/pixels (reject or fit), metadata none/keep/external, orientation always applied.
- Every format has a resource model; the generated resource page is true (measurement test), streaming where the codec allows.
- CVE corpus: 100 % of the researcher-curated major-CVE and bug-class list for images, rejected or disarmed on every host; hostile-guest and fuzz suites green.
- Quickstart and per-host docs; packages build for PyPI, npm and crates.io.

### M2 — PDF (0.2.x)
- PDF content is *executed into a safe subset* (page geometry, vector paths, clipping, colours, images through the image pipeline, text per the accepted font decision) and written back as a fresh PDF; no rasterization.
- No JavaScript, actions, launch/URI actions, embedded files, XFA/AcroForm scripting, encryption tricks, remote resources or incremental-update history survive.
- Page-streamed resource model (O(page)), page count caps, bombs (object streams, page trees, xref loops, filter chains) rejected by limits.
- Fidelity measured against a reference renderer within a recorded tolerance; PDF CVE corpus 100 %.

### M3 — Audio, video and the rest (0.3.x)
- Audio and video re-encoded from verified sample/frame IR (reusing the image IR for video frames); container metadata allow-listed; duration, size and stream-count limits.
- Other containers (archives, office formats) scoped by `strategist` at the M2 gate: either a defined safe subset, or an explicit "rejected".

## 6. Non-goals

Detecting or classifying malware; preserving every feature or byte of the input; viewing or editing documents; executing document scripts (never); keeping a decoder alive across documents; formats whose safe subset nobody can define (they are rejected, with a typed reason).

## 7. Open design questions (the bootstrap script files these as one `kind:human` batch)

Each has a recommendation; nothing blocks on them except the work that depends on the answer.

1. **Guest ABI.** (A) bare core-WASM modules, no WASI, host-driven pull-input / push-IR through a tiny export/import set; (B) WASI reactor; (C) component model + WIT. *Recommendation: A* — the fewest capabilities and the same modules on wasmtime (Rust, Python) and V8 (Node); revisit components when all three hosts support them equally.
2. **Where the IR verifier lives.** (A) one shared WASM module every host pumps through; (B) a native implementation per host; (C) a re-implementation per language. *Recommendation: A* — one implementation, conformance by construction, hosts stay ~200 lines.
3. **CPU budget on Node** (V8 has no fuel). (A) worker thread + deadline + terminate; (B) a build-time metering pass that injects fuel counters into the guest modules, on every host; (C) a native wasmtime addon for Node. *Recommendation: B if a research probe shows acceptable overhead (deterministic, identical `Rejected(fuel)` on all hosts), otherwise A.*
4. **Image output encodings.** (A) same family as the input; (B) a small normalised set chosen by policy (`auto` = PNG for lossless sources, JPEG at a fixed quality for lossy ones); (C) always PNG. *Recommendation: B.*
5. **M1 image format scope.** *Recommendation:* PNG, JPEG, GIF, WebP, BMP and baseline TIFF; HEIC/AVIF, JPEG 2000 and SVG deferred (limited memory-safe decoders, large CVE history; SVG is scripted XML and belongs with M2's vector IR or is rejected).
6. **Animation (GIF, animated WebP, APNG).** (A) keep frames within `max_frames`; (B) first frame only unless opted in; (C) reject. *Recommendation: A, with a finite default.*
7. **Colour profiles.** (A) convert to sRGB in the decoder and carry no profile in the IR; (B) keep an allow-listed ICC subset; (C) drop the profile without converting. *Recommendation: A* (unsupported profiles are treated as sRGB with a typed note).
8. **PDF text and fonts.** (A) glyphs become vector outlines: no text layer, no font programs (removes the font-exploit class, loses selectable/searchable text); (B) a font we *generate* from verified outlines with a `ToUnicode` map (selectable text, never the input's font bytes); (C) standard fonts only with an invisible text layer. *Recommendation: A for the first PDF release, B once the owner confirms text extraction matters.*
9. **PDF interactivity.** (A) drop everything interactive; (B) keep static links to allow-listed URL schemes; (C) flatten form fields into page content. *Recommendation: C for forms, drop the rest; links opt-in later.*
10. **Policy surface.** Flags for the common 80 % plus `--policy policy.toml` for everything, with identical keys everywhere and a typed `Policy` in each library. *Recommendation: as stated.*

## 8. Owner actions that no agent takes

Create the GitHub repository `OffworldNexus/opencdr` and set `origin`; confirm the package names `opencdr` on PyPI, npm and crates.io are available (unverified); validate `TESTING_PLAN.md`; answer §7; merge release PRs.
