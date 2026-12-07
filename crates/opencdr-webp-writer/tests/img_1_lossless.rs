//! IMG-1 (a clean image out is well-formed and matches its pixels), lossless: every size the trust gate names, odd and
//! even on each axis, RGB8 and RGBA8, encoded losslessly and decoded by two independent readers (`image-webp` in the test
//! and libwebp through Pillow in the batch oracle) to exactly the samples the verified IR held.

mod common;

use common::{
    Case, Layout, TestResult, channels_of, encode_document, ensure, ir_gen, oracle_check,
    still_doc, webp,
};

/// The sizes of the trust gate: odd and even on each axis, the one-pixel corners, and the lossless 16,384-pixel side.
const SIZES: [(u32, u32); 11] = [
    (1, 1),
    (1, 2),
    (2, 1),
    (3, 5),
    (17, 17),
    (16, 17),
    (17, 16),
    (33, 17),
    (31, 31),
    (16_384, 1),
    (1, 16_384),
];

#[test]
fn img_1_lossless_round_trips_every_size_exactly_in_rgb_and_rgba() -> TestResult {
    let mut cases = Vec::new();
    let mut seed = 100_u64;
    for layout in [Layout::Rgb8, Layout::Rgba8] {
        for (width, height) in SIZES {
            seed += 1;
            let mut rng = ir_gen::Rng::new(seed);
            let samples = ir_gen::samples(&mut rng, width, height, layout)?;
            let document = still_doc(layout, width, height, samples.clone());
            let webp = encode_document(&document, 0, true)?;
            let decoded = webp::decode(&webp)?;
            ensure(
                (decoded.width, decoded.height) == (width, height),
                format!(
                    "{layout:?} {width}x{height}: decoded {}x{}",
                    decoded.width, decoded.height
                ),
            )?;
            ensure(
                decoded.channels == channels_of(layout) && decoded.samples == samples,
                format!("{layout:?} {width}x{height}: the lossless decode differs from the IR"),
            )?;
            cases.push(Case::Exact {
                webp,
                width,
                height,
                channels: channels_of(layout),
                samples,
            });
        }
    }
    oracle_check("img_1_lossless", &cases)
}
