//! RES-3, IMG-2, IMG-6, IMG-9 and IMG-5 through the real decoder, verifier and encoder, each a real PNG file:
//! a zlib bomb that must end typed within a bounded time and leave the host serving the next file; an interlaced frame
//! that is the documented whole-frame exception, refused under a small memory cap and written under a large one; a
//! 16-bit round trip; an oversize page refused or fitted; an APNG and an unsupported colour description refused before
//! any pixel, with the colour refusal skipping a later alternative.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the fixtures are the test's own pictures, sized by the test"
)]

mod common;

use std::time::{Duration, Instant};

use common::png::{gray_png, png_host};
use common::{TestResult, builder};
use opencdr_policy::{Alternatives, BitDepth, Channels, Code, Kind, Oversize};
use opencdr_testkit::pngs;

/// A policy for files of tens of megabytes: the input, IR and output caps lifted, so the decoder's own limits decide.
fn large(channels: Channels) -> opencdr_policy::PolicyBuilder {
    builder(Kind::Image)
        .channels(channels)
        .max_input_bytes(1 << 30)
        .max_ir_bytes(1 << 30)
        .max_output_bytes(1 << 30)
}

/// A 16384 × 16384 one-bit gray PNG of zeros: about 32 MiB of samples in roughly 40 KiB of file.
fn zlib_bomb() -> Result<Vec<u8>, String> {
    let (width, height) = (16_384_u32, 16_384_u32);
    let mut out = Vec::new();
    let mut encoder = opencdr_testkit::png::Encoder::new(&mut out, width, height);
    encoder.set_color(opencdr_testkit::png::ColorType::Grayscale);
    encoder.set_depth(opencdr_testkit::png::BitDepth::One);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    let zeros = vec![0_u8; (width / 8) as usize * height as usize];
    writer.write_image_data(&zeros).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

#[test]
fn res_3_a_zlib_bomb_ends_typed_within_the_time_bound_and_the_host_serves_the_next_file()
-> TestResult {
    let host = png_host()?;
    let bomb = zlib_bomb()?;
    if bomb.len() > 200_000 {
        return Err(format!(
            "the bomb is {} bytes, not a small file",
            bomb.len()
        ));
    }
    let policy = builder(Kind::Image)
        .max_fuel(50_000_000)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let start = Instant::now();
    let outcome = host.disarm(&bomb, &policy);
    let elapsed = start.elapsed();
    match outcome {
        Ok(_) => return Err("the bomb was disarmed".to_owned()),
        Err(rejected) => match (rejected.code(), rejected.key()) {
            (Code::FuelExceeded, Some("max_fuel")) | (Code::MemoryExceeded, Some("max_memory")) => {
            }
            (code, key) => return Err(format!("the bomb is {code:?} naming {key:?}")),
        },
    }
    if elapsed > Duration::from_secs(10) {
        return Err(format!("the bomb took {elapsed:?}, over the 10 s bound"));
    }
    let samples = vec![9_u8; 37 * 23];
    let next = gray_png(37, 23, &samples)?;
    host.disarm(
        &next,
        &builder(Kind::Image).build().map_err(|e| format!("{e:?}"))?,
    )
    .map_err(|rejected| format!("the next file is refused: {rejected:?}"))?;
    Ok(())
}

/// An RGBA picture of `width × height` pixels, deterministic.
fn rgba(width: usize, height: usize) -> Vec<u8> {
    (0..width * height * 4)
        .map(|i| u8::try_from((i * 13 + i / 5) % 256).unwrap_or(0))
        .collect()
}

#[test]
fn res_3_an_interlaced_frame_is_refused_under_a_small_memory_cap_and_written_under_a_large_one()
-> TestResult {
    // Adam7 holds the whole frame: 2048 × 2048 × 4 bytes is 16 MiB, so an 8 MiB cap is refused by the host's limiter.
    // The reader's frame buffer is reserved fallibly: its refusal is a trap the host's limiter recorded, and the
    // `max_memory` key below can only come from that record, never from the guest's own status word (RES-3).
    let host = png_host()?;
    let pixels = rgba(2048, 2048);
    let png = pngs::build((2048, 2048), (6, 8), true, &pixels, &[]);
    let small = large(Channels::Rgba)
        .max_memory(8 << 20)
        .max_fuel(1 << 40)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    match host.disarm(&png, &small) {
        Err(rejected)
            if rejected.code() == Code::MemoryExceeded && rejected.key() == Some("max_memory") => {}
        Err(rejected) => return Err(format!("the small cap gives {:?}", rejected.code())),
        Ok(_) => return Err("an 8 MiB cap wrote a 16 MiB frame".to_owned()),
    }
    let large_policy = large(Channels::Rgba)
        .max_memory(64 << 20)
        .max_fuel(1 << 40)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let disarmed = host
        .disarm(&png, &large_policy)
        .map_err(|rejected| format!("the large cap refuses: {rejected:?}"))?;
    let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
    if (decoded.width, decoded.height) != (2048, 2048) {
        return Err(format!(
            "the output is {}x{}",
            decoded.width, decoded.height
        ));
    }
    if decoded.frames.first().map(|f| f.pixels.clone()) != Some(pixels) {
        return Err("the interlaced round trip differs from the source".to_owned());
    }
    Ok(())
}

#[test]
fn img_9_a_sixteen_bit_rgba_png_round_trips_at_sixteen_bits() -> TestResult {
    let host = png_host()?;
    let (width, height) = (37_u32, 23_u32);
    let samples: Vec<u16> = (0..width * height * 4)
        .map(|i| u16::try_from((i * 977 + 13) % 65_536).unwrap_or(0))
        .collect();
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_be_bytes()).collect();
    let mut png = Vec::new();
    {
        let mut encoder = opencdr_testkit::png::Encoder::new(&mut png, width, height);
        encoder.set_color(opencdr_testkit::png::ColorType::Rgba);
        encoder.set_depth(opencdr_testkit::png::BitDepth::Sixteen);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
    }
    let policy = large(Channels::Rgba)
        .bit_depth(BitDepth::Sixteen)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let disarmed = host
        .disarm(&png, &policy)
        .map_err(|rejected| format!("refused: {rejected:?}"))?;
    let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
    if decoded.bit_depth != opencdr_testkit::png::BitDepth::Sixteen {
        return Err(format!(
            "the output is {:?}, not sixteen bits",
            decoded.bit_depth
        ));
    }
    if decoded.frames.first().map(|f| f.pixels.clone()) != Some(bytes) {
        return Err("the sixteen-bit round trip differs from the source".to_owned());
    }
    Ok(())
}

