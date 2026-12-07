# OpenCDR Testing Plan

> **Status: validated by the owner (#1); sections 2 and 2b are validated (#127, #139).** Stories for later features stay proposals until the owner validates them, and later changes follow the same gate: no test or production code is written for a story before it is validated.

## 1. Testing Philosophy

OpenCDR is verified **end-to-end through real user workflows**: real files go in through the CLI and the Python, Node and Rust libraries, real WASM VMs decode and encode, and the outcome is judged on the bytes that come out, the rejection that is returned, and the memory that was actually used. Every test must verify both the **expected user outcome** and the **safety boundary** promised by the documentation. OpenCDR never claims to detect malicious files, so no test asks whether an input is malicious: tests ask whether the output is free of the malicious part and whether the host stayed within its budgets.

Each story has an id; every test carries it in its name. No test exists unless it protects one of the stories below.

---

## 2. Images (Milestone 1)

> **Validated by the owner on #127** (IMG-1, IMG-2, IMG-4, IMG-5, IMG-6, IMG-8, IMG-9, IMG-10, IMG-11, IMG-12, IMG-13, IMG-14, IMG-15, and the changed RES-1, RES-3 and DX-2).
>
> **IMG-4 changed (validated by the owner on #251):** the result says how many fields were dropped.

- **IMG-1 Any image in, a clean image out:** Hand OpenCDR a valid PNG, JPEG, GIF, WebP, BMP or TIFF and get back a fresh, well-formed image (a still image, or an animation or paged document an outcome accepts, see IMG-5) whose pixels match the original within the documented tolerance, readable by independent image tools.
- **IMG-2 Constraints decide what comes out:** Within an outcome (one acceptable result the developer describes, see IMG-10), an image larger than the requested width, height or, for a still image, its pixel count is fitted into the box by default, never enlarged, and the result says it was resized; an outcome that refuses instead rejects it with the limit and the setting to change. An outcome accepts only the kinds it names (see IMG-5) and, optionally, only some input formats. A format outside those is refused right after identification, before any decoder runs; a shape mismatch (kind) is reported as soon as the header reveals it, before any pixel is decoded; both name the setting. Under the default, a large image is stopped only by the memory, time and size limits, never by its dimensions as such.
- **IMG-3 Orientation is respected:** A photo stored with any of the eight EXIF orientations comes out upright, with the orientation reset so no viewer rotates it again.
- **IMG-4 Metadata is opt-in and minimal:** By default nothing but pixels survives (no EXIF, XMP, IPTC, comments, thumbnails, GPS, text chunks, trailing data). An outcome may keep only a short allow-list of useful fields (camera, lens, author, capture time, exposure, GPS), either in the file or returned as structured data beside a file that carries none; every kept text field must be plain, readable, normalised text, and a field with control characters, hidden direction overrides or invisible characters is dropped, never rewritten, and the result says how many fields were dropped, while the rest of the image is unaffected.
- **IMG-5 Animation and pages are kept or refused, never dropped:** A file's kind comes from what it declares: one frame and one page is a still image (a one-frame GIF or one-page TIFF is an image), several frames an animation, several pages a paged document. An animation goes to an outcome of kind animation, as animated WebP or animated PNG with every frame fitted; a paged document goes to one of kind paged document, as multi-page TIFF with each page fitted. A still may also be held, as one frame or one page, by such an outcome when no earlier outcome took it and its output can hold it. An animation or multi-page input is refused by any outcome of another kind, naming the setting, and is never reduced to a still. Nothing is cut to one frame or one page.
- **IMG-6 Broken input fails cleanly:** Truncated files, lying headers, unrecognised formats and empty input produce a typed rejection with a stable code, never a crash, a hang or partial output.
- **IMG-7 Polyglots lose their second life:** An image that is also an archive, a script or a document comes out as only an image; the extra content is gone.
- **IMG-8 The encoder is chosen and named:** Still images are lossy WebP unless an outcome asks for lossless WebP, PNG or TIFF, or for JPEG; a paged document is always multi-page TIFF; an animation is animated WebP or animated PNG. The same choice gives the same result on every host, and the result states which encoder produced the file. Setting a quality level together with a lossless, PNG or TIFF output is a usage error that names the conflict, never a silent choice.
- **IMG-9 Channels, colour space and depth come out as requested:** An outcome fixes the channels (grey or colour, with or without transparency; by default automatic, so transparency is kept only when the source has some, otherwise plain colour), the bits per channel (8 by default; WebP holds 8, PNG and TIFF 16) and the colour space (sRGB by default, Display P3 on request, from a closed list). An unlisted colour space is a usage error naming the enabled ones. Wide-gamut or HDR content is never converted silently: a target that cannot carry it refuses it, and the handling of HDR input (tone mapping on by default once HDR is enabled; in 0.1.x HDR input is refused as `unsupported-color`) is the one validated in section 2b.
- **IMG-10 Ordered alternatives:** A developer may list one to eight outcomes, most specific first. Each names one kind (an image, which is one still image; a paged document; or an animation) and may name the input formats it accepts. A still image goes to the first outcome that can hold it. An outcome is skipped when the input's kind or format is not one it accepts, or when it refuses for an output, setting or limit; fitting counts as accepting, and the result says so. A format outside every outcome's accepted set is rejected right after identification, before any decoder runs, naming the format from the closed list, never input bytes. The first that accepts wins, named by position and name; if none accepts, one rejection lists why each refused, naming each setting.
- **IMG-11 A recognised but unsupported format is refused by name:** HEIC (iPhone photos), HEIF and AVIF, camera RAW, JPEG 2000 and SVG are recognised but not supported yet. Such input is refused with a rejection that names the format and says OpenCDR does not read it yet, never reporting it as unknown. For HEIC, HEIF and AVIF, ask the sender for JPEG or PNG (on an iPhone, choose "Most Compatible"); for the rest, send a supported format. Unrecognised or broken data keeps the IMG-6 behaviour; the refusal is the same on every host, and in a list each alternative's reason names the format.
- **IMG-12 Transparency is flattened or refused, never by surprise:** Transparency is kept only when the source has some and the output can hold it. Otherwise the default flattens it onto a background colour (white by default) and says so; the strict setting refuses such a source, and the rejection names that setting. Any combination an output cannot hold is a rejection that names the setting and lists the output formats this release can write that can hold it, or says plainly that this release has none.
- **IMG-13 Alternatives stand alone:** Each alternative starts from scratch with its own memory, time and size limits, so one running out never starves the next. Nothing reaches the final file or stream until an alternative has fully accepted, even when it runs out partway or is refused while encoding, and a refused alternative leaves nothing behind. The worst-case time and fuel of a list is the sum of its alternatives' limits, while its peak memory is that of the largest single alternative; the documentation states both, and a test checks them. A list of one behaves exactly like a single policy.
- **IMG-14 Frame and page bombs end cleanly:** A file of a million tiny frames or pages ends as a typed rejection that names the limit and the setting that changes it, within the measured budget, with a healthy host and no partial output. A body that disagrees with its header (an animation or extra pages revealed late) is also a typed rejection, never output. Frames and pages are otherwise bounded only by time, memory, intermediate-size and output-size limits.
- **IMG-15 Usage errors come before any input:** A repeated name, a list over eight, an outcome with no kind or an unknown one, a bad key or value, a recognised but unsupported format (IMG-11) among an outcome's accepted formats, or a quality level or lossless choice set with an output it does not apply to (including the multi-page TIFF a paged-document outcome implies) is a usage error, raised before any input is read. It names the valid choices (the valid kinds, or the supported formats), is never reported as a rejection, and the same list gives the same answer on every host.

---

## 2b. Wide-gamut and HDR colour

> **Validated by the owner on #139** (COL-1 to COL-9, as revised on PR #182, and the change to IMG-9 below). These stories extend IMG-9 and apply when HDR is enabled: HDR input going to a PQ or HLG target passes through (COL-3), and HDR input going to an SDR target is tone mapped by the documented default unless the developer names another mapping or sets the setting to refuse (COL-5); this replaces IMG-9's refuse-by-default rule for HDR input.
>
> **Deferred past 0.1.x by owner decision #258:** the HDR-related parts of COL-3 and COL-5 are out of 0.1.x; HDR input (PQ and HLG) is not supported in 0.1.x and is refused with the typed `unsupported-color` rejection.

- **COL-1 The target colour space is a closed choice:** A developer names the colour space wanted from a closed list: sRGB (the default), Display P3, Adobe RGB, Rec.2020, Rec.2100 PQ, Rec.2100 HLG, linear sRGB and linear Rec.2020. The colour profile the input carries is never a setting. A name outside the list, or one this release does not enable, is a usage error that names the enabled choices and is raised before any input is read. The documentation and that error say which choices this release enables, so a shorter list than the full one is never a surprise. This release enables sRGB and Display P3 as targets.
- **COL-2 Wide-gamut colours arrive as asked:** A developer who asks for Display P3, Adobe RGB or Rec.2020 gets the picture's colours converted into that space, so it looks the same as the original within a stated tolerance and reads correctly in independent image tools that honour the colour description the output declares. The result says which colour space it is in.
- **COL-3 HDR comes out as HDR when asked:** Deferred past 0.1.x (#258). A developer who gives an HDR picture and asks for PQ or HLG output gets it: PQ and HLG outputs are 16 bits per channel, and the result says so; an output format that cannot hold 16 bits per channel is refused under COL-4. The file declares its colour description, so an independent image tool can tell it is HDR and which curve it uses.
- **COL-4 A target the format cannot carry is refused, not bent:** A developer who asks for an HDR or wide-gamut target in an output format that cannot carry it gets a refusal. The refusal names the setting and the output formats that can carry it, or says plainly that this release has none. The picture is never silently converted to sRGB, clipped or squeezed into a narrower space.
- **COL-5 HDR to SDR is tone mapped, by a documented and named mapping:** Deferred past 0.1.x (#258). In 0.1.x an HDR picture is refused with the typed `unsupported-color` rejection, and the tone-mapping setting accepts only `none`. An HDR picture going to an SDR target (an SDR target is any listed target other than Rec.2100 PQ and Rec.2100 HLG) is tone mapped with the documented default mapping, a documented, deterministic rule, so the same picture and settings always give the same result. The developer can name another mapping from a closed list instead, or set the tone-mapping setting to refuse. In that case the HDR-to-SDR picture is refused, and the refusal names the setting and the tone mappings this release supports, the default among them. Whichever mapping applies, the result says which mapping was applied. An unknown mapping name is a usage error that names the valid ones, raised before any input is read. A gain-map (Ultra HDR) JPEG is read as its SDR base image, and the gain map is dropped as opaque metadata.
- **COL-6 The result says what was done:** Every result reports what was done to the colours: the source colour space, the target colour space, whether tone mapping was applied and which mapping it was, and how colours outside the target's range were handled, and which documented, deterministic rule handled them. A wide-gamut input under the default target is converted into that target, and the result says so. These reports are the decoder's own account of what it did; separately, the output's colour space and pixel layout are checked to be the ones the settings asked for (in 0.1.x the tone-mapping part of the report is always empty, as no HDR is accepted).
- **COL-7 Hostile colour data is refused or ignored, never trusted:** A colour profile in the input that lies about its size or its number of entries, inflates to a huge size or refers back to itself, or a colour description that is reserved, unknown or contradictory, is refused with a typed reason, or, when the input's profile is simply not needed because the target is chosen by the developer, left unused; a refused or unused profile is never applied at all. It never causes a crash, a hang or partial output, neither the profile's bytes nor any input bytes appear in the error text, and no profile bytes are carried into the output. The input's own profile never decides the output colour space. Profile and colour-description parsing and the conversion itself happen inside the sandboxed decoder, so a hostile profile can at worst be refused or ignored, or produce wrong colours within the declared limits, and the output's colour space and bit depth stay the ones the settings asked for.
- **COL-8 The same settings give the same colours on every host:** The same picture with the same colour and tone-mapping settings gives byte-identical output, or the identical refusal, from the CLI and from the Rust, Python and Node libraries, including every colour conversion and tone mapping. This extends HOST-1 and WALL-4 to colour work.
- **COL-9 Colour work stays inside the limits:** A very wide or very tall wide-gamut picture (and, once HDR is enabled, HDR picture) is bounded by the same documented memory, time and size limits as any other image. It ends as a typed rejection naming the limit reached and the setting that changes it, as IMG-2 and IMG-14 do, never as an unbounded cost, and the host keeps serving the next file.

---

## 3. Constraints, Resources & Honest Numbers

- **RES-1 The documented budget is true:** For image sizes across a ladder (small, large, extremely wide, extremely tall, and files with very many tiny frames or pages), the memory and instruction budget stated in the documentation is never exceeded by what was measured, and is not wildly pessimistic.
- **RES-2 Streaming means flat memory:** For formats documented as streaming, making an image taller does not make memory grow; formats that need the whole image say so in the documentation and the measurement agrees.
- **RES-3 Every limit is a clean stop:** Exceeding any configured limit (memory, time, intermediate size, output size, dimensions (when refusal is chosen)) returns a rejection that names the limit, quickly, and the host process stays healthy and serves the next file.
- **RES-4 Sizing is answerable from the shell:** Asking how much memory a given input size needs returns the same numbers as the documentation page.

---

## 4. The Same Answer on Every Host

- **HOST-1 Rust, Python and Node agree:** The same file with the same policy yields byte-identical output (or the identical rejection) from the CLI, the Rust library, the Python package and the Node package.
- **HOST-2 Three lines to disarm a file:** A developer who installs the package in a clean environment, with no compiler and no `sudo`, disarms a file under a constraint in three lines, exactly as the quickstart shows.
- **HOST-3 Pipes work:** The CLI reads standard input and writes standard output, uses distinct exit codes for "disarmed", "rejected" and "usage error", and never writes binary to a terminal, nor colour into a pipe unless `--color always` asks for it.

---

## 5. The Wall Between the Two VMs

- **WALL-1 A compromised decoder gets nowhere:** A decoder that emits invalid, oversized, endless, non-canonical or contradictory intermediate data is stopped before the encoder sees any of it, and the result is a typed rejection.
- **WALL-2 Guests have no powers:** A decoder or encoder that tries to read files, reach the network, read the clock or environment, or call anything outside its small interface cannot, and the attempt ends the run.
- **WALL-3 Nothing leaks between documents:** Processing a document never reveals or alters anything about the one before or after it.
- **WALL-4 Identical runs, identical bytes:** The same input and policy always produce the same output, on every host and every run.
- **WALL-5 The verifier's acceptance rules are machine-checked:** A security reviewer opens the published proofs and can check, with a machine-checked proof, that the verifier only accepts bounded, canonical intermediate data: whatever it accepts is well-formed and within its declared bounds, checking always finishes with bounded work, every accepted stream has exactly one encoding, and any text in metadata is valid, normalised text. The proofs are re-checked on every change to the intermediate data format, so a format change without its proof change cannot ship.

*WALL-5 is the owner's validated addition (issues #1 and #3).*

---

## 6. Past-CVE Regressions

- **CVE-1 Every major past attack on a media class is rejected or disarmed:** For each class in scope (images now; PDF, audio and video as their milestones land), a harmless reproduction of each major past CVE and bug class (oversized dimensions, malformed compression tables, heap-corruption triggers, decompression and pixel bombs, polyglots, active content in metadata, external-reference fetches, recursion bombs) is processed on every host, and the result is either a rejection or an output that contains none of the malicious part, parses in an independent strict reader, and stayed within its budgets.
- **CVE-2 The coverage is visible:** A generated ledger lists, per class, each major CVE or bug class as covered, planned, or not applicable (with the reason), and a milestone cannot be released with a planned entry.
- **CVE-3 Fuzzing finds nothing new, and keeps what it found:** Fuzzing the intermediate-data verifier and every parser finds no crash within the gate budget; any crash found earlier stays in the corpus as a permanent regression.

---

## 7. Later Milestones

- **PDF-1 A PDF in, a PDF out, without rasterization:** A multi-page PDF comes out as a new PDF whose pages look like the original (within a recorded tolerance) and whose content is still vector content, with no scripts, actions, launch or URI actions, embedded files, form scripting, remote resources or revision history.
- **PDF-2 Pages stream:** Memory depends on one page, not on the document; page-count caps and bombs (object streams, page trees, reference loops, filter chains) are clean rejections.
- **PDF-3 Past PDF attacks are rejected or disarmed:** Same promise as CVE-1, for PDFs.
- **AV-1 Audio and video in, audio and video out:** Audio and video are re-encoded from verified samples and frames, with container metadata reduced to the allow-list and duration, size and stream-count limits enforced.
- **AV-2 Past audio and video attacks are rejected or disarmed:** Same promise as CVE-1, for audio and video containers.

---

## 8. Focused Coverage (non-end-to-end)

Self-contained rule sets whose combinatorics are clearer to verify directly:

- **The intermediate-data verifier:** accepts exactly the canonical valid shapes; rejects every malformed shape (truncated, oversized counts, geometry that does not multiply out, wrong order, trailing bytes, unknown tags).
- **Policy and limit arithmetic:** derived limits, overflow-safe size computation, reject-or-fit decisions, and the stability of rejection codes.
- **The metadata allow-list parser:** reads only the allow-listed fields, bounds every value, and ignores everything else.
- **The Unicode text tables:** the lists that decide which characters metadata text may contain are generated from the pinned Unicode data, agree at every code point with an independent reading of that data, never admit a control, direction-override, invisible or unassigned character, and regenerate byte-identically. (validated by the owner on #243)

---

## 9. Install & First Run

- **DX-1 The quickstart is true:** The three commands at the top of the documentation work verbatim on a clean machine without `sudo`, and the package needs no network at run time.
- **DX-2 A rejection teaches:** Every rejection says what happened (stable code), why (the limit or rule and its value), and which setting changes it, or, when none does, what the sender or developer must do instead, and never repeats content from the file.
- **DX-3 Completions:** A developer asks the command for the completion script of their shell (bash, zsh or fish) and gets one that offers every command and every policy flag; asking for a shell that is not supported says which ones are.
- **DX-4 Colour is for people, never for pipes:** On a terminal, errors, notes and results are coloured by meaning; in a pipe, in a file, with `NO_COLOR`, with `TERM=dumb` or with `--color never`, the same text appears with no escape codes; `--color always` forces colour. The text is identical with and without colour apart from the codes.
- **DX-5 Levels of information:** A run says one concise result line and, on a refusal, the one change to make; `-q` says only errors; `-v` adds the details (matched alternative, conversions applied, the encoder, the budgets).
