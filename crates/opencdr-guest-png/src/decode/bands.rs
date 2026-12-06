//! The band writer (design §4.4, ADR-0002 decision 1): output rows are gathered into the page's bands, and each full band
//! is one `Rows` frame. The band lengths come from the IR's own geometry, so the writer and the verifier cannot
//! disagree about where a band ends. Memory is one band (at most `BAND_BYTES`), never the page.

use opencdr_guest::{Frame, FrameWriter};
use opencdr_ir::Geometry;

use super::error::DecodeError;

/// Writes the frames of one page, buffering output rows into bands.
pub struct Bands<W> {
    writer: FrameWriter<W>,
    geometry: Geometry,
    band: u64,
    buf: Vec<u8>,
}

impl<W: FnMut(&[u8]) -> i64> Bands<W> {
    /// A band writer for a page of `geometry`, sending every frame to `write`. The band buffer is reserved fallibly
    /// at the largest band.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when the geometry has no band or the buffer cannot be reserved.
    pub fn new(write: W, geometry: Geometry) -> Result<Self, DecodeError> {
        let largest = geometry.band_len(0).ok_or(DecodeError::Internal)?;
        let mut buf = Vec::new();
        buf.try_reserve_exact(usize::try_from(largest).map_err(|_| DecodeError::Internal)?)
            .map_err(|_| DecodeError::Internal)?;
        Ok(Self {
            writer: FrameWriter::new(write),
            geometry,
            band: 0,
            buf,
        })
    }

    /// Writes one frame that is not a band row: `Begin`, the header, a frame start or `End`.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when the host refuses the frame or the frame is not canonical IR.
    pub fn frame(&mut self, frame: &Frame<'_>) -> Result<(), DecodeError> {
        self.writer
            .write_frame(frame)
            .map_err(|_| DecodeError::Internal)
    }

    /// Appends one output row. When the band is full it is written as one `Rows` frame.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] for a row past the page's bands, or a refused write.
    pub fn push(&mut self, row: &[u8]) -> Result<(), DecodeError> {
        let len = self
            .geometry
            .band_len(self.band)
            .ok_or(DecodeError::Internal)?;
        let next = self
            .buf
            .len()
            .checked_add(row.len())
            .ok_or(DecodeError::Internal)?;
        if u64::try_from(next).map_err(|_| DecodeError::Internal)? > len {
            return Err(DecodeError::Internal);
        }
        self.buf.extend_from_slice(row);
        if u64::try_from(self.buf.len()).map_err(|_| DecodeError::Internal)? == len {
            self.writer
                .write_frame(&Frame::Rows(&self.buf))
                .map_err(|_| DecodeError::Internal)?;
            self.buf.clear();
            self.band = self.band.saturating_add(1);
        }
        Ok(())
    }

    /// Checks that every band of the page was written.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when a band is missing or unfinished.
    pub fn finish(&self) -> Result<(), DecodeError> {
        if self.band == self.geometry.band_count() && self.buf.is_empty() {
            Ok(())
        } else {
            Err(DecodeError::Internal)
        }
    }
}
