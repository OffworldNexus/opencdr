# Changelog

User-visible changes only. Feature PRs add their lines under `## Unreleased`; the release PR dates the heading.

## Unreleased

- Project scaffold and autonomous harness. No released functionality yet.
- Documentation: README and docs index now explain why OpenCDR exists; TESTING_PLAN.md gains a proposed set of wide-gamut and HDR colour stories awaiting owner validation.
- The shipped IR verifier is written in Lean, and proofs check its acceptance rules against the IR specification: soundness and completeness for the streams it accepts, canonical field order, and bidi containment of metadata text. `make proofs` runs them as a build gate, with a kernel replay and 42 mutants the gate must kill. The proofs cover the verifier's rules, not every property of an output file.
- Metadata text in Bengali, Tamil, Malayalam, Oriya, Kannada, Telugu and Sinhala (combining vowel signs and viramas), the Hindi nukta and decomposed accents is admitted by the verifier instead of refused. The bundled decoder's filter still drops these marks until #174. A precomposed letter followed by a combining mark is still dropped.
- The verifier's work per call is capped at 8,388,608 fuel, down from 64,000,000: a document whose metadata needs more work than that is refused.
