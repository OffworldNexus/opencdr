//! The identify run (design §4.3, ADR-0001 decision 7): one fresh identify VM per call, reading at most
//! the first 256 bytes of the input, under constant budgets. The host maps the guest's answer through
//! the format ids; the policy decides what an id means for an alternative (`opencdr-policy`), so this
//! module is policy-free and runs once per document.

use std::sync::Arc;

use opencdr_core::FormatId;
use opencdr_policy::{Code, Rejected};
use wasmtime::{Linker, Store};

use crate::guest::{Guest, Record};
use crate::host::Host;
use crate::import;
use crate::vm::{self, Budget, TrapKind};

/// The bytes the identify guest may read: the first 256 of the input (ADR-0001 decision 7), owned by
/// `opencdr-core` with the guest.
const PREFIX_LEN: usize = opencdr_core::IDENTIFY_PREFIX_BYTES;
/// The identify VM's constant budget (ADR-0003 decision 6). Fuel is the bound: it is the work a fixed-size guest
/// may do, and a refusal by fuel is deterministic. The epoch deadline, in 1 ms ticks, is only a backstop against a
/// host fault (a stalled ticker); it is generous so a loaded machine never turns a fixed-work run into a refusal.
const BUDGET: Budget = Budget {
    fuel: 2_000_000,
    deadline_ticks: 20_000,
};

/// What the identify run decided. The format is named as the guest returned it; the policy maps it to
/// an alternative's refusal (`opencdr-policy`'s `identify_refusal`).
#[derive(Debug)]
pub enum IdentifyOutcome {
    /// The guest named a format of the table.
    Identified(FormatId),
    /// The run ended with a typed refusal: `unknown-format` for an id the table does not hold, or
    /// `malformed-input` for a trap, a host record, or the identify VM's constant budget exhausted.
    Refused(Rejected),
}

impl Host {
    /// Names the format of `input` from its first 256 bytes. Each call makes a fresh identify VM, so no
    /// document can influence another (WALL-3).
    #[must_use]
    pub fn identify(&self, input: &[u8]) -> IdentifyOutcome {
        // The guest never reads past the prefix, so only the prefix is copied for it.
        let prefix: Arc<[u8]> = input.iter().take(PREFIX_LEN).copied().collect();
        let input_len = u64::try_from(input.len()).unwrap_or(u64::MAX);
        let read_window = u64::try_from(PREFIX_LEN).unwrap_or(u64::MAX);
        self.counters
            .identify_runs
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let guest = Guest::new(
            prefix,
            input_len,
            read_window,
            self.import_fuel,
            vm::limits(vm::SMALL_MODULE_MEMORY_BYTES),
        );
        let mut store = Store::new(&self.engine, guest);
        store.limiter(|guest| guest);
        if vm::arm(&mut store, BUDGET).is_err() {
            return internal();
        }
        let mut linker = Linker::new(&self.engine);
        if import::link(&mut linker).is_err() {
            return internal();
        }
        let Ok(instance) = linker.instantiate(&mut store, &self.identify) else {
            return internal();
        };
        let Ok(identify) = instance.get_typed_func::<i64, i32>(&mut store, "opencdr_identify")
        else {
            return internal();
        };
        let input_len = i64::try_from(input.len()).unwrap_or(i64::MAX);
        let call = identify.call(&mut store, input_len);
        decide(store.data().first, call)
    }
}

/// The decision of a finished run: the host's records first, then the guest's answer or its trap.
fn decide(first: Option<Record>, call: wasmtime::Result<i32>) -> IdentifyOutcome {
    match (first, call) {
        (Some(_), _) => malformed(),
        (None, Ok(value)) => named(value),
        (None, Err(error)) => match vm::trap_kind(&error) {
            TrapKind::OutOfFuel | TrapKind::Interrupted | TrapKind::Other | TrapKind::Host => {
                malformed()
            }
        },
    }
}

/// Maps the guest's answer to a format of the table. Zero, a negative value or an id the table does
/// not hold is an unknown format.
fn named(value: i32) -> IdentifyOutcome {
    match u64::try_from(value).ok().and_then(FormatId::from_u64) {
        Some(id) => IdentifyOutcome::Identified(id),
        None => IdentifyOutcome::Refused(Rejected::new(Code::UnknownFormat)),
    }
}

/// `internal-error`: a host fault that is not the input's (a VM could not be made).
fn internal() -> IdentifyOutcome {
    IdentifyOutcome::Refused(Rejected::new(Code::InternalError))
}

/// `malformed-input`: a trap, a refused import, or the identify VM's constant budget exhausted. The budget
/// is fixed and the guest does fixed work, so no setting changes the outcome, and it names no policy key.
fn malformed() -> IdentifyOutcome {
    IdentifyOutcome::Refused(Rejected::new(Code::MalformedInput))
}
