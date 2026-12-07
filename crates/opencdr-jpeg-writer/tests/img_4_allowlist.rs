//! IMG-4 and trust-gate C12 and C14: every output holds only the markers the allow-list names (SOI, the JFIF APP0, DQT, SOF0,
//! DHT, SOS, EOI), is baseline (no SOF2, no DRI, no APP14, no comment, no other APPn), and samples RGB at 4:2:0 and gray at
//! one component. The checks read the bytes the file holds, through the testkit's marker walker, not through the writer.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the test reads offsets it has just found inside the file it checks"
)]

mod common;

use common::*;

/// The frame header's component count and the sampling byte of component 1 (`h << 4 | v`), read from the SOF0 segment.
fn frame_sampling(bytes: &[u8]) -> Result<(u8, u8), String> {
    let markers = jpeg::markers(bytes)?;
    let sof = markers
        .iter()
        .find(|marker| marker.code == 0xC0)
        .ok_or("no baseline frame header (SOF0)")?;
    let components = bytes
        .get(sof.at + 9)
        .copied()
        .ok_or("the frame header is cut off")?;
    let sampling = bytes
        .get(sof.at + 11)
        .copied()
        .ok_or("the first component is cut off")?;
    Ok((components, sampling))
}

#[test]
fn img_4_every_output_holds_only_the_allowed_markers_at_each_quality() -> TestResult {
    for layout in [Layout::Gray8, Layout::Rgb8] {
        for quality in [1, 50, 75, 89, 90, 100] {
            for (width, height) in [(1_u32, 1_u32), (17, 9), (40, 33)] {
                let samples = gradient(layout, width, height);
                let stream = ir_gen::stream(&document_of(layout, width, height, samples))?;
                let jpeg = encode_stream(&stream, quality, EncoderOptions::new(false, false))
                    .map_err(|error| format!("status {}", error.status()))?;
                jpeg::check_allow_list(&jpeg).map_err(|message| {
                    format!("{layout:?} {width}x{height} at quality {quality}: {message}")
                })?;
            }
        }
    }
    Ok(())
}

#[test]
fn img_4_rgb_is_baseline_4_2_0_and_gray_has_one_component() -> TestResult {
    for (layout, components, sampling) in [(Layout::Rgb8, 3_u8, 0x22_u8), (Layout::Gray8, 1, 0x11)]
    {
        // Quality 95 is the crate's 4:4:4 default: the test pins that the writer forces 4:2:0 over it.
        let samples = gradient(layout, 24, 20);
        let stream = ir_gen::stream(&document_of(layout, 24, 20, samples))?;
        let jpeg = encode_stream(&stream, 95, EncoderOptions::new(false, false))
            .map_err(|error| format!("status {}", error.status()))?;
        let (found_components, found_sampling) = frame_sampling(&jpeg)?;
        if found_components != components || found_sampling != sampling {
            return Err(format!(
                "{layout:?}: {found_components} components at sampling {found_sampling:#04x}, expected {components} at {sampling:#04x}"
            ));
        }
    }
    Ok(())
}

/// An SOI, a JFIF `APP0`, then `tail`: the smallest file the walker reads past its header.
fn jfif_then(tail: &[u8]) -> Vec<u8> {
    let mut file = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    file.extend_from_slice(b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00");
    file.extend_from_slice(tail);
    file
}

#[test]
fn img_4_a_progressive_frame_or_a_restart_interval_is_refused_by_name() -> TestResult {
    // The allow-list is only as good as its walker: a progressive frame (SOF2) and a restart interval (DRI) must be refused.
    let progressive = jfif_then(&[0xFF, 0xC2, 0x00, 0x02, 0xFF, 0xD9]);
    match jpeg::check_allow_list(&progressive) {
        Err(message) if message.contains("FF C2") => {}
        other => return Err(format!("a progressive frame was not refused: {other:?}")),
    }
    let restart = jfif_then(&[0xFF, 0xDD, 0x00, 0x04, 0x00, 0x10, 0xFF, 0xD9]);
    match jpeg::check_allow_list(&restart) {
        Err(message) if message.contains("FF DD") => Ok(()),
        other => Err(format!("a restart interval was not refused: {other:?}")),
    }
}
