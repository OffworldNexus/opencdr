//! The upright page of an orientation that needs the whole page before its first row (design §4.5): orientations 3 to 8
//! reorder the stored picture, so its first upright row can come only from its last stored rows. The page is held as the
//! output page after the fit, `C` bytes per pixel, reserved fallibly; a host that refuses the memory ends the run as
//! `internal-error` after its own `memory-exceeded` record, never a panic.
//!
//! The stored output rows arrive in order; each pixel is placed at the upright position that
//! [`Orientation::map`] names for it, which is a bijection onto the upright page, so every pixel is written once.

use opencdr_core::Orientation;

use super::error::DecodeError;

/// The upright page, filled as the stored output rows arrive.
pub struct Upright {
    buf: Vec<u8>,
    width: usize,
    stored: (u32, u32),
    orientation: Orientation,
    pixel_bytes: usize,
    next_row: u32,
}

impl Upright {
    /// An upright page of `width × height` pixels of `pixel_bytes` bytes each, fed by stored rows of `stored` pixels.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] for a zero pixel size, a size that does not fit, or a refused reservation.
    pub fn new(
        (width, height): (u32, u32),
        stored: (u32, u32),
        orientation: Orientation,
        pixel_bytes: usize,
    ) -> Result<Self, DecodeError> {
        if pixel_bytes == 0 {
            return Err(DecodeError::Internal);
        }
        let len = usize::try_from(width)
            .ok()
            .and_then(|w| w.checked_mul(usize::try_from(height).ok()?))
            .and_then(|pixels| pixels.checked_mul(pixel_bytes))
            .ok_or(DecodeError::Internal)?;
        let mut buf = Vec::new();
        buf.try_reserve_exact(len)
            .map_err(|_| DecodeError::Internal)?;
        buf.resize(len, 0);
        Ok(Self {
            buf,
            width: usize::try_from(width).map_err(|_| DecodeError::Internal)?,
            stored,
            orientation,
            pixel_bytes,
            next_row: 0,
        })
    }

    /// Places the next stored output row. Its pixels go where the orientation puts them upright.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] for a row past the stored picture, a row that is not whole pixels, or a position the
    /// orientation does not name.
    pub fn place(&mut self, row: &[u8]) -> Result<(), DecodeError> {
        let y = self.next_row;
        self.next_row = y.checked_add(1).ok_or(DecodeError::Internal)?;
        let (stored_width, stored_height) = self.stored;
        // A stored row holds the stored picture's width, which the upright width only equals without a swap.
        let stored_row = usize::try_from(stored_width)
            .ok()
            .and_then(|w| w.checked_mul(self.pixel_bytes))
            .ok_or(DecodeError::Internal)?;
        if y >= stored_height || row.len() != stored_row {
            return Err(DecodeError::Internal);
        }
        for (x, pixel) in row.chunks_exact(self.pixel_bytes).enumerate() {
            let x = u32::try_from(x).map_err(|_| DecodeError::Internal)?;
            let (upright_x, upright_y) = self
                .orientation
                .map(x, y, stored_width, stored_height)
                .ok_or(DecodeError::Internal)?;
            let index = usize::try_from(upright_y)
                .ok()
                .and_then(|row| row.checked_mul(self.width))
                .and_then(|row| row.checked_add(usize::try_from(upright_x).ok()?))
                .and_then(|pixel| pixel.checked_mul(self.pixel_bytes))
                .ok_or(DecodeError::Internal)?;
            let end = index
                .checked_add(self.pixel_bytes)
                .ok_or(DecodeError::Internal)?;
            self.buf
                .get_mut(index..end)
                .ok_or(DecodeError::Internal)?
                .copy_from_slice(pixel);
        }
        Ok(())
    }

    /// The upright rows, top to bottom, each `width × pixel_bytes` bytes.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when a row size does not fit.
    pub fn rows(&self) -> Result<impl Iterator<Item = &[u8]>, DecodeError> {
        let row = self.pixel_row_bytes()?;
        Ok(self.buf.chunks_exact(row))
    }

    /// The bytes of one upright row.
    fn pixel_row_bytes(&self) -> Result<usize, DecodeError> {
        self.width
            .checked_mul(self.pixel_bytes)
            .filter(|bytes| *bytes > 0)
            .ok_or(DecodeError::Internal)
    }
}

/// The pixels of one stored row, reversed: orientation 2 mirrors each row in place of a whole-page buffer.
///
/// # Errors
///
/// [`DecodeError::Internal`] for a row that is not whole pixels or a zero pixel size.
pub fn mirror_row(row: &[u8], pixel_bytes: usize, out: &mut Vec<u8>) -> Result<(), DecodeError> {
    if pixel_bytes == 0 || !row.len().is_multiple_of(pixel_bytes) {
        return Err(DecodeError::Internal);
    }
    out.clear();
    for pixel in row.chunks_exact(pixel_bytes).rev() {
        out.extend_from_slice(pixel);
    }
    Ok(())
}
