/// Why a [`ZlibWriter`](crate::ZlibWriter) call stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZlibError<E> {
    /// The sink refused bytes. The error is the sink's own, passed through unchanged.
    Sink(E),
    /// The compressor refused its own state, or the writer was used after an error. Input bytes never
    /// reach this variant: the encoder maps it to `internal-error`.
    Internal,
}
