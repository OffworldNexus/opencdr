//! Precedence group 2: an ISOBMFF `ftyp` box at offset 4 (design §4.3). The major brand (offset 8)
//! and the compatible brands (from offset 16, up to the box end or byte 256) are read as one set.

use opencdr_core::FormatId;

use crate::bytes::at;
use crate::rule::PREFIX_LEN;

/// The smallest `ftyp` box: size, type, major brand and minor version.
const MIN_BOX: u32 = 16;
const HEIC_BRANDS: [&[u8]; 6] = [b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx"];

/// The format named by an `ftyp` box's brands, or `None`. Checked in the table's order: AVIF,
/// HEIC, CR3, HEIF.
pub(crate) fn match_isobmff(bytes: &[u8]) -> Option<FormatId> {
    if !at(bytes, 4, b"ftyp") {
        return None;
    }
    let head: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    let size = u32::from_be_bytes(head);
    if size < MIN_BOX {
        return None;
    }
    let box_end = usize::try_from(size).unwrap_or(usize::MAX).min(PREFIX_LEN);
    let brands = Brands {
        bytes,
        end: box_end,
    };
    if brands.has(b"avif") || brands.has(b"avis") {
        Some(FormatId::Avif)
    } else if HEIC_BRANDS.iter().any(|brand| brands.has(brand)) {
        Some(FormatId::Heic)
    } else if brands.has(b"crx ") {
        Some(FormatId::Cr3)
    } else if brands.has(b"mif1") || brands.has(b"msf1") {
        Some(FormatId::Heif)
    } else {
        None
    }
}

/// The brands of one `ftyp` box that lie inside both the box and the prefix.
struct Brands<'a> {
    bytes: &'a [u8],
    end: usize,
}

impl Brands<'_> {
    /// Whether `brand` is the major brand or one of the compatible brands. The compatible brands
    /// start at 16 and are read in 4-byte steps while a whole brand still fits before `end`.
    fn has(&self, brand: &[u8]) -> bool {
        at(self.bytes, 8, brand)
            || (16..self.end.saturating_sub(3))
                .step_by(4)
                .any(|offset| at(self.bytes, offset, brand))
    }
}
