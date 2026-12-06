---
name: Research
description: How OpenCDR researchers investigate media formats, codec crates, WASM runtimes, licenses and CVE mechanics. Writes cited notes under `docs/research/`.
---

# Research

## Procedure

1. **Check existing repo knowledge first:** `docs/research/INDEX.md`, `docs/knowledge/LESSONS.md`, and `ARCHITECTURE.md`. Never duplicate completed research.
2. **Parallelize broad questions:** If a research issue has >= 3 independent sub-topics (e.g. PNG/JPEG/WebP codecs (pure-Rust or permissive C) vs the IR for vector content vs the Node host's CPU budget), spawn parallel background `researcher` subagents, each writing `docs/research/<date>-<slug>-<part>.md`, then synthesize the master note.
3. **Primary sources & local verification:**
   - Format specs (PNG/JPEG/JFIF/EXIF/TIFF/GIF/WebP, ISO 32000 PDF, ISO BMFF, RIFF, Ogg/Opus, Matroska), ICC and Exif specs, and codec source code.
   - Runtime docs and source: wasmtime (fuel, epochs, `ResourceLimiter`), wasmtime-py, V8/Node `WebAssembly` limits and its lack of metering, the component model/WIT if the ABI considers it.
   - Official CVE advisories / NVD / upstream patches / the vendor's own write-up for every CVE you cite. **Verify each id against the primary source; never cite an id from memory.**
   - When a 2-minute local probe in `/tmp/opencode/` answers an empirical question (peak memory of a decoder on a hostile 16384×16384 header, whether a crate streams rows, how Node reacts to `WebAssembly.Memory` maximum), run it via `uv run --no-project` or `cargo` and record the exact command and output.
4. **Strict license verification (Apache-2.0 project):**
   - Check the actual `LICENSE` / `Cargo.toml` license expression of every candidate crate or C/Rust library compiled to WASM.
   - **Allowed:** `Apache-2.0`, `MIT`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Zlib`, `Unicode-3.0`, `MPL-2.0` (file-level, if unmodified crate).
   - **Forbidden in shipped wheels/npm packages/binaries/WASM:** `GPL-*`, `LGPL-*` (static linking), `AGPL-*`, `SSPL`, non-commercial licenses. Always state the verified SPDX license in the comparison table.
5. **Codec questions always answer four things:** does it stream (row/strip/band/page) or need the whole frame; what does it allocate for a lying header; how many `unsafe` blocks and where; what is its CVE and fuzzing history.

## Note format: `docs/research/YYYY-MM-DD-<slug>.md`

```markdown
# <Question / Topic>
- Node: <plan id>   - Author: researcher   - Date: YYYY-MM-DD

## TL;DR (<= 8 lines)
## Developer Experience Implications (what does the user get to say, and what is the safest default?)
## Technical Findings (with citations / empirical probes)
## Comparison Table (options, SPDX license, unsafe count, streams?, maintenance, WASM support, security history)
## Concrete Recommendations for OpenCDR
## Unverified / Open Questions
## Sources
```

Append one entry to `docs/research/INDEX.md` (`- [YYYY-MM-DD-slug](YYYY-MM-DD-slug.md): one-line summary`). Note that `docs/research/` is excluded from the public Zensical site via `zensical.toml`.
