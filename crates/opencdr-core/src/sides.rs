//! The largest side each WebP codec can hold (ADR-0002 decision 6, amendment #209). One owner: the policy's output table
//! and the WebP writer's guard both name these, so a change to a codec's limit moves both at once.

/// The largest side of a lossy WebP: the VP8 key frame's 14-bit dimension, which holds 16,383.
pub const WEBP_LOSSY_MAX_SIDE: u32 = 16_383;

/// The largest side of a lossless WebP: the VP8L header's 14-bit width less one, which holds 16,384.
pub const WEBP_LOSSLESS_MAX_SIDE: u32 = 16_384;
