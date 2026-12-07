//! The minimal accepted streams the design names (gray8, RGBA8, RGBA16), and the 16-bit RGB band twin.

use super::bytes::{Hdr, P, begin, end, frame_start, layout, rows_of};
use super::{Expect, Vector, vector};

/// The minimal streams and their accepted twins.
#[must_use]
pub fn all() -> Vec<Vector> {
    vec![
        vector(
            "minimal_gray8_1x1_accepted",
            P::with_flags(layout(3)),
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "minimal_rgba8_2x1_accepted",
            P::with_flags(layout(2)),
            vec![
                begin(),
                Hdr::still(2, 1, 2).frame(),
                frame_start(0),
                rows_of(8),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "minimal_rgba16_1x2_accepted",
            P {
                max_pixels: 2,
                ..P::with_flags(layout(6))
            },
            vec![
                begin(),
                Hdr::still(1, 2, 6).frame(),
                frame_start(0),
                rows_of(16),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_rgb16_band_of_six_bytes_is_accepted",
            P::with_flags(layout(5)),
            vec![
                begin(),
                Hdr::still(1, 1, 5).frame(),
                frame_start(0),
                rows_of(6),
                end(),
            ],
            Expect::Accept,
        ),
    ]
}
