//! Seeded streams for the differential and the fuzzer: a document (a random layout, geometry, pages, frames and
//! metadata, built with the spec's frames), then at most one mutation of it. Deterministic: xorshift64 with no
//! dependency, so the same seed and count always give the same streams. No verdict is attached: the differential
//! and the fuzzer judge these, the hand-written vectors do not.
//!
//! The document is valid about 70 % of the time: a valid parameter word follows its metadata mode (mode `none` has an
//! empty mask, a keeping mode a non-empty one), and the alpha twin, Display P3, animation and page flags are drawn
//! with their counts. The other 30 % draws the parameter word from every class the design names (ir-proofs §2.1), so
//! invalid parameters, sides and pixel caps stay in the stream. Metadata outside the mask appears too, so the
//! refusals land at every phase.

use crate::{Geometry, Layout, TAG_FRAME_START, TAG_HEADER, split_prefix};

use super::bytes::{ALPHA, ANIM, Hdr, P, PAGES, begin, end, frame_start, layout, meta, rows_of};
use super::meta_rules::valid_value;

/// The field ids of each metadata group of the policy, in the policy's order: camera, lens, author, capture time,
/// exposure, GPS. The host's differential checks them against the policy's own table, so they cannot drift.
pub const GROUP_FIELD_IDS: [&[u16]; 6] = [
    &[1, 2],
    &[3],
    &[4, 5, 6],
    &[7, 8],
    &[9, 10, 11, 12],
    &[13, 14],
];

/// The reserved values of the metadata word (ir-proofs §2.1): bits 14 and 15, the bits above them, and all ones.
pub const RESERVED_MASKS: [u64; 6] = [1 << 14, 1 << 15, 1 << 16, 1 << 40, 1 << 63, u64::MAX];

/// One generated stream: its parameter word and its frames, each whole. No expectation is attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// The 32-byte parameter word.
    pub params: [u8; 32],
    /// The frames, in order, each whole (prefix and body).
    pub frames: Vec<Vec<u8>>,
}

/// The values a mutation writes into a `u32` field: the boundaries of the wire types and of the caps.
const BOUNDARY: [u32; 12] = [
    0,
    1,
    2,
    14,
    15,
    16,
    255,
    256,
    65_535,
    65_536,
    1 << 31,
    u32::MAX,
];

/// `count` streams from `seed`. The same seed and count always give the same streams.
#[must_use]
pub fn generated(seed: u64, count: usize) -> Vec<Generated> {
    let mut rng = Rng::new(seed);
    (0..count)
        .map(|_| {
            let document = valid_document(&mut rng);
            mutate(&mut rng, document)
        })
        .collect()
}

/// The union of the metadata groups picked by the bits of `choice` (bit `g` picks group `g`), as the mask word.
#[must_use]
pub fn group_union(choice: usize) -> u64 {
    GROUP_FIELD_IDS
        .iter()
        .enumerate()
        .fold(0_u64, |mask, (group, ids)| {
            if (choice >> group) & 1 == 1 {
                ids.iter()
                    .fold(mask, |set, id| set | (1_u64 << id.saturating_sub(1)))
            } else {
                mask
            }
        })
}

/// xorshift64: a small, dependency-free generator. A zero seed is replaced so the state never sticks at zero. The
/// smoke test and the fuzz body draw their inputs from it too, so every seeded input in the suite has one source.
pub struct Rng(u64);

impl Rng {
    /// A generator from `seed`; a zero seed is replaced.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A value in `0..bound`; `0` for an empty range.
    pub fn below(&mut self, bound: u64) -> u64 {
        self.next_u64().checked_rem(bound).unwrap_or(0)
    }

    /// An index in `0..bound`; `0` for an empty range.
    pub fn pick(&mut self, bound: usize) -> usize {
        usize::try_from(self.below(u64::try_from(bound).unwrap_or(0))).unwrap_or(0)
    }

    /// True with the given percentage.
    pub fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    /// `len` bytes of the generator's output.
    pub fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len)
            .map(|_| u8::try_from(self.next_u64() & 0xFF).unwrap_or(0))
            .collect()
    }
}

