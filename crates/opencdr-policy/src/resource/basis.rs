//! The basis of the PNG model (ADR-0003 decision 1): for each quantity, its value with every constant zero (`fixed`),
//! and for each constant or rate-table cell the value with that one set to one unit (`RATIO_SCALE`), less `fixed`. A
//! constant's contribution is linear in its value before the quantity's one rounding, so
//! `value = fixed + ceil(Σ constant × column / RATIO_SCALE)`. A fit reads these numbers and never a formula: the Rust
//! model stays the only place the formulas live.

use opencdr_core::Orientation;
use opencdr_ir::Layout;

use super::calibration::{
    Calibration, Constant, LAYOUT_COUNT, LAYOUTS, RATIO_SCALE, RateTable, Table, table_index,
};
use super::expr::{Env, ModelError};
use super::features::{DocFeatures, PageFeatures};
use super::{Quantity, Term, evaluate, png_model};

/// The name of one column of a basis: a constant's symbol, or a rate-table cell such as `DEC[rgba8][rgb8]`.
pub type ColumnId = String;

/// The shape of one PNG as the model reads it: the input and fitted sizes, the input and output layouts, the
/// interlacing and the file's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngShape {
    /// The input's width.
    pub in_width: u32,
    /// The input's height.
    pub in_height: u32,
    /// The fitted output width.
    pub width: u32,
    /// The fitted output height.
    pub height: u32,
    /// The layout the decoder reads the input as.
    pub in_layout: Layout,
    /// The layout the encoder writes.
    pub out_layout: Layout,
    /// Whether the input is Adam7-interlaced.
    pub interlaced: bool,
    /// The file's length in bytes.
    pub file_bytes: u64,
}

impl PngShape {
    /// The document features of this one-page PNG.
    pub(super) fn doc(&self) -> DocFeatures {
        DocFeatures {
            input_bytes: self.file_bytes,
            metadata_bytes: 0,
            in_layout: self.in_layout,
            out_layout: self.out_layout,
            interlaced: self.interlaced,
            pages: vec![PageFeatures {
                in_width: self.in_width,
                in_height: self.in_height,
                width: self.width,
                height: self.height,
                frames: 1,
            }],
        }
    }
}

/// One quantity's basis: its value with every constant zero, and the column of each constant that changes it. A
/// column of zero is omitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasisRow {
    /// The quantity.
    pub quantity: Quantity,
    /// The value with every constant zero.
    pub fixed: u64,
    /// Each non-zero column: its id and the value of the quantity per unit of that constant.
    pub columns: Vec<(ColumnId, u64)>,
}

/// The column id of a rate-table cell for one input and output layout.
#[must_use]
pub fn rate_column(table: RateTable, input: Layout, output: Layout) -> ColumnId {
    format!(
        "{}[{}][{}]",
        table.symbol(),
        layout_name(input),
        layout_name(output)
    )
}

/// The value of `quantity` for one PNG under `calibration`.
///
/// # Errors
///
/// The [`ModelError`] of the first formula that has no value under `calibration`.
pub fn png_value(
    shape: &PngShape,
    quantity: Quantity,
    calibration: &Calibration,
) -> Result<u64, ModelError> {
    let doc = shape.doc();
    evaluate(
        &png_model(Orientation::Normal),
        quantity,
        &Env {
            doc: &doc,
            calibration,
        },
    )
}

/// The basis of `shape` for every quantity.
///
/// # Errors
///
/// A [`ModelError`] when a formula overflows, which the sizes of a real PNG never do.
pub fn png_basis(shape: &PngShape) -> Result<Vec<BasisRow>, ModelError> {
    let terms = png_model(Orientation::Normal);
    let doc = shape.doc();
    let probe = Probe {
        terms: &terms,
        doc: &doc,
    };
    let zero = Calibration::zeroed();
    let mut rows = Vec::with_capacity(Quantity::ALL.len());
    for quantity in Quantity::ALL {
        let fixed = probe.value(quantity, &zero)?;
        let mut columns = Vec::new();
        for constant in Constant::ALL {
            let calibration = zero.clone().with(constant, RATIO_SCALE);
            let column = probe.column(quantity, &calibration, fixed)?;
            if column > 0 {
                columns.push((constant.symbol().to_owned(), column));
            }
        }
        for table in [RateTable::Decode, RateTable::Encode] {
            for input in LAYOUTS {
                for output in LAYOUTS {
                    let calibration = zero.clone().with_table(table, unit_cell(input, output));
                    let column = probe.column(quantity, &calibration, fixed)?;
                    if column > 0 {
                        columns.push((rate_column(table, input, output), column));
                    }
                }
            }
        }
        rows.push(BasisRow {
            quantity,
            fixed,
            columns,
        });
    }
    Ok(rows)
}

/// The formulas and the document one basis evaluates.
struct Probe<'a> {
    terms: &'a [Term],
    doc: &'a DocFeatures,
}

impl Probe<'_> {
    fn value(&self, quantity: Quantity, calibration: &Calibration) -> Result<u64, ModelError> {
        evaluate(
            self.terms,
            quantity,
            &Env {
                doc: self.doc,
                calibration,
            },
        )
    }

    /// The value under `calibration` less `fixed`: the quantity per unit of the one constant set.
    fn column(
        &self,
        quantity: Quantity,
        calibration: &Calibration,
        fixed: u64,
    ) -> Result<u64, ModelError> {
        self.value(quantity, calibration)?
            .checked_sub(fixed)
            .ok_or(ModelError::Overflow)
    }
}

/// A rate table with the one cell of `input` and `output` set to 1.
fn unit_cell(input: Layout, output: Layout) -> Table {
    let mut table: Table = [[0; LAYOUT_COUNT]; LAYOUT_COUNT];
    if let Some(cell) = table
        .get_mut(table_index(input))
        .and_then(|row| row.get_mut(table_index(output)))
    {
        *cell = RATIO_SCALE;
    }
    table
}

/// The name of a layout in a column id, as the IR spells it.
pub const fn layout_name(layout: Layout) -> &'static str {
    match layout {
        Layout::Rgb8 => "rgb8",
        Layout::Rgba8 => "rgba8",
        Layout::Gray8 => "gray8",
        Layout::GrayAlpha8 => "gray-alpha8",
        Layout::Rgb16 => "rgb16",
        Layout::Rgba16 => "rgba16",
        Layout::Gray16 => "gray16",
        Layout::GrayAlpha16 => "gray-alpha16",
    }
}
