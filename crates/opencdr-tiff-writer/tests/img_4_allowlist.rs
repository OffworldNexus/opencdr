//! IMG-4 (metadata is opt-in and minimal): every directory of every output carries exactly the tags the writer may write,
//! for every layout and both compressions. The allow-list is the trust gate's TC4 set (ADR-0002 decision 6): tags 256 to
//! 279, plus 338 (ExtraSamples, unassociated alpha) for an alpha layout. The differential walks every IFD with the
//! testkit's reader and fails on any other tag, any missing tag, or any Software, DateTime or Artist entry.

mod common;

use common::{
    Compression, TestResult, WriterLimits, document, encode_document, ensure, ir_gen, tiff,
    write_pages,
};
use opencdr_ir::Layout;

/// The tags every directory must carry (TC4).
const REQUIRED: [u16; 9] = [256, 257, 258, 259, 262, 273, 277, 278, 279];

/// Tags a writer of metadata would add: software, dates, artists, resolutions, predictors, sample formats, Exif and GPS
/// pointers. None may appear in any output.
const FORBIDDEN: [u16; 12] = [
    282, 283, 296, 305, 306, 315, 317, 339, 34665, 34853, 34675, 33432,
];

#[test]
fn img_4_every_ifd_carries_only_the_allow_listed_tags() -> TestResult {
    let mut directories = 0_usize;
    for layout in ir_gen::LAYOUTS {
        let alpha = matches!(
            layout,
            Layout::Rgba8 | Layout::Rgba16 | Layout::GrayAlpha8 | Layout::GrayAlpha16
        );
        let doc = document(layout, &[(4, 3), (2, 9)], 4_000 + directories as u64)?;
        let outputs = [
            write_pages(&doc, Compression::None, WriterLimits::default())
                .map_err(|error| format!("the raw writer refused valid pages: {error:?}"))?,
            encode_document(&doc)?,
        ];
        for tiff_bytes in &outputs {
            for ifd in tiff::walk(tiff_bytes)? {
                let tags = ifd.tags();
                for tag in &tags {
                    let listed = REQUIRED.contains(tag) || (alpha && *tag == 338);
                    ensure(
                        listed,
                        format!("{layout:?}: tag {tag} is outside the allow-list"),
                    )?;
                }
                for tag in REQUIRED {
                    ensure(
                        tags.contains(&tag),
                        format!("{layout:?}: the directory lacks tag {tag}"),
                    )?;
                }
                ensure(
                    tags.windows(2).all(|pair| pair[0] < pair[1]),
                    format!("{layout:?}: the tags are not in ascending order"),
                )?;
                for tag in FORBIDDEN {
                    ensure(
                        !tags.contains(&tag),
                        format!("{layout:?}: forbidden tag {tag} is present"),
                    )?;
                }
                let photometric = ifd.entry(262).map(|entry| entry.values.clone());
                let expected = if matches!(
                    layout,
                    Layout::Rgb8 | Layout::Rgba8 | Layout::Rgb16 | Layout::Rgba16
                ) {
                    2
                } else {
                    1
                };
                ensure(
                    photometric.as_deref() == Some(&[expected][..]),
                    format!("{layout:?}: photometric is not {expected}"),
                )?;
                if alpha {
                    let extra = ifd.entry(338).map(|entry| entry.values.clone());
                    ensure(
                        extra.as_deref() == Some(&[2][..]),
                        format!("{layout:?}: ExtraSamples is not unassociated alpha"),
                    )?;
                }
                directories += 1;
            }
        }
    }
    ensure(
        directories == 8 * 2 * 2,
        format!("checked {directories} directories, expected 32"),
    )
}
