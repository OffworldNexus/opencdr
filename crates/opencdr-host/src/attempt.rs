//! One attempt of a `disarm` (ADR-0001 decisions 5, 8 and 11; design §4.1): the lockstep run of one decoder, the
//! verifier and one encoder under one alternative's parameters and budgets. The host thread is the scheduler. It
//! gives the turn to the decoder, judges every frame it offers with the verifier, gives the turn to the encoder to
//! consume the frame, and returns the first failure in that order. The alternatives loop (`disarm`) runs one of
//! these per alternative; nothing here knows about alternatives.
//!
//! The decoder's success word is checked after the verifier's `End`, and the encoder is named by its pin row
//! (ADR-0002 decisions 3 and 7). Every VM thread is joined before the attempt returns, and a VM that panics or
//! returns early is reported as a host fault (`internal-error`), never as a hang or a panic out of `disarm`.

use std::sync::Arc;
use std::time::Instant;

use opencdr_ir::{ColorSpace, Frame, TAG_END, TAG_HEADER};
use opencdr_policy::{
    AttemptParams, Code, ColourReport, EarlierFact, Format, Limits, Permits, Rejected, Source,
    fact_of,
};

use crate::config::EncoderInfo;
use crate::disarm::PageInfo;
use crate::error::HostError;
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
    /// The encoder's output bytes.
    pub(crate) bytes: Vec<u8>,
    /// The decoder's colour report, checked against the attempt's policy.
    pub(crate) report: ColourReport,
    /// The pages the verifier accepted, in order.
    pub(crate) pages: Vec<PageInfo>,
    /// The colour space of the verified headers: the output's.
    pub(crate) color_space: ColorSpace,
    /// The encoder that wrote the output, from its pin row.
    pub(crate) encoder: EncoderInfo,
}

/// An attempt that ended with a refusal, and the earlier fact its decoder's status established, if any.
#[derive(Debug)]
pub(crate) struct Stopped {
    /// The refusal.
    pub(crate) failure: Failure,
    /// A fact the decoder's refusal status established (status 5, 7 without the permission, 11 from TIFF, or 12),
    /// which can skip a later alternative.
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

/// What the scheduler needs beyond the VMs: the deadline, the budgets, the decoder's facts, and the attempt's
/// parameters (the colour report is checked against them).
struct Ctx {
    deadline: Instant,
    budgets: Budgets,
    input: Format,
    output: Format,
    permits: Permits,
    attempt: AttemptParams,
}

impl Host {
    /// Runs one attempt. Its VMs, buffers and deadline are all its own, so nothing of it outlives the call.
    pub(crate) fn run_attempt(&self, plan: Plan<'_>) -> AttemptOutcome {
        let mut fact = None;
        let result = self.attempt(&plan, &mut fact);
        #[cfg(any(test, feature = "testkit"))]
        self.counters.record_run(plan.link.diagnostics());
        match result {
            Ok(done) => AttemptOutcome::Disarmed(done),
            Err(failure) => AttemptOutcome::Rejected(Stopped { failure, fact }),
        }
    }

