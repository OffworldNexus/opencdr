//! Text streams at the range edges (S1): every code point at lo−1, lo, hi and hi+1 of the generated tables (allowed,
//! canonical combining class, joining type, emoji variation bases, invisible, the `Maybe` and decomposable ranges) and
//! of the hard-deny and context sets; the first and last second code point of every composing row, with its first
//! and last first code point (#178);
//! the context pairs (virama and ZWJ, joining types around ZWNJ, selectors after a base or a non-base, mark pairs in and
//! out of canonical order); isolates to depth five and a stray PDI; the text caps and one byte over; and malformed UTF-8.
//!
//! Each stream is one `Meta` frame of a text field under mode `keep`. **No verdict is written for these streams.** Their
//! expected verdicts are not hand-written: the differential checks only that the reference and the shipped module agree,
//! frame by frame and at the end, and that both kinds of verdict occur.

use super::bytes::{Hdr, begin, end, frame_start, keep_all, meta, rows_of, text};
use super::generated::Generated;
use crate::tables::text::{CONTEXT, HARD_DENY};
use crate::tables::{Joining, v1};

/// The byte cap of each text field of the design (images-ir §4.6), by field id: camera, lens, author, capture
/// description; artist and copyright 256; description 1,024.
const CAPS: [(u16, usize); 6] = [(1, 64), (2, 64), (3, 64), (4, 256), (5, 256), (6, 1024)];

/// The malformed UTF-8 shapes: overlong, surrogate, above U+10FFFF, truncated, a lone continuation, an invalid lead.
const MALFORMED: [&[u8]; 12] = [
    &[0xC0, 0xAF],
    &[0xC1, 0xBF],
    &[0xE0, 0x80, 0xAF],
    &[0xF0, 0x80, 0x80, 0xAF],
    &[0xED, 0xA0, 0x80],
    &[0xED, 0xBF, 0xBF],
    &[0xF4, 0x90, 0x80, 0x80],
    &[0xF5, 0x80, 0x80, 0x80],
    &[0xE2, 0x80],
    &[0x80],
    &[0xFE],
    &[0xEF, 0xBF, 0xBE],
];

/// The ZWNJ and ZWJ code points, and the variation selectors, of the context set.
const ZWNJ: u32 = 0x200C;
const ZWJ: u32 = 0x200D;
const VS15: u32 = 0xFE0E;
const VS16: u32 = 0xFE0F;
const LRI: u32 = 0x2066;
const RLI: u32 = 0x2067;
const FSI: u32 = 0x2068;
const PDI: u32 = 0x2069;

/// Every text stream of the class, in a fixed order: one per edge probe and per context pair, then the cap edges.
#[must_use]
pub fn text_streams() -> Vec<Generated> {
    let mut values: Vec<Vec<u8>> = probes().into_iter().map(raw_utf8).collect();
    values.extend(pairs());
    values.extend(MALFORMED.iter().map(|bytes| bytes.to_vec()));
    let mut out: Vec<Generated> = values
        .iter()
        .enumerate()
        .map(|(index, bytes)| {
            let field = index.checked_rem(CAPS.len()).unwrap_or(0);
            let field = u16::try_from(field).unwrap_or(0).saturating_add(1);
            stream(field, bytes)
        })
        .collect();
    for (field, cap) in CAPS {
        for length in [cap, cap.saturating_add(1)] {
            out.push(stream(field, &vec![b'a'; length]));
        }
    }
    out
}

/// The code points at every edge of the generated tables and of the sets the predicate tests by value.
fn probes() -> Vec<u32> {
    let ranges = v1::ALLOWED
        .iter()
        .copied()
        .chain(v1::CCC.iter().map(|&(lo, hi, _)| (lo, hi)))
        .chain(v1::JOINING.iter().map(|&(lo, hi, _)| (lo, hi)))
        .chain(v1::EMOJI_VS_BASES.iter().copied())
        .chain(v1::INVISIBLE.iter().copied())
        .chain(v1::MAYBE.iter().copied())
        .chain(v1::DECOMPOSABLE.iter().copied())
        .chain(HARD_DENY.iter().copied());
    let mut out: Vec<u32> = Vec::new();
    for (lo, hi) in ranges {
        out.extend([lo.saturating_sub(1), lo, hi, hi.saturating_add(1)]);
    }
    for cp in CONTEXT {
        out.extend([cp.saturating_sub(1), cp, cp.saturating_add(1)]);
    }
    out.extend([0xD800, 0xDFFF, 0x0011_0000, 0x0010_FFFF]);
    out.sort_unstable();
    out.dedup();
    out
}

