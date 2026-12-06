//! IMG-3: a photo stored with any of the eight EXIF orientations comes out upright, with the
//! orientation reset, so no viewer rotates it again. The output dimensions swap for the four
//! quarter-turn orientations, and every stored pixel lands on exactly one upright pixel.

use opencdr_policy::Orientation;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL: [Orientation; 8] = [
    Orientation::Normal,
    Orientation::MirrorHorizontal,
    Orientation::Rotate180,
    Orientation::MirrorVertical,
    Orientation::Transpose,
    Orientation::Rotate90Clockwise,
    Orientation::Transverse,
    Orientation::Rotate270Clockwise,
];

/// A stored picture of 4 by 3 pixels: twelve pixels to place.
const WIDTH: u32 = 4;
const HEIGHT: u32 = 3;
const PIXELS: usize = 12;

#[test]
fn img_3_all_eight_exif_values_read_back_and_swap_only_for_quarter_turns() {
    for (orientation, value) in ALL.into_iter().zip(1_u16..) {
        assert_eq!(Orientation::from_exif(value), orientation);
        assert_eq!(orientation.exif_value(), value);
        assert_eq!(orientation.swaps_axes(), (5..=8).contains(&value));
        let (width, height) = orientation.oriented_size(4, 2);
        let expected = if orientation.swaps_axes() {
            (2, 4)
        } else {
            (4, 2)
        };
        assert_eq!((width, height), expected, "value {value}");
    }
}

#[test]
fn img_3_absent_or_undefined_values_read_as_normal() {
    assert_eq!(Orientation::from_exif(0), Orientation::Normal);
    assert_eq!(Orientation::from_exif(9), Orientation::Normal);
    assert_eq!(Orientation::from_exif(u16::MAX), Orientation::Normal);
}

#[test]
fn img_3_quarter_turn_moves_the_stored_top_left_to_the_top_right() -> TestResult {
    // A 4x2 stored picture turned 90 degrees clockwise is 2x4 upright: the stored top-left
    // corner ends at the upright top-right, and the stored bottom-right at the bottom-left.
    let top_left = Orientation::Rotate90Clockwise
        .map(0, 0, 4, 2)
        .ok_or("top-left is inside the stored picture")?;
    assert_eq!(top_left, (1, 0));
    let bottom_right = Orientation::Rotate90Clockwise
        .map(3, 1, 4, 2)
        .ok_or("bottom-right is inside the stored picture")?;
    assert_eq!(bottom_right, (0, 3));
    Ok(())
}

#[test]
fn img_3_every_orientation_maps_the_stored_picture_onto_the_upright_one_exactly_once() {
    for orientation in ALL {
        let (out_width, out_height) = orientation.oriented_size(WIDTH, HEIGHT);
        let cells = usize::try_from(u64::from(out_width).saturating_mul(u64::from(out_height)))
            .unwrap_or(0);
        let mut seen = vec![false; cells];
        let mut placed = 0_usize;
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let Some((ox, oy)) = orientation.map(x, y, WIDTH, HEIGHT) else {
                    continue;
                };
                placed = placed.saturating_add(1);
                assert!(
                    ox < out_width && oy < out_height,
                    "{orientation:?} out of range"
                );
                let index = u64::from(oy)
                    .checked_mul(u64::from(out_width))
                    .and_then(|row| row.checked_add(u64::from(ox)))
                    .and_then(|index| usize::try_from(index).ok());
                let Some(cell) = index.and_then(|index| seen.get_mut(index)) else {
                    continue;
                };
                assert!(!*cell, "{orientation:?} maps two pixels onto one");
                *cell = true;
            }
        }
        assert_eq!(placed, PIXELS, "{orientation:?} dropped a stored pixel");
        assert!(
            seen.iter().all(|cell| *cell),
            "{orientation:?} leaves a pixel empty"
        );
    }
}

#[test]
fn img_3_orientations_three_to_eight_need_the_fitted_page_before_the_first_row() {
    for orientation in ALL {
        assert_eq!(
            orientation.needs_fitted_page(),
            orientation.exif_value() >= 3,
            "{orientation:?}"
        );
    }
}
