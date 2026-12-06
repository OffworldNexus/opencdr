//! The typed errors of the host core. They name a role, a format and a stable fault, and never carry
//! module bytes, guest memory or a runtime's error text (ADR-0001 decision 10; design §4.2).

use core::fmt;

use opencdr_policy::Format;

use crate::config::Role;

/// Why a module failed the load check (design §4.2). Each is a fixed fault name; none carries bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeFault {
    /// The module is not valid under the role's feature set: the identify and verifier modules admit
    /// no SIMD, atomic, bulk-memory or table-bulk instruction, and no passive segment or data count.
    Invalid,
    /// The module imports something the role does not allow, or lacks an import the role needs.
    Imports,
    /// An export is missing, has the wrong kind or signature, or (identify, verifier) is extra.
    Exports,
    /// The module does not define exactly one non-shared 32-bit memory within the role's cap.
    Memory,
    /// The module declares more than one table.
    Tables,
    /// The module has a start function.
    Start,
    /// The verifier declares a global, or the identify module more than two mutable `i32` globals.
    Globals,
}

impl ShapeFault {
    /// The fault's stable name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Invalid => "invalid module",
            Self::Imports => "import set not allowed for this role",
            Self::Exports => "export set or signature not allowed for this role",
            Self::Memory => "memory shape not allowed for this role",
            Self::Tables => "more than one table",
            Self::Start => "start function present",
            Self::Globals => "global shape not allowed for this role",
        }
    }
}

/// A failure of [`crate::Host::new`] or of creating a verifier instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostError {
    /// The import fuel's per-call term is zero, so an empty import call would be free.
    ZeroCallFuel,
    /// No module of this role and format is listed in the pin table.
    Unpinned {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
    },
    /// The module's SHA-256 is not the pinned one.
    HashMismatch {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
    },
    /// The pin declares an ABI version this host does not implement.
    AbiMismatch {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
    },
    /// The pin's name or version is empty, longer than 64 characters, or not printable ASCII.
    BadIdentity {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
    },
    /// The same role and format is listed twice.
    Duplicate {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
    },
    /// A mandatory module (identify or verifier) is not listed.
    Missing {
        /// The role that is missing.
        role: Role,
    },
    /// The wasmtime engine could not be configured or started.
    Engine,
    /// The module passed the load check but the runtime refused to compile it.
    Compile {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
    },
    /// The module does not have the shape its role requires.
    Shape {
        /// The role of the module.
        role: Role,
        /// The format, for a decoder or an encoder.
        format: Option<Format>,
        /// The fault, by its stable name.
        fault: ShapeFault,
    },
    /// A verifier instance could not be created: the module is missing its window, or the window does
    /// not fit its memory.
    VerifierWindow,
    /// The attempt's deadline passed while the verifier was being set up. This is `time-exceeded`, the same as
    /// the deadline passing at any later point, never a host fault.
    DeadlinePassed,
    /// A verifier instance could not be instantiated.
    Instantiate {
        /// The role of the module.
        role: Role,
    },
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCallFuel => f.write_str("the import fuel per call must be greater than zero"),
            Self::Unpinned { role, format } => {
                write!(f, "{} is not pinned", describe(*role, *format))
            }
            Self::HashMismatch { role, format } => {
                write!(
                    f,
                    "{} does not match its pinned hash",
                    describe(*role, *format)
                )
            }
            Self::AbiMismatch { role, format } => {
                write!(
                    f,
                    "{} is pinned to another ABI version",
                    describe(*role, *format)
                )
            }
            Self::BadIdentity { role, format } => write!(
                f,
                "the pin of {} has a name or version that is empty, longer than 64 characters, or not printable ASCII",
                describe(*role, *format)
            ),
            Self::Duplicate { role, format } => {
                write!(f, "{} is listed twice", describe(*role, *format))
            }
            Self::Missing { role } => write!(f, "no {} module was supplied", role.name()),
            Self::Engine => f.write_str("the wasmtime engine could not be started"),
            Self::Compile { role, format } => {
                write!(f, "{} could not be compiled", describe(*role, *format))
            }
            Self::Shape {
                role,
                format,
                fault,
            } => write!(
                f,
                "{} failed the load check: {}",
                describe(*role, *format),
                fault.name()
            ),
            Self::VerifierWindow => f.write_str("the verifier's window does not fit its memory"),
            Self::DeadlinePassed => {
                f.write_str("the attempt's deadline passed during the verifier's setup")
            }
            Self::Instantiate { role } => {
                write!(f, "the {} module could not be instantiated", role.name())
            }
        }
    }
}

impl std::error::Error for HostError {}

/// The name of a module in a diagnostic: its role, and its format for a decoder or an encoder.
fn describe(role: Role, format: Option<Format>) -> String {
    match format {
        Some(format) => format!("the {} module of {}", role.name(), format.name()),
        None => format!("the {} module", role.name()),
    }
}
