//! Wire constants of IR v1, as fixed by ADR-0002 and `proofs/OpenCDR/IR/Wire.lean`.

/// The `magic` of `Begin`: the bytes `"OCIR"`, in this order.
pub const MAGIC: [u8; 4] = *b"OCIR";

/// The IR version this crate reads and writes.
pub const IR_VERSION: u16 = 1;

/// The `kind` of `Begin` for the image IR family. This is the IR's kind, not the policy's `kind`.
pub const KIND_IMAGE: u16 = 1;

/// `BAND_BYTES`: the largest `Rows` body of one band (ADR-0004 decision 8).
pub const BAND_BYTES: u64 = 524_288;

/// `MAX_SIDE`: the largest side of a page and the largest `max_width` or `max_height` of the
/// verifier's parameters (`proofs/OpenCDR/IR/Wire.lean`).
pub const MAX_SIDE: u32 = 65_535;

/// The byte length of `VerifierParams` v1 (ADR-0001 decision 6).
pub const VERIFIER_PARAMS_BYTES: usize = 24;

/// Tag of `Begin`.
pub const TAG_BEGIN: u32 = 0x0001;
/// Tag of `End`.
pub const TAG_END: u32 = 0x0002;
/// Tag of `ImageHeader`.
pub const TAG_HEADER: u32 = 0x0101;
/// Tag of `Meta`.
pub const TAG_META: u32 = 0x0102;
/// Tag of `FrameStart`.
pub const TAG_FRAME_START: u32 = 0x0103;
/// Tag of `Rows`.
pub const TAG_ROWS: u32 = 0x0104;

/// Every tag IR v1 defines. A tag outside this list is refused before its body is read.
pub const KNOWN_TAGS: [u32; 6] = [
    TAG_BEGIN,
    TAG_END,
    TAG_HEADER,
    TAG_META,
    TAG_FRAME_START,
    TAG_ROWS,
];
