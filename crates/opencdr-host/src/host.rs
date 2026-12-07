//! The composition root of the native host (ADR-0001 decision 1, design §4.1). [`Host::new`] is the only
//! constructor: it builds the engine, checks every module's pin and shape, compiles each module once,
//! and starts the epoch ticker. Each module is checked before it is compiled, so the compiler only
//! ever sees a module of its role's shape.

use std::sync::atomic::AtomicU64;

use opencdr_policy::Format;
use wasmtime::{Engine, Module};

use crate::config::{
    ABI_VERSION, EncoderInfo, HostConfig, ImportFuel, ModuleSource, Role, digest, identity_is_valid,
};
use crate::engine::{EpochTicker, build_engine};
use crate::error::{HostError, ShapeFault};
use crate::loadcheck::{check_signatures, check_survey};
use crate::survey::{scan, validate};

/// What the load check recorded about one loaded module, for the resource page and the audit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadReport {
    /// The role of the module.
    pub role: Role,
    /// The format, for a decoder or an encoder.
    pub format: Option<Format>,
    /// The module's SHA-256, which matched its pin.
    pub sha256: [u8; 32],
    /// The bulk-memory and table-bulk instructions in its code. Zero for the identify and verifier
    /// modules, which the load check refuses otherwise.
    pub bulk_instructions: u32,
}

/// Diagnostic counts of the work a host has done. They are kept in every build so the counting code is the same
/// everywhere; only the accessors that read them are gated behind `testkit` (see [`Host::identify_runs`]).
#[cfg_attr(
    not(any(test, feature = "testkit")),
    allow(dead_code, reason = "read only by the testkit accessors")
)]
#[derive(Debug, Default)]
pub(crate) struct Counters {
    /// Identify runs: one per `identify` call, so one per document at most.
    pub(crate) identify_runs: AtomicU64,
    /// Decoder VMs started, across every document.
    pub(crate) decoders_started: AtomicU64,
    /// Encoder VMs started, across every document (WALL-1: a refused document may never start one).
    pub(crate) encoders_started: AtomicU64,
    /// The diagnostics of the last attempt of the current call (testkit builds only).
    #[cfg(any(test, feature = "testkit"))]
    pub(crate) last_run: std::sync::Mutex<RunDiagnostics>,
}

/// What one `Host::disarm` call did with its encoder: the testkit's proof that hostile frames never reach it (WALL-1).
/// Reset at the start of each call and recorded after each attempt, so it describes the last attempt the call made.
/// Only test and testkit builds carry it; no shipped build exposes it.
#[cfg(any(test, feature = "testkit"))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RunDiagnostics {
    /// Encoder reads that copied bytes: zero when the encoder never read the stream.
    pub encoder_reads: u64,
    /// The furthest stream byte the encoder read.
    pub encoder_high_water: u64,
    /// The end of the verified prefix: the last frame the verifier accepted (the whole stream when the verifier
    /// accepted it all).
    pub verified_end: u64,
    /// The decoder VM's usage in the last attempt (zero when no decoder ran).
    pub decoder: VmUsage,
    /// The verifier VM's usage in the last attempt (zero when no verifier was built).
    pub verifier: VmUsage,
    /// The encoder VM's usage in the last attempt (zero when no encoder ran).
    pub encoder: VmUsage,
}

/// What one VM of an attempt used: its peak linear memory and the fuel it spent. Collected in every build, so the
/// counting is the same everywhere; only the accessor that reads it is gated behind `testkit`.
#[cfg_attr(
    not(any(test, feature = "testkit")),
    allow(dead_code, reason = "read only by the testkit accessors")
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VmUsage {
    /// The peak linear memory in bytes: the largest size the store's limiter allowed, instantiation included. A
    /// verifier's is its fixed memory.
    pub memory_bytes: u64,
    /// The fuel the VM spent: its budget less what the store had left at the end of its run. A verifier's is summed
    /// over every call it made, each call starting from the same per-call budget.
    pub fuel: u64,
}

#[cfg(any(test, feature = "testkit"))]
impl Counters {
    /// Clears the diagnostics at the start of a call.
    pub(crate) fn reset_run(&self) {
        *self
            .last_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = RunDiagnostics::default();
    }

