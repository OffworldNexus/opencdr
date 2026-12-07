//! Hostile streams of the frame grammar: order, bands, the control window, the trailing and the missing `End`,
//! page geometry against `max_pixels` and the sides, and the pages whose bands derive from their own width.
//! Each frame index in an `Expect` is the position of the frame the spec refuses.

use crate::{TAG_BEGIN, TAG_END};

use super::bytes::{
    Hdr, P, PAGES, begin, end, frame_start, keep_all, layout, raw, rows_of, text_meta,
};
use super::{Expect, Vector, vector};

/// The hostile frame-grammar vectors and their accepted twins.
#[must_use]
pub fn all() -> Vec<Vector> {
    let gray = P::with_flags(layout(3));
    let gray_page = |rows: usize| {
        vec![
            begin(),
            Hdr::still(1, 1, 3).frame(),
            frame_start(0),
            rows_of(rows),
            end(),
        ]
    };
    let mut out = vec![
        vector(
            "wall_1_unknown_tag_after_the_header_is_refused_at_frame_2",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                raw(0x0777, &[]),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_rows_before_frame_start_is_refused_at_frame_2",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                rows_of(1),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_repeated_begin_is_refused_at_frame_1",
            gray,
            vec![
                begin(),
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_header_before_begin_is_refused_at_frame_0",
            gray,
            vec![Hdr::still(1, 1, 3).frame(), begin(), end()],
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_trailing_frame_after_end_is_refused_at_frame_5",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                end(),
                end(),
            ],
            Expect::RefuseAtFrame(5),
        ),
        vector(
            "wall_1_end_with_a_body_is_refused_at_frame_4",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                raw(TAG_END, &[0]),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_missing_end_is_refused_at_the_end_check",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
            ],
            Expect::RefuseAtEnd,
        ),
        vector(
            "wall_1_begin_body_seven_bytes_long_is_refused_at_frame_0",
            gray,
            vec![raw(TAG_BEGIN, &[b'O', b'C', b'I', b'R', 1, 0, 1]), end()],
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_prefix_disagreeing_with_the_frame_length_is_refused_at_frame_3",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                mismatched_prefix(rows_of(1)),
                end(),
            ],
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_band_one_byte_long_is_refused_at_frame_3",
            gray,
            gray_page(2),
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_band_one_byte_short_is_refused_at_frame_3",
            gray,
            gray_page(0),
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_odd_sixteen_bit_band_is_refused_at_frame_3",
            P::with_flags(layout(5)),
            vec![
                begin(),
                Hdr::still(1, 1, 5).frame(),
                frame_start(0),
                rows_of(7),
                end(),
            ],
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_control_frame_over_4096_bytes_is_refused_at_frame_2",
            keep_all(),
            vec![
                begin(),
                Hdr {
                    metas: 1,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                text_meta(6, &[b'a'; 4100]),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
        // The window's edge: a control frame of exactly 4,096 bytes is held whole in the window and judged by its
        // grammar (its text is far over the 1,024-byte cap, so it is refused there); one byte more is refused by the
        // window before any grammar is read.
        vector(
            "wall_1_control_frame_of_exactly_4096_bytes_is_judged_whole_and_refused",
            keep_all(),
            vec![
                begin(),
                Hdr {
                    metas: 1,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                text_meta(6, &[b'a'; 4084]),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_control_frame_of_4097_bytes_is_refused_by_the_window",
            keep_all(),
            vec![
                begin(),
                Hdr {
                    metas: 1,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                text_meta(6, &[b'a'; 4085]),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_rows_frame_over_4096_bytes_is_accepted",
            P {
                max_width: 4097,
                max_height: 1,
                max_pixels: 4097,
                ..P::with_flags(layout(3))
            },
            vec![
                begin(),
                Hdr::still(4097, 1, 3).frame(),
                frame_start(0),
                rows_of(4097),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_rows_frame_at_the_host_maximum_is_accepted",
            P {
                max_width: 4096,
                max_height: 128,
                max_pixels: 524_288,
                ..P::with_flags(layout(3))
            },
            vec![
                begin(),
                Hdr::still(4096, 128, 3).frame(),
                frame_start(0),
                rows_of(524_288),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_rows_frame_above_the_host_maximum_is_refused_at_frame_3",
            P {
                max_width: 4096,
                max_height: 128,
                max_pixels: 524_288,
                ..P::with_flags(layout(3))
            },
            vec![
                begin(),
                Hdr::still(4096, 128, 3).frame(),
                frame_start(0),
                rows_of(524_289),
                end(),
            ],
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_two_band_page_is_accepted_with_its_derived_band_lengths",
            P {
                max_width: 65535,
                max_height: 9,
                max_pixels: 589_815,
                ..P::with_flags(layout(3))
            },
            vec![
                begin(),
                Hdr::still(65535, 9, 3).frame(),
                frame_start(0),
                rows_of(524_280),
                rows_of(65535),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_two_band_page_with_a_short_first_band_is_refused_at_frame_3",
            P {
                max_width: 65535,
                max_height: 9,
                max_pixels: 589_815,
                ..P::with_flags(layout(3))
            },
            vec![
                begin(),
                Hdr::still(65535, 9, 3).frame(),
                frame_start(0),
                rows_of(524_279),
                rows_of(65535),
                end(),
            ],
            Expect::RefuseAtFrame(3),
        ),
        vector(
            "wall_1_page_over_max_pixels_is_refused_at_the_header",
            P {
                max_pixels: 1,
                ..gray
            },
            vec![
                begin(),
                Hdr::still(2, 1, 3).frame(),
                frame_start(0),
                rows_of(2),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_page_at_max_pixels_is_accepted",
            P {
                max_pixels: 2,
                ..gray
            },
            vec![
                begin(),
                Hdr::still(2, 1, 3).frame(),
                frame_start(0),
                rows_of(2),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_product_of_65535_squared_over_max_pixels_is_refused_at_the_header",
            P {
                max_width: 65535,
                max_height: 65535,
                max_pixels: 4_294_836_224,
                ..gray
            },
            vec![
                begin(),
                Hdr::still(65535, 65535, 3).frame(),
                frame_start(0),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_page_of_65535_by_1_is_accepted",
            P {
                max_width: 65535,
                max_height: 1,
                max_pixels: 65535,
                ..gray
            },
            vec![
                begin(),
                Hdr::still(65535, 1, 3).frame(),
                frame_start(0),
                rows_of(65535),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_zero_width_is_refused_at_the_header",
            gray,
            vec![begin(), Hdr::still(0, 1, 3).frame(), frame_start(0), end()],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_zero_height_is_refused_at_the_header",
            gray,
            vec![begin(), Hdr::still(1, 0, 3).frame(), frame_start(0), end()],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_width_above_the_params_side_is_refused_at_the_header",
            gray,
            vec![begin(), Hdr::still(17, 1, 3).frame(), frame_start(0), end()],
            Expect::RefuseAtFrame(1),
        ),
    ];
    out.extend(two_page_cases());
    out
}

/// Two pages of different widths: each band is derived from its own page's width.
fn two_page_cases() -> Vec<Vector> {
    let pages = P::with_flags(PAGES | layout(3));
    let stream = |second_rows: usize| {
        vec![
            begin(),
            Hdr {
                pages: 2,
                ..Hdr::still(2, 1, 3)
            }
            .frame(),
            frame_start(0),
            rows_of(2),
            Hdr::later(1, 1, 3).frame(),
            frame_start(0),
            rows_of(second_rows),
            end(),
        ]
    };
    vec![
        vector(
            "wall_1_two_pages_each_derive_their_band_from_their_own_width_is_accepted",
            pages,
            stream(1),
            Expect::Accept,
        ),
        vector(
            "wall_1_second_page_band_sized_by_the_first_page_is_refused_at_frame_6",
            pages,
            stream(2),
            Expect::RefuseAtFrame(6),
        ),
    ]
}

/// A frame whose prefix declares one byte more than the frame holds: the frame length the host reports is the
/// truth, so the prefix and the length disagree.
fn mismatched_prefix(mut frame: Vec<u8>) -> Vec<u8> {
    if let Some(byte) = frame.get_mut(4) {
        *byte = byte.wrapping_add(1);
    }
    frame
}
