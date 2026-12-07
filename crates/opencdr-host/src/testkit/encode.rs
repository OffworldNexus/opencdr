//! One encoder run outside `Host::disarm` (testkit builds only): the real encoder VM, driven the way an attempt drives it.
//!
//! [`Host::encode_ir`] runs the encoder the host loaded for `output` over a stream of IR frames. The VM is the attempt's
//! own (`run::run_encoder`), so the imports are the real ones (`pipe::link_encoder`: the verified-window `read` and the
//! output `write`), the store has the real limiter and fuel, and a refusal is classified by the attempt's own table
//! (`outcome::encoder_verdict`, with the output cap `Budgets::for_output` gives a TIFF target). The frames are handed over
//! one at a time, as the scheduler hands them.
//!
//! What it leaves out is the verifier and the policy. No verifier judges the stream the caller supplies (an attempt's
//! verifier needs parameters only `Policy::attempt_params` builds), and that method is not called, so the output gate
//! (`Format::enabled`) plays no part. The gate's own tests stay the authority on what a policy may ask for.

use std::sync::Arc;
use std::time::Instant;

use opencdr_ir::{EncoderOptions, TAG_END};
use opencdr_policy::{Format, Limits, Rejected};

use super::guests::frames_of;
use crate::host::Host;
use crate::link::{CloseOnExit, Event, Link, Turn, Yield};
use crate::outcome::{Budgets, Failure, encoder_verdict, internal_rejection, time_rejection};
use crate::run::{EncodeCall, Vm, run_encoder};

/// What one encoder run wrote, and how much memory its VM reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    /// The bytes the encoder wrote, in order.
    pub bytes: Vec<u8>,
    /// The encoder's linear memory after its call, in bytes: the run's high-water mark, since linear memory only grows.
    pub memory_bytes: u64,
    /// The fuel the encoder's store spent, in the units of `max_fuel`: its instructions and its checked imports' debits.
    pub fuel_used: u64,
}

impl Host {
    /// Runs the encoder of `output` over `stream`, a sequence of IR frames, under `limits`. Every budget an encoder reads
    /// must be set (`max_memory`, `max_fuel`, `max_ir_bytes`, `max_output_bytes` and `max_time`). `options` is the request
    /// word the encoder receives.
    ///
    /// # Errors
    ///
    /// The attempt's own classification: `output-bytes-exceeded` (naming `max_output_bytes` and the applied limit),
    /// `memory-exceeded`, `fuel-exceeded` or `time-exceeded` by the host's records, and `internal-error` for any other
    /// encoder fault or a stream that ends before the encoder's End. No error carries the stream's or the output's bytes.
    pub fn encode_ir(
        &self,
        output: Format,
        options: EncoderOptions,
        stream: &[u8],
        limits: &Limits,
    ) -> Result<Encoded, Box<Rejected>> {
        self.encode_ir_at(output, 0, options, stream, limits)
    }

    /// As [`Host::encode_ir`], with `quality` as the request's lossy quality (the WebP encoder's `1..=100`; an encoder
    /// that takes none ignores it, and a lossless request ignores it).
    ///
    /// # Errors
    ///
    /// As [`Host::encode_ir`].
    pub fn encode_ir_at(
        &self,
        output: Format,
        quality: i32,
        options: EncoderOptions,
        stream: &[u8],
        limits: &Limits,
    ) -> Result<Encoded, Box<Rejected>> {
        let budgets = Budgets::resolve(limits)
            .ok_or_else(internal_rejection)?
            .for_output(output);
        let encoder = self.encoder(output).ok_or_else(internal_rejection)?;
        let frames = frames_of(stream).map_err(|_| internal_rejection())?;
        let deadline = Instant::now()
            .checked_add(budgets.max_time)
            .ok_or_else(internal_rejection)?;
        let link = Arc::new(Link::new());
        let vm = Vm {
            engine: &self.engine,
            module: &encoder.module,
            link: Arc::clone(&link),
            input: Arc::from(Vec::new()),
            import_fuel: self.import_fuel,
            budgets,
            deadline,
            started: &self.counters.encoders_started,
        };
        let call = EncodeCall {
            quality,
            options: options.to_u64().cast_signed(),
        };
        let driven = std::thread::scope(|scope| {
            let thread = scope.spawn(|| run_encoder(&vm, call));
            let _close = CloseOnExit(&link);
            let driven = drive(&link, frames, deadline, output, &budgets);
            link.close();
            let _ = thread.join();
            driven
        });
        driven?;
        Ok(Encoded {
            bytes: link.take_output(),
            memory_bytes: link.encoder_memory(),
            fuel_used: link.encoder_fuel(),
        })
    }
}

/// The scheduler of one encoder run: hands the encoder each frame when it asks for one, and classifies its end. It returns
/// once the encoder has ended, or when the stream cannot answer the encoder's next request.
fn drive(
    link: &Link,
    frames: Vec<Vec<u8>>,
    deadline: Instant,
    output: Format,
    budgets: &Budgets,
) -> Result<(), Failure> {
    let mut pending = frames.into_iter();
    loop {
        match link.run(Turn::Encoder, deadline) {
            Event::Yielded(Yield::WantFrame) => {
                let frame = pending.next().ok_or_else(internal_rejection)?;
                let is_end = frame.get(..4) == Some(&TAG_END.to_le_bytes()[..]);
                link.accept(frame, is_end);
            }
            Event::Yielded(Yield::EncoderEnd) => {
                let end = link.take_encoder_end().ok_or_else(internal_rejection)?;
                encoder_verdict(end, output, budgets)?;
                return if link.ended() {
                    Ok(())
                } else {
                    Err(internal_rejection())
                };
            }
            Event::TimedOut => return Err(time_rejection(budgets)),
            Event::Yielded(Yield::Offer | Yield::DecoderEnd) | Event::Closed => {
                return Err(internal_rejection());
            }
        }
    }
}
