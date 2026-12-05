//! Fitting a page into its box (design §4.5, OD-6): integer only, never enlarging, and the result
//! says whether the page was resized. Under `oversize = reject` a page over a cap is refused instead.

use crate::code::Code;
use crate::key;
use crate::limit::LimitValue;
use crate::rejected::Rejected;
use crate::value::Oversize;

/// The box and pixel cap one page is fitted to. A policy always has positive caps; a hand-built
/// zero cap is refused as an internal error, never fitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageCaps {
    /// The largest width.
    pub max_width: u32,
    /// The largest height.
    pub max_height: u32,
    /// The largest `width × height`.
    pub max_pixels: u64,
}

/// The size a page is written at, and whether it differs from the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fitted {
    /// The fitted width.
    pub width: u32,
    /// The fitted height.
    pub height: u32,
    /// Whether the page was resized. A page within every cap is never resized.
    pub fitted: bool,
}

/// The area of a page. Two `u32` sides never saturate a `u64`, so the result is exact.
#[must_use]
pub fn pixel_count(width: u32, height: u32) -> u64 {
    u64::from(width).saturating_mul(u64::from(height))
}

/// Fits an oriented page of `width × height` into `caps`.
///
/// A page within every cap is returned unchanged. Otherwise, under [`Oversize::Fit`], it is scaled
/// to the box (never enlarged) and then, if its area is still over `max_pixels`, its width is
/// lowered to the largest value that fits, with the height rounded as the box fit does. Under
/// [`Oversize::Reject`] a page over a cap is refused with `dimensions-exceeded` or `pixels-exceeded`.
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
    if width == 0 || height == 0 {
        return Err(Box::new(Rejected::new(Code::MalformedInput)));
    }
    if caps.max_width == 0 || caps.max_height == 0 || caps.max_pixels == 0 {
        return Err(Box::new(Rejected::new(Code::InternalError)));
    }
    let over_width = width > caps.max_width;
    let over_height = height > caps.max_height;
    let over_pixels = pixel_count(width, height) > caps.max_pixels;
    if oversize == Oversize::Reject {
        if over_width || over_height {
            return Err(Box::new(over_box(width, height, caps)));
        }
        if over_pixels {
            return Err(Box::new(over_pixel_cap(width, height, caps)));
        }
    }
    if !(over_width || over_height || over_pixels) {
        return Ok(Fitted {
            width,
            height,
            fitted: false,
        });
    }
    let (source_width, source_height) = (u64::from(width), u64::from(height));
    let (boxed_width, boxed_height) = if over_width || over_height {
        box_fit(
            source_width,
            source_height,
            u64::from(caps.max_width),
            u64::from(caps.max_height),
        )
    } else {
        (source_width, source_height)
    };
    let (out_width, out_height) = if boxed_width.saturating_mul(boxed_height) > caps.max_pixels {
        let out_width =
            largest_width_within(source_width, source_height, boxed_width, caps.max_pixels)
                .ok_or_else(|| Box::new(over_pixel_cap(width, height, caps)))?;
        (
            out_width,
            height_for(source_width, source_height, out_width),
        )
    } else {
        (boxed_width, boxed_height)
    };
    let internal = || Box::new(Rejected::new(Code::InternalError));
    let out_width = u32::try_from(out_width).map_err(|_| internal())?;
    let out_height = u32::try_from(out_height).map_err(|_| internal())?;
    Ok(Fitted {
        width: out_width,
        height: out_height,
        fitted: (out_width, out_height) != (width, height),
    })
}

/// The box fit: the side that binds the scale takes the box, the other follows the aspect ratio.
/// Called only for a page over the box, so it always shrinks.
fn box_fit(width: u64, height: u64, box_width: u64, box_height: u64) -> (u64, u64) {
    if width.saturating_mul(box_height) >= height.saturating_mul(box_width) {
        (box_width, height_for(width, height, box_width))
    } else {
        (width_for(width, height, box_height), box_height)
    }
}

/// The height of a `width × height` page at `out_width`, rounded half up and at least one.
fn height_for(width: u64, height: u64, out_width: u64) -> u64 {
    height
        .saturating_mul(out_width)
        .saturating_add(width / 2)
        .checked_div(width)
        .unwrap_or(0)
        .max(1)
}

/// The width of a `width × height` page at `out_height`, rounded half up and at least one.
fn width_for(width: u64, height: u64, out_height: u64) -> u64 {
    width
        .saturating_mul(out_height)
        .saturating_add(height / 2)
        .checked_div(height)
        .unwrap_or(0)
        .max(1)
}

/// The largest width in `1..=upper` whose page, at its aspect-ratio height, fits `max_pixels`.
/// The area is non-decreasing in the width, so a binary search finds it. `None` when even width 1
/// does not fit.
fn largest_width_within(width: u64, height: u64, upper: u64, max_pixels: u64) -> Option<u64> {
    let area = |out_width: u64| out_width.saturating_mul(height_for(width, height, out_width));
    if upper == 0 || area(1) > max_pixels {
        return None;
    }
    let (mut low, mut high) = (1_u64, upper);
    while low < high {
        let middle = low.saturating_add(high.saturating_sub(low).div_ceil(2));
        if area(middle) <= max_pixels {
            low = middle;
        } else {
            high = middle.saturating_sub(1);
        }
    }
    Some(low)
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
