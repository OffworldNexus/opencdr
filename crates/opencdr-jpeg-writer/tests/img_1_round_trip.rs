//! IMG-1 and trust-gate C4 (the independent decode): every JPEG the writer makes, gray and RGB, at odd and even sizes on each
//! axis (1×1, 1×N, N×1, the MCU boundaries 8/9 and 16/17, a wide 4096×2 page), is read by Pillow (libjpeg-turbo) to the exact
//! size and mode, with a PSNR floor against the source and the edge lines (last column, last row, corner) checked.

mod common;

use common::*;

/// The sizes the round trip covers: every odd and even edge around the 8 and 16 pixel MCU boundaries, and a wide page.
const SIZES: [(u32, u32); 11] = [
    (1, 1),
    (1, 17),
    (17, 1),
    (8, 9),
    (9, 8),
    (16, 16),
    (17, 17),
    (16, 17),
    (17, 16),
    (33, 7),
    (4096, 2),
];

#[test]
fn img_1_jpeg_round_trip_gray_and_rgb_at_odd_and_even_sizes() -> TestResult {
    let mut cases = Vec::new();
    for layout in [Layout::Gray8, Layout::Rgb8] {
        for (width, height) in SIZES {
            let samples = gradient(layout, width, height);
            let stream = ir_gen::stream(&document_of(layout, width, height, samples.clone()))?;
            let jpeg =
                encode_stream(&stream, 75, EncoderOptions::new(false, false)).map_err(|error| {
                    format!("{layout:?} {width}x{height}: status {}", error.status())
                })?;
            cases.push(case_of(jpeg, samples, layout, width, height, 24.0));
        }
    }
    jpeg_oracle::check("img_1_round_trip", &cases)
}

#[test]
fn img_1_jpeg_noise_decodes_at_the_exact_size_and_mode() -> TestResult {
    // Noise has no PSNR meaning, so the floor is zero: the check is the size, the mode and the decode itself.
    let mut rng = ir_gen::Rng::new(0x51AB);
    let mut cases = Vec::new();
    for layout in [Layout::Gray8, Layout::Rgb8] {
        for (width, height) in [(5_u32, 3_u32), (16, 9), (31, 33), (64, 64)] {
            let samples = ir_gen::samples(&mut rng, width, height, layout)?;
            let stream = ir_gen::stream(&document_of(layout, width, height, samples.clone()))?;
            let jpeg = encode_stream(&stream, 60, EncoderOptions::new(false, false))
                .map_err(|error| format!("status {}", error.status()))?;
            let mut case = case_of(jpeg, samples, layout, width, height, 0.0);
            case.edge_limit = 255.0;
            cases.push(case);
        }
    }
    jpeg_oracle::check("img_1_noise", &cases)
}
