//! IMG-6 through the real JPEG decoder module (docs/design/images-ir.md section 4.3; ADR-0001 decision 9): broken JPEG input
//! ends as a typed rejection with a stable code, and never as a crash, a hang or an echo of the input. The decoder is the
//! module that wraps libjpeg-turbo; the run is `Host::disarm` with the real identify, verifier and PNG encoder
//! (`common::jpeg::jpeg_decoder_host`). A readable header is not here: WALL-2 owns that check (wall_2_jpeg_decoder_load_check).

mod common;

use common::jpeg::{document, gradient, jpeg_decoder_host, native_jpeg};
use common::{TestResult, builder};
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::{Code, Kind};
use opencdr_testkit::ir_gen;

/// A valid baseline JPEG of a 16 by 16 gradient, written by the native JPEG writer from a verified IR stream.
fn baseline_jpeg() -> Result<Vec<u8>, String> {
    let samples = gradient(Layout::Rgb8, 16, 16);
    let stream = ir_gen::stream(&document(Layout::Rgb8, 16, 16, samples))?;
    native_jpeg(&stream, 80, EncoderOptions::new(false, false))
}

/// The code and the debug text of the refusal the host gives `input`; an input that is disarmed is an error here. The policy
/// is the testkit's image policy, whose output is the released PNG.
fn refusal(input: &[u8]) -> Result<(Code, String), String> {
    let host = jpeg_decoder_host()?;
    let policy = builder(Kind::Image)
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    match host.disarm(input, &policy) {
        Ok(_) => Err("the input was disarmed".to_owned()),
        Err(rejected) => Ok((rejected.code(), format!("{rejected:?}"))),
    }
}

#[test]
fn img_6_a_truncated_jpeg_header_is_malformed_input() -> TestResult {
    let input = baseline_jpeg()?;
    // Ten bytes: the start-of-image marker and the start of the first segment. libjpeg reads the end of the input as
    // its own end-of-image marker and its error path traps, which the host maps to malformed-input.
    let truncated = input
        .get(..10)
        .ok_or("the JPEG is shorter than ten bytes")?;
    let (code, _) = refusal(truncated)?;
    if code == Code::MalformedInput {
        Ok(())
    } else {
        Err(format!(
            "a truncated JPEG header is {code:?}, not malformed-input"
        ))
    }
}

#[test]
fn img_6_a_non_jpeg_body_behind_the_jpeg_signature_is_malformed_input_and_echoes_no_input()
-> TestResult {
    // The signature passes identify, so the decoder reads the body and traps: the bytes must not come back in the text.
    let text = b"\xff\xd8\xff this is text, not a marker stream";
    let (code, debug) = refusal(text)?;
    if code != Code::MalformedInput {
        return Err(format!("a non-JPEG body is {code:?}, not malformed-input"));
    }
    if debug.contains("this is text") {
        return Err("the rejection echoes input bytes".to_owned());
    }
    Ok(())
}

#[test]
fn img_6_unrecognised_bytes_never_reach_the_jpeg_decoder() -> TestResult {
    // Identify names the format before any decoder runs: bytes without a JPEG signature are unknown-format, not a
    // decoder's malformed-input.
    let (code, _) = refusal(b"plain text, no image signature at all")?;
    if code == Code::UnknownFormat {
        Ok(())
    } else {
        Err(format!(
            "unrecognised bytes are {code:?}, not unknown-format"
        ))
    }
}
