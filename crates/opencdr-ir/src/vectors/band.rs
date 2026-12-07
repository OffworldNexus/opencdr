//! Band geometry (S2): the `Rows` lengths at the band boundaries of every layout, with hand-written verdicts. A band is
//! `bandRows` rows of `rowBytes` each, with `bandRows = max(1, BAND_BYTES / rowBytes)` (images-ir §4.4, ADR-0004
//! decision 8). For each layout the page is 65,535 wide and, where a row is just over half a band, a second width. Each
//! height is a band boundary: 1, `bandRows − 1`, `bandRows`, `bandRows + 1`, `2·bandRows + 1`.
//!
//! A correct stream is accepted. For the widest page at its three-band height, four wrong lengths are refused at the
//! `Rows` frame they name: the first band one byte longer or shorter, and the last band one byte longer or shorter. For a
//! 16-bit layout the shorter length is odd. The verdicts follow the band rule and the frame order; neither verifier
//! writes them.

use super::bytes::{Hdr, P, begin, end, frame_start, layout, rows_of};
use super::{Expect, Vector, vector};
use crate::{BAND_BYTES, Geometry, Layout};

/// The index of the first `Rows` frame: `Begin`, the header and `FrameStart` come before it.
const FIRST_ROWS_FRAME: usize = 3;

/// The band-geometry vectors: a correct stream per shape, and the refusals of the widest three-band shape.
#[must_use]
pub fn band_vectors() -> Vec<Vector> {
    let mut out = Vec::new();
    for code in 1..=8_u16 {
        let Ok(page) = Layout::from_code(code) else {
            continue;
        };
        let Some(bytes_per_pixel) = row_bytes(1, page) else {
            continue;
        };
        let mut shapes: Vec<(u32, Vec<u32>)> = Vec::new();
        if let Some(bands) = band_rows(65_535, page) {
            shapes.push((65_535, boundary_heights(bands)));
        }
        let half_band = BAND_BYTES
            .checked_div(2)
            .and_then(|half| half.checked_div(bytes_per_pixel))
            .unwrap_or(0)
            .saturating_add(1);
        let second = u32::try_from(half_band)
            .ok()
            .filter(|width| (1..=65_535).contains(width))
            .and_then(|width| band_rows(width, page).map(|bands| (width, boundary_heights(bands))));
        shapes.extend(second);
        for (width, heights) in shapes {
            for height in heights {
                out.extend(shape_vectors(code, page, width, height));
            }
        }
    }
    out
}

/// The bytes of one row of a `width`-wide page of `page`: the band rule's `rowBytes`.
fn row_bytes(width: u32, page: Layout) -> Option<u64> {
    Geometry::new(width, 1, page).ok()?.band_len(0)
}

/// `bandRows` of a page `width` wide: `BAND_BYTES / rowBytes`, and at least one row.
fn band_rows(width: u32, page: Layout) -> Option<u64> {
    let row = row_bytes(width, page)?;
    Some(BAND_BYTES.checked_div(row).unwrap_or(0).max(1))
}

/// The heights that sit on a band boundary, inside the side limit: one row, the band's rows less one, the band, one
/// more, and twice the band plus one.
fn boundary_heights(bands: u64) -> Vec<u32> {
    let candidates = [
        1,
        bands.saturating_sub(1),
        bands,
        bands.saturating_add(1),
        bands.saturating_mul(2).saturating_add(1),
    ];
    let mut heights: Vec<u32> = candidates
        .into_iter()
        .filter_map(|height| u32::try_from(height).ok())
        .filter(|height| (1..=65_535).contains(height))
        .collect();
    heights.sort_unstable();
    heights.dedup();
    heights
}

/// The parameter word of a band shape: the largest sides and a pixel cap that admits the page, in layout `code`.
fn band_params(code: u16) -> P {
    P {
        max_width: 65_535,
        max_height: 65_535,
        max_pixels: u64::MAX,
        ..P::with_flags(layout(code))
    }
}

/// The frames of a still page whose `Rows` bodies have the given lengths: `Begin`, the header, `FrameStart`, one `Rows`
/// frame per band (the band `i` at frame `3 + i`) and `End`.
fn frames(code: u16, width: u32, height: u32, lens: &[usize]) -> Vec<Vec<u8>> {
    let mut out = vec![
        begin(),
        Hdr::still(width, height, code).frame(),
        frame_start(0),
    ];
    out.extend(lens.iter().map(|&len| rows_of(len)));
    out.push(end());
    out
}

/// The vectors of one shape: its correct stream, and at the widest three-band shape the four wrong lengths.
fn shape_vectors(code: u16, page: Layout, width: u32, height: u32) -> Vec<Vector> {
    let Ok(geometry) = Geometry::new(width, height, page) else {
        return Vec::new();
    };
    let lens: Vec<usize> = geometry
        .bands()
        .filter_map(|len| usize::try_from(len).ok())
        .collect();
    let name = format!("wall_1_band_layout_{code}_w{width}_h{height}");
    let mut out = vec![vector(
        format!("{name}_is_accepted"),
        band_params(code),
        frames(code, width, height, &lens),
        Expect::Accept,
    )];
    if width == 65_535 && lens.len() == 3 {
        let last = lens.len().saturating_sub(1);
        for (suffix, index, delta) in [
            ("first_band_plus_one", 0, 1),
            ("first_band_minus_one", 0, -1),
            ("last_band_plus_one", last, 1),
            ("last_band_minus_one", last, -1),
        ] {
            if let Some(changed) = with_length(&lens, index, delta) {
                let refused_at = FIRST_ROWS_FRAME.saturating_add(index);
                out.push(vector(
                    format!("{name}_{suffix}_is_refused_at_frame_{refused_at}"),
                    band_params(code),
                    frames(code, width, height, &changed),
                    Expect::RefuseAtFrame(refused_at),
                ));
            }
        }
    }
    out
}

/// The lengths with one band's length moved by `delta` bytes, if that stays a length.
fn with_length(lens: &[usize], index: usize, delta: isize) -> Option<Vec<usize>> {
    let mut changed = lens.to_vec();
    let slot = changed.get_mut(index)?;
    *slot = slot.checked_add_signed(delta)?;
    Some(changed)
}
