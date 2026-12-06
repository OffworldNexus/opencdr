//! IMG-11: a recognised but unsupported format is named by its own id, never reported as unknown.
//! Every id the identify guest returns is a row of the policy's format table (the dev-only cross-check).

use opencdr_guest_identify::{FormatId, identify};
use opencdr_policy::{FORMAT_TABLE, row_for_id};

/// An ISOBMFF `ftyp` box: size, `ftyp`, the major brand, a zero minor version and the compatible
/// brands.
fn ftyp(major: &[u8; 4], compatible: &[&[u8; 4]]) -> Vec<u8> {
    let brands = u32::try_from(compatible.len()).unwrap_or(0);
    let size = brands.saturating_mul(4).saturating_add(16);
    let mut bytes = size.to_be_bytes().to_vec();
    bytes.extend_from_slice(b"ftyp");
    bytes.extend_from_slice(major);
    bytes.extend_from_slice(&[0, 0, 0, 0]);
    for brand in compatible {
        bytes.extend_from_slice(*brand);
    }
    bytes
}

/// One sample per recognised row, with the id and the row name it must give.
fn samples() -> Vec<(Vec<u8>, FormatId, &'static str)> {
    vec![
        (
            b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(),
            FormatId::Png,
            "png",
        ),
        (
            vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10],
            FormatId::Jpeg,
            "jpeg",
        ),
        (b"GIF89a\x01\0".to_vec(), FormatId::Gif, "gif"),
        (b"RIFF\x24\0\0\0WEBPVP8 ".to_vec(), FormatId::Webp, "webp"),
        (b"BM\x36\0\0\0".to_vec(), FormatId::Bmp, "bmp"),
        (b"II*\0\x08\0\0\0".to_vec(), FormatId::Tiff, "tiff"),
        (b"MM\0*\0\0\0\x08".to_vec(), FormatId::Tiff, "tiff"),
        (ftyp(b"heic", &[b"mif1"]), FormatId::Heic, "heic"),
        (ftyp(b"mif1", &[b"heif"]), FormatId::Heif, "heif"),
        (ftyp(b"avif", &[b"mif1"]), FormatId::Avif, "avif"),
        (
            b"\x00\x00\x00\x0CjP  \r\n\x87\n".to_vec(),
            FormatId::Jpeg2000,
            "jpeg2000",
        ),
        (
            vec![0xFF, 0x4F, 0xFF, 0x51, 0x00],
            FormatId::Jpeg2000,
            "jpeg2000",
        ),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
            FormatId::Svg,
            "svg",
        ),
        (b"II*\0\x10\0\0\0CR\x02\0".to_vec(), FormatId::Cr2, "cr2"),
        (b"II\x1A\0\0\0HEAPCCDR".to_vec(), FormatId::Crw, "crw"),
        (ftyp(b"crx ", &[b"crx "]), FormatId::Cr3, "cr3"),
        (b"IIRO\x08\0\0\0".to_vec(), FormatId::Orf, "orf"),
        (b"IISR\x08\0\0\0".to_vec(), FormatId::Orf, "orf"),
        (b"MMOR\0\0\0\x08".to_vec(), FormatId::Orf, "orf"),
        (b"IIU\0\x18\0\0\0".to_vec(), FormatId::Rw2, "rw2"),
        (b"FUJIFILMCCD-RAW 0201".to_vec(), FormatId::Raf, "raf"),
        (b"\0MRM\0\0\0\x08".to_vec(), FormatId::Mrw, "mrw"),
        (b"FOVb\0\0\0\x02".to_vec(), FormatId::X3f, "x3f"),
    ]
}

#[test]
fn img_11_every_recognised_format_gives_its_own_id_and_table_row() -> Result<(), String> {
    for (bytes, expected, name) in samples() {
        assert_eq!(identify(&bytes), Some(expected), "{name}");
        let row = row_for_id(u64::from(expected.code())).ok_or(name)?;
        assert_eq!(row.name, name);
    }
    Ok(())
}

#[test]
fn img_11_the_guest_covers_every_row_of_the_table_but_raw() {
    let reached: Vec<FormatId> = samples().into_iter().map(|(_, id, _)| id).collect();
    for id in FormatId::ALL {
        if id != FormatId::Raw {
            assert!(reached.contains(&id), "no sample reaches {id:?}");
        }
    }
    assert_eq!(FORMAT_TABLE.len(), FormatId::ALL.len());
    for row in FORMAT_TABLE {
        assert!(FormatId::from_u64(u64::from(row.id)).is_some());
    }
}

#[test]
fn img_11_raw_is_reported_by_the_tiff_decoder_and_no_prefix_rule() {
    for (bytes, _, _) in samples() {
        assert_ne!(identify(&bytes), Some(FormatId::Raw));
    }
    // A TIFF-based RAW has a plain TIFF header: it is routed as TIFF, not missed.
    let dng = b"II*\0\x08\0\0\0\x02\0\x0C\x01DNGVersion";
    assert_eq!(identify(dng), Some(FormatId::Tiff));
}

