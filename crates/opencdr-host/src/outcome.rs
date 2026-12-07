//! The outcome of one attempt (ADR-0001 decision 8, design §4.2 "Outcome classification"). The first failure in
//! data order decides it, at one point of that order: the host's own records first (fuel, deadline, limiter,
//! import refusal), then the verifier (`invalid-ir`), then the guest's status, which goes through
//! `opencdr-policy`'s status tables. A trap with no record maps to the role's code (`malformed-input` for a
//! decoder, `invalid-ir` for the verifier, `internal-error` for an encoder), and a host fault is always
//! `internal-error`. Nothing is read from guest memory to classify, and no runtime error text is forwarded.
//! Rejections are boxed, as `opencdr-policy` boxes its own.

use std::time::Duration;

use opencdr_core::status::CLASSIC_TIFF_CEILING;
use opencdr_policy::{
    Code, DecodeOutcome, Format, LimitValue, PageCaps, Permits, Rejected, Source, decoder_outcome,
    encoder_outcome, key,
};

use crate::config::Role;
use crate::guest::{Record, Refusal};
use crate::link::VmEnd;
use crate::verifier::Verdict;
use crate::vm::TrapKind;

/// A failed attempt's rejection, boxed.
pub(crate) type Failure = Box<Rejected>;

/// The budgets one attempt runs under, resolved from its limits. Every value is explicit: the generated defaults
/// arrive with the resource measurement (#33), so an unset limit cannot be run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Budgets {
    /// Fuel per decoder and encoder VM.
    pub(crate) max_fuel: u64,
    /// Memory per decoder and encoder VM, in bytes.
    pub(crate) max_memory_bytes: u64,
    /// The same memory as a store limit.
    pub(crate) max_memory: usize,
    /// The cumulative IR byte cap.
    pub(crate) max_ir_bytes: u64,
    /// The output byte cap.
    pub(crate) max_output_bytes: u64,
    /// The attempt's deadline: wall-clock, from the attempt's start.
    pub(crate) max_time: Duration,
}

impl Budgets {
    /// The budgets of `limits`, or `None` when one of them is unset.
    pub(crate) fn resolve(limits: &opencdr_policy::Limits) -> Option<Self> {
        let max_memory_bytes = limits.max_memory?;
        Some(Self {
            max_fuel: limits.max_fuel?,
            max_memory_bytes,
            max_memory: usize::try_from(max_memory_bytes).ok()?,
            max_ir_bytes: limits.max_ir_bytes?,
            max_output_bytes: limits.max_output_bytes?,
            max_time: limits.max_time?,
        })
    }

    /// The deadline in whole milliseconds, as the `max_time` limit value names it.
    pub(crate) fn max_time_ms(&self) -> u64 {
        u64::try_from(self.max_time.as_millis()).unwrap_or(u64::MAX)
    }

    /// The budgets an attempt runs under for `output`. A TIFF target's output cap is the lower of the policy's
    /// `max_output_bytes` and the classic TIFF ceiling, since its offsets are 32-bit (ADR-0003 decision 5). Every other
    /// output keeps the policy's value.
    pub(crate) fn for_output(self, output: Format) -> Self {
        if output == Format::Tiff {
            Self {
                max_output_bytes: self.max_output_bytes.min(CLASSIC_TIFF_CEILING),
                ..self
            }
        } else {
            self
        }
    }
}

/// `fuel-exceeded`, naming the attempt's fuel.
pub(crate) fn fuel_rejection(budgets: &Budgets) -> Failure {
    Box::new(Rejected::exceeded(
        Code::FuelExceeded,
        key::MAX_FUEL,
        LimitValue::Fuel(budgets.max_fuel),
    ))
}

/// `time-exceeded`, naming the attempt's deadline.
pub(crate) fn time_rejection(budgets: &Budgets) -> Failure {
    Box::new(Rejected::exceeded(
        Code::TimeExceeded,
        key::MAX_TIME,
        LimitValue::Milliseconds(budgets.max_time_ms()),
    ))
}

/// `internal-error`: a host fault or a broken invariant, never the input's.
pub(crate) fn internal_rejection() -> Failure {
    Box::new(Rejected::new(Code::InternalError))
}

