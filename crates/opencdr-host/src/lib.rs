//! OpenCDR host core: the one native Rust host of the pipeline (ADR-0001, design §4.1).
//!
//! [`Host::new`] is the only constructor. It builds one wasmtime engine with the pinned configuration, checks each
//! hash-pinned module against its role (the load check), compiles each module once and starts the epoch ticker,
//! which stops when the host is dropped. [`Host::disarm`] runs one document through the alternatives of a policy:
//! it identifies the input once, refuses what the policy's tables refuse without running a decoder, and runs each
//! remaining alternative as a full lockstep pipeline with its own fresh VMs and budgets. The first alternative that
//! ends disarmed wins.
//!
//! Nothing here reads the environment, nothing is global, and no error carries input bytes, guest memory or a
//! runtime's error text. Each checked import is one implementation (`import` and `pipe`), and its refusal records
//! a typed reason, zeroes the fuel and poisons the instance.
//!
//! # Threads and the stack
//!
//! Each attempt runs its decoder and encoder on two threads of their own, joined before the attempt returns. Each
//! guest call may use at most 256 KiB of stack before it traps (`engine::WASM_STACK_BYTES`). The VM threads use
//! std's default 2 MiB stack; the thread that calls `disarm`, `identify` or the verifier needs at least 1 MiB free
//! beyond its own frames.
//!
//! # Build dependencies
//!
//! Building wasmtime (pinned, lean feature set) pulls `cc`, which compiles a small C helper at build time, and the
//! runtime dependency `memfd`. Both are permissively licensed (checked by `cargo deny`). No ittapi, option-ext or
//! WASI code is linked.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod attempt;
mod config;
mod disarm;
mod engine;
mod error;
mod guest;
mod host;
mod identify;
mod import;
mod link;
mod loadcheck;
mod outcome;
mod pipe;
mod run;
mod survey;
mod verifier;
mod vm;

/// The shared test fixtures: built only for the crate's own tests or with the `testkit` feature.
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;

pub use config::{
    ABI_VERSION, EncoderInfo, HostConfig, ImportFuel, ModulePin, ModulePins, ModuleSource, Role,
    digest,
};
pub use disarm::{AsAlternatives, Disarmed, PageInfo};
pub use error::{HostError, ShapeFault};
pub use host::{Host, LoadReport};
#[cfg(any(test, feature = "testkit"))]
pub use host::{RunDiagnostics, VmUsage};
pub use identify::IdentifyOutcome;
/// The verifier's own step interface: a diagnostic and test surface, not part of the shipped API.
#[cfg(any(test, feature = "testkit"))]
pub use verifier::{Verdict, VerifierVm};
