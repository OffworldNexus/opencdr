//! IMG-1 (a clean image out is well-formed and matches its pixels): every layout, raw and Deflate, one and three pages,
//! and multi-strip pages, read back by two independent readers (the testkit's walker and the batch oracle: tifffile for
//! every layout, Pillow for the 8-bit layouts and gray 16-bit) to exactly the IR's samples.

mod common;

use common::{
    Compression, TestResult, WriterLimits, assert_reads_back, document, encode_document, ensure,
    ir_gen, oracle_case, oracle_check, tiff, write_pages,
};
use opencdr_ir::Layout;

/// The compression tag each mode must carry on every page.
fn tag_of(compression: Compression) -> u16 {
    match compression {
        Compression::None => 1,
        Compression::Deflate => 8,
    }
}

/// The output of `doc` in `compression`: the raw writer, or the IR-fed encoder (which is always Deflate).
fn write(doc: &opencdr_ir::Document, compression: Compression) -> Result<Vec<u8>, String> {
    match compression {
        Compression::None => write_pages(doc, Compression::None, WriterLimits::default())
            .map_err(|error| format!("the raw writer refused valid pages: {error:?}")),
        Compression::Deflate => encode_document(doc),
    }
}

#[test]
fn img_1_every_layout_round_trips_raw_and_deflate_with_one_and_three_pages() -> TestResult {
    let one: &[(u32, u32)] = &[(17, 9)];
    let three: &[(u32, u32)] = &[(17, 9), (1, 1), (5, 300)];
    let mut cases = Vec::new();
    let mut seed = 1_000_u64;
    for layout in ir_gen::LAYOUTS {
        for sizes in [one, three] {
            seed += 1;
            let doc = document(layout, sizes, seed)?;
            for compression in [Compression::None, Compression::Deflate] {
                let tiff = write(&doc, compression)?;
                assert_reads_back(&tiff, &doc)?;
                let decoded = tiff::decode_pages(&tiff)?;
                ensure(
                    decoded
                        .iter()
                        .all(|page| page.compression == tag_of(compression)),
                    format!("{layout:?}: a page carries the wrong compression tag"),
                )?;
                cases.push(oracle_case(tiff, &doc));
            }
        }
    }
    oracle_check("img_1_layouts", &cases)
}

#[test]
fn img_1_the_oracle_refuses_a_page_whose_samples_differ() -> TestResult {
    // The negative control of the batch oracle: the same file, with one expected sample changed, must not pass.
    let doc = document(Layout::Rgba16, &[(5, 4)], 1_500)?;
    let tiff = encode_document(&doc)?;
    let mut case = oracle_case(tiff, &doc);
    let page = case.pages.first_mut().ok_or("the case has no page")?;
    let first = page.raw.first_mut().ok_or("the page has no sample")?;
    *first = first.wrapping_add(1);
    ensure(
        oracle_check("img_1_negative", &[case]).is_err(),
        "the oracle accepted a page whose samples differ from the file",
    )
}

#[test]
fn img_1_multi_strip_pages_round_trip_raw_and_deflate() -> TestResult {
    // An RGB8 row is 9,000 bytes, so a band holds 58 rows and a 200-row page has four strips. An RGBA16 row is 12,000
    // bytes (43 rows a band): 120 rows make three strips.
    let shapes = [
        (Layout::Rgb8, 3_000_u32, 200_u32),
        (Layout::Rgba16, 1_500, 120),
    ];
    let mut cases = Vec::new();
    for (index, (layout, width, height)) in shapes.into_iter().enumerate() {
        let doc = document(layout, &[(width, height), (width, 7)], 2_000 + index as u64)?;
        for compression in [Compression::None, Compression::Deflate] {
            let tiff = write(&doc, compression)?;
            assert_reads_back(&tiff, &doc)?;
            let ifds = tiff::walk(&tiff)?;
            let strips = ifds
                .first()
                .and_then(|ifd| ifd.entry(273))
                .map_or(0, |entry| entry.values.len());
            ensure(
                strips > 1,
                format!("{layout:?}: a multi-strip page has {strips} strip"),
            )?;
            cases.push(oracle_case(tiff, &doc));
        }
    }
    oracle_check("img_1_strips", &cases)
}