/// The rejection of a host record of a VM of `role`.
pub(crate) fn record_rejection(record: Record, role: Role, budgets: &Budgets) -> Failure {
    match record {
        Record::Fuel => fuel_rejection(budgets),
        Record::Memory => Box::new(Rejected::exceeded(
            Code::MemoryExceeded,
            key::MAX_MEMORY,
            LimitValue::Bytes(budgets.max_memory_bytes),
        )),
        Record::Refused(refusal) => refusal_rejection(refusal, role, budgets),
    }
}

/// The rejection of an import refusal. A decoder's bad pointer is a malformed decoder, an encoder's is its own bug;
/// the frame and byte caps name their keys.
fn refusal_rejection(refusal: Refusal, role: Role, budgets: &Budgets) -> Failure {
    match refusal {
        Refusal::Range if role == Role::Encoder => internal_rejection(),
        Refusal::Range | Refusal::ReadCap => Box::new(Rejected::new(Code::MalformedInput)),
        Refusal::FrameSize => Box::new(Rejected::new(Code::InvalidIr)),
        Refusal::IrBytes => Box::new(Rejected::exceeded(
            Code::IrBytesExceeded,
            key::MAX_IR_BYTES,
            LimitValue::Bytes(budgets.max_ir_bytes),
        )),
        Refusal::OutputBytes => Box::new(Rejected::exceeded(
            Code::OutputBytesExceeded,
            key::MAX_OUTPUT_BYTES,
            LimitValue::Bytes(budgets.max_output_bytes),
        )),
        Refusal::EncoderWindow => internal_rejection(),
    }
}

/// The rejection of a trap no record explains: fuel and deadline are their own codes, a host fault is
/// `internal-error`, and anything else is the role's code.
pub(crate) fn trap_rejection(kind: TrapKind, role: Role, budgets: &Budgets) -> Failure {
    match kind {
        TrapKind::OutOfFuel => fuel_rejection(budgets),
        TrapKind::Interrupted => time_rejection(budgets),
        TrapKind::Host => internal_rejection(),
        TrapKind::Other => match role {
            Role::Decoder => Box::new(Rejected::new(Code::MalformedInput)),
            Role::Verifier => Box::new(Rejected::new(Code::InvalidIr)),
            Role::Identify | Role::Encoder => internal_rejection(),
        },
    }
}

/// The verifier's verdict on one frame or the end of the stream. Only `Accepted` lets it on. The verifier's own
/// constant fuel is `invalid-ir`: no setting changes it, so it is not a resource limit.
pub(crate) fn verifier_verdict(verdict: Verdict, budgets: &Budgets) -> Result<(), Failure> {
    match verdict {
        Verdict::Accepted => Ok(()),
        Verdict::Refused | Verdict::OutOfFuel => Err(Box::new(Rejected::new(Code::InvalidIr))),
        Verdict::Interrupted => Err(time_rejection(budgets)),
    }
}

/// The decoder's end: the success word, to be checked against the attempt's colour rule after the verifier's `End`,
/// or the rejection. The record comes first, then the trap, then the status through `decoder_outcome`.
pub(crate) fn decoder_verdict(
    end: VmEnd,
    input: Format,
    permits: Permits,
    caps: PageCaps,
    budgets: &Budgets,
) -> Result<i32, Failure> {
    if let Some(record) = end.record {
        return Err(record_rejection(record, Role::Decoder, budgets));
    }
    let status = end
        .status
        .map_err(|kind| trap_rejection(kind, Role::Decoder, budgets))?;
    match decoder_outcome(status, Source::of(input), permits, caps) {
        DecodeOutcome::Success(word) => Ok(word),
        DecodeOutcome::Refused(rejected) => Err(Box::new(rejected)),
    }
}

#[cfg(test)]
mod tests;

/// The encoder's end: the record first, then the trap, then the status through `encoder_outcome`.
pub(crate) fn encoder_verdict(
    end: VmEnd,
    output: Format,
    budgets: &Budgets,
) -> Result<(), Failure> {
    if let Some(record) = end.record {
        return Err(record_rejection(record, Role::Encoder, budgets));
    }
    let status = end
        .status
        .map_err(|kind| trap_rejection(kind, Role::Encoder, budgets))?;
    encoder_outcome(status, output, budgets.max_output_bytes)
}
