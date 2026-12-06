//! IMG-6: empty, short, unrecognised and hostile prefixes never panic. Exhaustive over short prefixes;
//! a fixed-seed sweep over longer ones; concrete boundary expectations at the rule edges.

use opencdr_guest_identify::{FormatId, PREFIX_LEN, identify};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0];
const GIF: &[u8] = b"GIF89a\x01\0";
const WEBP: &[u8] = b"RIFF\x24\0\0\0WEBPVP8 ";
const TIFF: &[u8] = b"II*\0\x08\0\0\0\x02\0";
const CR2: &[u8] = b"II*\0\x10\0\0\0CR\x02\0";
const HEIC: &[u8] = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
const SVG: &[u8] = b"<?xml version=\"1.0\"?>\n<!DOCTYPE svg>\n<svg>";
/// Seeds the sweep starts from, so the rules are reached, not only the empty case.
const SEEDS: [&[u8]; 8] = [PNG, JPEG, GIF, WEBP, TIFF, CR2, HEIC, SVG];

/// A fixed-seed xorshift64* stream: the same sweep on every run, with no third-party crate.
struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn byte(&mut self) -> u8 {
        u8::try_from(self.next() & 0xFF).unwrap_or(0)
    }

    /// A value in `0..n`, for `n` that is never zero here.
    fn below(&mut self, n: usize) -> usize {
        let modulus = u64::try_from(n).unwrap_or(1).max(1);
        usize::try_from(self.next().checked_rem(modulus).unwrap_or(0)).unwrap_or(0)
    }
}

/// An `ftyp` box whose size field is `size`, with major brand `heic` and six more bytes after it.
fn heic_box_with_size(size: u32) -> Vec<u8> {
    let mut bytes = size.to_be_bytes().to_vec();
    bytes.extend_from_slice(b"ftypheic\0\0\0\0");
    bytes
}

#[test]
fn img_6_every_one_and_two_byte_prefix_is_identified_without_a_panic() {
    for first in 0..=255_u8 {
        let _ = identify(&[first]);
        for second in 0..=255_u8 {
            let _ = identify(&[first, second]);
        }
    }
}

#[test]
fn img_6_random_prefixes_never_panic_and_only_the_first_256_bytes_count() {
    let mut rng = Xorshift(0x0C0D_1D00_5EED_0006);
    for _ in 0..100_000 {
        let length = rng.below(PREFIX_LEN.saturating_add(45));
        let mut bytes = Vec::with_capacity(length);
        if rng.below(2) == 0
            && let Some(seed) = SEEDS.get(rng.below(SEEDS.len()))
        {
            bytes.extend_from_slice(seed);
        }
        while bytes.len() < length {
            bytes.push(rng.byte());
        }
        bytes.truncate(length);
        let _ = identify(&bytes);
        if let Some(head) = bytes.get(..PREFIX_LEN) {
            assert_eq!(identify(&bytes), identify(head));
        }
    }
}

#[test]
fn img_6_every_truncation_of_a_magic_prefix_is_identified_without_a_panic() {
    for full in SEEDS {
        for end in 0..=full.len() {
            if let Some(part) = full.get(..end) {
                let _ = identify(part);
            }
        }
    }
    // The PNG signature is eight bytes: seven of them name nothing.
    assert_eq!(PNG.get(..7).map(identify), Some(None));
}

#[test]
fn img_6_boundary_prefixes_name_exactly_what_the_rules_say() {
    // WebP needs `RIFF`, four size bytes and `WEBP`: twelve bytes, not eleven.
    assert_eq!(identify(WEBP), Some(FormatId::Webp));
    assert_eq!(identify(WEBP.get(..11).unwrap_or_default()), None);
    assert_eq!(identify(b"RIFF\x24\0\0\0WAVE"), None);

    // JPEG is the three bytes `FF D8 FF`; two of them name nothing.
    assert_eq!(identify(&[0xFF, 0xD8]), None);
    assert_eq!(identify(&[0xFF, 0xD8, 0xFF]), Some(FormatId::Jpeg));

    // The ISOBMFF box needs a size of at least 16; the major brand sits at offset 8 and must be
    // inside the prefix.
    assert_eq!(identify(&heic_box_with_size(16)), Some(FormatId::Heic));
    assert_eq!(identify(&heic_box_with_size(15)), None);
    assert_eq!(identify(&heic_box_with_size(1)), None);
    assert_eq!(identify(&heic_box_with_size(0)), None);
    assert_eq!(
        identify(heic_box_with_size(16).get(..11).unwrap_or_default()),
        None
    );
}

#[test]
fn img_6_empty_short_and_unrecognised_input_gives_no_id() {
    assert_eq!(identify(&[]), None);
    assert_eq!(identify(b"\x89PNG"), None);
    assert_eq!(identify(b"GIF8"), None);
    assert_eq!(identify(b"hello, plain text"), None);
    assert_eq!(identify(b"\0\0\0\x18ftyp"), None);
    assert_eq!(identify(b"<html><body>"), None);
    assert_eq!(identify(&[0_u8; PREFIX_LEN]), None);
    assert_eq!(identify(&[0xFF_u8; 300]), None);
}
