//! RES-3: the output cap a TIFF target runs under (ADR-0003 decision 5). The classic TIFF offsets are 32-bit, so the cap is
//! the lower of the policy's `max_output_bytes` and the classic ceiling. Every other output keeps the policy's value. The
//! attempt resolves this value once, so the encoder's write cap and the limit a refusal names read the same figure.

use std::time::Duration;

use opencdr_core::status::CLASSIC_TIFF_CEILING;
use opencdr_policy::Format;

use super::Budgets;

/// The budgets of a run whose output cap is `max_output_bytes`; the other limits play no part in the cap.
fn budgets(max_output_bytes: u64) -> Budgets {
    Budgets {
        max_fuel: 1,
        max_memory_bytes: 1,
        max_memory: 1,
        max_ir_bytes: 1,
        max_output_bytes,
        max_time: Duration::from_secs(1),
    }
}

#[test]
fn res_3_a_tiff_target_caps_its_output_at_the_classic_ceiling() {
    let just_above = CLASSIC_TIFF_CEILING.saturating_add(1);
    // Below the ceiling the policy's value stands; at or above it, the ceiling applies, however large the policy asks.
    assert_eq!(
        budgets(4096).for_output(Format::Tiff).max_output_bytes,
        4096
    );
    assert_eq!(
        budgets(CLASSIC_TIFF_CEILING)
            .for_output(Format::Tiff)
            .max_output_bytes,
        CLASSIC_TIFF_CEILING
    );
    assert_eq!(
        budgets(just_above)
            .for_output(Format::Tiff)
            .max_output_bytes,
        CLASSIC_TIFF_CEILING
    );
    assert_eq!(
        budgets(u64::MAX).for_output(Format::Tiff).max_output_bytes,
        CLASSIC_TIFF_CEILING
    );
}

#[test]
fn res_3_a_png_target_keeps_the_developers_value_above_the_ceiling() {
    let just_above = CLASSIC_TIFF_CEILING.saturating_add(1);
    assert_eq!(
        budgets(just_above).for_output(Format::Png).max_output_bytes,
        just_above
    );
    assert_eq!(
        budgets(u64::MAX).for_output(Format::Png).max_output_bytes,
        u64::MAX
    );
}
