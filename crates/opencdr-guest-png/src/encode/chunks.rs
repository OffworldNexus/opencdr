//! The output side: PNG chunks, written through the `write` import (PNG 1.2 and the APNG extension). [`Output`]
//! writes whole chunks, piece by piece and without a copy; [`DataStream`] cuts the compressed bytes of one zlib
//! stream into `IDAT` (first frame) or `fdAT` (later frames) chunks of at most [`IDAT_BYTES`] each.

use super::crc::Crc32;
use super::error::EncodeError;

/// The PNG file signature.
const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The most compressed bytes one `IDAT` or `fdAT` payload carries (the sequence number of `fdAT` excluded).
pub const IDAT_BYTES: usize = 32 * 1024;

/// The longest chunk body PNG allows (`2^31 - 1`).
const LENGTH_LIMIT: usize = 0x7FFF_FFFF;

/// Writes PNG chunks. Each piece of a chunk (its length, type, body parts and CRC) is one host call, taken from the
/// caller's own slices, so a chunk costs no buffer. It also holds the APNG sequence number, which every `fcTL` and
/// `fdAT` takes in turn.
pub struct Output<W> {
    write: W,
    seq: u32,
}

impl<W: FnMut(&[u8]) -> i64> Output<W> {
    /// An output over the `write` import.
    pub const fn new(write: W) -> Self {
        Self { write, seq: 0 }
    }

    /// Writes the eight-byte PNG signature.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the host refuses the write.
    pub fn signature(&mut self) -> Result<(), EncodeError> {
        emit(&mut self.write, &SIGNATURE)
    }

    /// Writes one chunk: its length, `ty`, the concatenation of `parts`, and the CRC over `ty` and the parts.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a body over the PNG length limit, or a refused write.
    pub fn chunk(&mut self, ty: [u8; 4], parts: &[&[u8]]) -> Result<(), EncodeError> {
        let body = parts
            .iter()
            .try_fold(0_usize, |sum, part| sum.checked_add(part.len()))
            .filter(|total| *total <= LENGTH_LIMIT)
            .ok_or(EncodeError::Internal)?;
        let length = u32::try_from(body).map_err(|_| EncodeError::Internal)?;
        let mut crc = Crc32::new();
        emit(&mut self.write, &length.to_be_bytes())?;
        emit(&mut self.write, &ty)?;
        crc.update(&ty);
        for part in parts {
            crc.update(part);
            if !part.is_empty() {
                emit(&mut self.write, part)?;
            }
        }
        emit(&mut self.write, &crc.finish().to_be_bytes())
    }

    /// The next APNG sequence number, shared by `fcTL` and `fdAT`.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] past `u32::MAX` chunks, which no output within the byte caps can reach.
    pub fn next_seq(&mut self) -> Result<u32, EncodeError> {
        let current = self.seq;
        self.seq = current.checked_add(1).ok_or(EncodeError::Internal)?;
        Ok(current)
    }
}

/// Makes one host call with `bytes`; the host must take all of them.
fn emit<W: FnMut(&[u8]) -> i64>(write: &mut W, bytes: &[u8]) -> Result<(), EncodeError> {
    let wanted = i64::try_from(bytes.len()).map_err(|_| EncodeError::Internal)?;
    if write(bytes) == wanted {
        Ok(())
    } else {
        Err(EncodeError::Internal)
    }
}

/// Which chunk carries a frame's compressed data: `IDAT` for the first frame, `fdAT` (with a sequence number) for
/// the frames after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataKind {
    /// Image data (the first frame, and every still image).
    Idat,
    /// Animation frame data after the first (`fdAT`).
    FdAt,
}

/// The compressed bytes of one zlib stream, held up to one chunk. Feeding it never holds more than
/// [`IDAT_BYTES`] of them.
pub struct DataStream {
    pending: Vec<u8>,
    kind: DataKind,
}

impl DataStream {
    /// An empty stream of `kind`, with its buffer reserved.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the buffer cannot be reserved.
    pub fn new(kind: DataKind) -> Result<Self, EncodeError> {
        let mut pending = Vec::new();
        pending
            .try_reserve_exact(IDAT_BYTES)
            .map_err(|_| EncodeError::Internal)?;
        Ok(Self { pending, kind })
    }

    /// Appends `bytes` and writes every full chunk they complete.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a refused write, or a fill that makes no progress.
    pub fn feed<W: FnMut(&[u8]) -> i64>(
        &mut self,
        out: &mut Output<W>,
        mut bytes: &[u8],
    ) -> Result<(), EncodeError> {
        while !bytes.is_empty() {
            let room = IDAT_BYTES.saturating_sub(self.pending.len());
            let take = room.min(bytes.len());
            if take == 0 {
                return Err(EncodeError::Internal);
            }
            let (head, tail) = bytes.split_at_checked(take).ok_or(EncodeError::Internal)?;
            self.pending.extend_from_slice(head);
            bytes = tail;
            if self.pending.len() == IDAT_BYTES {
                self.emit(out)?;
            }
        }
        Ok(())
    }

    /// Writes the last, possibly short, chunk. A zlib stream always has at least one byte, so the frame has at
    /// least one data chunk.
    ///
    /// # Errors
    ///
    /// As [`DataStream::feed`].
    pub fn finish<W: FnMut(&[u8]) -> i64>(
        mut self,
        out: &mut Output<W>,
    ) -> Result<(), EncodeError> {
        if self.pending.is_empty() {
            return Ok(());
        }
        self.emit(out)
    }

    fn emit<W: FnMut(&[u8]) -> i64>(&mut self, out: &mut Output<W>) -> Result<(), EncodeError> {
        match self.kind {
            DataKind::Idat => out.chunk(*b"IDAT", &[self.pending.as_slice()])?,
            DataKind::FdAt => {
                let seq = out.next_seq()?.to_be_bytes();
                let parts: [&[u8]; 2] = [&seq, &self.pending];
                out.chunk(*b"fdAT", &parts)?;
            }
        }
        self.pending.clear();
        Ok(())
    }
}
