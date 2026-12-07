//! The `VerifierParams` word (32 bytes, `images-ir.md` §4.2): a non-canonical value is a refusal at the first step,
//! whatever the frames are, except a zero side or a zero pixel cap, which the spec admits as parameters and refuses at
//! the first header. Each vector here refuses at frame 0, except those and the accepted twins.

use crate::TAG_END;

use super::bytes::{
    ALPHA, EXTERNAL, Hdr, KEEP, P, begin, begin_with, end, frame_start, layout, raw, rows_of,
    text_meta,
};
use super::{Expect, Vector, vector};

/// The one-frame gray stream every params vector runs against: `Begin`, a 1 × 1 header, a band and `End`.
fn gray_stream() -> Vec<Vec<u8>> {
    vec![
        begin(),
        Hdr::still(1, 1, 3).frame(),
        frame_start(0),
        rows_of(1),
        end(),
    ]
}

/// The parameter-word vectors and their accepted twins.
#[must_use]
pub fn all() -> Vec<Vector> {
    let gray = P::with_flags(layout(3));
    let mut out = vec![
        vector(
            "wall_1_params_version_two_is_refused_at_the_first_step",
            P { version: 2, ..gray },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_kind_two_is_refused_at_the_first_step",
            P { kind: 2, ..gray },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        // A zero side or a zero pixel cap is admitted by `Params.ok` (`Spec.lean`: the upper bounds only) and refused
        // by the first header's rule `1 ≤ width ≤ max_width` (images-ir §4.2). The shipped module and the reference
        // both refuse at frame 1; the vectors name that frame, not frame 0.
        vector(
            "wall_1_params_zero_width_is_refused_at_the_header",
            P {
                max_width: 0,
                ..gray
            },
            gray_stream(),
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_params_zero_height_is_refused_at_the_header",
            P {
                max_height: 0,
                ..gray
            },
            gray_stream(),
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_params_zero_pixels_is_refused_at_the_header",
            P {
                max_pixels: 0,
                ..gray
            },
            gray_stream(),
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_params_side_of_65536_is_refused_at_the_first_step",
            P {
                max_height: 65_536,
                ..gray
            },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_colour_zero_is_refused_at_the_first_step",
            P { color: 0, ..gray },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_colour_three_reserved_is_refused_at_the_first_step",
            P { color: 3, ..gray },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_colour_nine_is_refused_at_the_first_step",
            P { color: 9, ..gray },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_flags_reserved_bit_five_is_refused_at_the_first_step",
            P::with_flags(layout(3) | 0x20),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_flags_mode_three_is_refused_at_the_first_step",
            P::with_flags(layout(3) | 0x06),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_alpha_flag_on_gray_is_refused_at_the_first_step",
            P::with_flags(layout(3) | ALPHA),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_layout_zero_is_refused_at_the_first_step",
            P::with_flags(0),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_layout_nine_is_refused_at_the_first_step",
            P::with_flags(layout(9)),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_keep_with_an_empty_mask_is_refused_at_the_first_step",
            P::with_flags(KEEP | layout(3)),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_external_with_an_empty_mask_is_refused_at_the_first_step",
            P::with_flags(EXTERNAL | layout(3)),
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_mode_none_with_a_mask_is_refused_at_the_first_step",
            P { meta: 1, ..gray },
            gray_stream(),
            Expect::RefuseAtFrame(0),
        ),
        vector(
            "wall_1_params_external_with_the_full_mask_is_accepted",
            P {
                meta: 0x3FFF,
                ..P::with_flags(EXTERNAL | layout(3))
            },
            vec![
                begin(),
                Hdr {
                    metas: 1,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                text_meta(1, b"Canon"),
                frame_start(0),
                rows_of(1),
                end(),
            ],
            Expect::Accept,
        ),
        vector(
            "wall_1_end_straight_after_begin_is_refused_at_frame_1",
            gray,
            vec![begin(), raw(TAG_END, &[])],
            Expect::RefuseAtFrame(1),
        ),
        vector(
            "wall_1_bad_magic_in_begin_is_refused_at_frame_0",
            gray,
            vec![begin_with(*b"OCIX", 1, 1), end()],
            Expect::RefuseAtFrame(0),
        ),
    ];
    out.extend(reserved_words());
    out
}

/// The reserved bits of the mask word (14 and 15) and of the reserved bytes 26 to 31, each under mode `keep` and
/// under mode `none`: a set bit is refused before any frame.
fn reserved_words() -> Vec<Vector> {
    let mut out = Vec::new();
    // Byte `26 + k` of the word is bits `16 + 8k` to `23 + 8k` of the `meta` field, so each label names the byte whose
    // lowest bit is set.
    let words: [(&str, u64); 9] = [
        ("bit_14", 0x4000),
        ("bit_15", 0x8000),
        ("byte_26", 1 << 16),
        ("byte_27", 1 << 24),
        ("byte_28", 1 << 32),
        ("byte_29", 1 << 40),
        ("byte_30", 1 << 48),
        ("byte_31", 1 << 63),
        ("all_ones", u64::MAX),
    ];
    for (label, word) in words {
        for (mode, flags) in [("keep", KEEP | layout(3)), ("none", layout(3))] {
            out.push(vector(
                format!("wall_1_params_reserved_{label}_under_{mode}_is_refused_at_the_first_step"),
                P {
                    meta: word,
                    ..P::with_flags(flags)
                },
                gray_stream(),
                Expect::RefuseAtFrame(0),
            ));
        }
    }
    out
}
