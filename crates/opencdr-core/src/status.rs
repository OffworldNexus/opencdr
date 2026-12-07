//! The closed status sets of the decoder and the encoder (ADR-0001 decision 3, design §4.2). Owned
//! here, once: the guest SDK re-exports them, and `opencdr-policy`'s status table matches on them.
//! A guest returns one of these; any other value is `internal-error` on the host.

/// Decoder statuses, returned by `opencdr_decode`.
pub mod decoder {
    /// Done: a whole document was emitted.
    pub const DONE: i32 = 0;
    /// The input is a recognised format with broken structure (`malformed-input`).
    pub const MALFORMED_INPUT: i32 = 1;
    /// A supported format using a feature outside the safe subset (`unsupported-input`).
    pub const UNSUPPORTED_INPUT: i32 = 2;
    /// A page is over `max_dimensions` under `oversize = reject`.
    pub const DIMENSIONS_EXCEEDED: i32 = 3;
    /// A page is over `max_pixels` under `oversize = reject`.
    pub const PIXELS_EXCEEDED: i32 = 4;
    /// Animated input, and the alternative's kind is not `animation`.
    pub const ANIMATED_INPUT: i32 = 5;
    /// A fault inside the decoder (`internal-error`).
    pub const INTERNAL_ERROR: i32 = 6;
    /// Several pages, and the alternative's kind is not `pages`.
    pub const MULTI_PAGE_INPUT: i32 = 7;
    /// The source has alpha, the layout has none, and `background = reject`.
    pub const ALPHA_REFUSED: i32 = 8;
    /// Done, with the background applied (the decoder reports it; the host does not verify it).
    pub const DONE_BACKGROUND_APPLIED: i32 = 9;
    /// An HDR source under `tone_mapping = none`. In 0.1.x no honest decoder returns it (an HDR source is `12`), so
    /// the host maps it to `invalid-ir` (owner decision #258).
    pub const HDR_NEEDS_TONE_MAPPING: i32 = 10;
    /// Camera RAW refused. Valid from the TIFF decoder only; any other decoder returning it is an
    /// internal error on the host.
    pub const CAMERA_RAW_REFUSED: i32 = 11;
    /// A colour description the decoder does not convert (ADR-0002 decision 3). Policy-free and fixed by the
    /// file, so it skips every later alternative; any decoder may return it, before any IR.
    pub const UNSUPPORTED_COLOR: i32 = 12;
}

/// The largest output a classic (32-bit offset) TIFF can hold: 4 GiB minus 1 MiB. Its offsets and counts are 32-bit,
/// and the writer checks every page against this ceiling before the page's IFD is written (ADR-0002 decision 7,
/// ADR-0003 decision 5). Owned here, once, next to the encoder statuses that report a breach of it.
pub const CLASSIC_TIFF_CEILING: u64 = 4_293_918_720;

/// Encoder statuses, returned by `opencdr_encode`.
pub mod encoder {
    /// Done: the output was written whole.
    pub const DONE: i32 = 0;
    /// The output cannot hold what the verified IR asks for (`output-not-available`).
    pub const OUTPUT_NOT_AVAILABLE: i32 = 1;
    /// The output would pass its byte ceiling: the classic TIFF ceiling, or the policy's `max_output_bytes`. Mapped to
    /// `output-bytes-exceeded` for TIFF; any other format returning it is an internal error (`opencdr-policy`).
    pub const OUTPUT_BYTES_EXCEEDED: i32 = 2;
    /// A fault inside the encoder (`internal-error`).
    pub const INTERNAL_ERROR: i32 = 6;
}
