//! RES-3 on the real JPEG encoder module (ADR-0003 decision 3, the `encoder_memory` row of the baseline JPEG encoder; decision
//! 10, the contract): the module's memory is its linear memory's high-water mark after a run (`Host::encode_ir_at`: the real
//! VM, imports and limiter). The model is `c_je + k_je × W`, evaluated by the policy with the constants of its measurement,
//! and the contract is `measured <= model <= 1.25 × measured` at every point. The module holds one row of the picture, so the
//! memory is flat in the height. A page past its memory cap ends as `memory-exceeded`, never as a trap.

mod common;

use common::TestResult;
use common::encoder_limits;
use common::jpeg::{document, gradient, jpeg_host};
use opencdr_host::Host;
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::resource::{
    Calibration, DocFeatures, Env, PageFeatures, Quantity, Reference, breach, evaluate,
    jpeg_encode_model,
};
use opencdr_policy::{Code, Format};
use opencdr_testkit::ir_gen;

/// The encoder's memory row is bounded on every row, so the reference flags do not apply to it.
const NO_REFERENCE: Reference = Reference {
    decode: false,
    encode: false,
};

/// The points the contract is checked at: widths from one pixel to 65,535, and two heights at one width.
const POINTS: [(u32, u32); 7] = [
    (1, 65_535),
    (64, 2048),
    (1024, 1024),
    (4096, 128),
    (4096, 640),
    (16_384, 40),
    (65_535, 20),
];

/// The memory the JPEG encoder reaches writing a `width` by `height` RGB page: its high-water mark after a successful run.
fn peak(host: &Host, width: u32, height: u32) -> Result<u64, String> {
    let samples = gradient(Layout::Rgb8, width, height);
    let stream = ir_gen::stream(&document(Layout::Rgb8, width, height, samples))?;
    let encoded = host
        .encode_ir_at(
            Format::Jpeg,
            75,
            EncoderOptions::new(false, false),
            &stream,
            &encoder_limits(1 << 30, 256 << 20),
        )
        .map_err(|rejected| format!("the encoder run was refused: {rejected:?}"))?;
    Ok(encoded.memory_bytes)
}

/// The policy's model of the encoder's memory for a `width` by `height` RGB page, with the shipped constants.
fn model(width: u32, height: u32) -> Result<u64, String> {
    let doc = DocFeatures {
        input_bytes: 0,
        metadata_bytes: 0,
        in_layout: Layout::Rgb8,
        out_layout: Layout::Rgb8,
        interlaced: false,
        pages: vec![PageFeatures {
            in_width: width,
            in_height: height,
            width,
            height,
            frames: 1,
        }],
    };
    let calibration = Calibration::jpeg();
    let env = Env {
        doc: &doc,
        calibration: &calibration,
    };
    evaluate(&jpeg_encode_model(), Quantity::EncoderMemory, &env)
        .map_err(|error| format!("{error:?}"))
}

#[test]
fn res_3_the_jpeg_model_bounds_every_measured_point_within_the_contract() -> TestResult {
    let host = jpeg_host()?;
    for (width, height) in POINTS {
        let measured = peak(&host, width, height)?;
        let bound = model(width, height)?;
        eprintln!(
            "jpeg encoder memory: {width} x {height} RGB: measured {measured} B, model {bound} B"
        );
        // The contract is the policy's, one copy: soundness and the ratio bound with the memory slack (tolerance.rs).
        if let Some(breached) = breach(Quantity::EncoderMemory, measured, bound, NO_REFERENCE) {
            return Err(format!(
                "{width} x {height}: the model {bound} B breaches the contract ({breached:?}) against the measured {measured} B"
            ));
        }
    }
    Ok(())
}

#[test]
fn res_3_the_jpeg_encoder_memory_is_flat_in_the_height() -> TestResult {
    let host = jpeg_host()?;
    let short = peak(&host, 4096, 128)?;
    let tall = peak(&host, 4096, 640)?;
    if short.abs_diff(tall) > 64 * 1024 {
        return Err(format!(
            "the memory grows with the height: {short} B at 128 rows, {tall} B at 640"
        ));
    }
    Ok(())
}

#[test]
fn res_3_a_jpeg_page_past_its_memory_cap_is_memory_exceeded_not_a_trap() -> TestResult {
    // The module's own memory for a 65,535-wide RGB row is about 4 MB: under a 1 MiB cap the limiter refuses the growth, and
    // the host classifies it as memory-exceeded (C11), never as an unclassified trap.
    let host = jpeg_host()?;
    let stream = ir_gen::stream(&document(
        Layout::Rgb8,
        65_535,
        4,
        gradient(Layout::Rgb8, 65_535, 4),
    ))?;
    let options = EncoderOptions::new(false, false);
    host.encode_ir_at(
        Format::Jpeg,
        75,
        options,
        &stream,
        &encoder_limits(1 << 30, 256 << 20),
    )
    .map_err(|rejected| format!("the allowed path was refused: {rejected:?}"))?;
    match host.encode_ir_at(
        Format::Jpeg,
        75,
        options,
        &stream,
        &encoder_limits(1 << 30, 1 << 20),
    ) {
        Err(rejected)
            if rejected.code() == Code::MemoryExceeded && rejected.key() == Some("max_memory") =>
        {
            Ok(())
        }
        other => Err(format!(
            "a JPEG page past max_memory 1 MiB was not memory-exceeded: {other:?}"
        )),
    }
}
