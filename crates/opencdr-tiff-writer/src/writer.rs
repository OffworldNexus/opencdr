//! The pure TIFF writer: one page at a time, appended to the sink, with no I/O of its own.
//!
//! The sequence per page is [`TiffWriter::begin_page`], [`TiffWriter::push_rows`] (any number of calls, whole rows
//! only) and [`TiffWriter::end_page`]. Raw pages write their IFD at `begin_page` and stream their rows, so their memory
//! is one band and the page is checked against the ceiling before any row is read. Deflate pages compress each strip as
//! it completes and hold the compressed strips; their IFD and strips are written at `end_page`, once the page's sizes are
//! known. Nothing carries across pages.

use crate::error::WriteError;
use crate::ifd::{self, HEADER, HEADER_LEN, NEXT_IFD_ALLOWANCE, Plan};
use crate::limits::WriterLimits;
use crate::out::Out;
use crate::spec::{Compression, PageSpec, Shape};
use crate::strips::{Strips, compress_strip};
use opencdr_core::status::CLASSIC_TIFF_CEILING;

/// Writes classic TIFF pages to `sink`, appending only. `S` takes each run of bytes whole, or refuses it.
pub struct TiffWriter<S> {
    out: Out<S>,
    ceiling: u64,
    hold_max: usize,
    page: Option<Page>,
}

/// The state of the page in progress.
struct Page {
    shape: Shape,
    compression: Compression,
    more: bool,
    /// The offset of the page's IFD, fixed when the page began.
    start: u64,
    /// Whether a raw page's data is followed by a pad byte (raw pages only; set at `begin_page`).
    pad: bool,
    /// Rows received so far.
    rows_done: u64,
    /// The raw rows of the strip being filled (Deflate only).
    strip: Vec<u8>,
    /// The compressed strips, back to back (Deflate only).
    held: Vec<u8>,
    /// The compressed length of each strip, in order (Deflate only).
    lengths: Vec<u32>,
}

impl<S: FnMut(&[u8]) -> Result<(), WriteError>> TiffWriter<S> {
    /// A writer over `sink` under `limits`. A ceiling above the classic TIFF ceiling is clamped to it.
    pub fn new(sink: S, limits: WriterLimits) -> Self {
        Self {
            out: Out::new(sink),
            ceiling: limits.ceiling.min(CLASSIC_TIFF_CEILING),
            hold_max: limits.hold_max,
            page: None,
        }
    }

    /// Starts a page. A raw page's IFD and its ceiling check come now, before any row is pushed.
    ///
    /// # Errors
    ///
    /// [`WriteError::Spec`] for a page outside the table, [`WriteError::OutputBytesExceeded`] when the page would pass
    /// the ceiling, and [`WriteError::Internal`] when a page is already open or the sink refuses.
    pub fn begin_page(
        &mut self,
        spec: PageSpec,
        compression: Compression,
        more_pages: bool,
    ) -> Result<(), WriteError> {
        if self.page.is_some() {
            return Err(WriteError::Internal);
        }
        let shape = spec.shape()?;
        let start = match self.out.written() {
            0 => HEADER_LEN,
            written => written,
        };
        let mut page = Page {
            shape,
            compression,
            more: more_pages,
            start,
            pad: false,
            rows_done: 0,
            strip: Vec::new(),
            held: Vec::new(),
            lengths: Vec::new(),
        };
        match compression {
            Compression::None => {
                let raw = Strips::Bands(shape.geometry);
                let plan = ifd::plan(shape, compression, raw, start, more_pages)?;
                self.check_ceiling(plan.start, plan.total)?;
                self.write_ifd(&plan, raw)?;
                page.pad = plan.pad;
            }
            Compression::Deflate => {
                let first = shape.geometry.band_len(0).ok_or(WriteError::Internal)?;
                let capacity = usize::try_from(first).map_err(|_| WriteError::TooLarge)?;
                page.strip
                    .try_reserve_exact(capacity)
                    .map_err(|_| WriteError::Internal)?;
            }
        }
        self.page = Some(page);
        Ok(())
    }

