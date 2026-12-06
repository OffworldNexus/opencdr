//! The PNG decoder (design §4.3, §4.5, ADR-0002 decisions 3, 4 and 5, ADR-0001 decision 3): one PNG in, one verified IR
//! stream out, decoded at the target size, upright, with its permitted metadata. This module is the pure decoder:
//! [`decode()`] takes the two host calls as closures, so the same code runs natively under test and inside the wasm
//! module (the `entry` module, the only place with the export).
//!
//! The order is fixed. The pre-scan reads the chunk list by position, before any IR: malformed structure is status `1`,
//! the colour description is `12`, an APNG is `5` (or `2` in this slice when the policy permits animation). The `eXIf`
//! block is then read once, which settles the orientation (IMG-3) and, under a keeping mode, the metadata (IMG-4). The
//! size caps decide `3`, `4` or the fitted upright output, and `8` is alpha the policy cannot carry. Only then does the
//! decoder write the IR: `Begin`, the page header (with the metadata count), the metadata frames, the frame start, the
//! bands of samples and `End`. The header's size is the fitted, upright one, so no band is sized from a count the file
//! declares.
//!
//! What this slice does not do, and says so in its report: APNG composition (status `2`) and every colour conversion
//! (the target is sRGB and the source must be sRGB already).

#![forbid(unsafe_code)]

mod bands;
mod colour;
mod error;
mod exif;
mod input;
mod plan;
mod prescan;
mod request;
mod rows;
mod source;
mod upright;

use core::cell::Cell;

use opencdr_core::report::{Gamut, Mapping, Report};
use opencdr_core::{Orientation, PageCaps};
use opencdr_ir::{ColorSpace, Frame, Geometry, ImageHeader};
use opencdr_pixels::resample::MAX_AREA;

pub use error::DecodeError;
pub use request::Request;

use bands::Bands;
use input::Input;
use plan::{Shape, check_row};
use rows::Pipeline;
use upright::{Upright, mirror_row};

/// Decodes the PNG `read` serves into one verified IR stream written through `write`, and returns the success report.
///
/// `read` is the `read` import (`offset`, buffer), `write` the `write` import (one frame per call). The report
/// describes what the decoder did; the caller encodes it as the success status word.
///
/// # Errors
///
/// The [`DecodeError`] of the first refusal, in the order of the pre-scan and the plan (see the module docs). A
/// refusal after the first frame leaves a partial stream, which the host discards with the status.
pub fn decode<R, W>(request: &Request, read: R, write: W) -> Result<Report, DecodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    W: FnMut(&[u8]) -> i64,
{
    let refused = Cell::new(false);
    let mut input = Input::new(read, request.input_len, &refused);
    let scan = prescan::scan(&mut input)?;
    let source_colour = colour::accept(&scan.carriers)?;
    if request.options.color_space() != ColorSpace::Srgb {
        return Err(DecodeError::Internal);
    }
    if scan.animated {
        return Err(if request.options.flags().animation() {
            DecodeError::Unsupported
        } else {
            DecodeError::Animated
        });
    }
    let exif = exif::read(
        &mut input,
        scan.exif,
        request.options.flags().metadata(),
        request.options.meta_fields(),
    )?;
    let caps = PageCaps {
        max_width: request.max_width,
        max_height: request.max_height,
        max_pixels: request.max_pixels,
    };
    let plan = plan::plan(
        &scan,
        &request.options,
        caps,
        source_colour,
        exif.orientation,
    )?;
    let area = u64::from(scan.width).checked_mul(u64::from(scan.height));
    if area.is_none_or(|area| area > MAX_AREA) {
        return Err(DecodeError::Unsupported);
    }
    let source_shape = Shape::of_source(&scan);
    check_row(
        scan.width,
        source_shape.samples(),
        usize::from(source_shape.depth / 8),
    )?;
    let geometry = Geometry::new(plan.out_width, plan.out_height, plan.target)
        .map_err(|_| DecodeError::Internal)?;
    let pixel_bytes =
        usize::try_from(plan.target.bytes_per_pixel()).map_err(|_| DecodeError::Internal)?;

    let mut reader =
        source::open(&mut input).map_err(|error| source::map_error(&error, &refused))?;
    let (colour, depth) = reader.output_color_type();
    let info = reader.info();
    if source::shape_of(colour, depth) != Some(source_shape)
        || info.width != scan.width
        || info.height != scan.height
    {
        return Err(DecodeError::Internal);
    }

    let meta_count = u32::try_from(exif.entries.len()).map_err(|_| DecodeError::Internal)?;
    let mut bands = Bands::new(write, geometry)?;
    bands.frame(&Frame::Begin)?;
    bands.frame(&Frame::Header(ImageHeader {
        width: plan.out_width,
        height: plan.out_height,
        layout: plan.target,
        color_space: ColorSpace::Srgb,
        frame_count: 1,
        loop_count: 0,
        meta_count,
        page_count: 1,
    }))?;
    for entry in &exif.entries {
        bands.frame(&Frame::Meta(entry.clone()))?;
    }
    bands.frame(&Frame::FrameStart { delay_ms: 0 })?;

    let mut pipeline = Pipeline::new(
        source_shape,
        &plan,
        (scan.width, scan.height),
        request.options.background_rgb(),
    )?;
    match plan.orientation {
        orientation if orientation.needs_fitted_page() => {
            let mut upright = Upright::new(
                (plan.out_width, plan.out_height),
                plan.stored_out,
                orientation,
                pixel_bytes,
            )?;
            source::stream(&mut reader, &scan, &refused, |row| {
                pipeline.push_source_row(row, &mut |out: &[u8]| upright.place(out))
            })?;
            pipeline.finish()?;
            for row in upright.rows()? {
                bands.push(row)?;
            }
        }
        Orientation::MirrorHorizontal => {
            let row_bytes = usize::try_from(plan.stored_out.0)
                .ok()
                .and_then(|w| w.checked_mul(pixel_bytes))
                .ok_or(DecodeError::Internal)?;
            let mut mirrored = Vec::new();
            mirrored
                .try_reserve_exact(row_bytes)
                .map_err(|_| DecodeError::Internal)?;
            source::stream(&mut reader, &scan, &refused, |row| {
                pipeline.push_source_row(row, &mut |out: &[u8]| {
                    mirror_row(out, pixel_bytes, &mut mirrored)?;
                    bands.push(&mirrored)
                })
            })?;
            pipeline.finish()?;
        }
        _ => {
            source::stream(&mut reader, &scan, &refused, |row| {
                pipeline.push_source_row(row, &mut |out: &[u8]| bands.push(out))
            })?;
            pipeline.finish()?;
        }
    }
    bands.finish()?;
    bands.frame(&Frame::End)?;

    Ok(Report {
        background_applied: plan.composite,
        source: plan.source_colour,
        mapping: Mapping::None,
        gamut: Gamut::None,
        fitted: plan.fitted,
        dropped: exif.dropped,
    })
}
