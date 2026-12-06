---
name: ir-contract
description: MANDATORY before adding, changing or consuming an IR frame, the IR verifier, or the guest/host ABI in OpenCDR. The intermediate representation must be as dumb and safe as possible, so anything the encoder reads can be guaranteed harmless.
---

# The IR contract

The IR is the only thing that crosses from the decoder VM to the encoder VM. OpenCDR's security argument is a single sentence about it:

> If the decoder is fully compromised, the worst the encoder can be asked to write is whatever a small, strict, shared verifier accepted.

Everything below exists to keep that sentence true and short. The owner's brief is the source of this rule ("as dumb and safe as possible, so the inputs to the encoder can be guaranteed to be harmless"); the frame set itself is an architect-owned design (`docs/design/`, ADRs), never an agent's improvisation.

```mermaid
flowchart LR
  in["untrusted bytes"] --> dec["decoder VM<br/>(assume owned)"]
  dec -- "IR frames" --> ver{{"verifier<br/>strict, canonical, bounded"}}
  ver -- "accepted frames only" --> enc["encoder VM"]
  ver -- "violation" --> rej["Rejected(code)"]
  enc --> out["fresh output file"]
```

## Rules (every one is a review `[BLOCKER]` if broken)

1. **Closed, versioned grammar.** A frame is a tag from a fixed enum plus fixed-width fields. An unknown tag, version or field is a rejection, never "skip and continue". There is no extension mechanism.
2. **Only what the output needs.** A frame exists because the encoder cannot write the output without it. If a field would only be forwarded, copied or "preserved", it does not belong in the IR. Metadata is not preserved by default: it appears only through the allow-listed metadata frames, which are opt-in (skill `security-invariants` §4).
3. **No opaque bytes except samples.** The only variable-length payloads are sample data (pixels, audio samples, glyph/path coordinates) whose exact byte length is *derived* from earlier declared geometry (`width × height × channels × depth`, `sample_count × channels`). A payload whose length is not derivable does not exist. No blobs, no "raw chunks", no embedded files, no streams of unknown meaning.
4. **No strings in the pixel path.** Text appears only in allow-listed fields with a restricted charset (printable ASCII or validated UTF-8 subset), a maximum length, and a typed destination. Never a filename, URL, path, command, script or font name from the input.
5. **No references.** No offsets, pointers, handles, ids that refer to other frames, object numbers, URIs, or "see also". Frames are self-contained and ordered; ordering is the only structure.
6. **Everything bounded and declared first.** Counts and sizes are declared before the payload they bound, are checked against `Limits` (skill `resource-budgets`) with `checked_*` arithmetic, and nesting has a fixed maximum depth. Integers are fixed width and range-checked; floats (if any exist) must be finite and inside a declared range (NaN/Inf are rejections).
7. **Canonical encoding.** Exactly one byte representation per IR value. The verifier rejects non-canonical forms (padding, alternative lengths, reordered fields), so the same input always produces the same IR bytes and the same output bytes.
8. **Streamable by construction.** Frames carry bands/rows/strips/pages/blocks, each of bounded size, so the verifier and the encoder keep O(frame-size) state and the pipeline keeps O(band) memory. A frame that forces the receiver to buffer the document is a design defect unless an accepted ADR documents that format as O(frame).
9. **One verifier, everywhere.** The shipped verifier is the shared WASM module (a pure step function, ADR-0001 decision 6, written in Lean per ADR-0004) used identically by every host and by the encoder's own input check. The Rust reference verifier in `opencdr-ir` is the differential oracle: it keeps `#![forbid(unsafe_code)]`, has no I/O, a fuzz target and the >= 85 % mutation gate. A host-specific copy of any verifier rule is a `[BLOCKER]`.
10. **Fuzzed and mutation-tested.** The verifier has a fuzz target from its first commit and runs under `cargo mutants` at gates (target >= 85 % killed). A rule without a test that fails when the rule is removed is not a rule.

## Changing the IR

Adding or changing a frame needs: an ADR (`Status: Proposed` → accepted by `strategist`), the one-paragraph security argument restated with the new frame, verifier rules + tests for **both** the accepted shape and every malformed shape (truncated, oversized count, geometry that does not multiply out, wrong order, repeated header, trailing bytes), a fuzz seed, a corpus entry for the bug class it must stay immune to, and a `TESTING_PLAN.md` story if users can see the difference.

## Hostile guest

`opencdr-test-guests` (a real WASM module built in-repo) plays a fully compromised decoder: emits oversized counts, lying geometry, endless frames, non-canonical encodings, unknown tags, and calls every import with garbage. The verifier and budget tests run against it on every host. This test is what turns the security argument from prose into a regression check.
