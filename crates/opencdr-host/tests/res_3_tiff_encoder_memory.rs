//! RES-3 on the real TIFF encoder module (ADR-0003 decision 3, the `encoder_memory` row of the TIFF writer): the module's
//! memory is measured on small sizes and checked against the shape of the model's term, `c_te + k_te × C × W + k_z × C ×
//! P + 8 × ceil(H / band_rows)`: flat in the page count, linear in the pixels of a Deflate page, and not visible in the
//! width at a fixed pixel count. The measurement is the encoder's memory high-water mark after its call, read through
//! `Host::encode_ir` (the real VM, imports and limiter). The fixtures are noise, so the held strips take their full size.
//! No constant is written here: the figures printed are what a measured calibration would be fitted from.
//!
//! Not measured here: `k_z = 0` for uncompressed strips. The module writes Deflate only (the writer's raw path is not
//! reachable from the guest), so the uncompressed claim has no module to measure.

mod common;

use common::TestResult;
use common::encoder_limits;
use common::tiff::{noise_document, tiff_host};
use opencdr_host::Host;
use opencdr_ir::{Document, EncoderOptions, Layout};
use opencdr_policy::Format;
use opencdr_testkit::ir_gen;

/// One wasm page: the granularity a module's memory size moves in.
const WASM_PAGE: u64 = 64 * 1024;

/// The memory the TIFF encoder reaches writing `document`: its high-water mark after a successful run.
fn peak(host: &Host, document: &Document) -> Result<u64, String> {
    let stream = ir_gen::stream(document)?;
    let encoded = host
        .encode_ir(
            Format::Tiff,
            EncoderOptions::new(false, false),
            &stream,
            &encoder_limits(64 << 20, 256 << 20),
        )
        .map_err(|rejected| format!("the encoder run was refused: {rejected:?}"))?;
    Ok(encoded.memory_bytes)
}

#[test]
fn res_3_the_tiff_encoder_memory_is_flat_in_the_page_count() -> TestResult {
    let host = tiff_host()?;
    let two = peak(&host, &noise_document(Layout::Rgb8, 256, 256, 2, 11)?)?;
    let four = peak(&host, &noise_document(Layout::Rgb8, 256, 256, 4, 11)?)?;
    eprintln!("tiff encoder memory by page count: 2 pages {two} B, 4 pages {four} B");
    if two.abs_diff(four) > WASM_PAGE {
        return Err(format!(
            "the memory grows with the page count: {two} B for 2 pages, {four} B for 4"
        ));
    }
    Ok(())
}

#[test]
fn res_3_the_tiff_encoder_memory_is_linear_in_the_pixels_of_a_deflate_page() -> TestResult {
    let host = tiff_host()?;
    // 1000 pixels wide, so the width is fixed and the height alone doubles the pixel count: 0.5, 1, 2 and 4 million.
    let mut points = Vec::new();
    for height in [500_u32, 1000, 2000, 4000] {
        let bytes = peak(&host, &noise_document(Layout::Rgb8, 1000, height, 1, 21)?)?;
        let pixels = u64::from(1000_u32).saturating_mul(u64::from(height));
        eprintln!("tiff encoder memory: 1000 x {height} ({pixels} px) = {bytes} B");
        points.push((pixels, bytes));
    }
    // The growth per pixel between each pair of sizes, in thousandths of a byte. A linear term has one slope.
    let mut slopes = Vec::new();
    for pair in points.windows(2) {
        let [(p1, b1), (p2, b2)] = pair else {
            return Err("the measurement holds two sizes per step".into());
        };
        let grown = b2
            .checked_sub(*b1)
            .ok_or("the memory shrank as the page grew")?;
        let added = p2.checked_sub(*p1).ok_or("the pixels shrank")?;
        let slope = grown
            .saturating_mul(1000)
            .checked_div(added)
            .ok_or("the page did not grow")?;
        slopes.push(slope);
    }
    let (Some(&low), Some(&high)) = (slopes.iter().min(), slopes.iter().max()) else {
        return Err("no slope was measured".into());
    };
    eprintln!("tiff encoder memory slope: {low}..{high} milli-bytes per pixel");
    if low == 0 || high > low.saturating_mul(11) / 10 {
        return Err(format!(
            "the growth per pixel is not one slope: {low}..{high} milli-bytes"
        ));
    }
    Ok(())
}

#[test]
fn res_3_the_tiff_encoder_memory_does_not_show_the_width_at_a_fixed_pixel_count() -> TestResult {
    let host = tiff_host()?;
    let narrow = peak(&host, &noise_document(Layout::Rgb8, 500, 1000, 1, 31)?)?;
    let wide = peak(&host, &noise_document(Layout::Rgb8, 1000, 500, 1, 31)?)?;
    eprintln!("tiff encoder memory at 500 000 px: 500 wide {narrow} B, 1000 wide {wide} B");
    if narrow.abs_diff(wide) > WASM_PAGE {
        return Err(format!(
            "the width shows at a fixed pixel count: {narrow} B for 500 wide, {wide} B for 1000"
        ));
    }
    Ok(())
}
