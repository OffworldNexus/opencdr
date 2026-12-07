//! The natural size of a PNG of one layout and size: the largest file that picture can take, incompressible. Its raw
//! rows carry one filter byte each (and each Adam7 pass its own), deflated as stored blocks, so the total is exact
//! for an incompressible picture and an upper bound for any other.

use opencdr_ir::Layout;

use super::expr::ModelError;

/// The Adam7 passes as `(x offset, y offset, x step, y step)`.
const PASSES: [(u64, u64, u64, u64); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// The largest stored deflate block: 65,535 bytes.
const STORED_BLOCK: u64 = 65_535;
/// The header of each stored block: one byte of flags, then `LEN` and `NLEN`.
const BLOCK_HEADER: u64 = 5;
/// The zlib wrapper: a two-byte header and the four-byte Adler-32.
const ZLIB_WRAPPER: u64 = 6;
/// Everything but the IDAT data: the signature (8), IHDR (25), the IDAT chunk's length, type and CRC (12) and IEND (12).
const PNG_FIXED: u64 = 8 + 25 + 12 + 12;

/// The natural file size of a PNG of `layout` at `width × height`, Adam7-interlaced or not.
///
/// # Errors
///
/// [`ModelError::Overflow`] when a size does not fit in 64 bits.
pub fn natural_file_bytes(
    layout: Layout,
    width: u32,
    height: u32,
    interlaced: bool,
) -> Result<u64, ModelError> {
    let pixel = layout.bytes_per_pixel();
    let (width, height) = (u64::from(width), u64::from(height));
    let raw = if interlaced {
        adam7_raw_bytes(pixel, width, height)?
    } else {
        scanline_raw_bytes(pixel, width, height)?
    };
    let blocks = raw.div_ceil(STORED_BLOCK).max(1);
    let deflated = blocks
        .checked_mul(BLOCK_HEADER)
        .and_then(|headers| raw.checked_add(headers))
        .and_then(|data| data.checked_add(ZLIB_WRAPPER))
        .ok_or(ModelError::Overflow)?;
    PNG_FIXED.checked_add(deflated).ok_or(ModelError::Overflow)
}

/// The raw bytes of `height` rows of `width` pixels, one filter byte per row.
fn scanline_raw_bytes(pixel: u64, width: u64, height: u64) -> Result<u64, ModelError> {
    width
        .checked_mul(pixel)
        .and_then(|row| row.checked_add(1))
        .and_then(|row| row.checked_mul(height))
        .ok_or(ModelError::Overflow)
}

/// The raw bytes of every non-empty Adam7 pass.
fn adam7_raw_bytes(pixel: u64, width: u64, height: u64) -> Result<u64, ModelError> {
    let mut total: u64 = 0;
    for (x_offset, y_offset, x_step, y_step) in PASSES {
        let pass_width = width.saturating_sub(x_offset).div_ceil(x_step);
        let pass_height = height.saturating_sub(y_offset).div_ceil(y_step);
        if pass_width == 0 || pass_height == 0 {
            continue;
        }
        let pass = scanline_raw_bytes(pixel, pass_width, pass_height)?;
        total = total.checked_add(pass).ok_or(ModelError::Overflow)?;
    }
    Ok(total)
}
