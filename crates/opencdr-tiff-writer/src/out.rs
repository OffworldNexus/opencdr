//! The output side: the sink and the count of bytes it has taken. The writer never seeks, so the count is the file's
//! length, and every offset the writer states is a count it already holds.

use crate::error::WriteError;

/// Writes to the sink and counts the bytes it accepted.
pub(crate) struct Out<S> {
    sink: S,
    written: u64,
}

impl<S: FnMut(&[u8]) -> Result<(), WriteError>> Out<S> {
    /// An output over `sink`, at offset zero.
    pub(crate) const fn new(sink: S) -> Self {
        Self { sink, written: 0 }
    }

    /// The bytes the sink has taken so far: the offset of the next byte of the file.
    pub(crate) const fn written(&self) -> u64 {
        self.written
    }

    /// Passes `bytes` to the sink, whole, and counts them. An empty slice is no call.
    pub(crate) fn put(&mut self, bytes: &[u8]) -> Result<(), WriteError> {
        if bytes.is_empty() {
            return Ok(());
        }
        (self.sink)(bytes)?;
        let len = u64::try_from(bytes.len()).map_err(|_| WriteError::TooLarge)?;
        self.written = self.written.checked_add(len).ok_or(WriteError::TooLarge)?;
        Ok(())
    }
}
