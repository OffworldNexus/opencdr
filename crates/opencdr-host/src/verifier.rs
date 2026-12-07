//! The verifier VM (ADR-0001 decision 6, design §4.2 "Verifier module"): a fresh instance per attempt,
//! driven as a pure step function. Each step the host writes the attempt's `VerifierParams`, the
//! round-tripped state and the first `min(len, 4096)` frame bytes into the window the module names, and
//! calls `opencdr_verify_step(len)`. Only a literal `0` accepts; the state is copied back only on
//! acceptance. The verifier holds no state of its own between calls.

use opencdr_ir::{
    CONTROL_WINDOW, VERIFIER_PARAMS_BYTES, VERIFIER_STATE_BYTES, WINDOW_BYTES, WINDOW_FRAME_AT,
    WINDOW_STATE_AT,
};
use opencdr_policy::AttemptParams;
use std::time::Instant;

use wasmtime::{Engine, Instance, Memory, Module, Store, StoreLimits, TypedFunc};

use crate::config::Role;
use crate::error::HostError;
use crate::host::{Host, VmUsage};
use crate::vm::{self, Budget, TrapKind};

#[cfg(test)]
mod tests;

/// The verifier's memory: its declared memory is fixed at 1 MiB (ADR-0003).
const MEMORY_BYTES: usize = vm::SMALL_MODULE_MEMORY_BYTES;
/// The fuel one verifier call may spend: the one named budget of a verifier call, shared by every call of the
/// verifier (`verify_step` and `verify_end`). Measured by `scripts/verifier-smoke.py` group vi (#178, attempt 2):
/// the worst warm `Meta` step is 2,700,861 fuel (a 1,024-byte ASCII author text); the worst step of a fresh
/// document, its first step on a fresh instance, is 2,715,012 fuel; and the first call of an instance, which runs
/// the module's initialisers (the literal range trees), is 589,588 fuel. Two times the worst step is 5,401,722, and
/// the first call plus the worst step is 3,290,449. The power of two at or above both is 8,388,608 (2^23), so the
/// budget is unchanged.
pub(crate) const VERIFIER_CALL_FUEL: u64 = 8_388_608;

/// The verifier's verdict on one step or on the end of the stream. Only `Accepted` lets a frame on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The verifier returned `0`: the frame (or the end of the stream) is valid.
    Accepted,
    /// The verifier returned another value, or trapped with no budget behind the trap: `invalid-ir`.
    Refused,
    /// The verifier's own fuel ran out: the host's `fuel-exceeded` record.
    OutOfFuel,
    /// The verifier's deadline passed: the host's `time-exceeded` record.
    Interrupted,
}

/// One verifier instance, for one attempt. Build it with [`VerifierVm::new`], feed it every frame with
/// [`VerifierVm::step`] and close the stream with [`VerifierVm::end`]. Dropping it ends the attempt.
pub struct VerifierVm {
    store: Store<StoreLimits>,
    memory: Memory,
    step: TypedFunc<i64, i32>,
    end: TypedFunc<(), i32>,
    window: usize,
    params: [u8; VERIFIER_PARAMS_BYTES],
    state: [u8; VERIFIER_STATE_BYTES],
    /// The fuel of every call so far, the window call and instantiation included.
    fuel: u64,
}

/// The fuel a call of the verifier's store spent: its per-call budget less what the store has left.
fn spent(store: &Store<StoreLimits>) -> u64 {
    store
        .get_fuel()
        .map_or(0, |left| VERIFIER_CALL_FUEL.saturating_sub(left))
}

impl VerifierVm {
    /// A fresh verifier instance under the attempt's parameters. The window the module names must fit
    /// its memory, checked once here.
    ///
    /// # Errors
    ///
    /// `Instantiate` when the module cannot be instantiated or lacks its export; `VerifierWindow` when
    /// the window base is negative or the window does not fit the memory; `DeadlinePassed` when `deadline`
    /// has passed before or during the setup.
    ///
    /// `deadline` is the attempt's deadline (ADR-0003 decision 7): the instance is interrupted once it has
    /// passed. The fuel per call is the constant budget of this module.
    pub fn new(host: &Host, params: &AttemptParams, deadline: Instant) -> Result<Self, HostError> {
        Self::instantiate(&host.engine, &host.verifier, params, deadline)
    }

