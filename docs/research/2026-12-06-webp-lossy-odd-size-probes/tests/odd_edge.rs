//! Edge-pixel test: at odd and even sizes, in each axis, the last column, the last row and the corner
//! must be as close to the source as the interior is (a PSNR floor cannot see one wrong row). The
//! decoder is image-webp's. Pillow/libwebp is the second decoder (libwebp_edge.py).
use webp_lossy_odd_size_probes::{decode, edge_report, encode, Pattern};

const SIZES: [(usize, usize); 10] = [
    (16, 16),
    (17, 17),
    (16, 17),
    (17, 16),
    (1, 2),
    (2, 1),
    (1, 1),
    (3, 5),
    (33, 17),
    (31, 31),
];

/// A green edge from a zeroed row or column is off by 100 or more on at least one channel
/// (image-webp lossy: red decodes as [0, 79, 0]). Lossy error on these inputs at q75 stays far below.
const EDGE_LIMIT: u32 = 40;
/// Relative bound for the edge of one image: max(its interior error, EDGE_FLOOR) + EDGE_MARGIN. Measured edge errors
/// are at most 9 against interiors up to 12; a zeroed edge is 100 or more.
const EDGE_FLOOR: u32 = 4;
const EDGE_MARGIN: u32 = 8;

#[test]
fn every_edge_pixel_is_close_to_the_source_at_odd_and_even_sizes() {
    for p in Pattern::ALL {
        for rgba in [false, true] {
            if p.has_alpha() && !rgba {
                continue;
            }
            for (w, h) in SIZES {
                let out = encode(p, w, h, rgba, 75.0).unwrap();
                let (dw, dh, ch, buf) = decode(&out).unwrap();
                assert_eq!((dw, dh), (w, h), "{} {w}x{h}: decoded size", p.name());
                // An RGBA source whose alpha is all 255 is written without an ALPH chunk and decodes as RGB.
                assert!(ch == 3 || (ch == 4 && rgba), "channels {ch} at {w}x{h}");
                let r = edge_report(p, dw, dh, ch, &buf);
                let what = format!(
                    "{} {} {w}x{h}: {r:?}",
                    p.name(),
                    if rgba { "rgba" } else { "rgb" }
                );
                // An edge may be a little worse than the same image's interior (corner blocks see less context),
                // never by a lot: bound it by the interior error plus a margin. The interior is bounded absolutely.
                let edge_bound = r.max_err_interior.max(EDGE_FLOOR) + EDGE_MARGIN;
                assert!(r.max_err_last_col <= edge_bound, "last column {what}");
                assert!(r.max_err_last_row <= edge_bound, "last row {what}");
                assert!(r.max_err_corner <= edge_bound, "corner {what}");
                assert!(r.max_err_interior <= EDGE_LIMIT, "interior {what}");
            }
        }
    }
}

/// The test has teeth: a buffer whose last row and column are zeroed (the image-webp defect) must fail the same check.
#[test]
fn a_zeroed_last_row_and_column_would_be_caught() {
    let (w, h) = (17, 17);
    let p = Pattern::Red;
    let out = encode(p, w, h, false, 75.0).unwrap();
    let (dw, dh, ch, mut buf) = decode(&out).unwrap();
    for y in 0..dh {
        for x in 0..dw {
            if x == dw - 1 || y == dh - 1 {
                buf[(y * dw + x) * ch..][..ch].fill(0);
            }
        }
    }
    let r = edge_report(p, dw, dh, ch, &buf);
    assert!(
        r.max_err_last_col > EDGE_LIMIT
            && r.max_err_last_row > EDGE_LIMIT
            && r.max_err_corner > EDGE_LIMIT,
        "{r:?}"
    );
}

/// The same check against the real defect: image-webp 0.2.5's lossy encoder (D5 in the upstream note)
/// leaves the last row and column zero at odd sizes, and this oracle reports it.
#[test]
fn the_check_catches_image_webp_lossy_at_odd_sizes_and_not_at_even_ones() {
    use image_webp::{ColorType, EncoderParams, WebPEncoder};
    let report = |w: usize, h: usize| {
        let data = Pattern::Red.bytes(w, h, false);
        let mut params = EncoderParams::default();
        params.use_lossy = true;
        params.lossy_quality = 75;
        let mut out = Vec::new();
        let mut enc = WebPEncoder::new(std::io::Cursor::new(&mut out));
        enc.set_params(params);
        enc.encode(&data, w as u32, h as u32, ColorType::Rgb8).unwrap();
        let (dw, dh, ch, buf) = decode(&out).unwrap();
        edge_report(Pattern::Red, dw, dh, ch, &buf)
    };
    let even = report(16, 16);
    assert!(even.max_err_last_col <= EDGE_LIMIT && even.max_err_last_row <= EDGE_LIMIT);
    for (w, h) in [(17, 17), (16, 17), (17, 16)] {
        let r = report(w, h);
        assert!(
            r.max_err_last_col > EDGE_LIMIT || r.max_err_last_row > EDGE_LIMIT,
            "{w}x{h}: {r:?}"
        );
    }
}

/// image-webp's lossless encoder has no YUV step: odd sizes must round-trip exactly (RGB and RGBA).
#[test]
fn image_webp_lossless_is_exact_at_odd_and_even_sizes() {
    use image_webp::{ColorType, WebPEncoder};
    for (w, h) in [(16, 16), (17, 17), (16, 17), (17, 16), (1, 2), (2, 1), (1, 1), (3, 5), (33, 17)] {
        for (rgba, color) in [(false, ColorType::Rgb8), (true, ColorType::Rgba8)] {
            let data = Pattern::GradientAlpha.bytes(w, h, rgba);
            let mut out = Vec::new();
            WebPEncoder::new(std::io::Cursor::new(&mut out))
                .encode(&data, w as u32, h as u32, color)
                .unwrap();
            let (dw, dh, ch, buf) = decode(&out).unwrap();
            assert_eq!((dw, dh), (w, h));
            assert_eq!(ch, if rgba { 4 } else { 3 });
            assert_eq!(buf, data, "lossless {w}x{h} rgba={rgba}");
        }
    }
}
