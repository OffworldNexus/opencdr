# OpenCDR Testing Plan

> **Status: PROPOSED — awaiting owner validation.** Nothing below is validated until the owner closes the `kind:human`, `human:review` issue "Validate TESTING_PLAN.md (initial plan)". No test or production code may be written for a story until it is. Later changes follow the same gate.

## 1. Testing Philosophy

OpenCDR is verified **end-to-end through real user workflows**: real files go in through the CLI and the Python, Node and Rust libraries, real WASM VMs decode and encode, and the outcome is judged on the bytes that come out, the rejection that is returned, and the memory that was actually used. Every test must verify both the **expected user outcome** and the **safety boundary** promised by the documentation. OpenCDR never claims to detect malicious files, so no test asks whether an input is malicious: tests ask whether the output is free of the malicious part and whether the host stayed within its budgets.

Each story has an id; every test carries it in its name. No test exists unless it protects one of the stories below.

---

## 2. Images (Milestone 1)

- **IMG-1 Any image in, a clean image out:** Hand OpenCDR a valid PNG, JPEG, GIF, WebP, BMP or TIFF and get back a fresh, well-formed image whose pixels match the original within the documented tolerance, readable by independent image tools.
- **IMG-2 Constraints decide what comes out:** Ask for images no bigger than a given width and height (or pixel count) and either get an image that fits (when fitting is requested) or a rejection that names the limit and the setting to change; ask to allow only some kinds and get a rejection for every other kind before any decoding happens.
- **IMG-3 Orientation is respected:** A photo stored with any of the eight EXIF orientations comes out upright, with the orientation reset so no viewer rotates it again.
- **IMG-4 Metadata is opt-in and minimal:** By default nothing but pixels survives (no EXIF, XMP, IPTC, comments, thumbnails, GPS, text chunks, trailing data). When asked, only the allow-listed useful fields (camera, GPS, capture time and similar) are kept, or are returned separately as structured data next to a file that carries none.
- **IMG-5 Animated and multi-frame images behave as documented:** Animated GIF/WebP and multi-page TIFF follow the chosen policy (keep within a frame limit, first frame, or reject) and never exceed the frame limit.
- **IMG-6 Broken input fails cleanly:** Truncated files, lying headers, unknown formats and empty input produce a typed rejection with a stable code, never a crash, a hang or partial output.
- **IMG-7 Polyglots lose their second life:** An image that is also an archive, a script or a document comes out as only an image; the extra content is gone.

---

## 2b. Camera RAW Input (Milestone 1)

> **PROPOSED — awaiting owner validation.** Validation happens on the human review issue "Validate TESTING_PLAN.md update for RAW input"; no RAW test or code may be written until it is closed. This proposal also appends the RAW bug classes to the CVE-1 class list in §6; that appended wording is part of what awaits validation.

- **RAW-1 A camera RAW in, a workable image out:** A photographer hands over a camera RAW of about 100 MB from any camera brand the documentation lists and gets back a workable image that matches the documented rendering of that RAW within the documented tolerance, and within the memory the documentation promises. The image comes in one of the formats the photographer chooses (WebP by default), never as a camera RAW.
- **RAW-2 Orientation is respected:** A camera RAW shot in any orientation comes out upright, with the orientation reset so no viewer rotates it again, the same promise IMG-3 makes for other images.
- **RAW-3 Asking for less decodes less:** Ask for an image no bigger than a given size and the RAW is decoded at that size, so the result fits and the memory needed follows the requested size rather than the sensor's size; where a camera's format cannot be decoded that way, the documentation says so and the measured memory agrees.
- **RAW-4 Oversized RAW is refused up front:** A camera RAW larger than the size limit in the policy is refused before any of its contents are read (or, when it arrives as a stream of unknown length, as soon as the limit is crossed), and the message names the setting that limits input size and the value to change.
- **RAW-5 Broken camera RAW fails cleanly:** A camera RAW with a lying header, wrong sizes, looping internal directories or truncated data is rejected with a named reason, never a crash, a hang or a partial image.
- **RAW-6 Bombs are cheap rejections:** A camera RAW that claims absurd sensor dimensions, or compressed data that inflates far beyond its declared size, is rejected quickly and within the memory budget.
- **RAW-7 Same camera RAW, same bytes on every host:** The same camera RAW with the same policy gives byte-identical output, or the identical rejection, from the command line and from the Rust, Python and Node libraries.
- **RAW-8 The documented RAW memory is true:** Across a ladder of camera RAW sensor sizes, from small up to the largest the documentation lists, the memory measured while decoding never exceeds what the documentation states, and is not wildly pessimistic.
- **RAW-9 Camera leftovers stay behind:** By default nothing but pixels survives a camera RAW, so the embedded preview or thumbnail, the maker notes and the identifying details never come through. When asked, only the allow-listed useful fields are kept, and any text that is kept is clean text.
- **RAW-10 A RAW that is also something else is only an image:** A camera RAW that is secretly also an image in another format, an archive, a script or a document comes out as only an image, and the extra content is gone.

