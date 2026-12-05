## Goal
Images in, safe images out: the first release of OpenCDR (0.1.x). A developer on Python, Node or Rust (or the shell) disarms an image under constraints they choose, gets a rebuilt file or a typed explained rejection, and can read in the documentation how much memory that costs.

## Context
- `docs/VISION.md` (owner brief O1–O12, milestone M1, open design questions §7), `ARCHITECTURE.md`, `TESTING_PLAN.md` §2–§6, §8.
- The pipeline is `input → decoder VM → IR → verifier → encoder VM → output`; skills `ir-contract`, `resource-budgets`, `cve-corpus`, `security-invariants`.
- **Waits on:** {{TESTING_PLAN_ISSUE}} (no tests or production code before the owner validates the plan) and {{DESIGN_QUESTIONS_ISSUE}} (guest ABI, verifier placement, Node CPU budget, output encodings, format scope, animation, colour). Docs, research and CVE-list curation do **not** wait.

## Suggested first epics (the planner slices them 3–4 tasks each)
1. DX docs sketch: quickstart, Policy, the image guide, the resource page skeleton (`owner:writer`), reviewed by `review-dx`, `review-sec`, `review-arch`.
2. Research: pure-Rust image codec survey (license, `unsafe`, streaming, allocation on hostile headers, CVE history) and the Node CPU-budget probe (`owner:researcher`).
3. Design: IR contract + guest/host ABI + resource-model shape as ADRs (`owner:architect`, then strategist acceptance).
4. CVE list for images: curate the major image CVEs and bug classes (`owner:cve-lab`, `/cve image`).
5. The pipeline for the first format end to end (IR, verifier, decoder, encoder, hostile guest, three hosts), then the remaining formats.
6. Proof: corpus entries, fuzz targets, measurement test, cross-host conformance, packaging.

## Exit criteria
- The agreed image formats disarm on the CLI and on the Rust, Python and Node hosts with byte-identical output.
- Policy: allowed kinds, max dimensions/pixels (reject or fit), metadata none/keep/external, orientation applied.
- Every format has a resource model; the generated resource page is true; streaming where the codec allows.
- 100 % of the curated major-CVE and bug-class list for images is `covered` or `not-applicable` in `docs/testing/CVE-COVERAGE.md`; hostile-guest and fuzz suites green.
- `make check` and `make wiring` green; packages build for PyPI, npm and crates.io.

## Acceptance
- [ ] Milestone gate by `strategist`: `RELEASE_READY: 0.1.0`.
