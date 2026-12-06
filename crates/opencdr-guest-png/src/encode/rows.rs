//! Rows: one band of IR samples becomes filtered PNG scanlines, written into the frame's zlib stream. The band is
//! read into the frame buffer and never copied whole. Three row-sized buffers exist at most: the row above (the
//! filter's reference), the filtered line being written, and, for 16-bit layouts only, the row with its samples
//! byte-swapped to big-endian. Each is at most one row, and one row is at most one band.

use opencdr_zlib::ZlibWriter;

use super::error::EncodeError;
use super::filter::{choose, residuals};

/// The filter state of one image: the previous scanline (zeros before the first row), the filtered line, and for
/// 16-bit layouts the swapped row.
pub struct RowPipeline {
    row_bytes: usize,
    bpp: usize,
    sixteen: bool,
    prev: Vec<u8>,
    swapped: Vec<u8>,
    line: Vec<u8>,
    rows: u64,
}

impl RowPipeline {
    /// A pipeline for rows of `row_bytes` bytes, `bpp` bytes per pixel, with its buffers reserved. The swap buffer is
    /// reserved only for 16-bit samples.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a zero row, or a buffer that cannot be reserved.
    pub fn new(row_bytes: usize, bpp: usize, sixteen: bool) -> Result<Self, EncodeError> {
        if row_bytes == 0 || bpp == 0 {
            return Err(EncodeError::Internal);
        }
        let line_bytes = row_bytes.checked_add(1).ok_or(EncodeError::Internal)?;
        let mut prev = Vec::new();
        let mut swapped = Vec::new();
        let mut line = Vec::new();
        prev.try_reserve_exact(row_bytes)
            .map_err(|_| EncodeError::Internal)?;
        line.try_reserve_exact(line_bytes)
            .map_err(|_| EncodeError::Internal)?;
        if sixteen {
            swapped
                .try_reserve_exact(row_bytes)
                .map_err(|_| EncodeError::Internal)?;
        }
        Ok(Self {
            row_bytes,
            bpp,
            sixteen,
            prev,
            swapped,
            line,
            rows: 0,
        })
    }

    /// Starts an image: the row above the first row is zeros, and no row has been written.
    pub fn start_image(&mut self) {
        self.prev.clear();
        self.prev.resize(self.row_bytes, 0);
        self.rows = 0;
    }

    /// Filters every row of `band` into `zlib`. A band is a whole number of rows; any other length is a guard
    /// failure.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a band that is not whole rows, or a zlib or sink refusal.
    pub fn band<S>(&mut self, zlib: &mut ZlibWriter<S>, band: &[u8]) -> Result<(), EncodeError>
    where
        S: FnMut(&[u8]) -> Result<(), EncodeError>,
    {
        if band.len().checked_rem(self.row_bytes) != Some(0) {
            return Err(EncodeError::Internal);
        }
        for row in band.chunks_exact(self.row_bytes) {
            self.row(zlib, row)?;
        }
        Ok(())
    }

    /// Filters one row, writes it, and keeps it as the row above.
    fn row<S>(&mut self, zlib: &mut ZlibWriter<S>, row: &[u8]) -> Result<(), EncodeError>
    where
        S: FnMut(&[u8]) -> Result<(), EncodeError>,
    {
        let cur: &[u8] = if self.sixteen {
            swap_samples(&mut self.swapped, row)?;
            &self.swapped
        } else {
            row
        };
        if cur.len() != self.prev.len() {
            return Err(EncodeError::Internal);
        }
        let filter = choose(cur, &self.prev, self.bpp);
        self.line.clear();
        self.line.push(filter.code());
        self.line
            .extend(residuals(filter, cur, &self.prev, self.bpp));
        zlib.write(&self.line).map_err(EncodeError::from_zlib)?;
        self.prev.clear();
        self.prev.extend_from_slice(cur);
        self.rows = self.rows.checked_add(1).ok_or(EncodeError::Internal)?;
        Ok(())
    }

    /// Checks that the image had exactly `height` rows: a page's band lengths sum to its height, so any other
    /// count is a guard failure.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the row count differs from `height`.
    pub fn check_complete(&self, height: u64) -> Result<(), EncodeError> {
        if self.rows == height {
            Ok(())
        } else {
            Err(EncodeError::Internal)
        }
    }
}

/// Copies `src` into `dst` with each 16-bit sample byte-swapped: the IR stores little-endian samples, PNG stores
/// big-endian ones. An odd-length row is a guard failure.
fn swap_samples(dst: &mut Vec<u8>, src: &[u8]) -> Result<(), EncodeError> {
    if src.len().checked_rem(2) != Some(0) {
        return Err(EncodeError::Internal);
    }
    dst.clear();
    let (pairs, _) = src.as_chunks::<2>();
    for &[low, high] in pairs {
        dst.push(high);
        dst.push(low);
    }
    if dst.len() == src.len() {
        Ok(())
    } else {
        Err(EncodeError::Internal)
    }
}
