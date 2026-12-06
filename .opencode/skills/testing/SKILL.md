---
name: Testing
description: OpenCDR lab-first testing policy. Covers test tiers (critical, story, corpus, budgets, conformance, fuzz), real VMs and a hostile guest instead of mocks, story-bound tests, and mutation testing of the verifier.
---

# Testing policy

Tests exist to prove three things: **(1) the developer experience works exactly as documented**, **(2) the wall holds** (the IR verifier, the budgets, the CVE corpus cannot silently regress), and **(3) the documented resources are true**.

## 0. `TESTING_PLAN.md` is the source of truth (human-gated)

- Every test maps to exactly one user story there, carries its id in its name (`story_img_1_…`), and runs against the **real pipeline** (real wasmtime/V8 VMs, real WASM modules, real files). Focused non-end-to-end tests exist only for the surfaces `TESTING_PLAN.md` §8 lists: the IR codec and verifier, the policy/limit arithmetic, the metadata allow-list parser. Zero pointless unit tests, meta-tests, YAML/shell/prose linters, or micro-tests.
- New user-facing feature, format, host or workflow: propose the pure user-story update (zero file/crate/code references), open the `human:review` issue, and proceed only after validation; no slice silently edits `TESTING_PLAN.md`.
- **Reviewers reject** tests with no story, unit tests duplicating end-to-end coverage, and vacuous oracles (pass when skipped, assert "no crash" or an exit code instead of output bytes, rejection codes and measured memory, compare output with itself). A security test whose oracle has never failed is suspect.

## 1. Test tiers & gate split

| Tier | Where | Runs in | Protects |
|---|---|---|---|
| **critical** (protected) | `crates/<crate>/tests/critical_*.rs`, `hosts/python/tests/critical/`, `hosts/node/test/critical/`, `corpus/**` | `make fast-check` (Rust); all in `make check` | the wall: verifier rules, hostile guest, budgets-as-rejections, metadata allow-list, every CVE entry |
| **story** | `crates/*/tests/story_*.rs`, host test dirs | `make fast-check` & `make check` | the user stories: constraints honoured, orientation, EXIF modes, per-format output |
| **corpus** | `make cve` (`scripts/cve.sh`) | `make check`; per format epic | past-CVE regressions on every host + the generated coverage ledger |
| **budgets** | `make budgets` (`scripts/budgets.sh`) | epic gates that touch a decoder/encoder; `--check` in `make check` | "documented = enforced = measured" (skill `resource-budgets`) |
| **conformance** | `make e2e-hosts` (`scripts/e2e-hosts.sh`) | `make check` | Rust, Python and Node produce byte-identical output and identical rejections |
| **fuzz** | `make fuzz` (`scripts/fuzz.sh`) | smoke at gates; long runs in a scheduled CI job | the IR verifier and every parser against arbitrary bytes |
| **docs** | `make docs-check` | any doc slice, and `make check` | zero broken links/anchors, strict build |

A gate that has no implementation yet prints `NOT WIRED` and `make wiring` fails: a milestone cannot be released while a gate it names is unwired. **A gate must also fail when it ran zero tests** (`N passed` > 0, `N entries ran` = number of manifests).

## 2. Protected critical tests and the corpus

- Adding files under `crates/*/tests/critical_*.rs`, `hosts/*/tests/critical/` or `corpus/` is **always allowed**.
- Modifying, deleting or weakening an existing critical test or corpus entry is **forbidden** unless the issue's `## Paths` explicitly cover that file **and** its `## Goal` explains why. A corpus `expect` may be tightened, never loosened.
- Never add `#[ignore]`, `pytest.mark.skip`, `xfail`, `test.skip`, `.only` or weaken an assertion.

## 3. Lab-first rules (`review-arch` and `review-sec` enforce)

- **Real components, ZERO fake test doubles.** Run the real decoder, encoder and verifier in real VMs; never write `Mock*`/`Stub*` decoders, engines or verifiers. The one sanctioned stand-in is the **hostile guest** (`opencdr-test-guests`): a real WASM module that behaves like a fully compromised decoder (invalid IR, oversized counts, endless output, import abuse). It is a test *adversary*, not a double.
- **Both the allowed AND the hostile path** in every security or policy test: a valid file passes and is correct (decoded pixels match a reference within the documented tolerance, compared by an independent reader), and each way to break it is rejected with the exact code (truncated, lying dimensions, bomb, trailing payload, over-limit, disallowed kind).
- **Independent oracles.** "The output is well-formed" is asserted by a reader we did not write (Pillow `verify()` for images, `qpdf --check` for PDFs, `ffprobe -v error` for A/V — as test-only tools driven by `uv run --no-project`). Reference-image comparisons use a fixed metric and tolerance recorded in the test.
- **Zero source-grep guard scripts.** Invariants live in crate dependency graphs, `forbid(unsafe_code)`, types, and real tests, never in regex scanners over `.rs`/`.md` text.
- **Consolidate CLI assertions:** test `--help`, `--version`, bad flags and bad policy values in one coherent test, not ten subprocess spawns for substring checks.

## 4. Mutation testing (`cargo mutants`) and fuzzing at gates

At epic and milestone gates touching `opencdr-ir`, `opencdr-policy`, `opencdr-metadata` or a verifier rule, run `TMPDIR=$HOME/.cache/opencdr-mutants cargo mutants -p <crate>` (scratch on disk, never tmpfs `/tmp`), target **>= 85 %** killed, and close meaningful non-equivalent survivors in coarse grouped slices (never one issue per mutant). `make fuzz` smoke-runs every fuzz target for a fixed short budget; crashes are minimized into `corpus/fuzz/<crate>/` and fixed with a critical test.