    /// The instance of a verifier module under the attempt's parameters. `new` is this over the host's
    /// own engine and module; the crate's tests use it over a module they compile themselves.
    pub(crate) fn instantiate(
        engine: &Engine,
        module: &Module,
        params: &AttemptParams,
        deadline: Instant,
    ) -> Result<Self, HostError> {
        Self::instantiate_raw(engine, module, params.verifier().to_bytes(), deadline)
    }

    /// A verifier instance under 32 raw parameter bytes, written as they are. The differential
    /// (`tests/wall_1_verifier_differential.rs`) needs the words `AttemptParams` cannot express: reserved metadata bits,
    /// zero sides, a zero pixel cap. Test and `testkit` builds only: a shipped host hands the verifier the bytes a policy
    /// derived, never bytes it made up.
    #[cfg(any(test, feature = "testkit"))]
    pub fn from_raw_params(
        host: &Host,
        params: [u8; VERIFIER_PARAMS_BYTES],
        deadline: Instant,
    ) -> Result<Self, HostError> {
        Self::instantiate_raw(&host.engine, &host.verifier, params, deadline)
    }

    /// The one body of both constructors: the module's instance, its window checked once, the parameter bytes kept.
    fn instantiate_raw(
        engine: &Engine,
        module: &Module,
        params: [u8; VERIFIER_PARAMS_BYTES],
        deadline: Instant,
    ) -> Result<Self, HostError> {
        // A deadline that has already passed is `time-exceeded` before any guest code runs: whether the first epoch
        // tick lands during instantiation depends on the machine's load, the verdict must not.
        if Instant::now() >= deadline {
            return Err(HostError::DeadlinePassed);
        }
        let mut store = Store::new(engine, vm::limits(MEMORY_BYTES));
        store.limiter(|limits| limits);
        vm::arm(
            &mut store,
            Budget {
                fuel: VERIFIER_CALL_FUEL,
                deadline_ticks: vm::ticks_until(deadline),
            },
        )?;
        let instantiate = HostError::Instantiate {
            role: Role::Verifier,
        };
        // Instantiation runs the module's initialisers under the deadline: an epoch trap there is the deadline too.
        let instance = Instance::new(&mut store, module, &[]).map_err(|error| {
            if matches!(vm::trap_kind(&error), TrapKind::Interrupted) {
                HostError::DeadlinePassed
            } else {
                instantiate
            }
        })?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or(instantiate)?;
        let window_of = instance
            .get_typed_func::<(), i32>(&mut store, "opencdr_window")
            .map_err(|_| instantiate)?;
        let step = instance
            .get_typed_func::<i64, i32>(&mut store, "opencdr_verify_step")
            .map_err(|_| instantiate)?;
        let end = instance
            .get_typed_func::<(), i32>(&mut store, "opencdr_verify_end")
            .map_err(|_| instantiate)?;
        // The window call runs guest code under the deadline. The deadline can pass between `arm` and here, when the
        // thread is descheduled (the budget is measured in milliseconds): an epoch trap then is the deadline, and it is
        // reported as such, never as a window fault.
        let base = window_of.call(&mut store, ()).map_err(|error| {
            if matches!(vm::trap_kind(&error), TrapKind::Interrupted) {
                HostError::DeadlinePassed
            } else {
                HostError::VerifierWindow
            }
        })?;
        let fuel = spent(&store);
        let window = usize::try_from(base).map_err(|_| HostError::VerifierWindow)?;
        let window_end = window
            .checked_add(WINDOW_BYTES)
            .ok_or(HostError::VerifierWindow)?;
        if window_end > memory.data_size(&store) {
            return Err(HostError::VerifierWindow);
        }
        Ok(Self {
            store,
            memory,
            step,
            end,
            window,
            params,
            state: [0; VERIFIER_STATE_BYTES],
            fuel,
        })
    }

