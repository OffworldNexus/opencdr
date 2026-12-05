---
name: DX-First (Developer Experience & Docs Before Code)
description: MANDATORY for orchestrators, architects, writers, and DX reviewers in OpenCDR. Everything stems from the developer experience - "any file in, something that fits your constraints out" - so lean visual docs for the CLI and the Python, Node and Rust libraries are written and reviewed BEFORE any design or code.
---

# DX-First: Everything Stems From Developer Experience

OpenCDR succeeds only if using it feels **effortless, foolproof and lean** for a backend developer who just wants to accept uploads safely — and for an AI agent wiring it into a pipeline.

## 1. The product promise, as the owner stated it

**Any file in, something that fits your constraints out.** You say what you can accept ("images no bigger than 2048×2048, no PDFs, no metadata") and what you can afford (memory, time); OpenCDR either gives you a rebuilt file inside those constraints or a typed, explained rejection. Nothing else comes out.

The shapes below are **illustrative** — names and flags are the architect's to settle with the owner (`docs/VISION.md` open questions), but the *feel* is fixed:

```console
$ uv tool install opencdr            # or: npm i opencdr / cargo add opencdr
$ opencdr disarm upload.bin -o clean.webp --kind image --max-dimensions 2048x2048
$ opencdr budget image 4000x3000     # how much memory this input needs
```

=== "Python"
    ```python
    from opencdr import disarm, Policy
    result = disarm(data, Policy(kind="image", max_dimensions=(2048, 2048)))
    ```
=== "Node"
    ```js
    import { disarm } from "opencdr";
    const result = await disarm(data, { kind: "image", maxDimensions: [2048, 2048] });
    ```
=== "Rust"
    ```rust
    let result = opencdr::disarm(&data, &Policy::new().kind(Kind::Image).max_dimensions(2048, 2048))?;
    ```

## 2. The Iron Law: Docs Before Design, Design Before Code

Before writing internal architecture or production code for a format, host or policy feature — **and before its tests** — the pure user-story `TESTING_PLAN.md` update is proposed (zero file/crate/code references) and blocked on human validation; no tests or code proceed until it is validated:

1. **Write the user-facing documentation FIRST** (`docs/`, owned by `writer` or `architect`), with exact runnable commands in: the **shell** (pipe in, pipe out, `-o`), the **three libraries**, and **operations** (how to size a worker: `opencdr budget`, the generated resource page, `Limits`).
2. **Review with `review-dx`, `review-arch` and `review-sec`.** Every extra step, redundant option, missing Mermaid diagram, unexplained rejection or paragraph of codec trivia is a defect.
3. **Only after the DX spec is clean**, implement in coarse vertical slices so the documented commands work verbatim.

## 3. Defaults and ergonomics every feature must pass

1. **Safest by default.** Unknown kinds rejected, metadata off, limits finite and derived from the documented reference workload. Unlimited is spelled out loudly.
2. **Constraints describe the output.** `kind` (`image`, `pages` or `animation`, with optional `input_formats`), `max_dimensions`, pixel layout (channels, colour space, bit depth), metadata mode. A policy is an ordered list of acceptable outcomes and the result names the one that matched. Large images are fitted by default; refusing instead is a policy choice, and pages or frames are never silently dropped.
3. **A rejection explains itself:** *what* (stable code), *why* (the limit or rule, with its value), *what to change* (the exact flag/policy key). No input bytes in the message.
4. **Same words everywhere.** One policy vocabulary across CLI flags, policy file, Python, Node and Rust; one result type; one rejection taxonomy.
5. **Metadata is opt-in and has an exit.** Keep only what matters (camera, GPS, …) *or* get it externally as typed data beside a clean file. EXIF orientation is always applied.
6. **Resource answers on demand.** "How much memory for a 12-megapixel photo? for a 200-page PDF?" is answered by `opencdr budget` and by the generated resource page, both from the same model.
7. **Pipes first.** stdin/stdout, deterministic output bytes, exit codes that distinguish disarmed / rejected / usage error.

## 4. Visual Hierarchy & Ruthless Leanness Rules (`<130` lines/page)

- **Immediate 3-command, zero-`sudo` happy path** right under `# Title` + a 1–2 line scope statement, with the Python/Node/Rust tabs. Caveats in `!!! warning` *after* Command 1; compatibility matrices in collapsed `??? note` at the bottom.
- **Every guide/spec:** at least **1 Mermaid diagram**, at least **1 admonition**, compact tables, real constraining policies, forward `## Where next` links. Target 75–95 lines.
- **Honest claims only:** "decodes and rebuilds from a verified intermediate representation". Never "detects malware", never absolute guarantees.
- **Zero diary/apology bloat**, and no external client, proprietary or private project names anywhere.
- **Every snippet is tested:** `make docs-check` builds the site strictly, and doc snippets that call the library are exercised by the story tests.
