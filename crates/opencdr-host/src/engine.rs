//! The one wasmtime `Engine` of a host, configured as design §6.1 requires, and the epoch ticker that
//! drives its wall-clock backstop (ADR-0003 decision 7). Both are owned by one [`crate::Host`]; nothing
//! is global.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::error::HostError;

/// One epoch tick: the granularity of the wall-clock backstop (ADR-0003 decision 7).
pub(crate) const EPOCH_TICK: Duration = Duration::from_millis(1);

/// The most stack one guest call may use before it traps (a stack overflow is then an ordinary trap, classified
/// like any other). Set explicitly, below wasmtime's 512 KiB default, so the headroom a thread needs is fixed by
/// this crate. Every VM runs on a thread of its own with std's 2 MiB default stack, and the thread that calls
/// `Host::disarm` (or `identify`, or the verifier) needs at least 1 MiB free beyond its own frames: the guest
/// bound plus the host frames of one call fit in that.
pub(crate) const WASM_STACK_BYTES: usize = 256 * 1024;

/// Builds the engine: fuel metering and epoch interruption on, NaN canonicalisation on, and every
/// proposal the design does not enable off. Bulk memory and reference types stay on for Rust `std`
/// guests (design §6.1). WASI is absent: nothing in this build links it.
///
/// Threads, exceptions, function references and the component model are not set here because the
/// cargo features that compile their switches in (`threads`, `gc`, `component-model`) are not enabled:
/// wasmtime then has no method for them, and the engine cannot turn them on. The lean feature set is
/// the one guest-abi.md F11 measured.
pub(crate) fn build_engine() -> Result<wasmtime::Engine, HostError> {
    let mut config = wasmtime::Config::new();
    config
        .consume_fuel(true)
        .epoch_interruption(true)
        .cranelift_nan_canonicalization(true)
        .max_wasm_stack(WASM_STACK_BYTES)
        .wasm_memory64(false)
        .wasm_multi_memory(false)
        .wasm_simd(false)
        .wasm_relaxed_simd(false)
        .wasm_gc(false)
        .wasm_tail_call(false)
        .wasm_wide_arithmetic(false)
        .wasm_custom_page_sizes(false);
    wasmtime::Engine::new(&config).map_err(|_| HostError::Engine)
}

/// The thread that advances the engine's epoch once per [`EPOCH_TICK`]. It is joined when dropped, so
/// the engine's deadlines stop advancing exactly when the host that owns the ticker goes away.
pub(crate) struct EpochTicker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl EpochTicker {
    /// Starts the ticker for `engine`. The thread holds its own clone of the engine.
    pub(crate) fn start(engine: wasmtime::Engine) -> Result<Self, HostError> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("opencdr-epoch".to_owned())
            .spawn(move || {
                while !flag.load(Ordering::Acquire) {
                    std::thread::sleep(EPOCH_TICK);
                    engine.increment_epoch();
                }
            })
            .map_err(|_| HostError::Engine)?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for EpochTicker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            // A ticker that panicked has nothing left to join. Its epoch then stops advancing, so the
            // wall-clock backstop stops firing; the fuel bound, which is the enforced CPU limit, still holds.
            let _ = thread.join();
        }
    }
}
