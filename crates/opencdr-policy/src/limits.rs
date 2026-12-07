//! The explicit budgets of one alternative (design §1). An unset budget is the generated default,
//! which the resource measurement fills in (#33); until then the host resolves it, and this crate
//! performs only the checks whose value is given.

use core::time::Duration;

use opencdr_ir::BAND_BYTES;

use crate::code::Code;
use crate::key;
use crate::limit::LimitValue;
use crate::rejected::Rejected;

/// The host frame: `8 + BAND_BYTES`, the one copy the verifier and the encoder both read.
const HOST_FRAME_BYTES: u64 = 8 + BAND_BYTES;

/// The explicit budgets. `None` means the generated default applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Limits {
    /// The byte cap on the input, checked before identification.
    pub max_input_bytes: Option<u64>,
    /// The byte cap on the decoded IR stream, checked before each copy.
    pub max_ir_bytes: Option<u64>,
    /// The byte cap on the output, checked before each copy.
    pub max_output_bytes: Option<u64>,
    /// The memory cap of each VM, in bytes.
    pub max_memory: Option<u64>,
    /// The CPU cap of each VM, in fuel units.
    pub max_fuel: Option<u64>,
    /// The wall-clock backstop of each attempt.
    pub max_time: Option<Duration>,
}

impl Limits {
    /// The most one document in flight holds for this alternative (design §1): four VMs' memory,
    /// the input, the output, and the host frame. `None` until its three terms are set; the
    /// generated defaults supply them otherwise.
    #[must_use]
    pub fn process_bytes(&self) -> Option<u64> {
        let vms = self.max_memory?.checked_mul(4)?;
        vms.checked_add(self.max_input_bytes?)?
            .checked_add(self.max_output_bytes?)?
            .checked_add(HOST_FRAME_BYTES)
    }
}

/// The input-size precheck: `input-bytes-exceeded` when the input is over `max_input_bytes`. It is
/// the first precheck of an attempt (ADR-0001 decision 11) and needs no identification.
#[must_use]
pub fn input_bytes_refusal(limits: &Limits, input_len: u64) -> Option<Rejected> {
    match limits.max_input_bytes {
        Some(max) if input_len > max => Some(
            Rejected::new(Code::InputBytesExceeded)
                .with_key(key::MAX_INPUT_BYTES)
                .with_limit(LimitValue::Bytes(max)),
        ),
        _ => None,
    }
}

/// The budget of one VM's memory a policy runs under when it names none: 256 MiB. The generated default replaces it
/// with the measurement.
pub const INTERIM_DEFAULT_MAX_MEMORY: u64 = 256 << 20;
/// The input cap a policy runs under when it names none: 256 MiB.
pub const INTERIM_DEFAULT_MAX_INPUT_BYTES: u64 = 256 << 20;
/// The IR cap a policy runs under when it names none: 1 GiB, bounding the whole intermediate stream of a document.
pub const INTERIM_DEFAULT_MAX_IR_BYTES: u64 = 1 << 30;
/// The output cap a policy runs under when it names none: 256 MiB.
pub const INTERIM_DEFAULT_MAX_OUTPUT_BYTES: u64 = 256 << 20;
/// The CPU cap of one VM a policy runs under when it names none: 2^36 fuel units.
pub const INTERIM_DEFAULT_MAX_FUEL: u64 = 1 << 36;
/// The wall-clock cap of one attempt a policy runs under when it names none: 30 seconds.
pub const INTERIM_DEFAULT_MAX_TIME: core::time::Duration = core::time::Duration::from_secs(30);
