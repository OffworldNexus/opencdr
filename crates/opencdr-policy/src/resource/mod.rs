//! The resource model as plain data (ADR-0003, design §6): one term per quantity, each with its tag, its aggregation
//! and its reason. A term's formula is its expression, rendered by [`Expr`]'s `Display`, so the text and the
//! arithmetic cannot drift apart. The PNG variant is [`png_model`]; its constants come only from the generated
//! measurement ([`Calibration::png`]).
//!
//! A formula that needs a constant with no value reports [`ModelError::Unmeasured`] and never an invented number.
//! Tests supply explicit values through [`Calibration::with`] only to check the shape of a formula, never as a claim.

mod basis;
mod calibration;
mod defaults;
mod expr;
mod features;
mod file_size;
mod jpeg_measured;
mod png_measured;
mod report;
mod terms_jpeg;
mod terms_png;
mod terms_tiff;
mod tiff;
mod tolerance;

pub use basis::{BasisRow, ColumnId, PngShape, layout_name, png_basis, png_value, rate_column};
pub use calibration::measured_ladder;
pub use calibration::{Calibration, Constant, LAYOUTS, LadderInfo, RATIO_SCALE, RateTable, Table};
pub use defaults::{DEFAULT_MAX_TIME, REFERENCE_WORKLOAD, ReferenceWorkload, generated_defaults};
pub use expr::{Env, Expr, ModelError, eval};
pub use features::{DocFeatures, Feature, PageFeatures};
pub use file_size::natural_file_bytes;
pub use report::{
    Assumption, BudgetReport, Dimensions, EffectiveLimit, EffectiveLimits, Figure, Fit, Origin,
    PngInput, Shortfall, Source, Unit, VmBudget, png_budget_report, png_budget_report_with,
};
pub use terms_jpeg::jpeg_encode_model;
pub use terms_png::png_model;
pub use terms_tiff::tiff_encode_model;
pub use tiff::tiff_pixel_budget;
pub use tolerance::{Breach, Ratio, Reference, TOLERANCE, Tolerance, breach, upper_bound};

/// A quantity the model bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    /// A decoder VM's memory, the largest page's.
    DecoderMemory,
    /// The verifier VM's memory, a constant.
    VerifierMemory,
    /// An encoder VM's memory, the largest page's.
    EncoderMemory,
    /// The host buffer of one frame.
    HostBuffer,
    /// The host's per-page result records.
    HostResult,
    /// The IR stream's bytes, over every page and frame.
    IrBytes,
    /// A decoder's fuel, over every page and frame.
    FuelDecode,
    /// The verifier's fuel, over the whole stream.
    FuelVerify,
    /// An encoder's fuel, over every page and frame.
    FuelEncode,
}

impl Quantity {
    /// Every quantity, in the order of the resource page.
    pub const ALL: [Self; 9] = [
        Self::DecoderMemory,
        Self::VerifierMemory,
        Self::EncoderMemory,
        Self::HostBuffer,
        Self::HostResult,
        Self::IrBytes,
        Self::FuelDecode,
        Self::FuelVerify,
        Self::FuelEncode,
    ];
}

/// What a term scales with (ADR-0003 decision 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    /// Widths only, never a height: one band of rows.
    Band,
    /// One page or frame resident on top of a band.
    Page,
    /// A pixel area or a count of frames.
    Frame,
}

/// How a term is aggregated over the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Evaluated per page; a memory quantity takes the largest page's sum, never a sum over pages.
    LargestPage,
    /// Evaluated once for the document; an expression that sums over pages does so itself.
    Document,
}

/// One term of the model: the quantity it adds to, what it scales with, how it aggregates, why it exists, and the
/// expression that computes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Term {
    /// The quantity this term adds to.
    pub quantity: Quantity,
    /// What the term scales with.
    pub tag: Tag,
    /// How the term aggregates over the document.
    pub scope: Scope,
    /// Why the term exists.
    pub reason: &'static str,
    /// The formula the evaluator computes.
    pub expr: Expr,
}

impl Term {
    /// The formula as ADR-0003 writes it, rendered from the expression.
    #[must_use]
    pub fn formula(&self) -> String {
        self.expr.to_string()
    }
}

/// The value of `quantity` for one document: every document-scope term summed once, plus the largest page's sum of
/// the page-scope terms.
///
/// # Errors
///
/// The first [`ModelError`] an involved formula raises.
///
/// Every term is summed at `RATIO_SCALE`: a term with no constant is multiplied up, so the total is rounded up once,
/// and only the constant part can round. A quantity with no constant is exact.
pub fn evaluate(terms: &[Term], quantity: Quantity, env: &Env<'_>) -> Result<u64, ModelError> {
    let mut document_total: u64 = 0;
    for term in terms
        .iter()
        .filter(|term| term.quantity == quantity && term.scope == Scope::Document)
    {
        let value = scaled(term, env, None)?;
        document_total = document_total
            .checked_add(value)
            .ok_or(ModelError::Overflow)?;
    }
    let mut largest_page: u64 = 0;
    for page in &env.doc.pages {
        let mut page_total: u64 = 0;
        for term in terms
            .iter()
            .filter(|term| term.quantity == quantity && term.scope == Scope::LargestPage)
        {
            let value = scaled(term, env, Some(page))?;
            page_total = page_total.checked_add(value).ok_or(ModelError::Overflow)?;
        }
        largest_page = largest_page.max(page_total);
    }
    let total = document_total
        .checked_add(largest_page)
        .ok_or(ModelError::Overflow)?;
    Ok(total.div_ceil(RATIO_SCALE))
}

/// A term's value at `RATIO_SCALE`: a constant-bearing term as it is (its constants are already at that scale), an exact
/// term multiplied up.
fn scaled(term: &Term, env: &Env<'_>, page: Option<&PageFeatures>) -> Result<u64, ModelError> {
    let value = eval(&term.expr, env, page)?;
    if term.expr.has_constant() {
        Ok(value)
    } else {
        value.checked_mul(RATIO_SCALE).ok_or(ModelError::Overflow)
    }
}