#[test]
fn img_2_an_oversize_page_is_refused_under_reject_and_fitted_otherwise() -> TestResult {
    let host = png_host()?;
    let samples = vec![7_u8; 300 * 200];
    let png = gray_png(300, 200, &samples)?;
    let reject = builder(Kind::Image)
        .max_dimensions(100, 100)
        .oversize(Oversize::Reject)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    match host.disarm(&png, &reject) {
        Err(rejected)
            if rejected.code() == Code::DimensionsExceeded
                && rejected.key() == Some("max_dimensions") => {}
        other => return Err(format!("reject gives {:?}", other.err().map(|r| r.code()))),
    }
    let pixel_reject = builder(Kind::Image)
        .max_pixels(1000)
        .oversize(Oversize::Reject)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    match host.disarm(&png, &pixel_reject) {
        Err(rejected)
            if rejected.code() == Code::PixelsExceeded && rejected.key() == Some("max_pixels") => {}
        other => {
            return Err(format!(
                "the pixel cap gives {:?}",
                other.err().map(|r| r.code())
            ));
        }
    }
    let fit = builder(Kind::Image)
        .max_dimensions(100, 100)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let disarmed = host
        .disarm(&png, &fit)
        .map_err(|rejected| format!("the fit is refused: {rejected:?}"))?;
    let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
    if !disarmed.fitted || (decoded.width, decoded.height) != (100, 67) {
        return Err(format!(
            "the fit is {}x{} fitted {}",
            decoded.width, decoded.height, disarmed.fitted
        ));
    }
    Ok(())
}

#[test]
fn img_5_an_apng_and_an_unsupported_colour_are_refused_before_any_pixel() -> TestResult {
    let host = png_host()?;
    let pixels = vec![3_u8; 8 * 8];
    let actl = pngs::chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]);
    let apng = pngs::build((8, 8), (0, 8), false, &pixels, &[actl]);
    let image = builder(Kind::Image)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    match host.disarm(&apng, &image) {
        Err(rejected)
            if rejected.code() == Code::AnimationNotAllowed && rejected.key() == Some("kind") => {}
        other => return Err(format!("an APNG gives {:?}", other.err().map(|r| r.code()))),
    }

    let icc = pngs::chunk(b"iCCP", b"profile\0\0x\x9c\x03\x00\x00\x00\x00\x01");
    let profiled = pngs::build((8, 8), (0, 8), false, &pixels, &[icc]);
    match host.disarm(&profiled, &image) {
        Err(rejected) if rejected.code() == Code::UnsupportedColor => {}
        other => {
            return Err(format!(
                "an iCCP profile gives {:?}",
                other.err().map(|r| r.code())
            ));
        }
    }
    // In a list the colour refusal is policy-free, so the later alternative is skipped with the same code.
    let list = Alternatives::new(vec![
        builder(Kind::Image).build().map_err(|e| format!("{e:?}"))?,
        builder(Kind::Image).build().map_err(|e| format!("{e:?}"))?,
    ])
    .map_err(|error| format!("{error:?}"))?;
    let rejected = host
        .disarm(&profiled, &list)
        .err()
        .ok_or("the list disarmed an iCCP profile")?;
    let reasons = rejected.reasons();
    if rejected.code() != Code::NoAlternativeAccepted
        || reasons.len() != 2
        || reasons.get(1).map(|r| r.code()) != Some(Code::UnsupportedColor)
    {
        return Err(format!(
            "the list gives {:?} with {} reasons",
            rejected.code(),
            reasons.len()
        ));
    }
    Ok(())
}
