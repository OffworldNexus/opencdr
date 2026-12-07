//! Every `u32` header or frame field at `2³¹` and at `2³² − 1` (`images-ir.md` §8, Verifier line): the refusal at the
//! field's own frame, or the late refusal at `End` or the delay, on parameters that admit the field's own feature so
//! that the refusal is the field's and not the flag's.

use super::bytes::{ANIM, Hdr, P, PAGES, begin, end, frame_start, layout, rows_of};
use super::{Expect, Vector, vector};

/// The fourteen `u32` probes (seven fields, two values each).
#[must_use]
pub fn all() -> Vec<Vector> {
    let wide = P {
        max_width: 65_535,
        max_height: 65_535,
        max_pixels: u64::MAX,
        ..P::with_flags(ANIM | PAGES | layout(3))
    };
    let mut out = Vec::new();
    for (label, value) in [("2_31", 1_u32 << 31), ("2_32_minus_1", u32::MAX)] {
        out.push(vector(
            format!("wall_1_u32_width_{label}_is_refused_at_the_header"),
            wide,
            vec![
                begin(),
                Hdr {
                    width: value,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ));
        out.push(vector(
            format!("wall_1_u32_height_{label}_is_refused_at_the_header"),
            wide,
            vec![
                begin(),
                Hdr {
                    height: value,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ));
        out.push(vector(
            format!("wall_1_u32_frame_count_{label}_is_refused_at_end"),
            wide,
            vec![
                begin(),
                Hdr {
                    frames: value,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ));
        out.push(vector(
            format!("wall_1_u32_loop_count_{label}_is_refused_at_the_header"),
            wide,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    loop_count: value,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ));
        out.push(vector(
            format!("wall_1_u32_meta_count_{label}_is_refused_at_the_header"),
            wide,
            vec![
                begin(),
                Hdr {
                    metas: value,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                end(),
            ],
            Expect::RefuseAtFrame(1),
        ));
        out.push(vector(
            format!("wall_1_u32_page_count_{label}_is_refused_at_end"),
            wide,
            vec![
                begin(),
                Hdr {
                    pages: value,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(4),
        ));
        out.push(vector(
            format!("wall_1_u32_frame_delay_{label}_is_refused_at_frame_2"),
            wide,
            vec![
                begin(),
                Hdr {
                    frames: 2,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                frame_start(value),
                rows_of(1),
                end(),
            ],
            Expect::RefuseAtFrame(2),
        ));
    }
    out
}
