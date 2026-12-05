//! Fitting a page into its box (design §4.5, OD-6): integer only, never enlarging, and the result
//! says whether the page was resized. Under [`OversizeMode::Reject`] a page over a cap is refused.

/// The box and pixel cap one page is fitted to. A policy always has positive caps; a zero cap is
/// refused as [`FitError::ZeroCap`], never fitted.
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

/// What to do with a page over its caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversizeMode {
    /// Scale the page down into its caps (the default).
    Fit,
    /// Refuse the page.
    Reject,
}

/// Why a page cannot be fitted. Carries no input value: the caller knows the page and the caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitError {
    /// A zero width or height.
    ZeroSide,
    /// A zero width, height or pixel cap.
    ZeroCap,
    /// A fitted side does not fit in `u32`; unreachable for `u32` caps, kept as a typed refusal.
    Unrepresentable,
    /// Over the box, under [`OversizeMode::Reject`].
    OverBox,
    /// Over the pixel cap under [`OversizeMode::Reject`], or the cap cannot hold a one-column page.
    OverPixels,
}

/// The area of a page. Two `u32` sides never saturate a `u64`, so the result is exact.
#[must_use]
pub fn pixel_count(width: u32, height: u32) -> u64 {
    u64::from(width).saturating_mul(u64::from(height))
}

/// Fits an oriented page of `width × height` into `caps`.
///
/// A page within every cap is returned unchanged. Otherwise, under [`OversizeMode::Fit`], it is
/// scaled to the box (never enlarged) and then, if its area is still over `max_pixels`, its width is
/// lowered to the largest value that fits, with the height rounded as the box fit does.
///
/// # Errors
///
/// [`FitError::ZeroSide`] and [`FitError::ZeroCap`] for zero inputs; [`FitError::OverBox`] or
/// [`FitError::OverPixels`] under `Reject`, or when the pixel cap cannot hold a one-column page.
pub fn fit_page(
    width: u32,
    height: u32,
    caps: PageCaps,
    mode: OversizeMode,
) -> Result<Fitted, FitError> {
    if width == 0 || height == 0 {
        return Err(FitError::ZeroSide);
    }
    if caps.max_width == 0 || caps.max_height == 0 || caps.max_pixels == 0 {
        return Err(FitError::ZeroCap);
    }
    let over_width = width > caps.max_width;
    let over_height = height > caps.max_height;
    let over_pixels = pixel_count(width, height) > caps.max_pixels;
    if mode == OversizeMode::Reject {
        if over_width || over_height {
            return Err(FitError::OverBox);
        }
        if over_pixels {
            return Err(FitError::OverPixels);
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
                .ok_or(FitError::OverPixels)?;
        (
            out_width,
            height_for(source_width, source_height, out_width),
        )
    } else {
        (boxed_width, boxed_height)
    };
    let out_width = u32::try_from(out_width).map_err(|_| FitError::Unrepresentable)?;
    let out_height = u32::try_from(out_height).map_err(|_| FitError::Unrepresentable)?;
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