/// A document of random shape: its layout (sometimes the alpha twin of an RGB layout), its geometry, its pages, its
/// frames and its metadata, with a parameter word drawn valid (70 %) or from the invalid classes (30 %).
fn valid_document(rng: &mut Rng) -> Generated {
    let code = u16::try_from(rng.pick(8).saturating_add(1)).unwrap_or(1);
    let twin = matches!(code, 1 | 5) && rng.chance(30);
    let header_code = if twin { code.saturating_add(1) } else { code };
    let geometry_layout = Layout::from_code(header_code).unwrap_or(Layout::Gray8);
    let width = u32::try_from(rng.pick(6).saturating_add(1)).unwrap_or(1);
    let height = u32::try_from(rng.pick(5).saturating_add(1)).unwrap_or(1);
    let pages = rng.pick(2).saturating_add(1);
    let frame_count = if rng.chance(40) {
        1
    } else {
        rng.pick(2).saturating_add(2)
    };
    let loop_count = if frame_count > 1 {
        u32::try_from(rng.pick(3)).unwrap_or(0)
    } else {
        0
    };
    let colour: u16 = if rng.chance(20) { 2 } else { 1 };
    let (mode, mask, (max_width, max_height, max_pixels)) = if rng.chance(70) {
        valid_params(rng, width, height)
    } else {
        let mode = u16::try_from(rng.pick(3)).unwrap_or(0);
        (mode, mask_word(rng), bounds(rng, width, height))
    };

    let mut flags = layout(code) | (mode << 1);
    if twin {
        flags |= ALPHA;
    }
    if frame_count > 1 || rng.chance(25) {
        flags |= ANIM;
    }
    if pages > 1 || rng.chance(25) {
        flags |= PAGES;
    }
    let params = P {
        max_width,
        max_height,
        max_pixels,
        meta: mask,
        color: colour,
        ..P::with_flags(flags)
    };

    let mut metadata: Vec<u16> = (1..=14_u16)
        .filter(|field| (mask & (1 << field.saturating_sub(1)) != 0) && rng.chance(60))
        .collect();
    let outside: Vec<u16> = (1..=14_u16)
        .filter(|field| (mask & (1 << field.saturating_sub(1))) == 0)
        .collect();
    let extra = if mode != 0 && rng.chance(15) {
        outside.get(rng.pick(outside.len())).copied()
    } else {
        None
    };
    if let Some(field) = extra {
        metadata.push(field);
        metadata.sort_unstable();
    }
    let declared = u32::try_from(metadata.len()).unwrap_or(0);
    let pages_u32 = u32::try_from(pages).unwrap_or(1);
    let frames_u32 = u32::try_from(frame_count).unwrap_or(1);

    let mut frames = vec![
        begin(),
        Hdr {
            width,
            height,
            layout: header_code,
            color: colour,
            frames: frames_u32,
            loop_count,
            metas: declared,
            pages: pages_u32,
        }
        .frame(),
    ];
    for field in metadata {
        frames.push(meta(field, &valid_value(field)));
    }
    for page in 0..pages {
        if page > 0 {
            frames.push(
                Hdr {
                    loop_count,
                    frames: frames_u32,
                    color: colour,
                    ..Hdr::later(width, height, header_code)
                }
                .frame(),
            );
        }
        for _ in 0..frame_count {
            let delay = if frame_count == 1 {
                0
            } else {
                u32::try_from(rng.pick(100)).unwrap_or(0)
            };
            frames.push(frame_start(delay));
            if let Ok(geometry) = Geometry::new(width, height, geometry_layout) {
                for band in geometry.bands() {
                    frames.push(rows_of(usize::try_from(band).unwrap_or(0)));
                }
            }
        }
    }
    frames.push(end());
    Generated {
        params: params.bytes(),
        frames,
    }
}

/// A valid parameter draw: the mask follows the mode (empty under `none`, a non-empty group union, a single bit or the
/// full mask otherwise), and the box is the usual one or the exact page box.
fn valid_params(rng: &mut Rng, width: u32, height: u32) -> (u16, u64, (u32, u32, u64)) {
    let mode = u16::try_from(rng.pick(3)).unwrap_or(0);
    let mask = if mode == 0 { 0 } else { valid_mask(rng) };
    let area = u64::from(width).saturating_mul(u64::from(height));
    let box_of = if rng.chance(30) {
        (width, height, area)
    } else {
        (64, 64, 4096)
    };
    (mode, mask, box_of)
}

/// A non-empty, in-range metadata mask: a union of groups, a single bit or every bit.
fn valid_mask(rng: &mut Rng) -> u64 {
    match rng.pick(3) {
        0 => group_union(rng.pick(63).saturating_add(1)),
        1 => 1_u64 << rng.pick(14),
        _ => 0x3FFF,
    }
}

/// The metadata word (the fourth parameter word), drawn from its classes: empty, a union of the six groups, one
/// bit 0 to 13, a reserved value, a 14-bit mask or a random `u64`. The mode and the class are independent, so an
/// invalid pairing (a mode `none` with a mask, a keeping mode with an empty mask) occurs too.
fn mask_word(rng: &mut Rng) -> u64 {
    match rng.pick(10) {
        0 | 1 => 0,
        2 | 3 => group_union(rng.pick(64)),
        4 | 5 => 1_u64 << rng.pick(14),
        6 => RESERVED_MASKS
            .get(rng.pick(RESERVED_MASKS.len()))
            .copied()
            .unwrap_or(u64::MAX),
        7 => rng.below(0x4000),
        8 => rng.next_u64(),
        _ => 0x3FFF,
    }
}

