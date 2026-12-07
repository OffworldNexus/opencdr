# Decisions (ADRs)

One page per decision: `ADR-NNNN-<slug>.md`, `Status: Proposed | Accepted | Amended (#issue), pending strategist acceptance | Superseded by ADR-NNNN`. An amended ADR is edited in place and lists what changed in its `Amendments` section. The foundational design questions awaiting the owner are listed in `../VISION.md` §7; accepted answers become ADRs here. Excluded from the public site.

| ADR | Decision | Status |
|---|---|---|
| [ADR-0001](ADR-0001-guest-abi.md) | Guest ABI: two `u64` imports, one shared verifier module, identification by a capability-free guest (six recognised-but-unsupported formats refused by name, decision 7), ordered policy alternatives (one required `kind`, optional `input_formats`) in the host core | Accepted (amended by #128, #152, #126 and #199; strategist, 2026-12-06) |
| [ADR-0002](ADR-0002-image-ir.md) | Image IR v1: closed frame set, fitted pages in eight developer-chosen layouts (channels × 8 or 16 bit), WebP, PNG, JPEG and TIFF output, memory-safe Rust encoders; colour: tone mapping on by default (once HDR is enabled; 0.1.x is SDR only, #258), ICC input by exact-match allow-list, decoder-reported colour result | Accepted (amended by #128, #153, #126, #181, #189, #209, #228, #258 and #295; strategist, 2026-12-06; #295, the interim default output, needs no acceptance: no decision changed) |
| [ADR-0003](ADR-0003-resource-model.md) | Resource model, size caps, per-VM fuel and the time backstop; budgets per alternative | Accepted (amended by #128, #152, #126, #199, #209 and #228; strategist, 2026-12-06) |
| [ADR-0004](ADR-0004-ir-proofs.md) | IR v1 proofs: `SafeIR` spec, theorems T1–T5, trusted base, `make proofs` gate, fallback conditions | Accepted |
