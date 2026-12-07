//! The rows of one page, as the JPEG encoder asks for them: row by row, in order, through `ImageBuffer::fill_buffers`.
//!
//! The encoder asks for the sixteen rows of each MCU row in turn, and repeats the last row of a picture that ends in a
//! partial MCU row. So the requests are non-decreasing: each row is read from the stream once, into one reserved row buffer,
//! and a repeated request is served from that buffer. A band is one `Rows` frame; the source accepts it when the first of its
//! rows is asked for. The rows are converted (RGB to YCbCr through the crate's own function) and pushed into the crate's
//! component buffers, exactly `width` samples per row.
//!
//! A failure cannot unwind out of `fill_buffers`, so it is kept here and the row is padded with zeros, which keeps every
//! buffer the length the crate expects. It also sets the flag the sink shares, so the crate's next write is refused and the
//! encode stops there. The caller checks the kept failure after the crate returns.

use core::cell::{Cell, RefCell};

use jpeg_encoder::{ImageBuffer, JpegColorType, rgb_to_ycbcr};
use opencdr_ir::{Geometry, Layout};

use crate::error::EncodeError;
use crate::plan::Plan;
use crate::source::BandSource;

/// The state the page's rows are read from: the stream, the band in hand, the row in hand, and the first failure, if any.
pub struct Rows<'h, R> {
    source: BandSource<R>,
    geometry: Geometry,
    layout: Layout,
    width: u16,
    height: u16,
    row_bytes: usize,
    next_band: u64,
    band_first: u64,
    band_end: u64,
    row: Vec<u8>,
    cached: Option<u64>,
    failure: Option<EncodeError>,
    halted: &'h Cell<bool>,
}

impl<'h, R: FnMut(u64, &mut [u8]) -> i64> Rows<'h, R> {
    /// The row state of `plan` over `source`, which must be positioned at the page's first `Rows` frame. Reserves the one
    /// row buffer. `halted` is the flag the sink shares: a failed row sets it.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the row buffer cannot be reserved.
    pub fn new(
        source: BandSource<R>,
        plan: &Plan,
        halted: &'h Cell<bool>,
    ) -> Result<Self, EncodeError> {
        let mut row = Vec::new();
        row.try_reserve_exact(plan.row_bytes)
            .map_err(|_| EncodeError::Internal)?;
        Ok(Self {
            source,
            geometry: plan.geometry,
            layout: plan.layout,
            width: plan.width,
            height: plan.height,
            row_bytes: plan.row_bytes,
            next_band: 0,
            band_first: 0,
            band_end: 0,
            row,
            cached: None,
            failure: None,
            halted,
        })
    }

