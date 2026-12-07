//! The 14 × 14 field/mask matrix of `docs/design/ir-proofs.md` §2.1: for every single-bit mask (bit `b`, the field
//! id `b + 1`) and every field id `f`, a one-field stream under mode `keep`. The rule the design states is that
//! field `f` may appear exactly when its own bit is set, so the verdict is `Accept` when `f − 1 = b` and a refusal at
//! the field frame (index 2) otherwise.

use super::bytes::{Hdr, KEEP, P, begin, end, frame_start, layout, meta, rows_of};
use super::meta_rules::valid_value;
use super::{Expect, Vector, vector};

/// The 196 rows of the 14 × 14 matrix: each single-bit mask against each field id.
#[must_use]
pub fn all() -> Vec<Vector> {
    let mut out = Vec::with_capacity(196);
    for bit in 0..14_u16 {
        for field in 1..=14_u16 {
            let params = P {
                meta: 1_u64 << bit,
                ..P::with_flags(KEEP | layout(3))
            };
            let frames = vec![
                begin(),
                Hdr {
                    metas: 1,
                    ..Hdr::still(1, 1, 3)
                }
                .frame(),
                meta(field, &valid_value(field)),
                frame_start(0),
                rows_of(1),
                end(),
            ];
            // The field's bit is `field − 1`: it is admitted exactly when that bit is the one set.
            let admitted = field.checked_sub(1) == Some(bit);
            let expect = if admitted {
                Expect::Accept
            } else {
                Expect::RefuseAtFrame(2)
            };
            out.push(vector(
                format!("wall_1_mask_bit_{bit}_field_{field}"),
                params,
                frames,
                expect,
            ));
        }
    }
    out
}
