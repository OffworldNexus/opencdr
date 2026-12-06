//! WALL-2 and IMG-6 on the checked import itself (guest-abi.md F10, design §4.2): the hostile argument
//! matrix runs through real wasmtime, against a hand-written WAT guest that calls `opencdr.read` with the
//! arguments of each case. A refused call returns `-1`, records its reason, zeroes the fuel and poisons
//! the instance; an accepted call copies exactly the bytes the input holds.

use std::sync::Arc;

use wasmtime::{Instance, Linker, Memory, Module, Store, TypedFunc};

use super::link;
use crate::config::ImportFuel;
use crate::engine::build_engine;
use crate::guest::{Guest, Record, Refusal};
use crate::vm::{self, Budget};

/// One memory page, in bytes.
const PAGE: usize = 65_536;

/// The identify prefix, the read window of the identify role (the single owner is `opencdr_core`).
const PREFIX: u64 = opencdr_core::IDENTIFY_PREFIX_BYTES as u64;

/// A guest that calls `read` with its three arguments, and grows its memory by one page on request.
const GUEST: &str = r#"(module
  (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
  (memory (export "memory") 1 16)
  (func (export "read") (param i64 i64 i64) (result i64)
    local.get 0 local.get 1 local.get 2 call $read)
  (func (export "grow") (result i32) i32.const 1 memory.grow)
)"#;

/// A running probe: the store, the guest's memory and its two exports.
struct Probe {
    store: Store<Guest>,
    memory: Memory,
    read: TypedFunc<(i64, i64, i64), i64>,
    grow: TypedFunc<(), i32>,
    _instance: Instance,
}

/// A probe over `input`, with `read_cap` as the role's window, `fuel` in the store and the memory
/// allowed to grow to `memory_bytes`.
fn probe(input: &[u8], read_cap: u64, fuel: u64, memory_bytes: usize) -> Result<Probe, String> {
    let engine = build_engine().map_err(|err| err.to_string())?;
    let binary = wat::parse_str(GUEST).map_err(|err| err.to_string())?;
    let module = Module::new(&engine, &binary).map_err(|err| err.to_string())?;
    let input_len = u64::try_from(input.len()).map_err(|err| err.to_string())?;
    let guest = Guest::new(
        Arc::from(input),
        input_len,
        read_cap,
        ImportFuel {
            per_call: 10,
            per_byte: 1,
        },
        vm::limits(memory_bytes),
    );
    let mut store = Store::new(&engine, guest);
    store.limiter(|guest| guest);
    vm::arm(
        &mut store,
        Budget {
            fuel,
            deadline_ticks: 10_000,
        },
    )
    .map_err(|err| err.to_string())?;
    let mut linker = Linker::new(&engine);
    link(&mut linker).map_err(|err| err.to_string())?;
    let instance = linker
        .instantiate(&mut store, &module)
        .map_err(|err| err.to_string())?;
    let memory = instance
        .get_memory(&mut store, "memory")
        .ok_or("the guest exports no memory")?;
    let read = instance
        .get_typed_func::<(i64, i64, i64), i64>(&mut store, "read")
        .map_err(|err| err.to_string())?;
    let grow = instance
        .get_typed_func::<(), i32>(&mut store, "grow")
        .map_err(|err| err.to_string())?;
    Ok(Probe {
        store,
        memory,
        read,
        grow,
        _instance: instance,
    })
}

/// A probe with the identify window and the full memory cap.
fn identify_probe(input: &[u8]) -> Result<Probe, String> {
    probe(input, 256, 10_000_000, 16 * PAGE)
}

/// The byte at `at` of the guest's memory, or an error if it is out of range.
fn byte_at(probe: &Probe, at: usize) -> Result<u8, String> {
    let mut one = [0_u8; 1];
    probe
        .memory
        .read(&probe.store, at, &mut one)
        .map_err(|err| err.to_string())?;
    Ok(one[0])
}

/// A refused call: `-1`, the range reason recorded, and the fuel set to zero.
fn expect_refused(probe: &mut Probe, args: (i64, i64, i64), reason: Refusal) -> Result<(), String> {
    let result = probe
        .read
        .call(&mut probe.store, args)
        .map_err(|err| format!("the refused call trapped: {err}"))?;
    if result != -1 {
        return Err(format!("the call {args:?} returned {result}, not -1"));
    }
    if probe.store.data().first != Some(Record::Refused(reason)) {
        return Err(format!("the call {args:?} did not record {reason:?}"));
    }
    if probe.store.get_fuel().map_err(|err| err.to_string())? != 0 {
        return Err("a refusal did not set the fuel to zero".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_negative_pointer_is_refused() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(&mut probe, (0, -1, 1), Refusal::Range)
}

#[test]
fn wall_2_a_pointer_past_the_memory_is_refused() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(&mut probe, (0, 0x7FFF_FFFF, 1), Refusal::Range)
}

#[test]
fn wall_2_a_pointer_plus_length_that_overflows_is_refused() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(&mut probe, (0, -2, 4), Refusal::Range)
}

#[test]
fn wall_2_a_huge_length_is_refused_before_any_copy() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(&mut probe, (0, 0, i64::MAX), Refusal::Range)
}

