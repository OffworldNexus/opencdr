//! WALL-1 and IMG-6 on the real verifier module (`dist/verifier/verifier.placeholder.wasm`, built by
//! `make verifier`): the verifier accepts a canonical stream built through `opencdr-ir`, and refuses a
//! stream that is out of order, carries a frame after `End`, ends early, is broken, or carries a metadata
//! field outside the policy's mask (#181). Every frame of an attempt crosses it before it could reach an
//! encoder (ADR-0001 decision 6).

mod common;

use common::{TestResult, standard_host};
use opencdr_host::{Verdict, VerifierVm};
use opencdr_ir::{
    AnimFrame, ColorSpace, Document, Layout, MetaEntry, MetaField, MetaValue, Page, serialise,
};
use opencdr_policy::{AttemptParams, Channels, Format, Kind, MetaGroup, MetadataMode, Policy};

/// The attempt parameters of a gray 8-bit PNG, with metadata off unless `groups` are given.
fn gray_params(groups: &[MetaGroup]) -> Result<AttemptParams, String> {
    let mut builder = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Gray)
        .output_format(Format::Png);
    if !groups.is_empty() {
        builder = builder
            .metadata(MetadataMode::Keep)
            .metadata_groups(groups.iter().copied());
    }
    let policy = builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    policy
        .attempt_params()
        .map_err(|rejected| format!("the attempt is refused: {:?}", rejected.code()))
}

/// A gray 8-bit page of 2 × 1 pixels, with the given metadata.
fn stream(metadata: Vec<MetaEntry>) -> Result<Vec<u8>, String> {
    let document = Document {
        metadata,
        pages: vec![Page {
            width: 2,
            height: 1,
            layout: Layout::Gray8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![0x10, 0x20],
            }],
        }],
    };
    serialise(&document).map_err(|err| format!("the golden stream does not serialise: {err:?}"))
}

/// The frames of a stream, each whole: its eight-byte prefix and its body.
fn frames_of(bytes: &[u8]) -> Result<Vec<&[u8]>, String> {
    let mut frames = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let prefix = rest.get(4..8).ok_or("a frame prefix is cut")?;
        let body = usize::try_from(u32::from_le_bytes(
            prefix.try_into().map_err(|_| "a frame prefix is cut")?,
        ))
        .map_err(|_| "a frame length is out of range")?;
        let total = body.checked_add(8).ok_or("a frame length overflows")?;
        frames.push(rest.get(..total).ok_or("a frame runs past the stream")?);
        rest = rest.get(total..).ok_or("a frame runs past the stream")?;
    }
    Ok(frames)
}

fn verifier(params: &AttemptParams) -> Result<VerifierVm, String> {
    let host = standard_host()?;
    let deadline = std::time::Instant::now()
        .checked_add(std::time::Duration::from_secs(10))
        .ok_or("the test deadline overflows")?;
    VerifierVm::new(&host, params, deadline).map_err(|err| err.to_string())
}

/// Steps every frame of `frames`, and returns the verdict of each in order, stopping at the first refusal.
fn run(vm: &mut VerifierVm, frames: &[&[u8]]) -> Vec<Verdict> {
    let mut verdicts = Vec::new();
    for frame in frames {
        let verdict = vm.step(frame);
        verdicts.push(verdict);
        if verdict != Verdict::Accepted {
            break;
        }
    }
    verdicts
}

#[test]
fn wall_1_the_canonical_gray8_stream_is_accepted_frame_by_frame() -> TestResult {
    let bytes = stream(vec![])?;
    let frames = frames_of(&bytes)?;
    let mut vm = verifier(&gray_params(&[])?)?;
    for (index, frame) in frames.iter().enumerate() {
        if vm.step(frame) != Verdict::Accepted {
            return Err(format!("the canonical frame {index} was refused"));
        }
    }
    if vm.end() != Verdict::Accepted {
        return Err("the complete canonical stream did not end accepted".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_a_frame_out_of_order_is_refused() -> TestResult {
    let bytes = stream(vec![])?;
    let frames = frames_of(&bytes)?;
    // Begin, then FrameStart without the ImageHeader that must come first.
    let mut vm = verifier(&gray_params(&[])?)?;
    let begin = frames.first().ok_or("the stream has no Begin")?;
    let frame_start = frames.get(2).ok_or("the stream has no FrameStart")?;
    if run(&mut vm, &[begin, frame_start]) != [Verdict::Accepted, Verdict::Refused] {
        return Err("a FrameStart out of order was not refused".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_a_frame_after_end_is_refused() -> TestResult {
    let bytes = stream(vec![])?;
    let frames = frames_of(&bytes)?;
    let mut vm = verifier(&gray_params(&[])?)?;
    if run(&mut vm, &frames).last() != Some(&Verdict::Accepted) {
        return Err("the canonical stream was not accepted".to_owned());
    }
    let begin = frames.first().ok_or("the stream has no Begin")?;
    if vm.step(begin) != Verdict::Refused {
        return Err("a frame after End was not refused".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_a_stream_that_ends_before_end_is_refused() -> TestResult {
    let bytes = stream(vec![])?;
    let frames = frames_of(&bytes)?;
    let mut vm = verifier(&gray_params(&[])?)?;
    let without_end = frames
        .get(..frames.len().saturating_sub(1))
        .ok_or("no frames")?;
    if run(&mut vm, without_end).last() != Some(&Verdict::Accepted) {
        return Err("the frames before End were not accepted".to_owned());
    }
    if vm.end() != Verdict::Refused {
        return Err("a stream without End was accepted at its end".to_owned());
    }
    Ok(())
}

#[test]
fn img_6_a_broken_frame_is_refused_without_a_trap() -> TestResult {
    let bytes = stream(vec![])?;
    let frames = frames_of(&bytes)?;
    let mut vm = verifier(&gray_params(&[])?)?;
    let begin = frames.first().ok_or("the stream has no Begin")?;
    // Begin with a wrong magic: the same length, a broken first byte.
    let mut broken = begin.to_vec();
    if let Some(byte) = broken.get_mut(8) {
        *byte = b'X';
    }
    if vm.step(&broken) != Verdict::Refused {
        return Err("a broken Begin was not refused".to_owned());
    }
    // The instance is still usable for a canonical frame after the refusal: the state did not move.
    if vm.step(begin) != Verdict::Accepted {
        return Err("a refused frame changed the state".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_a_metadata_field_outside_the_mask_is_refused() -> TestResult {
    let exposure = MetaEntry::new(MetaField::Iso, MetaValue::Count(100))
        .map_err(|err| format!("the ISO entry is not canonical: {err:?}"))?;
    let gps = MetaEntry::new(MetaField::GpsAltitudeMm, MetaValue::Altitude(10))
        .map_err(|err| format!("the altitude entry is not canonical: {err:?}"))?;
    let params = gray_params(&[MetaGroup::Exposure])?;

    let inside = stream(vec![exposure.clone()])?;
    let mut vm = verifier(&params)?;
    if run(&mut vm, &frames_of(&inside)?).last() != Some(&Verdict::Accepted) {
        return Err("a field inside the mask was refused".to_owned());
    }

    let outside = stream(vec![gps])?;
    let mut vm = verifier(&params)?;
    if run(&mut vm, &frames_of(&outside)?).last() != Some(&Verdict::Refused) {
        return Err("a field outside the mask was not refused".to_owned());
    }
    Ok(())
}
