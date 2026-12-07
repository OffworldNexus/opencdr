//! The formula language of the resource model (ADR-0003 decision 1): literals, constants, rate tables, features, sums,
//! products, maxima and minima, ceilings, floors and sums over pages. A formula renders as its ADR text through
//! [`core::fmt::Display`], and evaluates in checked `u64` arithmetic: an overflow is an error, never a wrap or a panic.

use core::fmt;

use super::calibration::{Calibration, Constant, RateTable};
use super::features::{DocFeatures, Feature, PageFeatures, feature_value};

/// One node of a formula.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expr {
    /// A literal, such as a field size from the IR.
    Num(u64),
    /// A measured scalar constant.
    Const(Constant),
    /// A rate table cell, read at the document's input and output layouts.
    Rate(RateTable),
    /// A feature of the document or of the page being evaluated.
    Feature(Feature),
    /// The sum of the items.
    Sum(&'static [Expr]),
    /// The product of the items.
    Product(&'static [Expr]),
    /// The largest of the items.
    Max(&'static [Expr]),
    /// The smallest of the items.
    Min(&'static [Expr]),
    /// The numerator divided by the denominator, rounded up.
    CeilDiv(&'static Expr, &'static Expr),
    /// The numerator divided by the denominator, rounded down.
    FloorDiv(&'static Expr, &'static Expr),
    /// The body summed over every page of the document.
    SumPages(&'static Expr),
}

impl Expr {
    /// Whether the expression reads a measured constant or a rate table: such a term is rounded at the quantity's scale.
    #[must_use]
    pub fn has_constant(&self) -> bool {
        match self {
            Self::Const(_) | Self::Rate(_) => true,
            Self::Num(_) | Self::Feature(_) => false,
            Self::Sum(items) | Self::Product(items) | Self::Max(items) | Self::Min(items) => {
                items.iter().any(Self::has_constant)
            }
            Self::CeilDiv(left, right) | Self::FloorDiv(left, right) => {
                left.has_constant() || right.has_constant()
            }
            Self::SumPages(body) => body.has_constant(),
        }
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Num(value) => write!(f, "{value}"),
            Self::Const(constant) => f.write_str(constant.symbol()),
            Self::Rate(table) => write!(f, "{}[in][out]", table.symbol()),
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
            Self::Min(items) => {
                f.write_str("min(")?;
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

/// Why a formula has no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelError {
    /// A scalar constant the formula needs has not been measured.
    Unmeasured(Constant),
    /// A rate table the formula needs has not been measured.
    UnmeasuredTable(RateTable),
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
            Self::UnmeasuredTable(table) => write!(f, "{} is not measured", table.symbol()),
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

/// Evaluates `expr`. `page` is the page a page feature refers to, when the formula is evaluated for one page.
///
/// # Errors
///
/// [`ModelError::Unmeasured`] or [`ModelError::UnmeasuredTable`] for a constant without a value,
/// [`ModelError::Overflow`] when an intermediate value leaves 64 bits, [`ModelError::DivideByZero`] for a zero
/// divisor and [`ModelError::NoPage`] for a page feature with no page.
pub fn eval(expr: &Expr, env: &Env<'_>, page: Option<&PageFeatures>) -> Result<u64, ModelError> {
    match *expr {
        Expr::Num(value) => Ok(value),
        Expr::Const(constant) => env
            .calibration
            .value(constant)
            .ok_or(ModelError::Unmeasured(constant)),
        Expr::Rate(table) => env
            .calibration
            .rate(table, env.doc.in_layout, env.doc.out_layout)
            .ok_or(ModelError::UnmeasuredTable(table)),
        Expr::Feature(feature) => feature_value(feature, env, page),
        Expr::Sum(items) => fold(items, env, page, 0, u64::checked_add),
        Expr::Product(items) => fold(items, env, page, 1, u64::checked_mul),
        Expr::Max(items) => fold(items, env, page, 0, |left, right| Some(left.max(right))),
        Expr::Min(items) => fold(items, env, page, u64::MAX, |left, right| {
            Some(left.min(right))
        }),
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
