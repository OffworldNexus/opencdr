//! The checked imports (ADR-0001 decision 4; design §4.2 "The checked import"): one implementation for
//! every role. The order is fixed: (1) ranges in `u64` with checked arithmetic, against the memory length
//! read at this call (never cached across calls or a `memory.grow`); (2) the role's caps; (3) a saturating
//! fuel debit `per_call + per_byte × n`; (4) one copy; (5) the count. A refusal in steps 1 or 2 records the
//! reason, returns `-1`, sets the store's fuel to zero and poisons the instance: every later import traps,
//! and the host calls no export again. The pipeline's `write` and encoder `read` live in `pipe`; they use
//! the helpers here.

use std::sync::Arc;

use wasmtime::{Caller, Extern, Linker, Memory};

use crate::guest::{Guest, Record, Refusal};

#[cfg(test)]
mod tests;

/// Links the identify and decoder `read` import: it serves the guest's input.
pub(crate) fn link(linker: &mut Linker<Guest>) -> wasmtime::Result<()> {
    linker.func_wrap(
        "opencdr",
        "read",
        |caller: Caller<'_, Guest>, offset: i64, ptr: i64, len: i64| read(caller, offset, ptr, len),
    )?;
    Ok(())
}

/// The `read` import: copies the input from `offset` (at most `len` bytes) into guest memory at `ptr`, and
/// returns the count. Arguments arrive as `i64` and are reinterpreted as `u64`.
fn read(mut caller: Caller<'_, Guest>, offset: i64, ptr: i64, len: i64) -> wasmtime::Result<i64> {
    let (offset, ptr, len) = (
        offset.cast_unsigned(),
        ptr.cast_unsigned(),
        len.cast_unsigned(),
    );
    check_poisoned(&caller)?;
    let memory = memory_of(&mut caller)?;
    let memory_len = memory_len(&caller, memory);

    // Step 1: the guest's range, checked in u64 against this call's memory length.
    let Some(end) = ptr.checked_add(len) else {
        return refuse(&mut caller, Refusal::Range);
    };
    if end > memory_len {
        return refuse(&mut caller, Refusal::Range);
    }
    let Some(read_end) = offset.checked_add(len) else {
        return refuse(&mut caller, Refusal::Range);
    };
    // Step 2: the role's read window.
    if read_end > caller.data().read_cap {
        return refuse(&mut caller, Refusal::ReadCap);
    }

    // Bytes that exist to be copied: none at or past the end of the document (a short count is normal).
    let moved = len.min(caller.data().input_len.saturating_sub(offset));

    // Step 3: the fuel debit, before the copy.
    debit(&mut caller, moved)?;

    // Step 4: one copy, from the host's input into guest memory. The input is cloned by reference, so the
    // copy does not hold the caller while it writes the guest's memory.
    if moved > 0 {
        let input = Arc::clone(&caller.data().input);
        let start = usize::try_from(offset).map_err(|_| trap("offset out of range"))?;
        let count = usize::try_from(moved).map_err(|_| trap("length out of range"))?;
        let end = start
            .checked_add(count)
            .ok_or_else(|| trap("length out of range"))?;
        let chunk = input
            .get(start..end)
            .ok_or_else(|| trap("the input does not hold the read"))?;
        let dest = usize::try_from(ptr).map_err(|_| trap("pointer out of range"))?;
        memory
            .write(&mut caller, dest, chunk)
            .map_err(|_| trap("guest memory write failed"))?;
    }
    // Step 5: the count.
    Ok(i64::try_from(moved).unwrap_or(i64::MAX))
}

/// Refuses the call: records the reason, poisons the instance, zeroes the fuel and returns `-1`.
pub(crate) fn refuse(caller: &mut Caller<'_, Guest>, refusal: Refusal) -> wasmtime::Result<i64> {
    let guest = caller.data_mut();
    guest.record(Record::Refused(refusal));
    guest.poisoned = true;
    caller.set_fuel(0)?;
    Ok(-1)
}

/// Stops the instance without a record: the lockstep handoff closed, and the attempt's outcome is already
/// fixed. Poisons it, zeroes the fuel and returns `-1`.
pub(crate) fn poison_quietly(caller: &mut Caller<'_, Guest>) -> wasmtime::Result<i64> {
    caller.data_mut().poisoned = true;
    caller.set_fuel(0)?;
    Ok(-1)
}

/// Traps a call of an instance that a refusal has poisoned.
pub(crate) fn check_poisoned(caller: &Caller<'_, Guest>) -> wasmtime::Result<()> {
    if caller.data().poisoned {
        return Err(trap("the instance is poisoned"));
    }
    Ok(())
}

/// The guest's exported memory, or a trap if it has none (every validated module has one).
pub(crate) fn memory_of(caller: &mut Caller<'_, Guest>) -> wasmtime::Result<Memory> {
    caller
        .get_export("memory")
        .and_then(Extern::into_memory)
        .ok_or_else(|| trap("the module exports no memory"))
}

/// The memory's length in bytes, read at this call.
pub(crate) fn memory_len(caller: &Caller<'_, Guest>, memory: Memory) -> u64 {
    u64::try_from(memory.data_size(caller)).unwrap_or(u64::MAX)
}

/// Debits the fuel of a call that moves `moved` bytes. Too little fuel is the host's own record,
/// `fuel-exceeded`, and traps the call.
pub(crate) fn debit(caller: &mut Caller<'_, Guest>, moved: u64) -> wasmtime::Result<()> {
    let fuel = caller.data().import_fuel;
    let cost = fuel
        .per_call
        .saturating_add(fuel.per_byte.saturating_mul(moved));
    let have = caller.get_fuel()?;
    if have < cost {
        let guest = caller.data_mut();
        guest.record(Record::Fuel);
        guest.poisoned = true;
        return Err(trap("the import fuel is exhausted"));
    }
    caller.set_fuel(have.saturating_sub(cost))?;
    Ok(())
}

/// A trap raised by the host. Its text is never forwarded: the outcome comes from the records and the
/// trap's kind.
pub(crate) fn trap(message: &'static str) -> wasmtime::Error {
    wasmtime::Error::msg(message)
}
