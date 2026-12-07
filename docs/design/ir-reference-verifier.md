---
status: Implemented (#133: differential, fuzz body, mutation gate; fix pass 2)
owner: implementer
issue: "#133 (epic #83); spec: ir-proofs.md §8 slice 4"
---
# The Rust reference verifier and its differential

The shipped verifier is a Lean module run as WASM. Its independent check is the Rust reference in `opencdr-ir`
(`opencdr_ir::reference`): written from the spec, never from the Lean verifier. This page says how the two are compared,
how to read a divergence, and what the gates run.

```console
$ cargo test -p opencdr-host --test wall_1_verifier_differential   # shipped module against the reference (about 18 s)
$ cargo +nightly fuzz run verify_reference                         # from the repository root; `make fuzz` stays NOT WIRED
$ make mutants-verifier                                            # minutes: cargo-mutants on the reference, at least 85 % killed
```

`make rs-test` runs the differential and the stable smoke test too, so `make fast-check` covers them. The mutation gate
and the fuzzer do not run there.

```mermaid
flowchart LR
  gold["golden and band vectors<br/>verdicts written from the spec"] --> wasm["shipped verifier.wasm<br/>a fresh instance per stream"]
  gold --> ref["Rust reference<br/>opencdr_ir::reference"]
  text["text edge streams<br/>no verdict written"] --> wasm
  text --> ref
  gen["seeded streams<br/>no verdict written"] --> wasm
  gen --> ref
  fuzz["fuzz bytes<br/>vectors::check_stream"] --> ref
  wasm --> cmp{"verdict per frame<br/>and at the end"}
  ref --> cmp
  cmp -->|equal| pass["pass"]
  cmp -->|differ| report["report: seed or vector,<br/>params, frame, both verdicts, head"]
```

## What is compared

- **Verdicts, not state.** Each step gives `Accepted` or `Refused`, and `end` gives one verdict. The module's 64-byte
  state and the reference's typed record are different encodings, so they are never compared. The first refusal ends a
  stream, as it ends an attempt. A budget that ends a step or `end` is a failure of the module.
- **Golden and band vectors** (`vectors::named()`, `vectors::band_vectors()`): both verifiers must give the hand-written
  verdict at every frame and at the end, and each other. A band vector is a correct band layout (accepted) or one wrong
  band length, one byte longer or shorter at the first or the last band of the widest three-band page, refused at the
  `Rows` frame it names.
- **Text edge streams** (`vectors::text_streams()`, about 8,100 streams): every code point at `lo − 1`, `lo`, `hi` and
  `hi + 1` of the allowed, combining-class, joining, emoji-base and invisible tables and of the hard-deny and context sets;
  the context pairs (virama and ZWJ, joining types around ZWNJ, selectors after a base or a non-base, mark pairs in and
  out of canonical order); isolates to depth five and a stray PDI; the text caps and one byte over; malformed UTF-8.
  **No verdict is written for these streams.** The check is agreement only, and the run must contain both verdicts.
- **Seeded streams** (`vectors::generated(seed, n)`, 25,000 streams): about 70 % are valid documents. Each is then mutated
  or not. No verdict is written; the check is agreement. The run asserts a coverage table from its own verdicts: accepted
  streams per layout (all eight), per metadata mode, multi-page, animated, with `Meta`, alpha twin, Display P3, and
  refusals at each phase (parameters or `Begin`, header, `Meta`, `FrameStart`, `Rows`, `End`, `end()`). A count below its
  threshold fails the test and prints the table.

## Independence

The reference is written from `proofs/OpenCDR/IR/{Spec,Text,Wire,Abi}.lean` and `docs/design/images-ir.md` §4.2–§4.7. It
imports no module of the Lean verifier (`proofs/OpenCDR/IR/Verifier/*`). It reuses the crate's wire owners for the frame
grammar and the fields (`Frame`, `VerifierFlags`, `MetaFields`, `ColorSpace`, `Geometry`) and the generated Unicode
tables, which the Lean side shares (ADR-0004 decision 5 names that base as trusted). Its parameter word is read by its own
`RefParams`, which follows `Spec.lean`: a zero side and a zero pixel cap are refused at the first header, not at `Begin`.
The reference keeps its own text caps, calendar, gcd and parameter reader rather than sharing those of `opencdr-metadata`
and `VerifierParams`: independence from shared owners is the point (ADR-0004).

## Reading a divergence

A failing run names the place and the inputs:

```text
seed 17, stream 3: divergence at frame 2: the shipped module says Accepted, the reference Refused;
params 0100010040000000…; frame head 0100000008000000…
```

- `seed` and `stream`, or the vector or text-stream name, reproduce the stream (`generated(seed, n)[stream]`, `named()`).
- `frame` is the index whose verdicts differ; `end` means every frame agreed and `end` did not.
- `params` is the 32-byte word and `frame head` the first 24 bytes of the frame (the prefix and the first body bytes).
  The report never prints a whole stream.

Classify the divergence before touching anything:

1. **A reference bug:** fix `opencdr-ir/src/reference`, and add a vector that names the rule.
2. **A disagreement between the module and the spec, or an ambiguity in the spec:** do not edit `proofs/` or weaken the
   vector. Add a `KNOWN_DIVERGENCES` entry with the vector name, the frame, both verdicts and the open question, and
   raise the question with the owner. The test fails if the divergence changes and if it disappears.

`KNOWN_DIVERGENCES` is empty while the two verifiers agree. A negative control confirmed the gate: refusing
`max_pixels = 0` in the reference fails the zero-pixel vector and seed 1, stream 22, at frame 0.

## Gates

| Gate | Runs | Passes when |
|---|---|---|
| `wall_1_verifier_differential` (opencdr-host) | `make rs-test`, `fast-check`; about 18 s | every golden and band vector gets its verdict; text and seeded streams agree; the coverage table meets its thresholds |
| `cve_3_*` smoke (opencdr-ir) | `make rs-test` | the body passes fixed seeds, and at least one stream reaches T4 |
| `verify_reference` fuzz target | `cargo +nightly fuzz run verify_reference` | the body never fails; `make fuzz` (scripts/fuzz.sh) is not wired yet |
| `make mutants-verifier` | on demand, about 8 minutes | at least 85 % of mutants of `src/reference/**` are killed (`scripts/mutants-gate.sh`) |

The fuzz body runs the reference the way the host does, and it checks one property: an accepted stream is canonical.
That is a partial T4 (ADR-0004 decision 3). It calls the crate's own `parse` and `serialise`, so it shows that an accepted
stream round-trips through the owner's reader and writer. It does not show that the spec's `parse` agrees.

The mutation gate reads `mutants.out/outcomes.json`, which it is given fresh each run. A timed-out mutant counts as
killed, since a hang is a detected change. The ratio is killed = (caught + timeout) / (caught + timeout + missed).
Unviable mutants are reported and left out. The gate fails under 85 %, when no mutant ran, and when cargo-mutants exits
with a code other than 0, 2 or 3.

## Not covered yet

These are follow-up issues, not gaps the gates hide:

- **NFC `Maybe` marks and the pair table (#178).** The shipped tables admit only `NFC_Quick_Check = Yes`, and the reference
  refuses every `Maybe` mark. Both wait for the pair table. The spec's amendment (ir-proofs §3) admits the non-composing
  marks, so the differential cannot see that rule yet. `nfc_maybe_mark_until_issue_178` pins the current refusal.
- **Bignum-trapping native build.** The differential compares the shipped module and the reference, not a native build
  that traps on big-number paths (ir-proofs §4, "no bignum").
- **Encoder reader against the spec's `parse`.** ir-proofs §8 slice 4 names it; the encoder's reader is not differenced yet.
- **Short frame heads.** The host always passes `min(len, 4096)` bytes. The reference refuses a shorter head, and no test
  drives that path through the host.
- **Timed fuzzing.** The fuzz target builds in this tree; a timed fuzz run is a scheduled job, not a gate.

## Navigation

- [IR v1 proofs](ir-proofs.md): the spec, the theorems, the fallback conditions (§6) and the slices (§8).
- [Image IR](images-ir.md) §4.2–§4.7: the window contract and the frame rules the reference follows.
- [Lessons](../knowledge/LESSONS.md), section "Rust reference verifier (#133)": the traps this page relies on.