#[test]
fn img_11_svg_prologue_cases_follow_the_token_scan() {
    let long_comment = [&b"<!--"[..], &[b'a'; 300][..], &b"--><svg>"[..]].concat();
    let cases: Vec<(Vec<u8>, Option<FormatId>)> =
        vec![
        (b"<svg>".to_vec(), Some(FormatId::Svg)),
        (b"<svg ".to_vec(), Some(FormatId::Svg)),
        (b"<svg/>".to_vec(), Some(FormatId::Svg)),
        (b"<svg:svg".to_vec(), Some(FormatId::Svg)),
        (b"<svg".to_vec(), None),
        (b"<svgx>".to_vec(), None),
        (b"<SVG>".to_vec(), None),
        (b"\xEF\xBB\xBF<svg\n".to_vec(), Some(FormatId::Svg)),
        (b"  \r\n\t<svg>".to_vec(), Some(FormatId::Svg)),
        (b"<?xml version=\"1.0\"?>\n<svg>".to_vec(), Some(FormatId::Svg)),
        (b"<?xml?><svg>".to_vec(), Some(FormatId::Svg)),
        (b"<?xml-stylesheet href=\"a\"?><svg>".to_vec(), None),
        (b"<!-- Generator: Editor -->\n<svg>".to_vec(), Some(FormatId::Svg)),
        (b"<!-- never closed <svg>".to_vec(), None),
        (
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE svg PUBLIC \"-//W3C\">\n<svg>"
                .to_vec(),
            Some(FormatId::Svg),
        ),
        (b"<!DOCTYPE svg>".to_vec(), Some(FormatId::Svg)),
        (b"<!DOCTYPE svg[".to_vec(), Some(FormatId::Svg)),
        (b"<!DOCTYPEsvg>".to_vec(), None),
        (b"<!DOCTYPE svgx>".to_vec(), None),
        (b"<!DOCTYPE html>".to_vec(), None),
        (b"<!doctype svg>".to_vec(), None),
        (b"<html><svg>".to_vec(), None),
        (b"<?xml version=\"1.0\"?>\n<html>".to_vec(), None),
        (long_comment, None),
        (vec![0xFF, 0xFE, b'<', 0, b's', 0], None),
        (vec![0x1F, 0x8B, 0x08, 0x00], None),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            identify(&bytes),
            expected,
            "{:?}",
            String::from_utf8_lossy(&bytes)
        );
    }
}

#[test]
fn img_11_isobmff_brands_are_read_as_a_set_in_table_order() {
    // AVIF is tested before HEIC, HEIC before CR3, CR3 before HEIF.
    assert_eq!(identify(&ftyp(b"mif1", &[b"avis"])), Some(FormatId::Avif));
    assert_eq!(identify(&ftyp(b"avif", &[b"heic"])), Some(FormatId::Avif));
    assert_eq!(identify(&ftyp(b"heic", &[b"avif"])), Some(FormatId::Avif));
    assert_eq!(identify(&ftyp(b"mif1", &[b"hevx"])), Some(FormatId::Heic));
    assert_eq!(identify(&ftyp(b"mif1", &[b"crx "])), Some(FormatId::Cr3));
    assert_eq!(identify(&ftyp(b"msf1", &[])), Some(FormatId::Heif));
    assert_eq!(identify(&ftyp(b"jp2 ", &[])), None);
    assert_eq!(identify(&ftyp(b"mp41", &[b"isom"])), None);
}

#[test]
fn img_11_brands_outside_the_box_or_the_prefix_do_not_count() {
    // A 16-byte box: an `avif` brand right after it is outside the box, so the major `mif1` names HEIF.
    let mut past_box = ftyp(b"mif1", &[]);
    past_box.extend_from_slice(b"avif");
    assert_eq!(identify(&past_box), Some(FormatId::Heif));

    // A 300-byte box whose compatible brands run past byte 256: the `avif` at 256 is never read.
    let mut long = 300_u32.to_be_bytes().to_vec();
    long.extend_from_slice(b"ftypmif1\0\0\0\0");
    while long.len() < 256 {
        long.extend_from_slice(b"zzzz");
    }
    long.truncate(256);
    long.extend_from_slice(b"avif");
    assert_eq!(identify(&long), Some(FormatId::Heif));
}

#[test]
fn img_11_polyglots_route_by_precedence_group_then_table_order() {
    // CR2 is a TIFF with `CR\x02` at 8: CR2 wins over TIFF.
    assert_eq!(identify(b"II*\0\x08\0\0\0CR\x02\0"), Some(FormatId::Cr2));
    // Group 1 (a TIFF header) wins over group 2 (an `ftyp` box at offset 4).
    assert_eq!(identify(b"II*\0ftypheic\0\0\0\0"), Some(FormatId::Tiff));
    // Group 1 wins over the SVG prologue (group 3).
    assert_eq!(identify(b"BM<svg>"), Some(FormatId::Bmp));
    // A RIFF file that is not WebP is not an image this guest names.
    assert_eq!(identify(b"RIFF\x24\0\0\0WAVEfmt "), None);
}