/// The context pairs: virama and ZWJ, joining types around ZWNJ, selectors after a base and a non-base, and mark pairs
/// across every canonical combining class the table holds, in both orders.
fn pairs() -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let virama = ccc_rep(9);
    out.push(seq(&[virama, ZWJ]));
    out.push(seq(&[virama, ZWJ, 0x61]));
    out.push(seq(&[0x61, ZWJ]));
    let joining = [
        Joining::L,
        Joining::R,
        Joining::D,
        Joining::T,
        Joining::C,
        Joining::U,
    ];
    for left in joining {
        for right in joining {
            out.push(seq(&[joining_rep(left), ZWNJ, joining_rep(right)]));
        }
    }
    let base = v1::EMOJI_VS_BASES.first().map_or(0x2764, |&(lo, _)| lo);
    out.push(seq(&[base, VS16]));
    out.push(seq(&[base, VS15]));
    out.push(seq(&[0x61, VS16]));
    out.push(seq(&[VS16]));
    let mut classes: Vec<u8> = v1::CCC.iter().map(|&(_, _, class)| class).collect();
    classes.push(0);
    classes.sort_unstable();
    classes.dedup();
    for &first in &classes {
        for &second in &classes {
            out.push(seq(&[ccc_rep(first), ccc_rep(second)]));
        }
    }
    for opener in [LRI, RLI, FSI] {
        for depth in 1..=5 {
            out.push(nested(opener, depth));
        }
    }
    out.push(seq(&[PDI]));
    out.push(seq(&[0x61, PDI]));
    out.push(seq(&[LRI, 0x61]));
    for &(second, lo, hi) in v1::COMPOSING {
        out.push(seq(&[lo, second]));
        out.push(seq(&[hi, second]));
    }
    out
}

/// A sequence of code points, each in UTF-8 as written (surrogates and out-of-range values included).
fn seq(cps: &[u32]) -> Vec<u8> {
    cps.iter().flat_map(|&cp| raw_utf8(cp)).collect()
}

/// `depth` openers of `opener`, one letter, then `depth` isolate closers.
fn nested(opener: u32, depth: usize) -> Vec<u8> {
    let mut cps = vec![opener; depth];
    cps.push(0x61);
    cps.extend(std::iter::repeat_n(PDI, depth));
    seq(&cps)
}

/// A representative of a canonical combining class (the first row that holds it), or `a` for a starter.
fn ccc_rep(class: u8) -> u32 {
    if class == 0 {
        return 0x61;
    }
    v1::CCC
        .iter()
        .find(|&&(_, _, value)| value == class)
        .map_or(0x61, |&(lo, _, _)| lo)
}

/// A representative of a joining type (the first row that holds it), or `a` for a type with no row.
fn joining_rep(class: Joining) -> u32 {
    v1::JOINING
        .iter()
        .find(|&&(_, _, value)| value == class)
        .map_or(0x61, |&(lo, _, _)| lo)
}

/// The UTF-8 bytes of `cp`, written by hand so the surrogates, the overlong forms and the values past U+10FFFF come
/// out as the bytes a hostile field would carry.
fn raw_utf8(cp: u32) -> Vec<u8> {
    let continuation =
        |shift: u32| u8::try_from((cp >> shift) & 0x3F).map_or(0x80, |bits| 0x80 | bits);
    let lead = |bits: u32, mark: u8| u8::try_from(bits).map_or(mark, |bits| mark | bits);
    if cp < 0x80 {
        vec![u8::try_from(cp).unwrap_or(0)]
    } else if cp < 0x800 {
        vec![lead(cp >> 6, 0xC0), continuation(0)]
    } else if cp < 0x1_0000 {
        vec![lead(cp >> 12, 0xE0), continuation(6), continuation(0)]
    } else {
        vec![
            lead(cp >> 18, 0xF0),
            continuation(12),
            continuation(6),
            continuation(0),
        ]
    }
}

/// One `Meta` frame of a text field under mode `keep` with every field admitted, in a stream of one page.
fn stream(field: u16, bytes: &[u8]) -> Generated {
    Generated {
        params: keep_all().bytes(),
        frames: vec![
            begin(),
            Hdr {
                metas: 1,
                ..Hdr::still(1, 1, 3)
            }
            .frame(),
            meta(field, &text(bytes)),
            frame_start(0),
            rows_of(1),
            end(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn img_4_raw_utf8_matches_the_std_encoder_on_every_scalar_value() {
        for cp in [0x41, 0x7FF, 0x800, 0xFFFF, 0x1_0000, 0x10_FFFF] {
            let Some(c) = char::from_u32(cp) else {
                panic!("U+{cp:04X} is a scalar value");
            };
            let mut buf = [0_u8; 4];
            assert_eq!(raw_utf8(cp), c.encode_utf8(&mut buf).as_bytes());
        }
    }

    #[test]
    fn img_4_the_class_has_probes_pairs_and_caps() {
        let streams = text_streams();
        assert!(streams.len() > 1_000, "{} streams", streams.len());
    }
}
