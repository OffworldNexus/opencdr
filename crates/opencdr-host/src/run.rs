//! The decoder and encoder VMs of one attempt (ADR-0001 decision 5). Each runs on its own thread and waits for its
//! first turn before anything of it exists. Then it builds a fresh store and instance under the attempt's budgets,
//! runs its export, and hands the turn back with its result. Nothing else touches its store, so one VM's memory
//! never reaches another document (WALL-3). Each VM's epoch deadline is the time the attempt has left when the VM
//! starts, so no VM outlives the attempt.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use wasmtime::{Engine, Instance, Linker, Module, Store};

use crate::config::ImportFuel;
use crate::guest::{DecoderSide, EncoderSide, Guest, Pipe};
use crate::host::VmUsage;
use crate::link::{Exit, Link, Turn, VmEnd};
use crate::outcome::Budgets;
use crate::pipe::{link_decoder, link_encoder};
use crate::vm::{self, Budget, TrapKind, trap_kind};

/// What one attempt's VMs share: the engine and the module of their role, the handoff, the document, the budgets
/// and the attempt's deadline.
pub(crate) struct Vm<'a> {
    /// The host's engine.
    pub(crate) engine: &'a Engine,
    /// The module of this VM's role and format.
    pub(crate) module: &'a Module,
    /// The lockstep handoff of the attempt.
    pub(crate) link: Arc<Link>,
    /// The document a decoder reads; an encoder is given an empty input and never reads one.
    pub(crate) input: Arc<[u8]>,
    /// The fuel each checked import debits.
    pub(crate) import_fuel: ImportFuel,
    /// The attempt's budgets.
    pub(crate) budgets: Budgets,
    /// The attempt's deadline: each VM is armed with the time left until it.
    pub(crate) deadline: Instant,
    /// The host's count of decoder VMs started (a diagnostic).
    pub(crate) started: &'a AtomicU64,
}

/// The decoder's entry arguments (ADR-0001 decision 3), derived from the attempt's parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecodeCall {
    /// `max_width`, the largest page width.
    pub(crate) max_width: i32,
    /// `max_height`, the largest page height.
    pub(crate) max_height: i32,
    /// `max_pixels`, the largest page area.
    pub(crate) max_pixels: i64,
    /// The options word.
    pub(crate) options: i64,
    /// The metadata field mask (`meta_fields`).
    pub(crate) meta_fields: i32,
}

/// The encoder's entry arguments (ADR-0001 decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EncodeCall {
    /// The quality, `1` to `100`; ignored by lossless encoders.
    pub(crate) quality: i32,
    /// The options word (ADR-0002, `EncoderOptions`).
    pub(crate) options: i64,
}

/// A guest-side link function: registers the imports of one role.
type LinkFn = fn(&mut Linker<Guest>) -> wasmtime::Result<()>;

/// Runs the decoder: waits for its turn, runs `opencdr_decode`, and hands the turn back with its end. If the run
/// ends any other way, the exit guard reports a host fault.
pub(crate) fn run_decoder(vm: &Vm<'_>, call: DecodeCall) {
    let mut exit = Exit::new(&vm.link, Turn::Decoder);
    if vm.link.await_turn(Turn::Decoder) {
        return;
    }
    vm.started.fetch_add(1, Ordering::Relaxed);
    let input_len = u64::try_from(vm.input.len()).unwrap_or(u64::MAX);
    let guest = Guest::new(
        Arc::clone(&vm.input),
        input_len,
        u64::MAX,
        vm.import_fuel,
        vm::limits(vm.budgets.max_memory),
    )
    .with_pipe(Pipe::Decoder(DecoderSide {
        link: Arc::clone(&vm.link),
        ir_bytes: 0,
        max_ir_bytes: vm.budgets.max_ir_bytes,
    }));
    let mut store = Store::new(vm.engine, guest);
    store.limiter(|guest| guest);
    let status = match instance(&mut store, vm, link_decoder) {
        Ok(instance) => call_decoder(&mut store, instance, input_len, call),
        Err(kind) => Err(kind),
    };
    let end = VmEnd {
        record: store.data().first,
        status,
        usage: usage_of(&store, vm.budgets.max_fuel),
    };
    vm.link.finish(Turn::Decoder, end, Vec::new());
    exit.finished();
}

