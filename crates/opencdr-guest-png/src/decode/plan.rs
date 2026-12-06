//! The plan of one page, decided from the pre-scan before any pixel is decoded (design §4.5, ADR-0002 decisions 3 and
//! 4): the fitted output size, the layout the page is written in, and whether the source's alpha is composited onto
//! the background. Every size here comes from the header the pre-scan read and the attempt's caps, never from the
//! stream.

use opencdr_core::report::SourceColour;
use opencdr_core::{FitError, Orientation, OversizeMode, PageCaps, fit_page};
use opencdr_ir::{DecoderOptions, Layout};

use super::error::DecodeError;
use super::prescan::Scan;

/// The largest source row the decoder holds in memory, in bytes: 16 MiB, one row of samples at most.
pub const MAX_ROW_BYTES: u64 = 1 << 24;

/// The shape of one side of the conversion: colour samples, whether there is alpha, and the sample depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// Colour channels: `1` gray or `3` RGB.
    pub colour: usize,
    /// Whether the last sample of each pixel is alpha.
    pub alpha: bool,
    /// Bits per sample: `8` or `16`.
    pub depth: u8,
}

impl Shape {
    /// The shape of an IR layout.
    #[must_use]
    pub const fn of(layout: Layout) -> Self {
        let (colour, alpha) = match layout {
            Layout::Rgb8 | Layout::Rgb16 => (3, false),
            Layout::Rgba8 | Layout::Rgba16 => (3, true),
            Layout::Gray8 | Layout::Gray16 => (1, false),
            Layout::GrayAlpha8 | Layout::GrayAlpha16 => (1, true),
        };
        Self {
            colour,
            alpha,
            depth: layout.sample_bits(),
        }
    }

    /// The shape of the samples the decoder reads from a PNG: `EXPAND` turns palettes and sub-byte depths into 8-bit
    /// samples, and `tRNS` adds an alpha channel where the file declares a transparency.
    #[must_use]
    pub const fn of_source(scan: &Scan) -> Self {
        let (colour, alpha) = match scan.colour_type {
            0 => (1, scan.transparency),
            2 | 3 => (3, scan.transparency),
            4 => (1, true),
            _ => (3, true),
        };
        let depth = if scan.bit_depth == 16 { 16 } else { 8 };
        Self {
            colour,
            alpha,
            depth,
        }
    }

    /// The samples of one pixel: its colour channels and its alpha, when it has one.
    #[must_use]
    pub const fn samples(self) -> usize {
        if self.alpha {
            self.colour.saturating_add(1)
        } else {
            self.colour
        }
    }
}

/// The decided shape of one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// The fitted, upright output width (the oriented size, fitted).
    pub out_width: u32,
    /// The fitted, upright output height.
    pub out_height: u32,
    /// The size the resampler writes in the stored picture's own axes: `(out_width, out_height)`, swapped for an
    /// orientation that turns the picture a quarter turn. Orientation maps it onto the upright page.
    pub stored_out: (u32, u32),
    /// The EXIF orientation applied to the stored picture.
    pub orientation: Orientation,
    /// Whether the page was resized to its box.
    pub fitted: bool,
    /// The layout the output page is written in.
    pub target: Layout,
    /// Whether the source's alpha is composited onto the background (the target has no alpha).
    pub composite: bool,
    /// The source colour the report names.
    pub source_colour: SourceColour,
}

/// The page's plan from the pre-scan, the attempt's caps and the options.
///
/// # Errors
///
/// [`DecodeError::Dimensions`] and [`DecodeError::Pixels`] for a page over its caps under `oversize = reject`;
/// [`DecodeError::Alpha`] for a source with alpha, a layout without, and `background = reject`;
/// [`DecodeError::Unsupported`] for an output the decoder cannot fit (a zero-sized cap) or a source too large
/// for the exact resampler; [`DecodeError::Malformed`] for a zero side.
pub fn plan(
    scan: &Scan,
    options: &DecoderOptions,
    caps: PageCaps,
    source_colour: SourceColour,
    orientation: Orientation,
) -> Result<Plan, DecodeError> {
    let mode = if options.oversize_reject() {
        OversizeMode::Reject
    } else {
        OversizeMode::Fit
    };
    // The box and the pixel cap apply to the upright page, so the oriented size is what is fitted (ADR-0002 §4.5).
    let (upright_width, upright_height) = orientation.oriented_size(scan.width, scan.height);
    let fitted =
        fit_page(upright_width, upright_height, caps, mode).map_err(|error| match error {
            FitError::OverBox => DecodeError::Dimensions,
            FitError::OverPixels => DecodeError::Pixels,
            FitError::ZeroSide => DecodeError::Malformed,
            FitError::ZeroCap | FitError::Unrepresentable => DecodeError::Internal,
        })?;
    let target = target_layout(options, scan.declares_alpha())?;
    let composite = scan.declares_alpha() && !Shape::of(target).alpha;
    if composite && options.background_reject() {
        return Err(DecodeError::Alpha);
    }
    let stored_out = if orientation.swaps_axes() {
        (fitted.height, fitted.width)
    } else {
        (fitted.width, fitted.height)
    };
    Ok(Plan {
        out_width: fitted.width,
        out_height: fitted.height,
        stored_out,
        orientation,
        fitted: fitted.fitted,
        target,
        composite,
        source_colour,
    })
}

/// The layout the page is written in: the policy's, or its alpha twin when the policy keeps alpha optional and the
/// source declares alpha (ADR-0002 decision 8, `channels = auto`).
///
/// # Errors
///
/// [`DecodeError::Internal`] when the twin of the layout is not a layout (unreachable for the policy's layouts).
fn target_layout(options: &DecoderOptions, declares_alpha: bool) -> Result<Layout, DecodeError> {
    let layout = options.flags().layout();
    if !options.flags().alpha_optional() || !declares_alpha || Shape::of(layout).alpha {
        return Ok(layout);
    }
    let twin = layout.code().checked_add(1).ok_or(DecodeError::Internal)?;
    Layout::from_code(twin).map_err(|_| DecodeError::Internal)
}

/// Whether the source's sample depth and channels fit the row-size cap, before a row is allocated.
///
/// # Errors
///
/// [`DecodeError::Unsupported`] when one source row would exceed [`MAX_ROW_BYTES`], and
/// [`DecodeError::Internal`] when the size does not fit in `u64`.
pub fn check_row(
    width: u32,
    samples: usize,
    bytes_per_sample: usize,
) -> Result<usize, DecodeError> {
    let row = u64::from(width)
        .checked_mul(u64::try_from(samples).map_err(|_| DecodeError::Internal)?)
        .and_then(|n| n.checked_mul(u64::try_from(bytes_per_sample).ok()?))
        .ok_or(DecodeError::Internal)?;
    if row > MAX_ROW_BYTES {
        return Err(DecodeError::Unsupported);
    }
    usize::try_from(row).map_err(|_| DecodeError::Internal)
}
