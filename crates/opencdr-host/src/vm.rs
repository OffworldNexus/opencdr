//! Shared VM plumbing: the limits and budgets every fresh store starts with, and the classification of a trap
//! that no host record explains (design §4.2 "Outcome classification"). A fresh store is made per instance;
//! nothing here is cached between documents.

use std::time::Instant;

use wasmtime::{Store, StoreLimits, StoreLimitsBuilder, Trap};

use crate::error::HostError;

/// The table elements any instance may hold (design §6.1).
pub(crate) const TABLE_ELEMENTS: usize = 65_536;

/// The memory of the identify and verifier modules: their declared memory is fixed at 1 MiB, the cap they are
/// checked against (ADR-0003). One owner for the load check, the identify VM and the verifier VM.
pub(crate) const SMALL_MODULE_MEMORY_BYTES: usize = 1 << 20;

/// The fuel and the epoch deadline one instance starts with. Both are per instance: a constant budget for the
/// identify and verifier VMs, and the attempt's remaining time for the rest (ADR-0003 decision 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Budget {
    /// The fuel units the instance may spend before it is stopped.
    pub(crate) fuel: u64,
    /// The epoch ticks (1 ms each) after which the instance is interrupted.
    pub(crate) deadline_ticks: u64,
}

/// The store limits of an instance whose memory may grow to `memory_bytes`: one instance, one memory, one table,
/// and at most [`TABLE_ELEMENTS`] table elements (design §6.1).
pub(crate) fn limits(memory_bytes: usize) -> StoreLimits {
    StoreLimitsBuilder::new()
        .memory_size(memory_bytes)
        .table_elements(TABLE_ELEMENTS)
        .instances(1)
        .memories(1)
        .tables(1)
        .build()
}

/// The epoch ticks (1 ms each) from now until `deadline`, at least one. A VM that starts late gets only the time
/// the attempt has left, so no VM can outlive the attempt's deadline.
pub(crate) fn ticks_until(deadline: Instant) -> u64 {
    let remaining = deadline.saturating_duration_since(Instant::now());
    u64::try_from(remaining.as_millis())
        .unwrap_or(u64::MAX)
        .max(1)
}

/// Arms a fresh store with its budget. Fuel metering is on for every engine this crate builds, so setting the
/// fuel cannot fail; a failure is reported as an error all the same.
pub(crate) fn arm<T>(store: &mut Store<T>, budget: Budget) -> Result<(), HostError> {
    store.set_fuel(budget.fuel).map_err(|_| HostError::Engine)?;
    store.set_epoch_deadline(budget.deadline_ticks);
    Ok(())
}

/// What a trap that no record explains was, by the runtime's own kind (never its text), or a fault of the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrapKind {
    /// The store ran out of fuel.
    OutOfFuel,
    /// The epoch deadline passed.
    Interrupted,
    /// Any other trap: an unreachable instruction, a bounds or a call fault, or a stack overflow.
    Other,
    /// A VM thread ended without finishing its run (a panic in host code): a host fault, never the input's.
    Host,
}

/// Classifies a call's error by the runtime's trap kind.
pub(crate) fn trap_kind(error: &wasmtime::Error) -> TrapKind {
    match error.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => TrapKind::OutOfFuel,
        Some(Trap::Interrupt) => TrapKind::Interrupted,
        _ => TrapKind::Other,
    }
}
