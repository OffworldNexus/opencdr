//! The formula language of the resource model (ADR-0003 decision 1): literals, constants, document
//! and page features, sums, products, ceilings, floors, maxima and sums over pages. A formula
//! renders as its ADR text through [`core::fmt::Display`], and evaluates in checked `u64`
//! arithmetic: an overflow is an error, never a wrap or a panic.

use core::fmt;

use super::calibration::{Calibration, Constant};

/// A quantity of the document or of one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// `B`: the input bytes.
    InputBytes,
    /// `N`: the number of pages.
    Pages,
    /// `M`: the metadata frame bytes.
    MetadataBytes,
    /// The IR bytes that are not sample bytes (frame headers and metadata).
    ControlBytes,
    /// `b_in`: the input's bytes per pixel, channels times sample size (1 to 8).
    InBytesPerPixel,
    /// `C`: the output's bytes per pixel (1 to 8), at the alpha twin under `channels = auto`.
    BytesPerPixel,
    /// `W_in`: a page's oriented input width.
    InWidth,
    /// `H_in`: a page's oriented input height.
    InHeight,
    /// `P_in`: a page's oriented input pixels.
    InPixels,
    /// `W`: a page's fitted output width.
    Width,
    /// `H`: a page's fitted output height.
    Height,
    /// `P`: a page's fitted output pixels.
    Pixels,
    /// `F`: a page's frames.
    Frames,
}

impl Feature {
    /// The symbol of this feature in the model.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::InputBytes => "B",
            Self::Pages => "N",
            Self::MetadataBytes => "M",
            Self::ControlBytes => "control",
            Self::InBytesPerPixel => "b_in",
            Self::BytesPerPixel => "C",
            Self::InWidth => "W_in",
            Self::InHeight => "H_in",
            Self::InPixels => "P_in",
            Self::Width => "W",
            Self::Height => "H",
            Self::Pixels => "P",
            Self::Frames => "F",
        }
    }
}

/// One node of a formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expr {
    /// A literal, such as a field size from the IR.
    Num(u64),
    /// A provisional constant, which must be measured.
    Const(Constant),
    /// A feature of the document or of the page being evaluated.
    Feature(Feature),
    /// The sum of the items.
    Sum(&'static [Expr]),
    /// The product of the items.
    Product(&'static [Expr]),
    /// The largest of the items.
    Max(&'static [Expr]),
    /// The numerator divided by the denominator, rounded up.
    CeilDiv(&'static Expr, &'static Expr),
    /// The numerator divided by the denominator, rounded down.
    FloorDiv(&'static Expr, &'static Expr),
    /// The body summed over every page of the document.
    SumPages(&'static Expr),
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Num(value) => write!(f, "{value}"),
            Self::Const(constant) => f.write_str(constant.symbol()),
            Self::Feature(feature) => f.write_str(feature.symbol()),
            Self::Sum(items) => write_joined(f, items, " + "),
            Self::Product(items) => {
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        f.write_str(" × ")?;
                    }
                    if matches!(item, Self::Sum(_)) {
                        write!(f, "({item})")?;
                    } else {
                        write!(f, "{item}")?;
                    }
                }
                Ok(())
            }
            Self::Max(items) => {
                f.write_str("max(")?;
                write_joined(f, items, ", ")?;
                f.write_str(")")
            }
            Self::CeilDiv(numerator, denominator) => {
                f.write_str("ceil(")?;
                write_operand(f, numerator)?;
                f.write_str(" / ")?;
                write_operand(f, denominator)?;
                f.write_str(")")
            }
            Self::FloorDiv(numerator, denominator) => {
                f.write_str("floor(")?;
                write_operand(f, numerator)?;
                f.write_str(" / ")?;
                write_operand(f, denominator)?;
                f.write_str(")")
            }
            Self::SumPages(body) => write!(f, "Σ_p ({body})"),
        }
    }
}

fn write_joined(f: &mut fmt::Formatter<'_>, items: &[Expr], separator: &str) -> fmt::Result {
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            f.write_str(separator)?;
        }
        write!(f, "{item}")?;
    }
    Ok(())
}

/// One operand of a quotient: a sum or a product is parenthesised, so `floor(B / W × C)` never reads as `(B / W) × C`.
fn write_operand(f: &mut fmt::Formatter<'_>, operand: &Expr) -> fmt::Result {
    if matches!(operand, Expr::Sum(_) | Expr::Product(_)) {
        write!(f, "({operand})")
    } else {
        write!(f, "{operand}")
    }
}

/// The features of one page: its oriented input size, its fitted output size and its frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageFeatures {
    /// Oriented input width.
    pub in_width: u32,
    /// Oriented input height.
    pub in_height: u32,
    /// Fitted output width.
    pub width: u32,
    /// Fitted output height.
    pub height: u32,
    /// Frames in the page.
    pub frames: u32,
}

/// The features of a document: its sizes in bytes and its pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocFeatures {
    /// `B`: input bytes.
    pub input_bytes: u64,
    /// `M`: metadata frame bytes.
    pub metadata_bytes: u64,
    /// The IR bytes that are not samples.
    pub control_bytes: u64,
    /// `b_in`: the input's bytes per pixel.
    pub in_bytes_per_pixel: u64,
    /// `C`: the output's bytes per pixel.
    pub bytes_per_pixel: u64,
    /// One entry per page, in order.
    pub pages: Vec<PageFeatures>,
}

