//! IMG-2 and IMG-8 on the real pipeline: a PNG page one column wider than a lossy WebP can hold is fitted to the WebP box
//! and written (`oversize = fit`), or refused with `dimensions-exceeded` naming that box (`oversize = reject`); lossless WebP
//! holds 16,384 columns whole. The real PNG decoder and the real WebP encoder run, and the output is decoded by the
//! testkit's WebP oracle.

mod common;

use common::png::gray_png;
use common::webp::png_to_webp_host;
use common::{TestResult, builder};
use opencdr_policy::{Channels, Code, Format, Kind, LimitValue, Oversize, Policy};

/// A gray PNG of 16,384 columns and two rows: one column wider than a lossy WebP page, and exactly the lossless limit.
fn wide_png() -> Result<Vec<u8>, String> {
    let samples: Vec<u8> = (0..2 * 16_384_usize)
        .map(|index| u8::try_from(index % 251).unwrap_or(0))
        .collect();
    gray_png(16_384, 2, &samples)
}

/// The WebP policy of an image with `oversize`, lossy or lossless. WebP holds RGB, so the picture is kept as RGB: the
/// testkit's builder pins gray for its PNG tests, and WebP cannot hold gray.
fn webp_policy(oversize: Oversize, lossless: bool) -> Result<Policy, String> {
    builder(Kind::Image)
        .channels(Channels::Rgb)
        .output_format(Format::Webp)
        .lossless(lossless)
        .oversize(oversize)
        .build()
        .map_err(|error| format!("{error:?}"))
}

/// The width and height of a WebP the testkit's oracle decodes.
fn decoded_size(webp: &[u8]) -> Result<(u32, u32), String> {
    let decoded = opencdr_testkit::webp::decode(webp)?;
    Ok((decoded.width, decoded.height))
}

#[test]
fn img_2_a_page_wider_than_lossy_webp_holds_is_fitted_to_the_webp_box_and_written() -> TestResult {
    let host = png_to_webp_host()?;
    let disarmed = host
        .disarm(&wide_png()?, &webp_policy(Oversize::Fit, false)?)
        .map_err(|rejected| rejected.render())?;
    if disarmed.format != Format::Webp || !disarmed.fitted {
        return Err(format!(
            "expected a fitted WebP, got {:?} fitted {}",
            disarmed.format, disarmed.fitted
        ));
    }
    // 16,384 x 2 fitted to the lossy side: 16,383 wide, and the height rounds up, 2 x 16,383 / 16,384 = 1.99988, to 2 rows.
    let size = decoded_size(&disarmed.bytes)?;
    if size != (16_383, 2) {
        return Err(format!(
            "the fitted WebP is {}x{}, not 16383x2",
            size.0, size.1
        ));
    }
    Ok(())
}

#[test]
fn img_8_lossless_webp_keeps_a_page_of_16384_columns_whole() -> TestResult {
    let host = png_to_webp_host()?;
    let disarmed = host
        .disarm(&wide_png()?, &webp_policy(Oversize::Fit, true)?)
        .map_err(|rejected| rejected.render())?;
    if disarmed.fitted {
        return Err(
            "a 16,384-column page is within the lossless side and must not be fitted".to_owned(),
        );
    }
    let size = decoded_size(&disarmed.bytes)?;
    if size != (16_384, 2) {
        return Err(format!(
            "the lossless WebP is {}x{}, not 16384x2",
            size.0, size.1
        ));
    }
    Ok(())
}

#[test]
fn img_2_oversize_reject_refuses_a_page_wider_than_lossy_webp_and_names_the_webp_box() -> TestResult
{
    let host = png_to_webp_host()?;
    let rejected = match host.disarm(&wide_png()?, &webp_policy(Oversize::Reject, false)?) {
        Err(rejected) => rejected,
        Ok(_) => {
            return Err(
                "a page over the lossy WebP side was disarmed under oversize = reject".to_owned(),
            );
        }
    };
    if rejected.code() != Code::DimensionsExceeded {
        return Err(format!(
            "{:?}, expected dimensions-exceeded",
            rejected.code()
        ));
    }
    let named = LimitValue::Dimensions {
        width: 16_383,
        height: 16_383,
    };
    if rejected.limit() != Some(named) {
        return Err(format!(
            "the limit is {:?}, expected {named:?}",
            rejected.limit()
        ));
    }
    Ok(())
}
