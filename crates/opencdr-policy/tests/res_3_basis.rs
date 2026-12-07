//! RES-3 (basis): the PNG model is linear in its constants, and its basis is exactly that linear form. Each quantity
//! equals its fixed part plus the sum of every constant times its column, under twenty pseudo-random calibrations.
//! The calibrations are test values that check the algebra, not measurements.

use std::collections::HashMap;

use opencdr_ir::Layout;
use opencdr_policy::resource::{
    Calibration, Constant, LAYOUTS, PngShape, Quantity, RATIO_SCALE, RateTable, png_basis,
    png_value, rate_column,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn shape() -> PngShape {
    PngShape {
        in_width: 4_000,
        in_height: 30_000,
        width: 2_000,
        height: 15_000,
        in_layout: Layout::Rgba8,
        out_layout: Layout::Rgb8,
        interlaced: true,
        file_bytes: 9_000,
    }
}

/// A deterministic pseudo-random value below 1,000 (a small linear congruential generator).
fn next(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 33).wrapping_rem(1_000)
}

#[test]
fn res_3_the_basis_is_the_model_on_twenty_random_calibrations() -> TestResult {
    let shape = shape();
    let rows = png_basis(&shape)?;
    let mut state: u64 = 0x5eed_0033;
    for _ in 0..20 {
        let mut values: HashMap<String, u64> = HashMap::new();
        let mut calibration = Calibration::zeroed();
        for constant in Constant::ALL {
            let value = next(&mut state);
            values.insert(constant.symbol().to_owned(), value);
            calibration = calibration.with(constant, value);
        }
        let mut decode = [[0; 8]; 8];
        let mut encode = [[0; 8]; 8];
        for (table_index, input) in LAYOUTS.into_iter().enumerate() {
            for (output_index, output) in LAYOUTS.into_iter().enumerate() {
                let decode_value = next(&mut state);
                let encode_value = next(&mut state);
                values.insert(rate_column(RateTable::Decode, input, output), decode_value);
                values.insert(rate_column(RateTable::Encode, input, output), encode_value);
                if let Some(cell) = decode
                    .get_mut(table_index)
                    .and_then(|row| row.get_mut(output_index))
                {
                    *cell = decode_value;
                }
                if let Some(cell) = encode
                    .get_mut(table_index)
                    .and_then(|row| row.get_mut(output_index))
                {
                    *cell = encode_value;
                }
            }
        }
        calibration = calibration
            .with_table(RateTable::Decode, decode)
            .with_table(RateTable::Encode, encode);
        for quantity in Quantity::ALL {
            let modelled = u128::from(png_value(&shape, quantity, &calibration)?);
            let row = rows
                .iter()
                .find(|row| row.quantity == quantity)
                .ok_or("no basis row for the quantity")?;
            let mut scaled: u128 = 0;
            for (id, column) in &row.columns {
                let value = values.get(id).ok_or("a column names no constant")?;
                let term = u128::from(*column)
                    .checked_mul(u128::from(*value))
                    .ok_or("overflow")?;
                scaled = scaled.checked_add(term).ok_or("overflow")?;
            }
            let linear = u128::from(row.fixed)
                .checked_add(scaled.div_ceil(u128::from(RATIO_SCALE)))
                .ok_or("overflow")?;
            assert_eq!(
                modelled, linear,
                "{quantity:?}: the model is not fixed + ceil(Σ constant × column / scale)"
            );
        }
    }
    Ok(())
}

#[test]
fn res_3_a_rate_cell_is_the_pixel_count_it_multiplies() -> TestResult {
    let rows = png_basis(&shape())?;
    let fuel = rows
        .iter()
        .find(|row| row.quantity == Quantity::FuelDecode)
        .ok_or("no basis row for the decoder's fuel")?;
    // The decoder's fuel reads DEC[in][out] × P_in: the column of that cell is the input pixels, 4,000 × 30,000.
    let cell = rate_column(RateTable::Decode, Layout::Rgba8, Layout::Rgb8);
    let column = fuel
        .columns
        .iter()
        .find(|(id, _)| *id == cell)
        .map(|(_, column)| *column);
    assert_eq!(column, Some(120_000_000));
    assert!(
        fuel.columns
            .iter()
            .any(|(id, _)| id == Constant::FZero.symbol()),
        "the fixed decoder work is a column of its own"
    );
    Ok(())
}
