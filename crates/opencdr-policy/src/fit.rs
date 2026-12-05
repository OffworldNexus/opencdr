//! Fitting a page into its box, as the policy states it (design §4.5, OD-6). The arithmetic lives in
//! `opencdr-core` (`no_std`, shared with the guests); this wrapper maps the policy's `Oversize` onto
//! it and turns a refusal into the typed [`Rejected`] with its key, limit and page.

use opencdr_core::{FitError, OversizeMode};

pub use opencdr_core::{Fitted, PageCaps, pixel_count};

use crate::code::Code;
use crate::key;
use crate::limit::LimitValue;
use crate::rejected::Rejected;
use crate::value::Oversize;

/// Fits an oriented page of `width × height` into `caps`, under the policy's `oversize`.
///
/// A page within every cap is returned unchanged. Under [`Oversize::Fit`] an oversize page is scaled
/// into its caps; under [`Oversize::Reject`] it is refused with `dimensions-exceeded` or
/// `pixels-exceeded`.
///
/// # Errors
///
/// `malformed-input` for a zero side; `internal-error` for a zero cap; `dimensions-exceeded` or
/// `pixels-exceeded` under `oversize = reject`, or when the pixel cap cannot hold a one-column page.
pub fn fit_page(
    width: u32,
    height: u32,
    caps: PageCaps,
    oversize: Oversize,
) -> Result<Fitted, Box<Rejected>> {
    let mode = match oversize {
        Oversize::Fit => OversizeMode::Fit,
        Oversize::Reject => OversizeMode::Reject,
    };
    opencdr_core::fit_page(width, height, caps, mode)
        .map_err(|error| Box::new(refusal(error, width, height, caps)))
}

fn refusal(error: FitError, width: u32, height: u32, caps: PageCaps) -> Rejected {
    match error {
        FitError::ZeroSide => Rejected::new(Code::MalformedInput),
        FitError::ZeroCap | FitError::Unrepresentable => Rejected::new(Code::InternalError),
        FitError::OverBox => over_box(width, height, caps),
        FitError::OverPixels => over_pixel_cap(width, height, caps),
    }
}

fn over_box(width: u32, height: u32, caps: PageCaps) -> Rejected {
    Rejected::new(Code::DimensionsExceeded)
        .with_key(key::MAX_DIMENSIONS)
        .with_limit(LimitValue::Dimensions {
            width: caps.max_width,
            height: caps.max_height,
        })
        .with_page(width, height)
}

fn over_pixel_cap(width: u32, height: u32, caps: PageCaps) -> Rejected {
    Rejected::new(Code::PixelsExceeded)
        .with_key(key::MAX_PIXELS)
        .with_limit(LimitValue::Pixels(caps.max_pixels))
        .with_page(width, height)
}
