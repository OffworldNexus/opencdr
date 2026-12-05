---
name: Design docs & DX specs (drafts, parallel DX + security + arch reviews)
description: How OpenCDR writes, reviews and accepts User-Facing DX Specifications and Technical Design Documents + ADRs using `writer`/`architect` and parallel `review-dx`, `review-sec` and `review-arch` passes.
---

# Design docs & DX specs: Drafts and Parallel Specialist Reviews

The author (`writer` for user DX guides/specs, `architect` for the IR, ABI, Policy and per-format pipelines) writes a crisp draft. Fresh-context specialist reviewers review in parallel with zero conversation history.

There are **two distinct artefacts**, always ordered DX-first:

1. **User-Facing DX Documentation (`docs/**` + `README.md` or `docs/design/dx-<slug>.md`)** — `<130` lines/page, the immediate 3-command happy path before any caveats, Python/Node/Rust tabs, a Mermaid diagram and a `!!!` admonition, showing the constraint a user imposes and the rejection they get when a file violates it.
2. **Technical Design Document (`docs/design/<slug>.md` + `docs/decisions/ADR-NNNN-<slug>.md`)** — concrete types, IR frames, the ABI, Constructor IoC per host, resource models as formulas, the security argument in one paragraph, CVE analysis, and **3–4 coarse vertical implementation slices**.

## 1. Parallel Specialist Review

Spawn `review-dx`, `review-sec` and `review-arch` in parallel against the draft:

| Reviewer | What it checks |
|---|---|
| `review-dx` | Human + AI developer experience on three hosts: same vocabulary everywhere, safest defaults, rejections that say what/why/what-to-change, immediate happy path, Mermaid + admonitions, `<130`-line leanness, honest claims. |
| `review-sec` | The one-paragraph security argument holds; no new frame field, import or host parse that bypasses the verifier; budgets are set on every host; metadata is opt-in and allow-listed; the CVE classes the design claims to neutralise are named and have corpus plans. |
| `review-arch` | Constructor IoC, cohesion, no duplicated verifier/policy/parsers per host, crate boundaries (guests never depend on hosts), real-VM test plan with a hostile guest, no mock ceremony, no guard scripts. |

Findings are graded `[BLOCKER]` or `[MAJOR]` (actionable defects with exact `file:line` and concrete fix).

## 2. Technical design doc template (`docs/design/<slug>.md`)

```markdown
---
status: Draft            # Draft | In review | Accepted | Superseded by <slug>
owner: architect
issue: "#<n>"
---
# <Title>

## 1. Developer Experience Target (shell, Python, Node, Rust, sizing a worker)
(Link to or summarize the exact user-facing commands, Policy keys and rejection messages this design serves.)

## 2. Goals & Non-Goals
## 3. Requirements (R1..Rn, numbered and testable)
## 4. Architecture (Mermaid diagrams, concrete types, IR frames with bounds, ABI, <500 LOC module layout)
## 5. Security — start with the one-paragraph argument: "if the decoder is fully compromised, the worst the encoder can be asked to write is …"
   Then: trust boundaries, which public CVEs/bug classes are structurally impossible, which are only bounded, which stay the encoder's job.
## 6. Resource model (formulas: decoder/encoder memory, host buffer, IR bytes, fuel; streaming class and why)
## 7. Alternatives Considered (>= 2, especially why-not a richer IR, why-not a native verifier per host)
## 8. Lab-First Validation Plan (real VMs, hostile guest, allowed + hostile paths, corpus entries, fuzz targets, conformance)
## 9. Vertical Implementation Slices (3–4 coarse slices with explicit `paths`, `owner`, and `make fast-check` / `make docs-check` acceptance)
## 10. Review Resolution
```

## 3. Resolution & Acceptance

1. Resolve every genuine `[BLOCKER]` and `[MAJOR]` finding and record concise dispositions under `## Review Resolution`.
2. IR, ABI and Policy changes and `architect`-owned docs are accepted by `strategist` (announced by an `Escalated to strategist` issue comment); questions only the owner can settle go to a `kind:human` issue, never a silent decision.
3. Record lasting choices as 1-page ADRs in `docs/decisions/ADR-NNNN-<slug>.md` (`Proposed` -> `Accepted`).