/// The sides and the pixel cap of the parameters: the usual box, or an edge the header rules test (a zero side, a zero
/// cap, the page area less one, the exact area).
fn bounds(rng: &mut Rng, width: u32, height: u32) -> (u32, u32, u64) {
    let area = u64::from(width).saturating_mul(u64::from(height));
    match rng.pick(10) {
        0 => (0, 64, 4096),
        1 => (64, 0, 4096),
        2 => (64, 64, 0),
        3 => (64, 64, 1),
        4 => (64, 64, area.saturating_sub(1)),
        5 => (width, height, area),
        _ => (64, 64, 4096),
    }
}

/// One mutation of a valid document, or none: a flipped byte, a truncated or extended frame, a duplicated, swapped
/// or removed frame, a boundary value in a header or delay, or a changed parameter byte.
fn mutate(rng: &mut Rng, mut document: Generated) -> Generated {
    match rng.pick(10) {
        0 => flip_byte(rng, &mut document.frames),
        1 => truncate(rng, &mut document.frames),
        2 => extend(rng, &mut document.frames),
        3 => duplicate(rng, &mut document.frames),
        4 => swap(rng, &mut document.frames),
        5 => remove(rng, &mut document.frames),
        6 => boundary_field(
            rng,
            &mut document.frames,
            TAG_HEADER,
            &[0, 4, 12, 16, 20, 24],
        ),
        7 => boundary_field(rng, &mut document.frames, TAG_FRAME_START, &[0]),
        8 => flip_params(rng, &mut document.params),
        _ => {}
    }
    document
}

fn flip_byte(rng: &mut Rng, frames: &mut [Vec<u8>]) {
    let index = rng.pick(frames.len());
    let bit = 1_u8 << rng.pick(8);
    if let Some(frame) = frames.get_mut(index) {
        let at = rng.pick(frame.len());
        if let Some(byte) = frame.get_mut(at) {
            *byte ^= bit;
        }
    }
}

fn truncate(rng: &mut Rng, frames: &mut [Vec<u8>]) {
    let index = rng.pick(frames.len());
    if let Some(frame) = frames.get_mut(index) {
        frame.pop();
    }
}

fn extend(rng: &mut Rng, frames: &mut [Vec<u8>]) {
    let index = rng.pick(frames.len());
    let byte = u8::try_from(rng.pick(256)).unwrap_or(0);
    if let Some(frame) = frames.get_mut(index) {
        frame.push(byte);
    }
}

fn duplicate(rng: &mut Rng, frames: &mut Vec<Vec<u8>>) {
    let index = rng.pick(frames.len());
    if let Some(copy) = frames.get(index).cloned() {
        frames.insert(index, copy);
    }
}

fn swap(rng: &mut Rng, frames: &mut [Vec<u8>]) {
    let (a, b) = (rng.pick(frames.len()), rng.pick(frames.len()));
    if a < frames.len() && b < frames.len() {
        frames.swap(a, b);
    }
}

fn remove(rng: &mut Rng, frames: &mut Vec<Vec<u8>>) {
    let index = rng.pick(frames.len());
    if index < frames.len() {
        frames.remove(index);
    }
}

/// Writes a boundary value into a `u32` body field of every frame with `tag` (the first frame of that tag is the
/// target, so a mutation changes one field, not all of them).
fn boundary_field(rng: &mut Rng, frames: &mut [Vec<u8>], tag: u32, offsets: &[usize]) {
    let value = BOUNDARY
        .get(rng.pick(BOUNDARY.len()))
        .copied()
        .unwrap_or(u32::MAX);
    let offset = offsets.get(rng.pick(offsets.len())).copied().unwrap_or(0);
    let target = frames
        .iter()
        .position(|frame| split_prefix(frame).is_some_and(|(found, _)| found == tag));
    if let Some(frame) = target.and_then(|index| frames.get_mut(index)) {
        for (step, byte) in value.to_le_bytes().into_iter().enumerate() {
            if let Some(slot) = frame.get_mut(offset.saturating_add(8).saturating_add(step)) {
                *slot = byte;
            }
        }
    }
}

fn flip_params(rng: &mut Rng, params: &mut [u8; 32]) {
    let at = rng.pick(params.len());
    let bit = 1_u8 << rng.pick(8);
    if let Some(byte) = params.get_mut(at) {
        *byte ^= bit;
    }
}
