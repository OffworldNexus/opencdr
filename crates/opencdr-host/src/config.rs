//! The host's typed configuration: the modules it may load, their hash pins and the import budget
//! (ADR-0001 decisions 1 and 10, design §4.1). Nothing here reads the environment: the caller of
//! [`crate::Host::new`] (the CLI `main` or a binding's constructor) supplies every value.

use opencdr_policy::Format;
use sha2::{Digest, Sha256};

/// The ABI version every module pin must declare (ADR-0001). A module pinned to another version is refused
/// before it is compiled.
pub const ABI_VERSION: u16 = 1;

/// The role a module plays in the pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// The identify guest: names the input's format from its first 256 bytes.
    Identify,
    /// The verifier module: the pure step function of the IR (ADR-0001 decision 6).
    Verifier,
    /// A decoder of one input format.
    Decoder,
    /// An encoder of one output format.
    Encoder,
}

impl Role {
    /// The role's name, as the diagnostics and the load report spell it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Identify => "identify",
            Self::Verifier => "verifier",
            Self::Decoder => "decoder",
            Self::Encoder => "encoder",
        }
    }
}

/// One module, as the caller supplies it. The variants make the role and the format agree by construction: the
/// identify and verifier modules have no format, a decoder and an encoder have exactly one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleSource {
    /// The identify guest's bytes.
    Identify(Vec<u8>),
    /// The verifier module's bytes.
    Verifier(Vec<u8>),
    /// A decoder's bytes, for one input format.
    Decoder(Format, Vec<u8>),
    /// An encoder's bytes, for one output format.
    Encoder(Format, Vec<u8>),
}

impl ModuleSource {
    /// The role of the module.
    #[must_use]
    pub const fn role(&self) -> Role {
        match self {
            Self::Identify(_) => Role::Identify,
            Self::Verifier(_) => Role::Verifier,
            Self::Decoder(..) => Role::Decoder,
            Self::Encoder(..) => Role::Encoder,
        }
    }

    /// The format of a decoder or an encoder; `None` for the identify and verifier modules.
    #[must_use]
    pub const fn format(&self) -> Option<Format> {
        match self {
            Self::Identify(_) | Self::Verifier(_) => None,
            Self::Decoder(format, _) | Self::Encoder(format, _) => Some(*format),
        }
    }

    /// The module's bytes. They are hashed and compiled, and never reported.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Identify(bytes)
            | Self::Verifier(bytes)
            | Self::Decoder(_, bytes)
            | Self::Encoder(_, bytes) => bytes,
        }
    }
}

/// One hash pin: the module of `role` (and `format`, for a decoder or an encoder) must have exactly this SHA-256
/// and this ABI version. The row also names the module and its version: an encoder's name and version are what
/// `Disarmed.encoder` reports (ADR-0002 decision 7), so the pin table is the one source of that identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModulePin {
    /// The role the module plays.
    pub role: Role,
    /// The format of a decoder or an encoder; `None` for the identify and verifier modules.
    pub format: Option<Format>,
    /// The SHA-256 of the module's bytes.
    pub sha256: [u8; 32],
    /// The ABI version the module implements; must equal [`ABI_VERSION`].
    pub abi: u16,
    /// The module's identity as the build pins it: for an encoder, the name and version `Disarmed.encoder` reports.
    pub identity: EncoderInfo,
}

impl ModulePin {
    /// The pin of `module` at `abi`, under `identity`, computed from the module's own bytes. This is how a build
    /// records a module's pin.
    #[must_use]
    pub fn for_module(module: &ModuleSource, abi: u16, identity: EncoderInfo) -> Self {
        Self {
            role: module.role(),
            format: module.format(),
            sha256: digest(module.bytes()),
            abi,
            identity,
        }
    }
}

/// Whether a pin's identity is a usable name and version: each is non-empty, at most 64 characters, and printable
/// ASCII (no control characters, no bytes beyond ASCII). The host refuses a pin that fails this, so an identity
/// that reaches `Disarmed.encoder` is always a readable one.
#[must_use]
pub fn identity_is_valid(identity: &EncoderInfo) -> bool {
    [identity.name.as_str(), identity.version.as_str()]
        .into_iter()
        .all(|text| {
            !text.is_empty()
                && text.len() <= MAX_IDENTITY_LENGTH
                && text.bytes().all(|byte| (0x20..=0x7E).contains(&byte))
        })
}

/// The longest name or version a pin may carry.
pub const MAX_IDENTITY_LENGTH: usize = 64;

/// The identity of an encoder as the pin table records it: the `name` and `version` that `Disarmed.encoder` reports
/// (ADR-0002 decision 7). A quality scale is encoder-specific, so the version travels with every output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderInfo {
    /// The encoder's name, e.g. `webp-lossy`.
    pub name: String,
    /// The encoder's pinned version, e.g. `0.2.0`.
    pub version: String,
}

/// The table of hash pins the host trusts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModulePins {
    pins: Vec<ModulePin>,
}

impl ModulePins {
    /// A table of the given pins.
    #[must_use]
    pub fn new(pins: Vec<ModulePin>) -> Self {
        Self { pins }
    }

    /// The pins shipped with this build. Empty: the module hashes are not final yet (ADR-0001 decision 10), so a
    /// host built from this table refuses every module until a release pins them.
    #[must_use]
    pub fn shipped() -> Self {
        Self::default()
    }

    /// The pin of the module of `role` and `format`, if the table has one.
    #[must_use]
    pub fn find(&self, role: Role, format: Option<Format>) -> Option<&ModulePin> {
        self.pins
            .iter()
            .find(|pin| pin.role == role && pin.format == format)
    }
}

/// The fuel each checked import debits from the calling guest's store (ADR-0003 decision 6): `per_call + per_byte ×
/// n` for `n` bytes moved. The per-call term must be non-zero, so an empty call is not free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportFuel {
    /// Fuel per import call. Must be greater than zero.
    pub per_call: u64,
    /// Fuel per byte copied into or out of guest memory.
    pub per_byte: u64,
}

/// Everything [`crate::Host::new`] needs: the modules, their pins and the import budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostConfig {
    /// The modules to load: one identify and one verifier (a second of either is a `Duplicate` error), and any
    /// number of decoders and encoders, each of a distinct format.
    pub modules: Vec<ModuleSource>,
    /// The hash pins the modules must match.
    pub pins: ModulePins,
    /// The fuel each checked import debits.
    pub import_fuel: ImportFuel,
}

/// The SHA-256 of `bytes`, as the pin table spells it.
#[must_use]
pub fn digest(bytes: &[u8]) -> [u8; 32] {
    let mut out = [0_u8; 32];
    out.copy_from_slice(Sha256::digest(bytes).as_slice());
    out
}
