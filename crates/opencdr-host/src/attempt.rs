//! One attempt of a `disarm` (ADR-0001 decisions 5, 8 and 11; design §4.1): the lockstep run of one decoder, the
//! verifier and one encoder under one alternative's parameters and budgets. The host thread is the scheduler. It
//! gives the turn to the decoder, judges every frame it offers with the verifier, gives the turn to the encoder to
//! consume the frame, and returns the first failure in that order. The alternatives loop (`disarm`) runs one of
//! these per alternative; nothing here knows about alternatives.
//!
//! Every VM thread is joined before the attempt returns, and a VM that panics or returns early is reported as a
//! host fault (`internal-error`), never as a hang or a panic out of `disarm`.

use std::sync::Arc;
use std::time::Instant;

use opencdr_ir::{Frame, TAG_END, TAG_HEADER};
use opencdr_policy::{
    AttemptParams, Code, EarlierFact, Format, Limits, Permits, Rejected, Source, fact_of,
};

use crate::disarm::PageInfo;
use crate::host::Host;
use crate::link::{CloseOnExit, Event, Link, Turn, Yield};
use crate::outcome::{
    Budgets, Failure, decoder_verdict, encoder_verdict, internal_rejection, time_rejection,
    verifier_verdict,
};
use crate::run::{DecodeCall, EncodeCall, Vm, run_decoder, run_encoder};
use crate::verifier::VerifierVm;

#[cfg(test)]
mod tests;

/// The formats one attempt reads and writes, and the encoder's quality setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Route {
    /// The identified input format: its decoder runs.
    pub(crate) input: Format,
    /// The output format: its encoder runs.
    pub(crate) output: Format,
    /// The lossy quality, `1` to `100`.
    pub(crate) quality: u8,
}

/// What one attempt needs: the shared document, the route, the parameters, the budgets and the handoff.
pub(crate) struct Plan<'a> {
    /// The document, shared by every attempt of one `disarm` call.
    pub(crate) input: &'a Arc<[u8]>,
    /// The formats of the attempt.
    pub(crate) route: Route,
    /// The verifier parameters and decoder and encoder options.
    pub(crate) attempt: &'a AttemptParams,
    /// The alternative's budgets.
    pub(crate) limits: &'a Limits,
    /// A fresh lockstep handoff for this attempt.
    pub(crate) link: &'a Arc<Link>,
}

/// The output of an attempt that ended `Disarmed`.
#[derive(Debug)]
pub(crate) struct Done {
    /// The encoder's output.
    pub(crate) output: Vec<u8>,
    /// Whether the decoder reported status 9.
    pub(crate) background_applied: bool,
    /// The pages the verifier accepted, in order.
    pub(crate) pages: Vec<PageInfo>,
}

/// An attempt that ended with a refusal, and the earlier fact its decoder's status established, if any.
#[derive(Debug)]
pub(crate) struct Stopped {
    /// The refusal.
    pub(crate) failure: Failure,
    /// A fact the decoder's refusal status established (status 5, 7 without the permission, or 11 from TIFF),
    /// which can skip a later alternative of another kind.
    pub(crate) fact: Option<EarlierFact>,
}

/// The result of one attempt, before the alternatives loop sees it.
#[derive(Debug)]
pub(crate) enum AttemptOutcome {
    /// The attempt wrote the output and the verifier accepted every frame.
    Disarmed(Done),
    /// The attempt ended with a typed refusal.
    Rejected(Stopped),
}

/// What the scheduler needs beyond the VMs: the deadline, the budgets, and the decoder's facts.
struct Ctx {
    deadline: Instant,
    budgets: Budgets,
    input: Format,
    permits: Permits,
}

impl Host {
    /// Runs one attempt. Its VMs, buffers and deadline are all its own, so nothing of it outlives the call.
    pub(crate) fn run_attempt(&self, plan: Plan<'_>) -> AttemptOutcome {
        let mut fact = None;
        match self.attempt(&plan, &mut fact) {
            Ok(done) => AttemptOutcome::Disarmed(done),
            Err(failure) => AttemptOutcome::Rejected(Stopped { failure, fact }),
        }
    }

    fn attempt(&self, plan: &Plan<'_>, fact: &mut Option<EarlierFact>) -> Result<Done, Failure> {
        let budgets = Budgets::resolve(plan.limits).ok_or_else(internal_rejection)?;
        let decoder =
            module_for(&self.decoders, plan.route.input).ok_or_else(internal_rejection)?;
        let encoder =
            module_for(&self.encoders, plan.route.output).ok_or_else(internal_rejection)?;
        let deadline = Instant::now()
            .checked_add(budgets.max_time)
            .ok_or_else(internal_rejection)?;
        let mut verifier =
            VerifierVm::new(self, plan.attempt, deadline).map_err(|_| internal_rejection())?;
        let flags = plan.attempt.verifier().flags();
        let permits = Permits {
            animation: flags.animation(),
            pages: flags.pages(),
        };
        let decode = decode_call(plan.attempt);
        let encode = EncodeCall {
            quality: i32::from(plan.route.quality),
            options: plan.attempt.encoder().to_u64().cast_signed(),
        };
        let decoder_vm = self.vm(decoder, plan.link, plan.input, budgets, deadline);
        let encoder_vm = self.vm(encoder, plan.link, plan.input, budgets, deadline);
        let ctx = Ctx {
            deadline,
            budgets,
            input: plan.route.input,
            permits,
        };
        let finished = std::thread::scope(|scope| {
            let decoder_thread = scope.spawn(|| run_decoder(&decoder_vm, decode));
            let encoder_thread = scope.spawn(|| run_encoder(&encoder_vm, encode));
            // Closes the link on any exit of the scheduler, a panic included, so no VM is left waiting.
            let _close = CloseOnExit(plan.link);
            let result = drive(plan.link, &mut verifier, &ctx, fact);
            plan.link.close();
            // A VM thread that panicked has already reported a host fault through its exit guard; joining it here
            // keeps the panic from escaping the scope, and its payload is not needed.
            let _ = decoder_thread.join();
            let _ = encoder_thread.join();
            result
        })?;
        Ok(Done {
            output: plan.link.take_output(),
            background_applied: finished.background,
            pages: finished.pages,
        })
    }

