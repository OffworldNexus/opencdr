//! Precedence group 1: magic numbers at offset 0 (design §4.3). The rows are disjoint except CR2 and
//! TIFF (a CR2 is a TIFF with `CR\x02` at 8), so CR2 is tested before TIFF.

use opencdr_core::FormatId;

use crate::bytes::at;

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];
const JP2_SIGNATURE: &[u8] = &[
    0x00, 0x00, 0x00, 0x0C, b'j', b'P', b' ', b' ', 0x0D, 0x0A, 0x87, 0x0A,
];
const J2K_CODESTREAM: &[u8] = &[0xFF, 0x4F, 0xFF, 0x51];
const TIFF_LITTLE: &[u8] = b"II*\0";
const TIFF_BIG: &[u8] = b"MM\0*";

/// The format named by an offset-0 magic number, or `None`.
pub(crate) fn match_magic(bytes: &[u8]) -> Option<FormatId> {
    if at(bytes, 0, PNG) {
        return Some(FormatId::Png);
    }
    if at(bytes, 0, JPEG) {
        return Some(FormatId::Jpeg);
    }
    if at(bytes, 0, b"GIF87a") || at(bytes, 0, b"GIF89a") {
        return Some(FormatId::Gif);
    }
    if at(bytes, 0, b"RIFF") && at(bytes, 8, b"WEBP") {
        return Some(FormatId::Webp);
    }
    if at(bytes, 0, b"BM") {
        return Some(FormatId::Bmp);
    }
    if at(bytes, 0, JP2_SIGNATURE) || at(bytes, 0, J2K_CODESTREAM) {
        return Some(FormatId::Jpeg2000);
    }
    if at(bytes, 0, TIFF_LITTLE) && at(bytes, 8, b"CR\x02") {
        return Some(FormatId::Cr2);
    }
    if at(bytes, 0, b"II\x1A\0\0\0") && at(bytes, 6, b"HEAPCCDR") {
        return Some(FormatId::Crw);
    }
    if at(bytes, 0, b"IIRO") || at(bytes, 0, b"IISR") || at(bytes, 0, b"MMOR") {
        return Some(FormatId::Orf);
    }
    if at(bytes, 0, b"IIU\0") {
        return Some(FormatId::Rw2);
    }
    if at(bytes, 0, b"FUJIFILMCCD-RAW") {
        return Some(FormatId::Raf);
    }
    if at(bytes, 0, b"\0MRM") {
        return Some(FormatId::Mrw);
    }
    if at(bytes, 0, b"FOVb") {
        return Some(FormatId::X3f);
    }
    if at(bytes, 0, TIFF_LITTLE) || at(bytes, 0, TIFF_BIG) {
        return Some(FormatId::Tiff);
    }
    None
}