    /// What the verifier has used so far: its memory (the size its module declares, fixed) and the fuel of every call.
    pub(crate) fn usage(&self) -> VmUsage {
        VmUsage {
            memory_bytes: u64::try_from(self.memory.data_size(&self.store)).unwrap_or(u64::MAX),
            fuel: self.fuel,
        }
    }

    /// Verifies the next frame of the stream. `frame` is the whole frame (its tag, its length and its
    /// body); only its first `min(len, 4096)` bytes enter the window, and the length is passed as is.
    pub fn step(&mut self, frame: &[u8]) -> Verdict {
        let Ok(frame_len) = i64::try_from(frame.len()) else {
            return Verdict::Refused;
        };
        let take = frame.len().min(CONTROL_WINDOW);
        let Some(head) = frame.get(..take) else {
            return Verdict::Refused;
        };
        if self.load_window(head).is_err() {
            return Verdict::Refused;
        }
        self.call_step(frame_len)
    }

    /// Calls `opencdr_verify_step` on the window as it stands, and copies the state back on `0`.
    fn call_step(&mut self, frame_len: i64) -> Verdict {
        if self.refuel().is_err() {
            return Verdict::Refused;
        }
        let result = self.step.call(&mut self.store, frame_len);
        self.fuel = self.fuel.saturating_add(spent(&self.store));
        match result {
            Ok(0) => {
                if self.read_state().is_err() {
                    return Verdict::Refused;
                }
                Verdict::Accepted
            }
            Ok(_) => Verdict::Refused,
            Err(error) => verdict_of(&error),
        }
    }

    /// Closes the stream: `Accepted` iff the state is complete (`End` seen, every declared count met).
    pub fn end(&mut self) -> Verdict {
        if self.load_window(&[]).is_err() || self.refuel().is_err() {
            return Verdict::Refused;
        }
        let result = self.end.call(&mut self.store, ());
        self.fuel = self.fuel.saturating_add(spent(&self.store));
        match result {
            Ok(0) => Verdict::Accepted,
            Ok(_) => Verdict::Refused,
            Err(error) => verdict_of(&error),
        }
    }

    /// Writes the parameters, the state and the frame head into the window, at the offsets the IR
    /// constants name relative to the module's window base.
    fn load_window(&mut self, head: &[u8]) -> Result<(), ()> {
        let params = self.params;
        let state = self.state;
        self.write_at(0, &params)?;
        self.write_at(WINDOW_STATE_AT, &state)?;
        self.write_at(WINDOW_FRAME_AT, head)
    }

    /// Writes `bytes` at `offset` within the window. The window was checked to fit the memory.
    fn write_at(&mut self, offset: usize, bytes: &[u8]) -> Result<(), ()> {
        let at = self.window.checked_add(offset).ok_or(())?;
        self.memory
            .write(&mut self.store, at, bytes)
            .map_err(|_| ())
    }

    /// Copies the verifier's next state out of the window. Called only after an accepted step.
    fn read_state(&mut self) -> Result<(), ()> {
        let at = self.window.checked_add(WINDOW_STATE_AT).ok_or(())?;
        self.memory
            .read(&self.store, at, &mut self.state)
            .map_err(|_| ())
    }

    /// Gives the store its per-call fuel.
    fn refuel(&mut self) -> Result<(), ()> {
        self.store.set_fuel(VERIFIER_CALL_FUEL).map_err(|_| ())
    }
}

/// The verdict of a trap: the verifier's own budget is a host record, anything else is `invalid-ir`.
fn verdict_of(error: &wasmtime::Error) -> Verdict {
    match vm::trap_kind(error) {
        TrapKind::OutOfFuel => Verdict::OutOfFuel,
        TrapKind::Interrupted => Verdict::Interrupted,
        TrapKind::Other | TrapKind::Host => Verdict::Refused,
    }
}