    /// The VM description one role of an attempt is built from.
    fn vm<'a>(
        &'a self,
        module: &'a wasmtime::Module,
        link: &Arc<Link>,
        input: &Arc<[u8]>,
        budgets: Budgets,
        deadline: Instant,
    ) -> Vm<'a> {
        Vm {
            engine: &self.engine,
            module,
            link: Arc::clone(link),
            input: Arc::clone(input),
            import_fuel: self.import_fuel,
            budgets,
            deadline,
            started: &self.counters.decoders_started,
        }
    }
}

/// The module of `format` in a table of modules.
fn module_for(modules: &[(Format, wasmtime::Module)], format: Format) -> Option<&wasmtime::Module> {
    modules
        .iter()
        .find(|(known, _)| *known == format)
        .map(|(_, module)| module)
}

/// The decoder's entry arguments, from the attempt's parameters (the same values the verifier enforces).
fn decode_call(attempt: &AttemptParams) -> DecodeCall {
    let verifier = attempt.verifier();
    let args = attempt.decoder().args();
    DecodeCall {
        max_width: i32::try_from(verifier.max_width()).unwrap_or(i32::MAX),
        max_height: i32::try_from(verifier.max_height()).unwrap_or(i32::MAX),
        max_pixels: i64::try_from(verifier.max_pixels()).unwrap_or(i64::MAX),
        options: args.options().cast_signed(),
        meta_fields: args.meta_fields(),
    }
}

/// What the scheduler collected on a clean run.
struct Finished {
    background: bool,
    pages: Vec<PageInfo>,
}

/// The scheduler. It gives the turn to a VM, takes its yield, and decides the next turn from that yield alone. It
/// returns the attempt's report on success, or the first failure, and records the decoder's refusal fact when the
/// decoder's status is the failure.
fn drive(
    link: &Link,
    verifier: &mut VerifierVm,
    ctx: &Ctx,
    fact: &mut Option<EarlierFact>,
) -> Result<Finished, Failure> {
    let mut next = Turn::Decoder;
    let mut decoder_background: Option<bool> = None;
    let mut encoder_done = false;
    let mut pages = Vec::new();
    loop {
        let yielded = match link.run(next, ctx.deadline) {
            Event::Yielded(yielded) => yielded,
            Event::TimedOut => return Err(time_rejection(&ctx.budgets)),
            Event::Closed => return Err(internal_rejection()),
        };
        match yielded {
            Yield::Offer => {
                let frame = link.take_offer();
                // Nothing follows End: a frame offered after it is invalid, and the verifier is not asked.
                if link.ended() {
                    return Err(Box::new(Rejected::new(Code::InvalidIr)));
                }
                verifier_verdict(verifier.step(&frame), &ctx.budgets)?;
                if let Some(page) = header_of(&frame) {
                    pages.push(page);
                }
                let is_end = frame.get(..4) == Some(&TAG_END.to_le_bytes()[..]);
                link.accept(frame, is_end);
                next = Turn::Encoder;
            }
            Yield::WantFrame => {
                // The encoder waits only for a frame the decoder has yet to offer.
                if decoder_background.is_some() {
                    return Err(internal_rejection());
                }
                next = Turn::Decoder;
            }
            Yield::DecoderEnd => {
                let end = link.take_decoder_end().ok_or_else(internal_rejection)?;
                // A decoder's refusal status is a fact only when no host record came first.
                if let (None, Ok(status)) = (end.record, end.status) {
                    *fact = fact_of(status, Source::of(ctx.input), ctx.permits);
                }
                let background = decoder_verdict(end, ctx.input, ctx.permits, &ctx.budgets)?;
                // A decoder that returned success without End closed the stream early.
                if !link.ended() {
                    return Err(Box::new(Rejected::new(Code::InvalidIr)));
                }
                if encoder_done {
                    return finish(verifier, &ctx.budgets, background, pages);
                }
                decoder_background = Some(background);
                next = Turn::Encoder;
            }
            Yield::EncoderEnd => {
                let end = link.take_encoder_end().ok_or_else(internal_rejection)?;
                encoder_verdict(end, &ctx.budgets)?;
                // An encoder that returned success before End read a truncated stream: its own bug.
                if !link.ended() {
                    return Err(internal_rejection());
                }
                encoder_done = true;
                match decoder_background {
                    Some(background) => return finish(verifier, &ctx.budgets, background, pages),
                    None => next = Turn::Decoder,
                }
            }
        }
    }
}

/// The page a frame declares, if the frame is an image header. The verifier has accepted it, so it is canonical;
/// any other frame is not a header.
fn header_of(frame: &[u8]) -> Option<PageInfo> {
    match Frame::read_expected(frame, TAG_HEADER, 0) {
        Ok((Frame::Header(header), _)) => Some(PageInfo {
            width: header.width,
            height: header.height,
            frames: header.frame_count,
        }),
        _ => None,
    }
}

/// Both VMs have finished: the verifier must accept the end of the stream.
fn finish(
    verifier: &mut VerifierVm,
    budgets: &Budgets,
    background: bool,
    pages: Vec<PageInfo>,
) -> Result<Finished, Failure> {
    verifier_verdict(verifier.end(), budgets)?;
    Ok(Finished { background, pages })
}
