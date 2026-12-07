//! RES-3: the resource model is plain data and evaluates without invented constants. A constant no measurement has
//! supplied is reported, never assumed; the IR byte total agrees with the real writer; band terms stay flat in height;
//! and an overflow is an error, never a wrap or a panic. Unit values in these tests check the shape of formulas.
//! They are not measurements.

use opencdr_core::Orientation;
use opencdr_ir::{AnimFrame, ColorSpace, Document, Layout, Page, serialise};
use opencdr_policy::resource::{
    Calibration, Constant, DocFeatures, Env, ModelError, PageFeatures, Quantity, RATIO_SCALE,
    RateTable, evaluate, png_model, tiff_encode_model, tiff_pixel_budget,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn document(pages: Vec<PageFeatures>, layout: Layout, interlaced: bool) -> DocFeatures {
    DocFeatures {
        input_bytes: 0,
        metadata_bytes: 0,
        in_layout: layout,
        out_layout: layout,
        interlaced,
        pages,
    }
}

fn page(width: u32, height: u32, frames: u32) -> PageFeatures {
    PageFeatures {
        in_width: width,
        in_height: height,
        width,
        height,
        frames,
    }
}

/// Every constant and every rate cell set to one: a shape check, not a measurement.
fn unit_calibration() -> Calibration {
    let ones = [[RATIO_SCALE; 8]; 8];
    Constant::ALL
        .into_iter()
        .fold(Calibration::unmeasured(), |calibration, constant| {
            calibration.with(constant, RATIO_SCALE)
        })
        .with_table(RateTable::Decode, ones)
        .with_table(RateTable::Encode, ones)
}

fn formulas(orientation: Orientation) -> Vec<String> {
    png_model(orientation)
        .iter()
        .map(|term| term.formula())
        .collect()
}

#[test]
fn res_3_png_decoder_reports_the_first_constant_it_needs_and_invents_none() -> TestResult {
    let doc = document(vec![page(100, 10, 1)], Layout::Rgb8, false);
    let calibration = Calibration::unmeasured();
    let env = Env {
        doc: &doc,
        calibration: &calibration,
    };
    match evaluate(
        &png_model(Orientation::Normal),
        Quantity::DecoderMemory,
        &env,
    ) {
        Err(ModelError::Unmeasured(constant)) => assert_eq!(constant.symbol(), "c_dec"),
        other => return Err(format!("expected an unmeasured constant, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn res_3_host_buffer_needs_no_measurement_and_the_verifier_needs_its_constant() -> TestResult {
    let doc = document(vec![page(100, 10, 1)], Layout::Rgb8, false);
    let unmeasured = Calibration::unmeasured();
    let env = Env {
        doc: &doc,
        calibration: &unmeasured,
    };
    let terms = png_model(Orientation::Normal);
    assert_eq!(evaluate(&terms, Quantity::HostBuffer, &env), Ok(524_296));
    assert_eq!(
        evaluate(&terms, Quantity::VerifierMemory, &env),
        Err(ModelError::Unmeasured(Constant::CVer))
    );
    // Constants are stored at RATIO_SCALE: one byte is RATIO_SCALE units.
    let measured = unmeasured.with(Constant::CVer, 1_048_576 * RATIO_SCALE);
    let env = Env {
        doc: &doc,
        calibration: &measured,
    };
    assert_eq!(
        evaluate(&terms, Quantity::VerifierMemory, &env),
        Ok(1_048_576)
    );
    Ok(())
}

#[test]
fn res_3_ir_bytes_agree_with_the_writer_byte_for_byte() -> TestResult {
    let samples_a = vec![0_u8; 180_000];
    let samples_b = vec![0_u8; 15_000];
    let document_ir = Document {
        metadata: Vec::new(),
        pages: vec![
            Page {
                width: 300,
                height: 200,
                layout: Layout::Rgb8,
                color_space: ColorSpace::Srgb,
                loop_count: 0,
                frames: vec![AnimFrame {
                    delay_ms: 0,
                    samples: samples_a,
                }],
            },
            Page {
                width: 100,
                height: 50,
                layout: Layout::Rgb8,
                color_space: ColorSpace::Srgb,
                loop_count: 0,
                frames: vec![
                    AnimFrame {
                        delay_ms: 0,
                        samples: samples_b.clone(),
                    },
                    AnimFrame {
                        delay_ms: 0,
                        samples: samples_b,
                    },
                ],
            },
        ],
    };
    let written = serialise(&document_ir)?.len();
    let doc = document(
        vec![page(300, 200, 1), page(100, 50, 2)],
        Layout::Rgb8,
        false,
    );
    let calibration = Calibration::unmeasured();
    let env = Env {
        doc: &doc,
        calibration: &calibration,
    };
    let modelled = evaluate(&png_model(Orientation::Normal), Quantity::IrBytes, &env)?;
    // Begin 16, End 8; page A: ImageHeader 36 + one frame (12 + Rows 8 + 180,000);
    // page B: ImageHeader 36 + two frames of (12 + Rows 8 + 15,000).
    assert_eq!(modelled, 210_156);
    assert_eq!(u64::try_from(written)?, modelled);
    Ok(())
}

#[test]
fn res_3_ir_bytes_grow_with_height_and_with_pages() -> TestResult {
    let calibration = Calibration::unmeasured();
    let total = |doc: &DocFeatures| -> Result<u64, ModelError> {
        let env = Env {
            doc,
            calibration: &calibration,
        };
        evaluate(&png_model(Orientation::Normal), Quantity::IrBytes, &env)
    };
    let short = total(&document(vec![page(64, 100, 1)], Layout::Rgb8, false))?;
    let tall = total(&document(vec![page(64, 101, 1)], Layout::Rgb8, false))?;
    let two_pages = total(&document(
        vec![page(64, 100, 1), page(64, 100, 1)],
        Layout::Rgb8,
        false,
    ))?;
    assert!(tall > short);
    assert!(two_pages > short);
    Ok(())
}

#[test]
fn res_3_band_terms_stay_flat_in_height_and_grow_with_width() -> TestResult {
    let calibration = unit_calibration();
    let memory = |doc: &DocFeatures| -> Result<u64, ModelError> {
        let env = Env {
            doc,
            calibration: &calibration,
        };
        evaluate(
            &png_model(Orientation::Normal),
            Quantity::DecoderMemory,
            &env,
        )
    };
    // 100 pixels of RGB at BAND_BYTES: the band holds 1,747 rows, so both heights are taller than one band.
    let tall = memory(&document(vec![page(100, 4_000, 1)], Layout::Rgb8, false))?;
    let taller = memory(&document(vec![page(100, 8_000, 1)], Layout::Rgb8, false))?;
    assert_eq!(tall, taller, "a band taller than the band does not grow");
    // A page shorter than one band: its band is its height times its width, so the width shows directly.
    let narrow_short = memory(&document(vec![page(100, 10, 1)], Layout::Rgb8, false))?;
    let wide_short = memory(&document(vec![page(200, 10, 1)], Layout::Rgb8, false))?;
    assert!(wide_short > narrow_short, "a wider page needs more memory");
    let adam_short = memory(&document(vec![page(100, 10, 1)], Layout::Rgb8, true))?;
    let adam_tall = memory(&document(vec![page(100, 20, 1)], Layout::Rgb8, true))?;
    assert!(adam_tall > adam_short, "Adam7 holds the input's pixels");
    Ok(())
}

#[test]
fn res_3_the_formulas_render_the_adr_text() {
    let decoder = formulas(Orientation::Normal);
    for expected in [
        "c_dec + k_acc × C × W",
        "k_band × band",
        "k_bandin × band_in",
        "k_in × b_in × W_in",
        "adam × k_adam × b_in × P_in",
        "c_enc + k_row × C × W + k_eband × band",
        "c_ver",
        "v0 + v_f × frames_ir + v_b × window",
        "e0 + Σ_p (e_row × H + ENC[in][out] × P)",
    ] {
        assert!(
            decoder.iter().any(|formula| formula == expected),
            "missing {expected:?} in {decoder:?}"
        );
    }
    let fuel = formulas(Orientation::Normal);
    assert!(
        fuel.iter()
            .any(|formula| formula.contains("DEC[in][out] × P_in")),
        "the decoder's fuel reads the rate table per input pixel"
    );
    assert!(
        formulas(Orientation::Rotate90Clockwise)
            .iter()
            .any(|formula| formula == "C × P"),
        "an orientation that needs the fitted page adds C × P"
    );
    assert!(
        !decoder.iter().any(|formula| formula.contains("c_cms")),
        "the PNG path has no colour term"
    );
}

#[test]
fn res_3_the_process_bound_is_the_documented_sum_and_needs_every_term() -> TestResult {
    let bounded = opencdr_policy::Limits {
        max_input_bytes: Some(10),
        max_output_bytes: Some(20),
        max_memory: Some(1_000),
        ..opencdr_policy::Limits::default()
    };
    // 4 x max_memory + max_input_bytes + max_output_bytes + 8 + 524,288.
    assert_eq!(bounded.process_bytes(), Some(528_326));
    let unset = opencdr_policy::Limits {
        max_input_bytes: Some(10),
        ..opencdr_policy::Limits::default()
    };
    assert_eq!(unset.process_bytes(), None);
    Ok(())
}

#[test]
fn res_3_a_quantity_that_overflows_is_an_error_not_a_panic() {
    let mut calibration = unit_calibration();
    calibration = calibration.with_table(RateTable::Encode, [[u64::MAX; 8]; 8]);
    let doc = document(
        vec![page(u32::MAX, u32::MAX, u32::MAX)],
        Layout::Rgb8,
        false,
    );
    let env = Env {
        doc: &doc,
        calibration: &calibration,
    };
    let fuel = evaluate(&png_model(Orientation::Normal), Quantity::FuelEncode, &env);
    assert_eq!(fuel, Err(ModelError::Overflow));
}

/// The TIFF constants are stored at `RATIO_SCALE` like every constant: `real × RATIO_SCALE`.
fn scaled(real: u64) -> u64 {
    RATIO_SCALE.saturating_mul(real)
}

#[test]
fn res_3_the_tiff_pixel_budget_is_the_adr_quotient_and_needs_its_constants() -> TestResult {
    // c_te 1000, k_te 3, k_z 1, C 3, W 100, max_memory 1,000,000: fixed 1000 + 3 × 3 × 100 = 1900, room 998,100, and
    // 998,100 × 100 / (1 × 3 × 100 + 8) = 324,058 pixels.
    let calibration = Calibration::unmeasured()
        .with(Constant::CTiffEncode, scaled(1000))
        .with(Constant::KTiffEncode, scaled(3))
        .with(Constant::KZ, scaled(1));
    let limits = opencdr_policy::Limits {
        max_memory: Some(1_000_000),
        ..opencdr_policy::Limits::default()
    };
    assert_eq!(
        tiff_pixel_budget(&limits, 3, 100, &calibration),
        Ok(Some(324_058))
    );
    let unset = opencdr_policy::Limits::default();
    assert_eq!(tiff_pixel_budget(&unset, 3, 100, &calibration), Ok(None));
    assert_eq!(
        tiff_pixel_budget(&limits, 3, 100, &Calibration::unmeasured()),
        Err(ModelError::Unmeasured(Constant::CTiffEncode))
    );
    Ok(())
}

#[test]
fn res_3_the_tiff_encoder_formula_is_the_adr_expression() {
    let formulas: Vec<String> = tiff_encode_model()
        .iter()
        .map(|term| term.formula())
        .collect();
    assert!(
        formulas.iter().any(|formula| formula
            == "c_te + k_te × C × W + k_z × C × P + 8 × ceil(H / max(1, floor(524288 / (W × C))))"),
        "the TIFF formula renders as {formulas:?}"
    );
}

#[test]
fn res_3_the_tiff_encoder_names_its_first_unmeasured_constant() -> TestResult {
    let doc = document(vec![page(100, 10, 1)], Layout::Rgb8, false);
    let calibration = Calibration::unmeasured();
    let env = Env {
        doc: &doc,
        calibration: &calibration,
    };
    match evaluate(&tiff_encode_model(), Quantity::EncoderMemory, &env) {
        Err(ModelError::Unmeasured(constant)) => assert_eq!(constant.symbol(), "c_te"),
        other => return Err(format!("expected an unmeasured constant, got {other:?}").into()),
    }
    Ok(())
}

#[test]
fn res_3_the_tiff_encoder_memory_is_the_largest_page_not_a_sum_over_pages() -> TestResult {
    let calibration = unit_calibration();
    let memory = |pages: Vec<PageFeatures>| -> Result<u64, ModelError> {
        let doc = document(pages, Layout::Rgb8, false);
        let env = Env {
            doc: &doc,
            calibration: &calibration,
        };
        evaluate(&tiff_encode_model(), Quantity::EncoderMemory, &env)
    };
    let one = memory(vec![page(100, 10, 1)])?;
    let two = memory(vec![page(100, 10, 1), page(100, 10, 1)])?;
    assert_eq!(
        one, two,
        "a page's strips are released before the next page"
    );
    Ok(())
}
