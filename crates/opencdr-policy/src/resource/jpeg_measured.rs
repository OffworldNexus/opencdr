//! The JPEG encoder's constants (ADR-0003 decision 3, `encoder_memory`, baseline JPEG): `c_je` and `k_je`, stored as every
//! constant is, at `RATIO_SCALE`.
//!
//! They are fitted by hand to the RES-3 ladder of the real module (the RGB peaks of
//! `crates/opencdr-host/tests/res_3_jpeg_encoder_memory.rs`), and that host test re-checks them on every run against the
//! policy's own contract (`breach` in `tolerance.rs`: soundness, and the ratio with its memory slack). This is not a generated
//! pipeline; the `@generated` measurement script is follow-up #283.
//!
//! The measured RGB peaks (the module's linear memory after a run, in bytes): 393,216 at widths 1, 64 and 1024; 655,360 at
//! 4096 (flat over heights 128 and 640); 1,376,256 at 16,384; 3,997,696 at 65,535. The slope over the widths above 4096 is
//! about 53.3 bytes a column. The module holds the crate's three component rows of 16 rows each (48 bytes a column) and one
//! row buffer (3 bytes), which is 51 in theory; the extra two bytes a column are not accounted for yet, and the constants
//! follow the measurement, not the theory.
//!
//! `k_je` is 58 because it is the smallest whole slope at which the line still fits under the 1.25 ratio at every measured
//! point without the memory slack (the slack in `tolerance.rs` is 320 KiB; the constants do not rely on it). `c_je` is 428,032
//! bytes: the constant at which the line sits above every point (soundness) at that slope. The largest ratio is 1.24, at 1024.

use super::calibration::Constant;

/// Whether the constants below come from a measurement.
pub const MEASURED: bool = true;

/// The constants, in the stored fixed-point form (value × `RATIO_SCALE`).
pub const SCALARS: [(Constant, u64); 2] = [
    (Constant::CJpegEncode, 428_032 * 65_536),
    (Constant::KJpegEncode, 58 * 65_536),
];