#[test]
fn wall_2_an_offset_plus_length_that_overflows_is_refused() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(&mut probe, (-1, 0, 2), Refusal::Range)
}

#[test]
fn wall_2_a_zero_length_past_the_memory_is_refused() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(
        &mut probe,
        (
            0,
            i64::try_from(PAGE + 1).map_err(|err| err.to_string())?,
            0,
        ),
        Refusal::Range,
    )
}

#[test]
fn wall_2_a_zero_length_at_the_memory_end_copies_nothing() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    let end = i64::try_from(PAGE).map_err(|err| err.to_string())?;
    let result = probe
        .read
        .call(&mut probe.store, (0, end, 0))
        .map_err(|err| err.to_string())?;
    if result != 0 || probe.store.data().first.is_some() {
        return Err("a zero-length read at the memory end was refused or copied".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_length_past_the_memory_end_is_refused_whole() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    let at = i64::try_from(PAGE - 2).map_err(|err| err.to_string())?;
    expect_refused(&mut probe, (0, at, 4), Refusal::Range)?;
    if byte_at(&probe, PAGE - 2)? != 0 || byte_at(&probe, PAGE - 1)? != 0 {
        return Err("a refused read wrote into guest memory".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_read_past_the_identify_window_is_refused() -> Result<(), String> {
    let mut probe = identify_probe(&[7_u8; 300])?;
    expect_refused(&mut probe, (250, 0, 10), Refusal::ReadCap)
}

#[test]
fn wall_2_a_read_inside_the_window_copies_exactly_its_bytes() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    let result = probe
        .read
        .call(&mut probe.store, (2, 16, 4))
        .map_err(|err| err.to_string())?;
    if result != 4 || probe.store.data().first.is_some() {
        return Err("an accepted read did not return its count".to_owned());
    }
    let copied = (0..4)
        .map(|index| byte_at(&probe, 16 + index))
        .collect::<Result<Vec<u8>, String>>()?;
    if copied != b"2345" {
        return Err("the copied bytes are not the input's bytes".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_an_offset_at_the_end_of_the_input_copies_nothing() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    let result = probe
        .read
        .call(&mut probe.store, (10, 0, 5))
        .map_err(|err| err.to_string())?;
    if result != 0 || probe.store.data().first.is_some() {
        return Err("a read at the end of the input was not an empty read".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_short_count_at_the_end_of_the_input_is_normal() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    let result = probe
        .read
        .call(&mut probe.store, (8, 0, 5))
        .map_err(|err| err.to_string())?;
    if result != 2 || probe.store.data().first.is_some() {
        return Err("a short read at the end was not a count of 2".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_the_memory_length_is_read_at_each_call() -> Result<(), String> {
    let page = i64::try_from(PAGE).map_err(|err| err.to_string())?;
    // Before any growth the memory is one page, so a pointer at its end is past the memory.
    let mut before = identify_probe(b"0123456789")?;
    expect_refused(&mut before, (0, page, 1), Refusal::Range)?;
    // After the guest grows its memory, the same pointer is inside it: a length cached at
    // instantiation would refuse it, so the call must read the length again.
    let mut after = identify_probe(b"0123456789")?;
    let status = after
        .grow
        .call(&mut after.store, ())
        .map_err(|err| err.to_string())?;
    if status != 1 {
        return Err(format!("the guest could not grow its memory: {status}"));
    }
    let result = after
        .read
        .call(&mut after.store, (0, page, 1))
        .map_err(|err| err.to_string())?;
    if result != 1 || after.store.data().first.is_some() {
        return Err("a stale memory length refused a pointer the grown memory holds".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_refusal_poisons_the_instance() -> Result<(), String> {
    let mut probe = identify_probe(b"0123456789")?;
    expect_refused(&mut probe, (0, -1, 1), Refusal::Range)?;
    if probe.read.call(&mut probe.store, (0, 0, 1)).is_ok() {
        return Err("a call after a refusal did not trap".to_owned());
    }
    if probe.store.data().first != Some(Record::Refused(Refusal::Range)) {
        return Err("the first refusal was replaced".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_too_little_fuel_for_a_call_is_a_fuel_record() -> Result<(), String> {
    // The store has 5 units; the call debits 10 per call plus one per byte, so it cannot be paid.
    let mut probe = probe(b"0123456789", PREFIX, 5, 16 * PAGE)?;
    if probe.read.call(&mut probe.store, (0, 0, 4)).is_ok() {
        return Err("a call the fuel cannot pay did not trap".to_owned());
    }
    if probe.store.data().first != Some(Record::Fuel) {
        return Err("the unpaid call did not record the fuel".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_growth_the_limiter_refuses_is_a_memory_record() -> Result<(), String> {
    // The memory may not grow past one page: the guest's grow is refused and recorded.
    let mut probe = probe(b"0123456789", PREFIX, 10_000_000, PAGE)?;
    let status = probe
        .grow
        .call(&mut probe.store, ())
        .map_err(|err| err.to_string())?;
    if status != -1 || probe.store.data().first != Some(Record::Memory) {
        return Err("a refused growth was not recorded as a memory record".to_owned());
    }
    Ok(())
}
