# Decisions (ADRs)

One page per decision: `ADR-NNNN-<slug>.md`, `Status: Proposed | Accepted | Amended (#issue), pending strategist acceptance | Superseded by ADR-NNNN`. An amended ADR is edited in place and lists what changed in its `Amendments` section. The foundational design questions awaiting the owner are listed in `../VISION.md` §7; accepted answers become ADRs here. Excluded from the public site.

| ADR | Decision | Status |
|---|---|---|
| [ADR-0001](ADR-0001-guest-abi.md) | Guest ABI: two `u64` imports, one shared verifier module, identification by a capability-free guest (HEIC/HEIF/AVIF refused by name), ordered policy alternatives in the host core | Amended (#128), pending strategist acceptance |
| [ADR-0002](ADR-0002-image-ir.md) | Image IR v1: closed frame set, fitted pages in eight developer-chosen layouts (channels × 8 or 16 bit), WebP, PNG and TIFF output, memory-safe Rust encoders | Amended (#128), pending strategist acceptance |
| [ADR-0003](ADR-0003-resource-model.md) | Resource model, size caps, per-VM fuel and the time backstop; budgets per alternative | Amended (#128), pending strategist acceptance |