    /// Ends the page: the source back to the caller, provided every band was read and nothing failed.
    ///
    /// # Errors
    ///
    /// The kept failure, or [`EncodeError::Internal`] when the page's bands were not all read.
    pub fn finish(self) -> Result<BandSource<R>, EncodeError> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.next_band == self.geometry.band_count() && self.band_end == u64::from(self.height) {
            Ok(self.source)
        } else {
            Err(EncodeError::Internal)
        }
    }

    /// Accepts bands until row `row` is in the band in hand. Each band is accepted once, in order; its body length is the one
    /// the geometry gives, so the source refuses any other length.
    fn cover(&mut self, row: u64) -> Result<(), EncodeError> {
        while row >= self.band_end {
            let rows_len = self
                .geometry
                .band_len(self.next_band)
                .ok_or(EncodeError::Internal)?;
            self.source.rows(rows_len)?;
            let row_bytes = u64::try_from(self.row_bytes).map_err(|_| EncodeError::Internal)?;
            let rows = rows_len
                .checked_div(row_bytes)
                .filter(|rows| *rows > 0)
                .ok_or(EncodeError::Internal)?;
            self.band_first = self.band_end;
            self.band_end = self
                .band_end
                .checked_add(rows)
                .ok_or(EncodeError::Internal)?;
            self.next_band = self.next_band.checked_add(1).ok_or(EncodeError::Internal)?;
        }
        Ok(())
    }

    /// Reads row `row` into the row buffer, unless it is already there. The row must lie in the band in hand.
    fn load(&mut self, row: u64) -> Result<(), EncodeError> {
        if self.cached == Some(row) {
            return Ok(());
        }
        self.cover(row)?;
        let within = row
            .checked_sub(self.band_first)
            .ok_or(EncodeError::Internal)?;
        let row_bytes = u64::try_from(self.row_bytes).map_err(|_| EncodeError::Internal)?;
        let start = within.checked_mul(row_bytes).ok_or(EncodeError::Internal)?;
        self.row.clear();
        self.row.resize(self.row_bytes, 0);
        self.source.row(start, &mut self.row)?;
        self.cached = Some(row);
        Ok(())
    }

    /// Keeps the first failure and halts the output, so the crate stops at its next write.
    fn fail(&mut self, failure: EncodeError) {
        if self.failure.is_none() {
            self.failure = Some(failure);
        }
        self.halted.set(true);
    }

    /// Fills the component buffers with row `row`, or with zeros when the row cannot be read (the failure is kept).
    fn fill(&mut self, row: u16, buffers: &mut [Vec<u8>; 4]) {
        let row = u64::from(row);
        if self.failure.is_some() {
            push_zeros(self.layout, usize::from(self.width), buffers);
            return;
        }
        match self.load(row) {
            Ok(()) => push_line(self.layout, &self.row, buffers),
            Err(failure) => {
                self.fail(failure);
                push_zeros(self.layout, usize::from(self.width), buffers);
            }
        }
    }
}

/// Pushes one row of samples into the component buffers: luma as it is, RGB converted to YCbCr.
fn push_line(layout: Layout, line: &[u8], buffers: &mut [Vec<u8>; 4]) {
    match layout {
        Layout::Rgb8 => {
            let (pixels, _) = line.as_chunks::<3>();
            for &[red, green, blue] in pixels {
                let (y, cb, cr) = rgb_to_ycbcr(red, green, blue);
                push3(buffers, y, cb, cr);
            }
        }
        _ => {
            if let Some(first) = buffers.first_mut() {
                first.extend_from_slice(line);
            }
        }
    }
}

/// Pushes `width` zero samples of the layout's shape, so the crate's rows stay whole after a failure.
fn push_zeros(layout: Layout, width: usize, buffers: &mut [Vec<u8>; 4]) {
    match layout {
        Layout::Rgb8 => {
            for _ in 0..width {
                push3(buffers, 0, 128, 128);
            }
        }
        _ => {
            if let Some(first) = buffers.first_mut() {
                first.resize(first.len().saturating_add(width), 0);
            }
        }
    }
}

/// Appends one YCbCr pixel to the three component buffers.
fn push3(buffers: &mut [Vec<u8>; 4], y: u8, cb: u8, cr: u8) {
    for (buffer, value) in buffers.iter_mut().zip([y, cb, cr]) {
        buffer.push(value);
    }
}

/// One page's rows as the crate reads them: a view of the shared [`Rows`] state, so the caller keeps that state after the
/// crate has consumed the image.
pub struct PageRows<'a, 'h, R> {
    state: &'a RefCell<Rows<'h, R>>,
    colour: JpegColorType,
}

impl<'a, 'h, R> PageRows<'a, 'h, R> {
    /// The view of `state`, whose colour type is `colour` (Luma for gray, YCbCr for RGB).
    pub const fn new(state: &'a RefCell<Rows<'h, R>>, colour: JpegColorType) -> Self {
        Self { state, colour }
    }
}

impl<R: FnMut(u64, &mut [u8]) -> i64> ImageBuffer for PageRows<'_, '_, R> {
    fn get_jpeg_color_type(&self) -> JpegColorType {
        self.colour
    }

    fn width(&self) -> u16 {
        self.state.borrow().width
    }

    fn height(&self) -> u16 {
        self.state.borrow().height
    }

    fn fill_buffers(&self, y: u16, buffers: &mut [Vec<u8>; 4]) {
        self.state.borrow_mut().fill(y, buffers);
    }
}
