//! RES-3 (file size): `natural_file_bytes` is the size of the stored PNG the testkit writes, at several sizes, layouts and
//! interlacings. Stored blocks do not compress, so a stored file's size is the picture's size whatever its samples; the
//! samples here are still incompressible, so the file is the largest one the picture can take. The model's figure is
//! checked against the real writer's bytes, never against a copy of the model's own arithmetic.

use opencdr_ir::Layout;
use opencdr_policy::resource::natural_file_bytes;
use opencdr_testkit::pngs;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The sizes checked: one pixel, an odd size that leaves Adam7 passes short, a square, and a size over one stored block.
const SIZES: [(u32, u32); 4] = [(1, 1), (7, 5), (64, 64), (300, 200)];

/// The layouts checked, with the PNG colour type and bit depth the testkit writes them as.
const LAYOUTS: [(Layout, u8, u8); 3] = [
    (Layout::Gray8, 0, 8),
    (Layout::Rgb8, 2, 8),
    (Layout::Rgba16, 6, 16),
];

/// Incompressible samples: a xorshift stream from a fixed seed, so every run writes the same bytes.
fn noise(len: usize) -> Vec<u8> {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u8::try_from((state >> 24) & 0xFF).unwrap_or(0)
        })
        .collect()
}

#[test]
fn res_3_file_size_is_the_size_of_the_stored_file_the_testkit_writes() -> TestResult {
    for (width, height) in SIZES {
        for (layout, colour, depth) in LAYOUTS {
            let count = u64::from(width) * u64::from(height) * layout.bytes_per_pixel();
            let samples = noise(usize::try_from(count)?);
            for interlaced in [false, true] {
                let file = pngs::build((width, height), (colour, depth), interlaced, &samples, &[]);
                let predicted = natural_file_bytes(layout, width, height, interlaced)
                    .map_err(|error| format!("{width}x{height} {layout:?}: {error:?}"))?;
                let actual = u64::try_from(file.len())?;
                assert_eq!(
                    predicted, actual,
                    "{width}x{height} {layout:?} interlaced {interlaced}: the model's size is the writer's"
                );
            }
        }
    }
    Ok(())
}
