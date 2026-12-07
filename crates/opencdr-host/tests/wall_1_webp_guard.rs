//! WALL-1 (a compromised decoder gets nowhere) at the WebP encoder: a page whose side the WebP codecs cannot hold is refused by
//! the module's own guard before any codec runs, so no output exists to leak. The lossy codec's side limit is 16,383 (the VP8
//! key frame's 14-bit dimension), the lossless codec's 16,384 (the VP8L width less one); a 16,384-wide lossy page and a
//! 16,385-wide lossless page are `internal-error` through the real module. Each refusal sits beside the allowed side of its
//! own codec, so the guard is not refusing everything.
//!
//! The verifier receives the WebP side too: `VerifierParams` takes the policy's per-output box (`Policy::page_caps`, which clamps
//! to the output's largest side), so a hostile decoder's 16,384-wide lossy page is refused as `invalid-ir` before any encoder
//! runs (`wall_1_hostile_decoder.rs`, scenario 75). This guard is the module's own second check, the one a caller reaches when
//! it bypasses the policy.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the test sizes its own pictures and checks nothing it does not build"
)]

mod common;

use common::webp::{channels_of, check_chunk_allow_list, still, webp_host};
use common::{TestResult, encoder_limits};
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::{Code, Format};
use opencdr_testkit::{ir_gen, webp};

/// A one-row RGB8 still of `width` pixels: the samples are a ramp, so the stream carries real bytes.
fn wide_row(width: u32) -> Result<Vec<u8>, String> {
    let samples = (0..usize::try_from(width).map_err(|e| format!("{e}"))? * 3)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    ir_gen::stream(&still(Layout::Rgb8, width, 1, samples))
}

#[test]
fn wall_1_the_webp_module_refuses_a_side_its_codec_cannot_hold_before_any_codec_runs() -> TestResult
{
    let host = webp_host()?;
    let limits = encoder_limits(64 << 20, 256 << 20);
    let refused = [
        ("lossy 16384 wide", 16_384_u32, false),
        ("lossless 16385 wide", 16_385, true),
    ];
    for (what, width, lossless) in refused {
        let stream = wide_row(width)?;
        match host.encode_ir_at(
            Format::Webp,
            75,
            EncoderOptions::new(lossless, false),
            &stream,
            &limits,
        ) {
            Err(rejected) if rejected.code() == Code::InternalError => {}
            other => return Err(format!("{what}: expected internal-error, got {other:?}")),
        }
    }
    Ok(())
}

#[test]
fn wall_1_the_sides_each_codec_holds_are_encoded_and_read_at_their_size() -> TestResult {
    let host = webp_host()?;
    let limits = encoder_limits(64 << 20, 256 << 20);
    let allowed = [
        ("lossy 16383 wide", 16_383_u32, false),
        ("lossless 16384 wide", 16_384, true),
    ];
    for (what, width, lossless) in allowed {
        let stream = wide_row(width)?;
        let written = host
            .encode_ir_at(
                Format::Webp,
                75,
                EncoderOptions::new(lossless, false),
                &stream,
                &limits,
            )
            .map_err(|rejected| format!("{what}: refused as {:?}", rejected.code()))?
            .bytes;
        check_chunk_allow_list(&written).map_err(|error| format!("{what}: {error}"))?;
        let decoded = webp::decode(&written).map_err(|error| format!("{what}: {error}"))?;
        if (decoded.width, decoded.height) != (width, 1)
            || decoded.channels < channels_of(Layout::Rgb8)
        {
            return Err(format!(
                "{what}: decoded {}x{} with {} channels",
                decoded.width, decoded.height, decoded.channels
            ));
        }
    }
    Ok(())
}