    fn attempt(&self, plan: &Plan<'_>, fact: &mut Option<EarlierFact>) -> Result<Done, Failure> {
        let budgets = Budgets::resolve(plan.limits)
            .ok_or_else(internal_rejection)?
            .for_output(plan.route.output);
        let decoder =
            module_for(&self.decoders, plan.route.input).ok_or_else(internal_rejection)?;
        let encoder = self
            .encoder(plan.route.output)
            .ok_or_else(internal_rejection)?;
        let deadline = Instant::now()
            .checked_add(budgets.max_time)
            .ok_or_else(internal_rejection)?;
        let mut verifier = match VerifierVm::new(self, plan.attempt, deadline) {
            Ok(verifier) => verifier,
            Err(HostError::DeadlinePassed) => return Err(time_rejection(&budgets)),
            Err(_) => return Err(internal_rejection()),
        };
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
        // The encoder's VM counts its own starts: the decoder count is the decoders' alone.
        let encoder_vm = Vm {
            started: &self.counters.encoders_started,
            ..self.vm(&encoder.module, plan.link, plan.input, budgets, deadline)
        };
        let ctx = Ctx {
            deadline,
            budgets,
            input: plan.route.input,
            output: plan.route.output,
            permits,
            attempt: *plan.attempt,
        };
        let result = std::thread::scope(|scope| {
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
        });
        // The verifier belongs to this attempt alone, so its usage is recorded whatever the attempt's end.
        plan.link.note_verifier(verifier.usage());
        let finished = result?;
        Ok(Done {
            bytes: plan.link.take_output(),
            report: finished.report,
            pages: finished.pages,
            color_space: finished.color_space,
            encoder: encoder.info.clone(),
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

/// What the verified stream declared: its pages, and the colour space and metadata count of its first header (the
/// metadata belongs to the document and comes from the first page).
#[derive(Default)]
struct Seen {
    pages: Vec<PageInfo>,
    color_space: Option<ColorSpace>,
    meta_count: Option<u32>,
}

/// What the scheduler collected on a clean run.
struct Finished {
    report: ColourReport,
    pages: Vec<PageInfo>,
    color_space: ColorSpace,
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
    let mut decoder_word: Option<i32> = None;
    let mut encoder_done = false;
    let mut seen = Seen::default();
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
                if let Some((page, color_space, meta_count)) = header_of(&frame) {
                    seen.pages.push(page);
                    seen.color_space.get_or_insert(color_space);
                    seen.meta_count.get_or_insert(meta_count);
                }
                let is_end = frame.get(..4) == Some(&TAG_END.to_le_bytes()[..]);
                link.accept(frame, is_end);
                next = Turn::Encoder;
            }
            Yield::WantFrame => {
                // The encoder waits only for a frame the decoder has yet to offer.
                if decoder_word.is_some() {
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
                let word = decoder_verdict(
                    end,
                    ctx.input,
                    ctx.permits,
                    ctx.attempt.page_caps(),
                    &ctx.budgets,
                )?;
                // A decoder that returned success without End closed the stream early.
                if !link.ended() {
                    return Err(Box::new(Rejected::new(Code::InvalidIr)));
                }
                if encoder_done {
                    return finish(verifier, ctx, word, seen);
                }
                decoder_word = Some(word);
                next = Turn::Encoder;
            }
            Yield::EncoderEnd => {
                let end = link.take_encoder_end().ok_or_else(internal_rejection)?;
                encoder_verdict(end, ctx.output, &ctx.budgets)?;
                // An encoder that returned success before End read a truncated stream: its own bug.
                if !link.ended() {
                    return Err(internal_rejection());
                }
                encoder_done = true;
                match decoder_word {
                    Some(word) => return finish(verifier, ctx, word, seen),
                    None => next = Turn::Decoder,
                }
            }
        }
    }
}

/// The page a frame declares, the colour space its header names and its metadata count, if the frame is an image
/// header. The verifier has accepted it, so it is canonical; any other frame is not a header.
fn header_of(frame: &[u8]) -> Option<(PageInfo, ColorSpace, u32)> {
    match Frame::read_expected(frame, TAG_HEADER, 0) {
        Ok((Frame::Header(header), _)) => Some((
            PageInfo {
                width: header.width,
                height: header.height,
                frames: header.frame_count,
            },
            header.color_space,
            header.meta_count,
        )),
        _ => None,
    }
}

/// Both VMs have finished. The verifier must accept the end of the stream first; only then is the decoder's
/// colour report checked against the attempt (ADR-0002 decision 3, the order of design §4.2).
fn finish(
    verifier: &mut VerifierVm,
    ctx: &Ctx,
    word: i32,
    seen: Seen,
) -> Result<Finished, Failure> {
    verifier_verdict(verifier.end(), &ctx.budgets)?;
    let meta_count = seen.meta_count.ok_or_else(internal_rejection)?;
    let report = ctx.attempt.check_report(word, meta_count)?;
    let color_space = seen.color_space.ok_or_else(internal_rejection)?;
    Ok(Finished {
        report,
        pages: seen.pages,
        color_space,
    })
}
