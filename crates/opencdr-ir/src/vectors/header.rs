//! Header rules: the layout and its alpha twin, the colour space, the page and frame counts, the loop count, the
//! animation delays, and every `u32` field at `2³¹` and `2³² − 1` (`images-ir.md` §8, Verifier line).

use super::bytes::{ALPHA, ANIM, Hdr, P, PAGES, begin, end, frame_start, layout, rows_of};
use super::{Expect, Vector, vector};

/// The layout, colour, page, animation and count vectors with their accepted twins.
#[must_use]
pub fn all() -> Vec<Vector> {
    let gray = P::with_flags(layout(3));
    let anim = P::with_flags(ANIM | layout(3));
    let pages = P::with_flags(PAGES | layout(3));
    let rgb8_alpha = P::with_flags(layout(1) | ALPHA);
    let out = vec![
        vector(
            "wall_1_layout_six_when_params_say_three_is_refused_at_the_header",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 6).frame(),
                frame_start(0),
                rows_of(2),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_alpha_twin_without_the_flag_is_refused_at_the_header",
            P::with_flags(layout(1)),
            vec![
                begin(),
                Hdr::still(1, 1, 2).frame(),
                frame_start(0),
                rows_of(4),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_alpha_twin_with_the_flag_is_accepted",
            rgb8_alpha,
            vec![
                begin(),
                Hdr::still(1, 1, 2).frame(),
                frame_start(0),
                rows_of(4),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_rgb8_with_the_alpha_flag_is_accepted",
            rgb8_alpha,
            vec![
                begin(),
                Hdr::still(1, 1, 1).frame(),
                frame_start(0),
                rows_of(3),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_alpha_twin_of_sixteen_bit_rgb_is_accepted",
            P::with_flags(layout(5) | ALPHA),
            vec![
                begin(),
                Hdr::still(1, 1, 6).frame(),
                frame_start(0),
                rows_of(8),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_later_page_changing_layout_is_refused_at_frame_4",
            P::with_flags(layout(1) | ALPHA | PAGES),
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 1)
                }
                .frame(),
                frame_start(0),
                rows_of(3),
                Hdr::later(1, 1, 2).frame(),
                frame_start(0),
                rows_of(4),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_later_page_repeating_the_first_layout_is_accepted",
            P::with_flags(layout(1) | ALPHA | PAGES),
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 1)
                }
                .frame(),
                frame_start(0),
                rows_of(3),
                Hdr::later(1, 1, 1).frame(),
                frame_start(0),
                rows_of(3),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_later_page_changing_colour_is_refused_at_frame_4",
            pages,
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                Hdr {
                    color: 2,
                    ..Hdr::later(1, 1, 3)
                }
                .frame(),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_header_colour_differing_from_the_params_is_refused_at_the_header",
            gray,
            vec![
                begin(),
                Hdr {
                    color: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_display_p3_params_and_header_are_accepted",
            P { color: 2, ..gray },
            vec![
                begin(),
                Hdr {
                    color: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_page_count_zero_is_refused_at_the_header",
            gray,
            vec![
                begin(),
                Hdr {
                    pages: 0,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_page_count_two_without_the_pages_flag_is_refused_at_the_header",
            gray,
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                Hdr::later(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_page_count_two_with_the_pages_flag_is_accepted",
            pages,
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                Hdr::later(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_later_header_declaring_a_page_count_is_refused_at_frame_4",
            pages,
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                Hdr {
                    pages: 1,
                    ..Hdr::later(1, 1, 3)
                }
                .frame(),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_later_header_declaring_a_meta_count_is_refused_at_frame_4",
            P {
                meta: 0x3FFF,
                ..P::with_flags(0x0002 | PAGES | layout(3))
            },
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                Hdr {
                    metas: 1,
                    ..Hdr::later(1, 1, 3)
                }
                .frame(),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_one_page_fewer_than_declared_is_refused_at_end",
            pages,
            vec![
                begin(),
                Hdr {
                    pages: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_one_page_more_than_declared_is_refused_at_the_extra_header",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                Hdr::later(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_frame_count_two_without_the_animation_flag_is_refused_at_the_header",
            gray,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_frame_count_two_with_one_frame_is_refused_at_end",
            anim,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_one_frame_declared_but_two_given_is_refused_at_the_second_frame_start",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(0),
                rows_of(1),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ),
        vector(
            "wall_1_animation_of_two_frames_is_accepted",
            anim,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_loop_count_at_the_maximum_is_accepted",
            anim,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    loop_count: 65_535,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_loop_count_above_the_maximum_is_refused_at_the_header",
            anim,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    loop_count: 65_536,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_loop_count_on_a_one_frame_page_is_refused_at_the_header",
            gray,
            vec![
                begin(),
                Hdr {
                    loop_count: 1,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_animated_delay_at_the_maximum_is_accepted",
            anim,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(655_350),
                rows_of(1),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_animated_delay_above_the_maximum_is_refused_at_frame_2",
            anim,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(655_351),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
        vector(
            "wall_1_still_delay_must_be_zero_is_refused_at_frame_2",
            gray,
            vec![
                begin(),
                Hdr::still(1, 1, 3).frame(),
                frame_start(1),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ),
    ];
    out
}
