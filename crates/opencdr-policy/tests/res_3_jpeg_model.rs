//! RES-3 on the JPEG encoder's term (ADR-0003 decision 3, `encoder_memory`, baseline JPEG): the formula is the ADR's
//! `c_je + k_je × W`, a constant names itself until a measurement supplies it, the largest page is taken rather than a sum,
//! and the height never shows. The measured values are checked by the host's measurement test
//! (`crates/opencdr-host/tests/res_3_jpeg_encoder_memory.rs`), so these tests hold for any value.

use opencdr_ir::Layout;
use opencdr_policy::resource::{
    Calibration, Constant, DocFeatures, Env, ModelError, PageFeatures, Quantity, evaluate,
    jpeg_encode_model,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn page(width: u32, height: u32, frames: u32) -> PageFeatures {
    PageFeatures {
        in_width: width,
        in_height: height,
        width,
        height,
        frames,
    }
}

fn document(pages: Vec<PageFeatures>, layout: Layout) -> DocFeatures {
    DocFeatures {
        input_bytes: 0,
        metadata_bytes: 0,
        in_layout: layout,
        out_layout: layout,
        interlaced: false,
        pages,
    }
}

/// The encoder memory of `pages` under `calibration`.
fn encoder_memory(pages: Vec<PageFeatures>, calibration: &Calibration) -> Result<u64, ModelError> {
    let doc = document(pages, Layout::Rgb8);
    let env = Env {
        doc: &doc,
        calibration,
    };
    evaluate(&jpeg_encode_model(), Quantity::EncoderMemory, &env)
}

/// A calibration with both JPEG constants at `unit`, a shape check and not a measurement.
fn unit_calibration(unit: u64) -> Calibration {
    Calibration::unmeasured()
        .with(Constant::CJpegEncode, unit)
        .with(Constant::KJpegEncode, unit)
}

#[test]
fn res_3_the_jpeg_encoder_formula_is_the_adr_expression() {
    let formulas: Vec<String> = jpeg_encode_model()
        .iter()
        .map(|term| term.formula())
        .collect();
    assert!(
        formulas.iter().any(|formula| formula == "c_je + k_je × W"),
        "the JPEG formula renders as {formulas:?}"
    );
}

#[test]
fn res_3_the_jpeg_encoder_names_its_first_unmeasured_constant() -> TestResult {
    match encoder_memory(vec![page(100, 10, 1)], &Calibration::unmeasured()) {
        Err(ModelError::Unmeasured(constant)) => {
            assert_eq!(constant.symbol(), "c_je");
            Ok(())
        }
        other => Err(format!("expected an unmeasured constant, got {other:?}").into()),
    }
}

#[test]
fn res_3_the_jpeg_encoder_memory_is_the_largest_page_not_a_sum_over_pages() -> TestResult {
    let calibration = unit_calibration(1 << 16);
    let one = encoder_memory(vec![page(100, 10, 1)], &calibration)?;
    let two = encoder_memory(vec![page(100, 10, 1), page(100, 10, 1)], &calibration)?;
    assert_eq!(
        one, two,
        "a page's MCU rows are released before the next page"
    );
    Ok(())
}

#[test]
fn res_3_the_jpeg_encoder_memory_does_not_show_the_height() -> TestResult {
    // One MCU row is held, whatever the height: a tall and a short page of one width cost the same.
    let calibration = unit_calibration(1 << 16);
    let short = encoder_memory(vec![page(4096, 16, 1)], &calibration)?;
    let tall = encoder_memory(vec![page(4096, 65_535, 1)], &calibration)?;
    assert_eq!(short, tall, "the encoder's memory is flat in the height");
    Ok(())
}

#[test]
fn res_3_the_jpeg_encoder_memory_grows_with_the_width_only() -> TestResult {
    let calibration = unit_calibration(1 << 16);
    let narrow = encoder_memory(vec![page(64, 10, 1)], &calibration)?;
    let wide = encoder_memory(vec![page(65_535, 10, 1)], &calibration)?;
    assert!(
        wide > narrow,
        "the memory must grow with the width: {narrow} for 64, {wide} for 65,535"
    );
    Ok(())
}