    /// Appends rows of the open page. `rows` holds whole rows of little-endian samples, and the rows of a page must
    /// add up to its height.
    ///
    /// # Errors
    ///
    /// [`WriteError::Rows`] for a slice that is not whole rows or rows past the height, [`WriteError::Internal`] when no
    /// page is open, and [`WriteError::OutputBytesExceeded`] when a Deflate page would hold more than `hold_max`.
    pub fn push_rows(&mut self, rows: &[u8]) -> Result<(), WriteError> {
        let Self {
            out,
            page,
            hold_max,
            ..
        } = self;
        let page = page.as_mut().ok_or(WriteError::Internal)?;
        let row_bytes = usize::try_from(page.shape.row_bytes).map_err(|_| WriteError::TooLarge)?;
        if row_bytes == 0 || rows.len().checked_rem(row_bytes) != Some(0) {
            return Err(WriteError::Rows);
        }
        let count = rows
            .len()
            .checked_div(row_bytes)
            .and_then(|whole| u64::try_from(whole).ok())
            .ok_or(WriteError::Rows)?;
        let done = page.rows_done.checked_add(count).ok_or(WriteError::Rows)?;
        if done > u64::from(page.shape.height) {
            return Err(WriteError::Rows);
        }
        match page.compression {
            Compression::None => out.put(rows)?,
            Compression::Deflate => page.push_deflate(rows, *hold_max)?,
        }
        page.rows_done = done;
        Ok(())
    }

    /// Ends the open page: checks its rows, then writes what its strips still need (a Deflate page's IFD and strips,
    /// and the pad byte a following page needs).
    ///
    /// # Errors
    ///
    /// [`WriteError::Rows`] when the rows do not add up to the height, [`WriteError::OutputBytesExceeded`] when the
    /// Deflate page would pass the ceiling, and [`WriteError::Internal`] when no page is open or the sink refuses.
    pub fn end_page(&mut self) -> Result<(), WriteError> {
        let page = self.page.take().ok_or(WriteError::Internal)?;
        if page.rows_done != u64::from(page.shape.height) {
            return Err(WriteError::Rows);
        }
        match page.compression {
            Compression::None => {
                if page.pad {
                    self.out.put(&[0])?;
                }
            }
            Compression::Deflate => {
                if !page.strip.is_empty() {
                    return Err(WriteError::Internal);
                }
                let strips = Strips::Held(&page.lengths);
                let plan = ifd::plan(page.shape, page.compression, strips, page.start, page.more)?;
                self.check_ceiling(plan.start, plan.total)?;
                self.write_ifd(&plan, strips)?;
                self.write_held(&page, &plan)?;
            }
        }
        Ok(())
    }

    /// Writes the held strips of a Deflate page, in order, then its pad byte.
    fn write_held(&mut self, page: &Page, plan: &Plan) -> Result<(), WriteError> {
        let mut cursor = 0_usize;
        for len in &page.lengths {
            let width = usize::try_from(*len).map_err(|_| WriteError::TooLarge)?;
            let end = cursor.checked_add(width).ok_or(WriteError::Internal)?;
            let part = page.held.get(cursor..end).ok_or(WriteError::Internal)?;
            self.out.put(part)?;
            cursor = end;
        }
        if plan.pad {
            self.out.put(&[0])?;
        }
        Ok(())
    }

    /// Writes the file header if nothing is written yet, then the page's IFD (and its out-of-line arrays).
    fn write_ifd(&mut self, plan: &Plan, strips: Strips<'_>) -> Result<(), WriteError> {
        if self.out.written() == 0 {
            self.out.put(&HEADER)?;
        }
        if self.out.written() != plan.start {
            return Err(WriteError::Internal);
        }
        ifd::write(&mut self.out, plan, strips)
    }

    /// Refuses a page whose bytes, with the room the next IFD needs, would pass the ceiling.
    fn check_ceiling(&self, start: u64, total: u64) -> Result<(), WriteError> {
        let end = start
            .checked_add(total)
            .and_then(|end| end.checked_add(NEXT_IFD_ALLOWANCE))
            .ok_or(WriteError::OutputBytesExceeded)?;
        if end > self.ceiling {
            Err(WriteError::OutputBytesExceeded)
        } else {
            Ok(())
        }
    }
}

impl Page {
    /// Takes Deflate rows: fills the current strip, and compresses it each time it completes.
    fn push_deflate(&mut self, mut rest: &[u8], hold_max: usize) -> Result<(), WriteError> {
        while !rest.is_empty() {
            let index = u64::try_from(self.lengths.len()).map_err(|_| WriteError::Internal)?;
            let strip_len = self
                .shape
                .geometry
                .band_len(index)
                .ok_or(WriteError::Internal)?;
            let strip_len = usize::try_from(strip_len).map_err(|_| WriteError::TooLarge)?;
            let room = strip_len
                .checked_sub(self.strip.len())
                .ok_or(WriteError::Internal)?;
            let take = room.min(rest.len());
            if take == 0 {
                return Err(WriteError::Internal);
            }
            let (head, tail) = rest.split_at_checked(take).ok_or(WriteError::Internal)?;
            self.strip
                .try_reserve(head.len())
                .map_err(|_| WriteError::Internal)?;
            self.strip.extend_from_slice(head);
            rest = tail;
            if self.strip.len() == strip_len {
                compress_strip(&self.strip, &mut self.held, &mut self.lengths, hold_max)?;
                self.strip.clear();
            }
        }
        Ok(())
    }
}
