//! IMG-5 (pages are kept, never dropped): a multi-page document comes out with every page, in order, and a chain of 5,000
//! pages reads back page by page in tifffile and Pillow.

mod common;

use common::{
    Compression, TestResult, WriterLimits, assert_reads_back, document, encode_document, ensure,
    oracle_case, oracle_check, tiff, write_pages,
};
use opencdr_ir::Layout;

#[test]
fn img_5_a_document_keeps_every_page_in_order_through_the_encoder() -> TestResult {
    let doc = document(Layout::Gray16, &[(9, 4), (1, 300), (33, 2), (8, 8)], 5_001)?;
    let tiff = encode_document(&doc)?;
    assert_reads_back(&tiff, &doc)?;
    let raw = write_pages(&doc, Compression::None, WriterLimits::default())
        .map_err(|error| format!("the raw writer refused valid pages: {error:?}"))?;
    assert_reads_back(&raw, &doc)?;
    oracle_check(
        "img_5_pages",
        &[oracle_case(tiff, &doc), oracle_case(raw, &doc)],
    )
}

#[test]
fn img_5_a_chain_of_5000_pages_reads_back_in_tifffile_and_pillow() -> TestResult {
    let sizes = vec![(3_u32, 2_u32); 5_000];
    let doc = document(Layout::Gray8, &sizes, 5_002)?;
    let tiff = encode_document(&doc)?;
    let ifds = tiff::walk(&tiff)?;
    ensure(
        ifds.len() == 5_000,
        format!("the chain holds {} directories, not 5000", ifds.len()),
    )?;
    assert_reads_back(&tiff, &doc)?;
    oracle_check("img_5_chain", &[oracle_case(tiff, &doc)])
}