    /// Records the diagnostics of one attempt.
    pub(crate) fn record_run(&self, diagnostics: RunDiagnostics) {
        *self
            .last_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = diagnostics;
    }
}

/// The native host core: one engine, the compiled and checked modules, and the epoch ticker. It is
/// built once and reused; every document gets fresh stores, instances and buffers (ADR-0001 decision 1).
pub struct Host {
    pub(crate) engine: Engine,
    pub(crate) import_fuel: ImportFuel,
    pub(crate) identify: Module,
    pub(crate) verifier: Module,
    pub(crate) decoders: Vec<(Format, Module)>,
    pub(crate) encoders: Vec<Encoder>,
    report: Vec<LoadReport>,
    pub(crate) counters: Counters,
    _ticker: EpochTicker,
}

impl Host {
    /// The diagnostics of the last attempt of the last `disarm` call (test and testkit builds only). The encoder's read
    /// high-water mark is the proof of WALL-1: a hostile frame the verifier refused is never read by the encoder.
    #[cfg(any(test, feature = "testkit"))]
    #[must_use]
    pub fn last_run(&self) -> RunDiagnostics {
        *self
            .counters
            .last_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Builds the host from its configuration: pins, shapes and compilation of every module, in the
    /// order of the list. The identify and verifier modules are mandatory and singletons.
    ///
    /// # Errors
    ///
    /// `ZeroCallFuel` when the import fuel's per-call term is zero; `Unpinned`, `HashMismatch`,
    /// `AbiMismatch` and `Duplicate` for a module that does not match its pin or is listed twice; `Shape` for
    /// a module that fails the load check of its role; `Compile` when the runtime refuses it; `Missing` when
    /// the identify or the verifier module is not listed; `Engine` when the runtime cannot start. No error
    /// carries module bytes or runtime error text.
    pub fn new(config: HostConfig) -> Result<Self, HostError> {
        if config.import_fuel.per_call == 0 {
            return Err(HostError::ZeroCallFuel);
        }
        let engine = build_engine()?;
        let ticker = EpochTicker::start(engine.clone())?;
        let mut loaded = Loaded::default();
        for source in &config.modules {
            let (role, format) = (source.role(), source.format());
            if loaded.contains(role, format) {
                return Err(HostError::Duplicate { role, format });
            }
            let pin = config
                .pins
                .find(role, format)
                .ok_or(HostError::Unpinned { role, format })?;
            if !identity_is_valid(&pin.identity) {
                return Err(HostError::BadIdentity { role, format });
            }
            if pin.abi != ABI_VERSION {
                return Err(HostError::AbiMismatch { role, format });
            }
            let sha256 = digest(source.bytes());
            if sha256 != pin.sha256 {
                return Err(HostError::HashMismatch { role, format });
            }
            let (module, bulk_instructions) = load(&engine, source)?;
            loaded.push(
                module,
                Entry {
                    role,
                    format,
                    sha256,
                    bulk_instructions,
                    info: pin.identity.clone(),
                },
            );
        }
        let (identify, verifier) = loaded.mandatory()?;
        Ok(Self {
            engine,
            import_fuel: config.import_fuel,
            identify,
            verifier,
            decoders: loaded.decoders,
            encoders: loaded.encoders,
            report: loaded.report,
            counters: Counters::default(),
            _ticker: ticker,
        })
    }

    /// What the load check recorded about each loaded module, in the order they were supplied.
    #[must_use]
    pub fn load_report(&self) -> &[LoadReport] {
        &self.report
    }

    /// The formats that have a loaded decoder module.
    #[must_use]
    pub fn decoder_formats(&self) -> Vec<Format> {
        self.decoders.iter().map(|(format, _)| *format).collect()
    }

    /// The formats that have a loaded encoder module.
    #[must_use]
    pub fn encoder_formats(&self) -> Vec<Format> {
        self.encoders.iter().map(|encoder| encoder.format).collect()
    }

    /// The loaded encoder of `format`, with the identity its pin row names.
    pub(crate) fn encoder(&self, format: Format) -> Option<&Encoder> {
        self.encoders
            .iter()
            .find(|encoder| encoder.format == format)
    }

    /// The decoder VMs this host has started, across every document. A diagnostic: it shows which decoders ran,
    /// so a refusal made before any decoder ran can be checked.
    #[cfg(any(test, feature = "testkit"))]
    #[must_use]
    pub fn decoder_instances(&self) -> u64 {
        self.counters
            .decoders_started
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The encoder VMs this host has started, across every document. A diagnostic: a document the verifier or the
    /// decoder refused before any frame was accepted must leave this count unchanged (WALL-1).
    #[cfg(any(test, feature = "testkit"))]
    #[must_use]
    pub fn encoders_started(&self) -> u64 {
        self.counters
            .encoders_started
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The identify runs this host has made, across every document. A diagnostic: an alternatives list that
    /// needs the identification makes exactly one, however long the list is.
    #[cfg(any(test, feature = "testkit"))]
    #[must_use]
    pub fn identify_runs(&self) -> u64 {
        self.counters
            .identify_runs
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The modules loaded so far, sorted by role.
#[derive(Default)]
struct Loaded {
    identify: Option<Module>,
    verifier: Option<Module>,
    decoders: Vec<(Format, Module)>,
    encoders: Vec<Encoder>,
    report: Vec<LoadReport>,
}

/// A loaded encoder: its format, its compiled module, and the identity its pin row names.
pub(crate) struct Encoder {
    /// The output format the encoder writes.
    pub(crate) format: Format,
    /// The compiled module.
    pub(crate) module: Module,
    /// The name and version the pin row records, reported as `Disarmed.encoder`.
    pub(crate) info: EncoderInfo,
}

impl Loaded {
    /// Whether a module of this role and format is already loaded.
    fn contains(&self, role: Role, format: Option<Format>) -> bool {
        self.report
            .iter()
            .any(|loaded| loaded.role == role && loaded.format == format)
    }

    /// Stores a loaded module under its role, and its report entry.
    fn push(&mut self, module: Module, entry: Entry) {
        let Entry {
            role,
            format,
            sha256,
            bulk_instructions,
            info,
        } = entry;
        self.report.push(LoadReport {
            role,
            format,
            sha256,
            bulk_instructions,
        });
        match (role, format) {
            (Role::Identify, _) => self.identify = Some(module),
            (Role::Verifier, _) => self.verifier = Some(module),
            (Role::Decoder, Some(format)) => self.decoders.push((format, module)),
            (Role::Encoder, Some(format)) => self.encoders.push(Encoder {
                format,
                module,
                info,
            }),
            // A decoder or an encoder always has its format (see `ModuleSource`), so this arm is unreachable in
            // practice; an unnamed one is dropped rather than guessed at.
            (Role::Decoder | Role::Encoder, None) => {}
        }
    }

    /// The identify and verifier modules, or `Missing` for the first one not supplied.
    fn mandatory(&mut self) -> Result<(Module, Module), HostError> {
        let identify = self.identify.take().ok_or(HostError::Missing {
            role: Role::Identify,
        })?;
        let verifier = self.verifier.take().ok_or(HostError::Missing {
            role: Role::Verifier,
        })?;
        Ok((identify, verifier))
    }
}

/// What the load check learnt about one module, for its report entry.
struct Entry {
    role: Role,
    format: Option<Format>,
    sha256: [u8; 32],
    bulk_instructions: u32,
    info: EncoderInfo,
}

/// Checks one module's shape before the compiler sees it, compiles it, and checks its signatures. Returns the
/// compiled module and its bulk-instruction count.
fn load(engine: &Engine, source: &ModuleSource) -> Result<(Module, u32), HostError> {
    let (role, format) = (source.role(), source.format());
    let bytes = source.bytes();
    let shape = |fault: ShapeFault| HostError::Shape {
        role,
        format,
        fault,
    };
    validate(role, bytes).map_err(shape)?;
    let survey = scan(bytes).map_err(shape)?;
    check_survey(role, &survey).map_err(shape)?;
    let module = Module::new(engine, bytes).map_err(|_| HostError::Compile { role, format })?;
    check_signatures(role, &module).map_err(shape)?;
    Ok((module, survey.bulk_instructions))
}