/// Why a formula has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelError {
    /// A constant the formula needs has not been measured.
    Unmeasured(Constant),
    /// An intermediate value does not fit in 64 bits.
    Overflow,
    /// A divisor is zero.
    DivideByZero,
    /// A page feature was asked of the whole document.
    NoPage,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unmeasured(constant) => write!(f, "{} is not measured", constant.symbol()),
            Self::Overflow => f.write_str("a model value does not fit in 64 bits"),
            Self::DivideByZero => f.write_str("a model divisor is zero"),
            Self::NoPage => f.write_str("a page feature was used outside a page"),
        }
    }
}

impl std::error::Error for ModelError {}

/// What a formula is evaluated against: the document and the measured constants.
#[derive(Debug, Clone, Copy)]
pub struct Env<'a> {
    /// The document's features.
    pub doc: &'a DocFeatures,
    /// The measured constants.
    pub calibration: &'a Calibration,
}

/// Evaluates `expr`. `page` is the page a page feature refers to, when the formula is evaluated
/// for one page.
///
/// # Errors
///
/// [`ModelError::Unmeasured`] for a constant without a value, [`ModelError::Overflow`] when an
/// intermediate value leaves 64 bits, [`ModelError::DivideByZero`] for a zero divisor and
/// [`ModelError::NoPage`] for a page feature with no page.
pub fn eval(expr: &Expr, env: &Env<'_>, page: Option<&PageFeatures>) -> Result<u64, ModelError> {
    match *expr {
        Expr::Num(value) => Ok(value),
        Expr::Const(constant) => env
            .calibration
            .value(constant)
            .ok_or(ModelError::Unmeasured(constant)),
        Expr::Feature(feature) => feature_value(feature, env.doc, page),
        Expr::Sum(items) => fold(items, env, page, 0, u64::checked_add),
        Expr::Product(items) => fold(items, env, page, 1, u64::checked_mul),
        Expr::Max(items) => fold(items, env, page, 0, |left, right| Some(left.max(right))),
        Expr::CeilDiv(numerator, denominator) => {
            let divisor = non_zero(eval(denominator, env, page)?)?;
            Ok(eval(numerator, env, page)?.div_ceil(divisor))
        }
        Expr::FloorDiv(numerator, denominator) => {
            let divisor = non_zero(eval(denominator, env, page)?)?;
            eval(numerator, env, page)?
                .checked_div(divisor)
                .ok_or(ModelError::DivideByZero)
        }
        Expr::SumPages(body) => sum_pages(body, env),
    }
}

fn non_zero(divisor: u64) -> Result<u64, ModelError> {
    if divisor == 0 {
        Err(ModelError::DivideByZero)
    } else {
        Ok(divisor)
    }
}

fn fold(
    items: &[Expr],
    env: &Env<'_>,
    page: Option<&PageFeatures>,
    start: u64,
    combine: impl Fn(u64, u64) -> Option<u64>,
) -> Result<u64, ModelError> {
    let mut accumulated = start;
    for item in items {
        let value = eval(item, env, page)?;
        accumulated = combine(accumulated, value).ok_or(ModelError::Overflow)?;
    }
    Ok(accumulated)
}

fn sum_pages(body: &Expr, env: &Env<'_>) -> Result<u64, ModelError> {
    let mut total: u64 = 0;
    for page in &env.doc.pages {
        let value = eval(body, env, Some(page))?;
        total = total.checked_add(value).ok_or(ModelError::Overflow)?;
    }
    Ok(total)
}

fn feature_value(
    feature: Feature,
    doc: &DocFeatures,
    page: Option<&PageFeatures>,
) -> Result<u64, ModelError> {
    if let Some(value) = document_feature(feature, doc) {
        return Ok(value);
    }
    let page = page.ok_or(ModelError::NoPage)?;
    page_feature(feature, page)
}

fn document_feature(feature: Feature, doc: &DocFeatures) -> Option<u64> {
    Some(match feature {
        Feature::InputBytes => doc.input_bytes,
        Feature::Pages => u64::try_from(doc.pages.len()).unwrap_or(u64::MAX),
        Feature::MetadataBytes => doc.metadata_bytes,
        Feature::ControlBytes => doc.control_bytes,
        Feature::InBytesPerPixel => doc.in_bytes_per_pixel,
        Feature::BytesPerPixel => doc.bytes_per_pixel,
        _ => return None,
    })
}

fn page_feature(feature: Feature, page: &PageFeatures) -> Result<u64, ModelError> {
    Ok(match feature {
        Feature::InWidth => u64::from(page.in_width),
        Feature::InHeight => u64::from(page.in_height),
        Feature::InPixels => pixels(page.in_width, page.in_height)?,
        Feature::Width => u64::from(page.width),
        Feature::Height => u64::from(page.height),
        Feature::Pixels => pixels(page.width, page.height)?,
        Feature::Frames => u64::from(page.frames),
        _ => return Err(ModelError::NoPage),
    })
}

fn pixels(width: u32, height: u32) -> Result<u64, ModelError> {
    u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(ModelError::Overflow)
}
