//! The writer's two injected limits: the byte ceiling (TC5, ADR-0003 decision 5) and the held compressed bytes of one
//! page (TC6, ADR-0003 decision 4).

use opencdr_core::status::CLASSIC_TIFF_CEILING;

/// The most compressed bytes one page may hold before its IFD is written: `2^31 - 1 MiB - 1`. On wasm32 a buffer above
/// `isize::MAX` (`2^31 - 1`) is a capacity panic rather than an allocation failure, so a page that would reach this size
/// is refused with `output-bytes-exceeded` before the buffer can grow that far.
#[allow(
    clippy::arithmetic_side_effects,
    reason = "a constant expression: the subtraction is evaluated at compile time and cannot overflow"
)]
pub const HOLD_MAX: usize = (1_usize << 31) - (1_usize << 20) - 1;

/// The limits a writer runs under. The defaults are the classic TIFF ceiling and [`HOLD_MAX`]; a test injects smaller
/// values to make a page cross them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriterLimits {
    /// The most bytes the file may reach. A value above the classic ceiling is clamped to it, since offsets are 32-bit.
    pub ceiling: u64,
    /// The most compressed bytes one page may hold before its IFD is written.
    pub hold_max: usize,
}

impl Default for WriterLimits {
    fn default() -> Self {
        Self {
            ceiling: CLASSIC_TIFF_CEILING,
            hold_max: HOLD_MAX,
        }
    }
}
