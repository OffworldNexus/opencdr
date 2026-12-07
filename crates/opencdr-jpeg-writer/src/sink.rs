//! The output side: the crate's writer trait over the `write` import. The crate emits a byte at a time, so the bytes are
//! gathered into a block and the import is called once per block, never once per coded byte. The block is the only buffer
//! the output holds, so memory stays flat.
//!
//! The sink shares a `halted` flag with the row source. The flag is set when a row cannot be read or the host refuses a
//! block; from then on every write is refused, so the crate stops at its next write instead of encoding the rest of the
//! picture. The sink never seeks. A refused write is returned to the crate as its `Write` error, whose text is empty: the
//! host's own record of the refusal decides the outcome, not this text.

use core::cell::Cell;

use jpeg_encoder::{EncodingError, JfifWrite};

use crate::error::EncodeError;

/// The size of the gather block: one import call moves at most this many bytes.
pub const BLOCK_BYTES: usize = 4096;

/// The `write` import as the JPEG writer's sink. `write` takes a whole slice and returns whether the host took all of it.
pub struct Sink<'h, W> {
    write: W,
    block: Vec<u8>,
    halted: &'h Cell<bool>,
}

impl<'h, W: FnMut(&[u8]) -> bool> Sink<'h, W> {
    /// A sink over `write`, empty, that refuses every write once `halted` is set.
    pub fn new(write: W, halted: &'h Cell<bool>) -> Self {
        Self {
            write,
            block: Vec::with_capacity(BLOCK_BYTES),
            halted,
        }
    }

    /// Passes the gathered bytes to the host. Call once the crate has finished, so the last block is not left behind.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the output was halted, or the host refused the block.
    pub fn flush(&mut self) -> Result<(), EncodeError> {
        self.flush_block().map_err(|_| EncodeError::Internal)
    }

    /// Gathers `bytes` into the block, passing the block on whenever it fills.
    fn put(&mut self, bytes: &[u8]) -> Result<(), EncodingError> {
        for &byte in bytes {
            if self.halted.get() {
                return Err(refusal());
            }
            self.block.push(byte);
            if self.block.len() == BLOCK_BYTES {
                self.flush_block()?;
            }
        }
        Ok(())
    }

    /// Passes the gathered bytes to the host and empties the block. A refusal halts the output for good.
    fn flush_block(&mut self) -> Result<(), EncodingError> {
        if self.halted.get() {
            return Err(refusal());
        }
        if self.block.is_empty() {
            return Ok(());
        }
        if !(self.write)(&self.block) {
            self.halted.set(true);
            return Err(refusal());
        }
        self.block.clear();
        Ok(())
    }
}

impl<W: FnMut(&[u8]) -> bool> JfifWrite for Sink<'_, W> {
    fn write_all(&mut self, buf: &[u8]) -> Result<(), EncodingError> {
        self.put(buf)
    }
}

/// The crate's error for a refused or halted write. Its text is empty, so no byte of the output or the input is carried in it.
fn refusal() -> EncodingError {
    EncodingError::Write(String::new())
}