---

## 3. Constraints, Resources & Honest Numbers

- **RES-1 The documented budget is true:** For image sizes across a ladder (small, large, extremely wide, extremely tall), the memory and instruction budget stated in the documentation is never exceeded by what was measured, and is not wildly pessimistic.
- **RES-2 Streaming means flat memory:** For formats documented as streaming, making an image taller does not make memory grow; formats that need the whole image say so in the documentation and the measurement agrees.
- **RES-3 Every limit is a clean stop:** Exceeding any configured limit (memory, time, intermediate size, output size, dimensions, pages, frames) returns a rejection that names the limit, quickly, and the host process stays healthy and serves the next file.
- **RES-4 Sizing is answerable from the shell:** Asking how much memory a given input size needs returns the same numbers as the documentation page.

---

## 4. The Same Answer on Every Host

- **HOST-1 Rust, Python and Node agree:** The same file with the same policy yields byte-identical output (or the identical rejection) from the CLI, the Rust library, the Python package and the Node package.
- **HOST-2 Three lines to disarm a file:** A developer who installs the package in a clean environment, with no compiler and no `sudo`, disarms a file under a constraint in three lines, exactly as the quickstart shows.
- **HOST-3 Pipes work:** The CLI reads standard input and writes standard output, uses distinct exit codes for "disarmed", "rejected" and "usage error", and never writes binary to a terminal or colour into a pipe.

---

## 5. The Wall Between the Two VMs

- **WALL-1 A compromised decoder gets nowhere:** A decoder that emits invalid, oversized, endless, non-canonical or contradictory intermediate data is stopped before the encoder sees any of it, and the result is a typed rejection.
- **WALL-2 Guests have no powers:** A decoder or encoder that tries to read files, reach the network, read the clock or environment, or call anything outside its small interface cannot, and the attempt ends the run.
- **WALL-3 Nothing leaks between documents:** Processing a document never reveals or alters anything about the one before or after it.
- **WALL-4 Identical runs, identical bytes:** The same input and policy always produce the same output, on every host and every run.

---

## 6. Past-CVE Regressions

- **CVE-1 Every major past attack on a media class is rejected or disarmed:** For each class in scope (images now; PDF, audio and video as their milestones land), a harmless reproduction of each major past CVE and bug class (oversized dimensions, malformed compression tables, heap-corruption triggers, decompression and pixel bombs, polyglots, active content in metadata, external-reference fetches, recursion bombs, sensor-dimension and strip-count bombs, malformed tables in lossless image data, compressed data that inflates beyond its declared size, directory and maker-note loops, lying offsets and lengths, lying box sizes, truncated image data, and camera RAW files that are also another file kind) is processed on every host, and the result is either a rejection or an output that contains none of the malicious part, parses in an independent strict reader, and stayed within its budgets.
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

---

## 9. Install & First Run

- **DX-1 The quickstart is true:** The three commands at the top of the documentation work verbatim on a clean machine without `sudo`, and the package needs no network at run time.
- **DX-2 A rejection teaches:** Every rejection says what happened (stable code), why (the limit or rule and its value), and which setting changes it, and never repeats content from the file.
