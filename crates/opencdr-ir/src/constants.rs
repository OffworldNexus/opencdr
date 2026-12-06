//! Wire constants of IR v1, as fixed by ADR-0002 and `proofs/OpenCDR/IR/Wire.lean`.

/// The `magic` of `Begin`: the bytes `"OCIR"`, in this order.
pub const MAGIC: [u8; 4] = *b"OCIR";

/// The IR version this crate reads and writes.
pub const IR_VERSION: u16 = 1;

/// The `kind` of `Begin` for the image IR family. This is the IR's kind, not the policy's `kind`.
pub const KIND_IMAGE: u16 = 1;

/// `BAND_BYTES`: the largest `Rows` body of one band (ADR-0004 decision 8).
pub const BAND_BYTES: u64 = 524_288;

/// `MAX_DELAY_MS`: the longest frame delay the IR admits, in milliseconds (ADR-0002 decision 1, `delay_ms <= 655_350`).
pub const MAX_DELAY_MS: u32 = 655_350;

/// `MAX_SIDE`: the largest side of a page and the largest `max_width` or `max_height` of the
/// verifier's parameters (`proofs/OpenCDR/IR/Wire.lean`).
pub const MAX_SIDE: u32 = 65_535;

/// The byte length of `VerifierParams` v1 (ADR-0001 decision 6, #181): 24 bytes of fields, the
/// `meta_fields` word at offset 24, and six zero bytes.
pub const VERIFIER_PARAMS_BYTES: usize = 32;

/// The number of metadata fields in the closed `MetaField` table (ids 1 to 14, one mask bit each).
pub const META_FIELD_COUNT: usize = 14;

/// The byte length of the verifier's state record (ADR-0001 decision 6).
pub const VERIFIER_STATE_BYTES: usize = 64;

/// Every frame other than `Rows` is at most this long and is seen whole by the verifier.
pub const CONTROL_WINDOW: usize = 4_096;

/// The offset of the verifier's state in its window: the parameters come first, at offset 0.
pub const WINDOW_STATE_AT: usize = VERIFIER_PARAMS_BYTES;

/// The offset of the first frame byte in the verifier's window, after the parameters and the state.
pub const WINDOW_FRAME_AT: usize = WINDOW_STATE_AT + VERIFIER_STATE_BYTES;

/// The size of the verifier's window: parameters, state and one control frame (4,192 bytes).
pub const WINDOW_BYTES: usize = WINDOW_FRAME_AT + CONTROL_WINDOW;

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