/// The decoder's export, called with its six arguments.
fn call_decoder(
    store: &mut Store<Guest>,
    instance: Instance,
    input_len: u64,
    call: DecodeCall,
) -> Result<i32, TrapKind> {
    let decode = instance
        .get_typed_func::<(i64, i32, i32, i64, i64, i32), i32>(&mut *store, "opencdr_decode")
        .map_err(|_| TrapKind::Other)?;
    let input_len = i64::try_from(input_len).unwrap_or(i64::MAX);
    decode
        .call(
            &mut *store,
            (
                input_len,
                call.max_width,
                call.max_height,
                call.max_pixels,
                call.options,
                call.meta_fields,
            ),
        )
        .map_err(|err| trap_kind(&err))
}

/// Runs the encoder: waits for its turn, runs `opencdr_encode`, and hands the turn back with its end and its
/// output. The encoder's store holds an empty input: it reads only the verified window.
pub(crate) fn run_encoder(vm: &Vm<'_>, call: EncodeCall) {
    let mut exit = Exit::new(&vm.link, Turn::Encoder);
    if vm.link.await_turn(Turn::Encoder) {
        return;
    }
    vm.started.fetch_add(1, Ordering::Relaxed);
    let empty: Arc<[u8]> = Arc::from(Vec::new());
    let guest = Guest::new(
        empty,
        0,
        0,
        vm.import_fuel,
        vm::limits(vm.budgets.max_memory),
    )
    .with_pipe(Pipe::Encoder(EncoderSide {
        link: Arc::clone(&vm.link),
        output: Vec::new(),
        max_output_bytes: vm.budgets.max_output_bytes,
    }));
    let mut store = Store::new(vm.engine, guest);
    store.limiter(|guest| guest);
    let status = match instance(&mut store, vm, link_encoder) {
        Ok(instance) => {
            let status = call_encoder(&mut store, instance, call);
            #[cfg(any(test, feature = "testkit"))]
            vm.link.note_memory(memory_size(&mut store, instance));
            status
        }
        Err(kind) => Err(kind),
    };
    let end = VmEnd {
        record: store.data().first,
        status,
        usage: usage_of(&store, vm.budgets.max_fuel),
    };
    let output = match &mut store.data_mut().pipe {
        Pipe::Encoder(side) => std::mem::take(&mut side.output),
        Pipe::None | Pipe::Decoder(_) => Vec::new(),
    };
    vm.link.finish(Turn::Encoder, end, output);
    exit.finished();
}

/// The size of an instance's linear memory in bytes, which only grows: its high-water mark after a call (testkit builds
/// only). Zero when the instance exports no memory.
#[cfg(any(test, feature = "testkit"))]
fn memory_size(store: &mut Store<Guest>, instance: Instance) -> u64 {
    let Some(memory) = instance.get_memory(&mut *store, "memory") else {
        return 0;
    };
    u64::try_from(memory.data_size(&*store)).unwrap_or(0)
}

/// The encoder's export, called with its quality and its options word.
fn call_encoder(
    store: &mut Store<Guest>,
    instance: Instance,
    call: EncodeCall,
) -> Result<i32, TrapKind> {
    let encode = instance
        .get_typed_func::<(i32, i64), i32>(&mut *store, "opencdr_encode")
        .map_err(|_| TrapKind::Other)?;
    encode
        .call(&mut *store, (call.quality, call.options))
        .map_err(|err| trap_kind(&err))
}

/// What a VM used: its peak linear memory, and the fuel its budget has lost (the budget less what the store has left).
/// A store whose fuel cannot be read reports no fuel rather than a guess.
fn usage_of(store: &Store<Guest>, budget: u64) -> VmUsage {
    VmUsage {
        memory_bytes: u64::try_from(store.data().peak_memory).unwrap_or(u64::MAX),
        fuel: store
            .get_fuel()
            .map_or(0, |left| budget.saturating_sub(left)),
    }
}

/// A fresh instance under the VM's budget, linked with its role's imports. The epoch deadline is the time the
/// attempt has left. A failure is `Other`: the record, if the limiter refused the memory, says why.
fn instance(store: &mut Store<Guest>, vm: &Vm<'_>, link: LinkFn) -> Result<Instance, TrapKind> {
    vm::arm(
        store,
        Budget {
            fuel: vm.budgets.max_fuel,
            deadline_ticks: vm::ticks_until(vm.deadline),
        },
    )
    .map_err(|_| TrapKind::Other)?;
    let mut linker = Linker::new(vm.engine);
    link(&mut linker).map_err(|_| TrapKind::Other)?;
    linker
        .instantiate(&mut *store, vm.module)
        .map_err(|err| trap_kind(&err))
}
