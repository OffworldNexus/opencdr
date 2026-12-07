//! The store data of one guest instance (design §4.2): the bytes the guest may read, the host's own
//! records of the attempt, its poison flag, its memory limiter and, for a decoder or an encoder, its side
//! of the lockstep pipeline. A fresh `Guest` is made for every instance, so nothing of one run reaches the
//! next (WALL-3). Wasmtime requires store data to be `'static`, so every field owns what it holds.

use std::sync::Arc;

use wasmtime::{ResourceLimiter, StoreLimits};

use crate::config::ImportFuel;
use crate::link::Link;

/// A fact the host recorded while a guest ran. The first record of an attempt is its outcome, in
/// data order (ADR-0001 decision 8); a later one is never reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Record {
    /// A checked import's fuel debit exceeded the store's fuel.
    Fuel,
    /// The memory limiter refused a growth.
    Memory,
    /// A checked import refused its arguments.
    Refused(Refusal),
}

/// Why a checked import refused its call (ADR-0001 decision 4: steps 1 and 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// A range did not fit guest memory, or an offset plus a length overflowed `u64`.
    Range,
    /// The call reached past the role's read window (the identify prefix).
    ReadCap,
    /// A decoder frame was shorter than its prefix or longer than `8 + BAND_BYTES`: `invalid-ir`.
    FrameSize,
    /// A decoder's cumulative IR bytes would pass `max_ir_bytes`: `ir-bytes-exceeded`.
    IrBytes,
    /// An encoder's cumulative output would pass `max_output_bytes`: `output-bytes-exceeded`.
    OutputBytes,
    /// An encoder read below the current frame, or past what the verifier has accepted: its own bug.
    EncoderWindow,
}

/// The decoder's side of the pipeline: its link to the host, and its cumulative IR bytes.
pub(crate) struct DecoderSide {
    /// The lockstep handoff shared with the host and the encoder.
    pub(crate) link: Arc<Link>,
    /// The IR bytes the decoder has written so far.
    pub(crate) ir_bytes: u64,
    /// The cumulative IR byte cap of the attempt.
    pub(crate) max_ir_bytes: u64,
}

/// The encoder's side of the pipeline: its link, and the output it has appended.
pub(crate) struct EncoderSide {
    /// The lockstep handoff shared with the host and the decoder.
    pub(crate) link: Arc<Link>,
    /// The bytes the encoder has written so far.
    pub(crate) output: Vec<u8>,
    /// The output byte cap of the attempt.
    pub(crate) max_output_bytes: u64,
}

/// Which pipeline side a guest is, if any. Identify and the verifier have none.
#[derive(Default)]
pub(crate) enum Pipe {
    /// No pipeline: the identify guest, which reads only its input.
    #[default]
    None,
    /// A decoder: its `write` hands frames to the host.
    Decoder(DecoderSide),
    /// An encoder: its `read` takes the verified frames, and its `write` appends the output.
    Encoder(EncoderSide),
}

/// The store data of a guest instance. Wasmtime requires store data to be `'static`, so it owns its
/// bytes (shared, so the import can copy from them while it holds the caller).
pub(crate) struct Guest {
    /// The bytes the `read` import serves: the document for the decoder, the first bytes for identify.
    pub(crate) input: Arc<[u8]>,
    /// The document's length. It can exceed `input` when `input` holds only the identify prefix.
    pub(crate) input_len: u64,
    /// The largest `offset + len` the `read` import accepts: the identify prefix, or the whole input.
    pub(crate) read_cap: u64,
    /// The fuel each checked import debits.
    pub(crate) import_fuel: ImportFuel,
    /// The first host record of the attempt, if any.
    pub(crate) first: Option<Record>,
    /// Set by the first refusal: every later import traps and no export is called again (OD-10).
    pub(crate) poisoned: bool,
    /// The store's memory and table limits.
    pub(crate) limits: StoreLimits,
    /// The guest's side of the pipeline.
    pub(crate) pipe: Pipe,
    /// The largest memory size the limiter has allowed, in bytes, instantiation included. Memory never shrinks, so
    /// this is the instance's linear memory at the end of its run: the usage the diagnostics report.
    pub(crate) peak_memory: usize,
}

impl Guest {
    /// The data of one fresh instance, with no pipeline side.
    pub(crate) fn new(
        input: Arc<[u8]>,
        input_len: u64,
        read_cap: u64,
        import_fuel: ImportFuel,
        limits: StoreLimits,
    ) -> Self {
        Self {
            input,
            input_len,
            read_cap,
            import_fuel,
            first: None,
            poisoned: false,
            limits,
            pipe: Pipe::None,
            peak_memory: 0,
        }
    }

    /// The same data with a pipeline side.
    pub(crate) fn with_pipe(mut self, pipe: Pipe) -> Self {
        self.pipe = pipe;
        self
    }

    /// Records `record` unless an earlier one already stands.
    pub(crate) fn record(&mut self, record: Record) {
        if self.first.is_none() {
            self.first = Some(record);
        }
    }
}

/// The memory limiter is the guest's own: a refused growth is a host record, so it counts in data
/// order with the import refusals (ADR-0001 decision 8).
///
/// Every method of the trait is forwarded: the instance, table and memory counts are caps of the store too, and
/// wasmtime would otherwise fall back to its own defaults (10,000 each) for any method left out.
impl ResourceLimiter for Guest {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let allowed = self.limits.memory_growing(current, desired, maximum)?;
        if allowed {
            self.peak_memory = self.peak_memory.max(desired);
        } else {
            self.record(Record::Memory);
        }
        Ok(allowed)
    }

    fn memory_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.limits.memory_grow_failed(error)
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.limits.table_growing(current, desired, maximum)
    }

    fn table_grow_failed(&mut self, error: wasmtime::Error) -> wasmtime::Result<()> {
        self.limits.table_grow_failed(error)
    }

    fn instances(&self) -> usize {
        ResourceLimiter::instances(&self.limits)
    }

    fn tables(&self) -> usize {
        ResourceLimiter::tables(&self.limits)
    }

    fn memories(&self) -> usize {
        ResourceLimiter::memories(&self.limits)
    }
}

#[cfg(test)]
mod tests;
